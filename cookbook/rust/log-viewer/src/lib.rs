//! A log viewer that follows a file, in immediate mode.
//!
//! The application is split the way every cookbook starter is:
//!
//! - [`App`] holds all state. [`App::update`] applies one event and
//!   [`App::draw`] paints the whole screen from the state. Neither touches
//!   the terminal, so tests drive them with a headless terminal.
//! - [`run`] is the event loop the binary uses: draw, wait for an event,
//!   update, repeat. When the wait times out, the app polls the file.
//!
//! Features: follow a growing file (like `tail -f`), a minimum level, a text
//! filter that hides other lines, and a search that highlights matches and
//! jumps between them.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use termite::immediate::{CellStyle, Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout};
use termite::text::{active_profile, str_width};
use termite::{Color, Error, InteractionInput, KeyPhase, KeySymbol, Rect};

/// How long the loop waits for input before it checks the file again.
pub const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// The most lines kept in memory; older lines are dropped first.
pub const MAX_LINES: usize = 10_000;

const HEADER: Color = Color::Rgb(129, 184, 255);
const MUTED: Color = Color::Rgb(130, 152, 184);
const MATCH: Color = Color::Rgb(255, 201, 120);

/// What the loop does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

/// A log level, most severe first so `level <= minimum` means "shown".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Error,
        Level::Warn,
        Level::Info,
        Level::Debug,
        Level::Trace,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        }
    }

    fn color(self) -> Color {
        match self {
            Level::Error => Color::Rgb(240, 113, 120),
            Level::Warn => Color::Rgb(255, 201, 120),
            Level::Info => Color::Rgb(103, 232, 192),
            Level::Debug => Color::Rgb(129, 184, 255),
            Level::Trace => MUTED,
        }
    }

    /// Find the level a line names: the first word that is a level name,
    /// in any case (`ERROR`, `warn`, `Warning`, `[info]`, `level=debug`).
    pub fn detect(line: &str) -> Option<Level> {
        line.split(|c: char| !c.is_ascii_alphabetic())
            .find_map(|word| match word.to_ascii_uppercase().as_str() {
                "ERROR" | "ERR" | "FATAL" | "CRITICAL" => Some(Level::Error),
                "WARN" | "WARNING" => Some(Level::Warn),
                "INFO" | "NOTICE" => Some(Level::Info),
                "DEBUG" => Some(Level::Debug),
                "TRACE" => Some(Level::Trace),
                _ => None,
            })
    }
}

/// One line of the log and the level it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub level: Level,
    pub text: String,
}

/// Reads the lines appended to a file since the last call, like `tail -f`.
///
/// A file that shrinks (rotated or truncated) is read again from the start.
#[derive(Debug)]
pub struct Follower {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

impl Follower {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            offset: 0,
            partial: Vec::new(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The complete lines added since the last call. A last line without a
    /// newline waits for the rest of it.
    pub fn poll(&mut self) -> io::Result<Vec<String>> {
        let mut file = File::open(&self.path)?;
        let length = file.metadata()?.len();
        if length < self.offset {
            // Truncated or replaced: start over.
            self.offset = 0;
            self.partial.clear();
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        self.offset += bytes.len() as u64;
        self.partial.extend_from_slice(&bytes);
        let mut lines = Vec::new();
        while let Some(end) = self.partial.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line[..end]);
            lines.push(text.trim_end_matches('\r').to_owned());
        }
        Ok(lines)
    }
}

/// A one-line text prompt at the bottom of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    Search,
    Filter,
}

/// The whole state of the viewer.
#[derive(Debug)]
pub struct App {
    follower: Follower,
    entries: Vec<Entry>,
    /// Lines at or above this severity are shown.
    pub minimum: Level,
    /// Only lines containing this text (ignoring ASCII case) are shown.
    pub filter: String,
    /// Matches of this text are highlighted; `n` and `N` jump between them.
    pub search: String,
    /// The open prompt and the text typed into it so far.
    prompt: Option<(Prompt, String)>,
    /// Keep the newest line in view as the file grows.
    pub following: bool,
    /// The first shown line, as an index into the visible lines.
    top: usize,
    /// The highlighted line (the current search match), if any.
    cursor: Option<usize>,
    /// Rows the log area had when last drawn, for paging.
    rows: usize,
    status: String,
}

