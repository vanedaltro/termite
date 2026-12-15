//! Big-digit text: short strings drawn as large block-character glyphs.
//!
//! Glyphs come from small pixel fonts. The `block` font paints every pixel
//! as one full block cell, and the `half` font packs two pixel rows into
//! each cell with upper and lower half blocks, which gives a finer outline.
//! Glyph shapes never depend on color, so big text stays legible with
//! `NO_COLOR` or a monochrome palette.

use alloc::{string::String, vec::Vec};

use crate::{
    AttributedRichText, AttributedTextSpan, TextAlign, TextAttributeOverrides, TextOverflow,
    TextSpan, TextStyle,
};

/// The pixel font of a [`BigText`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum BigTextFont {
    /// A 3 by 5 pixel font with one full block per pixel: five rows.
    #[default]
    Block,
    /// A 5 by 7 pixel font drawn with half blocks: four rows.
    Half,
}

impl BigTextFont {
    /// The rows every glyph of this font occupies.
    pub const fn rows(self) -> u16 {
        match self {
            Self::Block => 5,
            Self::Half => 4,
        }
    }

    fn pixel_rows(self) -> usize {
        match self {
            Self::Block => 5,
            Self::Half => 7,
        }
    }

    fn glyph(self, ch: char) -> Option<&'static [&'static str]> {
        let ch = ch.to_ascii_uppercase();
        match self {
            Self::Block => block_glyph(ch),
            Self::Half => half_glyph(ch),
        }
    }
}

/// Large text for clocks and headline numbers.
///
/// Digits `0`-`9`, `A`-`Z` (lower case is drawn as upper case), space and
/// `: . , - + % / = ! ? ( ) ' _` have large forms in every font. Any other
/// grapheme is painted literally on the bottom row with blank cells above,
/// so every row has the same width. One blank column separates glyphs.
///
/// ```
/// use termite_render::{BigText, BigTextFont};
///
/// let clock = BigText::new("12:30").with_font(BigTextFont::Half);
/// assert_eq!(clock.text, "12:30");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BigText {
    /// The text.
    pub text: String,
    /// The glyph font.
    pub font: BigTextFont,
    /// Horizontal placement of the rows inside the painted area.
    pub align: TextAlign,
}

/// One laid-out cell: its text, display width, and whether it carries ink.
type LaidCell<'a> = (&'a str, usize, bool);

impl BigText {
    /// Large text in the default font, aligned at the start.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Set the glyph font.
    pub fn with_font(mut self, font: BigTextFont) -> Self {
        self.font = font;
        self
    }

    /// Set the horizontal placement.
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Text with control characters or zero-width graphemes is rejected.
    pub fn valid(&self) -> bool {
        !self.text.chars().any(char::is_control)
            && crate::text::rendered_clusters(
                &self.text,
                crate::text::active_profile(),
                crate::text::TAB_STOP,
            )
            .all(|(_, _, width)| width > 0)
    }

    /// The rows of the large form.
    pub fn rows(&self) -> u16 {
        self.font.rows()
    }

    /// The columns of the large form.
    pub fn columns(&self) -> u16 {
        let rows = self.layout();
        let width: usize = rows
            .last()
            .map_or(0, |row| row.iter().map(|cell| cell.1).sum());
        u16::try_from(width).unwrap_or(u16::MAX)
    }

    /// Whether the large form fits in `columns` by `rows` cells.
    pub fn fits(&self, columns: u16, rows: u16) -> bool {
        self.rows() <= rows && self.columns() <= columns
    }

    /// Render into `columns` by `rows` cells. Ink cells take `ink` and
    /// `attributes`. When the large form does not fit, the text is drawn
    /// as one row of plain text with the same style and alignment.
    pub fn display(
        &self,
        columns: u16,
        rows: u16,
        ink: TextStyle,
        attributes: TextAttributeOverrides,
    ) -> AttributedRichText {
        let align = match self.align {
            TextAlign::Justify => TextAlign::Start,
            align => align,
        };
        if columns == 0 || rows == 0 {
            return AttributedRichText::default();
        }
        let painted = |text: String, inked: bool| AttributedTextSpan {
            span: if inked {
                TextSpan::plain(text).styled(ink)
            } else {
                TextSpan::plain(text)
            },
            attributes: if inked {
                attributes
            } else {
                TextAttributeOverrides::default()
            },
        };
        if !self.fits(columns, rows) {
            return AttributedRichText::new(alloc::vec![painted(self.text.clone(), true)])
                .with_flow(align, TextOverflow::Clip)
                .with_viewport(0, 0, Some(1));
        }
        let mut spans = Vec::new();
        for (index, row) in self.layout().into_iter().enumerate() {
            if index > 0 {
                spans.push(TextSpan::plain("\n").into());
            }
            let mut run = String::new();
            let mut inked = false;
            for (cell, _, ink_cell) in row {
                if ink_cell != inked && !run.is_empty() {
                    spans.push(painted(core::mem::take(&mut run), inked));
                }
                inked = ink_cell;
                run.push_str(cell);
            }
            if !run.is_empty() {
                spans.push(painted(run, inked));
            }
        }
        AttributedRichText::new(spans)
            .with_flow(align, TextOverflow::Clip)
            .with_viewport(0, 0, Some(self.rows()))
    }

