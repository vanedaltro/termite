//! Styled terminal text and grapheme-aware line layout.

use alloc::{borrow::ToOwned, string::String, vec, vec::Vec};
use core::num::NonZeroU16;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{Color, Style, TextAttributeOverrides};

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

type StyledGlyph<'text, 'target> = (
    &'text str,
    usize,
    TextStyle,
    Option<&'target TextTarget>,
    usize,
    usize,
);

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

/// A rich text run with optional overrides for terminal text attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributedTextSpan {
    pub span: TextSpan,
    pub attributes: TextAttributeOverrides,
}

impl From<TextSpan> for AttributedTextSpan {
    fn from(span: TextSpan) -> Self {
        Self {
            span,
            attributes: TextAttributeOverrides::default(),
        }
    }
}

/// Rich text with inline attributes aligned to its spans.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AttributedRichText {
    text: RichText,
    attributes: Vec<TextAttributeOverrides>,
    trim_wrap: bool,
}

impl From<RichText> for AttributedRichText {
    fn from(text: RichText) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }
}

impl AttributedRichText {
    pub fn new(spans: Vec<AttributedTextSpan>) -> Self {
        if spans
            .iter()
            .all(|span| span.attributes == TextAttributeOverrides::default())
        {
            return RichText::new(spans.into_iter().map(|span| span.span).collect()).into();
        }
        let (spans, attributes): (Vec<_>, Vec<_>) = spans
            .into_iter()
            .map(|span| (span.span, span.attributes))
            .unzip();
        Self {
            text: RichText::new(spans),
            attributes,
            trim_wrap: false,
        }
    }

    pub fn with_flow(mut self, align: TextAlign, overflow: TextOverflow) -> Self {
        self.text.align = align;
        self.text.overflow = overflow;
        self
    }

    pub fn with_viewport(mut self, scroll_x: u16, scroll_y: u16, rows: Option<u16>) -> Self {
        self.text.scroll_x = scroll_x;
        self.text.scroll_y = scroll_y;
        self.text.rows = rows;
        self
    }

    /// Word-wrap paragraphs and remove leading breakable spaces on each visual row.
    pub fn with_wrap_trim(mut self, trim: bool) -> Self {
        self.trim_wrap = trim;
        self
    }

    pub fn wrap_trim(&self) -> bool {
        self.trim_wrap
    }

    fn default_flow(&self) -> TextFlow {
        let mut flow = self.text.default_flow();
        flow.word_wrap |= self.trim_wrap && flow.overflow == TextOverflow::Wrap;
        flow
    }

    pub fn total_rows(&self, width: u16, flow: Option<TextFlow>) -> u16 {
        let flow = flow.unwrap_or_else(|| self.default_flow());
        self.text.count_rows(width, flow, self.trim_wrap)
    }

    pub fn desired_rows(&self, width: u16, flow: Option<TextFlow>) -> u16 {
        self.text.rows.unwrap_or_else(|| {
            self.total_rows(width, flow)
                .saturating_sub(self.text.scroll_y)
                .max(1)
        })
    }

    pub fn as_text(&self) -> &RichText {
        &self.text
    }

    pub fn set_scroll_y(&mut self, scroll_y: u16) {
        self.text.scroll_y = scroll_y;
    }

    /// Update the color and bold style of each span while retaining its inline attributes.
    pub fn map_span_styles(&mut self, mut style: impl FnMut(&TextSpan) -> TextStyle) {
        for span in &mut self.text.spans {
            span.style = style(span);
        }
    }

    /// Replace the spans from `start` onward and keep earlier spans, flow and viewport.
    pub fn replace_spans_from(&mut self, start: usize, spans: Vec<AttributedTextSpan>) {
        let start = start.min(self.text.spans.len());
        self.text.spans.truncate(start);
        self.attributes
            .resize(start, TextAttributeOverrides::default());
        for span in spans {
            self.text.spans.push(span.span);
            self.attributes.push(span.attributes);
        }
        if self
            .attributes
            .iter()
            .all(|attributes| *attributes == TextAttributeOverrides::default())
        {
            self.attributes.clear();
        }
    }

    pub fn into_text(self) -> RichText {
        self.text
    }

    pub fn into_spans(self) -> Vec<AttributedTextSpan> {
        self.text
            .spans
            .into_iter()
            .enumerate()
            .map(|(index, span)| AttributedTextSpan {
                span,
                attributes: self.attributes.get(index).copied().unwrap_or_default(),
            })
            .collect()
    }

