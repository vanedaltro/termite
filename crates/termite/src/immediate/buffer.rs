//! The cell grid an immediate-mode frame draws into.

use crate::{
    AttributedRichText, AttributedStyle, Cell, CellBuffer, Color, Rect, RichText, Size, Style,
    TextAttributeOverrides, TextAttributes, TextStyle, Underline,
};

/// A style change applied over the existing style of a cell.
///
/// Every field left unset keeps the cell's current value, so a patch that
/// only sets a foreground keeps the background drawn underneath. Build one
/// with the chained setters:
///
/// ```
/// use termite::{Color, immediate::CellStyle};
///
/// let warning = CellStyle::new().fg(Color::Rgb(255, 201, 120)).bold();
/// # let _ = warning;
/// ```
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CellStyle {
    /// The text color; `None` keeps the current one.
    pub foreground: Option<Color>,
    /// The background color; `None` keeps the current one.
    pub background: Option<Color>,
    /// Bold or not; `None` keeps the current weight.
    pub bold: Option<bool>,
    /// Inline attributes to set or clear.
    pub attributes: TextAttributeOverrides,
}

impl CellStyle {
    /// A patch that changes nothing.
    pub const fn new() -> Self {
        Self {
            foreground: None,
            background: None,
            bold: None,
            attributes: TextAttributeOverrides {
                dim: None,
                italic: None,
                overline: None,
                underline: None,
                underline_color: None,
                blink: None,
                reverse: None,
                hidden: None,
                strike: None,
            },
        }
    }

    /// A patch that replaces every color and attribute with the defaults.
    pub const fn reset() -> Self {
        Self {
            foreground: Some(Color::Default),
            background: Some(Color::Default),
            bold: Some(false),
            attributes: TextAttributeOverrides::CLEAR,
        }
    }

    /// Set or clear the inline attributes in `attributes`, replacing the
    /// patch's earlier attribute changes.
    pub const fn with_attributes(mut self, attributes: TextAttributeOverrides) -> Self {
        self.attributes = attributes;
        self
    }

    /// Set the text color.
    pub const fn fg(mut self, color: Color) -> Self {
        self.foreground = Some(color);
        self
    }

