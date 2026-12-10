//! Explicit markup for trusted templates with escaped literal interpolation.

use alloc::{string::String, vec::Vec};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, RichText, TextAttributeOverrides, TextSpan,
    TextStyle, TextTarget,
};

/// Escape a literal segment before inserting it into a markup template.
pub fn escape_markup(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '[' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

/// Markup that could not be parsed.
///
/// New fields may be added in a minor release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct MarkupError {
    /// The byte offset of the error.
    pub offset: usize,
}

impl core::fmt::Display for MarkupError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "invalid markup at byte {}", self.offset)
    }
}

impl core::error::Error for MarkupError {}

#[derive(Clone, Default)]
struct Format {
    style: TextStyle,
    attributes: TextAttributeOverrides,
    target: Option<TextTarget>,
}

impl Format {
    fn apply(&mut self, tag: &str, attributed: bool) -> Option<()> {
        match tag.split_once('=') {
            None if tag == "bold" => self.style.bold = Some(true),
            Some(("fg", value)) => self.style.foreground = Some(rgb(value)?),
            Some(("bg", value)) => self.style.background = Some(rgb(value)?),
            Some(("link", value)) if !value.is_empty() => {
                self.target = Some(TextTarget::Link(value.into()));
            }
            Some(("action", value)) => self.target = Some(TextTarget::Action(value.parse().ok()?)),
            Some(("underline-color", value)) if attributed => {
                self.attributes.underline_color = Some(if value == "default" {
                    Color::Default
                } else {
                    rgb(value)?
                });
            }
            None if attributed => self.apply_flags(tag)?,
            _ => return None,
        }
        Some(())
    }

    fn apply_flags(&mut self, tag: &str) -> Option<()> {
        if tag == "none" {
            self.style.bold = Some(false);
            self.attributes = TextAttributeOverrides::CLEAR;
            return Some(());
        }
        let mut words = tag.split_ascii_whitespace().peekable();
        words.peek()?;
        while let Some(word) = words.next() {
            let (name, enabled) = if word == "not" {
                (words.next()?, false)
            } else {
                (word, true)
            };
            match name {
                "bold" | "b" => self.style.bold = Some(enabled),
                name if self.attributes.set_flag(name, enabled) => {}
                _ => return None,
            }
        }
        Some(())
    }

    fn flush(&self, text: &mut String, spans: &mut Vec<AttributedTextSpan>) {
        if !text.is_empty() {
            spans.push(AttributedTextSpan {
                span: TextSpan {
                    text: core::mem::take(text),
                    style: self.style,
                    target: self.target.clone(),
                },
                attributes: self.attributes,
            });
        }
    }
}

fn rgb(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

impl RichText {
    /// Parse nested `[bold]`, `[fg=#rrggbb]`, `[bg=#rrggbb]`,
    /// `[link=url]`, and `[action=id]` tags, each closed by `[/]`.
    pub fn from_markup(source: &str) -> Result<Self, MarkupError> {
        parse(source, false).map(AttributedRichText::into_text)
    }
}

impl AttributedRichText {
    /// Parse legacy markup and inline attribute tags such as `[italic]` or `[not underline]`.
    pub fn from_markup(source: &str) -> Result<Self, MarkupError> {
        parse(source, true)
    }
}

fn parse(source: &str, attributed: bool) -> Result<AttributedRichText, MarkupError> {
    let mut spans = Vec::new();
    let mut text = String::new();
    let mut format = Format::default();
    let mut stack: Vec<(&str, Format)> = Vec::new();
    let mut chars = source.char_indices().peekable();
    while let Some((offset, ch)) = chars.next() {
        match ch {
            '\\' if chars
                .peek()
                .is_some_and(|&(_, ch)| matches!(ch, '[' | '\\')) =>
            {
                text.push(chars.next().expect("peeked escape").1);
            }
            '[' => {
                let start = offset + 1;
                let end = chars
                    .by_ref()
                    .find_map(|(pos, ch)| (ch == ']').then_some(pos))
                    .ok_or(MarkupError { offset })?;
                format.flush(&mut text, &mut spans);
                let tag = &source[start..end];
                if tag == "/" {
                    (_, format) = stack.pop().ok_or(MarkupError { offset })?;
                } else if attributed && let Some(name) = tag.strip_prefix('/') {
                    let index = stack
                        .iter()
                        .rposition(|(opening, _)| opening.trim() == name.trim())
                        .ok_or(MarkupError { offset })?;
                    (_, format) = stack.remove(index);
                    for (opening, previous) in &mut stack[index..] {
                        *previous = format.clone();
                        format.apply(opening, true).expect("validated opening tag");
                    }
                } else {
                    stack.push((tag, format.clone()));
                    format
                        .apply(tag, attributed)
                        .ok_or(MarkupError { offset })?;
                }
            }
            _ => text.push(ch),
        }
    }
    if !stack.is_empty() {
        return Err(MarkupError {
            offset: source.len(),
        });
    }
    format.flush(&mut text, &mut spans);
    Ok(AttributedRichText::new(spans))
}
