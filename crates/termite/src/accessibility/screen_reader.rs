//! The terminal screen-reader mode: a linear transcript of the semantic tree.
//!
//! Screen readers that read a terminal (Orca, NVDA, JAWS, VoiceOver, Speakup,
//! BRLTTY) all handle one thing well: plain lines appended in the normal
//! screen buffer with the cursor after the newest line. In this mode a
//! session writes exactly that instead of painting cells: the screen outline
//! when a screen opens or changes, one line per focus move, one line per
//! value or state change of the focused item, and one line per
//! announcement, prefixed with `Alert:` when it is assertive. Three review
//! bindings reread the focused item, the screen outline and the recent
//! announcements.
//!
//! Lines reach an [`AnnouncementSink`]: the live terminal by default, or a
//! sink the application installs with
//! [`Session::set_announcement_sink`](crate::Session::set_announcement_sink).

use std::{collections::VecDeque, io, time::Duration};

use serde::{Deserialize, Serialize};

use super::{
    AccessibilityEvent, AccessibilityTree, Announcement, Consumer, History, Politeness, Role, text,
};
use crate::{
    ActionId, BindingRegistration, BindingScope, Error, KeyBinding, KeySymbol, Modifiers, Session,
    Shortcut,
};

/// The environment variable that turns the screen-reader mode on for an
/// application that samples the environment: `1`, `true`, `yes` or `on`.
pub const SCREEN_READER_ENV: &str = "TERMITE_SCREEN_READER";

/// The environment variable with a comma-separated list of accessibility
/// preferences: `screen-reader` and `reduced-motion` are read here; other
/// entries are ignored.
pub const ACCESSIBILITY_ENV: &str = "TERMITE_ACCESSIBILITY";

/// The action of the review binding that rereads the focused item with its
/// description. Bind another chord to it in any scope to add a key.
pub const REVIEW_FOCUS_ACTION: ActionId = u64::MAX - 2;
/// The action of the review binding that writes the screen outline again.
pub const REVIEW_SCREEN_ACTION: ActionId = u64::MAX - 1;
/// The action of the review binding that replays the recent announcements.
pub const REVIEW_ANNOUNCEMENTS_ACTION: ActionId = u64::MAX;

/// The keymap identifiers of the three review bindings, so a
/// [`Keymap`](crate::Keymap) can move them to other chords.
pub const REVIEW_FOCUS_BINDING: &str = "screen-reader.reread-focus";
/// The keymap identifier of the review binding that writes the screen outline again.
pub const REVIEW_SCREEN_BINDING: &str = "screen-reader.read-screen";
/// The keymap identifier of the review binding that replays the recent announcements.
pub const REVIEW_ANNOUNCEMENTS_BINDING: &str = "screen-reader.replay-announcements";

/// How many announcements the replay review key reads.
pub const REVIEW_ANNOUNCEMENTS: usize = 10;

/// How many transcript lines a session keeps for
/// [`Session::take_screen_reader_lines`] before dropping the oldest.
const RETAINED_LINES: usize = 1024;

/// Accessibility options of a session, chosen when it opens.
///
/// Everything is off by default. [`AccessibilityOptions::from_environment`]
/// samples `TERMITE_SCREEN_READER` and `TERMITE_ACCESSIBILITY`; the session
/// never reads them otherwise.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct AccessibilityOptions {
    /// Write a linear transcript for screen readers instead of painting
    /// cells. Reduced motion stays on while it is active.
    pub screen_reader: bool,
    /// Start with reduced motion on. The application can turn it off unless
    /// the screen-reader mode is active.
    pub reduced_motion: bool,
    /// Also apply the preferences of `TERMITE_SCREEN_READER` and
    /// `TERMITE_ACCESSIBILITY` when the session opens. This is how the scene
    /// protocol opts in to the environment.
    pub environment: bool,
}

impl AccessibilityOptions {
    /// No accessibility options.
    pub fn new() -> Self {
        Self::default()
    }

    /// The preferences the environment asks for: the screen-reader mode when
    /// `TERMITE_SCREEN_READER` is `1`, `true`, `yes` or `on`, or when
    /// `TERMITE_ACCESSIBILITY` lists `screen-reader`; reduced motion when it
    /// lists `reduced-motion`.
    pub fn from_environment() -> Self {
        Self::from_values(
            std::env::var(SCREEN_READER_ENV).ok().as_deref(),
            std::env::var(ACCESSIBILITY_ENV).ok().as_deref(),
        )
    }

