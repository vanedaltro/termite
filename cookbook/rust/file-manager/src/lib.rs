//! A two-pane file manager, in immediate mode.
//!
//! Two directory panes sit side by side with a preview of the selected
//! entry underneath. The user browses with the arrow keys, copies a file to
//! the other pane, makes directories and deletes entries. Nothing is
//! overwritten or deleted without a confirmation, and the default answer is
//! always "no".
//!
//! The structure is the one every cookbook starter uses:
//!
//! - [`App`] holds all state. [`App::update`] applies one event and
//!   [`App::draw`] paints the whole screen; neither touches the terminal,
//!   so tests drive them with a headless terminal.
//! - [`run`] is the event loop the binary uses.

use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use termite::immediate::{
    Block, BorderType, CellStyle, Clear, Constraint, Frame, ImmediateEvent, ImmediateTerminal,
    Layout, List, ListState, Paragraph,
};
use termite::{
    AttributedRichText, AttributedTextSpan, Color, Error, InteractionInput, KeyPhase, KeySymbol,
    Rect, TextSpan, TextStyle,
};

const ACCENT: Color = Color::Rgb(129, 184, 255);
const MUTED: Color = Color::Rgb(130, 152, 184);
const DIRECTORY: Color = Color::Rgb(103, 232, 192);
const DANGER: Color = Color::Rgb(240, 113, 120);

/// How many bytes of a file the preview reads.
const PREVIEW_BYTES: u64 = 8 * 1024;

/// What the loop does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

/// One row of a directory listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// A directory pane: where it is, what it lists and what is selected.
#[derive(Debug, Clone)]
pub struct Pane {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub list: ListState,
}

impl Pane {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            entries: Vec::new(),
            list: ListState::default().with_selected(Some(0)),
        }
    }

    pub fn selected(&self) -> Option<&Entry> {
        self.list
            .selected()
            .and_then(|index| self.entries.get(index))
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.selected().map(|entry| self.dir.join(&entry.name))
    }

    /// Read the directory again, keeping the selection on `keep` (or on the
    /// same row) when it is still there.
    fn reload(&mut self, show_hidden: bool, keep: Option<&str>) -> io::Result<()> {
        let mut entries = Vec::new();
        for item in fs::read_dir(&self.dir)? {
            let item = item?;
            let name = item.file_name().to_string_lossy().into_owned();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            // Follow symbolic links for the type and size, like `ls -L`.
            let metadata = fs::metadata(item.path()).or_else(|_| item.metadata())?;
            entries.push(Entry {
                name,
                is_dir: metadata.is_dir(),
                size: metadata.len(),
            });
        }
        // Directories first, then names ignoring case.
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        let row = keep
            .and_then(|name| entries.iter().position(|entry| entry.name == name))
            .or(self.list.selected())
            .unwrap_or(0);
        self.entries = entries;
        let last = self.entries.len().saturating_sub(1);
        self.list.select(Some(row.min(last)));
        Ok(())
    }
}

/// A change that waits for the user to confirm it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Delete(PathBuf),
    Overwrite { from: PathBuf, to: PathBuf },
}

/// A modal question over the panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// Answer with `y`; any other key cancels.
    Confirm(Pending),
    /// The name of a new directory, typed into a prompt.
    NewDirectory(String),
}

/// The whole state of the file manager.
#[derive(Debug, Clone)]
pub struct App {
    /// The directory the app started in; titles show paths relative to it.
    home: PathBuf,
    pub panes: [Pane; 2],
    pub active: usize,
    pub show_hidden: bool,
    pub dialog: Option<Dialog>,
    pub status: String,
}

impl App {
    /// A file manager whose panes start in `left` and `right`. Titles show
    /// paths relative to `left`.
    pub fn new(left: impl Into<PathBuf>, right: impl Into<PathBuf>) -> io::Result<Self> {
        let left = left.into();
        let mut app = Self {
            home: left.clone(),
            panes: [Pane::new(left), Pane::new(right.into())],
            active: 0,
            show_hidden: false,
            dialog: None,
            status: String::new(),
        };
        for pane in &mut app.panes {
            pane.reload(false, None)?;
        }
        Ok(app)
    }

    fn pane(&mut self) -> &mut Pane {
        &mut self.panes[self.active]
    }

