//! Markdown documents rendered as styled, navigable terminal text.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::{Color, RichText, TextSpan, TextStyle, TextTarget};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub title: String,
    first_span: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownDocument {
    text: RichText,
    headings: Vec<Heading>,
}

impl MarkdownDocument {
    /// Parse CommonMark and tables. Raw HTML is shown literally.
    pub fn parse(source: &str) -> Self {
        let mut output = MarkdownBuilder::default();
        for event in Parser::new_ext(source, Options::ENABLE_TABLES) {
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
            text: RichText::new(output.spans),
            headings: output.headings,
        }
    }

    pub fn text(&self) -> &RichText {
        &self.text
    }

    pub fn into_text(self) -> RichText {
        self.text
    }

    pub fn headings(&self) -> &[Heading] {
        &self.headings
    }

    /// Scroll to the named heading's visual line at the current viewport width.
    pub fn reveal_heading(&mut self, heading: usize, width: u16) -> bool {
        let Some(heading) = self.headings.get(heading) else {
            return false;
        };
        if width == 0 {
            return false;
        }
        let mut prefix = RichText {
            spans: self.text.spans[..heading.first_span].to_vec(),
            align: self.text.align,
            overflow: self.text.overflow,
            ..RichText::default()
        };
        prefix.spans.push(TextSpan::plain("x"));
        self.text.scroll_y = prefix
            .layout(width, u16::MAX)
            .last()
            .map_or(0, |glyph| glyph.row);
        true
    }
}

#[derive(Default)]
struct MarkdownBuilder {
    spans: Vec<TextSpan>,
    headings: Vec<Heading>,
    heading: Option<Heading>,
    emphasis: usize,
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
            Tag::Strong | Tag::Emphasis => self.emphasis += 1,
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
            TagEnd::Strong | TagEnd::Emphasis => self.emphasis = self.emphasis.saturating_sub(1),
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
            bold: (self.heading.is_some() || self.emphasis > 0 || self.table_head).then_some(true),
            ..TextStyle::default()
        };
        self.spans.push(TextSpan {
            text: text.into(),
            style,
            target: self.link.last().map(|url| TextTarget::Link(url.clone())),
        });
    }

    fn newline(&mut self) {
        if self
            .spans
            .last()
            .is_some_and(|span| !span.text.ends_with('\n'))
        {
            self.spans.push(TextSpan::plain("\n"));
        }
    }
}