impl App {
    /// A viewer for `path`. Call [`App::poll`] (or let [`run`] do it) to
    /// read the file.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            follower: Follower::new(path),
            entries: Vec::new(),
            minimum: Level::Info,
            filter: String::new(),
            search: String::new(),
            prompt: None,
            following: true,
            top: 0,
            cursor: None,
            rows: 20,
            status: String::new(),
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Read the lines appended to the file since the last poll.
    pub fn poll(&mut self) {
        match self.follower.poll() {
            Ok(lines) => {
                self.status.clear();
                self.push_lines(lines);
            }
            Err(error) => self.status = format!("cannot read the file: {error}"),
        }
    }

    /// Add lines as if they were read from the file. A line without a level
    /// (a stack trace, a wrapped message) belongs to the line before it.
    pub fn push_lines(&mut self, lines: impl IntoIterator<Item = String>) {
        for text in lines {
            let level = Level::detect(&text)
                .or_else(|| self.entries.last().map(|entry| entry.level))
                .unwrap_or(Level::Info);
            self.entries.push(Entry { level, text });
        }
        if self.entries.len() > MAX_LINES {
            let excess = self.entries.len() - MAX_LINES;
            self.entries.drain(..excess);
            self.top = self.top.saturating_sub(excess);
        }
        if self.following {
            self.scroll_to_end();
        }
    }

    fn shown(&self, entry: &Entry) -> bool {
        entry.level <= self.minimum
            && (self.filter.is_empty() || contains(&entry.text, &self.filter))
    }

    /// The indexes of the entries that pass the level and the filter.
    pub fn visible(&self) -> Vec<usize> {
        (0..self.entries.len())
            .filter(|&index| self.shown(&self.entries[index]))
            .collect()
    }

    fn scroll_to_end(&mut self) {
        let count = self.visible().len();
        self.top = count.saturating_sub(self.rows);
    }

    fn scroll_by(&mut self, delta: isize) {
        let count = self.visible().len();
        let last_top = count.saturating_sub(self.rows);
        self.top = self.top.saturating_add_signed(delta).min(last_top);
        // Scrolling away from the end stops following; reaching it resumes.
        self.following = self.top == last_top;
    }

    /// Move the highlight to the next (or previous) line that matches the
    /// search, wrapping around, and scroll it into view.
    fn jump(&mut self, forward: bool) {
        if self.search.is_empty() {
            return;
        }
        let visible = self.visible();
        let matches: Vec<usize> = (0..visible.len())
            .filter(|&row| contains(&self.entries[visible[row]].text, &self.search))
            .collect();
        let Some(&first) = matches.first() else {
            self.status = format!("no match for \"{}\"", self.search);
            self.cursor = None;
            return;
        };
        let next = match (self.cursor, forward) {
            (None, true) => first,
            (None, false) => *matches.last().unwrap_or(&first),
            (Some(at), true) => matches
                .iter()
                .copied()
                .find(|&row| row > at)
                .unwrap_or(first),
            (Some(at), false) => matches
                .iter()
                .rev()
                .copied()
                .find(|&row| row < at)
                .unwrap_or(*matches.last().unwrap_or(&first)),
        };
        let position = matches.iter().position(|&row| row == next).unwrap_or(0) + 1;
        self.status = format!("match {position} of {}", matches.len());
        self.cursor = Some(next);
        self.following = false;
        if next < self.top || next >= self.top + self.rows {
            self.top = next.saturating_sub(self.rows / 2);
        }
    }

    /// Apply one event. `None` means the wait timed out: poll the file.
    pub fn update(&mut self, event: Option<ImmediateEvent>) -> Flow {
        match event {
            None => {
                self.poll();
                Flow::Continue
            }
            Some(ImmediateEvent::Input(InteractionInput::Key { key, phase, .. }))
                if phase != KeyPhase::Release =>
            {
                self.key(key)
            }
            Some(ImmediateEvent::Input(InteractionInput::Paste { text })) => {
                if let Some((_, input)) = &mut self.prompt {
                    input.push_str(text.lines().next().unwrap_or_default());
                }
                Flow::Continue
            }
            _ => Flow::Continue,
        }
    }

