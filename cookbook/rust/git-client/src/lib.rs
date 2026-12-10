//! A read-only git client, in immediate mode.
//!
//! Two views share the screen layout: **Status** lists changed files and
//! **Log** lists commits; the right side shows the diff of the selection.
//! Everything comes from the `git` command line, so the app works with any
//! repository git can read, and nothing it runs changes the repository:
//! only `status`, `log`, `diff` and `show` are used, with optional locks
//! turned off so even the index is not refreshed.
//!
//! Parsing is kept apart from running git ([`parse_status`],
//! [`parse_log`]), so it is easy to test and to extend.
//!
//! The structure is the one every cookbook starter uses:
//!
//! - [`App`] holds all state. [`App::update`] applies one event and
//!   [`App::draw`] paints the whole screen; neither touches the terminal.
//! - [`run`] is the event loop the binary uses.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use termite::immediate::{
    Block, BorderType, CellStyle, Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout,
    List, ListState, Tabs,
};
use termite::{Color, Error, InteractionInput, KeyPhase, KeySymbol, Rect};

const ACCENT: Color = Color::Rgb(129, 184, 255);
const MUTED: Color = Color::Rgb(130, 152, 184);
const ADDED: Color = Color::Rgb(103, 232, 192);
const REMOVED: Color = Color::Rgb(240, 113, 120);
const HUNK: Color = Color::Rgb(199, 146, 234);
const CHANGED: Color = Color::Rgb(255, 201, 120);

/// What the loop does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

// ─── Running git ───────────────────────────────────────────────────────────

/// A repository, read through the `git` command line.
#[derive(Debug, Clone)]
pub struct Repo {
    pub dir: PathBuf,
    /// Extra environment for every git command, for example to ignore the
    /// user's configuration in tests.
    pub env: Vec<(OsString, OsString)>,
}

impl Repo {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            env: Vec::new(),
        }
    }

    /// Run a read-only git command and return its standard output.
    pub fn git(&self, args: &[&str]) -> io::Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            // Settings that change the output format, pinned so parsing
            // does not depend on the user's configuration.
            .args([
                "--no-pager",
                "-c",
                "color.ui=never",
                "-c",
                "core.quotePath=true",
            ])
            .args([
                "-c",
                "diff.noprefix=false",
                "-c",
                "diff.mnemonicPrefix=false",
            ])
            .args(args)
            // Never take the index lock, so running alongside other git
            // commands (or an editor) is safe.
            .env("GIT_OPTIONAL_LOCKS", "0")
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .output()?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(io::Error::other(message));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

// ─── Parsing ───────────────────────────────────────────────────────────────

/// The branch line of `git status --branch --porcelain`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub upstream: Option<String>,
    /// The `[ahead 1, behind 2]` part, if any.
    pub divergence: Option<String>,
}

/// One changed path. `index` and `worktree` are the two status letters
/// (`M`, `A`, `D`, `R`, `?`, ...), a space when unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStatus {
    pub index: char,
    pub worktree: char,
    pub path: String,
}

impl FileStatus {
    pub fn untracked(&self) -> bool {
        self.index == '?'
    }

    /// Only staged changes: the diff to show is `diff --cached`.
    pub fn staged_only(&self) -> bool {
        self.index != ' ' && self.worktree == ' '
    }
}

/// Parse `git status --branch --porcelain=v1`.
pub fn parse_status(text: &str) -> (Branch, Vec<FileStatus>) {
    let mut branch = Branch::default();
    let mut files = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let (names, divergence) = match rest.split_once(" [") {
                Some((names, tail)) => (names, Some(tail.trim_end_matches(']').to_owned())),
                None => (rest, None),
            };
            let (name, upstream) = match names.split_once("...") {
                Some((name, upstream)) => (name, Some(upstream.to_owned())),
                None => (names, None),
            };
            // A repository without commits reports "No commits yet on main".
            let name = name.strip_prefix("No commits yet on ").unwrap_or(name);
            branch = Branch {
                name: name.to_owned(),
                upstream,
                divergence,
            };
        } else if line.len() > 3 {
            let mut chars = line.chars();
            let index = chars.next().unwrap_or(' ');
            let worktree = chars.next().unwrap_or(' ');
            // A rename reads "old -> new"; show the new path.
            let path = line[3..]
                .rsplit(" -> ")
                .next()
                .unwrap_or_default()
                .to_owned();
            files.push(FileStatus {
                index,
                worktree,
                path,
            });
        }
    }
    (branch, files)
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

