//! Markdown documents rendered as styled, navigable terminal text.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, RichText, TextAttributeOverrides, TextFlow,
    TextSpan, TextStyle, TextTarget, widget::ScrollMovement,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub title: String,
    first_span: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownDocument {
    text: AttributedRichText,
    headings: Vec<Heading>,
}

impl MarkdownDocument {
    /// Parse CommonMark and tables. Raw HTML is shown literally.
    pub fn parse(source: &str) -> Self {
        let mut output = MarkdownBuilder::default();
        for event in Parser::new_ext(
            source,
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH,
        ) {
            match event {
                Event::Start(tag) => output.start(tag),
                Event::End(tag) => output.end(tag),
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
        Self {
            text: AttributedRichText::new(output.spans),
            headings: output.headings,
        }
    }

    pub fn text(&self) -> &RichText {
        self.text.as_text()
    }

    pub fn into_text(self) -> RichText {
        self.text.into_text()
    }

    pub fn attributed_text(&self) -> &AttributedRichText {
        &self.text
    }

    pub fn into_attributed_text(self) -> AttributedRichText {
        self.text
    }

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
                    self.write(" │ ", false);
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
            .is_some_and(|span| !span.span.text.ends_with('\n'))
        {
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
    pub fn new(document: MarkdownDocument, rows: u16) -> Self {
        Self {
            document,
            rows: rows.max(1),
            selected_link: None,
            heading_anchor: None,
        }
    }

    pub fn headings(&self) -> &[Heading] {
        self.document.headings()
    }

    pub fn scroll(&self) -> u16 {
        self.document.text.as_text().scroll_y
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        crate::render::span_columns(&self.document.text().spans)
    }

    pub(crate) fn retain(&mut self, previous: &Self) {
        if self.document.text().spans == previous.document.text().spans {
            self.document.text.set_scroll_y(previous.scroll());
            self.selected_link = previous.selected_link.clone();
            self.heading_anchor = previous.heading_anchor;
        }
    }

    pub(crate) fn jump(&mut self, heading: usize, columns: u16, flow: Option<TextFlow>) -> bool {
        let Some(scroll) = self.document.heading_row(heading, columns, flow) else {
            return false;
        };
        self.document.text.set_scroll_y(scroll);
        self.heading_anchor = Some(heading);
        self.selected_link = None;
        true
    }

    pub(crate) fn viewport(&self, bounds: crate::Rect, flow: Option<TextFlow>) -> MarkdownViewport {
        let height = bounds.height.min(self.rows);
        let max_scroll = self
            .document
            .text()
            .total_rows(bounds.width, flow)
            .saturating_sub(height);
        let scroll = self
            .heading_anchor
            .and_then(|heading| self.document.heading_row(heading, bounds.width, flow))
            .unwrap_or_else(|| self.scroll().min(max_scroll));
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
        let mut text = self
            .document
            .text
            .clone()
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
