//! The session `bidi` setting: whether layout reorders bidirectional text
//! into visual order, and the explicit bidi mode (BDSM) of live terminals.
//!
//! Reordering is opt-in, so the default (`off`) paints every text in logical
//! order exactly as before. [`Session::set_bidi`], the `bidi` protocol
//! request and, for live sessions, the `TERMITE_BIDI` environment variable
//! turn it on. Paragraph direction comes from the `direction` style
//! property ([`TextDirection`]); fields and editors also follow the
//! `caret_movement` option ([`CaretMovement`]).

use std::cell::Cell;

use crate::{Error, Session};

#[allow(deprecated)]
pub use termite_render::bidi::Direction;
pub use termite_render::bidi::{Bidi, TextDirection};

/// The environment variable a live session reads its bidi setting from.
pub const BIDI_ENV: &str = "TERMITE_BIDI";

/// Whether a session reorders bidirectional text.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BidiMode {
    /// Paint logical order and leave any reordering to the terminal (the
    /// default; output is unchanged).
    #[default]
    Off,
    /// Reorder every line with right-to-left text. A live terminal is asked
    /// for explicit bidi mode, so terminals that implement the Terminal BiDi
    /// proposal (VTE, mlterm) do not reorder again.
    On,
    /// Reorder like `on`, except in Konsole (`KONSOLE_VERSION`), which
    /// reorders by its own setting and ignores the explicit mode request.
    Auto,
}

impl BidiMode {
    /// The protocol and environment name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Auto => "auto",
        }
    }

    /// The mode with a protocol or environment name.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Off, Self::On, Self::Auto]
            .into_iter()
            .find(|mode| mode.name() == name)
    }
}

/// How Left and Right move the caret of a field or editor on a line with
/// right-to-left text while the session reorders.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CaretMovement {
    /// Left moves one cell left on screen and Right one cell right (the
    /// default, the convention of GTK, Cocoa and Windows edit controls).
    #[default]
    Visual,
    /// Left moves to the logically previous cluster and Right to the next.
    Logical,
}

/// The bidi state a session reports.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct BidiState {
    /// The requested mode.
    pub mode: BidiMode,
    /// Whether layout reorders lines with right-to-left text.
    pub reorders: bool,
    /// Whether the live terminal was asked for explicit bidi mode.
    pub explicit_mode: bool,
}

/// BDSM, ECMA-48 mode 8: `CSI 8 h` (implicit, the terminal reorders) or
/// `CSI 8 l` (explicit, it does not).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) const fn bdsm(implicit: bool) -> &'static [u8] {
    if implicit { b"\x1b[8h" } else { b"\x1b[8l" }
}

std::thread_local! {
    static SESSION_REORDERS: Cell<bool> = const { Cell::new(false) };
}

/// Whether the session painting or routing on this thread reorders.
pub(crate) fn session_reorders() -> bool {
    SESSION_REORDERS.with(Cell::get)
}

/// Run `scope` with the session's reordering active on this thread.
pub(crate) fn with_session_reorders<T>(reorders: bool, scope: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SESSION_REORDERS.with(|active| active.set(self.0));
        }
    }
    let _restore = Restore(SESSION_REORDERS.with(|active| active.replace(reorders)));
    scope()
}

/// The bidi context of text with `direction` in the session on this thread.
pub(crate) fn context(direction: TextDirection) -> Bidi {
    Bidi::new(session_reorders(), direction)
}

impl Session {
    /// Choose whether layout reorders bidirectional text (UAX #9) and
    /// return the resulting state.
    ///
    /// While the session reorders, every label, rich text, button, table
    /// cell, field and editor line with right-to-left text is shown in
    /// visual order, `start` and `end` alignment follow the paragraph
    /// direction, and a live terminal is asked for explicit bidi mode
    /// (`CSI 8 l`, restored with `CSI 8 h` on close). Values, offsets,
    /// selections and the clipboard stay in logical order.
    pub fn set_bidi(&mut self, mode: BidiMode) -> Result<BidiState, Error> {
        self.ensure_open()?;
        let before = self.bidi_reorders();
        self.bidi = mode;
        let reorders = self.bidi_reorders();
        if let crate::Mode::Live(terminal) | crate::Mode::Suspended(terminal) = &mut self.mode {
            terminal.set_explicit_bidi(reorders)?;
        }
        if before != reorders {
            self.invalidate(crate::Invalidation::Layout);
        }
        self.bidi_state()
    }

    /// The session's bidi setting and whether it reorders.
    pub fn bidi_state(&self) -> Result<BidiState, Error> {
        self.ensure_open()?;
        let reorders = self.bidi_reorders();
        Ok(BidiState {
            mode: self.bidi,
            reorders,
            explicit_mode: reorders
                && matches!(self.mode, crate::Mode::Live(_) | crate::Mode::Suspended(_)),
        })
    }

    pub(crate) fn bidi_reorders(&self) -> bool {
        match self.bidi {
            BidiMode::Off => false,
            BidiMode::On => true,
            BidiMode::Auto => !(matches!(self.mode, crate::Mode::Live(_)) && self.konsole),
        }
    }

    /// Apply `TERMITE_BIDI` (`off`, `on` or `auto`) to a newly opened live
    /// session. An invalid value is ignored, so a typo never stops an
    /// application from starting.
    pub(crate) fn apply_bidi_environment(&mut self) -> Result<(), Error> {
        self.konsole = std::env::var_os("KONSOLE_VERSION").is_some_and(|value| !value.is_empty());
        let Some(mode) = std::env::var(BIDI_ENV)
            .ok()
            .and_then(|value| BidiMode::from_name(value.trim()))
        else {
            return Ok(());
        };
        if mode != BidiMode::Off {
            self.set_bidi(mode)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_bdsm_bytes() {
        for mode in [BidiMode::Off, BidiMode::On, BidiMode::Auto] {
            assert_eq!(BidiMode::from_name(mode.name()), Some(mode));
        }
        assert_eq!(BidiMode::from_name("yes"), None);
        assert_eq!(bdsm(false), b"\x1b[8l");
        assert_eq!(bdsm(true), b"\x1b[8h");
    }

    #[test]
    fn the_session_scope_nests_and_restores() {
        assert!(!session_reorders());
        with_session_reorders(true, || {
            assert!(session_reorders());
            assert_eq!(
                context(TextDirection::Rtl),
                Bidi::new(true, TextDirection::Rtl)
            );
            with_session_reorders(false, || assert!(!session_reorders()));
            assert!(session_reorders());
        });
        assert!(!session_reorders());
    }
}
