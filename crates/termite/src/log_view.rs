//! Bounded log history and structured value rendering.

use std::collections::VecDeque;

use serde_json::Value;

use crate::{Color, RichText, TextOverflow, TextSpan, TextStyle};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    spans: Vec<TextSpan>,
    rows: usize,
    columns: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogView {
    entries: VecDeque<Entry>,
    limit: usize,
    rows: usize,
    scroll_y: usize,
    scroll_x: u16,
    follow_tail: bool,
    pinned_to_tail: bool,
}

impl LogView {
    pub fn new(limit: usize, follow_tail: bool) -> Self {
        Self {
            entries: VecDeque::new(),
            limit,
            rows: 0,
            scroll_y: 0,
            scroll_x: 0,
            follow_tail,
            pinned_to_tail: follow_tail,
        }
    }

    pub(crate) fn retain(&mut self, old: &Self) {
        let skip = old.entries.len().saturating_sub(self.limit);
        let removed_rows = old
            .entries
            .iter()
            .take(skip)
            .map(|entry| entry.rows)
            .fold(0usize, usize::saturating_add);
        self.entries = old.entries.iter().skip(skip).cloned().collect();
        self.rows = old.rows.saturating_sub(removed_rows);
        self.scroll_y = old.scroll_y.saturating_sub(removed_rows);
        self.scroll_x = old.scroll_x;
        self.pinned_to_tail = self.follow_tail && (old.pinned_to_tail || !old.follow_tail);
    }

    pub fn append(&mut self, spans: Vec<TextSpan>) {
        if self.limit == 0 {
            return;
        }
        let rows = spans
            .iter()
            .map(|span| span.text.bytes().filter(|&byte| byte == b'\n').count())
            .fold(1usize, usize::saturating_add);
        if self.entries.len() == self.limit
            && let Some(removed) = self.entries.pop_front()
        {
            self.rows = self.rows.saturating_sub(removed.rows);
            self.scroll_y = self.scroll_y.saturating_sub(removed.rows);
        }
        self.rows = self.rows.saturating_add(rows);
        let columns = crate::render::span_columns(&spans);
        self.entries.push_back(Entry {
            spans,
            rows,
            columns,
        });
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        self.entries
            .iter()
            .map(|entry| entry.columns)
            .max()
            .unwrap_or(0)
    }

    pub fn append_plain(&mut self, text: impl Into<String>) {
        self.append(vec![TextSpan::plain(text)]);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Change the viewport origin. Explicitly returning to the tail resumes following.
    pub fn scroll_to(&mut self, column: u16, row: usize, viewport_rows: u16) {
        self.scroll_x = column;
        let tail = self.rows.saturating_sub(usize::from(viewport_rows));
        self.scroll_y = row.min(tail);
        self.pinned_to_tail = self.follow_tail && self.scroll_y == tail;
    }

    pub fn offset(&self, viewport_rows: u16) -> (u16, usize) {
        let tail = self.rows.saturating_sub(usize::from(viewport_rows));
        let row = if self.pinned_to_tail {
            tail
        } else {
            self.scroll_y.min(tail)
        };
        (self.scroll_x, row)
    }

    pub fn following(&self) -> bool {
        self.pinned_to_tail
    }

    pub fn display(&self, viewport_rows: u16) -> RichText {
        let mut spans = Vec::new();
        for (index, entry) in self.entries.iter().enumerate() {
            if index != 0 {
                spans.push(TextSpan::plain("\n"));
            }
            spans.extend(entry.spans.iter().cloned());
        }
        let (column, row) = self.offset(viewport_rows);
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            scroll_x: column,
            scroll_y: u16::try_from(row).unwrap_or(u16::MAX),
            rows: Some(viewport_rows),
            ..RichText::default()
        }
    }
}

/// Display data with explicit quotes for strings and a stable JSON key order.
pub fn display_value(value: &Value) -> RichText {
    let formatted = serde_json::to_string_pretty(value).unwrap_or_else(|_| "null".into());
    let mut spans = Vec::new();
    for (line_number, line) in formatted.lines().enumerate() {
        if line_number > 0 {
            spans.push(TextSpan::plain("\n"));
        }
        if let Some(key_end) = json_key_end(line) {
            spans.push(TextSpan::plain(&line[..key_end]).styled(TextStyle {
                foreground: Some(Color::Cyan),
                ..TextStyle::default()
            }));
            spans.push(TextSpan::plain(&line[key_end..]));
        } else {
            spans.push(TextSpan::plain(line));
        }
    }
    RichText::new(spans)
}

fn json_key_end(line: &str) -> Option<usize> {
    let trimmed = line.trim_start();
    let mut escaped = false;
    let start = line.len() - trimmed.len();
    let tail = trimmed.strip_prefix('"')?;
    for (offset, character) in tail.char_indices() {
        if !escaped && character == '"' {
            let remaining = &tail[offset + 1..];
            return remaining.starts_with(':').then_some(start + offset + 2);
        }
        escaped = !escaped && character == '\\';
    }
    None
}
