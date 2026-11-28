//! Keyed terminal tables with a scrolling body and optional pinned bands.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{
    Color, Key, KeySymbol, Rect, RichText, TextOverflow, TextSpan, TextStyle, WidgetOutcome,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableColumn {
    pub key: Key,
    pub header: String,
    pub width: u16,
    pub footer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableRow {
    pub key: Key,
    #[serde(deserialize_with = "deserialize_cells")]
    pub cells: BTreeMap<Key, String>,
}

impl TableRow {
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

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TableSelection {
    #[default]
    Cell,
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TablePosition {
    pub row: Option<Key>,
    pub column: Option<Key>,
}

/// Labels keyed by row, displayed in a separate pinned band.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableRowLabels {
    #[serde(deserialize_with = "deserialize_cells")]
    pub labels: BTreeMap<Key, String>,
    /// A fixed content width, or `None` to fit the longest label.
    pub width: Option<u16>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableOptions {
    pub height: u16,
    pub pinned_rows: usize,
    pub pinned_columns: usize,
    pub header: bool,
    pub footer: bool,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    columns: Vec<TableColumn>,
    rows: Vec<TableRow>,
    styled_cells: BTreeMap<(Key, Key), RichText>,
    options: TableOptions,
    row_labels: TableRowLabels,
    label_width: u16,
    show_cursor: bool,
    cursor: TablePosition,
    left: usize,
    top: usize,
}

impl Table {
    pub fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>, options: TableOptions) -> Self {
        let cursor = TablePosition {
            row: rows.first().map(|item| item.key),
            column: columns.first().map(|item| item.key),
        };
        Self {
            columns,
            rows,
            styled_cells: BTreeMap::new(),
            options,
            row_labels: TableRowLabels::default(),
            label_width: 0,
            show_cursor: true,
            cursor,
            left: 0,
            top: 0,
        }
    }

    /// Set styled cell content keyed by `(row, column)`.
    /// It takes precedence over the plain text at those positions.
    pub fn with_styled_cells(mut self, cells: BTreeMap<(Key, Key), Vec<TextSpan>>) -> Self {
        self.styled_cells = cells
            .into_iter()
            .map(|(position, mut spans)| {
                // Selection and activation belong to the table cell.
                for span in &mut spans {
                    span.target = None;
                }
                (
                    position,
                    RichText {
                        spans,
                        overflow: TextOverflow::Clip,
                        ..RichText::default()
                    },
                )
            })
            .collect();
        self
    }

    /// Configure the row-label band independently of the data columns.
    pub fn with_row_labels(mut self, row_labels: TableRowLabels) -> Self {
        if row_labels.visible && !row_labels.labels.is_empty() {
            self.label_width = row_labels.width.unwrap_or_else(|| {
                row_labels
                    .labels
                    .values()
                    .map(|label| label.split(['\r', '\n']).next().unwrap_or_default().width())
                    .max()
                    .unwrap_or_default()
                    .clamp(1, usize::from(u16::MAX)) as u16
            });
        } else {
            self.label_width = 0;
        }
        self.row_labels = row_labels;
        self
    }

    /// Hide the selection cursor while allowing the table to scroll.
    pub fn with_cursor_visible(mut self, visible: bool) -> Self {
        self.show_cursor = visible;
        self
    }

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

    pub fn offsets(&self) -> (usize, usize) {
        (self.left, self.top)
    }

    /// Effective offsets after clamping to the specified table viewport.
    pub fn offsets_in(&self, bounds: Rect) -> (usize, usize) {
        let (max_left, max_top) = self.scroll_limits(bounds);
        (self.left.min(max_left), self.top.min(max_top))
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
            && self.row_labels.labels.keys().all(|key| rows.contains(key))
            && self
                .styled_cells
                .keys()
                .all(|(row, column)| rows.contains(row) && columns.contains(column))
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
            .min(self.rows.len().saturating_sub(self.pinned_rows() + 1));
    }

    fn pinned_rows(&self) -> usize {
        self.options.pinned_rows.min(self.rows.len())
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        let labels = u16::try_from(self.label_band()).unwrap_or(u16::MAX);
        self.columns.iter().map(size).fold(labels, |width, column| {
            width.saturating_add(u16::try_from(column).unwrap_or(u16::MAX))
        })
    }

    fn pinned_columns(&self) -> usize {
        self.options.pinned_columns.min(self.columns.len())
    }

    fn label_band(&self) -> usize {
        if self.label_width == 0 {
            0
        } else {
            usize::from(self.label_width) + 1
        }
    }

    fn unpinned_width(&self, width: u16) -> usize {
        let fixed = self.columns[..self.pinned_columns()]
            .iter()
            .map(size)
            .sum::<usize>();
        usize::from(width).saturating_sub(fixed + self.label_band())
    }

    fn body_rows(&self, height: u16) -> usize {
        usize::from(height)
            .saturating_sub(usize::from(self.options.header) + usize::from(self.options.footer))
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
                    width += size(column);
                    width <= available
                })
                .count();
            self.columns.len().saturating_sub(pins + fitting.max(1))
        };
        let visible_rows = self.body_rows(bounds.height);
        let max_top = if visible_rows <= self.pinned_rows() {
            0
        } else {
            self.rows.len().saturating_sub(visible_rows)
        };
        (max_left, max_top)
    }

    fn row_indices(&self, height: u16, top: usize) -> impl Iterator<Item = usize> {
        let pinned = self.pinned_rows();
        (0..pinned)
            .chain(pinned.saturating_add(top)..self.rows.len())
            .take(self.body_rows(height))
    }

    fn column_indices(&self, left: usize) -> impl Iterator<Item = usize> + '_ {
        let pinned = self.pinned_columns();
        (0..pinned).chain(pinned.saturating_add(left)..self.columns.len())
    }

    fn position(&self) -> (Option<usize>, Option<usize>) {
        (
            self.rows
                .iter()
                .position(|row| Some(row.key) == self.cursor.row),
            self.columns
                .iter()
                .position(|column| Some(column.key) == self.cursor.column),
        )
    }

    pub(crate) fn key(&mut self, key: &KeySymbol, bounds: Rect) -> Option<WidgetOutcome> {
        let page = self
            .body_rows(bounds.height)
            .saturating_sub(self.pinned_rows())
            .max(1);
        if !self.show_cursor {
            let page = page as isize;
            let (x, y) = match key {
                KeySymbol::Up => (0, -1),
                KeySymbol::Down => (0, 1),
                KeySymbol::PageUp => (0, -page),
                KeySymbol::PageDown => (0, page),
                KeySymbol::Left => (-1, 0),
                KeySymbol::Right => (1, 0),
                KeySymbol::Home => (0, isize::MIN),
                KeySymbol::End => (0, isize::MAX),
                _ => return None,
            };
            return Some(self.scroll_by(x, y, bounds));
        }
        let (mut row, mut column) = self.position();
        match key {
            KeySymbol::Up => row = row.map(|r| r.saturating_sub(1)),
            KeySymbol::Down => row = row.map(|r| (r + 1).min(self.rows.len() - 1)),
            KeySymbol::PageUp => row = row.map(|r| r.saturating_sub(page)),
            KeySymbol::PageDown => {
                row = row.map(|r| r.saturating_add(page).min(self.rows.len() - 1))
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

    pub(crate) fn click(&mut self, x: u16, y: u16, bounds: Rect) -> Option<WidgetOutcome> {
        let (left, top) = self.offsets_in(bounds);
        let header_rows = u16::from(self.options.header);
        let row = y
            .checked_sub(header_rows)
            .and_then(|index| self.row_indices(bounds.height, top).nth(usize::from(index)));
        let Some(x) = usize::from(x).checked_sub(self.label_band()) else {
            let row = self.rows[row?].key;
            return self
                .row_labels
                .labels
                .contains_key(&row)
                .then_some(WidgetOutcome::TableRowLabelSelected { row });
        };
        if !self.show_cursor {
            return None;
        }
        if row.is_none()
            && !(self.options.selection == TableSelection::Column && y == 0 && self.options.header)
        {
            return None;
        }
        let mut offset = 0usize;
        let column = self.column_indices(left).find(|&column| {
            offset += size(&self.columns[column]);
            x < offset
        })?;
        self.select(row.or_else(|| self.position().0), Some(column), bounds);
        Some(self.outcome(false))
    }

    pub(crate) fn wheel(&mut self, x: i8, y: i8, bounds: Rect) -> WidgetOutcome {
        self.scroll_by(x.into(), y.into(), bounds)
    }

    fn scroll_by(&mut self, x: isize, y: isize, bounds: Rect) -> WidgetOutcome {
        let (max_left, max_top) = self.scroll_limits(bounds);
        self.left = self
            .left
            .min(max_left)
            .saturating_add_signed(x)
            .min(max_left);
        self.top = self.top.min(max_top).saturating_add_signed(y).min(max_top);
        WidgetOutcome::Scrolled {
            x: u16::try_from(self.left).unwrap_or(u16::MAX),
            y: u16::try_from(self.top).unwrap_or(u16::MAX),
        }
    }

    fn outcome(&self, activated: bool) -> WidgetOutcome {
        WidgetOutcome::TableSelected {
            position: self.selection(),
            activated,
        }
    }

    fn select(&mut self, row: Option<usize>, column: Option<usize>, bounds: Rect) {
        (self.left, self.top) = self.offsets_in(bounds);
        self.cursor = TablePosition {
            row: row.map(|index| self.rows[index].key),
            column: column.map(|index| self.columns[index].key),
        };
        let pins = self.pinned_rows();
        let visible = self.body_rows(bounds.height).saturating_sub(pins).max(1);
        if let Some(index) = row.and_then(|row| row.checked_sub(pins)) {
            self.top = self.top.min(index).max((index + 1).saturating_sub(visible));
        }
        let pins = self.pinned_columns();
        if let Some(index) = column.and_then(|column| column.checked_sub(pins)) {
            let extent = self.unpinned_width(bounds.width);
            self.left = self.left.min(index);
            let mut width: usize = self.columns[pins + self.left..=pins + index]
                .iter()
                .map(size)
                .sum();
            while width > extent && self.left < index {
                width -= size(&self.columns[pins + self.left]);
                self.left += 1;
            }
        }
    }

    pub(crate) fn display(&self, focused: bool, bounds: Rect) -> RichText {
        let (left, top) = self.offsets_in(bounds);
        let mut spans = Vec::new();
        let mut line = |row: Option<&TableRow>, footer: bool| {
            if !spans.is_empty() {
                spans.push(TextSpan::plain("\n"));
            }
            let mut width = self.label_band();
            if self.label_width > 0 {
                let label = row
                    .and_then(|row| self.row_labels.labels.get(&row.key))
                    .map_or("", String::as_str);
                let selected = focused
                    && self.show_cursor
                    && self.options.selection == TableSelection::Row
                    && row.is_some_and(|row| Some(row.key) == self.cursor.row);
                spans.push(
                    TextSpan::plain(pad(label, self.label_width)).styled(TextStyle {
                        foreground: selected.then_some(Color::Cyan),
                        bold: Some(true),
                        ..TextStyle::default()
                    }),
                );
                if width >= usize::from(bounds.width) {
                    return;
                }
            }
            for index in self.column_indices(left) {
                let column = &self.columns[index];
                let selected = focused && self.show_cursor && self.highlighted(row, column.key);
                let style = TextStyle {
                    foreground: selected.then_some(Color::Cyan),
                    bold: (selected || row.is_none()).then_some(true),
                    ..TextStyle::default()
                };
                if let Some(text) =
                    row.and_then(|row| self.styled_cells.get(&(row.key, column.key)))
                {
                    append_styled_cell(&mut spans, text, column.width, style);
                } else {
                    let text = match row {
                        Some(row) => row.cells.get(&column.key).map_or("", String::as_str),
                        None if footer => column.footer.as_deref().unwrap_or_default(),
                        None => &column.header,
                    };
                    spans.push(TextSpan::plain(pad(text, column.width)).styled(style));
                }
                width += size(column);
                if width >= usize::from(bounds.width) {
                    break;
                }
            }
        };
        if self.options.header {
            line(None, false);
        }
        for index in self.row_indices(bounds.height, top) {
            line(Some(&self.rows[index]), false);
        }
        if self.options.footer {
            line(None, true);
        }
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(self.height()),
            ..RichText::default()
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

fn append_styled_cell(spans: &mut Vec<TextSpan>, text: &RichText, width: u16, style: TextStyle) {
    let mut used = 0;
    for glyph in text.layout(width, 1) {
        spans.push(TextSpan::plain(glyph.text).styled(TextStyle {
            foreground: style.foreground.or(glyph.style.foreground),
            background: glyph.style.background,
            bold: style.bold.or(glyph.style.bold),
        }));
        used = glyph.column + glyph.width;
    }
    let padding = usize::from(width.saturating_sub(used)) + 1;
    spans.push(TextSpan::plain(" ".repeat(padding)).styled(style));
}

fn size(column: &TableColumn) -> usize {
    usize::from(column.width) + 1
}

fn pad(text: &str, width: u16) -> String {
    let available = usize::from(width);
    let mut used = 0;
    let mut value = String::new();
    for glyph in text
        .graphemes(true)
        .take_while(|glyph| !glyph.contains(['\r', '\n']))
    {
        let width = glyph.width();
        if used + width > available {
            break;
        }
        used += width;
        value.push_str(glyph);
    }
    value.push_str(&" ".repeat(available - used + 1));
    value
}
