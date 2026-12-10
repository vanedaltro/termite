//! Keyed terminal tables with a scrolling body and optional pinned bands.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU16;
use std::ops::Range;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, Key, KeySymbol, Rect, RichText, TextAlign,
    TextAttributeOverrides, TextFlow, TextOverflow, TextSpan, TextStyle, ThemeAppearance,
    WidgetOutcome,
    parts::{Part, PartStyle, WidgetParts},
    widget::ScrollMovement,
};

/// A column of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableColumn {
    /// The column's key, unique in the table.
    pub key: Key,
    /// The header text.
    pub header: String,
    /// The width in cells; at least 1. [`Table::with_auto_columns`] measures it instead.
    pub width: u16,
    /// The footer text, shown when the table has a footer.
    pub footer: Option<String>,
}

/// A row of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableRow {
    /// The row's key, unique in the table.
    pub key: Key,
    /// The cell text, keyed by column.
    #[serde(deserialize_with = "deserialize_cells")]
    pub cells: BTreeMap<Key, String>,
}

impl TableRow {
    /// A row with `key` and cell text keyed by column.
    pub fn new(key: Key, cells: impl IntoIterator<Item = (Key, String)>) -> Self {
        Self {
            key,
            cells: cells.into_iter().collect(),
        }
    }
}

fn deserialize_cells<'de, D>(deserializer: D) -> Result<BTreeMap<Key, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let strings = BTreeMap::<String, String>::deserialize(deserializer)?;
    let mut cells = BTreeMap::new();
    for (key, value) in strings {
        let column: Key = key.parse().map_err(D::Error::custom)?;
        if cells.insert(column, value).is_some() {
            return Err(D::Error::custom("duplicate table column key"));
        }
    }
    Ok(cells)
}

/// What a table's cursor selects.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TableSelection {
    /// One cell.
    #[default]
    Cell,
    /// A whole row.
    Row,
    /// A whole column.
    Column,
}

/// Which color wins when the selection cursor and a cell span both supply it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableCursorPriority {
    /// The cursor's color wins.
    Cursor,
    /// The cell span's color wins.
    Cell,
}

impl TableCursorPriority {
    fn color(self, cursor: Option<Color>, cell: Option<Color>) -> Option<Color> {
        match self {
            Self::Cursor => cursor.or(cell),
            Self::Cell => cell.or(cursor),
        }
    }
}

/// Selection styling and independent foreground and background color priorities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableCursorStyle {
    /// The selection's style.
    pub style: TextStyle,
    /// Which foreground wins.
    pub foreground_priority: TableCursorPriority,
    /// Which background wins.
    pub background_priority: TableCursorPriority,
}

impl Default for TableCursorStyle {
    fn default() -> Self {
        Self {
            style: TextStyle {
                foreground: Some(Color::Cyan),
                bold: Some(true),
                ..TextStyle::default()
            },
            foreground_priority: TableCursorPriority::Cursor,
            background_priority: TableCursorPriority::Cell,
        }
    }
}

/// The selected row and column; `None` on an axis the selection spans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TablePosition {
    /// The selected row's key.
    pub row: Option<Key>,
    /// The selected column's key.
    pub column: Option<Key>,
}

/// A row can reserve terminal lines or measure wrapped cell content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRowHeight {
    /// This many lines.
    Fixed(u16),
    /// As many lines as the tallest wrapped cell needs.
    Auto,
}

/// Optional alternation for body rows and a separate style for pinned rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TableRowStyles {
    /// The style of even body rows.
    pub even: TextStyle,
    /// The style of odd body rows.
    pub odd: TextStyle,
    /// The style of pinned rows.
    pub pinned: TextStyle,
}

/// A key in a stable table sort, with optional numeric comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableSort {
    /// The column to sort by.
    pub column: Key,
    /// Sort from largest to smallest.
    #[serde(default)]
    pub descending: bool,
    /// Compare the cells as numbers instead of text.
    #[serde(default)]
    pub numeric: bool,
}

enum SortValue<'a> {
    Text(Cow<'a, str>),
    Number(f64),
    Missing,
}

impl SortValue<'_> {
    fn compare(&self, other: &Self, descending: bool) -> Ordering {
        let ordering = match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Number(a), Self::Number(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (Self::Missing, Self::Missing) => return Ordering::Equal,
            (Self::Missing, _) => return Ordering::Greater,
            (_, Self::Missing) => return Ordering::Less,
            _ => unreachable!("sort modes are fixed by column"),
        };
        if descending {
            ordering.reverse()
        } else {
            ordering
        }
    }
}

#[derive(Clone, Copy)]
struct CellStyle {
    row: TextStyle,
    cursor: Option<TableCursorStyle>,
    hover_background: Option<Color>,
    padding: [u16; 2],
    /// Text attributes of a `table-cursor` part, layered over a cursor cell's spans.
    cursor_attributes: TextAttributeOverrides,
    /// A band intersection part layered over the cell's resolved paint.
    part: Option<PartStyle>,
}

impl CellStyle {
    fn span(
        self,
        text: impl Into<String>,
        style: TextStyle,
        attributes: TextAttributeOverrides,
    ) -> AttributedTextSpan {
        let own = PartStyle {
            style: self.apply(style),
            attributes,
        };
        let own = if self.cursor.is_some() {
            PartStyle {
                style: TextStyle::default(),
                attributes: self.cursor_attributes,
            }
            .over(own)
        } else {
            own
        };
        PartStyle::layer(self.part, own).span(text)
    }

    fn apply(self, span: TextStyle) -> TextStyle {
        let mut style = span;
        if let Some(cursor) = self.cursor {
            style.foreground = cursor
                .foreground_priority
                .color(cursor.style.foreground, style.foreground);
            style.background = cursor
                .background_priority
                .color(cursor.style.background, style.background);
            style.bold = cursor.style.bold.or(style.bold);
        }
        TextStyle {
            foreground: style.foreground.or(self.row.foreground),
            background: style
                .background
                .or(self.hover_background)
                .or(self.row.background),
            bold: style.bold.or(self.row.bold),
        }
    }
}

#[derive(Clone, Copy)]
struct TableHit {
    row: Option<usize>,
    column: Option<usize>,
}

