//! Markdown documents rendered as styled, navigable terminal text.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, RichText, TextAttributeOverrides, TextFlow,
    TextSpan, TextStyle, TextTarget,
    parts::{Part, PartStyle, WidgetParts},
    widget::ScrollMovement,
};

/// Paint regions a rendered span belongs to, as bit flags.
const STRONG: u8 = 1;
const EMPHASIS: u8 = 1 << 1;
const STRIKE: u8 = 1 << 2;
const INLINE_CODE: u8 = 1 << 3;
const TABLE_HEADER: u8 = 1 << 4;
const TABLE_LINE: u8 = 1 << 5;

/// Markdown parts from the bottom layer to the top, with the region each styles.
const REGION_PARTS: [(u8, Part); 6] = [
    (STRONG, Part::MarkdownStrong),
    (EMPHASIS, Part::MarkdownEmphasis),
    (STRIKE, Part::MarkdownStrike),
    (INLINE_CODE, Part::MarkdownCode),
    (TABLE_HEADER, Part::MarkdownTableHeader),
    (TABLE_LINE, Part::MarkdownTableLine),
];

/// Layer the configured inline and table parts over each span of `text` whose
/// paint regions name them, keeping its flow, viewport and wrap trimming.
/// Returns `None` when no Markdown part is declared, so the text paints as
/// rendered. Parts change paint only, so wrapping and targets stay the same.
pub(crate) fn layer_regions(
    text: &AttributedRichText,
    regions: &[u8],
    parts: &WidgetParts,
) -> Option<AttributedRichText> {
    if !REGION_PARTS
        .iter()
        .any(|&(_, part)| parts.get(part).is_some())
    {
        return None;
    }
    let flow = text.as_text();
    let (align, overflow) = (flow.align, flow.overflow);
    let (scroll_x, scroll_y, rows) = (flow.scroll_x, flow.scroll_y, flow.rows);
    let trim = text.wrap_trim();
    let spans = text
        .clone()
        .into_spans()
        .into_iter()
        .enumerate()
        .map(|(index, span)| {
            let region = regions.get(index).copied().unwrap_or_default();
            let style = REGION_PARTS
                .iter()
                .filter(|&&(flag, _)| region & flag != 0)
                .fold(
                    PartStyle {
                        style: span.span.style,
                        attributes: span.attributes,
                    },
                    |under, &(_, part)| PartStyle::layer(parts.get(part), under),
                );
            AttributedTextSpan {
                span: TextSpan {
                    style: style.style,
                    ..span.span
                },
                attributes: style.attributes,
            }
        })
        .collect();
    Some(
        AttributedRichText::new(spans)
            .with_flow(align, overflow)
            .with_wrap_trim(trim)
            .with_viewport(scroll_x, scroll_y, rows),
    )
}

/// A heading in a Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// The level, from 1 for `#`.
    pub level: u8,
    /// The heading text.
    pub title: String,
    first_span: usize,
}

/// Markdown rendered to styled text, with its headings and links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownDocument {
    text: AttributedRichText,
    /// The paint regions of each span in `text`.
    regions: Vec<u8>,
    headings: Vec<Heading>,
    stream: MarkdownStream,
}

/// Retained source and the boundary before the last top-level block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct MarkdownStream {
    source: String,
    authored: usize,
    checkpoint: Checkpoint,
    definitions: bool,
    finished: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Checkpoint {
    source: usize,
    spans: usize,
    headings: usize,
}

struct Rendered {
    spans: Vec<AttributedTextSpan>,
    regions: Vec<u8>,
    headings: Vec<Heading>,
    checkpoint: Checkpoint,
    definitions: bool,
}

fn render(source: &str, after_text: bool) -> Rendered {
    let parser = Parser::new_ext(
        source,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH,
    );
    let definitions = parser.reference_definitions().iter().next().is_some();
    let mut output = MarkdownBuilder {
        after_text,
        ..MarkdownBuilder::default()
    };
    // A later line can still change the block holding the last complete line,
    // for example by turning it into a table header, so keep that block open.
    let last_line = source.rfind('\n').map_or(0, |end| {
        source[..end].rfind('\n').map_or(0, |index| index + 1)
    });
    let mut checkpoint = Checkpoint::default();
    let mut depth = 0usize;
    for (event, range) in parser.into_offset_iter() {
        if depth == 0 && !matches!(event, Event::End(_)) {
            let line = source[..range.start]
                .rfind('\n')
                .map_or(0, |index| index + 1);
            if line <= last_line {
                checkpoint = Checkpoint {
                    source: line,
                    spans: output.spans.len(),
                    headings: output.headings.len(),
                };
            }
        }
        match event {
            Event::Start(tag) => {
                depth += 1;
                output.start(tag);
            }
            Event::End(tag) => {
                depth = depth.saturating_sub(1);
                output.end(tag);
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                output.write(&text, false)
            }
            Event::Code(text) => output.write(&text, true),
            Event::SoftBreak => output.write(" ", false),
            Event::HardBreak => output.newline(),
            Event::Rule => {
                output.newline();
                output.write("───", false);
                output.newline();
            }
            _ => {}
        }
    }
    Rendered {
        spans: output.spans,
        regions: output.regions,
        headings: output.headings,
        checkpoint,
        definitions,
    }
}