/// The `--format` that [`parse_log`] reads: fields separated by the ASCII
/// unit separator, which never appears in names or subjects.
pub const LOG_FORMAT: &str = "--format=%h%x1f%an%x1f%ad%x1f%s";

/// Parse `git log` output written with [`LOG_FORMAT`].
pub fn parse_log(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\u{1f}');
            Some(Commit {
                hash: fields.next()?.to_owned(),
                author: fields.next()?.to_owned(),
                date: fields.next()?.to_owned(),
                subject: fields.next()?.to_owned(),
            })
        })
        .collect()
}

/// The color of a diff line.
pub fn diff_style(line: &str) -> CellStyle {
    if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff ") {
        CellStyle::new().bold()
    } else if line.starts_with('+') {
        CellStyle::new().fg(ADDED)
    } else if line.starts_with('-') {
        CellStyle::new().fg(REMOVED)
    } else if line.starts_with("@@") {
        CellStyle::new().fg(HUNK)
    } else if line.starts_with("commit ") {
        CellStyle::new().fg(CHANGED).bold()
    } else if line.starts_with("index ") || line.starts_with("new file") {
        CellStyle::new().fg(MUTED)
    } else {
        CellStyle::new()
    }
}

// ─── State ─────────────────────────────────────────────────────────────────

/// Which list the left side shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Status,
    Log,
}

/// The whole state of the client.
#[derive(Debug, Clone)]
pub struct App {
    pub repo: Repo,
    pub view: View,
    pub branch: Branch,
    pub files: Vec<FileStatus>,
    pub commits: Vec<Commit>,
    status_list: ListState,
    log_list: ListState,
    /// The diff of the selection, one entry per line.
    pub diff: Vec<String>,
    /// The first diff line on screen.
    pub diff_scroll: usize,
    /// Rows the diff had when last drawn, for paging.
    diff_rows: usize,
    pub error: Option<String>,
}

impl App {
    /// Read the repository at `repo` and select the first changed file.
    pub fn new(repo: Repo) -> Self {
        let mut app = Self {
            repo,
            view: View::Status,
            branch: Branch::default(),
            files: Vec::new(),
            commits: Vec::new(),
            status_list: ListState::default().with_selected(Some(0)),
            log_list: ListState::default().with_selected(Some(0)),
            diff: Vec::new(),
            diff_scroll: 0,
            diff_rows: 10,
            error: None,
        };
        app.refresh();
        app
    }

    /// Run `status` and `log` again and reload the diff.
    pub fn refresh(&mut self) {
        self.error = None;
        match self.repo.git(&[
            "status",
            "--branch",
            "--porcelain=v1",
            "--untracked-files=all",
        ]) {
            Ok(text) => (self.branch, self.files) = parse_status(&text),
            Err(error) => self.error = Some(error.to_string()),
        }
        // A repository without commits has no log yet: not an error.
        self.commits = self
            .repo
            .git(&["log", "--max-count=500", "--date=short", LOG_FORMAT])
            .map(|text| parse_log(&text))
            .unwrap_or_default();
        self.load_diff();
    }

    fn list(&mut self) -> (&mut ListState, usize) {
        match self.view {
            View::Status => (&mut self.status_list, self.files.len()),
            View::Log => (&mut self.log_list, self.commits.len()),
        }
    }