    fn key(&mut self, key: KeySymbol) -> Flow {
        if let Some((kind, input)) = &mut self.prompt {
            match key {
                KeySymbol::Enter => {
                    let (kind, text) = (*kind, std::mem::take(input));
                    self.prompt = None;
                    self.apply_prompt(kind, text);
                }
                KeySymbol::Escape => self.prompt = None,
                KeySymbol::Backspace => {
                    input.pop();
                }
                KeySymbol::Character(c) => input.push(c),
                _ => {}
            }
            return Flow::Continue;
        }
        let page = self.rows.max(1) as isize;
        match key {
            KeySymbol::Character('q') => return Flow::Quit,
            KeySymbol::Up | KeySymbol::Character('k') => self.scroll_by(-1),
            KeySymbol::Down | KeySymbol::Character('j') => self.scroll_by(1),
            KeySymbol::PageUp => self.scroll_by(-page),
            KeySymbol::PageDown => self.scroll_by(page),
            KeySymbol::Home | KeySymbol::Character('g') => self.scroll_by(isize::MIN / 2),
            KeySymbol::End | KeySymbol::Character('G') => {
                self.cursor = None;
                self.following = true;
                self.scroll_to_end();
            }
            KeySymbol::Character('/') => self.prompt = Some((Prompt::Search, self.search.clone())),
            KeySymbol::Character('f') => self.prompt = Some((Prompt::Filter, self.filter.clone())),
            KeySymbol::Character('n') => self.jump(true),
            KeySymbol::Character('N') => self.jump(false),
            KeySymbol::Character(digit @ '1'..='5') => {
                let index = digit as usize - '1' as usize;
                self.minimum = Level::ALL[index];
                self.refilter();
            }
            KeySymbol::Escape => {
                self.search.clear();
                self.filter.clear();
                self.refilter();
            }
            _ => {}
        }
        Flow::Continue
    }

    fn apply_prompt(&mut self, kind: Prompt, text: String) {
        match kind {
            Prompt::Search => {
                self.search = text;
                self.cursor = None;
                self.jump(true);
            }
            Prompt::Filter => {
                self.filter = text;
                self.refilter();
            }
        }
    }

    /// The visible lines changed: forget the highlight and show the end.
    fn refilter(&mut self) {
        self.cursor = None;
        self.following = true;
        self.status.clear();
        self.scroll_to_end();
    }

    /// Paint the whole screen.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let [header, body, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        self.rows = usize::from(body.height).max(1);
        let visible = self.visible();
        // Keep the view in range after a resize or a smaller result.
        self.top = self.top.min(visible.len().saturating_sub(self.rows));
        if self.following {
            self.top = visible.len().saturating_sub(self.rows);
        }

