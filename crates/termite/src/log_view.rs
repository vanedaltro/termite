//! Bounded log history and structured value rendering.

use std::{collections::VecDeque, num::NonZeroU16, ops::Range, time::Duration};

use serde_json::Value;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, EditorSyntax, LogHighlight, LogHighlightRule,
    MarkupError, Node, RenderedFrame, RichText, TextOverflow, TextSpan, TextStyle,
    syntax::{highlight_spans, rule_highlights},
};

/// Width controls for formatting a wrapped or rendered log entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogWidth {
    /// A fixed width for the entry, or `None` for the viewport width.
    pub width: Option<NonZeroU16>,
    /// Widen the entry to the viewport.
    pub expand: Option<bool>,
    /// Narrow the entry to the viewport; on unless set to `false`.
    pub shrink: Option<bool>,
}

impl LogWidth {
    pub(crate) fn negotiates(self, minimum: Option<NonZeroU16>) -> bool {
        self.expand.is_some() || self.shrink.is_some() || minimum.is_some()
    }

    pub(crate) fn resolve(
        self,
        viewport: NonZeroU16,
        preferred: u16,
        minimum: Option<NonZeroU16>,
    ) -> NonZeroU16 {
        let mut columns = preferred;
        if self.expand.unwrap_or(false) {
            columns = columns.max(viewport.get());
        }
        if self.shrink.unwrap_or(true) {
            columns = columns.min(viewport.get());
        }
        NonZeroU16::new(columns)
            .unwrap_or(NonZeroU16::MIN)
            .max(minimum.unwrap_or(NonZeroU16::MIN))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
// Writes are short-lived values consumed as they are applied.
#[allow(clippy::large_enum_variant)]
pub(crate) enum LogWrite {
    Entries(Vec<Vec<AttributedTextSpan>>),
    Wrapped(Vec<AttributedTextSpan>, LogWidth, Option<NonZeroU16>),
    Node(Node, LogWidth, Option<NonZeroU16>, NonZeroU16),
}

/// The options of [`Session::write_log_with`](crate::Session::write_log_with).
///
/// New fields may be added in a minor release, so build it with
/// [`WriteLogOptions::new`] and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct WriteLogOptions {
    /// Wrap the text to the log's width. A width in `width` also wraps.
    pub wrap: bool,
    /// The width controls of the written entry.
    pub width: LogWidth,
    /// The vertical scroll behavior after the write.
    pub scroll: LogScroll,
}

impl WriteLogOptions {
    /// No wrapping, the viewport width and the default scroll behavior.
    pub const fn new() -> Self {
        Self {
            wrap: false,
            width: LogWidth {
                width: None,
                expand: None,
                shrink: None,
            },
            scroll: LogScroll {
                scroll_end: None,
                animate: false,
            },
        }
    }

    /// Wrap the text, or not.
    pub const fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Use the width controls `width`.
    pub const fn with_width(mut self, width: LogWidth) -> Self {
        self.width = width;
        self
    }

    /// Scroll as `scroll` says after the write.
    pub fn with_scroll(mut self, scroll: impl Into<LogScroll>) -> Self {
        self.scroll = scroll.into();
        self
    }
}

/// Vertical scroll behavior for an individual log write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogScroll {
    /// `Some(true)` scrolls to the end after the write, `Some(false)` keeps the offset, and `None` follows the end only while the log is at it.
    pub scroll_end: Option<bool>,
    /// Animate the scroll to the end.
    pub animate: bool,
}