    /// Set the background color.
    pub const fn bg(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Make the text bold.
    pub const fn bold(mut self) -> Self {
        self.bold = Some(true);
        self
    }

    /// Make the text not bold.
    pub const fn not_bold(mut self) -> Self {
        self.bold = Some(false);
        self
    }

    /// Make the text dim.
    pub const fn dim(mut self) -> Self {
        self.attributes.dim = Some(true);
        self
    }

    /// Make the text italic.
    pub const fn italic(mut self) -> Self {
        self.attributes.italic = Some(true);
        self
    }

    /// Underline the text with a single line.
    pub const fn underlined(mut self) -> Self {
        self.attributes.underline = Some(Underline::Single);
        self
    }

    /// Swap the foreground and background.
    pub const fn reversed(mut self) -> Self {
        self.attributes.reverse = Some(true);
        self
    }

    /// Strike the text through.
    pub const fn crossed_out(mut self) -> Self {
        self.attributes.strike = Some(true);
        self
    }

    /// Apply another patch on top of this one: its set fields win.
    pub fn patch(self, other: Self) -> Self {
        let a = self.attributes;
        let b = other.attributes;
        Self {
            foreground: other.foreground.or(self.foreground),
            background: other.background.or(self.background),
            bold: other.bold.or(self.bold),
            attributes: TextAttributeOverrides {
                dim: b.dim.or(a.dim),
                italic: b.italic.or(a.italic),
                overline: b.overline.or(a.overline),
                underline: b.underline.or(a.underline),
                underline_color: b.underline_color.or(a.underline_color),
                blink: b.blink.or(a.blink),
                reverse: b.reverse.or(a.reverse),
                hidden: b.hidden.or(a.hidden),
                strike: b.strike.or(a.strike),
            },
        }
    }

    /// The style a cell has after this patch is applied to `base`.
    pub fn apply(self, base: AttributedStyle) -> AttributedStyle {
        AttributedStyle {
            style: self.text_style().apply(base.style),
            attributes: self.attributes.apply(base.attributes),
        }
    }

    /// The color and bold part of the patch, as rich text spans use it.
    pub const fn text_style(self) -> TextStyle {
        TextStyle {
            foreground: self.foreground,
            background: self.background,
            bold: self.bold,
        }
    }
}

impl From<Style> for CellStyle {
    /// A complete style: colors and bold are replaced, attributes are kept.
    fn from(style: Style) -> Self {
        Self {
            foreground: Some(style.foreground),
            background: Some(style.background),
            bold: Some(style.bold),
            ..Self::new()
        }
    }
}

impl From<AttributedStyle> for CellStyle {
    /// A complete style: colors, bold and every attribute are replaced.
    fn from(style: AttributedStyle) -> Self {
        Self {
            attributes: style.attributes.into(),
            ..Self::from(style.style)
        }
    }
}

impl From<TextStyle> for CellStyle {
    fn from(style: TextStyle) -> Self {
        Self {
            foreground: style.foreground,
            background: style.background,
            bold: style.bold,
            ..Self::new()
        }
    }
}

impl From<TextAttributes> for CellStyle {
    fn from(attributes: TextAttributes) -> Self {
        Self {
            attributes: attributes.into(),
            ..Self::new()
        }
    }
}

/// A rectangle of cells: a symbol, a style and a display width each.
///
/// The buffer covers [`Buffer::area`], which need not start at the origin;
/// every method takes absolute coordinates and ignores cells outside the
/// area. A wide glyph (a CJK character or an emoji) occupies two cells: the
/// first holds the symbol and the second is a continuation with an empty
/// symbol and width zero. The buffer keeps that invariant, so writing over
/// half of a wide glyph clears the whole glyph.
///
/// It is Termite's own cell grid ([`CellBuffer`]), so a finished buffer goes
/// through the same renderer, diffing and terminal output as a retained view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    area: Rect,
    cells: CellBuffer,
}

impl Buffer {
    /// A buffer of blank cells covering `area`.
    ///
    /// # Panics
    ///
    /// When the area holds more than 1,048,576 cells.
    pub fn empty(area: Rect) -> Self {
        Self::try_empty(area).expect("buffer area holds at most 1,048,576 cells")
    }

    /// A buffer of blank cells covering `area`, or `None` when the area
    /// holds more than 1,048,576 cells.
    pub fn try_empty(area: Rect) -> Option<Self> {
        Some(Self {
            area,
            cells: CellBuffer::new(Size::new(area.width, area.height))?,
        })
    }