    pub fn word_wrapped_spans(&self, width: NonZeroU16) -> Vec<AttributedTextSpan> {
        self.text.wrap_spans(width, |index| {
            self.attributes.get(index).copied().unwrap_or_default()
        })
    }

    pub fn has_attributes(&self) -> bool {
        !self.attributes.is_empty()
    }

    pub fn layout(
        &self,
        width: u16,
        height: u16,
        flow: Option<TextFlow>,
    ) -> Vec<(TextGlyph<'_>, TextAttributeOverrides)> {
        let flow = flow.unwrap_or_else(|| self.default_flow());
        self.text
            .layout_mapped(width, height, flow, self.trim_wrap, |glyph, span| {
                (
                    glyph,
                    span.and_then(|index| self.attributes.get(index).copied())
                        .unwrap_or_default(),
                )
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextGlyph<'a> {
    pub column: u16,
    pub row: u16,
    pub text: String,
    pub width: u16,
    pub style: TextStyle,
    pub target: Option<&'a TextTarget>,
    /// Byte offset of the source grapheme in the concatenated span text.
    /// Synthetic glyphs such as an overflow ellipsis have no source.
    pub source: Option<usize>,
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
        self.count_rows(width, flow, false)
    }

    fn count_rows(&self, width: u16, flow: TextFlow, trim_wrap: bool) -> u16 {
        if flow.word_wrap {
            let mut count = 0u16;
            self.lines(usize::from(width), flow, trim_wrap, |_, _| {
                count = count.saturating_add(1)
            });
            count
        } else {
            let text: String = self.spans.iter().map(|span| span.text.as_str()).collect();
            let mut rows = 1u16;
            let mut columns = 0;
            for (_, glyph, columns_needed) in rendered_graphemes(&text) {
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
        self.layout_mapped(width, height, flow, false, |glyph, _| glyph)
    }

    fn layout_mapped<'a, T>(
        &'a self,
        width: u16,
        height: u16,
        flow: TextFlow,
        trim_wrap: bool,
        mut map: impl FnMut(TextGlyph<'a>, Option<usize>) -> T,
    ) -> Vec<T> {
        if width == 0 || height == 0 {
            return Vec::new();
        }
        let mut glyphs = Vec::new();
        let mut index = 0usize;
        self.lines(usize::from(width), flow, trim_wrap, |line, soft_break| {
            let row = index.checked_sub(usize::from(self.scroll_y));
            index += 1;
            if let Some(row) = row.filter(|row| *row < usize::from(height)) {
                self.place_line(
                    line,
                    soft_break,
                    flow,
                    usize::from(width),
                    row as u16,
                    &mut |glyph, span| glyphs.push(map(glyph, span)),
                );
            }
        });
        glyphs
    }

    /// Insert hard line breaks at word-wrap boundaries, retaining styles and targets.
    pub fn word_wrapped_spans(&self, width: NonZeroU16) -> Vec<TextSpan> {
        self.wrap_spans(width, |_| TextAttributeOverrides::default())
            .into_iter()
            .map(|span| span.span)
            .collect()
    }

    fn wrap_spans(
        &self,
        width: NonZeroU16,
        attributes: impl Fn(usize) -> TextAttributeOverrides,
    ) -> Vec<AttributedTextSpan> {
        let flow = TextFlow {
            align: TextAlign::Start,
            overflow: TextOverflow::Wrap,
            word_wrap: true,
        };
        let mut spans = Vec::<AttributedTextSpan>::new();
        let mut first = true;
        self.lines(usize::from(width.get()), flow, false, |line, _| {
            if !first {
                spans.push(TextSpan::plain("\n").into());
            }
            first = false;
            let start = spans.len();
            for &(symbol, _, style, target, index, _) in line {
                let attributes = attributes(index);
                if spans.len() > start
                    && let Some(previous) = spans.last_mut()
                    && previous.span.style == style
                    && previous.span.target.as_ref() == target
                    && previous.attributes == attributes
                {
                    previous.span.text.push_str(symbol);
                } else {
                    spans.push(AttributedTextSpan {
                        span: TextSpan {
                            text: symbol.into(),
                            style,
                            target: target.cloned(),
                        },
                        attributes,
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
        trim_wrap: bool,
        mut emit: impl FnMut(&[StyledGlyph<'_, 'a>], bool),
    ) {
        let mut text = String::new();
        let mut ranges = Vec::new();
        for (index, span) in self.spans.iter().enumerate() {
            if !span.text.is_empty() {
                text.push_str(&span.text);
                ranges.push((text.len(), span, index));
            }
        }

        let mut line = Vec::new();
        let mut span_index = 0;
        for (offset, symbol, size) in rendered_graphemes(&text) {
            while offset >= ranges[span_index].0 {
                span_index += 1;
            }
            if matches!(symbol, "\n" | "\r\n") {
                flow_lines(&line, width, flow, trim_wrap, &mut emit);
                line.clear();
                continue;
            }
            if size == 0 || (width > 0 && size > width && flow.overflow == TextOverflow::Wrap) {
                continue;
            }
            let (_, span, index) = ranges[span_index];
            line.push((
                symbol,
                size,
                span.style,
                span.target.as_ref(),
                index,
                offset,
            ));
        }
        flow_lines(&line, width, flow, trim_wrap, &mut emit);
    }

    fn place_line<'a>(
        &self,
        line: &[StyledGlyph<'_, 'a>],
        soft_break: bool,
        flow: TextFlow,
        width: usize,
        row: u16,
        emit: &mut impl FnMut(TextGlyph<'a>, Option<usize>),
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
        for (index, &(symbol, columns, style, target, span, source)) in line.iter().enumerate() {
            if column >= start && column + columns <= limit {
                emit(
                    TextGlyph {
                        column: (column - start) as u16,
                        row,
                        text: symbol.to_owned(),
                        width: columns as u16,
                        style,
                        target,
                        source: Some(source),
                    },
                    Some(span),
                );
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
            emit(
                TextGlyph {
                    column: (limit - start) as u16,
                    row,
                    text: "…".to_owned(),
                    width: 1,
                    style: TextStyle::default(),
                    target: None,
                    source: None,
                },
                None,
            );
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
    trim_wrap: bool,
    emit: &mut impl FnMut(&[StyledGlyph<'_, 'a>], bool),
) {
    if width == 0 || (!flow.word_wrap && flow.overflow != TextOverflow::Wrap) {
        emit(line, false);
        return;
    }
    let trim_wrap = trim_wrap && flow.word_wrap;
    if trim_wrap {
        line = trim_line_start(line);
    }
    let mut columns = 0;
    let mut fit = 0;
    let mut gap = None;
    while fit < line.len() {
        let glyph = line[fit];
        if flow.word_wrap
            && fit > 0
            && breakable_space(glyph.0)
            && !breakable_space(line[fit - 1].0)
        {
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
            let end = if flow.overflow == TextOverflow::Ellipsis && resume == line.len() {
                resume
            } else {
                next
            };
            (end, resume)
        };
        let remaining = if trim_wrap {
            trim_line_start(&line[next..])
        } else {
            &line[next..]
        };
        if end > 0 {
            emit(&line[..end], !remaining.is_empty());
        }
        line = remaining;
        columns = 0;
        fit = 0;
        gap = None;
        if line.is_empty() && end > 0 {
            return;
        }
    }
    let end = gap
        .filter(|&(_, next)| {
            flow.overflow != TextOverflow::Ellipsis && next == line.len() && columns > width
        })
        .map_or(line.len(), |(end, _)| end);
    emit(&line[..end], false);
}

fn trim_line_start<'slice, 'text, 'target>(
    line: &'slice [StyledGlyph<'text, 'target>],
) -> &'slice [StyledGlyph<'text, 'target>] {
    let length = line
        .iter()
        .take_while(|glyph| breakable_space(glyph.0))
        .count();
    &line[length..]
}

/// Iterate rendered glyphs as (source byte offset, symbol, cell width).
/// Each tab expands to spaces sharing its source offset. Hard breaks have zero width.
pub fn rendered_graphemes(text: &str) -> impl Iterator<Item = (usize, &str, usize)> {
    const TAB_STOP: usize = 8;
    let mut column = 0usize;
    text.grapheme_indices(true)
        .flat_map(move |(offset, glyph)| {
            let (symbol, width, count) = match glyph {
                "\n" | "\r\n" => {
                    column = 0;
                    (glyph, 0, 1)
                }
                "\t" => {
                    let spaces = TAB_STOP - column % TAB_STOP;
                    column += spaces;
                    (" ", 1, spaces)
                }
                _ => {
                    let symbol = display_symbol(glyph);
                    let width = symbol.width();
                    column += width;
                    (symbol, width, 1)
                }
            };
            core::iter::repeat_n((offset, symbol, width), count)
        })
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