impl MarkdownDocument {
    /// Parse CommonMark and tables. Raw HTML is shown literally.
    pub fn parse(source: &str) -> Self {
        let rendered = render(source, false);
        Self {
            text: AttributedRichText::new(rendered.spans),
            regions: rendered.regions,
            headings: rendered.headings,
            stream: MarkdownStream {
                source: source.into(),
                authored: source.len(),
                checkpoint: rendered.checkpoint,
                definitions: rendered.definitions,
                finished: false,
            },
        }
    }

    /// The authored source followed by every appended fragment.
    pub fn source(&self) -> &str {
        &self.stream.source
    }

    /// Append a fragment and parse the whole source as one document.
    ///
    /// Rendered top-level blocks before the block holding the last complete
    /// line are kept. That block and the text after it are parsed again. A document with link
    /// reference definitions is parsed again in full because a definition
    /// can change the meaning of earlier text. Returns the number of
    /// leading source bytes whose rendered blocks were kept, or `None`
    /// after [`finish`](Self::finish).
    pub fn append(&mut self, fragment: &str) -> Option<usize> {
        if self.stream.finished {
            return None;
        }
        self.stream.source.push_str(fragment);
        let mut base = if self.stream.definitions {
            Checkpoint::default()
        } else {
            self.stream.checkpoint
        };
        let mut rendered = self.render_from(base);
        if rendered.definitions && base.source > 0 {
            base = Checkpoint::default();
            rendered = self.render_from(base);
        }
        self.headings.truncate(base.headings);
        self.headings
            .extend(rendered.headings.into_iter().map(|mut heading| {
                heading.first_span += base.spans;
                heading
            }));
        self.text.replace_spans_from(base.spans, rendered.spans);
        self.regions.truncate(base.spans);
        self.regions.extend(rendered.regions);
        self.stream.checkpoint = Checkpoint {
            source: base.source + rendered.checkpoint.source,
            spans: base.spans + rendered.checkpoint.spans,
            headings: base.headings + rendered.checkpoint.headings,
        };
        self.stream.definitions = rendered.definitions;
        Some(base.source)
    }

    fn render_from(&self, base: Checkpoint) -> Rendered {
        let after_text = base.spans > 0
            && self.text.as_text().spans[..base.spans]
                .last()
                .is_some_and(|span| !span.text.ends_with('\n'));
        render(&self.stream.source[base.source..], after_text)
    }

    /// Mark the stream complete. Later appends are rejected.
    pub fn finish(&mut self) -> bool {
        !std::mem::replace(&mut self.stream.finished, true)
    }

    /// Whether the stream was marked complete.
    pub fn is_finished(&self) -> bool {
        self.stream.finished
    }

    /// Whether the source contains text appended after the authored source.
    pub fn is_appended(&self) -> bool {
        self.stream.source.len() > self.stream.authored
    }

    /// The rendered text.
    pub fn text(&self) -> &RichText {
        self.text.as_text()
    }

    /// The rendered text, consuming the document.
    pub fn into_text(self) -> RichText {
        self.text.into_text()
    }

    /// The rendered attributed text.
    pub fn attributed_text(&self) -> &AttributedRichText {
        &self.text
    }

    /// The rendered attributed text, consuming the document.
    pub fn into_attributed_text(self) -> AttributedRichText {
        self.text
    }

    /// The rendered text with the paint regions of each of its spans.
    pub(crate) fn into_regions(self) -> (AttributedRichText, Vec<u8>) {
        (self.text, self.regions)
    }

    /// The headings, in document order.
    pub fn headings(&self) -> &[Heading] {
        &self.headings
    }