    fn reload_all(&mut self) {
        for pane in &mut self.panes {
            if let Err(error) = pane.reload(self.show_hidden, None) {
                self.status = format!("cannot read {}: {error}", pane.dir.display());
            }
        }
    }

    /// Apply one event. `None` (a timed-out wait) changes nothing.
    pub fn update(&mut self, event: Option<ImmediateEvent>) -> Flow {
        match event {
            Some(ImmediateEvent::Input(InteractionInput::Key { key, phase, .. }))
                if phase != KeyPhase::Release =>
            {
                if self.dialog.is_some() {
                    self.dialog_key(key);
                    Flow::Continue
                } else {
                    self.key(key)
                }
            }
            _ => Flow::Continue,
        }
    }

    fn key(&mut self, key: KeySymbol) -> Flow {
        self.status.clear();
        let len = self.panes[self.active].entries.len();
        match key {
            KeySymbol::Character('q') => return Flow::Quit,
            KeySymbol::Tab => self.active = 1 - self.active,
            KeySymbol::Down | KeySymbol::Character('j') => self.pane().list.select_next(len),
            KeySymbol::Up | KeySymbol::Character('k') => self.pane().list.select_previous(len),
            KeySymbol::Home => self.pane().list.select(Some(0)),
            KeySymbol::End => self.pane().list.select(Some(len.saturating_sub(1))),
            KeySymbol::Enter | KeySymbol::Right => self.open(),
            KeySymbol::Backspace | KeySymbol::Left => self.parent(),
            KeySymbol::Character('.') => {
                self.show_hidden = !self.show_hidden;
                self.reload_all();
            }
            KeySymbol::Character('c') | KeySymbol::Function(5) => self.copy(),
            KeySymbol::Character('n') | KeySymbol::Function(7) => {
                self.dialog = Some(Dialog::NewDirectory(String::new()));
            }
            KeySymbol::Character('d') | KeySymbol::Delete | KeySymbol::Function(8) => {
                if let Some(path) = self.panes[self.active].selected_path() {
                    self.dialog = Some(Dialog::Confirm(Pending::Delete(path)));
                }
            }
            _ => {}
        }
        Flow::Continue
    }

    fn dialog_key(&mut self, key: KeySymbol) {
        match self.dialog.take() {
            Some(Dialog::Confirm(pending)) => {
                if key == KeySymbol::Character('y') || key == KeySymbol::Character('Y') {
                    self.apply(pending);
                } else {
                    self.status = "cancelled".into();
                }
            }
            Some(Dialog::NewDirectory(mut name)) => match key {
                KeySymbol::Enter => self.make_directory(&name),
                KeySymbol::Escape => self.status = "cancelled".into(),
                KeySymbol::Backspace => {
                    name.pop();
                    self.dialog = Some(Dialog::NewDirectory(name));
                }
                KeySymbol::Character(c) => {
                    name.push(c);
                    self.dialog = Some(Dialog::NewDirectory(name));
                }
                _ => self.dialog = Some(Dialog::NewDirectory(name)),
            },
            None => {}
        }
    }

    fn open(&mut self) {
        let pane = &mut self.panes[self.active];
        let Some(entry) = pane.selected().cloned() else {
            return;
        };
        if !entry.is_dir {
            return;
        }
        let target = pane.dir.join(&entry.name);
        let previous = std::mem::replace(&mut pane.dir, target);
        pane.list.select(Some(0));
        if let Err(error) = pane.reload(self.show_hidden, None) {
            self.status = format!("cannot open {}: {error}", entry.name);
            pane.dir = previous;
            let _ = pane.reload(self.show_hidden, Some(&entry.name));
        }
    }

    fn parent(&mut self) {
        let show_hidden = self.show_hidden;
        let pane = &mut self.panes[self.active];
        let Some(parent) = pane.dir.parent().map(Path::to_path_buf) else {
            return;
        };
        // Select the directory we came from.
        let came_from = pane
            .dir
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        pane.dir = parent;
        if let Err(error) = pane.reload(show_hidden, came_from.as_deref()) {
            self.status = format!("cannot open the parent: {error}");
        }
    }

