//! Ordered cell drawing with clipping and Braille subcells.

use serde::Deserialize;
use unicode_width::UnicodeWidthChar;

use crate::{
    Color, TextStyle,
    raster::{MarkerMode, MarkerRaster, Raster, line_points},
};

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

/// An ordered shape inside a subcell marker batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerShape {
    pub geometry: DrawingShape,
    pub style: TextStyle,
}

/// Shapes in this batch accumulate at one marker resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerBatch {
    pub mode: MarkerMode,
    pub shapes: Vec<MarkerShape>,
}

/// A drawing command or a composite group of markers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawingStep {
    Command(DrawingCommand),
    Markers(MarkerBatch),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DrawingView {
    pub columns: u16,
    pub rows: u16,
    pub steps: Vec<DrawingStep>,
}

impl From<Drawing> for DrawingView {
    fn from(drawing: Drawing) -> Self {
        Self {
            columns: drawing.columns,
            rows: drawing.rows,
            steps: drawing
                .commands
                .into_iter()
                .map(DrawingStep::Command)
                .collect(),
        }
    }
}

impl DrawingView {
    pub(crate) fn valid(&self) -> bool {
        self.columns > 0
            && self.rows > 0
            && self.steps.iter().all(|step| match step {
                DrawingStep::Command(command) => command.marker.width() == Some(1),
                DrawingStep::Markers(batch) => {
                    batch.mode.valid()
                        && batch.shapes.iter().all(|shape| {
                            matches!(
                                shape.geometry,
                                DrawingShape::Point { .. }
                                    | DrawingShape::Points { .. }
                                    | DrawingShape::Line { .. }
                                    | DrawingShape::Rectangle { .. }
                                    | DrawingShape::Circle { .. }
                                    | DrawingShape::Map { .. }
                            )
                        })
                }
            })
    }

    pub(crate) fn render(
        &self,
        columns: u16,
        rows: u16,
        foreground: Color,
        mut write: impl FnMut(i32, i32, &str, TextStyle, bool),
    ) {
        let columns = columns.min(self.columns);
        let rows = rows.min(self.rows);
        for step in &self.steps {
            let command = match step {
                DrawingStep::Command(command) => command,
                DrawingStep::Markers(batch) => {
                    let mut raster = MarkerRaster::new(columns, rows, foreground);
                    let size = raster.resolution(batch.mode);
                    for shape in &batch.shapes {
                        plot_geometry(&shape.geometry, size, |x, y| {
                            raster.point(x, y, batch.mode, shape.style);
                        });
                    }
                    write_points(raster.into_points(), true, &mut write);
                    continue;
                }
            };
            let DrawingCommand {
                shape,
                marker,
                style,
            } = command;
            match shape {
                DrawingShape::Text { at, text } => write(at.x, at.y, text, *style, false),
                DrawingShape::Pattern { at, lines } => {
                    for (index, text) in lines.iter().enumerate() {
                        let row =
                            at.y.saturating_add(i32::try_from(index).unwrap_or(i32::MAX));
                        if row >= i32::from(rows) {
                            break;
                        }
                        if row >= 0 {
                            write(at.x, row, text, *style, false);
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
                            write(x, row, &line, style, false);
                        }
                    }
                }
                DrawingShape::Braille { dots } => {
                    let mut raster = MarkerRaster::new(columns, rows, foreground);
                    for dot in dots {
                        raster.point(dot.x, dot.y, MarkerMode::Braille, *style);
                    }
                    write_points(raster.into_points(), false, &mut write);
                }
                _ => {
                    let mut raster = Raster::new(columns, rows);
                    plot_geometry(shape, (i32::from(columns), i32::from(rows)), |x, y| {
                        raster.point(x, y, *marker, *style);
                    });
                    write_points(raster.into_points(), false, &mut write);
                }
            }
        }
    }
}

fn write_points(
    points: impl Iterator<Item = (u16, u16, char, TextStyle)>,
    preserve_background: bool,
    write: &mut impl FnMut(i32, i32, &str, TextStyle, bool),
) {
    for (x, y, glyph, style) in points {
        let mut bytes = [0; 4];
        write(
            i32::from(x),
            i32::from(y),
            glyph.encode_utf8(&mut bytes),
            style,
            preserve_background,
        );
    }
}

fn plot_geometry(
    shape: &DrawingShape,
    (columns, rows): (i32, i32),
    mut plot: impl FnMut(i32, i32),
) {
    let size = (columns, rows);
    match shape {
        DrawingShape::Point { at } => plot(at.x, at.y),
        DrawingShape::Points { points } => {
            for point in points {
                plot(point.x, point.y);
            }
        }
        DrawingShape::Line { from, to } => line_points(size, (*from).into(), (*to).into(), plot),
        DrawingShape::Rectangle { at, width, height } if *width > 0 && *height > 0 => {
            let x = at.x;
            let y = at.y;
            let right = x.saturating_add(i32::from(*width) - 1);
            let bottom = y.saturating_add(i32::from(*height) - 1);
            for (from, to) in [
                ((x, y), (right, y)),
                ((right, y), (right, bottom)),
                ((right, bottom), (x, bottom)),
                ((x, bottom), (x, y)),
            ] {
                line_points(size, from, to, &mut plot);
            }
        }
        DrawingShape::Circle { center, radius } => circle(*center, *radius, plot),
        DrawingShape::Map { points, min, max } if min.x < max.x && min.y < max.y => {
            let project = |value: i32, low: i32, high: i32, cells: i32| {
                let numerator =
                    (i64::from(value) - i64::from(low)) * i64::from(cells.saturating_sub(1));
                (numerator / (i64::from(high) - i64::from(low))) as i32
            };
            for point in points {
                if (min.x..=max.x).contains(&point.x) && (min.y..=max.y).contains(&point.y) {
                    let x = project(point.x, min.x, max.x, columns);
                    let y = rows - 1 - project(point.y, min.y, max.y, rows);
                    plot(x, y);
                }
            }
        }
        _ => {}
    }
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
