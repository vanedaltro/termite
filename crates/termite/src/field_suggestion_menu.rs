//! Opt-in floating suggestion menus for text fields.
//!
//! A field with a suggestion menu lists its matching candidates in a floating
//! surface under (or above) the field while it has focus. The surface reuses
//! the floating select's composition, hit testing and paint, so only the
//! candidate list, highlight and scroll offset live here.

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

/// Default number of candidate rows a suggestion menu shows before scrolling.
pub const DEFAULT_SUGGESTION_MENU_ROWS: u16 = 6;

/// Configuration of a field's floating suggestion menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSuggestionMenu {
    /// Most candidate rows shown at once. Longer lists scroll.
    #[serde(default = "default_rows")]
    pub rows: NonZeroU16,
}

fn default_rows() -> NonZeroU16 {
    NonZeroU16::new(DEFAULT_SUGGESTION_MENU_ROWS).expect("nonzero default")
}

impl Default for FieldSuggestionMenu {
    fn default() -> Self {
        Self {
            rows: default_rows(),
        }
    }
}

impl FieldSuggestionMenu {
    /// A menu showing up to [`DEFAULT_SUGGESTION_MENU_ROWS`] rows.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show at most `rows` candidates at once.
    pub fn rows(self, rows: NonZeroU16) -> Self {
        Self { rows }
    }
}

/// A snapshot of a field's suggestion menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldSuggestionMenuState {
    /// The menu is visible: the field has focus, the menu was opened and at
    /// least one candidate matches.
    pub open: bool,
    /// Index into `candidates` of the highlighted row while open.
    pub highlighted: Option<usize>,
    /// Index of the first visible candidate.
    pub scroll: usize,
    /// Candidates the menu offers for the current value, in display order.
    pub candidates: Vec<String>,
}

/// Runtime state of a configured menu, kept across equal re-submissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MenuState {
    pub(crate) config: FieldSuggestionMenu,
    /// Opened by an edit or Down; the menu shows only while candidates match.
    pub(crate) open: bool,
    pub(crate) highlight: usize,
    pub(crate) scroll: usize,
}

impl MenuState {
    pub(crate) fn new(config: FieldSuggestionMenu) -> Self {
        Self {
            config,
            open: false,
            highlight: 0,
            scroll: 0,
        }
    }

    /// Open or close the menu with the first candidate highlighted.
    pub(crate) fn reset(&mut self, open: bool) {
        self.open = open;
        self.highlight = 0;
        self.scroll = 0;
    }

    /// Keep the highlight within `count` candidates and inside `rows` visible rows.
    pub(crate) fn clamp(&mut self, count: usize, rows: usize) {
        let rows = rows.max(1);
        self.highlight = self.highlight.min(count.saturating_sub(1));
        self.scroll = self.scroll.min(count.saturating_sub(rows));
        if self.highlight < self.scroll {
            self.scroll = self.highlight;
        } else if self.highlight >= self.scroll + rows {
            self.scroll = self.highlight + 1 - rows;
        }
    }

    /// Move the highlight by one row without wrapping. Returns whether it moved.
    pub(crate) fn step(&mut self, down: bool, count: usize, rows: usize) -> bool {
        self.clamp(count, rows);
        let before = self.highlight;
        self.highlight = if down {
            (self.highlight + 1).min(count.saturating_sub(1))
        } else {
            self.highlight.saturating_sub(1)
        };
        self.clamp(count, rows);
        before != self.highlight
    }

    /// Scroll the visible rows without moving the highlight. Returns whether
    /// the offset changed.
    pub(crate) fn scroll_by(&mut self, distance: i16, count: usize, rows: usize) -> bool {
        let rows = rows.max(1);
        let before = self.scroll;
        let limit = count.saturating_sub(rows);
        let magnitude = usize::from(distance.unsigned_abs());
        self.scroll = if distance < 0 {
            self.scroll.saturating_sub(magnitude)
        } else {
            self.scroll.saturating_add(magnitude).min(limit)
        };
        before != self.scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_stays_visible_and_in_range() {
        let mut state = MenuState::new(FieldSuggestionMenu::new());
        state.reset(true);
        assert!(!state.step(false, 5, 2));
        assert!(state.step(true, 5, 2));
        assert!(state.step(true, 5, 2));
        assert_eq!((state.highlight, state.scroll), (2, 1));
        for _ in 0..4 {
            state.step(true, 5, 2);
        }
        assert_eq!((state.highlight, state.scroll), (4, 3));
        state.clamp(2, 2);
        assert_eq!((state.highlight, state.scroll), (1, 0));
        assert!(state.scroll_by(3, 9, 2));
        assert_eq!(state.scroll, 3);
        assert!(state.scroll_by(-9, 9, 2));
        assert_eq!(state.scroll, 0);
    }
}
