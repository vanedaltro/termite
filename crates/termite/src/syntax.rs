//! Lightweight lexical highlighting for editable and logged text.

use std::{collections::BTreeSet, net::IpAddr, ops::Range, sync::LazyLock};

use regex::Regex;
use serde::Deserialize;

use crate::{Color, TextSpan, TextStyle};

/// A built-in editor syntax highlighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorSyntax {
    /// Rust.
    Rust,
    /// JSON.
    Json,
}

/// Built-in highlighting profiles for formatted log writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogHighlight {
    /// Repr-style values: strings, numbers, literals, URLs, addresses, paths, attributes and brackets.
    Repr,
    /// Rust.
    Rust,
    /// JSON.
    Json,
}

impl From<EditorSyntax> for LogHighlight {
    fn from(value: EditorSyntax) -> Self {
        match value {
            EditorSyntax::Rust => Self::Rust,
            EditorSyntax::Json => Self::Json,
        }
    }
}

impl LogHighlight {
    pub(crate) fn ranges(self, text: &str) -> Vec<(Range<usize>, TextStyle)> {
        match self {
            Self::Repr => repr_highlights(text),
            Self::Rust => EditorSyntax::Rust.highlights(text),
            Self::Json => EditorSyntax::Json.highlights(text),
        }
    }
}

/// A compiled regular expression and the style to use on its matches.
#[derive(Debug, Clone)]
pub struct LogHighlightRule {
    pattern: Regex,
    style: TextStyle,
}

impl LogHighlightRule {
    /// Style matches of the regular expression `pattern` with `style`.
    pub fn new(pattern: &str, style: TextStyle) -> Result<Self, crate::PatternError> {
        Ok(Self {
            pattern: Regex::new(pattern).map_err(crate::PatternError::new)?,
            style,
        })
    }
}

impl PartialEq for LogHighlightRule {
    fn eq(&self, other: &Self) -> bool {
        self.pattern.as_str() == other.pattern.as_str() && self.style == other.style
    }
}

impl Eq for LogHighlightRule {}

pub(crate) fn rule_highlights(
    rules: &[LogHighlightRule],
    text: &str,
) -> Vec<(Range<usize>, TextStyle)> {
    let mut edges = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        for matched in rule
            .pattern
            .find_iter(text)
            .filter(|matched| !matched.is_empty())
        {
            edges.push((matched.start(), true, index));
            edges.push((matched.end(), false, index));
        }
    }
    // At shared boundaries close the earlier match before opening its neighbor.
    edges.sort_unstable();
    let mut active = BTreeSet::new();
    let mut highlights = Vec::new();
    for edge in edges.windows(2) {
        let (start, opening, index) = edge[0];
        let end = edge[1].0;
        if opening {
            active.insert(index);
        } else {
            active.remove(&index);
        }
        if start < end
            && let Some(&rule) = active.first()
        {
            highlights.push((start..end, rules[rule].style));
        }
    }
    highlights
}

pub(crate) fn highlight_spans(
    spans: Vec<crate::AttributedTextSpan>,
    find: impl FnOnce(&str) -> Vec<(Range<usize>, TextStyle)>,
) -> Vec<crate::AttributedTextSpan> {
    let text: String = spans.iter().map(|span| span.span.text.as_str()).collect();
    let highlights = find(&text);
    if highlights.is_empty() {
        return spans;
    }
    let mut pending = highlights.into_iter().peekable();
    let mut output = Vec::new();
    let mut start = 0;
    for span in spans {
        let end = start + span.span.text.len();
        let mut cursor = start;
        let mut push = |from, to, style: TextStyle| {
            if from < to {
                output.push(crate::AttributedTextSpan {
                    attributes: span.attributes,
                    span: TextSpan {
                        text: text[from..to].into(),
                        style: TextStyle {
                            foreground: span.span.style.foreground.or(style.foreground),
                            background: span.span.style.background.or(style.background),
                            bold: span.span.style.bold.or(style.bold),
                        },
                        target: span.span.target.clone(),
                    },
                });
            }
        };
        while let Some((range, style)) = pending.peek().filter(|(range, _)| range.start < end) {
            let first = cursor.max(range.start);
            let last = end.min(range.end);
            push(cursor, first, TextStyle::default());
            push(first, last, *style);
            cursor = last;
            if range.end > end {
                break;
            }
            pending.next();
        }
        push(cursor, end, TextStyle::default());
        start = end;
    }
    output
}

/// A lexical token kind of the built-in Rust and JSON highlighters. Each kind
/// has a default style and an editor widget part that layers over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyntaxToken {
    Keyword,
    String,
    /// A JSON object key, the string before a `:`.
    Key,
    Number,
    Comment,
    /// Brackets and delimiters, unstyled by default.
    Punctuation,
}

impl SyntaxToken {
    pub(crate) const ALL: [Self; 6] = [
        Self::Keyword,
        Self::String,
        Self::Key,
        Self::Number,
        Self::Comment,
        Self::Punctuation,
    ];

    /// The style painted when no widget part names this token. Keys keep the
    /// string color.
    pub(crate) fn default_style(self) -> TextStyle {
        let index = match self {
            Self::Keyword => 5,
            Self::String | Self::Key => 2,
            Self::Number => 3,
            Self::Comment => 8,
            Self::Punctuation => return TextStyle::default(),
        };
        TextStyle {
            foreground: Some(Color::Indexed(index)),
            ..TextStyle::default()
        }
    }

