//! Styled terminal text and grapheme-aware line layout.

use alloc::{borrow::ToOwned, string::String, vec, vec::Vec};
use core::num::NonZeroU16;

use crate::{
    Color, Style, TextAttributeOverrides,
    bidi::{self, Bidi, BidiText},
    text::{self, LineBreaks, TAB_STOP, WidthProfile},
};

/// Optional overrides applied over the surrounding widget style.
///
/// New fields may be added in a minor release, so build the value from
/// [`TextStyle::new`] (or `Default`) and the `with_*` setters rather than a
/// struct literal. Each setter overrides its part of the style; assign the
/// public field to set `None`.
///
/// ```
/// use termite_render::{Color, Style, TextStyle};
///
/// let warning = TextStyle::new().with_foreground(Color::Yellow).with_bold(true);
/// assert_eq!(warning.apply(Style::new()), Style::new().with_foreground(Color::Yellow).with_bold(true));
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextStyle {
    /// The text color; `None` keeps the surrounding one.
    pub foreground: Option<Color>,
    /// The background; `None` keeps the surrounding one.
    pub background: Option<Color>,
    /// Bold or not; `None` keeps the surrounding weight.
    pub bold: Option<bool>,
}

impl TextStyle {
    /// No override: the same as `TextStyle::default()`.
    pub const fn new() -> Self {
        Self {
            foreground: None,
            background: None,
            bold: None,
        }
    }

    /// The same overrides with the text color `value`.
    #[must_use]
    pub const fn with_foreground(mut self, value: Color) -> Self {
        self.foreground = Some(value);
        self
    }

    /// The same overrides with the background `value`.
    #[must_use]
    pub const fn with_background(mut self, value: Color) -> Self {
        self.background = Some(value);
        self
    }

    /// The same overrides, bold or not.
    #[must_use]
    pub const fn with_bold(mut self, value: bool) -> Self {
        self.bold = Some(value);
        self
    }

    /// Lay these overrides over `under`: each part this style leaves `None`
    /// takes `under`'s value.
    #[must_use]
    pub fn over(self, under: TextStyle) -> TextStyle {
        Self {
            foreground: self.foreground.or(under.foreground),
            background: self.background.or(under.background),
            bold: self.bold.or(under.bold),
        }
    }

    /// Lay the overrides over `base`.
    pub fn apply(self, base: Style) -> Style {
        let mut style = base;
        style.foreground = self.foreground.unwrap_or(base.foreground);
        style.background = self.background.unwrap_or(base.background);
        style.bold = self.bold.unwrap_or(base.bold);
        style
    }
}

/// What activating a span does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum TextTarget {
    /// Open this URL.
    Link(String),
    /// Report this application action.
    Action(u64),
}

/// A run of text with one style and an optional target.
///
/// ```
/// use termite_render::{Color, RichText, TextSpan, TextStyle, TextTarget};
///
/// let bold = TextStyle::new().with_bold(true);
/// let text = RichText::new(vec![
///     TextSpan::plain("Read the "),
///     TextSpan::plain("guide").styled(bold).targeted(TextTarget::Link("https://example.com".into())),
/// ]);
/// assert_eq!(text.spans.len(), 2);
/// # let _ = Color::Default;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    /// The text.
    pub text: String,
    /// Its style overrides.
    pub style: TextStyle,
    /// What activating it does, if anything.
    pub target: Option<TextTarget>,
}

impl TextSpan {
    /// Unstyled text with no target.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: TextStyle::default(),
            target: None,
        }
    }

    /// Set the style overrides.
    pub fn styled(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Set what activating the span does.
    pub fn targeted(mut self, target: TextTarget) -> Self {
        self.target = Some(target);
        self
    }
}

/// How lines are aligned.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TextAlign {
    /// At the start of the line.
    #[default]
    Start,
    /// Centered.
    Center,
    /// At the end of the line.
    End,
    /// Stretched to the full width; wrapping text then breaks at words.
    Justify,
}

/// What happens to text wider than the width.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum TextOverflow {
    /// Continue on the next row.
    #[default]
    Wrap,
    /// Cut at the edge.
    Clip,
    /// Cut at the edge with a trailing `…`.
    Ellipsis,
}

