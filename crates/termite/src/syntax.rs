//! Lightweight lexical highlighting for editable and logged text.

use std::ops::Range;

use serde::Deserialize;

use crate::{Color, TextSpan, TextStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorSyntax {
    Rust,
    Json,
}

impl EditorSyntax {
    pub(crate) fn highlight_spans(self, spans: Vec<TextSpan>) -> Vec<TextSpan> {
        let text: String = spans.iter().map(|span| span.text.as_str()).collect();
        let highlights = self.highlights(&text);
        if highlights.is_empty() {
            return spans;
        }
        let mut pending = highlights.into_iter().peekable();
        let mut output = Vec::new();
        let mut start = 0;
        for span in spans {
            let end = start + span.text.len();
            let mut cursor = start;
            let mut push = |from, to, foreground| {
                if from < to {
                    output.push(TextSpan {
                        text: text[from..to].into(),
                        style: TextStyle {
                            foreground: span.style.foreground.or(foreground),
                            ..span.style
                        },
                        target: span.target.clone(),
                    });
                }
            };
            while let Some((range, style)) = pending.peek().filter(|(range, _)| range.start < end) {
                let first = cursor.max(range.start);
                let last = end.min(range.end);
                push(cursor, first, None);
                push(first, last, style.foreground);
                cursor = last;
                if range.end > end {
                    break;
                }
                pending.next();
            }
            push(cursor, end, None);
            start = end;
        }
        output
    }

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