    /// The preferences of the two environment values, for tests and hosts
    /// that read their configuration elsewhere.
    pub fn from_values(screen_reader: Option<&str>, accessibility: Option<&str>) -> Self {
        let mut options = Self::default();
        if let Some(value) = screen_reader {
            options.screen_reader = matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            );
        }
        for entry in accessibility.unwrap_or_default().split(',') {
            match entry.trim().to_ascii_lowercase().replace('_', "-").as_str() {
                "screen-reader" => options.screen_reader = true,
                "reduced-motion" => options.reduced_motion = true,
                _ => {}
            }
        }
        options
    }

    /// Turn the screen-reader mode on or off.
    pub fn with_screen_reader(mut self, enabled: bool) -> Self {
        self.screen_reader = enabled;
        self
    }

    /// Start with reduced motion on or off.
    pub fn with_reduced_motion(mut self, enabled: bool) -> Self {
        self.reduced_motion = enabled;
        self
    }

    /// Also apply the environment's preferences when the session opens.
    pub fn with_environment(mut self, sample: bool) -> Self {
        self.environment = sample;
        self
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// These options with the environment's preferences added when
    /// `environment` is set.
    pub(crate) fn resolved(self) -> Self {
        if !self.environment {
            return self;
        }
        let sampled = Self::from_environment();
        Self {
            screen_reader: self.screen_reader || sampled.screen_reader,
            reduced_motion: self.reduced_motion || sampled.reduced_motion,
            environment: false,
        }
    }
}

/// What a transcript line reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TranscriptKind {
    /// The screen title, the first line of an outline.
    Screen,
    /// A landmark, heading or control of the screen outline.
    Outline,
    /// The focused item.
    Focus,
    /// A changed value or state of the focused item.
    Change,
    /// A polite announcement.
    Announcement,
    /// An assertive announcement, written with the `Alert:` prefix.
    Alert,
    /// A line a review binding asked for.
    Review,
    /// Text the application inserted above an inline viewport.
    Output,
}

/// One line of the screen-reader transcript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TranscriptLine {
    /// What kind of line it is.
    pub kind: TranscriptKind,
    /// Plain text without control characters, box-drawing, block or
    /// braille glyphs.
    pub text: String,
}

impl TranscriptLine {
    pub(crate) fn new(kind: TranscriptKind, text: &str) -> Self {
        Self {
            kind,
            text: plain_line(text),
        }
    }
}

/// Where the screen-reader transcript goes.
///
/// The live terminal is the default sink. A sink installed with
/// [`Session::set_announcement_sink`](crate::Session::set_announcement_sink)
/// replaces it, for example to speak through a speech server; assertive
/// announcements have the kind [`TranscriptKind::Alert`].
pub trait AnnouncementSink {
    /// Write one line.
    fn write_line(&mut self, line: &TranscriptLine) -> io::Result<()>;

    /// Called after the lines of one draw.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A review the user asked for with a review binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    /// Reread the focused item with its description.
    Focus,
    /// Write the screen outline again.
    Screen,
    /// Replay the recent announcements.
    Announcements,
}

impl Review {
    fn from_action(action: ActionId) -> Option<Self> {
        match action {
            REVIEW_FOCUS_ACTION => Some(Self::Focus),
            REVIEW_SCREEN_ACTION => Some(Self::Screen),
            REVIEW_ANNOUNCEMENTS_ACTION => Some(Self::Announcements),
            _ => None,
        }
    }
}

/// The default review bindings: Ctrl+Alt+R, Ctrl+Alt+S and Ctrl+Alt+N.
fn review_bindings() -> [BindingRegistration; 3] {
    let chord = |key| Shortcut {
        key: KeySymbol::Character(key),
        modifiers: Modifiers {
            control: true,
            alt: true,
            ..Modifiers::default()
        },
    };
    [
        (
            'r',
            REVIEW_FOCUS_ACTION,
            "Reread focus",
            REVIEW_FOCUS_BINDING,
        ),
        (
            's',
            REVIEW_SCREEN_ACTION,
            "Read screen",
            REVIEW_SCREEN_BINDING,
        ),
        (
            'n',
            REVIEW_ANNOUNCEMENTS_ACTION,
            "Replay announcements",
            REVIEW_ANNOUNCEMENTS_BINDING,
        ),
    ]
    .map(|(key, action, label, id)| {
        BindingRegistration::new(KeyBinding::new(chord(key), action, label).with_id(id))
    })
}