    /// Load the diff of the selected file or commit.
    fn load_diff(&mut self) {
        self.diff_scroll = 0;
        let text = match self.view {
            View::Status => {
                let Some(file) = self.status_list.selected().and_then(|i| self.files.get(i)) else {
                    self.diff = vec!["Nothing to commit, working tree clean.".into()];
                    return;
                };
                if file.untracked() {
                    // Untracked files have no diff: show the content as added.
                    std::fs::read_to_string(self.repo.dir.join(&file.path))
                        .map(|content| {
                            let mut lines =
                                vec![format!("untracked: {}", file.path), String::new()];
                            lines.extend(content.lines().map(|line| format!("+{line}")));
                            lines.join("\n")
                        })
                        .map_err(|error| io::Error::other(error.to_string()))
                } else if file.staged_only() {
                    self.repo.git(&["diff", "--cached", "--", &file.path])
                } else {
                    self.repo.git(&["diff", "--", &file.path])
                }
            }
            View::Log => {
                let Some(commit) = self.log_list.selected().and_then(|i| self.commits.get(i))
                else {
                    self.diff = vec!["No commits yet.".into()];
                    return;
                };
                self.repo.git(&[
                    "show",
                    "--stat",
                    "--patch",
                    "--date=short",
                    "--format=commit %H%nAuthor: %an%nDate:   %ad%n%n    %s%n",
                    &commit.hash,
                ])
            }
        };
        self.diff = match text {
            Ok(text) => text
                .lines()
                .map(|line| line.replace('\t', "    "))
                .collect(),
            Err(error) => vec![format!("git failed: {error}")],
        };
    }

    /// Apply one event. `None` (a timed-out wait) changes nothing.
    pub fn update(&mut self, event: Option<ImmediateEvent>) -> Flow {
        let Some(ImmediateEvent::Input(InteractionInput::Key { key, phase, .. })) = event else {
            return Flow::Continue;
        };
        if phase == KeyPhase::Release {
            return Flow::Continue;
        }
        let page = self.diff_rows.max(1);
        match key {
            KeySymbol::Character('q') | KeySymbol::Escape => return Flow::Quit,
            KeySymbol::Tab => {
                self.view = match self.view {
                    View::Status => View::Log,
                    View::Log => View::Status,
                };
                self.load_diff();
            }
            KeySymbol::Character('1') => {
                self.view = View::Status;
                self.load_diff();
            }
            KeySymbol::Character('2') => {
                self.view = View::Log;
                self.load_diff();
            }
            KeySymbol::Down | KeySymbol::Character('j') => {
                let (list, len) = self.list();
                list.select_next(len);
                self.load_diff();
            }
            KeySymbol::Up | KeySymbol::Character('k') => {
                let (list, len) = self.list();
                list.select_previous(len);
                self.load_diff();
            }
            KeySymbol::PageDown | KeySymbol::Character(' ') => {
                let last = self.diff.len().saturating_sub(page);
                self.diff_scroll = (self.diff_scroll + page).min(last);
            }
            KeySymbol::PageUp => self.diff_scroll = self.diff_scroll.saturating_sub(page),
            KeySymbol::Character('r') => self.refresh(),
            _ => {}
        }
        Flow::Continue
    }

    // ─── Drawing ───────────────────────────────────────────────────────────

