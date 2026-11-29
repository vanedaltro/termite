//! Structural widgets shared by application shells.

use crate::{
    ActionId, KeyBinding, KeySymbol, RichText, TextOverflow, TextSpan, TextStyle, TextTarget,
};

pub(crate) struct KeyHint {
    text: String,
    action: ActionId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chrome {
    Header,
    Footer,
    KeyPanel { rows: u16 },
    HelpPanel { rows: u16 },
    Separator,
    Placeholder(String),
    Digits(i64),
    Welcome { title: String, subtitle: String },
}

impl Chrome {
    pub(crate) fn rows(&self) -> u16 {
        match self {
            Self::KeyPanel { rows } | Self::HelpPanel { rows } => *rows,
            Self::Digits(_) => 3,
            Self::Welcome { .. } => 2,
            _ => 1,
        }
    }

    pub(crate) fn display(
        &self,
        width: u16,
        title: &str,
        subtitle: &str,
        hints: &[KeyHint],
    ) -> RichText {
        let bold = TextStyle {
            bold: Some(true),
            ..TextStyle::default()
        };
        let spans = match self {
            Self::Header => {
                let mut spans = vec![TextSpan::plain(title).styled(bold)];
                if !subtitle.is_empty() {
                    spans.push(TextSpan::plain(format!(" — {subtitle}")).styled(TextStyle {
                        bold: Some(false),
                        ..TextStyle::default()
                    }));
                }
                spans
            }
            Self::Footer => {
                let mut spans = Vec::new();
                for hint in hints {
                    if !spans.is_empty() {
                        spans.push(TextSpan::plain("  "));
                    }
                    spans.push(
                        TextSpan::plain(&hint.text).targeted(TextTarget::Action(hint.action)),
                    );
                }
                spans
            }
            Self::KeyPanel { .. } | Self::HelpPanel { .. } => {
                let lines: Vec<_> = hints.iter().map(|hint| hint.text.as_str()).collect();
                vec![TextSpan::plain(lines.join("\n"))]
            }
            Self::Separator => vec![TextSpan::plain("─".repeat(usize::from(width)))],
            Self::Placeholder(text) => vec![TextSpan::plain(text).styled(TextStyle {
                foreground: Some(crate::Color::Indexed(8)),
                ..TextStyle::default()
            })],
            Self::Digits(value) => vec![TextSpan::plain(digits(*value)).styled(bold)],
            Self::Welcome { title, subtitle } => vec![
                TextSpan::plain(title).styled(bold),
                TextSpan::plain("\n"),
                TextSpan::plain(subtitle),
            ],
        };
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(self.rows()),
            ..RichText::default()
        }
    }
}

pub(crate) fn format_hints(bindings: &[KeyBinding]) -> Vec<KeyHint> {
    let mut output = Vec::new();
    for binding in bindings.iter().filter(|binding| !binding.label.is_empty()) {
        let modifiers = binding.shortcut.modifiers;
        let mut chord = String::new();
        for (enabled, prefix) in [
            (modifiers.control, "Ctrl+"),
            (modifiers.alt, "Alt+"),
            (modifiers.shift, "Shift+"),
            (modifiers.super_key, "Super+"),
            (modifiers.hyper, "Hyper+"),
            (modifiers.meta, "Meta+"),
        ] {
            if enabled {
                chord.push_str(prefix);
            }
        }
        let key = match &binding.shortcut.key {
            KeySymbol::Character(' ') => "Space".to_owned(),
            KeySymbol::Character(ch) => ch.to_string(),
            KeySymbol::Function(number) => format!("F{number}"),
            other => format!("{other:?}"),
        };
        chord.push_str(&key);
        output.push(KeyHint {
            text: format!("{chord} {}", binding.label),
            action: binding.action,
        });
    }
    output
}

fn digits(value: i64) -> String {
    const GLYPHS: [[&str; 3]; 11] = [
        ["┌─┐", "│ │", "└─┘"],
        [" ╷ ", " │ ", " ╵ "],
        ["╶─┐", "┌─┘", "└─╴"],
        ["╶─┐", " ─┤", "╶─┘"],
        ["╷ ╷", "└─┤", "  ╵"],
        ["┌─╴", "└─┐", "╶─┘"],
        ["┌─╴", "├─┐", "└─┘"],
        ["╶─┐", "  │", "  ╵"],
        ["┌─┐", "├─┤", "└─┘"],
        ["┌─┐", "└─┤", "╶─┘"],
        ["   ", "───", "   "],
    ];
    let source = value.to_string();
    let lines: Vec<String> = (0..3)
        .map(|row| {
            source
                .bytes()
                .map(|byte| {
                    let index = if byte == b'-' {
                        10
                    } else {
                        usize::from(byte - b'0')
                    };
                    GLYPHS[index][row]
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    lines.join("\n")
}