    /// The large form as rows of cells, all of the same display width.
    fn layout(&self) -> Vec<Vec<LaidCell<'_>>> {
        let font = self.font;
        let height = usize::from(font.rows());
        let mut rows: Vec<Vec<LaidCell<'_>>> = (0..height).map(|_| Vec::new()).collect();
        let mut first = true;
        for (_, grapheme, width) in crate::text::rendered_clusters(
            &self.text,
            crate::text::active_profile(),
            crate::text::TAB_STOP,
        ) {
            if width == 0 {
                continue;
            }
            if !first {
                for row in &mut rows {
                    row.push((" ", 1, false));
                }
            }
            first = false;
            let mut chars = grapheme.chars();
            let glyph = match (chars.next(), chars.next()) {
                (Some(ch), None) => font.glyph(ch),
                _ => None,
            };
            let Some(glyph) = glyph else {
                for row in &mut rows[..height - 1] {
                    for _ in 0..width {
                        row.push((" ", 1, false));
                    }
                }
                rows[height - 1].push((grapheme, width, true));
                continue;
            };
            let pixel = |row: usize, column: usize| {
                glyph
                    .get(row)
                    .and_then(|line| line.as_bytes().get(column))
                    .is_some_and(|byte| *byte == b'#')
            };
            let glyph_width = glyph.first().map_or(0, |line| line.len());
            for (index, row) in rows.iter_mut().enumerate() {
                for column in 0..glyph_width {
                    let cell = match font {
                        BigTextFont::Block => {
                            if pixel(index, column) {
                                "█"
                            } else {
                                " "
                            }
                        }
                        BigTextFont::Half => {
                            let top = pixel(index * 2, column);
                            let bottom =
                                index * 2 + 1 < font.pixel_rows() && pixel(index * 2 + 1, column);
                            match (top, bottom) {
                                (true, true) => "█",
                                (true, false) => "▀",
                                (false, true) => "▄",
                                (false, false) => " ",
                            }
                        }
                    };
                    row.push((cell, 1, cell != " "));
                }
            }
        }
        rows
    }
}