impl TableHit {
    fn contains(self, row: Option<usize>, column: Option<usize>, mode: TableSelection) -> bool {
        match mode {
            TableSelection::Cell => self.row == row && self.column == column,
            TableSelection::Row => self.row == row,
            TableSelection::Column => self.column == column,
        }
    }
}

const WRAPPED_CELL: TextFlow = TextFlow {
    align: TextAlign::Start,
    overflow: TextOverflow::Wrap,
    word_wrap: true,
    line_breaks: crate::text::LineBreaks::Spaces,
};

/// Labels keyed by row, displayed in a separate pinned band.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableRowLabels {
    /// The labels, keyed by row.
    #[serde(deserialize_with = "deserialize_cells")]
    pub labels: BTreeMap<Key, String>,
    /// A fixed content width, or `None` to fit the longest label.
    pub width: Option<u16>,
    /// Whether the label band is shown.
    pub visible: bool,
}

impl Default for TableRowLabels {
    fn default() -> Self {
        Self {
            labels: BTreeMap::new(),
            width: None,
            visible: true,
        }
    }
}

/// How a [`Table`] is laid out and what it selects.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct TableOptions {
    /// The height in rows, including the header and footer; at least 1. Defaults to 6.
    pub height: u16,
    /// Body rows pinned at the top while the rest scroll.
    pub pinned_rows: usize,
    /// Columns pinned at the left while the rest scroll.
    pub pinned_columns: usize,
    /// Show the header row. On by default.
    pub header: bool,
    /// Show the footer row.
    pub footer: bool,
    /// What the cursor selects.
    pub selection: TableSelection,
}

impl Default for TableOptions {
    fn default() -> Self {
        Self {
            height: 6,
            pinned_rows: 0,
            pinned_columns: 0,
            header: true,
            footer: false,
            selection: TableSelection::Cell,
        }
    }
}

impl TableOptions {
    /// A six-row table with a header that selects cells, the same as
    /// `Default`.
    ///
    /// ```
    /// use termite::{TableOptions, TableSelection};
    ///
    /// let options = TableOptions::new()
    ///     .with_height(10)
    ///     .with_pinned_rows(1)
    ///     .with_selection(TableSelection::Row);
    /// assert_eq!(options.height, 10);
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the height in rows, including the header and footer.
    pub fn with_height(mut self, height: u16) -> Self {
        self.height = height;
        self
    }

    /// Pin `rows` body rows at the top.
    pub fn with_pinned_rows(mut self, rows: usize) -> Self {
        self.pinned_rows = rows;
        self
    }

    /// Pin `columns` columns at the left.
    pub fn with_pinned_columns(mut self, columns: usize) -> Self {
        self.pinned_columns = columns;
        self
    }

    /// Show the header row, or not.
    pub fn with_header(mut self, header: bool) -> Self {
        self.header = header;
        self
    }

    /// Show the footer row, or not.
    pub fn with_footer(mut self, footer: bool) -> Self {
        self.footer = footer;
        self
    }

    /// Set what the cursor selects.
    pub fn with_selection(mut self, selection: TableSelection) -> Self {
        self.selection = selection;
        self
    }
}

const TABLE_REVEAL_DURATION: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TableReveal {
    from: (usize, usize),
    initial_target: (usize, usize),
    indices: (Option<usize>, Option<usize>),
    started: Duration,
    elapsed: Duration,
    initial_bounds: Rect,
}

impl TableReveal {
    fn offsets(self, table: &Table, bounds: Rect) -> (usize, usize) {
        let (from, to) = if bounds.width == self.initial_bounds.width
            && bounds.height == self.initial_bounds.height
        {
            (self.from, self.initial_target)
        } else {
            let from = table.clamp_offsets(self.from, bounds);
            (from, table.reveal_offsets(self.indices, bounds, from))
        };
        let interpolate = |start: usize, end: usize| {
            let step = start.abs_diff(end) as u128 * self.elapsed.as_nanos()
                / TABLE_REVEAL_DURATION.as_nanos();
            if end >= start {
                start + step as usize
            } else {
                start - step as usize
            }
        };
        (interpolate(from.0, to.0), interpolate(from.1, to.1))
    }
}

/// A scrollable table with pinned rows and columns, a cursor and sorting.
///
/// Mount it with [`Widget::table`](crate::Widget::table).
///
/// ```
/// use termite::{Node, Session, Size, Table, TableColumn, TableOptions, TableRow, Theme, Widget};
///
/// # fn main() -> Result<(), termite::Error> {
/// let columns = vec![TableColumn { key: 1, header: "Name".into(), width: 6, footer: None }];
/// let rows = vec![TableRow::new(10, [(1, "Ada".to_string())])];
/// let table = Table::new(columns, rows, TableOptions::default());
/// assert_eq!(table.selection().row, Some(10));
///
/// let mut session = Session::headless(Size::new(10, 6), Theme::default())?;
/// session.submit(Node::widget(1, Widget::table(table)))?;
/// session.draw()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    columns: Vec<TableColumn>,
    auto_columns: HashSet<Key>,
    rows: Vec<TableRow>,
    styled_cells: BTreeMap<(Key, Key), AttributedRichText>,
    row_heights: BTreeMap<Key, TableRowHeight>,
    row_styles: TableRowStyles,
    row_ends: Vec<usize>,
    options: TableOptions,
    header_height: NonZeroU16,
    cell_padding: [u16; 2],
    row_labels: TableRowLabels,
    label_width: u16,
    show_cursor: bool,
    activate_on_cursor_click: bool,
    cursor_style: TableCursorStyle,
    cursor: TablePosition,
    reveal: Option<TableReveal>,
    left: usize,
    top: usize,
}

