use alloc::{collections::BTreeMap, string::String, vec, vec::Vec};
use core::ops::Range;

use unicode_width::UnicodeWidthStr;

use crate::{
    AttributedRichText, AttributedStyle, Cell, Rect, RichText, Size, Style, TextAttributes,
    TextGlyph, text,
};

/// A row-major logical buffer suitable for caller-provided output adapters.
///
/// ```
/// use termite_render::{CellBuffer, Rect, RichText, Size, Style};
///
/// let mut buffer = CellBuffer::new(Size::new(4, 1)).expect("a small buffer");
/// let area = Rect::new(0, 0, 4, 1);
/// buffer.paint(&RichText::plain("界a"), area, area, Style::default());
/// // A wide glyph fills two cells; the second is its continuation.
/// assert_eq!((buffer.cell(0, 0).unwrap().width(), buffer.cell(1, 0).unwrap().width()), (2, 0));
/// assert_eq!(buffer.cell(2, 0).unwrap().symbol(), "a");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBuffer {
    size: Size,
    cells: Vec<Cell>,
    attributes: BTreeMap<usize, TextAttributes>,
}

impl CellBuffer {
    /// A blank buffer of `size`, or `None` when the size has too many cells.
    pub fn new(size: Size) -> Option<Self> {
        Some(Self {
            size,
            cells: vec![Cell::default(); size.cell_count()?],
            attributes: BTreeMap::new(),
        })
    }

    /// The buffer's size.
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Every cell, row by row.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The cell at `column` and `row`, or `None` outside the buffer.
    pub fn cell(&self, column: u16, row: u16) -> Option<&Cell> {
        if column >= self.size.columns || row >= self.size.rows {
            return None;
        }
        self.cells.get(self.index(column, row))
    }

    /// Paint `text` into `bounds`, clipped to `clip`, over the `base` style.
    pub fn paint(&mut self, text: &RichText, bounds: Rect, clip: Rect, base: Style) {
        self.paint_attributed(text, bounds, clip, base.into());
    }

    /// Paint rich text in an explicit bidi context: each line in visual
    /// order, aligned against its paragraph direction (see [`crate::bidi`]).
    /// [`CellBuffer::paint`] uses the active context, which `no_std` builds
    /// cannot set.
    pub fn paint_with_bidi(
        &mut self,
        text: &RichText,
        bounds: Rect,
        clip: Rect,
        base: Style,
        bidi: crate::bidi::Bidi,
    ) {
        let clip = self.clip(clip.intersection(bounds));
        for glyph in text.layout_with_bidi(bounds.width, bounds.height, text.default_flow(), bidi) {
            self.paint_glyph(&glyph, bounds, clip, base.into());
        }
    }

    /// Read the attributes for an occupied column, including continuations.
    pub fn text_attributes(&self, column: u16, row: u16) -> Option<TextAttributes> {
        self.cell(column, row)?;
        Some(self.attributes_at(self.index(column, row)))
    }

    /// Paint rich text over a base style carrying terminal text attributes.
    pub fn paint_attributed(
        &mut self,
        text: &RichText,
        bounds: Rect,
        clip: Rect,
        base: AttributedStyle,
    ) {
        let clip = self.clip(clip.intersection(bounds));
        for glyph in text.layout(bounds.width, bounds.height) {
            self.paint_glyph(&glyph, bounds, clip, base);
        }
    }

    /// Paint inline overrides on top of a base style.
    pub fn paint_attributed_text(
        &mut self,
        text: &AttributedRichText,
        bounds: Rect,
        clip: Rect,
        base: AttributedStyle,
    ) {
        let clip = self.clip(clip.intersection(bounds));
        for (glyph, overrides) in text.layout(bounds.width, bounds.height, None) {
            self.paint_glyph(
                &glyph,
                bounds,
                clip,
                AttributedStyle {
                    attributes: overrides.apply(base.attributes),
                    ..base
                },
            );
        }
    }

    fn paint_glyph(
        &mut self,
        glyph: &TextGlyph<'_>,
        bounds: Rect,
        clip: Rect,
        base: AttributedStyle,
    ) {
        self.put(
            bounds.x.saturating_add(i32::from(glyph.column)),
            bounds.y.saturating_add(i32::from(glyph.row)),
            &glyph.text,
            glyph.width,
            AttributedStyle {
                style: glyph.style.apply(base.style),
                ..base
            },
            clip,
        );
    }

