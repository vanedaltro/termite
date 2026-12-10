//! Transport-independent input for interactive workspaces.

// The basic `Input` model is deprecated since 0.6 and still served here until 0.7 removes it.
#![allow(deprecated)]

use serde::{Deserialize, Serialize};

use crate::{Event, Input, Key, Size};

/// Optional terminal reporting modes. Enabling one requests reports from the emulator.
///
/// New modes may be added in a minor release, so build the value from
/// [`InputModes::NONE`], [`InputModes::ALL`] or `Default` and the `with_*`
/// setters rather than a struct literal:
///
/// ```
/// use termite::InputModes;
///
/// let modes = InputModes::NONE.with_mouse(true).with_paste(true);
/// assert!(modes.mouse && !modes.focus);
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct InputModes {
    /// Report pointer presses, releases, drags, motion and wheel turns.
    pub mouse: bool,
    /// Report pasted text as one paste (bracketed paste).
    pub paste: bool,
    /// Report when the terminal window gains or loses focus.
    pub focus: bool,
    /// Report key repeats and releases as well as presses.
    pub key_phases: bool,
}

impl InputModes {
    /// No reporting mode enabled, the default.
    pub const NONE: Self = Self {
        mouse: false,
        paste: false,
        focus: false,
        key_phases: false,
    };

    /// Every reporting mode enabled.
    pub const ALL: Self = Self {
        mouse: true,
        paste: true,
        focus: true,
        key_phases: true,
    };

    /// Request pointer reports or not.
    pub const fn with_mouse(mut self, enabled: bool) -> Self {
        self.mouse = enabled;
        self
    }

    /// Request bracketed paste or not.
    pub const fn with_paste(mut self, enabled: bool) -> Self {
        self.paste = enabled;
        self
    }

    /// Request terminal focus reports or not.
    pub const fn with_focus(mut self, enabled: bool) -> Self {
        self.focus = enabled;
        self
    }

    /// Request key repeat and release reports or not.
    pub const fn with_key_phases(mut self, enabled: bool) -> Self {
        self.key_phases = enabled;
        self
    }

    pub(crate) fn accepts(self, event: &InteractionInput) -> bool {
        match event {
            InteractionInput::Pointer { .. } => self.mouse,
            InteractionInput::Paste { .. } => self.paste,
            InteractionInput::TerminalFocus { .. } => self.focus,
            InteractionInput::Key { phase, .. } => *phase == KeyPhase::Press || self.key_phases,
            _ => true,
        }
    }
}

/// The modifier keys held during a key or pointer input.
///
/// New modifiers (such as the Caps Lock and Num Lock states) may be added in
/// a minor release, so build the value from the constants and the `with_*`
/// setters rather than a struct literal:
///
/// ```
/// use termite::Modifiers;
///
/// let modifiers = Modifiers::CONTROL.with_shift(true);
/// assert!(modifiers.control && modifiers.shift && !modifiers.alt);
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct Modifiers {
    /// A Shift key is held.
    pub shift: bool,
    /// A Control key is held.
    pub control: bool,
    /// An Alt (Option) key is held.
    pub alt: bool,
    /// A Super (Windows, Command) key is held.
    pub super_key: bool,
    /// A Hyper key is held.
    pub hyper: bool,
    /// A Meta key is held.
    pub meta: bool,
}

impl Modifiers {
    /// No modifier held, the default.
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
        super_key: false,
        hyper: false,
        meta: false,
    };
    /// Only Shift held.
    pub const SHIFT: Self = Self::NONE.with_shift(true);
    /// Only Control held.
    pub const CONTROL: Self = Self::NONE.with_control(true);
    /// Only Alt held.
    pub const ALT: Self = Self::NONE.with_alt(true);
    /// Only Super held.
    pub const SUPER: Self = Self::NONE.with_super_key(true);

    /// Hold Shift or not.
    pub const fn with_shift(mut self, held: bool) -> Self {
        self.shift = held;
        self
    }

    /// Hold Control or not.
    pub const fn with_control(mut self, held: bool) -> Self {
        self.control = held;
        self
    }

    /// Hold Alt or not.
    pub const fn with_alt(mut self, held: bool) -> Self {
        self.alt = held;
        self
    }

    /// Hold Super or not.
    pub const fn with_super_key(mut self, held: bool) -> Self {
        self.super_key = held;
        self
    }

    /// Hold Hyper or not.
    pub const fn with_hyper(mut self, held: bool) -> Self {
        self.hyper = held;
        self
    }

    /// Hold Meta or not.
    pub const fn with_meta(mut self, held: bool) -> Self {
        self.meta = held;
        self
    }
}