    /// Scroll to the named heading's visual line at the current viewport width.
    pub fn reveal_heading(&mut self, heading: usize, width: u16) -> bool {
        let Some(row) = self.heading_row(heading, width, None) else {
            return false;
        };
        self.text.set_scroll_y(row);
        true
    }

    fn heading_row(&self, heading: usize, width: u16, flow: Option<TextFlow>) -> Option<u16> {
        if width == 0 {
            return None;
        }
        let heading = self.headings.get(heading)?;
        let text = self.text.as_text();
        let mut prefix = RichText {
            spans: text.spans[..heading.first_span].to_vec(),
            align: text.align,
            overflow: text.overflow,
            ..RichText::default()
        };
        prefix.spans.push(TextSpan::plain("x"));
        Some(prefix.total_rows(width, flow).saturating_sub(1))
    }
}

#[derive(Default)]
struct MarkdownBuilder {
    spans: Vec<AttributedTextSpan>,
    regions: Vec<u8>,
    table_line: bool,
    headings: Vec<Heading>,
    heading: Option<Heading>,
    emphasis: usize,
    strong: usize,
    strike: usize,
    code: bool,
    link: Vec<String>,
    lists: Vec<Option<u64>>,
    table_cell: usize,
    table_head: bool,
    after_text: bool,
}

impl MarkdownBuilder {
    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.newline();
                self.heading = Some(Heading {
                    level: level as u8,
                    title: String::new(),
                    first_span: self.spans.len(),
                });
            }
            Tag::List(start) => {
                self.newline();
                self.lists.push(start);
            }
            Tag::Item => self.list_item(),
            Tag::Strong => self.strong += 1,
            Tag::Emphasis => self.emphasis += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self.link.push(dest_url.into_string()),
            Tag::CodeBlock(_) => {
                self.newline();
                self.code = true;
            }
            Tag::TableHead => {
                self.newline();
                self.table_head = true;
                self.table_cell = 0;
            }
            Tag::TableRow => self.table_cell = 0,
            Tag::TableCell => {
                if self.table_cell != 0 {
                    self.table_line = true;
                    self.write(" │ ", false);
                    self.table_line = false;
                }
                self.table_cell += 1;
            }
            Tag::BlockQuote(_) => {
                self.newline();
                self.write("│ ", false);
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) => {
                if let Some(heading) = self.heading.take() {
                    self.headings.push(heading);
                }
                self.newline();
            }
            TagEnd::List(_) => {
                self.lists.pop();
                self.newline();
            }
            TagEnd::Strong => self.strong = self.strong.saturating_sub(1),
            TagEnd::Emphasis => self.emphasis = self.emphasis.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.link.pop();
            }
            TagEnd::CodeBlock => {
                self.code = false;
                self.newline();
            }
            TagEnd::TableHead => {
                self.table_head = false;
                self.newline();
            }
            TagEnd::Paragraph
            | TagEnd::Item
            | TagEnd::TableRow
            | TagEnd::Table
            | TagEnd::BlockQuote(_) => self.newline(),
            _ => {}
        }
    }

    fn list_item(&mut self) {
        self.newline();
        self.write(&"  ".repeat(self.lists.len().saturating_sub(1)), false);
        let prefix = if let Some(Some(number)) = self.lists.last_mut() {
            let prefix = format!("{number}. ");
            *number = number.saturating_add(1);
            prefix
        } else {
            "• ".into()
        };
        self.write(&prefix, false);
    }

    fn write(&mut self, text: &str, inline_code: bool) {
        if text.is_empty() {
            return;
        }
        if let Some(heading) = &mut self.heading {
            heading.title.push_str(text);
        }
        let style = TextStyle {
            foreground: (self.code || inline_code || !self.link.is_empty()).then_some(Color::Cyan),
            bold: (self.heading.is_some() || self.strong > 0 || self.table_head).then_some(true),
            ..TextStyle::default()
        };
        let region = if self.table_line {
            TABLE_LINE
        } else {
            [
                (self.strong > 0, STRONG),
                (self.emphasis > 0, EMPHASIS),
                (self.strike > 0, STRIKE),
                (inline_code, INLINE_CODE),
                (self.table_head, TABLE_HEADER),
            ]
            .into_iter()
            .filter(|(active, _)| *active)
            .fold(0, |region, (_, flag)| region | flag)
        };
        self.regions.push(region);
        self.spans.push(AttributedTextSpan {
            span: TextSpan {
                text: text.into(),
                style,
                target: self.link.last().map(|url| TextTarget::Link(url.clone())),
            },
            attributes: TextAttributeOverrides {
                italic: (self.emphasis > 0).then_some(true),
                strike: (self.strike > 0).then_some(true),
                ..TextAttributeOverrides::default()
            },
        });
    }

    fn newline(&mut self) {
        if self
            .spans
            .last()
            .map_or(self.after_text, |span| !span.span.text.ends_with('\n'))
        {
            self.regions.push(0);
            self.spans.push(AttributedTextSpan {
                span: TextSpan::plain("\n"),
                attributes: TextAttributeOverrides::default(),
            });
        }
    }
}