    /// Copy the selected file into the other pane's directory, asking first
    /// when that would replace a file.
    fn copy(&mut self) {
        let Some(entry) = self.panes[self.active].selected().cloned() else {
            return;
        };
        if entry.is_dir {
            self.status = "only files can be copied".into();
            return;
        }
        let from = self.panes[self.active].dir.join(&entry.name);
        let to = self.panes[1 - self.active].dir.join(&entry.name);
        if from == to {
            self.status = "the other pane shows the same directory".into();
        } else if to.exists() {
            self.dialog = Some(Dialog::Confirm(Pending::Overwrite { from, to }));
        } else {
            self.apply(Pending::Overwrite { from, to });
        }
    }

    fn make_directory(&mut self, name: &str) {
        let name = name.trim();
        // A plain name only: no separators, no `..`.
        let mut components = Path::new(name).components();
        let plain = matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(_)), None)
        );
        if !plain {
            self.status = format!("not a valid directory name: {name:?}");
            return;
        }
        let path = self.panes[self.active].dir.join(name);
        match fs::create_dir(&path) {
            Ok(()) => {
                self.status = format!("created {name}");
                self.reload_all();
                let show_hidden = self.show_hidden;
                let _ = self.pane().reload(show_hidden, Some(name));
            }
            Err(error) => self.status = format!("cannot create {name}: {error}"),
        }
    }

    /// Carry out a confirmed change.
    fn apply(&mut self, pending: Pending) {
        let result = match &pending {
            // Only files and empty directories: a starter should not
            // delete a tree recursively.
            Pending::Delete(path) if path.is_dir() => fs::remove_dir(path),
            Pending::Delete(path) => fs::remove_file(path),
            Pending::Overwrite { from, to } => fs::copy(from, to).map(|_| ()),
        };
        self.status = match (&pending, result) {
            (Pending::Delete(path), Ok(())) => format!("deleted {}", file_name(path)),
            (Pending::Overwrite { to, .. }, Ok(())) => format!("copied {}", file_name(to)),
            (_, Err(error)) => format!("failed: {error}"),
        };
        self.reload_all();
    }

    /// A path for a title: relative to the start directory when inside it.
    fn display_path(&self, dir: &Path) -> String {
        match dir.strip_prefix(&self.home) {
            Ok(relative) => {
                let parts: Vec<_> = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                // Forward slashes on every platform, so titles match in tests.
                std::iter::once(".".to_owned())
                    .chain(parts)
                    .collect::<Vec<_>>()
                    .join("/")
            }
            Err(_) => dir.display().to_string(),
        }
    }

    /// Paint the whole screen.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let [panes, preview, status] = Layout::vertical([
            Constraint::Fill(3),
            Constraint::Fill(2),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        let [left, right] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(panes);
        for (index, area) in [left, right].into_iter().enumerate() {
            self.draw_pane(frame, index, area);
        }
        self.draw_preview(frame, preview);
        let text = if self.status.is_empty() {
            "Tab pane  ⏎ open  ⌫ up  c copy  n new dir  d delete  . hidden  q quit"
        } else {
            &self.status
        };
        frame
            .buffer_mut()
            .set_string(status.x, status.y, text, CellStyle::new().fg(MUTED));
        self.draw_dialog(frame);
    }

    fn draw_pane(&mut self, frame: &mut Frame<'_>, index: usize, area: Rect) {
        let active = index == self.active;
        let title = self.display_path(&self.panes[index].dir);
        let border = if active { ACCENT } else { MUTED };
        let block = Block::new()
            .border(BorderType::Rounded)
            .border_style(CellStyle::new().fg(border))
            .title_text(title)
            .title_style(CellStyle::new().fg(border).bold());
        let width = usize::from(block.inner(area).width).saturating_sub(2);
        let pane = &mut self.panes[index];
        let items = pane.entries.iter().map(|entry| entry_line(entry, width));
        let highlight = if active {
            CellStyle::new().reversed()
        } else {
            CellStyle::new().bold()
        };
        let list = List::new(items)
            .block(block)
            .highlight_symbol("› ")
            .highlight_style(highlight);
        frame.render_stateful_widget(&list, area, &mut pane.list);
        if pane.entries.is_empty() {
            let inner = Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), 1);
            frame
                .buffer_mut()
                .set_string(inner.x, inner.y, "(empty)", CellStyle::new().fg(MUTED));
        }
    }

    fn draw_preview(&self, frame: &mut Frame<'_>, area: Rect) {
        let pane = &self.panes[self.active];
        let (title, body) = match pane.selected() {
            None => ("Preview".to_owned(), String::new()),
            Some(entry) => (
                entry.name.clone(),
                preview(&pane.dir.join(&entry.name), entry),
            ),
        };
        let block = Block::new()
            .border(BorderType::Rounded)
            .border_style(CellStyle::new().fg(MUTED))
            .title_text(title)
            .padding(1, 0);
        frame.render_widget(Paragraph::plain(body).block(block), area);
    }

    fn draw_dialog(&self, frame: &mut Frame<'_>) {
        let Some(dialog) = &self.dialog else {
            return;
        };
        let (title, text, color) = match dialog {
            Dialog::Confirm(Pending::Delete(path)) => (
                "Delete",
                format!(
                    "Delete {}? This cannot be undone.\n\ny delete   any other key: keep",
                    file_name(path)
                ),
                DANGER,
            ),
            Dialog::Confirm(Pending::Overwrite { to, .. }) => (
                "Replace",
                format!(
                    "Replace {} in {}?\n\ny replace   any other key: keep",
                    file_name(to),
                    self.display_path(to.parent().unwrap_or(to)),
                ),
                DANGER,
            ),
            Dialog::NewDirectory(name) => (
                "New directory",
                format!("Name: {name}\n\nEnter create   Esc cancel"),
                ACCENT,
            ),
        };
        let area = frame.area();
        let width = area.width.min(50);
        let popup = Rect::new(
            area.x + i32::from((area.width - width) / 2),
            area.y + i32::from(area.height.saturating_sub(5) / 2),
            width,
            5.min(area.height),
        );
        frame.render_widget(Clear, popup);
        let block = Block::new()
            .border(BorderType::Rounded)
            .border_style(CellStyle::new().fg(color))
            .title_text(title)
            .title_style(CellStyle::new().fg(color).bold())
            .padding(1, 0);
        frame.render_widget(Paragraph::plain(text).block(block), popup);
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// One listing row: the name (with a `/` for directories) and the size
/// right-aligned in `width` columns.
fn entry_line(entry: &Entry, width: usize) -> AttributedRichText {
    let (name, size, color) = if entry.is_dir {
        (format!("{}/", entry.name), String::new(), Some(DIRECTORY))
    } else {
        (entry.name.clone(), human_size(entry.size), None)
    };
    let gap = width
        .saturating_sub(name.chars().count() + size.chars().count())
        .max(1);
    let style = TextStyle {
        foreground: color,
        ..TextStyle::default()
    };
    AttributedRichText::new(vec![
        AttributedTextSpan::from(TextSpan::plain(name).styled(style)),
        TextSpan::plain(" ".repeat(gap)).into(),
        TextSpan::plain(size)
            .styled(TextStyle {
                foreground: Some(MUTED),
                ..TextStyle::default()
            })
            .into(),
    ])
}

/// `512 B`, `1.5 KB`, `20.0 MB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// What the preview shows for an entry: a directory's item count, the
/// start of a text file, or a note for binary files.
fn preview(path: &Path, entry: &Entry) -> String {
    if entry.is_dir {
        return match fs::read_dir(path) {
            Ok(items) => format!("Directory with {} items", items.count()),
            Err(error) => format!("Cannot read: {error}"),
        };
    }
    let mut bytes = Vec::new();
    let read =
        fs::File::open(path).and_then(|file| file.take(PREVIEW_BYTES).read_to_end(&mut bytes));
    if let Err(error) = read {
        return format!("Cannot read: {error}");
    }
    if bytes.contains(&0) {
        return format!("Binary file, {}", human_size(entry.size));
    }
    String::from_utf8_lossy(&bytes)
        .replace('\t', "    ")
        .replace('\r', "")
}

/// The event loop: draw, wait for an event, apply it.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
pub fn run(terminal: &mut ImmediateTerminal, app: &mut App) -> Result<(), Error> {
    loop {
        terminal.draw(|frame| app.draw(frame))?;
        let event = terminal.next_event(Duration::from_secs(1))?;
        if app.update(event) == Flow::Quit {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(20 * 1024 * 1024), "20.0 MB");
    }
}