/// How a text is aligned, wrapped and clipped.
///
/// New fields may be added in a minor release, so build the value from
/// [`TextFlow::new`] (or `Default`) and the `with_*` setters:
///
/// ```
/// use termite_render::{TextAlign, TextFlow, TextOverflow};
///
/// let flow = TextFlow::new().with_align(TextAlign::Center).with_word_wrap(true);
/// assert_eq!((flow.align, flow.overflow), (TextAlign::Center, TextOverflow::Wrap));
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextFlow {
    /// How lines are aligned.
    pub align: TextAlign,
    /// What happens to text wider than the width.
    pub overflow: TextOverflow,
    /// Wrap at word boundaries instead of at any grapheme.
    pub word_wrap: bool,
    /// Where `word_wrap` may end a line: after spaces (the default) or at
    /// UAX #14 opportunities ([`LineBreaks::Unicode`]).
    pub line_breaks: LineBreaks,
}

impl TextFlow {
    /// Start-aligned text that wraps at any grapheme: the same as
    /// `TextFlow::default()`.
    pub const fn new() -> Self {
        Self {
            align: TextAlign::Start,
            overflow: TextOverflow::Wrap,
            word_wrap: false,
            line_breaks: LineBreaks::Spaces,
        }
    }

    /// The same flow with lines aligned by `value`.
    #[must_use]
    pub const fn with_align(mut self, value: TextAlign) -> Self {
        self.align = value;
        self
    }

    /// The same flow with `value` for text wider than the width.
    #[must_use]
    pub const fn with_overflow(mut self, value: TextOverflow) -> Self {
        self.overflow = value;
        self
    }

    /// The same flow, wrapping at word boundaries or not.
    #[must_use]
    pub const fn with_word_wrap(mut self, value: bool) -> Self {
        self.word_wrap = value;
        self
    }

    /// The same flow with `value` choosing where `word_wrap` may end a line.
    #[must_use]
    pub const fn with_line_breaks(mut self, value: LineBreaks) -> Self {
        self.line_breaks = value;
        self
    }
}

type StyledGlyph<'text, 'target> = (
    &'text str,
    usize,
    TextStyle,
    Option<&'target TextTarget>,
    usize,
    usize,
);

/// Styled text: spans with alignment, overflow and a scroll viewport.
///
/// New fields may be added in a minor release, so build the value with
/// [`RichText::new`] or [`RichText::plain`] and the `with_*` setters rather
/// than a struct literal.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RichText {
    /// The spans, in order.
    pub spans: Vec<TextSpan>,
    /// How lines are aligned.
    pub align: TextAlign,
    /// What happens to text wider than the width.
    pub overflow: TextOverflow,
    /// Columns scrolled past on the left.
    pub scroll_x: u16,
    /// Rows scrolled past at the top.
    pub scroll_y: u16,
    /// Optional height reservation when this text is a child of a column.
    pub rows: Option<u16>,
}

/// A rich text run with optional overrides for terminal text attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributedTextSpan {
    /// The text run.
    pub span: TextSpan,
    /// Inline attribute overrides for the run.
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
    /// Attributed text from `spans`.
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

    /// Set the alignment and overflow.
    pub fn with_flow(mut self, align: TextAlign, overflow: TextOverflow) -> Self {
        self.text.align = align;
        self.text.overflow = overflow;
        self
    }

    /// Set the scroll offsets and an optional height reservation.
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

    /// Whether word-wrapped rows drop their leading breakable spaces.
    pub fn wrap_trim(&self) -> bool {
        self.trim_wrap
    }

    fn default_flow(&self) -> TextFlow {
        let mut flow = self.text.default_flow();
        flow.word_wrap |= self.trim_wrap && flow.overflow == TextOverflow::Wrap;
        flow
    }

    /// Count the laid-out rows before viewport scrolling or height reservation.
    pub fn total_rows(&self, width: u16, flow: Option<TextFlow>) -> u16 {
        let flow = flow.unwrap_or_else(|| self.default_flow());
        self.text.count_rows(width, flow, self.trim_wrap)
    }

    /// The rows the text wants at `width`: its height reservation, or its rows after scrolling, at least 1.
    pub fn desired_rows(&self, width: u16, flow: Option<TextFlow>) -> u16 {
        self.text.rows.unwrap_or_else(|| {
            self.total_rows(width, flow)
                .saturating_sub(self.text.scroll_y)
                .max(1)
        })
    }

    /// The text without its attributes.
    pub fn as_text(&self) -> &RichText {
        &self.text
    }

    /// Scroll to the row `scroll_y`.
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

    /// The text, dropping its attributes.
    pub fn into_text(self) -> RichText {
        self.text
    }

    /// The spans with their attributes.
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

    /// The spans broken into word-wrapped rows of at most `width` columns.
    pub fn word_wrapped_spans(&self, width: NonZeroU16) -> Vec<AttributedTextSpan> {
        self.text.wrap_spans(width, |index| {
            self.attributes.get(index).copied().unwrap_or_default()
        })
    }

    /// Whether any span carries attribute overrides.
    pub fn has_attributes(&self) -> bool {
        !self.attributes.is_empty()
    }

    /// Lay the text out in `width` by `height` cells, returning each glyph with its attributes.
    pub fn layout(
        &self,
        width: u16,
        height: u16,
        flow: Option<TextFlow>,
    ) -> Vec<(TextGlyph<'_>, TextAttributeOverrides)> {
        self.layout_with_bidi(width, height, flow, bidi::active_bidi())
    }

    /// Lay out like [`AttributedRichText::layout`] in an explicit bidi
    /// context instead of the active one.
    pub fn layout_with_bidi(
        &self,
        width: u16,
        height: u16,
        flow: Option<TextFlow>,
        bidi: Bidi,
    ) -> Vec<(TextGlyph<'_>, TextAttributeOverrides)> {
        let flow = flow.unwrap_or_else(|| self.default_flow());
        self.text
            .layout_mapped(width, height, flow, self.trim_wrap, bidi, |glyph, span| {
                (
                    glyph,
                    span.and_then(|index| self.attributes.get(index).copied())
                        .unwrap_or_default(),
                )
            })
    }
}