    /// Paint the whole screen.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let [header, body, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        self.draw_header(frame, header);
        let [list, diff] =
            Layout::horizontal([Constraint::Percentage(38), Constraint::Fill(1)]).areas(body);
        self.draw_list(frame, list);
        self.draw_diff(frame, diff);
        let hint = match &self.error {
            Some(error) => error.as_str(),
            None => "Tab view  ↑↓ select  PgUp/PgDn scroll diff  r refresh  q quit",
        };
        let style = if self.error.is_some() {
            CellStyle::new().fg(REMOVED)
        } else {
            CellStyle::new().fg(MUTED)
        };
        frame
            .buffer_mut()
            .set_string(help.x + 1, help.y, hint, style);
    }

    fn draw_header(&self, frame: &mut Frame<'_>, area: Rect) {
        let tabs = Tabs::new(["1 Status", "2 Log"])
            .select(Some(match self.view {
                View::Status => 0,
                View::Log => 1,
            }))
            .style(CellStyle::new().fg(MUTED))
            .highlight_style(CellStyle::new().fg(ACCENT).bold());
        frame.render_widget(tabs, area);
        let mut branch = format!(" {}", self.branch.name);
        if let Some(upstream) = &self.branch.upstream {
            branch.push_str(&format!(" → {upstream}"));
        }
        if let Some(divergence) = &self.branch.divergence {
            branch.push_str(&format!(" [{divergence}]"));
        }
        let width = branch.chars().count() as i32 + 1;
        let x = (area.right() - width).max(area.x + 20);
        frame
            .buffer_mut()
            .set_string(x, area.y, &branch, CellStyle::new().fg(ADDED).bold());
    }

    fn draw_list(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let (title, items): (String, Vec<String>) = match self.view {
            View::Status => (
                format!("Changes ({})", self.files.len()),
                self.files
                    .iter()
                    .map(|file| format!("{}{} {}", file.index, file.worktree, file.path))
                    .collect(),
            ),
            View::Log => (
                format!("Commits ({})", self.commits.len()),
                self.commits
                    .iter()
                    .map(|c| format!("{} {} {}", c.hash, c.date, c.subject))
                    .collect(),
            ),
        };
        let block = Block::new()
            .border(BorderType::Rounded)
            .border_style(CellStyle::new().fg(ACCENT))
            .title_text(title);
        let list = List::plain(items)
            .block(block)
            .highlight_symbol("› ")
            .highlight_style(CellStyle::new().reversed());
        let state = match self.view {
            View::Status => &mut self.status_list,
            View::Log => &mut self.log_list,
        };
        frame.render_stateful_widget(&list, area, state);
        // Color the status letters and commit hashes.
        let inner = Rect::new(
            area.x + 3,
            area.y + 1,
            area.width.saturating_sub(4),
            area.height.saturating_sub(2),
        );
        let offset = state.offset();
        let buffer = frame.buffer_mut();
        for row in 0..usize::from(inner.height) {
            let y = inner.y + row as i32;
            match self.view {
                View::Status => {
                    let Some(file) = self.files.get(offset + row) else {
                        break;
                    };
                    let color = if file.untracked() {
                        MUTED
                    } else if file.staged_only() {
                        ADDED
                    } else {
                        CHANGED
                    };
                    buffer.set_style(
                        Rect::new(inner.x, y, 2, 1),
                        CellStyle::new().fg(color).bold(),
                    );
                }
                View::Log => {
                    let Some(commit) = self.commits.get(offset + row) else {
                        break;
                    };
                    let width = commit.hash.chars().count() as u16;
                    buffer.set_style(
                        Rect::new(inner.x, y, width, 1),
                        CellStyle::new().fg(CHANGED),
                    );
                }
            }
        }
    }

    fn draw_diff(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let title = match self.view {
            View::Status => "Diff",
            View::Log => "Commit",
        };
        let block = Block::new()
            .border(BorderType::Rounded)
            .border_style(CellStyle::new().fg(MUTED))
            .title_text(title)
            .padding(1, 0);
        let inner = block.inner(area);
        frame.render_widget(&block, area);
        self.diff_rows = usize::from(inner.height);
        let buffer = frame.buffer_mut();
        for (row, line) in self
            .diff
            .iter()
            .skip(self.diff_scroll)
            .take(self.diff_rows)
            .enumerate()
        {
            buffer.set_string(inner.x, inner.y + row as i32, line, diff_style(line));
        }
    }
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
    fn status_lines_and_the_branch_parse() {
        let (branch, files) = parse_status(
            "## main...origin/main [ahead 1, behind 2]\n M README.md\nA  new.txt\nR  a.txt -> b.txt\n?? scratch/\n",
        );
        assert_eq!(branch.name, "main");
        assert_eq!(branch.upstream.as_deref(), Some("origin/main"));
        assert_eq!(branch.divergence.as_deref(), Some("ahead 1, behind 2"));
        let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["README.md", "new.txt", "b.txt", "scratch/"]);
        assert!(files[1].staged_only() && !files[0].staged_only() && files[3].untracked());
        assert_eq!(parse_status("## No commits yet on main\n").0.name, "main");
    }

    #[test]
    fn log_lines_parse() {
        let commits = parse_log("abc1234\u{1f}Ada\u{1f}2026-01-01\u{1f}Fix: a | b\nbroken\n");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].subject, "Fix: a | b");
    }
}
