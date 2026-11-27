//! Lightweight lexical highlighting for the editor.

use std::ops::Range;

use serde::Deserialize;

use crate::{Color, TextStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorSyntax {
    Rust,
    Json,
}

impl EditorSyntax {
    pub(crate) fn highlights(self, text: &str) -> Vec<(Range<usize>, TextStyle)> {
        let mut spans = Vec::new();
        let mut chars = text.char_indices().peekable();
        while let Some((start, ch)) = chars.next() {
            let color = match ch {
                '/' if self == Self::Rust && chars.next_if(|&(_, ch)| ch == '/').is_some() => {
                    while chars.next_if(|&(_, ch)| ch != '\n').is_some() {}
                    Some(Color::Indexed(8))
                }
                '/' if self == Self::Rust && chars.next_if(|&(_, ch)| ch == '*').is_some() => {
                    let mut depth = 1usize;
                    while let Some((_, ch)) = chars.next() {
                        if ch == '*' && chars.next_if(|&(_, next)| next == '/').is_some() {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        } else if ch == '/' && chars.next_if(|&(_, next)| next == '*').is_some() {
                            depth += 1;
                        }
                    }
                    Some(Color::Indexed(8))
                }
                '"' => {
                    while let Some((_, ch)) = chars.next() {
                        if ch == '"' {
                            break;
                        }
                        if ch == '\\' {
                            chars.next();
                        }
                    }
                    Some(Color::Indexed(2))
                }
                '0'..='9' => {
                    while chars
                        .next_if(|&(_, ch)| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_'))
                        .is_some()
                    {}
                    Some(Color::Indexed(3))
                }
                ch if ch.is_alphabetic() || ch == '_' => {
                    while chars
                        .next_if(|&(_, ch)| ch.is_alphanumeric() || ch == '_')
                        .is_some()
                    {}
                    let end = chars.peek().map_or(text.len(), |&(index, _)| index);
                    self.keyword(&text[start..end]).then_some(Color::Indexed(5))
                }
                _ => None,
            };
            if let Some(color) = color {
                let end = chars.peek().map_or(text.len(), |&(index, _)| index);
                spans.push((
                    start..end,
                    TextStyle {
                        foreground: Some(color),
                        ..TextStyle::default()
                    },
                ));
            }
        }
        spans
    }

    fn keyword(self, word: &str) -> bool {
        match self {
            Self::Json => matches!(word, "true" | "false" | "null"),
            Self::Rust => matches!(
                word,
                "as" | "async"
                    | "await"
                    | "break"
                    | "const"
                    | "continue"
                    | "crate"
                    | "dyn"
                    | "else"
                    | "enum"
                    | "extern"
                    | "false"
                    | "fn"
                    | "for"
                    | "if"
                    | "impl"
                    | "in"
                    | "let"
                    | "loop"
                    | "match"
                    | "mod"
                    | "move"
                    | "mut"
                    | "pub"
                    | "ref"
                    | "return"
                    | "self"
                    | "Self"
                    | "static"
                    | "struct"
                    | "super"
                    | "trait"
                    | "true"
                    | "type"
                    | "unsafe"
                    | "use"
                    | "where"
                    | "while"
            ),
        }
    }
}