/// One laid-out grapheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextGlyph<'a> {
    /// The column, from zero.
    pub column: u16,
    /// The row, from zero.
    pub row: u16,
    /// The grapheme.
    pub text: String,
    /// Its width in columns.
    pub width: u16,
    /// Its style overrides.
    pub style: TextStyle,
    /// Its span's target, if any.
    pub target: Option<&'a TextTarget>,
    /// Byte offset of the source grapheme in the concatenated span text.
    /// Synthetic glyphs such as an overflow ellipsis have no source.
    pub source: Option<usize>,
}

impl RichText {
    /// One unstyled span of `text`.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            spans: vec![TextSpan::plain(text)],
            ..Self::default()
        }
    }

    /// Text from `spans` with the default flow.
    pub fn new(spans: Vec<TextSpan>) -> Self {
        Self {
            spans,
            ..Self::default()
        }
    }

    /// The same text with lines aligned by `align`.
    #[must_use]
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// The same text with `overflow` for text wider than the width.
    #[must_use]
    pub fn with_overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// The same text scrolled `columns` past on the left.
    #[must_use]
    pub fn with_scroll_x(mut self, columns: u16) -> Self {
        self.scroll_x = columns;
        self
    }

    /// The same text scrolled `rows` past at the top.
    #[must_use]
    pub fn with_scroll_y(mut self, rows: u16) -> Self {
        self.scroll_y = rows;
        self
    }

    /// The same text reserving `rows` rows when it is a child of a column;
    /// `None` sizes it to its content.
    #[must_use]
    pub fn with_rows(mut self, rows: Option<u16>) -> Self {
        self.rows = rows;
        self
    }

    /// The rows the text wants at `width`: its height reservation, or its rows after scrolling, at least 1.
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
            self.lines(usize::from(width), flow, trim_wrap, Bidi::OFF, |_, _, _| {
                count = count.saturating_add(1)
            });
            count
        } else {
            let text: String = self.spans.iter().map(|span| span.text.as_str()).collect();
            let mut rows = 1u16;
            let mut columns = 0;
            for (_, glyph, columns_needed) in
                text::rendered_clusters(&text, text::active_profile(), TAB_STOP)
            {
                let hard = glyph == "\n" && columns_needed == 0;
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

    pub(crate) fn default_flow(&self) -> TextFlow {
        TextFlow {
            align: self.align,
            overflow: self.overflow,
            word_wrap: self.align == TextAlign::Justify && self.overflow == TextOverflow::Wrap,
            line_breaks: LineBreaks::Spaces,
        }
    }

    /// Layout logical cells. A grapheme that crosses a style boundary uses the
    /// style and target of its first code point.
    pub fn layout(&self, width: u16, height: u16) -> Vec<TextGlyph<'_>> {
        self.layout_with_flow(width, height, self.default_flow())
    }

    /// The rows the text wants at `width` with `flow`.
    pub fn desired_rows_with_flow(&self, width: u16, flow: TextFlow) -> u16 {
        self.rows.unwrap_or_else(|| {
            self.total_rows(width, Some(flow))
                .saturating_sub(self.scroll_y)
                .max(1)
        })
    }

    /// Lay the text out in `width` by `height` cells with `flow`.
    pub fn layout_with_flow(&self, width: u16, height: u16, flow: TextFlow) -> Vec<TextGlyph<'_>> {
        self.layout_with_bidi(width, height, flow, bidi::active_bidi())
    }

    /// Lay out in an explicit bidi context instead of the active one: each
    /// display line is reordered after wrapping, and `start`/`end`
    /// alignment follows the paragraph direction (see [`crate::bidi`]).
    pub fn layout_with_bidi(
        &self,
        width: u16,
        height: u16,
        flow: TextFlow,
        bidi: Bidi,
    ) -> Vec<TextGlyph<'_>> {
        self.layout_mapped(width, height, flow, false, bidi, |glyph, _| glyph)
    }

    fn layout_mapped<'a, T>(
        &'a self,
        width: u16,
        height: u16,
        flow: TextFlow,
        trim_wrap: bool,
        bidi: Bidi,
        mut map: impl FnMut(TextGlyph<'a>, Option<usize>) -> T,
    ) -> Vec<T> {
        if width == 0 || height == 0 {
            return Vec::new();
        }
        let mut glyphs = Vec::new();
        let mut index = 0usize;
        self.lines(
            usize::from(width),
            flow,
            trim_wrap,
            bidi,
            |line, soft_break, resolved| {
                let row = index.checked_sub(usize::from(self.scroll_y));
                index += 1;
                if let Some(row) = row.filter(|row| *row < usize::from(height)) {
                    self.place_line(
                        line,
                        soft_break,
                        flow,
                        usize::from(width),
                        row as u16,
                        resolved,
                        &mut |glyph, span| glyphs.push(map(glyph, span)),
                    );
                }
            },
        );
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
            line_breaks: LineBreaks::Spaces,
        };
        let mut spans = Vec::<AttributedTextSpan>::new();
        let mut first = true;
        self.lines(
            usize::from(width.get()),
            flow,
            false,
            Bidi::OFF,
            |line, _, _| {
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
            },
        );
        spans
    }

    fn lines<'a>(
        &'a self,
        width: usize,
        flow: TextFlow,
        trim_wrap: bool,
        bidi: Bidi,
        mut emit: impl FnMut(&[StyledGlyph<'_, 'a>], bool, &BidiText<'_>),
    ) {
        let mut text = String::new();
        let mut ranges = Vec::new();
        for (index, span) in self.spans.iter().enumerate() {
            if !span.text.is_empty() {
                text.push_str(&span.text);
                ranges.push((text.len(), span, index));
            }
        }
        let resolved = BidiText::new(&text, bidi);
        let mut emit = |line: &[StyledGlyph<'_, 'a>], soft_break| emit(line, soft_break, &resolved);
        let opportunities: Option<Vec<usize>> = (flow.word_wrap
            && flow.line_breaks == LineBreaks::Unicode)
            .then(|| text::line_break_opportunities(&text).collect());
        let breaks = opportunities.as_deref();

        let mut line = Vec::new();
        let mut span_index = 0;
        for (offset, symbol, size) in
            text::rendered_clusters(&text, text::active_profile(), TAB_STOP)
        {
            while offset >= ranges[span_index].0 {
                span_index += 1;
            }
            if symbol == "\n" && size == 0 {
                flow_lines(&line, width, flow, trim_wrap, breaks, &mut emit);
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
        flow_lines(&line, width, flow, trim_wrap, breaks, &mut emit);
    }

    // The line, its layout and its bidi levels come from one wrap pass.
    #[allow(clippy::too_many_arguments)]
    fn place_line<'a>(
        &self,
        line: &[StyledGlyph<'_, 'a>],
        soft_break: bool,
        flow: TextFlow,
        width: usize,
        row: u16,
        resolved: &BidiText<'_>,
        emit: &mut impl FnMut(TextGlyph<'a>, Option<usize>),
    ) {
        let rtl = line.first().is_some_and(|glyph| resolved.is_rtl(glyph.5))
            || (line.is_empty() && resolved.is_rtl(0));
        let visual;
        let mut mirrored = Vec::new();
        let line = if resolved.reorders() && !line.is_empty() {
            let clusters: Vec<_> = line
                .iter()
                .map(|glyph| glyph.5..glyph.5 + glyph.0.len())
                .collect();
            let order = resolved.line(&clusters);
            visual = order
                .order()
                .iter()
                .map(|&index| line[index])
                .collect::<Vec<_>>();
            mirrored = order
                .order()
                .iter()
                .map(|&index| order.is_rtl(index))
                .collect();
            &visual[..]
        } else {
            line
        };
        let align = match (rtl, flow.align) {
            (true, TextAlign::Start) => TextAlign::End,
            (true, TextAlign::End) => TextAlign::Start,
            (true, TextAlign::Justify) if !soft_break => TextAlign::End,
            (_, align) => align,
        };
        let length: usize = line.iter().map(|glyph| glyph.1).sum();
        let mut column = align_offset(align, width, length);
        // A clipped right-to-left line keeps its logical start, the right end.
        let shift = if rtl && flow.overflow != TextOverflow::Wrap {
            length.saturating_sub(width)
        } else {
            0
        };
        let start = usize::from(self.scroll_x) + shift;
        let end = start + width;
        let ellipsis = flow.overflow == TextOverflow::Ellipsis
            && if rtl {
                column < start
            } else {
                column + length > end
            };
        let (low, limit) = match (ellipsis, rtl) {
            (true, true) => (start + 1, end),
            (true, false) => (start, end - 1),
            (false, _) => (start, end),
        };
        let mut gaps = if flow.align == TextAlign::Justify && soft_break {
            line.windows(2)
                .filter(|pair| word_gap(pair[0], pair[1]))
                .count()
        } else {
            0
        };
        let mut free = width.saturating_sub(length);
        for (index, &(symbol, columns, style, target, span, source)) in line.iter().enumerate() {
            if column >= low && column + columns <= limit {
                let text = mirrored
                    .get(index)
                    .filter(|rtl| **rtl)
                    .and_then(|_| bidi::mirror_cluster(symbol))
                    .unwrap_or_else(|| symbol.to_owned());
                emit(
                    TextGlyph {
                        column: (column - start) as u16,
                        row,
                        text,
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
                    column: if rtl { 0 } else { (limit - start) as u16 },
                    row,
                    text: ellipsis_symbol(&text::active_profile()).to_owned(),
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

/// Whether UAX #14 allows a break before `glyph`: an opportunity falls
/// exactly on the start of its cluster. Opportunities inside a cluster and
/// before a cluster that is not drawn (U+200B, U+00AD) never match, so a
/// break after U+200B lands on the next drawn cluster.
fn break_before(breaks: &[usize], glyph: &StyledGlyph<'_, '_>) -> bool {
    breaks.binary_search(&glyph.5).is_ok()
}

/// Split one hard line into display lines. With `breaks` (UAX #14
/// opportunities, as source byte offsets), a line may also end before a
/// cluster where an opportunity falls, and a run of spaces is a break only
/// where UAX #14 allows one after it (or when no opportunity precedes the
/// overflow); without it, lines end after spaces.
fn flow_lines<'a>(
    mut line: &[StyledGlyph<'_, 'a>],
    width: usize,
    flow: TextFlow,
    trim_wrap: bool,
    breaks: Option<&[usize]>,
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
    let breaks = breaks.filter(|_| flow.word_wrap);
    let mut columns = 0;
    let mut fit = 0;
    let mut gap = None;
    // The last run of spaces, a break of last resort when UAX #14 allows
    // none before the overflow ("Bonjour !"): better than splitting a word.
    let mut spaces = None;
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
            spaces = Some((end, fit));
            if breaks.is_none_or(|breaks| fit == line.len() || break_before(breaks, &line[fit])) {
                gap = spaces;
            }
            continue;
        }
        if let Some(breaks) = breaks
            && fit > 0
            && !breakable_space(line[fit - 1].0)
            && break_before(breaks, &glyph)
        {
            gap = Some((fit, fit));
        }
        if columns + glyph.1 <= width {
            columns += glyph.1;
            fit += 1;
            continue;
        }
        let (end, next) = if let Some(gap) = gap.or(spaces) {
            gap
        } else if flow.overflow == TextOverflow::Wrap {
            (fit, fit.max(1))
        } else {
            let next = line[fit..]
                .iter()
                .enumerate()
                .position(|(offset, glyph)| {
                    breakable_space(glyph.0)
                        || (offset > 0 && breaks.is_some_and(|breaks| break_before(breaks, glyph)))
                })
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
        spaces = None;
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

/// The overflow marker: `…` where it is one cell, `.` where the profile
/// draws East Asian ambiguous characters wide.
fn ellipsis_symbol(profile: &WidthProfile) -> &'static str {
    if text::cluster_width("…", *profile) == 1 {
        "…"
    } else {
        "."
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
