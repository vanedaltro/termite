//! Styled terminal text and grapheme-aware line layout.

use alloc::{borrow::ToOwned, string::String, vec, vec::Vec};
use core::num::NonZeroU16;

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

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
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
    Justify,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOverflow {
    #[default]
    Wrap,
    Clip,
    Ellipsis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFlow {
    pub align: TextAlign,
    pub overflow: TextOverflow,
    pub word_wrap: bool,
}

type StyledGlyph<'text, 'target> = (&'text str, usize, TextStyle, Option<&'target TextTarget>);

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
            self.total_rows(width, None)
                .saturating_sub(self.scroll_y)
                .max(1)
        })
    }

    /// Count the laid-out rows before viewport scrolling or height reservation.
    pub fn total_rows(&self, width: u16, flow: Option<TextFlow>) -> u16 {
        let flow = flow.unwrap_or_else(|| self.default_flow());
        if flow.word_wrap {
            let mut count = 0u16;
            self.lines(usize::from(width), flow, |_, _| {
                count = count.saturating_add(1)
            });
            count
        } else {
            let text: String = self.spans.iter().map(|span| span.text.as_str()).collect();
            let mut rows = 1u16;
            let mut columns = 0;
            for glyph in text.graphemes(true) {
                let columns_needed = display_symbol(glyph).width();
                let hard = matches!(glyph, "\n" | "\r\n");
                let wrap = flow.overflow == TextOverflow::Wrap && width > 0;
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
            rows
        }
    }

    fn default_flow(&self) -> TextFlow {
        TextFlow {
            align: self.align,
            overflow: self.overflow,
            word_wrap: self.align == TextAlign::Justify && self.overflow == TextOverflow::Wrap,
        }
    }

    /// Layout logical cells. A grapheme that crosses a style boundary uses the
    /// style and target of its first code point.
    pub fn layout(&self, width: u16, height: u16) -> Vec<TextGlyph<'_>> {
        self.layout_with_flow(width, height, self.default_flow())
    }

    pub fn desired_rows_with_flow(&self, width: u16, flow: TextFlow) -> u16 {
        self.rows.unwrap_or_else(|| {
            self.total_rows(width, Some(flow))
                .saturating_sub(self.scroll_y)
                .max(1)
        })
    }

    pub fn layout_with_flow(&self, width: u16, height: u16, flow: TextFlow) -> Vec<TextGlyph<'_>> {
        if width == 0 || height == 0 {
            return Vec::new();
        }
        let mut glyphs = Vec::new();
        let mut index = 0usize;
        self.lines(usize::from(width), flow, |line, soft_break| {
            let row = index.checked_sub(usize::from(self.scroll_y));
            index += 1;
            if let Some(row) = row.filter(|row| *row < usize::from(height)) {
                self.place_line(
                    line,
                    soft_break,
                    flow,
                    usize::from(width),
                    row as u16,
                    &mut glyphs,
                );
            }
        });
        glyphs
    }

    /// Insert hard line breaks at word-wrap boundaries, retaining styles and targets.
    pub fn word_wrapped_spans(&self, width: NonZeroU16) -> Vec<TextSpan> {
        let flow = TextFlow {
            align: TextAlign::Start,
            overflow: TextOverflow::Wrap,
            word_wrap: true,
        };
        let mut spans = Vec::<TextSpan>::new();
        let mut first = true;
        self.lines(usize::from(width.get()), flow, |line, _| {
            if !first {
                spans.push(TextSpan::plain("\n"));
            }
            first = false;
            let start = spans.len();
            for &(symbol, _, style, target) in line {
                if spans.len() > start
                    && let Some(previous) = spans.last_mut()
                    && previous.style == style
                    && previous.target.as_ref() == target
                {
                    previous.text.push_str(symbol);
                } else {
                    spans.push(TextSpan {
                        text: symbol.into(),
                        style,
                        target: target.cloned(),
                    });
                }
            }
        });
        spans
    }

    fn lines<'a>(
        &'a self,
        width: usize,
        flow: TextFlow,
        mut emit: impl FnMut(&[StyledGlyph<'_, 'a>], bool),
    ) {
        let mut text = String::new();
        let mut ranges = Vec::new();
        for span in &self.spans {
            if !span.text.is_empty() {
                text.push_str(&span.text);
                ranges.push((text.len(), span));
            }
        }

        let mut line = Vec::new();
        let mut span_index = 0;
        for (offset, grapheme) in text.grapheme_indices(true) {
            while offset >= ranges[span_index].0 {
                span_index += 1;
            }
            if matches!(grapheme, "\n" | "\r\n") {
                flow_lines(&line, width, flow, &mut emit);
                line.clear();
                continue;
            }
            let symbol = display_symbol(grapheme);
            let size = symbol.width();
            if size == 0 || (width > 0 && size > width && flow.overflow == TextOverflow::Wrap) {
                continue;
            }
            let span = ranges[span_index].1;
            line.push((symbol, size, span.style, span.target.as_ref()));
        }
        flow_lines(&line, width, flow, &mut emit);
    }

    fn place_line<'a>(
        &self,
        line: &[StyledGlyph<'_, 'a>],
        soft_break: bool,
        flow: TextFlow,
        width: usize,
        row: u16,
        glyphs: &mut Vec<TextGlyph<'a>>,
    ) {
        let length: usize = line.iter().map(|glyph| glyph.1).sum();
        let mut column = align_offset(flow.align, width, length);
        let start = usize::from(self.scroll_x);
        let end = start + width;
        let ellipsis = flow.overflow == TextOverflow::Ellipsis && column + length > end;
        let limit = end - usize::from(ellipsis);
        let mut gaps = if flow.align == TextAlign::Justify && soft_break {
            line.windows(2)
                .filter(|pair| word_gap(pair[0], pair[1]))
                .count()
        } else {
            0
        };
        let mut free = width.saturating_sub(length);
        for (index, &(symbol, columns, style, target)) in line.iter().enumerate() {
            if column >= start && column + columns <= limit {
                glyphs.push(TextGlyph {
                    column: (column - start) as u16,
                    row,
                    text: symbol.to_owned(),
                    width: columns as u16,
                    style,
                    target,
                });
            }
            column += columns;
            if gaps != 0
                && line
                    .get(index + 1)
                    .is_some_and(|&next| word_gap(line[index], next))
            {
                let extra = free / gaps;
                column += extra;
                free -= extra;
                gaps -= 1;
            }
        }
        if ellipsis {
            glyphs.push(TextGlyph {
                column: (limit - start) as u16,
                row,
                text: "…".to_owned(),
                width: 1,
                style: TextStyle::default(),
                target: None,
            });
        }
    }
}