/// Whether `character` is decoration the transcript never writes:
/// box-drawing, block elements and braille patterns.
fn decorative(character: char) -> bool {
    matches!(character, '\u{2500}'..='\u{259F}' | '\u{2800}'..='\u{28FF}')
}

/// `text` as one plain line: control characters and decorative glyphs
/// become spaces, whitespace runs collapse and a comma keeps to its word.
pub(crate) fn plain_line(text: &str) -> String {
    let words: Vec<String> = text
        .chars()
        .map(|character| {
            if character.is_control() || decorative(character) {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut line = String::new();
    for word in words {
        if !line.is_empty() && !word.starts_with(',') {
            line.push(' ');
        }
        line.push_str(&word);
    }
    line
}

/// The words for one changed state of the focused item.
fn state_change(state: &str, value: &serde_json::Value) -> Option<String> {
    let on = value.as_bool();
    Some(
        match (state, on) {
            ("checked", Some(true)) => "checked",
            ("checked", Some(false)) => "not checked",
            ("checked", None) if value.as_str() == Some("mixed") => "partially checked",
            ("expanded", Some(true)) => "expanded",
            ("expanded", Some(false)) => "collapsed",
            ("selected", Some(true)) => "selected",
            ("selected", Some(false)) => "not selected",
            ("pressed", Some(true)) => "pressed",
            ("pressed", Some(false)) => "not pressed",
            ("disabled", Some(true)) => "disabled",
            ("disabled", Some(false)) => "enabled",
            ("read_only", Some(true)) => "read only",
            ("read_only", Some(false)) => "editable",
            ("required", Some(true)) => "required",
            ("required", Some(false)) => "not required",
            ("invalid", Some(true)) => "invalid",
            ("invalid", Some(false)) => "valid",
            ("busy", Some(true)) => "busy",
            ("busy", Some(false)) => "not busy",
            _ => return None,
        }
        .to_owned(),
    )
}

/// The outline of `tree` as transcript lines.
fn outline(tree: &AccessibilityTree) -> Vec<TranscriptLine> {
    text::render(tree, None)
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let kind = if index == 0 && line.starts_with("Screen:") {
                TranscriptKind::Screen
            } else if line.starts_with("Focus:") {
                TranscriptKind::Focus
            } else {
                TranscriptKind::Outline
            };
            TranscriptLine::new(kind, line)
        })
        .collect()
}

fn announcement_line(announcement: &Announcement, kind: Option<TranscriptKind>) -> TranscriptLine {
    match announcement.politeness {
        Politeness::Assertive => TranscriptLine::new(
            kind.unwrap_or(TranscriptKind::Alert),
            &format!("Alert: {}", announcement.text),
        ),
        Politeness::Polite => TranscriptLine::new(
            kind.unwrap_or(TranscriptKind::Announcement),
            &announcement.text,
        ),
    }
}

/// The state of an active screen-reader mode.
pub(crate) struct ScreenReader {
    /// The diff of successive trees, separate from an application's events
    /// consumer so neither takes the other's events.
    consumer: Consumer,
    /// The last observed tree, for the review bindings.
    tree: Option<AccessibilityTree>,
    /// The navigation revision of the last outline; a different one means a
    /// screen was pushed, popped, switched or opened as a modal.
    screen: Option<u64>,
    reviews: Vec<Review>,
    pending: Vec<TranscriptLine>,
    retained: VecDeque<TranscriptLine>,
    sink: Option<Box<dyn AnnouncementSink>>,
    /// The reduced-motion setting the application asked for, restored when
    /// the mode ends.
    pub(crate) requested_reduced_motion: bool,
}

impl ScreenReader {
    fn new(requested_reduced_motion: bool) -> Self {
        Self {
            consumer: Consumer::default(),
            tree: None,
            screen: None,
            reviews: Vec::new(),
            pending: Vec::new(),
            retained: VecDeque::new(),
            sink: None,
            requested_reduced_motion,
        }
    }

    pub(crate) fn announce(&mut self, announcement: Announcement) {
        self.consumer.announce(announcement);
    }

    /// Compare `tree` with the last one, or write the outline when the
    /// screen changed.
    fn observe(
        &mut self,
        tree: AccessibilityTree,
        screen: u64,
        now: Duration,
        history: &mut History,
    ) {
        if self.screen.is_none() && tree.nodes.len() <= 1 {
            // Nothing is submitted yet (an application measured the screen
            // before mounting): the first outline waits for content, or it
            // would describe an empty screen and the real one would only
            // ever reach the reader as focus lines.
            self.tree = Some(tree);
            return;
        }
        if self.screen != Some(screen) {
            self.screen = Some(screen);
            self.pending.extend(outline(&tree));
            self.consumer.reset(tree.clone());
        } else {
            self.consumer.observe(tree.clone(), now, history);
        }
        self.tree = Some(tree);
        self.drain();
    }

    /// Turn the queued events into lines: assertive announcements first,
    /// then the focus and change lines, then polite announcements, which
    /// wait for the line of the current key press.
    fn drain(&mut self) {
        let mut alerts = Vec::new();
        let mut changes = Vec::new();
        let mut polite = Vec::new();
        let mut focus_moved = false;
        let tree = self.tree.as_ref();
        let active = tree.and_then(|tree| tree.active.as_deref());
        while let Some(event) = self.consumer.next() {
            match event {
                AccessibilityEvent::Announcement(announcement) => {
                    let line = announcement_line(&announcement, None);
                    match announcement.politeness {
                        Politeness::Assertive => alerts.push(line),
                        Politeness::Polite => polite.push(line),
                    }
                }
                AccessibilityEvent::Focus { .. } => {
                    if let Some(line) = tree.and_then(text::focus_line) {
                        focus_moved = true;
                        changes.push(TranscriptLine::new(TranscriptKind::Focus, &line));
                    }
                }
                AccessibilityEvent::Name { id, to, .. } if Some(id.as_str()) == active => {
                    if let Some(to) = to.filter(|name| !name.is_empty()) {
                        changes.push(TranscriptLine::new(TranscriptKind::Change, &to));
                    }
                }
                AccessibilityEvent::Value { id, to, .. } if Some(id.as_str()) == active => {
                    let node = tree.and_then(|tree| tree.node(&id));
                    // The terminal reader echoes typed characters itself.
                    if node.is_some_and(|node| matches!(node.role, Role::Textbox | Role::Searchbox))
                    {
                        continue;
                    }
                    let to = to.unwrap_or_default();
                    let to = if to.is_empty() {
                        "blank".to_owned()
                    } else {
                        to
                    };
                    let line = match node.and_then(|node| node.name.as_deref()) {
                        Some(name) if !name.is_empty() && name != to => format!("{name}: {to}"),
                        _ => to,
                    };
                    changes.push(TranscriptLine::new(TranscriptKind::Change, &line));
                }
                AccessibilityEvent::State {
                    id, state, value, ..
                } if Some(id.as_str()) == active => {
                    if let Some(words) = state_change(state, &value) {
                        changes.push(TranscriptLine::new(TranscriptKind::Change, &words));
                    }
                }
                _ => {}
            }
        }
        // The focus line already carries the new item's value and states.
        if focus_moved {
            changes.retain(|line| line.kind != TranscriptKind::Change);
        }
        self.pending.extend(alerts);
        self.pending.extend(changes);
        self.pending.extend(polite);
    }

    /// The lines of one review.
    fn review(&self, review: Review, history: &History) -> Vec<TranscriptLine> {
        let tree = self.tree.as_ref();
        match review {
            Review::Focus => {
                let line = tree
                    .and_then(|tree| {
                        let focus = text::focus_line(tree)?;
                        let description = tree
                            .node(tree.active.as_deref()?)
                            .and_then(|node| node.description.as_deref())
                            .filter(|description| !description.trim().is_empty());
                        Some(match description {
                            Some(description) => format!("{focus}. {description}"),
                            None => focus,
                        })
                    })
                    .unwrap_or_else(|| "No focus".to_owned());
                vec![TranscriptLine::new(TranscriptKind::Review, &line)]
            }
            Review::Screen => tree.map(outline).unwrap_or_default(),
            Review::Announcements => {
                let entries: Vec<_> = history.entries().collect();
                let recent = &entries[entries.len().saturating_sub(REVIEW_ANNOUNCEMENTS)..];
                if recent.is_empty() {
                    return vec![TranscriptLine::new(
                        TranscriptKind::Review,
                        "No announcements",
                    )];
                }
                recent
                    .iter()
                    .map(|announcement| {
                        announcement_line(announcement, Some(TranscriptKind::Review))
                    })
                    .collect()
            }
        }
    }

    /// Take the lines to write and keep a bounded copy for
    /// [`Session::take_screen_reader_lines`].
    fn take_pending(&mut self) -> Vec<TranscriptLine> {
        let lines = std::mem::take(&mut self.pending);
        for line in &lines {
            if self.retained.len() == RETAINED_LINES {
                self.retained.pop_front();
            }
            self.retained.push_back(line.clone());
        }
        lines
    }
}

impl Session {
    /// Whether the screen-reader mode is active.
    pub fn screen_reader(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.screen_reader.is_some())
    }

    /// Turn the screen-reader mode on or off in a headless session. A live
    /// session chooses it when it opens, with
    /// [`AccessibilityOptions::screen_reader`]; changing it later is an
    /// unsupported operation.
    pub fn set_screen_reader(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        if enabled == self.screen_reader.is_some() {
            return Ok(());
        }
        if !matches!(self.mode, crate::Mode::Headless) {
            return Err(Error::UnsupportedOperation(
                "switching the screen-reader mode of a live session",
            ));
        }
        if enabled {
            self.start_screen_reader()
        } else {
            self.stop_screen_reader()
        }
    }

    pub(crate) fn start_screen_reader(&mut self) -> Result<(), Error> {
        let requested = self.reduced_motion()?;
        for registration in review_bindings() {
            self.register_binding(BindingScope::Global, registration)?;
        }
        self.screen_reader = Some(Box::new(ScreenReader::new(requested)));
        // Forced on while the mode is active; the request is kept.
        self.set_reduced_motion(requested)
    }

    fn stop_screen_reader(&mut self) -> Result<(), Error> {
        let Some(reader) = self.screen_reader.take() else {
            return Ok(());
        };
        self.shortcuts.remove_global(&[
            REVIEW_FOCUS_ACTION,
            REVIEW_SCREEN_ACTION,
            REVIEW_ANNOUNCEMENTS_ACTION,
        ]);
        self.invalidate(crate::Invalidation::Layout);
        self.set_reduced_motion(reader.requested_reduced_motion)
    }

    /// Send the transcript to `sink` instead of the terminal, or back to the
    /// terminal with `None`. Only a session in the screen-reader mode has a
    /// transcript.
    pub fn set_announcement_sink(
        &mut self,
        sink: Option<Box<dyn AnnouncementSink>>,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let reader = self
            .screen_reader
            .as_deref_mut()
            .ok_or(Error::UnsupportedOperation("screen-reader mode"))?;
        reader.sink = sink;
        Ok(())
    }

    /// Ask for a review as the review bindings do. The lines are written
    /// with the next draw.
    pub fn review(&mut self, review: Review) -> Result<(), Error> {
        self.ensure_open()?;
        let reader = self
            .screen_reader
            .as_deref_mut()
            .ok_or(Error::UnsupportedOperation("screen-reader mode"))?;
        reader.reviews.push(review);
        Ok(())
    }

    /// The transcript lines written since the previous call, oldest first,
    /// after writing what is due now. A session keeps at most the last 1024.
    pub fn take_screen_reader_lines(&mut self) -> Result<Vec<TranscriptLine>, Error> {
        self.ensure_open()?;
        if self.screen_reader.is_none() {
            return Err(Error::UnsupportedOperation("screen-reader mode"));
        }
        self.refresh_frame()?;
        self.write_screen_reader()?;
        let reader = self.screen_reader.as_deref_mut().expect("checked above");
        Ok(reader.retained.drain(..).collect())
    }

    /// Handle a review binding's action; false for any other action.
    pub(crate) fn screen_reader_action(&mut self, action: ActionId) -> bool {
        match (
            Review::from_action(action),
            self.screen_reader.as_deref_mut(),
        ) {
            (Some(review), Some(reader)) => {
                reader.reviews.push(review);
                true
            }
            _ => false,
        }
    }

    /// Observe the painted frame for the transcript.
    pub(crate) fn observe_screen_reader(&mut self) {
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        if self.screen_reader.is_none() {
            return;
        }
        let tree = super::derive::derive(self, frame);
        let now = self.scheduler.now();
        let screen = self.navigation.revision;
        let shared = self.accessibility.consumer.is_some();
        let mut scratch = History::default();
        let reader = self.screen_reader.as_deref_mut().expect("checked above");
        // An events consumer records live announcements in the history
        // already; record them once.
        let history = if shared {
            &mut scratch
        } else {
            &mut self.accessibility.history
        };
        reader.observe(tree, screen, now, history);
    }

    /// Write the screen outline again with the next draw, as after resuming.
    pub(crate) fn screen_reader_reopened(&mut self) {
        if let Some(reader) = self.screen_reader.as_deref_mut() {
            reader.screen = None;
        }
        self.invalidate(crate::Invalidation::Layout);
    }

    /// Write the lines that are due: the first outline, closed live
    /// windows, announcements and reviews.
    pub(crate) fn write_screen_reader(&mut self) -> Result<(), Error> {
        let Some(reader) = self.screen_reader.as_deref() else {
            return Ok(());
        };
        if reader.tree.is_none() || reader.screen.is_none() {
            self.observe_screen_reader();
        }
        let now = self.scheduler.now();
        let shared = self.accessibility.consumer.is_some();
        let mut scratch = History::default();
        let reader = self.screen_reader.as_deref_mut().expect("checked above");
        let history = if shared {
            &mut scratch
        } else {
            &mut self.accessibility.history
        };
        reader.consumer.flush(now, history);
        reader.drain();
        for review in std::mem::take(&mut reader.reviews) {
            let lines = reader.review(review, &self.accessibility.history);
            reader.pending.extend(lines);
        }
        let lines = reader.take_pending();
        if lines.is_empty() {
            return Ok(());
        }
        if let Some(sink) = reader.sink.as_deref_mut() {
            for line in &lines {
                sink.write_line(line)?;
            }
            sink.flush()?;
            return Ok(());
        }
        if let crate::Mode::Live(terminal) = &mut self.mode
            && let Err(error) = terminal.write_transcript(&lines)
        {
            let _ = self.close();
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_values_turn_preferences_on() {
        let none = AccessibilityOptions::from_values(None, None);
        assert_eq!(none, AccessibilityOptions::default());
        for value in ["1", "true", "YES", " on "] {
            assert!(AccessibilityOptions::from_values(Some(value), None).screen_reader);
        }
        for value in ["0", "false", "", "no"] {
            assert!(!AccessibilityOptions::from_values(Some(value), None).screen_reader);
        }
        let listed = AccessibilityOptions::from_values(
            None,
            Some("high-contrast, Reduced-Motion,screen_reader"),
        );
        assert!(listed.screen_reader && listed.reduced_motion);
        let motion = AccessibilityOptions::from_values(Some("0"), Some("reduced-motion"));
        assert!(!motion.screen_reader && motion.reduced_motion);
    }

    #[test]
    fn plain_lines_drop_controls_and_decoration() {
        assert_eq!(plain_line("a\x1b[31mb"), "a [31mb");
        assert_eq!(plain_line("┌─ Box ─┐ █▌ ⣿"), "Box");
        assert_eq!(plain_line("  two   words\n"), "two words");
        assert_eq!(plain_line("Save ⣿, 1 of 1"), "Save, 1 of 1");
    }

    #[test]
    fn options_deserialize_with_defaults() {
        let options: AccessibilityOptions =
            serde_json::from_str(r#"{"screen_reader":true}"#).unwrap();
        assert!(options.screen_reader && !options.reduced_motion && !options.environment);
        assert!(serde_json::from_str::<AccessibilityOptions>(r#"{"reader":true}"#).is_err());
    }
}
