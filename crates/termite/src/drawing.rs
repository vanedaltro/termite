//! Ordered cell drawing with clipping and Braille subcells.

use std::collections::BTreeMap;

use serde::Deserialize;
use unicode_width::UnicodeWidthChar;

use crate::{TextStyle, raster::Raster};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl From<Point> for (i32, i32) {
    fn from(point: Point) -> Self {
        (point.x, point.y)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum DrawingShape {
    Point {
        at: Point,
    },
    Points {
        points: Vec<Point>,
    },
    Line {
        from: Point,
        to: Point,
    },
    Rectangle {
        at: Point,
        width: u16,
        height: u16,
    },
    Fill {
        at: Point,
        width: u16,
        height: u16,
    },
    Clear {
        at: Point,
        width: u16,
        height: u16,
    },
    Circle {
        center: Point,
        radius: u16,
    },
    Text {
        at: Point,
        text: String,
    },
    Pattern {
        at: Point,
        lines: Vec<String>,
    },
    Map {
        points: Vec<Point>,
        min: Point,
        max: Point,
    },
    Braille {
        dots: Vec<Point>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawingCommand {
    pub shape: DrawingShape,
    pub marker: char,
    pub style: TextStyle,
}

impl DrawingCommand {
    pub fn new(shape: DrawingShape) -> Self {
        Self {
            shape,
            marker: '•',
            style: TextStyle::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub columns: u16,
    pub rows: u16,
    pub commands: Vec<DrawingCommand>,
}

impl Drawing {
    pub(crate) fn valid(&self) -> bool {
        self.columns > 0
            && self.rows > 0
            && self
                .commands
                .iter()
                .all(|command| command.marker.width() == Some(1))
    }

    pub(crate) fn render(
        &self,
        columns: u16,
        rows: u16,
        mut write: impl FnMut(i32, i32, &str, TextStyle),
    ) {
        let columns = columns.min(self.columns);
        let rows = rows.min(self.rows);
        for command in &self.commands {
            let DrawingCommand {
                shape,
                marker,
                style,
            } = command;
            match shape {
                DrawingShape::Text { at, text } => write(at.x, at.y, text, *style),
                DrawingShape::Pattern { at, lines } => {
                    for (index, text) in lines.iter().enumerate() {
                        let row =
                            at.y.saturating_add(i32::try_from(index).unwrap_or(i32::MAX));
                        if row >= i32::from(rows) {
                            break;
                        }
                        if row >= 0 {
                            write(at.x, row, text, *style);
                        }
                    }
                }
                DrawingShape::Fill { at, width, height }
                | DrawingShape::Clear { at, width, height } => {
                    let x = at.x.max(0);
                    let y = at.y.max(0);
                    let right =
                        at.x.saturating_add(i32::from(*width))
                            .min(i32::from(columns));
                    let bottom = at.y.saturating_add(i32::from(*height)).min(i32::from(rows));
                    let clear = matches!(shape, DrawingShape::Clear { .. });
                    let (glyph, style) = if clear {
                        (' ', TextStyle::default())
                    } else {
                        (*marker, *style)
                    };
                    let line = glyph
                        .to_string()
                        .repeat(right.saturating_sub(x).max(0) as usize);
                    if !line.is_empty() {
                        for row in y..bottom {
                            write(x, row, &line, style);
                        }
                    }
                }
                _ => {
                    let raster = rasterize(columns, rows, shape, *marker, *style);
                    for (x, y, glyph, style) in raster.into_points() {
                        let mut bytes = [0; 4];
                        write(
                            i32::from(x),
                            i32::from(y),
                            glyph.encode_utf8(&mut bytes),
                            style,
                        );
                    }
                }
            }
        }
    }
}

fn rasterize(
    columns: u16,
    rows: u16,
    shape: &DrawingShape,
    marker: char,
    style: TextStyle,
) -> Raster {
    let mut raster = Raster::new(columns, rows);
    match shape {
        DrawingShape::Point { at } => raster.point(at.x, at.y, marker, style),
        DrawingShape::Points { points } => {
            for point in points {
                raster.point(point.x, point.y, marker, style);
            }
        }
        DrawingShape::Line { from, to } => raster.line((*from).into(), (*to).into(), marker, style),
        DrawingShape::Rectangle { at, width, height } if *width > 0 && *height > 0 => {
            let x = at.x;
            let y = at.y;
            let right = x.saturating_add(i32::from(*width) - 1);
            let bottom = y.saturating_add(i32::from(*height) - 1);
            raster.line((x, y), (right, y), marker, style);
            raster.line((right, y), (right, bottom), marker, style);
            raster.line((right, bottom), (x, bottom), marker, style);
            raster.line((x, bottom), (x, y), marker, style);
        }
        DrawingShape::Circle { center, radius } => {
            circle(*center, *radius, |x, y| raster.point(x, y, marker, style));
        }
        DrawingShape::Map { points, min, max } if min.x < max.x && min.y < max.y => {
            let project = |value: i32, low: i32, high: i32, cells: u16| {
                let numerator =
                    (i64::from(value) - i64::from(low)) * i64::from(cells.saturating_sub(1));
                (numerator / (i64::from(high) - i64::from(low))) as i32
            };
            for point in points {
                if (min.x..=max.x).contains(&point.x) && (min.y..=max.y).contains(&point.y) {
                    let x = project(point.x, min.x, max.x, columns);
                    let y = i32::from(rows) - 1 - project(point.y, min.y, max.y, rows);
                    raster.point(x, y, marker, style);
                }
            }
        }
        DrawingShape::Braille { dots } => {
            let mut cells = BTreeMap::<(i32, i32), u32>::new();
            let bits = [[0, 1, 2, 6], [3, 4, 5, 7]];
            for dot in dots {
                if dot.x < 0
                    || dot.y < 0
                    || dot.x / 2 >= i32::from(columns)
                    || dot.y / 4 >= i32::from(rows)
                {
                    continue;
                }
                let cell = cells.entry((dot.x / 2, dot.y / 4)).or_default();
                *cell |= 1 << bits[(dot.x % 2) as usize][(dot.y % 4) as usize];
            }
            for ((x, y), bits) in cells {
                raster.point(
                    x,
                    y,
                    char::from_u32(0x2800 + bits).expect("valid Braille cell"),
                    style,
                );
            }
        }
        _ => {}
    }
    raster
}

fn circle(center: Point, radius: u16, mut plot: impl FnMut(i32, i32)) {
    let mut x = i32::from(radius);
    let mut y = 0;
    let mut error = 1 - x;
    while x >= y {
        for (dx, dy) in [
            (x, y),
            (y, x),
            (-y, x),
            (-x, y),
            (-x, -y),
            (-y, -x),
            (y, -x),
            (x, -y),
        ] {
            plot(center.x.saturating_add(dx), center.y.saturating_add(dy));
        }
        y += 1;
        if error < 0 {
            error += 2 * y + 1;
        } else {
            x -= 1;
            error += 2 * (y - x) + 1;
        }
    }
}
