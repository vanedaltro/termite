use alloc::{string::String, vec, vec::Vec};
use core::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{Cell, Rect, RichText, Size, Style};

/// A row-major logical buffer suitable for caller-provided output adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBuffer {
    size: Size,
    cells: Vec<Cell>,
}

impl CellBuffer {
    pub fn new(size: Size) -> Option<Self> {
        Some(Self {
            size,
            cells: vec![Cell::default(); size.cell_count()?],
        })
    }

    pub const fn size(&self) -> Size {
        self.size
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn cell(&self, column: u16, row: u16) -> Option<&Cell> {
        if column >= self.size.columns || row >= self.size.rows {
            return None;
        }
        self.cells.get(self.index(column, row))
    }

    pub fn paint(&mut self, text: &RichText, bounds: Rect, clip: Rect, base: Style) {
        let clip = self.clip(clip.intersection(bounds));
        for glyph in text.layout(bounds.width, bounds.height) {
            let x = bounds.x.saturating_add(i32::from(glyph.column));
            let y = bounds.y.saturating_add(i32::from(glyph.row));
            self.put(
                x,
                y,
                &glyph.text,
                glyph.width,
                glyph.style.apply(base),
                clip,
            );
        }
    }

    /// Compose an existing logical buffer with an offset and a destination clip.
    pub fn compose(&mut self, source: &Self, x: i32, y: i32, clip: Rect) {
        let clip = self.clip(clip);
        for row in 0..source.size.rows {
            for column in 0..source.size.columns {
                let cell = &source.cells[source.index(column, row)];
                if cell.width > 0 {
                    self.put(
                        x.saturating_add(i32::from(column)),
                        y.saturating_add(i32::from(row)),
                        &cell.symbol,
                        cell.width,
                        cell.style,
                        clip,
                    );
                }
            }
        }
    }

    /// Clear whole glyphs inside a region, preserving glyphs which cross its edges.
    pub fn clear(&mut self, clip: Rect) {
        let clip = self.clip(clip);
        for row in clip.y..clip.bottom() {
            for column in clip.x..clip.right() {
                self.put(column, row, " ", 1, Style::default(), clip);
            }
        }
    }

    /// Iterate changed logical cells in row order. Coordinates are omitted for
    /// buffers with different sizes, which require a complete redraw.
    pub fn diff<'a>(
        &'a self,
        next: &'a Self,
    ) -> Option<impl Iterator<Item = (u16, u16, &'a Cell)> + 'a> {
        if self.size != next.size {
            return None;
        }
        let width = usize::from(self.size.columns);
        Some(
            self.cells
                .iter()
                .zip(next.cells.iter())
                .enumerate()
                .filter(|(_, (before, after))| before != after)
                .map(move |(index, (_, after))| {
                    ((index % width) as u16, (index / width) as u16, after)
                }),
        )
    }

    fn index(&self, column: u16, row: u16) -> usize {
        usize::from(row) * usize::from(self.size.columns) + usize::from(column)
    }

    fn clip(&self, clip: Rect) -> Rect {
        clip.intersection(Rect::new(0, 0, self.size.columns, self.size.rows))
    }

    fn put(&mut self, x: i32, y: i32, symbol: &str, width: u16, style: Style, clip: Rect) {
        if !clip.contains(x, y) || x.saturating_add(i32::from(width)) > clip.right() {
            return;
        }
        let start = self.index(x as u16, y as u16);
        let left = self.index(clip.x as u16, y as u16);
        let _ = replace_cells(
            &mut self.cells,
            start,
            symbol,
            width,
            style,
            left..left + usize::from(clip.width),
        );
    }
}

/// Write one complete glyph through a clip range within a single row. Returns
/// the occupied range that was replaced, allowing callers to discard metadata.
pub fn replace_cells(
    cells: &mut [Cell],
    start: usize,
    symbol: &str,
    width: u16,
    style: Style,
    clip: Range<usize>,
) -> Option<Range<usize>> {
    let end = start.checked_add(usize::from(width))?;
    if width == 0 || start < clip.start || end > clip.end || clip.end > cells.len() {
        return None;
    }
    if symbol.width() != usize::from(width)
        || symbol.graphemes(true).count() != 1
        || symbol.chars().any(char::is_control)
    {
        return None;
    }
    let occupied_start = |mut index: usize| -> Option<usize> {
        while cells[index].width == 0 {
            if index == clip.start {
                return None;
            }
            index -= 1;
        }
        Some(index)
    };
    let old_start = occupied_start(start)?;
    let old_last = occupied_start(end - 1)?;
    let old_end = old_last.checked_add(usize::from(cells[old_last].width))?;
    if old_end > clip.end || old_end < end {
        return None;
    }
    for cell in &mut cells[old_start..old_end] {
        *cell = Cell::default();
    }
    cells[start] = Cell {
        symbol: symbol.into(),
        style,
        width,
    };
    for cell in &mut cells[start + 1..end] {
        *cell = Cell {
            symbol: String::new(),
            style,
            width: 0,
        };
    }
    Some(old_start..old_end)
}
