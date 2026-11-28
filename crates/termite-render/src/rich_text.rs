//! Styled terminal text and grapheme-aware line layout.

use alloc::{borrow::ToOwned, string::String, vec, vec::Vec};

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{Color, Style};

/// Optional overrides applied over the surrounding widget style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TextStyle {
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub bold: Option<bool>,
}

impl TextStyle {
    pub fn apply(self, base: Style) -> Style {
        Style {
            foreground: self.foreground.unwrap_or(base.foreground),
            background: self.background.unwrap_or(base.background),
            bold: self.bold.unwrap_or(base.bold),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextTarget {
    Link(String),
    Action(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    pub text: String,
    pub style: TextStyle,
    pub target: Option<TextTarget>,
}

impl TextSpan {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: TextStyle::default(),
            target: None,
        }
    }

    pub fn styled(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    pub fn targeted(mut self, target: TextTarget) -> Self {
        self.target = Some(target);
        self
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOverflow {
    #[default]
    Wrap,
    Clip,
    Ellipsis,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RichText {
    pub spans: Vec<TextSpan>,
    pub align: TextAlign,
    pub overflow: TextOverflow,
    pub scroll_x: u16,
    pub scroll_y: u16,
    /// Optional height reservation when this text is a child of a column.
    pub rows: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextGlyph<'a> {
    pub column: u16,
    pub row: u16,
    pub text: String,
    pub width: u16,
    pub style: TextStyle,
    pub target: Option<&'a TextTarget>,
}

impl RichText {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            spans: vec![TextSpan::plain(text)],
            ..Self::default()
        }
    }

    pub fn new(spans: Vec<TextSpan>) -> Self {
        Self {
            spans,
            ..Self::default()
        }
    }

    pub fn desired_rows(&self, width: u16) -> u16 {
        self.rows.unwrap_or_else(|| {
            let text: String = self.spans.iter().map(|span| span.text.as_str()).collect();
            let mut rows = 1u16;
            let mut columns = 0;
            for glyph in text.graphemes(true) {
                let columns_needed = display_symbol(glyph).width();
                let hard = matches!(glyph, "\n" | "\r\n");
                let wrap = self.overflow == TextOverflow::Wrap && width > 0;
                if hard
                    || (wrap
                        && columns_needed <= usize::from(width)
                        && columns + columns_needed > usize::from(width))
                {
                    rows = rows.saturating_add(1);
                    columns = 0;
                }
                if !hard && (!wrap || columns_needed <= usize::from(width)) {
                    columns += columns_needed;
                }
            }
            rows.saturating_sub(self.scroll_y).max(1)
        })
    }

    /// Layout logical cells. A grapheme that crosses a style boundary uses the
    /// style and target of its first code point.
    pub fn layout(&self, width: u16, height: u16) -> Vec<TextGlyph<'_>> {
        if width == 0 || height == 0 {
            return Vec::new();
        }
        let mut text = String::new();
        let mut ranges = Vec::new();
        for span in &self.spans {
            if !span.text.is_empty() {
                text.push_str(&span.text);
                ranges.push((text.len(), span));
            }
        }

        let mut lines = Vec::new();
        let mut line = Vec::new();
        let mut line_width = 0usize;
        let mut span_index = 0;
        for (offset, grapheme) in text.grapheme_indices(true) {
            while offset >= ranges[span_index].0 {
                span_index += 1;
            }
            if matches!(grapheme, "\n" | "\r\n") {
                lines.push(core::mem::take(&mut line));
                line_width = 0;
                continue;
            }
            let symbol = display_symbol(grapheme);
            let size = symbol.width();
            if size == 0 {
                continue;
            }
            if self.overflow == TextOverflow::Wrap {
                if size > usize::from(width) {
                    continue;
                }
                if line_width + size > usize::from(width) {
                    lines.push(core::mem::take(&mut line));
                    line_width = 0;
                }
            }
            let span = ranges[span_index].1;
            line.push((symbol, size, span.style, span.target.as_ref()));
            line_width += size;
        }
        lines.push(line);

        let mut glyphs = Vec::new();
        for (row, mut line) in lines
            .into_iter()
            .skip(usize::from(self.scroll_y))
            .take(usize::from(height))
            .enumerate()
        {
            let line_width: usize = line.iter().map(|glyph| glyph.1).sum();
            let origin = align_offset(self.align, usize::from(width), line_width);
            let mut logical = origin;
            let start = usize::from(self.scroll_x);
            let end = start + usize::from(width);
            let ellipsis = self.overflow == TextOverflow::Ellipsis && origin + line_width > end;
            let limit = end - usize::from(ellipsis);
            if ellipsis {
                line.push(("…", 1, TextStyle::default(), None));
            }
            let final_index = line.len().saturating_sub(1);
            for (index, (symbol, columns, style, target)) in line.into_iter().enumerate() {
                let column = if ellipsis && index == final_index {
                    limit
                } else {
                    logical
                };
                logical += columns;
                if column < start
                    || column + columns
                        > if ellipsis && index == final_index {
                            end
                        } else {
                            limit
                        }
                {
                    continue;
                }
                glyphs.push(TextGlyph {
                    column: (column - start) as u16,
                    row: row as u16,
                    text: symbol.to_owned(),
                    width: columns as u16,
                    style,
                    target,
                });
            }
        }
        glyphs
    }
}

pub fn display_symbol(grapheme: &str) -> &str {
    if grapheme.chars().any(char::is_control) {
        "�"
    } else {
        grapheme
    }
}

fn align_offset(align: TextAlign, viewport: usize, length: usize) -> usize {
    let free = viewport.saturating_sub(length);
    match align {
        TextAlign::Start => 0,
        TextAlign::Center => free / 2,
        TextAlign::End => free,
    }
}