fn block_glyph(ch: char) -> Option<&'static [&'static str]> {
    Some(match ch {
        '0' => &["###", "# #", "# #", "# #", "###"],
        '1' => &[" # ", "## ", " # ", " # ", "###"],
        '2' => &["###", "  #", "###", "#  ", "###"],
        '3' => &["###", "  #", "###", "  #", "###"],
        '4' => &["# #", "# #", "###", "  #", "  #"],
        '5' => &["###", "#  ", "###", "  #", "###"],
        '6' => &["###", "#  ", "###", "# #", "###"],
        '7' => &["###", "  #", "  #", "  #", "  #"],
        '8' => &["###", "# #", "###", "# #", "###"],
        '9' => &["###", "# #", "###", "  #", "###"],
        'A' => &[" # ", "# #", "###", "# #", "# #"],
        'B' => &["## ", "# #", "## ", "# #", "## "],
        'C' => &[" ##", "#  ", "#  ", "#  ", " ##"],
        'D' => &["## ", "# #", "# #", "# #", "## "],
        'E' => &["###", "#  ", "## ", "#  ", "###"],
        'F' => &["###", "#  ", "## ", "#  ", "#  "],
        'G' => &[" ##", "#  ", "# #", "# #", " ##"],
        'H' => &["# #", "# #", "###", "# #", "# #"],
        'I' => &["###", " # ", " # ", " # ", "###"],
        'J' => &["  #", "  #", "  #", "# #", " # "],
        'K' => &["# #", "# #", "## ", "# #", "# #"],
        'L' => &["#  ", "#  ", "#  ", "#  ", "###"],
        'M' => &["# #", "###", "###", "# #", "# #"],
        'N' => &["## ", "# #", "# #", "# #", "# #"],
        'O' => &[" # ", "# #", "# #", "# #", " # "],
        'P' => &["## ", "# #", "## ", "#  ", "#  "],
        'Q' => &[" # ", "# #", "# #", "###", " ##"],
        'R' => &["## ", "# #", "## ", "# #", "# #"],
        'S' => &[" ##", "#  ", " # ", "  #", "## "],
        'T' => &["###", " # ", " # ", " # ", " # "],
        'U' => &["# #", "# #", "# #", "# #", "###"],
        'V' => &["# #", "# #", "# #", "# #", " # "],
        'W' => &["# #", "# #", "###", "###", "# #"],
        'X' => &["# #", "# #", " # ", "# #", "# #"],
        'Y' => &["# #", "# #", " # ", " # ", " # "],
        'Z' => &["###", "  #", " # ", "#  ", "###"],
        ' ' => &["  ", "  ", "  ", "  ", "  "],
        ':' => &[" ", "#", " ", "#", " "],
        '.' => &[" ", " ", " ", " ", "#"],
        ',' => &[" ", " ", " ", "#", "#"],
        '\'' => &["#", "#", " ", " ", " "],
        '!' => &["#", "#", "#", " ", "#"],
        '-' => &["   ", "   ", "###", "   ", "   "],
        '+' => &["   ", " # ", "###", " # ", "   "],
        '=' => &["   ", "###", "   ", "###", "   "],
        '_' => &["   ", "   ", "   ", "   ", "###"],
        '%' => &["# #", "  #", " # ", "#  ", "# #"],
        '/' => &["  #", "  #", " # ", "#  ", "#  "],
        '?' => &["###", "  #", " ##", "   ", " # "],
        '(' => &[" #", "# ", "# ", "# ", " #"],
        ')' => &["# ", " #", " #", " #", "# "],
        _ => return None,
    })
}