impl Table {
    /// A table of `columns` and `rows`, with the cursor on the first cell.
    pub fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>, options: TableOptions) -> Self {
        let cursor = TablePosition {
            row: rows.first().map(|item| item.key),
            column: columns.first().map(|item| item.key),
        };
        let row_ends = (1..=rows.len()).collect();
        Self {
            columns,
            auto_columns: HashSet::new(),
            rows,
            styled_cells: BTreeMap::new(),
            row_heights: BTreeMap::new(),
            row_styles: TableRowStyles::default(),
            row_ends,
            options,
            header_height: NonZeroU16::MIN,
            cell_padding: [0, 1],
            row_labels: TableRowLabels::default(),
            label_width: 0,
            show_cursor: true,
            activate_on_cursor_click: false,
            cursor_style: TableCursorStyle::default(),
            cursor,
            reveal: None,
            left: 0,
            top: 0,
        }
    }

    /// Set styled cell content keyed by `(row, column)`.
    /// It takes precedence over the plain text at those positions.
    pub fn with_styled_cells(self, cells: BTreeMap<(Key, Key), Vec<TextSpan>>) -> Self {
        self.with_attributed_cells(
            cells
                .into_iter()
                .map(|(position, spans)| (position, spans.into_iter().map(Into::into).collect()))
                .collect(),
        )
    }

    /// Set cell content and inline attributes keyed by `(row, column)`.
    pub fn with_attributed_cells(
        mut self,
        cells: BTreeMap<(Key, Key), Vec<AttributedTextSpan>>,
    ) -> Self {
        self.styled_cells = cells
            .into_iter()
            .map(|(position, mut spans)| {
                // Selection and activation belong to the table cell.
                for span in &mut spans {
                    span.span.target = None;
                }
                (
                    position,
                    AttributedRichText::new(spans).with_flow(TextAlign::Start, TextOverflow::Clip),
                )
            })
            .collect();
        self.measure_columns();
        if !self.row_heights.is_empty() {
            self.measure_rows();
        }
        self
    }

    /// Measure the specified columns from their headers, footers, and cells.
    pub fn with_auto_columns(mut self, columns: impl IntoIterator<Item = Key>) -> Self {
        self.auto_columns.extend(columns);
        self.measure_columns();
        if !self.row_heights.is_empty() {
            self.measure_rows();
        }
        self
    }

    fn measure_columns(&mut self) {
        use crate::render::{span_columns, text_columns};
        for column in self
            .columns
            .iter_mut()
            .filter(|column| self.auto_columns.contains(&column.key))
        {
            let mut width =
                text_columns(&column.header).max(column.footer.as_deref().map_or(0, text_columns));
            for row in &self.rows {
                let cell = if let Some(text) = self.styled_cells.get(&(row.key, column.key)) {
                    span_columns(&text.as_text().spans)
                } else {
                    row.cells
                        .get(&column.key)
                        .map_or(0, |text| text_columns(text))
                };
                width = width.max(cell);
            }
            column.width = width.max(1);
        }
    }

    /// Reserve terminal lines for the visible header and wrap column labels within them.
    pub fn with_header_height(mut self, lines: NonZeroU16) -> Self {
        self.header_height = lines;
        self
    }

    /// Set the number of cells on each side of data cells, headers, footers and row labels.
    pub fn with_cell_padding(mut self, cells: u16) -> Self {
        self.cell_padding = [cells; 2];
        self
    }

    /// Configure the row-label band independently of the data columns.
    pub fn with_row_labels(mut self, row_labels: TableRowLabels) -> Self {
        if row_labels.visible && !row_labels.labels.is_empty() {
            self.label_width = row_labels.width.unwrap_or_else(|| {
                row_labels
                    .labels
                    .values()
                    .flat_map(|label| label.split(['\r', '\n']))
                    .map(crate::render::text_columns)
                    .max()
                    .unwrap_or_default()
                    .max(1)
            });
        } else {
            self.label_width = 0;
        }
        self.row_labels = row_labels;
        if !self.row_heights.is_empty() {
            self.measure_rows();
        }
        self
    }

    /// Configure fixed or content-sized heights keyed by row. Other rows use one line.
    pub fn with_row_heights(mut self, heights: BTreeMap<Key, TableRowHeight>) -> Self {
        self.row_heights = heights;
        self.measure_rows();
        self
    }

    /// Style even and odd body rows and pinned rows independently.
    pub fn with_row_styles(mut self, styles: TableRowStyles) -> Self {
        self.row_styles = styles;
        self
    }

    fn measure_rows(&mut self) {
        let mut end = 0usize;
        self.row_ends = self
            .rows
            .iter()
            .map(|row| {
                let height = match self.row_heights.get(&row.key) {
                    Some(TableRowHeight::Fixed(lines)) => (*lines).max(1),
                    Some(TableRowHeight::Auto) => self.measure_row(row),
                    None => 1,
                };
                end += usize::from(height);
                end
            })
            .collect();
    }

    fn measure_row(&self, row: &TableRow) -> u16 {
        let label = self
            .row_labels
            .labels
            .get(&row.key)
            .filter(|_| self.label_width > 0);
        let lines = label.map_or(1, |label| {
            RichText::plain(label).total_rows(self.label_width, Some(WRAPPED_CELL))
        });
        self.columns.iter().fold(lines, |lines, column| {
            let height = if let Some(text) = self.styled_cells.get(&(row.key, column.key)) {
                text.as_text().total_rows(column.width, Some(WRAPPED_CELL))
            } else if let Some(text) = row.cells.get(&column.key) {
                RichText::plain(text).total_rows(column.width, Some(WRAPPED_CELL))
            } else {
                1
            };
            lines.max(height)
        })
    }

    /// Hide the selection cursor while allowing the table to scroll.
    pub fn with_cursor_visible(mut self, visible: bool) -> Self {
        self.show_cursor = visible;
        self
    }

    /// Activate a data cell when the pointer clicks the current cursor coordinate.
    pub fn with_cursor_click_activation(mut self, enabled: bool) -> Self {
        self.activate_on_cursor_click = enabled;
        self
    }

    /// Style the selected region and choose how its colors combine with cell spans.
    pub fn with_cursor_style(mut self, style: TableCursorStyle) -> Self {
        self.cursor_style = style;
        self
    }

    /// The selected position. Both keys are `None` while the cursor is hidden.
    pub fn selection(&self) -> TablePosition {
        if !self.show_cursor {
            return TablePosition {
                row: None,
                column: None,
            };
        }
        match self.options.selection {
            TableSelection::Cell => self.cursor,
            TableSelection::Row => TablePosition {
                column: None,
                ..self.cursor
            },
            TableSelection::Column => TablePosition {
                row: None,
                ..self.cursor
            },
        }
    }

    /// The scroll offsets: the first visible column index and row index.
    pub fn offsets(&self) -> (usize, usize) {
        (self.left, self.top)
    }

    /// Columns in display order, with their resolved content widths.
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// Effective offsets after clamping to the specified table viewport.
    pub fn offsets_in(&self, bounds: Rect) -> (usize, usize) {
        self.reveal.map_or_else(
            || self.clamp_offsets(self.offsets(), bounds),
            |reveal| reveal.offsets(self, bounds),
        )
    }

    fn clamp_offsets(&self, (left, top): (usize, usize), bounds: Rect) -> (usize, usize) {
        let (max_left, max_top) = self.scroll_limits(bounds);
        (left.min(max_left), top.min(max_top))
    }

    pub(crate) fn has_reveal(&self) -> bool {
        self.reveal.is_some()
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.reveal
            .is_some_and(|reveal| reveal.elapsed < TABLE_REVEAL_DURATION)
    }

    pub(crate) fn advance_motion(&mut self, now: Duration, reduced: bool) -> bool {
        let Some(mut reveal) = self.reveal else {
            return false;
        };
        let elapsed = if reduced {
            TABLE_REVEAL_DURATION
        } else {
            now.saturating_sub(reveal.started)
                .min(TABLE_REVEAL_DURATION)
        };
        if elapsed <= reveal.elapsed {
            return false;
        }
        reveal.elapsed = elapsed;
        (self.left, self.top) = reveal.offsets(self, reveal.initial_bounds);
        self.reveal = Some(reveal);
        true
    }

    fn stop_reveal(&mut self, bounds: Option<Rect>) {
        if let Some(bounds) = bounds {
            (self.left, self.top) = self.offsets_in(bounds);
        }
        self.reveal = None;
    }

    pub(crate) fn height(&self) -> u16 {
        self.options.height
    }

    pub(crate) fn valid(&self) -> bool {
        let mut columns = HashSet::new();
        let mut rows = HashSet::new();
        self.options.height > 0
            && self
                .columns
                .iter()
                .all(|column| column.width > 0 && columns.insert(column.key))
            && self.rows.iter().all(|row| {
                rows.insert(row.key) && row.cells.keys().all(|key| columns.contains(key))
            })
            && self.row_labels.width != Some(0)
            && self.auto_columns.iter().all(|key| columns.contains(key))
            && self.row_labels.labels.keys().all(|key| rows.contains(key))
            && self
                .styled_cells
                .keys()
                .all(|(row, column)| rows.contains(row) && columns.contains(column))
            && self
                .row_heights
                .iter()
                .all(|(key, height)| rows.contains(key) && *height != TableRowHeight::Fixed(0))
    }

    /// Sort rows by columns in priority order. Missing and invalid numeric
    /// cells sort last. Returns `None` for unknown or repeated sort keys.
    pub fn sort_rows(&mut self, columns: &[TableSort]) -> Option<bool> {
        let mut seen = HashSet::new();
        if !columns.iter().all(|sort| {
            seen.insert(sort.column) && self.columns.iter().any(|column| column.key == sort.column)
        }) {
            return None;
        }
        if columns.is_empty() {
            return Some(false);
        }
        let mut order: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let values: Vec<_> = columns
                    .iter()
                    .map(|sort| {
                        let text = self
                            .styled_cells
                            .get(&(row.key, sort.column))
                            .map(|text| {
                                Cow::Owned(
                                    text.as_text()
                                        .spans
                                        .iter()
                                        .map(|span| span.text.as_str())
                                        .collect(),
                                )
                            })
                            .or_else(|| {
                                row.cells
                                    .get(&sort.column)
                                    .map(|text| Cow::Borrowed(text.as_str()))
                            });
                        match text {
                            Some(text) if sort.numeric => text
                                .trim()
                                .parse::<f64>()
                                .ok()
                                .filter(|value| value.is_finite())
                                .map_or(SortValue::Missing, SortValue::Number),
                            Some(text) => SortValue::Text(text),
                            None => SortValue::Missing,
                        }
                    })
                    .collect();
                (index, values)
            })
            .collect();
        order.sort_by(|(_, left), (_, right)| {
            left.iter()
                .zip(right)
                .zip(columns)
                .map(|((a, b), column)| a.compare(b, column.descending))
                .find(|ordering| ordering.is_ne())
                .unwrap_or(Ordering::Equal)
        });
        let order: Vec<_> = order.into_iter().map(|(index, _)| index).collect();
        if order.iter().copied().eq(0..self.rows.len()) {
            return Some(false);
        }
        self.reveal = None;
        let mut rows: Vec<_> = std::mem::take(&mut self.rows)
            .into_iter()
            .map(Some)
            .collect();
        self.rows = order
            .into_iter()
            .map(|index| rows[index].take().expect("one entry per row"))
            .collect();
        self.measure_rows();
        Some(true)
    }

    pub(crate) fn focusable(&self) -> bool {
        self.cursor.column.is_some()
            && (self.cursor.row.is_some() || self.options.selection == TableSelection::Column)
    }

    pub(crate) fn retain(&mut self, old: &Self) {
        if self.rows.iter().any(|row| Some(row.key) == old.cursor.row) {
            self.cursor.row = old.cursor.row;
        }
        if self
            .columns
            .iter()
            .any(|column| Some(column.key) == old.cursor.column)
        {
            self.cursor.column = old.cursor.column;
        }
        self.left = old
            .left
            .min(self.columns.len().saturating_sub(self.pinned_columns() + 1));
        self.top = old
            .top
            .min(self.total_lines().saturating_sub(self.pinned_lines() + 1));
    }

    fn pinned_rows(&self) -> usize {
        self.options.pinned_rows.min(self.rows.len())
    }

    fn row_start(&self, index: usize) -> usize {
        index
            .checked_sub(1)
            .map_or(0, |previous| self.row_ends[previous])
    }

    fn row_at_line(&self, line: usize) -> Option<usize> {
        let row = self.row_ends.partition_point(|&end| end <= line);
        (row < self.rows.len()).then_some(row)
    }

    fn total_lines(&self) -> usize {
        self.row_start(self.rows.len())
    }

    fn pinned_lines(&self) -> usize {
        self.row_start(self.pinned_rows())
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        let labels = u16::try_from(self.label_band()).unwrap_or(u16::MAX);
        self.columns
            .iter()
            .map(|column| self.cell_width(column.width))
            .fold(labels, |width, column| {
                width.saturating_add(u16::try_from(column).unwrap_or(u16::MAX))
            })
    }

    fn pinned_columns(&self) -> usize {
        self.options.pinned_columns.min(self.columns.len())
    }

    fn cell_width(&self, content_width: u16) -> usize {
        let [left, right] = self.cell_padding.map(usize::from);
        usize::from(content_width) + left + right
    }

    fn label_band(&self) -> usize {
        if self.label_width == 0 {
            0
        } else {
            self.cell_width(self.label_width)
        }
    }

    fn unpinned_width(&self, width: u16) -> usize {
        let fixed = self.columns[..self.pinned_columns()]
            .iter()
            .map(|column| self.cell_width(column.width))
            .sum::<usize>();
        usize::from(width).saturating_sub(fixed + self.label_band())
    }

    fn header_lines(&self) -> u16 {
        self.header_height.get() * u16::from(self.options.header)
    }

    fn body_lines(&self, height: u16) -> usize {
        usize::from(height)
            .saturating_sub(usize::from(self.header_lines()) + usize::from(self.options.footer))
    }

    fn scroll_limits(&self, bounds: Rect) -> (usize, usize) {
        let pins = self.pinned_columns();
        let available = self.unpinned_width(bounds.width);
        let max_left = if available == 0 {
            0
        } else {
            let mut width = 0;
            let fitting = self.columns[pins..]
                .iter()
                .rev()
                .take_while(|column| {
                    width += self.cell_width(column.width);
                    width <= available
                })
                .count();
            self.columns.len().saturating_sub(pins + fitting.max(1))
        };
        let visible = self.body_lines(bounds.height);
        let max_top = if visible <= self.pinned_lines() {
            0
        } else {
            self.total_lines().saturating_sub(visible)
        };
        (max_left, max_top)
    }

    fn row_window(&self, window: Range<usize>) -> impl Iterator<Item = (usize, Range<usize>)> + '_ {
        let first = self.row_at_line(window.start).unwrap_or(self.rows.len());
        (first..self.rows.len())
            .take_while(move |&index| self.row_start(index).max(window.start) < window.end)
            .map(move |index| {
                let start = self.row_start(index);
                (
                    index,
                    window.start.saturating_sub(start)
                        ..(window.end.min(self.row_ends[index]) - start),
                )
            })
    }

    fn column_indices(&self, left: usize) -> impl Iterator<Item = usize> + '_ {
        let pinned = self.pinned_columns();
        (0..pinned).chain(pinned.saturating_add(left)..self.columns.len())
    }

    fn indices(&self, position: TablePosition) -> (Option<usize>, Option<usize>) {
        (
            position
                .row
                .and_then(|key| self.rows.iter().position(|row| row.key == key)),
            position
                .column
                .and_then(|key| self.columns.iter().position(|column| column.key == key)),
        )
    }

    pub(crate) fn reveal_selection(&mut self, bounds: Rect) {
        if self.show_cursor {
            let (row, column) = self.indices(self.cursor);
            self.select(row, column, bounds);
        }
    }

    pub(crate) fn move_cursor(
        &mut self,
        position: TablePosition,
        bounds: Option<Rect>,
        reveal: bool,
        animate_at: Option<Duration>,
    ) -> Option<bool> {
        let next = TablePosition {
            row: position.row.or(self.cursor.row),
            column: position.column.or(self.cursor.column),
        };
        let indices = self.indices(next);
        if (next.row.is_some() && indices.0.is_none())
            || (next.column.is_some() && indices.1.is_none())
        {
            return None;
        }
        let previous = self.cursor;
        let interrupted = self.is_animating();
        if self.has_reveal() || reveal {
            self.stop_reveal(bounds);
        }
        self.cursor = next;
        let mut scroll_changed = false;
        if let Some(bounds) = bounds.filter(|_| self.show_cursor && reveal) {
            let from = self.offsets();
            let to = self.reveal_offsets(indices, bounds, from);
            if to != from {
                scroll_changed = true;
                if let Some(started) = animate_at {
                    self.reveal = Some(TableReveal {
                        from,
                        initial_target: to,
                        indices,
                        started,
                        elapsed: Duration::ZERO,
                        initial_bounds: bounds,
                    });
                } else {
                    (self.left, self.top) = to;
                }
            }
        }
        Some(previous != self.cursor || scroll_changed || interrupted)
    }

    pub(crate) fn key(&mut self, key: &KeySymbol, bounds: Rect) -> Option<WidgetOutcome> {
        let page = self
            .body_lines(bounds.height)
            .saturating_sub(self.pinned_lines())
            .max(1);
        if self.has_reveal()
            && matches!(
                key,
                KeySymbol::Up
                    | KeySymbol::Down
                    | KeySymbol::Left
                    | KeySymbol::Right
                    | KeySymbol::PageUp
                    | KeySymbol::PageDown
                    | KeySymbol::Home
                    | KeySymbol::End
            )
        {
            self.stop_reveal(Some(bounds));
        }
        let [horizontal, vertical] = self.cursor_axes();
        let scroll = match key {
            KeySymbol::Up if !vertical => Some((0, -1)),
            KeySymbol::Down if !vertical => Some((0, 1)),
            KeySymbol::PageUp if !vertical => Some((0, -(page as isize))),
            KeySymbol::PageDown if !vertical => Some((0, page as isize)),
            KeySymbol::Left if !horizontal => Some((-1, 0)),
            KeySymbol::Right if !horizontal => Some((1, 0)),
            KeySymbol::Home if !self.show_cursor => Some((0, isize::MIN)),
            KeySymbol::End if !self.show_cursor => Some((0, isize::MAX)),
            KeySymbol::Home if !horizontal => Some((isize::MIN, 0)),
            KeySymbol::End if !horizontal => Some((isize::MAX, 0)),
            KeySymbol::Enter if !self.show_cursor => return None,
            _ => None,
        };
        if let Some((x, y)) = scroll {
            return Some(self.scroll_by(x, y, bounds).outcome());
        }
        let (mut row, mut column) = self.indices(self.cursor);
        match key {
            KeySymbol::Up => row = row.map(|r| r.saturating_sub(1)),
            KeySymbol::Down => row = row.map(|r| (r + 1).min(self.rows.len() - 1)),
            KeySymbol::PageUp | KeySymbol::PageDown => {
                if let Some(index) = row {
                    let step = if *key == KeySymbol::PageUp {
                        -(page as isize)
                    } else {
                        page as isize
                    };
                    let start = self.row_start(index);
                    let last = self.row_ends[index] - 1;
                    let visible_start =
                        (self.pinned_lines() + self.offsets_in(bounds).1).clamp(start, last);
                    let origin = if last + 1 - start > page {
                        visible_start
                    } else {
                        start
                    };
                    let target = origin
                        .saturating_add_signed(step)
                        .min(self.total_lines() - 1);
                    row = self.row_at_line(target);
                    if row == Some(index) && last + 1 - start > page && index >= self.pinned_rows()
                    {
                        self.scroll_by(0, step, bounds);
                        return Some(self.outcome(false));
                    }
                }
            }
            KeySymbol::Left => column = column.map(|c| c.saturating_sub(1)),
            KeySymbol::Right => column = column.map(|c| (c + 1).min(self.columns.len() - 1)),
            KeySymbol::Home => column = self.columns.first().map(|_| 0),
            KeySymbol::End => column = self.columns.len().checked_sub(1),
            KeySymbol::Enter => return Some(self.outcome(true)),
            _ => return None,
        }
        self.select(row, column, bounds);
        Some(self.outcome(false))
    }

    fn hit(&self, x: u16, y: u16, bounds: Rect, (left, top): (usize, usize)) -> Option<TableHit> {
        if x >= bounds.width || y >= bounds.height {
            return None;
        }
        let header = y < self.header_lines();
        let row = if header {
            None
        } else {
            let line = usize::from(y - self.header_lines());
            if line >= self.body_lines(bounds.height) {
                return None;
            }
            Some(self.row_at_line(if line < self.pinned_lines() {
                line
            } else {
                line + top
            })?)
        };
        let column = if let Some(x) = usize::from(x).checked_sub(self.label_band()) {
            let mut offset = 0;
            Some(self.column_indices(left).find(|&column| {
                offset += self.cell_width(self.columns[column].width);
                x < offset
            })?)
        } else {
            let row = self.rows[row?].key;
            if !self.row_labels.labels.contains_key(&row) {
                return None;
            }
            None
        };
        Some(TableHit { row, column })
    }

    pub(crate) fn click(&mut self, x: u16, y: u16, bounds: Rect) -> Option<WidgetOutcome> {
        let offsets = self.offsets_in(bounds);
        match self.hit(x, y, bounds, offsets)? {
            TableHit {
                row: None,
                column: Some(column),
            } => {
                let header = &self.columns[column];
                Some(WidgetOutcome::TableHeaderSelected {
                    column: header.key,
                    index: column,
                    label: header.header.clone(),
                })
            }
            TableHit {
                row: Some(row),
                column: None,
            } => Some(WidgetOutcome::TableRowLabelSelected {
                row: self.rows[row].key,
            }),
            TableHit {
                row: Some(row),
                column: Some(column),
            } if self.show_cursor => {
                let before = self.cursor;
                self.select(Some(row), Some(column), bounds);
                self.top = offsets.1;
                Some(self.outcome(self.activate_on_cursor_click && self.cursor == before))
            }
            _ => None,
        }
    }

    pub(crate) fn wheel(&mut self, x: i8, y: i8, bounds: Rect) -> ScrollMovement {
        self.scroll_by(x.into(), y.into(), bounds)
    }

    fn scroll_by(&mut self, x: isize, y: isize, bounds: Rect) -> ScrollMovement {
        if self.has_reveal() {
            self.stop_reveal(Some(bounds));
        }
        let (max_left, max_top) = self.scroll_limits(bounds);
        let before = (self.left.min(max_left), self.top.min(max_top));
        self.left = before.0.saturating_add_signed(x).min(max_left);
        self.top = before.1.saturating_add_signed(y).min(max_top);
        ScrollMovement {
            before,
            after: self.offsets(),
        }
    }

    fn outcome(&self, activated: bool) -> WidgetOutcome {
        WidgetOutcome::TableSelected {
            position: self.selection(),
            activated,
        }
    }

    fn cursor_axes(&self) -> [bool; 2] {
        [
            self.show_cursor && self.options.selection != TableSelection::Row,
            self.show_cursor && self.options.selection != TableSelection::Column,
        ]
    }

    fn select(&mut self, row: Option<usize>, column: Option<usize>, bounds: Rect) {
        self.stop_reveal(Some(bounds));
        self.cursor = TablePosition {
            row: row.map(|index| self.rows[index].key),
            column: column.map(|index| self.columns[index].key),
        };
        (self.left, self.top) = self.reveal_offsets((row, column), bounds, self.offsets());
    }

    fn reveal_offsets(
        &self,
        (row, column): (Option<usize>, Option<usize>),
        bounds: Rect,
        (mut left, mut top): (usize, usize),
    ) -> (usize, usize) {
        let [horizontal, vertical] = self.cursor_axes();
        let pinned = self.pinned_lines();
        let visible = self.body_lines(bounds.height).saturating_sub(pinned);
        if let Some(index) = row.filter(|&row| vertical && row >= self.pinned_rows() && visible > 0)
        {
            let start = self.row_start(index) - pinned;
            let end = self.row_ends[index] - pinned;
            if end - start <= visible {
                top = top.clamp(end.saturating_sub(visible), start);
            } else if top >= end || top + visible <= start {
                top = start;
            }
        }
        let pins = self.pinned_columns();
        if let Some(index) = column
            .filter(|_| horizontal)
            .and_then(|column| column.checked_sub(pins))
        {
            let extent = self.unpinned_width(bounds.width);
            left = left.min(index);
            let mut width: usize = self.columns[pins + left..=pins + index]
                .iter()
                .map(|column| self.cell_width(column.width))
                .sum();
            while width > extent && left < index {
                width -= self.cell_width(self.columns[pins + left].width);
                left += 1;
            }
        }
        self.clamp_offsets((left, top), bounds)
    }

    pub(crate) fn display(
        &self,
        focused: bool,
        bounds: Rect,
        pointer: Option<(u16, u16)>,
        appearance: Option<ThemeAppearance>,
    ) -> AttributedRichText {
        self.display_parts(focused, bounds, pointer, appearance, None)
    }

    /// Display the table, layering configured parts where the header or
    /// pinned bands meet the cursor or the hovered cells.
    pub(crate) fn display_parts(
        &self,
        focused: bool,
        bounds: Rect,
        pointer: Option<(u16, u16)>,
        appearance: Option<ThemeAppearance>,
        parts: Option<&WidgetParts>,
    ) -> AttributedRichText {
        let part = |part| parts.and_then(|parts| parts.get(part));
        let band = |hover: Option<Color>, cursor: bool, [hovered, current]: [Part; 2]| {
            let hovered = part(hovered).filter(|_| hover.is_some());
            let current = part(current).filter(|_| cursor);
            match (hovered, current) {
                (Some(hovered), Some(current)) => Some(current.over(hovered)),
                (hovered, current) => current.or(hovered),
            }
        };
        let cursor = focused
            .then(|| self.selection())
            .filter(|_| self.show_cursor);
        // A `table-cursor` part overrides the configured cursor style field
        // by field, so the color priorities still decide against cell colors.
        let (cursor_style, cursor_attributes) = match part(Part::TableCursor) {
            Some(cursor) => (
                TableCursorStyle {
                    style: PartStyle::from(cursor.style)
                        .over(PartStyle::from(self.cursor_style.style))
                        .style,
                    ..self.cursor_style
                },
                cursor.attributes,
            ),
            None => (self.cursor_style, TextAttributeOverrides::default()),
        };
        let header = [Part::TableHeaderHover, Part::TableHeaderCursor];
        let fixed = [Part::TableFixedHover, Part::TableFixedCursor];
        let (left, top) = self.offsets_in(bounds);
        let hover = pointer
            .filter(|_| self.show_cursor)
            .and_then(|(x, y)| self.hit(x, y, bounds, (left, top)));
        let [body_hover, header_hover] = if appearance == Some(ThemeAppearance::Light) {
            [Color::Indexed(254), Color::Indexed(153)]
        } else {
            [Color::Indexed(236), Color::Indexed(24)]
        };
        let mut spans = Vec::new();
        let mut paint = |index: Option<usize>, footer: bool, window: Range<usize>| {
            let row_index = index;
            let row = index.map(|index| &self.rows[index]);
            let hover_background = |column| {
                (!footer
                    && hover.is_some_and(|hit| hit.contains(index, column, self.options.selection)))
                .then_some(if index.is_none() || column.is_none() {
                    header_hover
                } else {
                    body_hover
                })
            };
            let row_style = match index {
                None => TextStyle {
                    bold: Some(true),
                    ..TextStyle::default()
                },
                Some(index) if index < self.pinned_rows() => self.row_styles.pinned,
                Some(index) if index % 2 == 0 => self.row_styles.even,
                Some(_) => self.row_styles.odd,
            };
            let wrap = row.map_or(!footer && self.header_height.get() > 1, |row| {
                matches!(
                    self.row_heights.get(&row.key),
                    Some(TableRowHeight::Auto | TableRowHeight::Fixed(2..))
                )
            });
            let first = window.start as u16;
            let mut lines = vec![Vec::new(); window.len()];
            let mut width = self.label_band();
            if self.label_width > 0 {
                let label = row
                    .and_then(|row| self.row_labels.labels.get(&row.key))
                    .map_or("", String::as_str);
                let selected = focused
                    && self.show_cursor
                    && self.options.selection == TableSelection::Row
                    && row.is_some_and(|row| Some(row.key) == self.cursor.row);
                let label_cursor = self.options.selection != TableSelection::Column
                    && cursor
                        .is_some_and(|cursor| row.is_some_and(|row| Some(row.key) == cursor.row));
                let hover = hover_background(None);
                append_plain_cell(
                    &mut lines,
                    label,
                    self.label_width,
                    first,
                    wrap,
                    CellStyle {
                        row: TextStyle {
                            bold: Some(true),
                            ..row_style
                        },
                        cursor: selected.then_some(cursor_style),
                        cursor_attributes,
                        hover_background: hover,
                        padding: self.cell_padding,
                        part: (!footer)
                            .then(|| band(hover, label_cursor, header))
                            .flatten(),
                    },
                );
            }
            for index in self.column_indices(left) {
                if width >= usize::from(bounds.width) {
                    break;
                }
                let column = &self.columns[index];
                let selected = focused && self.show_cursor && self.highlighted(row, column.key);
                let hover = hover_background(Some(index));
                let part = match row {
                    None if footer => None,
                    None => band(
                        hover,
                        self.options.selection != TableSelection::Row
                            && cursor.is_some_and(|cursor| cursor.column == Some(column.key)),
                        header,
                    ),
                    Some(_)
                        if index < self.pinned_columns()
                            || row_index.is_some_and(|row| row < self.pinned_rows()) =>
                    {
                        band(hover, selected, fixed)
                    }
                    Some(_) => None,
                };
                let style = CellStyle {
                    row: row_style,
                    cursor: selected.then_some(cursor_style),
                    cursor_attributes,
                    hover_background: hover,
                    padding: self.cell_padding,
                    part,
                };
                if let Some(text) =
                    row.and_then(|row| self.styled_cells.get(&(row.key, column.key)))
                {
                    append_styled_cell(&mut lines, text, column.width, first, wrap, style);
                } else {
                    let text = match row {
                        Some(row) => row.cells.get(&column.key).map_or("", String::as_str),
                        None if footer => column.footer.as_deref().unwrap_or_default(),
                        None => &column.header,
                    };
                    append_plain_cell(&mut lines, text, column.width, first, wrap, style);
                }
                width += self.cell_width(column.width);
            }
            for line in lines {
                if !spans.is_empty() {
                    spans.push(TextSpan::plain("\n").into());
                }
                spans.extend(line);
            }
        };
        let header_rows = self.header_lines().min(bounds.height);
        if header_rows > 0 {
            paint(None, false, 0..usize::from(header_rows));
        }
        let body = self.body_lines(bounds.height);
        let pinned = self.pinned_lines().min(body);
        let scroll_start = pinned + top;
        let rows = self
            .row_window(0..pinned)
            .chain(self.row_window(scroll_start..(body + top)));
        for (index, window) in rows {
            paint(Some(index), false, window);
        }
        if self.options.footer && header_rows < bounds.height {
            paint(None, true, 0..1);
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(self.height()))
    }

    /// The header cells and body rows arranged in `bounds`, for the
    /// semantic tree: the visible columns, then each displayed row's index,
    /// key, label and cell texts.
    pub(crate) fn accessible_view(&self, bounds: Rect) -> crate::accessibility::TableView {
        let (left, top) = self.offsets_in(bounds);
        let mut columns = Vec::new();
        let mut width = self.label_band();
        for index in self.column_indices(left) {
            if width >= usize::from(bounds.width) {
                break;
            }
            let column = &self.columns[index];
            columns.push((column.key, column.header.clone()));
            width += self.cell_width(column.width);
        }
        let body = self.body_lines(bounds.height);
        let pinned = self.pinned_lines().min(body);
        let mut indices: Vec<usize> = self
            .row_window(0..pinned)
            .chain(self.row_window(pinned + top..body + top))
            .map(|(index, _)| index)
            .collect();
        indices.dedup();
        let rows = indices
            .into_iter()
            .map(|index| {
                let row = &self.rows[index];
                let cells = columns
                    .iter()
                    .map(|&(column, _)| {
                        let text = self.styled_cells.get(&(row.key, column)).map_or_else(
                            || row.cells.get(&column).cloned().unwrap_or_default(),
                            crate::accessibility::plain_text,
                        );
                        (column, text, self.highlighted(Some(row), column))
                    })
                    .collect();
                crate::accessibility::TableViewRow {
                    index,
                    key: row.key,
                    label: self.row_labels.labels.get(&row.key).cloned(),
                    selected: self.show_cursor
                        && self.options.selection == TableSelection::Row
                        && self.cursor.row == Some(row.key),
                    cells,
                }
            })
            .collect();
        crate::accessibility::TableView {
            header: self.options.header,
            columns,
            rows,
            total: self.rows.len(),
        }
    }

    fn highlighted(&self, row: Option<&TableRow>, column: Key) -> bool {
        let position = self.selection();
        let row_matches = row.is_some_and(|row| Some(row.key) == position.row);
        let column_matches = Some(column) == position.column;
        match self.options.selection {
            TableSelection::Cell => row_matches && column_matches,
            TableSelection::Row => row_matches,
            TableSelection::Column => column_matches,
        }
    }
}