/// A mounted Markdown viewport with heading jumps, scrolling, and link focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownView {
    document: MarkdownDocument,
    rows: u16,
    selected_link: Option<TextTarget>,
    heading_anchor: Option<usize>,
    tail: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MarkdownViewport {
    pub flow: Option<TextFlow>,
    pub columns: u16,
    pub scroll: u16,
    max_scroll: u16,
    pub height: u16,
}

impl MarkdownView {
    /// A view of `document` `rows` tall, scrolled to the top.
    pub fn new(document: MarkdownDocument, rows: u16) -> Self {
        Self {
            document,
            rows: rows.max(1),
            selected_link: None,
            heading_anchor: None,
            tail: None,
        }
    }

    /// Keep the last row in view while the reader stays at the end.
    ///
    /// Scrolling away from the end releases the anchor, and returning to the
    /// last row engages it again. The anchor starts engaged.
    pub fn with_tail_anchor(mut self, enabled: bool) -> Self {
        self.tail = enabled.then_some(true);
        self
    }

    /// `None` without a tail anchor, otherwise whether it is engaged.
    pub fn tail_engaged(&self) -> Option<bool> {
        self.tail
    }

    /// The document.
    pub fn document(&self) -> &MarkdownDocument {
        &self.document
    }

    /// Append a Markdown fragment. See [`MarkdownDocument::append`].
    pub fn append(&mut self, fragment: &str) -> Option<usize> {
        let retained = self.document.append(fragment)?;
        if let Some(selected) = &self.selected_link
            && !self
                .document
                .text()
                .spans
                .iter()
                .any(|span| span.target.as_ref() == Some(selected))
        {
            self.selected_link = None;
        }
        if self
            .heading_anchor
            .is_some_and(|heading| heading >= self.document.headings.len())
        {
            self.heading_anchor = None;
        }
        Some(retained)
    }

    /// Mark the stream complete. See [`MarkdownDocument::finish`].
    pub fn finish(&mut self) -> bool {
        self.document.finish()
    }

    /// The document's headings, in document order.
    pub fn headings(&self) -> &[Heading] {
        self.document.headings()
    }

    /// The vertical scroll offset in rows.
    pub fn scroll(&self) -> u16 {
        self.document.text.as_text().scroll_y
    }