fn half_glyph(ch: char) -> Option<&'static [&'static str]> {
    Some(match ch {
        '0' => &[
            " ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### ",
        ],
        '1' => &[
            "  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
        '2' => &[
            " ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####",
        ],
        '3' => &[
            "#####", "   # ", "  #  ", "   # ", "    #", "#   #", " ### ",
        ],
        '4' => &[
            "   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # ",
        ],
        '5' => &[
            "#####", "#    ", "#### ", "    #", "    #", "#   #", " ### ",
        ],
        '6' => &[
            "  ## ", " #   ", "#    ", "#### ", "#   #", "#   #", " ### ",
        ],
        '7' => &[
            "#####", "    #", "   # ", "  #  ", " #   ", " #   ", " #   ",
        ],
        '8' => &[
            " ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### ",
        ],
        '9' => &[
            " ### ", "#   #", "#   #", " ####", "    #", "   # ", " ##  ",
        ],
        'A' => &[
            " ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
        'B' => &[
            "#### ", "#   #", "#   #", "#### ", "#   #", "#   #", "#### ",
        ],
        'C' => &[
            " ### ", "#   #", "#    ", "#    ", "#    ", "#   #", " ### ",
        ],
        'D' => &[
            "#### ", "#   #", "#   #", "#   #", "#   #", "#   #", "#### ",
        ],
        'E' => &[
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####",
        ],
        'F' => &[
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#    ",
        ],
        'G' => &[
            " ### ", "#   #", "#    ", "# ###", "#   #", "#   #", " ####",
        ],
        'H' => &[
            "#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
        'I' => &[
            " ### ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
        'J' => &[
            "  ###", "   # ", "   # ", "   # ", "   # ", "#  # ", " ##  ",
        ],
        'K' => &[
            "#   #", "#  # ", "# #  ", "##   ", "# #  ", "#  # ", "#   #",
        ],
        'L' => &[
            "#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####",
        ],
        'M' => &[
            "#   #", "## ##", "# # #", "# # #", "#   #", "#   #", "#   #",
        ],
        'N' => &[
            "#   #", "#   #", "##  #", "# # #", "#  ##", "#   #", "#   #",
        ],
        'O' => &[
            " ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        'P' => &[
            "#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    ",
        ],
        'Q' => &[
            " ### ", "#   #", "#   #", "#   #", "# # #", "#  # ", " ## #",
        ],
        'R' => &[
            "#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #",
        ],
        'S' => &[
            " ####", "#    ", "#    ", " ### ", "    #", "    #", "#### ",
        ],
        'T' => &[
            "#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        'U' => &[
            "#   #", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        'V' => &[
            "#   #", "#   #", "#   #", "#   #", "#   #", " # # ", "  #  ",
        ],
        'W' => &[
            "#   #", "#   #", "#   #", "# # #", "# # #", "# # #", " # # ",
        ],
        'X' => &[
            "#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #",
        ],
        'Y' => &[
            "#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        'Z' => &[
            "#####", "    #", "   # ", "  #  ", " #   ", "#    ", "#####",
        ],
        ' ' => &["   ", "   ", "   ", "   ", "   ", "   ", "   "],
        ':' => &[" ", " ", "#", " ", "#", " ", " "],
        '.' => &[" ", " ", " ", " ", " ", " ", "#"],
        ',' => &[" ", " ", " ", " ", " ", "#", "#"],
        '\'' => &["#", "#", " ", " ", " ", " ", " "],
        '!' => &["#", "#", "#", "#", "#", " ", "#"],
        '-' => &[
            "     ", "     ", "     ", "#####", "     ", "     ", "     ",
        ],
        '+' => &[
            "     ", "  #  ", "  #  ", "#####", "  #  ", "  #  ", "     ",
        ],
        '=' => &[
            "     ", "     ", "#####", "     ", "#####", "     ", "     ",
        ],
        '_' => &[
            "     ", "     ", "     ", "     ", "     ", "     ", "#####",
        ],
        '%' => &[
            "##   ", "##  #", "   # ", "  #  ", " #   ", "#  ##", "   ##",
        ],
        '/' => &[
            "     ", "    #", "   # ", "  #  ", " #   ", "#    ", "     ",
        ],
        '?' => &[
            " ### ", "#   #", "    #", "   # ", "  #  ", "     ", "  #  ",
        ],
        '(' => &["  #", " # ", "#  ", "#  ", "#  ", " # ", "  #"],
        ')' => &["#  ", " # ", "  #", "  #", "  #", " # ", "#  "],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn rows(big: &BigText, columns: u16, rows: u16) -> Vec<String> {
        let text = big.display(columns, rows, TextStyle::default(), Default::default());
        let plain: String = text
            .as_text()
            .spans
            .iter()
            .map(|span| span.text.as_str())
            .collect();
        plain.split('\n').map(String::from).collect()
    }

    #[test]
    fn every_glyph_row_has_its_glyph_width() {
        for font in [BigTextFont::Block, BigTextFont::Half] {
            for ch in (0x20u8..0x7f).map(char::from) {
                if let Some(glyph) = font.glyph(ch) {
                    assert_eq!(glyph.len(), font.pixel_rows(), "{font:?} {ch:?}");
                    let width = glyph[0].len();
                    assert!(
                        glyph.iter().all(|row| row.len() == width),
                        "{font:?} {ch:?}"
                    );
                    assert!(
                        glyph
                            .iter()
                            .all(|row| row.bytes().all(|b| b == b'#' || b == b' '))
                    );
                }
            }
        }
    }

    #[test]
    fn half_font_packs_two_pixel_rows_per_cell() {
        let big = BigText::new("1").with_font(BigTextFont::Half);
        assert_eq!(
            rows(&big, 5, 4),
            vec![" ▄█  ", "  █  ", "  █  ", " ▀▀▀ "]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn paints_into_an_alloc_only_cell_buffer() {
        let big = BigText::new("7").with_align(TextAlign::End);
        let size = crate::Size::new(4, 5);
        let screen = crate::Rect::new(0, 0, 4, 5);
        let mut frame = crate::CellBuffer::new(size).unwrap();
        let ink = TextStyle {
            foreground: Some(crate::Color::Indexed(2)),
            ..TextStyle::default()
        };
        let text = big.display(4, 5, ink, TextAttributeOverrides::default());
        frame.paint_attributed_text(&text, screen, screen, crate::Style::default().into());
        let row = |row| -> String {
            (0..4)
                .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
                .collect()
        };
        assert_eq!(row(0), " ███");
        assert_eq!(row(4), "   █");
        assert_eq!(
            frame.cell(1, 0).unwrap().style.foreground,
            crate::Color::Indexed(2)
        );
        assert_eq!(
            frame.cell(0, 0).unwrap().style.foreground,
            crate::Color::Default
        );
    }

    #[test]
    fn wide_literals_keep_rows_aligned() {
        let big = BigText::new("1界");
        assert_eq!(big.columns(), 6);
        assert_eq!(rows(&big, 6, 5)[4], "███ 界");
        assert_eq!(rows(&big, 6, 5)[0], " █    ");
    }
}