impl From<Option<bool>> for LogScroll {
    fn from(scroll_end: Option<bool>) -> Self {
        Self {
            scroll_end,
            animate: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TailMotion {
    from: usize,
    started: Duration,
}

const TAIL_SCROLL_DURATION: Duration = Duration::from_millis(200);

impl LogWrite {
    pub(crate) fn needs_viewport(&self) -> bool {
        match self {
            Self::Entries(_) => false,
            Self::Wrapped(_, options, _) | Self::Node(_, options, _, _) => options.width.is_none(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    spans: Vec<AttributedTextSpan>,
    rows: usize,
    columns: u16,
}

impl Entry {
    fn trim_front(&mut self, mut rows: usize) {
        self.rows -= rows;
        let (index, offset) = self
            .spans
            .iter()
            .enumerate()
            .find_map(|(index, span)| {
                for (offset, _) in span.span.text.match_indices('\n') {
                    rows -= 1;
                    if rows == 0 {
                        return Some((index, offset + 1));
                    }
                }
                None
            })
            .expect("the entry contains the rows being trimmed");

        self.spans.drain(..index);
        let first = &mut self.spans[0].span.text;
        *first = first.split_off(offset);
        self.columns = attributed_span_columns(&self.spans);
    }
}

/// An append-only log of styled entries with a scroll position.
///
/// Mount it with [`Widget::log`](crate::Widget::log).
///
/// ```
/// use termite::{LogView, Node, Widget};
///
/// let mut log = LogView::new(100, true);
/// log.append_plain("started");
/// log.append_plain("ready");
/// assert_eq!(log.len(), 2);
/// let node = Node::widget(1, Widget::log(log, 5));
/// # let _ = node;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogView {
    entries: VecDeque<Entry>,
    pub(crate) pending: VecDeque<(LogWrite, LogScroll)>,
    limit: usize,
    max_lines: Option<usize>,
    min_width: Option<NonZeroU16>,
    rows: usize,
    scroll_y: usize,
    scroll_x: u16,
    follow_tail: bool,
    pinned_to_tail: bool,
    hold_tail: bool,
    tail_motion: Option<TailMotion>,
    markup: bool,
    highlight: Option<LogHighlight>,
    highlight_rules: Vec<LogHighlightRule>,
}

impl LogView {
    /// A log that keeps at most `limit` entries (at least 1) and, with `follow_tail`, follows new entries at the end.
    pub fn new(limit: usize, follow_tail: bool) -> Self {
        Self {
            entries: VecDeque::new(),
            pending: VecDeque::new(),
            limit,
            max_lines: None,
            min_width: None,
            rows: 0,
            scroll_y: 0,
            scroll_x: 0,
            follow_tail,
            pinned_to_tail: follow_tail,
            hold_tail: false,
            tail_motion: None,
            markup: false,
            highlight: None,
            highlight_rules: Vec::new(),
        }
    }

    /// Bound the history by rendered lines as well as by entries.
    ///
    /// A partially retained entry counts as one entry. Zero retains no history.
    pub fn with_max_lines(mut self, max_lines: Option<usize>) -> Self {
        self.max_lines = max_lines;
        self.trim_history();
        self
    }

    /// Set a minimum width for writes which negotiate with the log viewport.
    pub fn with_min_width(mut self, width: Option<NonZeroU16>) -> Self {
        self.min_width = width;
        self
    }

    pub(crate) fn min_width(&self) -> Option<NonZeroU16> {
        self.min_width
    }

    pub(crate) fn retains_writes(&self) -> bool {
        self.limit != 0 && self.max_lines != Some(0)
    }

    /// Configure markup and syntax highlighting for formatted text writes.
    pub fn with_text_format(self, markup: bool, highlight: Option<EditorSyntax>) -> Self {
        self.with_highlight(markup, highlight.map(LogHighlight::from))
    }

    /// Configure markup and a built-in log highlighting profile.
    pub fn with_highlight(mut self, markup: bool, highlight: Option<LogHighlight>) -> Self {
        self.markup = markup;
        self.highlight = highlight;
        self
    }

    /// Use custom highlighting rules for formatted writes when the list is nonempty.
    pub fn with_highlight_rules(mut self, rules: Vec<LogHighlightRule>) -> Self {
        self.highlight_rules = rules;
        self
    }

    /// Prepare text for a formatted write. Markup is for trusted templates.
    pub fn format_text(&self, source: &str) -> Result<Vec<TextSpan>, MarkupError> {
        Ok(self
            .format_attributed_text(source)?
            .into_iter()
            .map(|span| span.span)
            .collect())
    }

    /// Prepare text while retaining inline attribute overrides.
    pub fn format_attributed_text(
        &self,
        source: &str,
    ) -> Result<Vec<AttributedTextSpan>, MarkupError> {
        let spans = if self.markup {
            AttributedRichText::from_markup(source)?.into_spans()
        } else {
            vec![TextSpan::plain(source).into()]
        };
        if !self.highlight_rules.is_empty() {
            return Ok(highlight_spans(spans, |text| {
                rule_highlights(&self.highlight_rules, text)
            }));
        }
        Ok(match self.highlight {
            Some(profile) => highlight_spans(spans, |text| profile.ranges(text)),
            None => spans,
        })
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
        if self.retains_writes() {
            self.pending.clone_from(&old.pending);
        } else {
            self.pending.clear();
        }
        self.rows = old.rows.saturating_sub(removed_rows);
        self.scroll_y = old.scroll_y.saturating_sub(removed_rows);
        self.scroll_x = old.scroll_x;
        self.pinned_to_tail = self.follow_tail && (old.pinned_to_tail || !old.follow_tail);
        self.hold_tail = self.pinned_to_tail && (old.hold_tail || old.tail_motion.is_some());
        self.tail_motion = old.tail_motion.map(|mut motion| {
            motion.from = motion.from.saturating_sub(removed_rows);
            motion
        });
        self.trim_history();
    }

    /// Append one entry of styled spans.
    pub fn append(&mut self, spans: Vec<TextSpan>) {
        self.append_entries([spans], None, 0);
    }

    /// Append entries with an optional one-write vertical scroll override.
    pub fn append_entries(
        &mut self,
        entries: impl IntoIterator<Item = Vec<TextSpan>>,
        scroll_end: Option<bool>,
        viewport_rows: u16,
    ) {
        self.append_entries_at(
            entries
                .into_iter()
                .map(|entry| entry.into_iter().map(Into::into).collect()),
            scroll_end.into(),
            viewport_rows,
            Duration::ZERO,
            false,
        );
    }

    pub(crate) fn append_entries_at(
        &mut self,
        entries: impl IntoIterator<Item = Vec<AttributedTextSpan>>,
        scroll: LogScroll,
        viewport_rows: u16,
        now: Duration,
        reduced: bool,
    ) {
        let mut entries = entries.into_iter().peekable();
        if !self.retains_writes() || entries.peek().is_none() {
            return;
        }
        self.advance_motion(now, viewport_rows, reduced);
        let tail_request = scroll.scroll_end.unwrap_or(self.pinned_to_tail);
        let animate = scroll.animate && tail_request && !reduced;
        if animate || scroll.scroll_end == Some(false) {
            self.scroll_y = self.offset(viewport_rows).1;
        }
        self.tail_motion = None;
        self.hold_tail = self.pinned_to_tail && (animate || scroll.scroll_end == Some(false));
        for spans in entries {
            self.push_entry(spans);
        }
        let tail = self.rows.saturating_sub(usize::from(viewport_rows));
        if animate && self.scroll_y < tail {
            self.tail_motion = Some(TailMotion {
                from: self.scroll_y,
                started: now,
            });
        } else if tail_request {
            self.hold_tail = false;
            if scroll.scroll_end == Some(true) {
                self.scroll_y = tail;
            }
        }
    }

    pub(crate) fn advance_motion(&mut self, now: Duration, rows: u16, reduced: bool) -> bool {
        let Some(motion) = self.tail_motion else {
            return false;
        };
        let previous = self.offset(rows).1;
        let tail = self.rows.saturating_sub(usize::from(rows));
        let elapsed = now.saturating_sub(motion.started);
        if elapsed >= TAIL_SCROLL_DURATION || reduced {
            self.scroll_y = tail;
            self.tail_motion = None;
            self.hold_tail = false;
        } else {
            let from = motion.from.min(tail);
            let step = (tail - from) as u128 * elapsed.as_nanos() / TAIL_SCROLL_DURATION.as_nanos();
            self.scroll_y = from + step as usize;
        }
        previous != self.offset(rows).1
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.tail_motion.is_some()
    }

    fn push_entry(&mut self, spans: Vec<AttributedTextSpan>) {
        let rows = spans
            .iter()
            .map(|span| span.span.text.bytes().filter(|&byte| byte == b'\n').count())
            .fold(1usize, usize::saturating_add);
        if self.entries.len() == self.limit
            && let Some(removed) = self.entries.pop_front()
        {
            self.rows = self.rows.saturating_sub(removed.rows);
            self.scroll_y = self.scroll_y.saturating_sub(removed.rows);
        }
        self.rows = self.rows.saturating_add(rows);
        let columns = attributed_span_columns(&spans);
        self.entries.push_back(Entry {
            spans,
            rows,
            columns,
        });
        self.trim_history();
    }

    fn trim_history(&mut self) {
        let Some(limit) = self.max_lines else {
            return;
        };
        let overflow = self.rows.saturating_sub(limit);
        if overflow == 0 {
            return;
        }
        let mut remaining = overflow;
        while remaining != 0 {
            let entry = self.entries.front_mut().expect("overflow requires history");
            if remaining < entry.rows {
                entry.trim_front(remaining);
                break;
            }
            remaining -= entry.rows;
            self.entries.pop_front();
        }
        self.rows = limit;
        self.scroll_y = self.scroll_y.saturating_sub(overflow);
        if let Some(motion) = &mut self.tail_motion {
            motion.from = motion.from.saturating_sub(overflow);
        }
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        self.entries
            .iter()
            .map(|entry| entry.columns)
            .max()
            .unwrap_or(0)
    }

    /// Append one entry of plain text.
    pub fn append_plain(&mut self, text: impl Into<String>) {
        self.append(vec![TextSpan::plain(text)]);
    }

    /// Append an entry with inline attribute overrides.
    pub fn append_attributed(&mut self, spans: Vec<AttributedTextSpan>) {
        self.append_entries_at([spans], LogScroll::default(), 0, Duration::ZERO, false);
    }

    /// Wrap at the given width before retaining the entry.
    pub fn append_wrapped(&mut self, spans: Vec<TextSpan>, width: NonZeroU16) {
        self.append(RichText::new(spans).word_wrapped_spans(width));
    }

    /// Append a structured value using the same formatting as a standalone value view.
    pub fn append_value(&mut self, value: &Value) {
        self.append(display_value(value).spans);
    }

    /// Retain the styled cells and inline targets of a rendered frame.
    pub fn append_frame(&mut self, frame: &RenderedFrame) {
        self.append_entries_at(
            frame_spans(frame),
            LogScroll::default(),
            0,
            Duration::ZERO,
            false,
        );
    }

    /// Remove all entries and restore the configured initial scroll behavior.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.pending.clear();
        self.rows = 0;
        self.scroll_x = 0;
        self.scroll_y = 0;
        self.pinned_to_tail = self.follow_tail;
        self.hold_tail = false;
        self.tail_motion = None;
    }

    /// The plain text of the newest entry.
    pub(crate) fn last_text(&self) -> Option<String> {
        let entry = self.entries.back()?;
        let text: String = entry
            .spans
            .iter()
            .map(|span| span.span.text.as_str())
            .collect();
        Some(text.trim_end_matches('\n').to_owned())
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the log has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Change the viewport origin. Explicitly returning to the tail resumes following.
    pub fn scroll_to(&mut self, column: u16, row: usize, viewport_rows: u16) {
        self.scroll_x = column;
        let tail = self.rows.saturating_sub(usize::from(viewport_rows));
        self.scroll_y = row.min(tail);
        self.pinned_to_tail = self.follow_tail && self.scroll_y == tail;
        self.hold_tail = false;
        self.tail_motion = None;
    }

    pub(crate) fn scroll_wheel(
        &mut self,
        x: i8,
        y: i8,
        viewport_columns: u16,
        viewport_rows: u16,
    ) -> crate::widget::ScrollMovement {
        let (before_x, before_y) = self.offset(viewport_rows);
        let mut after_x = before_x.saturating_add_signed(i16::from(x));
        if x > 0 {
            let right_edge = self.intrinsic_columns().saturating_sub(viewport_columns);
            // An explicit crop may already be past the right wheel limit.
            after_x = after_x.min(right_edge.max(before_x));
        }
        let after_y = before_y
            .saturating_add_signed(isize::from(y))
            .min(self.rows.saturating_sub(usize::from(viewport_rows)));
        if after_y != before_y {
            self.scroll_to(after_x, after_y, viewport_rows);
        } else {
            self.scroll_x = after_x;
        }
        crate::widget::ScrollMovement {
            before: (usize::from(before_x), before_y),
            after: (usize::from(after_x), after_y),
        }
    }

    /// The scroll offset in a viewport `viewport_rows` tall: the column and the first visible row.
    pub fn offset(&self, viewport_rows: u16) -> (u16, usize) {
        let tail = self.rows.saturating_sub(usize::from(viewport_rows));
        let row = if self.pinned_to_tail && !self.hold_tail {
            tail
        } else {
            self.scroll_y.min(tail)
        };
        (self.scroll_x, row)
    }

    /// Whether the log is following new entries at its end.
    pub fn following(&self) -> bool {
        self.pinned_to_tail
    }

    /// Draw the visible rows of a viewport `viewport_rows` tall as plain styled text.
    pub fn display(&self, viewport_rows: u16) -> RichText {
        self.display_attributed(viewport_rows).into_text()
    }

    /// Draw the visible rows of a viewport `viewport_rows` tall as attributed text.
    pub fn display_attributed(&self, viewport_rows: u16) -> AttributedRichText {
        let mut spans = Vec::new();
        let (column, mut skip) = self.offset(viewport_rows);
        let mut available = usize::from(viewport_rows);
        let mut first = true;
        for entry in &self.entries {
            if available == 0 {
                break;
            }
            if skip >= entry.rows {
                skip -= entry.rows;
                continue;
            }
            if !first {
                spans.push(TextSpan::plain("\n").into());
            }
            first = false;
            let rows = available.min(entry.rows - skip);
            append_visible_lines(&mut spans, &entry.spans, skip..skip + rows);
            available -= rows;
            skip = 0;
        }
        AttributedRichText::new(spans)
            .with_flow(crate::TextAlign::Start, TextOverflow::Clip)
            .with_viewport(column, 0, Some(viewport_rows))
    }
}

pub(crate) fn frame_spans(frame: &RenderedFrame) -> Option<Vec<AttributedTextSpan>> {
    let size = frame.size();
    if frame.cells().is_empty() {
        return None;
    }
    let mut spans: Vec<AttributedTextSpan> = Vec::new();
    for row in 0..size.rows {
        if row != 0 {
            spans.push(TextSpan::plain("\n").into());
        }
        let start = spans.len();
        for column in 0..size.columns {
            let cell = frame.cell(column, row).expect("within frame bounds");
            if cell.width == 0 {
                continue;
            }
            let style = TextStyle {
                foreground: Some(cell.style.foreground),
                background: Some(cell.style.background),
                bold: Some(cell.style.bold),
            };
            let attributes = frame
                .text_attributes(column, row)
                .expect("within frame bounds")
                .into();
            let target = frame.text_target(column, row).map(|(_, target)| target);
            if spans.len() == start
                || spans.last().is_none_or(|span| {
                    span.span.style != style
                        || span.span.target.as_ref() != target
                        || span.attributes != attributes
                })
            {
                spans.push(AttributedTextSpan {
                    span: TextSpan {
                        text: String::new(),
                        style,
                        target: target.cloned(),
                    },
                    attributes,
                });
            }
            let span = spans.last_mut().expect("a span exists for this cell");
            // Prevent adjacent rendered cells from joining into a new grapheme.
            if column != 0 {
                span.span.text.push('\u{200b}');
            }
            span.span.text.push_str(&cell.symbol);
        }
    }
    Some(spans)
}

fn append_visible_lines(
    output: &mut Vec<AttributedTextSpan>,
    spans: &[AttributedTextSpan],
    window: Range<usize>,
) {
    let mut row = 0;
    for span in spans {
        let mut start = 0;
        let mut end = span.span.text.len();
        for (line_end, _) in span.span.text.match_indices('\n') {
            if row < window.start {
                start = line_end + 1;
            }
            row += 1;
            if row == window.end {
                end = line_end + 1;
                break;
            }
        }
        if row >= window.start && start < end {
            output.push(AttributedTextSpan {
                span: TextSpan {
                    text: span.span.text[start..end].into(),
                    style: span.span.style,
                    target: span.span.target.clone(),
                },
                attributes: span.attributes,
            });
        }
        if row >= window.end {
            break;
        }
    }
}

pub(crate) fn attributed_span_columns(spans: &[AttributedTextSpan]) -> u16 {
    let text: String = spans.iter().map(|span| span.span.text.as_str()).collect();
    crate::render::text_columns(&text)
}

impl LogView {
    /// Display a JSON value as rich text, with explicit quotes for strings
    /// and a stable key order, as [`Session::append_log_value`] writes it.
    ///
    /// ```
    /// use termite::LogView;
    ///
    /// let text = LogView::display_value(&serde_json::json!({"ready": true}));
    /// assert!(!text.spans.is_empty());
    /// ```
    ///
    /// [`Session::append_log_value`]: crate::Session::append_log_value
    pub fn display_value(value: &Value) -> RichText {
        display_value(value)
    }
}

/// Display data with explicit quotes for strings and a stable JSON key order.
pub(crate) fn display_value(value: &Value) -> RichText {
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
