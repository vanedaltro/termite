//! Integer cell rasterization shared by drawing and chart widgets.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{Color, RichText, TextOverflow, TextSpan, TextStyle};

pub(crate) struct Raster {
    pub width: u16,
    pub height: u16,
    cells: BTreeMap<(u16, u16), (char, TextStyle)>,
}

impl Raster {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: BTreeMap::new(),
        }
    }

    pub fn point(&mut self, x: i32, y: i32, glyph: char, style: TextStyle) {
        if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y))
            && x < self.width
            && y < self.height
        {
            self.cells.insert((y, x), (glyph, style));
        }
    }

    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), glyph: char, style: TextStyle) {
        let size = (i32::from(self.width), i32::from(self.height));
        line_points(size, from, to, |x, y| self.point(x, y, glyph, style));
    }

    pub fn into_points(self) -> impl Iterator<Item = (u16, u16, char, TextStyle)> {
        self.cells
            .into_iter()
            .map(|((row, column), (glyph, style))| (column, row, glyph, style))
    }

    pub fn into_text(self) -> RichText {
        let mut spans = Vec::new();
        let mut cursor = (0, 0);
        for ((row, column), (glyph, style)) in self.cells {
            if row > cursor.0 {
                spans.push(TextSpan::plain("\n".repeat(usize::from(row - cursor.0))));
                cursor = (row, 0);
            }
            if column > cursor.1 {
                spans.push(TextSpan::plain(" ".repeat(usize::from(column - cursor.1))));
            }
            spans.push(TextSpan::plain(glyph.to_string()).styled(style));
            cursor.1 = column + 1;
        }
        RichText {
            spans,
            rows: Some(self.height),
            overflow: TextOverflow::Clip,
            ..RichText::default()
        }
    }
}

/// Cell and subcell markers used by drawing batches and chart datasets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerMode {
    /// `•` in each cell.
    Dot,
    /// `█` in each cell.
    Block,
    /// `▄` in each cell.
    Bar,
    /// This glyph in each cell.
    Custom(char),
    /// Half blocks: one column and two rows per cell.
    HalfBlock,
    /// Quadrant blocks: two columns and two rows per cell.
    Quadrant,
    /// Sextant blocks: two columns and three rows per cell.
    Sextant,
    /// Braille dots: two columns and four rows per cell.
    Braille,
    /// Octant blocks: two columns and four rows per cell.
    Octant,
}

impl MarkerMode {
    pub(crate) fn resolution(self) -> (i32, i32) {
        match self {
            Self::HalfBlock => (1, 2),
            Self::Quadrant => (2, 2),
            Self::Sextant => (2, 3),
            Self::Braille | Self::Octant => (2, 4),
            _ => (1, 1),
        }
    }

    pub(crate) fn valid(self) -> bool {
        match self {
            Self::Custom(glyph) => crate::cell_plot::marker_glyph(glyph),
            _ => true,
        }
    }

    pub(crate) fn symbol(self, bits: usize) -> char {
        match self {
            Self::Dot => '•',
            Self::Block => '█',
            Self::Bar => '▄',
            Self::Custom(glyph) => glyph,
            Self::HalfBlock => [' ', '▀', '▄', '█'][bits],
            Self::Quadrant => marker_symbols::QUADRANTS[bits],
            Self::Sextant => marker_symbols::SEXTANTS[bits],
            Self::Octant => marker_symbols::OCTANTS[bits],
            Self::Braille => {
                let braille_bits = [0, 3, 1, 4, 2, 5, 6, 7]
                    .into_iter()
                    .enumerate()
                    .filter(|(index, _)| bits & (1 << index) != 0)
                    .fold(0, |mask, (_, bit)| mask | (1 << bit));
                char::from_u32(0x2800 + braille_bits).expect("valid Braille cell")
            }
        }
    }
}

mod marker_symbols;

pub(crate) struct MarkerRaster {
    size: (u16, u16),
    fallback: Color,
    cells: BTreeMap<(u16, u16), MarkerCell>,
}

struct MarkerCell {
    mode: MarkerMode,
    bits: usize,
    style: TextStyle,
    halves: [Color; 2],
    inherited_background: Option<Color>,
}