    /// A buffer whose rows are the given lines, each cell with the default
    /// style. Lines wider than the widest line are padded with spaces.
    pub fn with_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let lines: Vec<&str> = lines.into_iter().collect();
        let width = lines
            .iter()
            .map(|line| {
                crate::text_width::rendered(line)
                    .map(|(_, _, width)| width)
                    .sum::<usize>()
            })
            .max()
            .unwrap_or(0);
        let width = u16::try_from(width).unwrap_or(u16::MAX);
        let height = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let mut buffer = Self::empty(Rect::new(0, 0, width, height));
        for (row, line) in lines.iter().enumerate() {
            buffer.set_string(0, row as i32, line, CellStyle::new());
        }
        buffer
    }

    /// The area the buffer covers.
    pub const fn area(&self) -> Rect {
        self.area
    }

    /// The underlying cell grid, with the area's top-left cell at (0, 0).
    pub const fn cells(&self) -> &CellBuffer {
        &self.cells
    }

    /// Consume the buffer and return its cell grid.
    pub fn into_cells(self) -> CellBuffer {
        self.cells
    }

    /// Clear every cell to a blank with the default style.
    pub fn reset(&mut self) {
        self.cells = CellBuffer::new(self.cells.size()).expect("existing buffer size");
    }

    /// Change the area, keeping the cells only when the size is unchanged.
    pub fn resize(&mut self, area: Rect) {
        if Size::new(area.width, area.height) != self.cells.size() {
            self.cells = CellBuffer::new(Size::new(area.width, area.height))
                .expect("buffer area holds at most 1,048,576 cells");
        }
        self.area = area;
    }

    fn local(&self, x: i32, y: i32) -> Option<(u16, u16)> {
        if !self.area.contains(x, y) {
            return None;
        }
        Some(((x - self.area.x) as u16, (y - self.area.y) as u16))
    }

    /// Write a complete glyph at a position relative to the area origin.
    pub(crate) fn put_local(
        &mut self,
        column: u16,
        row: u16,
        symbol: &str,
        style: AttributedStyle,
    ) {
        self.cells.put_glyph(column, row, symbol, style);
    }

    /// The cell at an absolute position.
    pub fn cell(&self, x: i32, y: i32) -> Option<&Cell> {
        let (column, row) = self.local(x, y)?;
        self.cells.cell(column, row)
    }

    /// The attributes (dim, italic, underline, …) at an absolute position.
    pub fn text_attributes(&self, x: i32, y: i32) -> Option<TextAttributes> {
        let (column, row) = self.local(x, y)?;
        self.cells.text_attributes(column, row)
    }

    /// The complete style at an absolute position.
    pub fn style(&self, x: i32, y: i32) -> Option<AttributedStyle> {
        let (column, row) = self.local(x, y)?;
        Some(AttributedStyle {
            style: self.cells.cell(column, row)?.style,
            attributes: self.cells.text_attributes(column, row)?,
        })
    }

    /// A handle that edits the cell at an absolute position.
    pub fn cell_mut(&mut self, x: i32, y: i32) -> Option<CellMut<'_>> {
        let (column, row) = self.local(x, y)?;
        Some(CellMut {
            buffer: &mut self.cells,
            column,
            row,
        })
    }

    /// Write a string from `(x, y)` along one row, patching the style of
    /// each written cell. Text stops at the right edge of the area; control
    /// characters other than tab are skipped and a tab advances to the next
    /// multiple of eight columns. Returns the column after the last cell
    /// written.
    pub fn set_string(&mut self, x: i32, y: i32, text: &str, style: impl Into<CellStyle>) -> i32 {
        self.set_stringn(x, y, text, usize::MAX, style)
    }

    /// [`Buffer::set_string`], writing at most `max_width` columns.
    pub fn set_stringn(
        &mut self,
        x: i32,
        y: i32,
        text: &str,
        max_width: usize,
        style: impl Into<CellStyle>,
    ) -> i32 {
        let style = style.into();
        let limit = x.saturating_add(i32::try_from(max_width).unwrap_or(i32::MAX));
        let right = self.area.right().min(limit);
        let mut column = x;
        let line = text.split(['\n', '\r']).next().unwrap_or_default();
        for (_, symbol, width) in crate::text_width::rendered(line) {
            let Ok(width) = i32::try_from(width) else {
                break;
            };
            if width == 0 || symbol.chars().any(char::is_control) {
                continue;
            }
            if column.saturating_add(width) > right {
                break;
            }
            if let Some((local_x, local_y)) = self.local(column, y) {
                let base = self.style(column, y).unwrap_or_default();
                self.cells
                    .put_glyph(local_x, local_y, symbol, style.apply(base));
            }
            column = column.saturating_add(width);
        }
        column
    }

    /// Patch the style of every cell in `area`. Wide glyphs that start
    /// inside the area are restyled as a whole.
    pub fn set_style(&mut self, area: Rect, style: impl Into<CellStyle>) {
        let style = style.into();
        let area = area.intersection(self.area);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                if let (Some((column, row)), Some(base)) = (self.local(x, y), self.style(x, y)) {
                    self.cells.restyle(column, row, style.apply(base));
                }
            }
        }
    }

    /// Fill `area` with a one-column symbol and a complete style.
    pub fn fill(&mut self, area: Rect, symbol: &str, style: impl Into<CellStyle>) {
        let style = style.into();
        let area = area.intersection(self.area);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                if let (Some((column, row)), Some(base)) = (self.local(x, y), self.style(x, y)) {
                    self.cells.put_glyph(column, row, symbol, style.apply(base));
                }
            }
        }
    }

    /// Clear `area` to blank, default-styled cells.
    pub fn clear(&mut self, area: Rect) {
        self.fill(area, " ", CellStyle::reset());
    }

    /// Paint rich text inside `area`, wrapping and aligning it as a
    /// retained text node would, over `base` for unstyled spans.
    pub fn set_rich_text(&mut self, area: Rect, text: &RichText, base: AttributedStyle) {
        self.set_attributed_text(area, &text.clone().into(), base);
    }

    /// Paint attributed rich text inside `area` over `base`.
    pub fn set_attributed_text(
        &mut self,
        area: Rect,
        text: &AttributedRichText,
        base: AttributedStyle,
    ) {
        let bounds = area.offset(-self.area.x, -self.area.y);
        let full = Rect::new(0, 0, self.area.width, self.area.height);
        self.cells.paint_attributed_text(text, bounds, full, base);
    }

    /// Copy another buffer's cells over this one at the other buffer's area.
    pub fn merge(&mut self, other: &Self) {
        let full = Rect::new(0, 0, self.area.width, self.area.height);
        self.cells.compose(
            &other.cells,
            other.area.x - self.area.x,
            other.area.y - self.area.y,
            full,
        );
    }

    /// The symbols of each row, joined, with wide continuations skipped.
    /// Useful in tests.
    pub fn lines(&self) -> Vec<String> {
        let size = self.cells.size();
        (0..size.rows)
            .map(|row| {
                (0..size.columns)
                    .filter_map(|column| self.cells.cell(column, row))
                    .filter(|cell| cell.width > 0)
                    .map(|cell| cell.symbol.as_str())
                    .collect()
            })
            .collect()
    }
}