    /// Compose an existing logical buffer with an offset and a destination clip.
    pub fn compose(&mut self, source: &Self, x: i32, y: i32, clip: Rect) {
        let clip = self.clip(clip);
        for row in 0..source.size.rows {
            for column in 0..source.size.columns {
                let index = source.index(column, row);
                let cell = &source.cells[index];
                if cell.width > 0 {
                    self.put(
                        x.saturating_add(i32::from(column)),
                        y.saturating_add(i32::from(row)),
                        &cell.symbol,
                        cell.width,
                        AttributedStyle {
                            style: cell.style,
                            attributes: source.attributes_at(index),
                        },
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
                self.put(column, row, " ", 1, AttributedStyle::default(), clip);
            }
        }
    }

    /// Iterate changed logical cells in row order, including attribute changes.
    /// Returns `None` for different sizes, which require a complete redraw.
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
                .filter(|&(index, (before, after))| {
                    before != after || self.attributes.get(&index) != next.attributes.get(&index)
                })
                .map(move |(index, (_, after))| {
                    ((index % width) as u16, (index / width) as u16, after)
                }),
        )
    }

    /// Write one complete glyph (a single grapheme) with its own display
    /// width at a column and row, replacing whatever glyphs it overlaps.
    /// The width comes from the active width profile
    /// ([`text::active_profile`]).
    ///
    /// Returns the number of columns written: zero when the symbol is not a
    /// single printable grapheme, has no width, or would cross the right
    /// edge of the buffer. A wide glyph that is partly overwritten is
    /// cleared as a whole, so the buffer never holds a broken glyph.
    pub fn put_glyph(
        &mut self,
        column: u16,
        row: u16,
        symbol: &str,
        style: AttributedStyle,
    ) -> u16 {
        let width = if symbol.chars().any(char::is_control) {
            0
        } else {
            text::cluster_width(symbol, text::active_profile())
        };
        let Ok(width) = u16::try_from(width) else {
            return 0;
        };
        if width == 0 || column >= self.size.columns || row >= self.size.rows {
            return 0;
        }
        let area = Rect::new(0, 0, self.size.columns, self.size.rows);
        if self.put(
            i32::from(column),
            i32::from(row),
            symbol,
            width,
            style,
            area,
        ) {
            width
        } else {
            0
        }
    }

    /// Replace the colors, bold and attributes of the glyph that occupies a
    /// column, including every continuation column of a wide glyph. The
    /// symbol is unchanged. Returns false outside the buffer.
    pub fn restyle(&mut self, column: u16, row: u16, style: AttributedStyle) -> bool {
        if column >= self.size.columns || row >= self.size.rows {
            return false;
        }
        let row_start = self.index(0, row);
        let mut start = self.index(column, row);
        while self.cells[start].width == 0 && start > row_start {
            start -= 1;
        }
        let width = usize::from(self.cells[start].width.max(1));
        let end = (start + width).min(row_start + usize::from(self.size.columns));
        for index in start..end {
            self.cells[index].style = style.style;
            if style.attributes == TextAttributes::default() {
                self.attributes.remove(&index);
            } else {
                self.attributes.insert(index, style.attributes);
            }
        }
        true
    }

    fn index(&self, column: u16, row: u16) -> usize {
        usize::from(row) * usize::from(self.size.columns) + usize::from(column)
    }

    fn clip(&self, clip: Rect) -> Rect {
        clip.intersection(Rect::new(0, 0, self.size.columns, self.size.rows))
    }

    fn attributes_at(&self, index: usize) -> TextAttributes {
        self.attributes.get(&index).copied().unwrap_or_default()
    }

    pub(crate) fn put(
        &mut self,
        x: i32,
        y: i32,
        symbol: &str,
        width: u16,
        style: AttributedStyle,
        clip: Rect,
    ) -> bool {
        if !clip.contains(x, y) || x.saturating_add(i32::from(width)) > clip.right() {
            return false;
        }
        let start = self.index(x as u16, y as u16);
        let left = self.index(clip.x as u16, y as u16);
        let Some(replaced) = replace_cells(
            &mut self.cells,
            start,
            symbol,
            width,
            style.style,
            left..left + usize::from(clip.width),
        ) else {
            return false;
        };
        if !self.attributes.is_empty() {
            for index in replaced {
                self.attributes.remove(&index);
            }
        }
        if style.attributes != TextAttributes::default() {
            for index in start..start + usize::from(width) {
                self.attributes.insert(index, style.attributes);
            }
        }
        true
    }
}

