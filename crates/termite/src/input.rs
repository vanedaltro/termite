//! Transport-independent input for interactive workspaces.

use serde::{Deserialize, Serialize};

use crate::{Event, Input, Key, Size};

/// Optional terminal reporting modes. Enabling one requests reports from the emulator.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputModes {
    pub mouse: bool,
    pub paste: bool,
    pub focus: bool,
    pub key_phases: bool,
}

impl InputModes {
    pub const ALL: Self = Self {
        mouse: true,
        paste: true,
        focus: true,
        key_phases: true,
    };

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

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub super_key: bool,
    pub hyper: bool,
    pub meta: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeySymbol {
    Backspace,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Tab,
    Delete,
    Insert,
    Function(u8),
    Character(char),
    Null,
    Escape,
    CapsLock,
    ScrollLock,
    NumLock,
    PrintScreen,
    Pause,
    Menu,
    KeypadBegin,
    Media(String),
    Modifier(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPhase {
    Press,
    Repeat,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComposePhase {
    Start,
    Update,
    Commit,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerButton {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerKind {
    Down(PointerButton),
    Up(PointerButton),
    Drag(PointerButton),
    Move,
    Wheel { x: i8, y: i8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InteractionInput {
    Key {
        key: KeySymbol,
        phase: KeyPhase,
        #[serde(default)]
        modifiers: Modifiers,
    },
    Pointer {
        column: u16,
        row: u16,
        pointer: PointerKind,
        #[serde(default)]
        modifiers: Modifiers,
    },
    Paste {
        text: String,
    },
    /// Committed text that is not tied to one key: an input-method commit,
    /// a multi-scalar key, dictation or an emoji picker. Routed like a paste
    /// to the focused text recipient, but it never needs bracketed paste.
    Text {
        text: String,
    },
    /// An input-method composition step for the focused field or editor.
    ///
    /// `start` begins a composition, `update` replaces the preedit text and
    /// moves its caret (a UTF-8 byte offset into `text`, the end when
    /// omitted), `commit` inserts `text` as one edit and ends the
    /// composition, and `cancel` drops the preedit.
    Compose {
        phase: ComposePhase,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caret: Option<usize>,
    },
    TerminalFocus {
        focused: bool,
    },
    Resize {
        columns: u16,
        rows: u16,
    },
    Other,
}

impl InteractionInput {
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
    pub input: InteractionInput,
    pub target: Option<Key>,
    pub outcome: Event,
}

/// A completed pointer click and its place in a chain of consecutive clicks.
///
/// A chain continues while the same button completes clicks on the same mounted
/// component and release cell within the session's click interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PointerClick {
    pub component: crate::ComponentId,
    pub button: PointerButton,
    pub column: u16,
    pub row: u16,
    pub modifiers: Modifiers,
    pub count: u32,
}

/// A pointer crossed the boundary of a mounted component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PointerBoundary {
    Leave { component: crate::ComponentId },
    Enter { component: crate::ComponentId },
}