/// Edits one cell of a [`Buffer`] while keeping wide glyphs whole.
pub struct CellMut<'a> {
    buffer: &'a mut CellBuffer,
    column: u16,
    row: u16,
}

impl CellMut<'_> {
    fn current(&self) -> AttributedStyle {
        AttributedStyle {
            style: self
                .buffer
                .cell(self.column, self.row)
                .map(|cell| cell.style)
                .unwrap_or_default(),
            attributes: self
                .buffer
                .text_attributes(self.column, self.row)
                .unwrap_or_default(),
        }
    }

    /// The cell as it is now.
    pub fn get(&self) -> &Cell {
        self.buffer
            .cell(self.column, self.row)
            .expect("cell handle stays inside its buffer")
    }

    /// Replace the symbol, keeping the style. Returns the number of columns
    /// written: zero for a symbol that is not one printable grapheme or a
    /// wide symbol that would cross the right edge.
    pub fn set_symbol(&mut self, symbol: &str) -> u16 {
        let style = self.current();
        self.buffer.put_glyph(self.column, self.row, symbol, style)
    }

    /// Replace the symbol with a single character.
    pub fn set_char(&mut self, symbol: char) -> u16 {
        self.set_symbol(symbol.encode_utf8(&mut [0; 4]))
    }

    /// Patch the style.
    pub fn set_style(&mut self, style: impl Into<CellStyle>) -> &mut Self {
        let style = style.into().apply(self.current());
        self.buffer.restyle(self.column, self.row, style);
        self
    }

    /// Set the cell's text color.
    pub fn set_fg(&mut self, color: Color) -> &mut Self {
        self.set_style(CellStyle::new().fg(color))
    }

    /// Set the cell's background.
    pub fn set_bg(&mut self, color: Color) -> &mut Self {
        self.set_style(CellStyle::new().bg(color))
    }

    /// Reset the cell to a blank with the default style.
    pub fn reset(&mut self) {
        self.buffer
            .put_glyph(self.column, self.row, " ", AttributedStyle::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_patch_styles_clip_and_keep_wide_glyphs_whole() {
        let mut buffer = Buffer::empty(Rect::new(2, 1, 6, 2));
        buffer.set_style(buffer.area(), CellStyle::new().bg(Color::Indexed(4)));
        let end = buffer.set_string(2, 1, "a界bcdef", CellStyle::new().fg(Color::Cyan));
        assert_eq!(end, 8);
        assert_eq!(buffer.lines(), ["a界bcd", "      "]);
        let cell = buffer.cell(3, 1).unwrap();
        assert_eq!((cell.symbol.as_str(), cell.width), ("界", 2));
        assert_eq!(buffer.cell(4, 1).unwrap().width, 0);
        // The background drawn first survives the foreground-only patch.
        assert_eq!(cell.style.background, Color::Indexed(4));
        assert_eq!(cell.style.foreground, Color::Cyan);
        // Overwriting the continuation clears the whole wide glyph.
        buffer.set_string(4, 1, "x", CellStyle::new());
        assert_eq!(buffer.lines()[0], "a xbcd");
        // A wide glyph that would cross the right edge is not written.
        assert_eq!(buffer.set_string(7, 2, "界", CellStyle::new()), 7);
        assert_eq!(buffer.lines()[1], "      ");
        // Cells outside the area are ignored.
        assert_eq!(buffer.set_string(0, 0, "zz", CellStyle::new()), 2);
        assert!(buffer.cell(0, 0).is_none());
    }

    #[test]
    fn cell_handles_restyle_wide_glyphs_and_reject_invalid_symbols() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 1));
        buffer.set_string(0, 0, "界", CellStyle::new());
        buffer
            .cell_mut(1, 0)
            .unwrap()
            .set_style(CellStyle::new().fg(Color::White).italic());
        assert_eq!(buffer.cell(0, 0).unwrap().style.foreground, Color::White);
        assert!(buffer.text_attributes(1, 0).unwrap().italic);
        let mut cell = buffer.cell_mut(3, 0).unwrap();
        assert_eq!(cell.set_symbol("ab"), 0);
        assert_eq!(cell.set_symbol("\u{7}"), 0);
        assert_eq!(cell.set_symbol("界"), 0);
        assert_eq!(cell.set_char('z'), 1);
        assert_eq!(buffer.lines(), ["界 z"]);
        buffer.cell_mut(0, 0).unwrap().reset();
        assert_eq!(buffer.lines(), ["   z"]);
        assert_eq!(buffer.style(1, 0), Some(AttributedStyle::default()));
    }

    #[test]
    fn merge_rich_text_and_lines_share_coordinates() {
        let mut target = Buffer::empty(Rect::new(0, 0, 6, 2));
        let mut source = Buffer::empty(Rect::new(3, 1, 3, 1));
        source.set_string(3, 1, "abc", CellStyle::new().bold());
        target.merge(&source);
        assert_eq!(target.lines(), ["      ", "   abc"]);
        assert!(target.cell(4, 1).unwrap().style.bold);
        target.set_rich_text(
            Rect::new(0, 0, 3, 2),
            &RichText::plain("hello"),
            AttributedStyle::default(),
        );
        assert_eq!(target.lines(), ["hel   ", "lo abc"]);
        assert_eq!(Buffer::with_lines(["ab", "c"]).lines(), ["ab", "c "]);
        target.clear(Rect::new(0, 1, 6, 1));
        assert_eq!(target.lines()[1], "      ");
        assert!(!target.cell(4, 1).unwrap().style.bold);
    }
}