fn word_gap(left: StyledGlyph<'_, '_>, right: StyledGlyph<'_, '_>) -> bool {
    breakable_space(left.0) && !breakable_space(right.0)
}

fn breakable_space(symbol: &str) -> bool {
    symbol.chars().all(|character| {
        character.is_whitespace() && !matches!(character, '\u{a0}' | '\u{2007}' | '\u{202f}')
    })
}

fn flow_lines<'a>(
    mut line: &[StyledGlyph<'_, 'a>],
    width: usize,
    flow: TextFlow,
    emit: &mut impl FnMut(&[StyledGlyph<'_, 'a>], bool),
) {
    if width == 0 || (!flow.word_wrap && flow.overflow != TextOverflow::Wrap) {
        emit(line, false);
        return;
    }
    let mut columns = 0;
    let mut fit = 0;
    let mut gap = None;
    while fit < line.len() {
        let glyph = line[fit];
        if flow.word_wrap && fit > 0 && breakable_space(glyph.0) {
            let end = fit;
            while fit < line.len() && breakable_space(line[fit].0) {
                columns += line[fit].1;
                fit += 1;
            }
            gap = Some((end, fit));
            continue;
        }
        if columns + glyph.1 <= width {
            columns += glyph.1;
            fit += 1;
            continue;
        }
        let (end, next) = if let Some(gap) = gap {
            gap
        } else if flow.overflow == TextOverflow::Wrap {
            (fit, fit.max(1))
        } else {
            let next = line[fit..]
                .iter()
                .position(|glyph| breakable_space(glyph.0))
                .map_or(line.len(), |offset| fit + offset);
            let resume = line[next..]
                .iter()
                .position(|glyph| !breakable_space(glyph.0))
                .map_or(line.len(), |offset| next + offset);
            (next, resume)
        };
        if end > 0 {
            emit(&line[..end], next < line.len());
        }
        line = &line[next..];
        columns = 0;
        fit = 0;
        gap = None;
        if line.is_empty() && end > 0 {
            return;
        }
    }
    let end = gap
        .filter(|&(_, next)| next == line.len() && columns > width)
        .map_or(line.len(), |(end, _)| end);
    emit(&line[..end], false);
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
        TextAlign::Start | TextAlign::Justify => 0,
        TextAlign::Center => free / 2,
        TextAlign::End => free,
    }
}