/// A key, independent of its modifiers.
///
/// New keys may be added in a minor release, so a `match` needs a wildcard
/// arm. One without it does not compile outside the crate:
///
/// ```compile_fail,E0004
/// use termite::KeySymbol;
///
/// fn named(key: &KeySymbol) -> bool {
///     match key {
///         KeySymbol::Backspace | KeySymbol::Enter | KeySymbol::Left | KeySymbol::Right
///         | KeySymbol::Up | KeySymbol::Down | KeySymbol::Home | KeySymbol::End
///         | KeySymbol::PageUp | KeySymbol::PageDown | KeySymbol::Tab | KeySymbol::Delete
///         | KeySymbol::Insert | KeySymbol::Null | KeySymbol::Escape | KeySymbol::CapsLock
///         | KeySymbol::ScrollLock | KeySymbol::NumLock | KeySymbol::PrintScreen
///         | KeySymbol::Pause | KeySymbol::Menu | KeySymbol::KeypadBegin => true,
///         KeySymbol::Function(_) | KeySymbol::Character(_) => false,
///         KeySymbol::Media(_) | KeySymbol::Modifier(_) => true,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum KeySymbol {
    /// Backspace.
    Backspace,
    /// Enter (Return).
    Enter,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Tab. Shift+Tab is `Tab` with [`Modifiers::shift`].
    Tab,
    /// Delete (forward delete).
    Delete,
    /// Insert.
    Insert,
    /// A function key: `Function(1)` is F1.
    Function(u8),
    /// A key that produces this character.
    Character(char),
    /// The NUL key code, which some terminals send for Ctrl+Space.
    Null,
    /// Escape.
    Escape,
    /// Caps Lock.
    CapsLock,
    /// Scroll Lock.
    ScrollLock,
    /// Num Lock.
    NumLock,
    /// Print Screen.
    PrintScreen,
    /// Pause.
    Pause,
    /// Menu (the context-menu key).
    Menu,
    /// The keypad's center key (5 without Num Lock).
    KeypadBegin,
    /// A media key, named by the terminal backend (for example `PlayPause`).
    Media(String),
    /// A modifier key pressed on its own, named by the terminal backend (for example `LeftShift`).
    Modifier(String),
}

/// Whether a key input is a press, an auto-repeat or a release.
///
/// This set is closed and stays exhaustive, so a `match` needs no wildcard
/// arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPhase {
    /// The key went down.
    Press,
    /// The key is held and the terminal reported an auto-repeat.
    Repeat,
    /// The key went up.
    Release,
}

/// Whether a live terminal's cursor follows the focused field or editor caret.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalCaret {
    /// The terminal cursor moves only to a position the application sets.
    #[default]
    Off,
    /// After each draw, the hidden terminal cursor sits on the caret cell.
    Follow,
}

/// The step of an input-method composition.
///
/// This set is closed and stays exhaustive, so a `match` needs no wildcard
/// arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComposePhase {
    /// A composition begins.
    Start,
    /// The preedit text or its caret changed.
    Update,
    /// The composed text is inserted and the composition ends.
    Commit,
    /// The composition ends without inserting anything.
    Cancel,
}

/// A pointer (mouse) button.
///
/// More buttons (such as back and forward) may be added in a minor release,
/// so a `match` needs a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PointerButton {
    /// The primary (left) button.
    Left,
    /// The middle button or wheel click.
    Middle,
    /// The secondary (right) button.
    Right,
}

/// What happened at a pointer input's cell.
///
/// New kinds may be added in a minor release, so a `match` needs a wildcard
/// arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PointerKind {
    /// A button went down.
    Down(PointerButton),
    /// A button went up.
    Up(PointerButton),
    /// The pointer moved with a button held.
    Drag(PointerButton),
    /// The pointer moved with no button held.
    Move,
    /// The wheel turned: `y` is positive downwards and `x` positive to the right, in notches.
    Wheel {
        /// Notches to the right; negative to the left.
        x: i8,
        /// Notches down; negative up.
        y: i8,
    },
}