    /// The height in rows.
    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        crate::render::span_columns(&self.document.text().spans)
    }

    pub(crate) fn retain(&mut self, previous: &Self) {
        let stream = &previous.document.stream;
        if (stream.source.len() > stream.authored || stream.finished)
            && self.document.stream.source == stream.source[..stream.authored]
        {
            // The authored source is unchanged, so keep the streamed document.
            self.document = previous.document.clone();
        }
        if self.document.text().spans == previous.document.text().spans {
            self.document.text.set_scroll_y(previous.scroll());
            self.selected_link = previous.selected_link.clone();
            self.heading_anchor = previous.heading_anchor;
            if self.tail.is_some() && previous.tail.is_some() {
                self.tail = previous.tail;
            }
        }
    }

    pub(crate) fn jump(&mut self, heading: usize, columns: u16, flow: Option<TextFlow>) -> bool {
        let Some(scroll) = self.document.heading_row(heading, columns, flow) else {
            return false;
        };
        self.document.text.set_scroll_y(scroll);
        self.heading_anchor = Some(heading);
        self.selected_link = None;
        if self.tail.is_some() {
            self.tail = Some(false);
        }
        true
    }

    pub(crate) fn viewport(&self, bounds: crate::Rect, flow: Option<TextFlow>) -> MarkdownViewport {
        let height = bounds.height.min(self.rows);
        let max_scroll = self
            .document
            .text()
            .total_rows(bounds.width, flow)
            .saturating_sub(height);
        let scroll = if self.tail == Some(true) {
            max_scroll
        } else {
            self.heading_anchor
                .and_then(|heading| self.document.heading_row(heading, bounds.width, flow))
                .unwrap_or_else(|| self.scroll().min(max_scroll))
        };
        MarkdownViewport {
            flow,
            columns: bounds.width,
            scroll,
            max_scroll,
            height,
        }
    }

    pub(crate) fn sync_scroll(&mut self, scroll: u16) {
        self.document.text.set_scroll_y(scroll);
    }

    pub(crate) fn has_links(&self) -> bool {
        self.document
            .text()
            .spans
            .iter()
            .any(|span| span.target.is_some())
    }

    pub(crate) fn display(&self, focused: bool, scroll: u16) -> AttributedRichText {
        self.display_parts(focused, scroll, None)
    }

    /// Display the document, layering configured inline and table parts over
    /// each span's default style. Parts change paint only, so wrapping,
    /// heading rows and link targets use the same text.
    pub(crate) fn display_parts(
        &self,
        focused: bool,
        scroll: u16,
        parts: Option<&WidgetParts>,
    ) -> AttributedRichText {
        let document = &self.document;
        let mut text = parts
            .and_then(|parts| layer_regions(&document.text, &document.regions, parts))
            .unwrap_or_else(|| document.text.clone())
            .with_viewport(0, scroll, Some(self.rows));
        if focused && let Some(selected) = &self.selected_link {
            text.map_span_styles(|span| {
                if span.target.as_ref() == Some(selected) {
                    TextStyle {
                        background: Some(Color::Indexed(4)),
                        ..span.style
                    }
                } else {
                    span.style
                }
            });
        }
        text
    }

    pub(crate) fn input(
        &mut self,
        input: &crate::InteractionInput,
        viewport: MarkdownViewport,
        links: &[TextTarget],
    ) -> Option<crate::WidgetOutcome> {
        match input {
            crate::InteractionInput::Key { key, modifiers, .. }
                if *modifiers == crate::Modifiers::default() =>
            {
                self.key(key, viewport, links)
            }
            _ => None,
        }
    }

    fn key(
        &mut self,
        key: &crate::KeySymbol,
        viewport: MarkdownViewport,
        links: &[TextTarget],
    ) -> Option<crate::WidgetOutcome> {
        use crate::{KeySymbol, WidgetOutcome};
        let step = i32::from(viewport.height).max(1);
        let scroll = match key {
            KeySymbol::Up => -1,
            KeySymbol::Down => 1,
            KeySymbol::PageUp => -step,
            KeySymbol::PageDown => step,
            KeySymbol::Home => i32::MIN,
            KeySymbol::End => i32::MAX,
            KeySymbol::Left | KeySymbol::Right => {
                return self.select_link(links, *key == KeySymbol::Left);
            }
            KeySymbol::Enter => {
                let target = links
                    .iter()
                    .find(|target| Some(*target) == self.selected_link.as_ref())
                    .or_else(|| links.first())?
                    .clone();
                return Some(WidgetOutcome::TextActivated { target });
            }
            _ => return None,
        };
        Some(self.step(scroll, viewport, true).outcome())
    }

    pub(crate) fn wheel(&mut self, delta: i8, viewport: MarkdownViewport) -> ScrollMovement {
        self.step(i32::from(delta), viewport, false)
    }

    fn step(
        &mut self,
        delta: i32,
        viewport: MarkdownViewport,
        update_on_noop: bool,
    ) -> ScrollMovement {
        let scroll = i32::from(viewport.scroll)
            .saturating_add(delta)
            .clamp(0, i32::from(viewport.max_scroll)) as u16;
        if scroll != viewport.scroll || update_on_noop {
            self.document.text.set_scroll_y(scroll);
            self.heading_anchor = None;
            self.selected_link = None;
        }
        if self.tail.is_some() && (scroll != viewport.scroll || update_on_noop) {
            self.tail = Some(scroll >= viewport.max_scroll);
        }
        ScrollMovement {
            before: (0, usize::from(viewport.scroll)),
            after: (0, usize::from(scroll)),
        }
    }

    fn select_link(
        &mut self,
        links: &[TextTarget],
        backwards: bool,
    ) -> Option<crate::WidgetOutcome> {
        let index = self
            .selected_link
            .as_ref()
            .and_then(|selected| links.iter().position(|link| link == selected));
        let next = match index {
            Some(index) if backwards => index
                .checked_sub(1)
                .or_else(|| links.len().checked_sub(1))?,
            Some(index) => (index + 1) % links.len(),
            None if backwards => links.len().checked_sub(1)?,
            None => 0,
        };
        let target = links.get(next)?.clone();
        self.selected_link = Some(target.clone());
        Some(crate::WidgetOutcome::TextFocused { target })
    }
}