    /// The editor widget part that layers over this token's default style.
    pub(crate) fn part(self) -> crate::parts::Part {
        use crate::parts::Part;
        match self {
            Self::Keyword => Part::SyntaxKeyword,
            Self::String => Part::SyntaxString,
            Self::Key => Part::SyntaxKey,
            Self::Number => Part::SyntaxNumber,
            Self::Comment => Part::SyntaxComment,
            Self::Punctuation => Part::SyntaxPunctuation,
        }
    }
}

impl EditorSyntax {
    /// Token ranges in their default styles. Unstyled punctuation is left
    /// out so plain text keeps its spans.
    pub(crate) fn highlights(self, text: &str) -> Vec<(Range<usize>, TextStyle)> {
        self.tokens(text)
            .into_iter()
            .map(|(range, token)| (range, token.default_style()))
            .filter(|(_, style)| *style != TextStyle::default())
            .collect()
    }

    /// Every lexical token in `text`, in order and without overlaps.
    pub(crate) fn tokens(self, text: &str) -> Vec<(Range<usize>, SyntaxToken)> {
        let mut spans = Vec::new();
        let mut chars = text.char_indices().peekable();
        while let Some((start, ch)) = chars.next() {
            let token = match ch {
                '/' if self == Self::Rust && chars.next_if(|&(_, ch)| ch == '/').is_some() => {
                    while chars.next_if(|&(_, ch)| ch != '\n').is_some() {}
                    Some(SyntaxToken::Comment)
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
                    Some(SyntaxToken::Comment)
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
                    let end = chars.peek().map_or(text.len(), |&(index, _)| index);
                    // A JSON string followed by `:` is an object key.
                    let key = self == Self::Json && text[end..].trim_start().starts_with(':');
                    Some(if key {
                        SyntaxToken::Key
                    } else {
                        SyntaxToken::String
                    })
                }
                '0'..='9' => {
                    while chars
                        .next_if(|&(_, ch)| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_'))
                        .is_some()
                    {}
                    Some(SyntaxToken::Number)
                }
                ch if ch.is_alphabetic() || ch == '_' => {
                    while chars
                        .next_if(|&(_, ch)| ch.is_alphanumeric() || ch == '_')
                        .is_some()
                    {}
                    let end = chars.peek().map_or(text.len(), |&(index, _)| index);
                    self.keyword(&text[start..end])
                        .then_some(SyntaxToken::Keyword)
                }
                ch if self.punctuation(ch) => Some(SyntaxToken::Punctuation),
                _ => None,
            };
            if let Some(token) = token {
                let end = chars.peek().map_or(text.len(), |&(index, _)| index);
                spans.push((start..end, token));
            }
        }
        spans
    }

    fn punctuation(self, ch: char) -> bool {
        match self {
            Self::Json => matches!(ch, '{' | '}' | '[' | ']' | ',' | ':'),
            Self::Rust => matches!(
                ch,
                '{' | '}' | '[' | ']' | '(' | ')' | ',' | ';' | ':' | '.'
            ),
        }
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

fn repr_highlights(text: &str) -> Vec<(Range<usize>, TextStyle)> {
    // Match longer literals before punctuation and numeric prefixes.
    static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?x)
            (?P<string> b? (?: "(?:[^"\\\r\n]|\\[^\r\n])*" | '(?:[^'\\\r\n]|\\[^\r\n])*' ))
            | (?P<url> \b(?:https?|wss?|file)://[^\s<>"'\[\]{}()]+ )
            | (?P<uuid> \b [[:xdigit:]]{8}(?:-[[:xdigit:]]{4}){3}-[[:xdigit:]]{12} \b )
            | (?P<mac> \b [[:xdigit:]]{2}(?:[:-][[:xdigit:]]{2}){5}(?:(?:[:-][[:xdigit:]]{2}){2})? \b )
            | (?P<ip> (?:\b[0-9]{1,3}(?:\.[0-9]{1,3}){3}\b|[[:xdigit:]]{0,4}(?::[[:xdigit:]]{0,4}){2,7}) )
            | (?P<path> /(?:[\w.+-]+/)*[\w.+-]+/? )
            | (?P<literal> \b(?:True|False|None|true|false|null)\b )
            | (?P<number> [+-]?\b(?:0[xX][[:xdigit:]]+|\d+(?:\.\d+)?(?:[eE][+-]?\d+)?j?)\b )
            | (?P<attribute> \b [\p{XID_Start}_]\p{XID_Continue}* = )
            | (?P<punctuation> [\[\]{}()<>]|\.\.\. )
            "#,
        )
        .expect("built-in log highlight patterns")
    });
    TOKENS
        .captures_iter(text)
        .filter_map(|token| {
            let (name, found) = token
                .iter()
                .skip(1)
                .zip(TOKENS.capture_names().skip(1))
                .find_map(|(value, name)| Some((name?, value?)))?;
            let index = match name {
                "string" | "path" => 2,
                "number" => 3,
                "literal" => 5,
                "url" | "uuid" | "mac" => 6,
                "ip" if found.as_str().parse::<IpAddr>().is_ok() => 6,
                "attribute" => 4,
                "punctuation" => 8,
                _ => return None,
            };
            let mut range = found.range();
            if name == "attribute" {
                range.end -= 1;
            }
            Some((
                range,
                TextStyle {
                    foreground: Some(Color::Indexed(index)),
                    ..TextStyle::default()
                },
            ))
        })
        .collect()
}