fn append_plain_cell(
    lines: &mut [Vec<AttributedTextSpan>],
    text: &str,
    width: u16,
    first: u16,
    wrap: bool,
    style: CellStyle,
) {
    if wrap {
        append_styled_cell(
            lines,
            &RichText::plain(text).into(),
            width,
            first,
            true,
            style,
        );
    } else {
        lines[0].push(style.span(
            pad(text, width, style.padding),
            TextStyle::default(),
            TextAttributeOverrides::default(),
        ));
    }
}

fn append_styled_cell(
    lines: &mut [Vec<AttributedTextSpan>],
    text: &AttributedRichText,
    width: u16,
    first: u16,
    wrap: bool,
    style: CellStyle,
) {
    let height = first + lines.len() as u16;
    let glyphs = text.layout(width, height, wrap.then_some(WRAPPED_CELL));
    let mut glyphs = glyphs
        .into_iter()
        .skip_while(|(glyph, _)| glyph.row < first)
        .peekable();
    let [left, right] = style.padding.map(usize::from);
    let padding = |cells: usize| {
        style.span(
            " ".repeat(cells),
            TextStyle::default(),
            TextAttributeOverrides::default(),
        )
    };
    for (offset, line) in lines.iter_mut().enumerate() {
        if left > 0 {
            line.push(padding(left));
        }
        let mut used = 0;
        while let Some((glyph, attributes)) =
            glyphs.next_if(|(glyph, _)| glyph.row == first + offset as u16)
        {
            // A right-to-left cell is aligned to its right edge.
            if glyph.column > used {
                line.push(padding(usize::from(glyph.column - used)));
            }
            line.push(style.span(glyph.text, glyph.style, attributes));
            used = glyph.column + glyph.width;
        }
        let trailing = usize::from(width.saturating_sub(used)) + right;
        if trailing > 0 {
            line.push(padding(trailing));
        }
    }
}

