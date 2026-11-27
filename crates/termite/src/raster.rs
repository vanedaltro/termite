//! Integer cell rasterization shared by drawing and chart widgets.

use std::collections::BTreeMap;

use crate::{RichText, TextOverflow, TextSpan, TextStyle};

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
        let Some(((mut x, mut y), (end_x, end_y))) = clip_line(from, to, self.width, self.height)
        else {
            return;
        };
        let dx = (end_x - x).abs();
        let dy = -(end_y - y).abs();
        let sx = (end_x - x).signum();
        let sy = (end_y - y).signum();
        let mut error = dx + dy;
        loop {
            self.point(x, y, glyph, style);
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

    pub fn blit(&mut self, source: &Self, x: u16, y: u16) {
        for (&(row, column), &(glyph, style)) in &source.cells {
            self.point(
                i32::from(x) + i32::from(column),
                i32::from(y) + i32::from(row),
                glyph,
                style,
            );
        }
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

/// Clip the segment parametrically before rasterizing it.
pub(crate) fn clip_line(
    start: (i32, i32),
    end: (i32, i32),
    width: u16,
    height: u16,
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