impl MarkerRaster {
    pub(crate) fn new(columns: u16, rows: u16, fallback: Color) -> Self {
        Self {
            size: (columns, rows),
            fallback,
            cells: BTreeMap::new(),
        }
    }

    pub(crate) fn resolution(&self, mode: MarkerMode) -> (i32, i32) {
        let (width, height) = mode.resolution();
        (
            i32::from(self.size.0) * width,
            i32::from(self.size.1) * height,
        )
    }

    pub(crate) fn point(&mut self, x: i32, y: i32, mode: MarkerMode, style: TextStyle) {
        let (width, height) = mode.resolution();
        let column = x / width;
        let row = y / height;
        if x < 0 || y < 0 || column >= i32::from(self.size.0) || row >= i32::from(self.size.1) {
            return;
        }
        let cell = self
            .cells
            .entry((row as u16, column as u16))
            .or_insert(MarkerCell {
                mode,
                bits: 0,
                style,
                halves: [self.fallback; 2],
                inherited_background: None,
            });
        if cell.mode != mode {
            // A previous filled background can be seen through the new marker.
            cell.inherited_background = cell.glyph_and_style().1.background;
            cell.mode = mode;
            cell.bits = 0;
        }
        let bit = (y % height * width + x % width) as usize;
        cell.bits |= 1 << bit;
        cell.style = style;
        if matches!(mode, MarkerMode::HalfBlock | MarkerMode::Block) {
            cell.halves[bit] = style.foreground.unwrap_or(self.fallback);
        }
    }

    pub(crate) fn into_points(self) -> impl Iterator<Item = (u16, u16, char, TextStyle)> {
        self.cells.into_iter().map(|((row, column), cell)| {
            let (glyph, style) = cell.glyph_and_style();
            (column, row, glyph, style)
        })
    }
}

impl MarkerCell {
    fn glyph_and_style(&self) -> (char, TextStyle) {
        let mut style = self.style;
        style.background = style.background.or(self.inherited_background);
        let glyph = match self.mode {
            MarkerMode::Block => {
                style.background = Some(self.halves[0]);
                '█'
            }
            MarkerMode::HalfBlock if self.bits == 3 => {
                let [upper, lower] = self.halves;
                style.foreground = Some(upper);
                style.background = Some(lower);
                if upper == lower { '█' } else { '▀' }
            }
            mode => mode.symbol(self.bits),
        };
        (glyph, style)
    }
}

pub(crate) fn line_points(
    (width, height): (i32, i32),
    from: (i32, i32),
    to: (i32, i32),
    mut point: impl FnMut(i32, i32),
) {
    let Some(((mut x, mut y), (end_x, end_y))) = clip_line(from, to, width, height) else {
        return;
    };
    let dx = (end_x - x).abs();
    let dy = -(end_y - y).abs();
    let sx = (end_x - x).signum();
    let sy = (end_y - y).signum();
    let mut error = dx + dy;
    loop {
        point(x, y);
        if (x, y) == (end_x, end_y) {
            break;
        }
        let step = 2 * error;
        if step >= dy {
            error += dy;
            x += sx;
        }
        if step <= dx {
            error += dx;
            y += sy;
        }
    }
}

/// Clip the segment parametrically before rasterizing it.
fn clip_line(
    start: (i32, i32),
    end: (i32, i32),
    width: i32,
    height: i32,
) -> Option<((i32, i32), (i32, i32))> {
    if width == 0 || height == 0 {
        return None;
    }
    let (x, y) = (f64::from(start.0), f64::from(start.1));
    let dx = f64::from(end.0) - x;
    let dy = f64::from(end.1) - y;
    let mut lower: f64 = 0.0;
    let mut upper: f64 = 1.0;
    for (p, q) in [
        (-dx, x),
        (dx, f64::from(width - 1) - x),
        (-dy, y),
        (dy, f64::from(height - 1) - y),
    ] {
        if p < 0.0 {
            lower = lower.max(q / p);
        } else if p > 0.0 {
            upper = upper.min(q / p);
        } else if q < 0.0 {
            return None;
        }
    }
    if lower > upper {
        return None;
    }
    let at = |t: f64| ((x + dx * t).round() as i32, (y + dy * t).round() as i32);
    Some((at(lower), at(upper)))
}