/// One input from a terminal, a browser page or a test, before routing.
///
/// New inputs may be added in a minor release, so a `match` needs a wildcard
/// arm.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum InteractionInput {
    /// A key press, repeat or release.
    Key {
        /// The key.
        key: KeySymbol,
        /// Press, repeat or release.
        phase: KeyPhase,
        /// The modifiers held with the key.
        #[serde(default)]
        modifiers: Modifiers,
    },
    /// A pointer input at a cell.
    Pointer {
        /// The zero-based column of the cell under the pointer.
        column: u16,
        /// The zero-based row of the cell under the pointer.
        row: u16,
        /// What the pointer did.
        pointer: PointerKind,
        /// The modifiers held with the pointer input.
        #[serde(default)]
        modifiers: Modifiers,
    },
    /// Pasted text, routed to the focused text recipient.
    Paste {
        /// The pasted text.
        text: String,
    },
    /// Committed text that is not tied to one key: an input-method commit,
    /// a multi-scalar key, dictation or an emoji picker. Routed like a paste
    /// to the focused text recipient, but it never needs bracketed paste.
    Text {
        /// The committed text.
        text: String,
    },
    /// An input-method composition step for the focused field or editor.
    ///
    /// `start` begins a composition, `update` replaces the preedit text and
    /// moves its caret (a UTF-8 byte offset into `text`, the end when
    /// omitted), `commit` inserts `text` as one edit and ends the
    /// composition, and `cancel` drops the preedit.
    Compose {
        /// Which composition step this is.
        phase: ComposePhase,
        /// The preedit or committed text; empty for `start` and `cancel`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        /// The caret position as a UTF-8 byte offset into `text`; `None` puts it at the end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caret: Option<usize>,
    },
    /// The terminal window gained or lost focus.
    TerminalFocus {
        /// Whether the terminal now has focus.
        focused: bool,
    },
    /// The terminal changed size.
    Resize {
        /// The new width in cells.
        columns: u16,
        /// The new height in cells.
        rows: u16,
    },
    /// An input the runtime does not route.
    Other,
}

impl InteractionInput {
    /// A press of `key` without modifiers.
    ///
    /// ```
    /// use termite::{InteractionInput, KeySymbol, Modifiers};
    ///
    /// let tab = InteractionInput::key(KeySymbol::Tab);
    /// let back_tab = InteractionInput::key_with(KeySymbol::Tab, Modifiers::default().with_shift(true));
    /// assert_ne!(tab, back_tab);
    /// ```
    pub const fn key(key: KeySymbol) -> Self {
        Self::key_with(key, Modifiers::NONE)
    }

    /// A press of `key` with `modifiers` held.
    pub const fn key_with(key: KeySymbol, modifiers: Modifiers) -> Self {
        Self::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        }
    }

    #[allow(deprecated)]
    pub(crate) fn legacy(&self) -> Input {
        match self {
            Self::Resize { columns, rows } => Input::Resize(Size::new(*columns, *rows)),
            Self::Key {
                key,
                phase: KeyPhase::Press,
                modifiers,
            } => match key {
                KeySymbol::Tab if modifiers.shift => Input::BackTab,
                KeySymbol::Tab => Input::Tab,
                KeySymbol::Enter => Input::Enter,
                KeySymbol::Escape => Input::Escape,
                KeySymbol::Character('c') if modifiers.control => Input::Interrupt,
                _ => Input::Other,
            },
            _ => Input::Other,
        }
    }
}

#[allow(deprecated)]
impl From<Input> for InteractionInput {
    fn from(value: Input) -> Self {
        let mut modifiers = Modifiers::default();
        let key = match value {
            Input::Tab => KeySymbol::Tab,
            Input::BackTab => {
                modifiers.shift = true;
                KeySymbol::Tab
            }
            Input::Enter => KeySymbol::Enter,
            Input::Escape => KeySymbol::Escape,
            Input::Interrupt => {
                modifiers.control = true;
                KeySymbol::Character('c')
            }
            Input::Resize(size) => {
                return Self::Resize {
                    columns: size.columns,
                    rows: size.rows,
                };
            }
            Input::Pointer { column, row } => {
                return Self::Pointer {
                    column,
                    row,
                    pointer: PointerKind::Move,
                    modifiers,
                };
            }
            Input::Other => return Self::Other,
        };
        Self::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        }
    }
}

/// The original input, delivery target and semantic outcome from one dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedInput {
    /// The input as it arrived.
    pub input: InteractionInput,
    /// The key of the component that received it, if any.
    pub target: Option<Key>,
    /// The semantic event the dispatch produced.
    pub outcome: Event,
}

/// A completed pointer click and its place in a chain of consecutive clicks.
///
/// A chain continues while the same button completes clicks on the same mounted
/// component and release cell within the session's click interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PointerClick {
    /// The mounted component that was clicked.
    pub component: crate::ComponentId,
    /// The button that clicked.
    pub button: PointerButton,
    /// The column of the release cell.
    pub column: u16,
    /// The row of the release cell.
    pub row: u16,
    /// The modifiers held at release.
    pub modifiers: Modifiers,
    /// The click's position in its chain: 1 for a single click, 2 for a double click, and so on.
    pub count: u32,
}

/// A pointer crossed the boundary of a mounted component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PointerBoundary {
    /// The pointer left a component.
    Leave {
        /// The component.
        component: crate::ComponentId,
    },
    /// The pointer entered a component.
    Enter {
        /// The component.
        component: crate::ComponentId,
    },
}