/// Write one complete glyph through a clip range within a single row. Returns
/// the occupied range that was replaced, allowing callers to discard metadata.
///
/// The symbol must be one printable grapheme cluster whose width is `width`
/// in the active width profile ([`text::active_profile`]) or in the default
/// profile. Termite's own single-cell glyphs (borders, markers) stay one cell
/// under a profile that draws East Asian ambiguous characters wide; the
/// terminal writer re-synchronises the cursor after them.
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
    if !valid_glyph(symbol, width) {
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

/// Whether a symbol is one printable cluster drawn `width` cells wide.
fn valid_glyph(symbol: &str, width: u16) -> bool {
    if let [byte] = symbol.as_bytes() {
        return width == 1 && !byte.is_ascii_control();
    }
    let mut clusters = text::clusters(symbol);
    if clusters.next().is_none()
        || clusters.next().is_some()
        || symbol.chars().any(char::is_control)
    {
        return false;
    }
    let width = usize::from(width);
    let profile = text::active_profile();
    symbol.width() == width
        || (!profile.is_default() && text::cluster_width(symbol, profile) == width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, Underline};

    #[test]
    fn markup_attributes_wrap_with_their_graphemes_and_keep_overlapping_tags() {
        let size = Size::new(3, 3);
        let area = Rect::new(0, 0, 3, 3);
        let rich =
            AttributedRichText::from_markup("[italic][strike uu]A界[/italic]界B[/strike uu]C")
                .unwrap();
        let mut buffer = CellBuffer::new(size).unwrap();
        buffer.paint_attributed_text(&rich, area, area, AttributedStyle::default());
        let before_close = buffer.text_attributes(1, 0).unwrap();
        assert!(before_close.italic && before_close.strike);
        assert_eq!(before_close.underline, Underline::Double);
        assert_eq!(buffer.text_attributes(2, 0), Some(before_close));
        let wrapped = buffer.text_attributes(0, 1).unwrap();
        assert_eq!(buffer.cell(0, 1).unwrap().symbol, "界");
        assert!(!wrapped.italic && wrapped.strike);
        assert_eq!(wrapped.underline, Underline::Double);
        assert_eq!(buffer.text_attributes(1, 1), Some(wrapped));
        assert_eq!(buffer.cell(0, 2).unwrap().symbol, "C");
        assert_eq!(
            buffer.text_attributes(0, 2),
            Some(TextAttributes::default())
        );
    }

    #[test]
    fn wide_glyph_attributes_survive_composition_and_clear_together() {
        let size = Size::new(4, 1);
        let area = Rect::new(0, 0, 4, 1);
        let text = RichText::plain("界");
        let attributes = TextAttributes {
            underline: Underline::Double,
            underline_color: Color::BrightCyan,
            ..TextAttributes::default()
        };
        let mut source = CellBuffer::new(size).unwrap();
        source.paint_attributed(
            &text,
            area,
            area,
            AttributedStyle {
                attributes,
                ..AttributedStyle::default()
            },
        );
        let mut composed = CellBuffer::new(size).unwrap();
        composed.compose(&source, 0, 0, Rect::new(0, 0, 1, 1));
        assert_eq!(
            composed.text_attributes(0, 0),
            Some(TextAttributes::default())
        );
        composed.compose(&source, 1, 0, area);
        assert_eq!(composed.text_attributes(1, 0), Some(attributes));
        assert_eq!(composed.text_attributes(2, 0), Some(attributes));
        composed.clear(Rect::new(2, 0, 1, 1));
        assert_eq!(composed.text_attributes(2, 0), Some(attributes));

        let mut plain = CellBuffer::new(size).unwrap();
        plain.paint(&text, Rect::new(1, 0, 3, 1), area, Style::default());
        assert_eq!(composed.cells(), plain.cells());
        assert_eq!(composed.diff(&plain).unwrap().count(), 2);
        composed.clear(area);
        assert_eq!(composed, CellBuffer::new(size).unwrap());
    }
}