fn pad(text: &str, width: u16, padding: [u16; 2]) -> String {
    if termite_render::bidi::active_bidi().affects(text) {
        return pad_bidi(text, width, padding);
    }
    let available = usize::from(width);
    let mut used = 0;
    let [left, right] = padding.map(usize::from);
    let mut value = " ".repeat(left);
    for (offset, glyph, width) in crate::text_width::rendered(text) {
        if text[offset..].starts_with(['\r', '\n']) || (glyph == "\n" && width == 0) {
            break;
        }
        if used + width > available {
            break;
        }
        used += width;
        value.push_str(glyph);
    }
    value.push_str(&" ".repeat(available - used + right));
    value
}

/// [`pad`] for a cell in the active bidi context: its first line in visual
/// order, aligned against its own paragraph direction.
fn pad_bidi(text: &str, width: u16, padding: [u16; 2]) -> String {
    let [left, right] = padding.map(usize::from);
    let line = RichText {
        overflow: TextOverflow::Clip,
        ..RichText::plain(text)
    };
    let mut value = " ".repeat(left);
    let mut used = 0;
    for glyph in line.layout(width, 1) {
        let column = usize::from(glyph.column);
        value.push_str(&" ".repeat(column.saturating_sub(used)));
        value.push_str(&glyph.text);
        used = column + usize::from(glyph.width);
    }
    value.push_str(&" ".repeat(usize::from(width).saturating_sub(used) + right));
    value
}