        self.draw_header(frame, header, visible.len());
        for (row, area) in body.rows().enumerate() {
            let Some(&index) = visible.get(self.top + row) else {
                break;
            };
            let current = self.cursor == Some(self.top + row);
            self.draw_line(frame, area, &self.entries[index], current);
        }
        self.draw_footer(frame, footer);
    }

    fn draw_header(&self, frame: &mut Frame<'_>, area: Rect, shown: usize) {
        let buffer = frame.buffer_mut();
        buffer.set_style(area, CellStyle::new().bg(Color::Rgb(32, 44, 66)));
        let name = self
            .follower
            .path()
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut x = buffer.set_string(area.x, area.y, " ", CellStyle::new());
        x = buffer.set_string(x, area.y, &name, CellStyle::new().fg(HEADER).bold());
        let mut details = format!(
            "  {shown}/{} lines  level ≥ {}",
            self.entries.len(),
            self.minimum.label()
        );
        if !self.filter.is_empty() {
            details.push_str(&format!("  filter \"{}\"", self.filter));
        }
        if self.following {
            details.push_str("  [following]");
        }
        buffer.set_string(x, area.y, &details, CellStyle::new().fg(MUTED));
    }

    fn draw_line(&self, frame: &mut Frame<'_>, area: Rect, entry: &Entry, current: bool) {
        let buffer = frame.buffer_mut();
        // A colored bar in the gutter shows the level, so continuation lines
        // (which carry no level word) still read as part of their entry.
        let color = entry.level.color();
        let x = buffer.set_string(area.x, area.y, "▌ ", CellStyle::new().fg(color));
        buffer.set_string(x, area.y, &entry.text, CellStyle::new());
        // Color the level word itself.
        if let Some(start) = match_starts(&entry.text, entry.level.label()).next() {
            let column = x + str_width(&entry.text[..start], &active_profile()) as i32;
            let width = entry.level.label().len() as u16;
            buffer.set_style(
                Rect::new(column, area.y, width, 1),
                CellStyle::new().fg(color).bold(),
            );
        }
        // Highlight every match of the search in the line.
        if !self.search.is_empty() {
            let profile = active_profile();
            for start in match_starts(&entry.text, &self.search) {
                let column = x + str_width(&entry.text[..start], &profile) as i32;
                let end = start + self.search.len();
                let width = str_width(&entry.text[start..end], &profile) as u16;
                buffer.set_style(
                    Rect::new(column, area.y, width, 1),
                    CellStyle::new().fg(Color::Rgb(20, 20, 20)).bg(MATCH),
                );
            }
        }
        if current {
            buffer.set_style(area, CellStyle::new().bold().underlined());
        }
    }

    fn draw_footer(&self, frame: &mut Frame<'_>, area: Rect) {
        if let Some((kind, input)) = &self.prompt {
            let label = match kind {
                Prompt::Search => "search: ",
                Prompt::Filter => "filter: ",
            };
            let buffer = frame.buffer_mut();
            let x = buffer.set_string(area.x, area.y, label, CellStyle::new().fg(HEADER).bold());
            let end = buffer.set_string(x, area.y, input, CellStyle::new());
            frame.set_cursor_position((end, area.y));
            return;
        }
        let text = if self.status.is_empty() {
            "q quit  / search  n/N match  f filter  1-5 level  End follow  Esc clear"
        } else {
            &self.status
        };
        frame
            .buffer_mut()
            .set_string(area.x, area.y, text, CellStyle::new().fg(MUTED));
    }
}

/// Whether `haystack` contains `needle`, ignoring ASCII case.
pub fn contains(haystack: &str, needle: &str) -> bool {
    match_starts(haystack, needle).next().is_some()
}

/// The byte offsets where `needle` starts in `haystack`, ignoring ASCII
/// case. ASCII lowercasing keeps byte offsets, so they index the original.
fn match_starts<'a>(haystack: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    let lower = haystack.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let mut starts = Vec::new();
    if !needle.is_empty() {
        let mut from = 0;
        while let Some(found) = lower[from..].find(&needle) {
            starts.push(from + found);
            from += found + needle.len();
        }
    }
    starts.into_iter()
}

/// The event loop: draw, wait up to [`POLL_INTERVAL`] for an event, apply
/// it, and poll the file when the wait times out.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
pub fn run(terminal: &mut ImmediateTerminal, app: &mut App) -> Result<(), Error> {
    app.poll();
    loop {
        terminal.draw(|frame| app.draw(frame))?;
        let event = terminal.next_event(POLL_INTERVAL)?;
        if app.update(event) == Flow::Quit {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_found_in_common_formats() {
        assert_eq!(Level::detect("2026-01-01 ERROR boom"), Some(Level::Error));
        assert_eq!(Level::detect("[warning] disk"), Some(Level::Warn));
        assert_eq!(Level::detect("level=debug msg=x"), Some(Level::Debug));
        assert_eq!(Level::detect("    at main.rs:3"), None);
        assert_eq!(Level::detect("information"), None, "whole words only");
    }

    #[test]
    fn matches_ignore_ascii_case() {
        assert_eq!(
            match_starts("Timeout, timeout", "TIMEOUT").collect::<Vec<_>>(),
            [0, 9]
        );
        assert!(!contains("abc", "x"));
    }
}
