//! Clipped, multi-series terminal charts.

use serde::Deserialize;

use crate::{
    Color, MarkerMode, RichText, TextStyle,
    raster::{MarkerRaster, Raster, line_points},
};

/// An integer axis range of a [`Chart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartRange {
    /// The value at the start of the axis.
    pub min: i64,
    /// The value at the end of the axis; must exceed `min`.
    pub max: i64,
}

impl ChartRange {
    fn contains(self, value: i64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    fn project(self, value: i64, cells: i32) -> i32 {
        self.project_unclamped(value, cells)
            .clamp(i128::from(i32::MIN / 2), i128::from(i32::MAX / 2)) as i32
    }

    fn project_unclamped(self, value: i64, cells: i32) -> i128 {
        let delta = i128::from(value) - i128::from(self.min);
        let range = i128::from(self.max) - i128::from(self.min);
        let limit = i128::from(cells.saturating_sub(1));
        let scaled = delta * limit / range;
        if value < self.min {
            scaled.min(-1)
        } else if value > self.max {
            scaled.max(limit + 1)
        } else {
            scaled
        }
    }

    fn clip_parameters(self, from: i64, to: i64) -> Option<[LineParameter; 2]> {
        let length = from.abs_diff(to);
        if length == 0 {
            return self
                .contains(from)
                .then_some([LineParameter::START, LineParameter::END]);
        }
        let distance = |a, b| i128::from(a) - i128::from(b);
        let (entry, exit) = if from < to {
            (distance(self.min, from), distance(self.max, from))
        } else {
            (distance(from, self.max), distance(from, self.min))
        };
        (entry <= i128::from(length) && exit >= 0).then(|| {
            [
                LineParameter {
                    numerator: entry.max(0) as u64,
                    denominator: length,
                },
                LineParameter {
                    numerator: exit.min(i128::from(length)) as u64,
                    denominator: length,
                },
            ]
        })
    }

    fn project_at(self, from: i64, to: i64, parameter: LineParameter, cells: i32) -> i32 {
        if parameter.numerator == 0 {
            return self.project(from, cells);
        }
        if parameter.numerator == parameter.denominator {
            return self.project(to, cells);
        }
        // Split whole and fractional offsets before scaling to cells.
        // Both endpoint distances can span the full i64 range.
        let distance = u128::from(from.abs_diff(to)) * u128::from(parameter.numerator);
        let denominator = u128::from(parameter.denominator);
        let whole = (distance / denominator) as i128;
        let fraction = distance % denominator;
        let start = i128::from(from) - i128::from(self.min);
        let (whole, fraction) = if from <= to {
            (start + whole, fraction)
        } else if fraction == 0 {
            (start - whole, 0)
        } else {
            (start - whole - 1, denominator - fraction)
        };
        let limit = (cells - 1) as u128;
        let span = u128::from(self.min.abs_diff(self.max));
        let fraction = fraction * limit;
        let scaled = whole as u128 * limit + fraction / denominator;
        // Round at half a cell using the remainder from both divisions.
        let twice_remainder =
            (scaled % span) * 2 + u128::from((fraction % denominator) * 2 >= denominator);
        (scaled / span + u128::from(twice_remainder >= span)) as i32
    }
}

#[derive(Clone, Copy)]
struct LineParameter {
    numerator: u64,
    denominator: u64,
}

impl LineParameter {
    const START: Self = Self {
        numerator: 0,
        denominator: 1,
    };
    const END: Self = Self {
        numerator: 1,
        denominator: 1,
    };

    fn precedes(self, other: Self) -> bool {
        u128::from(self.numerator) * u128::from(other.denominator)
            < u128::from(other.numerator) * u128::from(self.denominator)
    }
}

/// An integer data point of a [`Chart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartPoint {
    /// The X value.
    pub x: i64,
    /// The Y value.
    pub y: i64,
}

/// How a [`ChartSeries`] is drawn.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SeriesKind {
    /// Points joined by lines.
    Line,
    /// Separate points.
    Scatter,
    /// Vertical bars.
    Bar,
}

/// One series of a [`Chart`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartSeries {
    /// The name in the legend.
    pub name: String,
    /// How the series is drawn.
    pub kind: SeriesKind,
    /// The points.
    pub points: Vec<ChartPoint>,
    /// A marker glyph that replaces the kind's default.
    pub marker: Option<char>,
}

/// A line, scatter or bar chart of integer series, mounted with [`Widget::chart`](crate::Widget::chart). [`ChartPresentation`](crate::ChartPresentation) adds tick labels and fractional data.
///
/// ```
/// use termite::{Chart, ChartPoint, ChartRange, ChartSeries, SeriesKind};
///
/// let chart = Chart {
///     x: ChartRange { min: 0, max: 10 },
///     y: ChartRange { min: 0, max: 5 },
///     rows: 6,
///     legend: false,
///     x_label: None,
///     y_label: None,
///     series: vec![ChartSeries {
///         name: "load".into(),
///         kind: SeriesKind::Line,
///         points: vec![ChartPoint { x: 0, y: 1 }, ChartPoint { x: 10, y: 4 }],
///         marker: None,
///     }],
/// };
/// assert!(!chart.display(20, 6).spans.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    /// The X range.
    pub x: ChartRange,
    /// The Y range.
    pub y: ChartRange,
    /// The height in rows.
    pub rows: u16,
    /// Show a legend row when the chart has room for it.
    #[serde(default)]
    pub legend: bool,
    /// The X axis label, shown when the chart is at least five rows tall.
    pub x_label: Option<String>,
    /// The Y axis label, shown when the chart is at least five rows tall.
    pub y_label: Option<String>,
    /// The series, drawn in order.
    pub series: Vec<ChartSeries>,
}

impl Chart {
    pub(crate) fn valid(&self) -> bool {
        self.rows > 0
            && self.x.min < self.x.max
            && self.y.min < self.y.max
            && self
                .series
                .iter()
                .all(|s| s.marker.is_none_or(crate::cell_plot::marker_glyph))
    }

    /// Draw the chart into `columns` by `height` cells, limited to `rows`.
    pub fn display(&self, columns: u16, height: u16) -> RichText {
        self.display_with_markers(columns, height, &[])
    }

    /// Render with an optional marker mode at each dataset index.
    /// Missing entries use the corresponding dataset's existing cell marker.
    pub fn display_with_markers(
        &self,
        columns: u16,
        height: u16,
        modes: &[Option<MarkerMode>],
    ) -> RichText {
        let height = height.min(self.rows);
        let mut surface = Raster::new(columns, height);
        if !self.valid() || !self.valid_marker_modes(modes) || columns < 4 || height < 3 {
            return surface.into_text();
        }
        let y_label = self.y_label.as_deref().filter(|_| height >= 5);
        let x_label = self.x_label.as_deref().filter(|_| height >= 5);
        let legend = self.legend && height >= 6;
        let top = u16::from(y_label.is_some());
        let bottom = u16::from(x_label.is_some()) + u16::from(legend);
        let plot_height = height - 1 - top - bottom;
        let mut plot = MarkerRaster::new(columns - 1, plot_height, Color::Default);
        if let Some(label) = y_label {
            label_into(&mut surface, 0, 0, label, TextStyle::default());
        }
        surface.line(
            (0, i32::from(top)),
            (0, i32::from(top + plot_height) - 1),
            '│',
            TextStyle::default(),
        );
        let base = i32::from(top + plot_height);
        surface.point(0, base, '└', TextStyle::default());
        surface.line(
            (1, base),
            (i32::from(columns) - 1, base),
            '─',
            TextStyle::default(),
        );
        let mut bar_index = 0i32;
        let bars = self
            .series
            .iter()
            .filter(|series| series.kind == SeriesKind::Bar)
            .count();
        // Group offsets are in cells, so all bars need the same anchor column.
        let bar_columns = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, series)| series.kind == SeriesKind::Bar)
            .map(|(index, series)| series_mode(series, modes, index).resolution().0)
            .min()
            .unwrap_or(1);
        for (index, series) in self.series.iter().enumerate() {
            let rank = i32::try_from(bars / 2).unwrap_or(i32::MAX / 2);
            let offset = bar_index.saturating_sub(rank);
            self.plot_series(
                &mut plot,
                series,
                plot_style(index),
                offset,
                bar_columns,
                series_mode(series, modes, index),
            );
            if series.kind == SeriesKind::Bar {
                bar_index = bar_index.saturating_add(1);
            }
        }
        for (column, row, glyph, style) in plot.into_points() {
            surface.point(
                i32::from(column) + 1,
                i32::from(row) + i32::from(top),
                glyph,
                style,
            );
        }
        if let Some(label) = x_label {
            label_into(&mut surface, 1, base + 1, label, TextStyle::default());
        }
        if legend {
            let mut cursor = 0;
            for (index, series) in self.series.iter().enumerate() {
                let mode = series_mode(series, modes, index);
                let (marker_columns, marker_rows) = mode.resolution();
                let glyph = mode.symbol((1 << (marker_columns * marker_rows)) - 1);
                let label = format!("{glyph} {}  ", series.name);
                cursor = label_into(
                    &mut surface,
                    cursor,
                    i32::from(height - 1),
                    &label,
                    plot_style(index),
                );
            }
        }
        surface.into_text()
    }

    pub(crate) fn valid_marker_modes(&self, modes: &[Option<MarkerMode>]) -> bool {
        modes.len() <= self.series.len() && modes.iter().flatten().all(|mode| mode.valid())
    }

    fn project_line(
        &self,
        from: ChartPoint,
        to: ChartPoint,
        (width, height): (i32, i32),
    ) -> Option<[(i32, i32); 2]> {
        let projected = [from, to].map(|point| {
            [
                self.x.project_unclamped(point.x, width),
                self.y.project_unclamped(point.y, height),
            ]
        });
        let safe = i128::from(i32::MIN / 2)..=i128::from(i32::MAX / 2);
        if projected.iter().flatten().all(|value| safe.contains(value)) {
            return Some(projected.map(|[x, y]| (x as i32, height - 1 - y as i32)));
        }
        let [x_entry, x_exit] = self.x.clip_parameters(from.x, to.x)?;
        let [y_entry, y_exit] = self.y.clip_parameters(from.y, to.y)?;
        let entry = if x_entry.precedes(y_entry) {
            y_entry
        } else {
            x_entry
        };
        let exit = if x_exit.precedes(y_exit) {
            x_exit
        } else {
            y_exit
        };
        if exit.precedes(entry) {
            return None;
        }
        Some([entry, exit].map(|at| {
            (
                self.x.project_at(from.x, to.x, at, width),
                height - 1 - self.y.project_at(from.y, to.y, at, height),
            )
        }))
    }

    fn plot_series(
        &self,
        plot: &mut MarkerRaster,
        series: &ChartSeries,
        style: TextStyle,
        bar_offset: i32,
        bar_columns: i32,
        mode: MarkerMode,
    ) {
        let size @ (width, height) = plot.resolution(mode);
        let project = |point: ChartPoint| {
            (
                self.x.project(point.x, width),
                height - 1 - self.y.project(point.y, height),
            )
        };
        let mut draw_point = |x, y| plot.point(x, y, mode, style);
        match series.kind {
            SeriesKind::Scatter => {
                for &point in &series.points {
                    if self.x.contains(point.x) && self.y.contains(point.y) {
                        let (x, y) = project(point);
                        draw_point(x, y);
                    }
                }
            }
            SeriesKind::Line => {
                for points in series.points.windows(2) {
                    if let Some([from, to]) = self.project_line(points[0], points[1], size) {
                        line_points(size, from, to, &mut draw_point);
                    }
                }
                if let [point] = series.points.as_slice()
                    && self.x.contains(point.x)
                    && self.y.contains(point.y)
                {
                    let (x, y) = project(*point);
                    draw_point(x, y);
                }
            }
            SeriesKind::Bar => {
                let zero = 0i64.clamp(self.y.min, self.y.max);
                let marker_columns = mode.resolution().0;
                let group_width = width / marker_columns * bar_columns;
                for &point in &series.points {
                    if self.x.contains(point.x) {
                        let (x, y) = project(point);
                        let (_, base) = project(ChartPoint { y: zero, ..point });
                        let group_column = self.x.project(point.x, group_width) / bar_columns;
                        let column = group_column.saturating_add(bar_offset);
                        let x = column
                            .saturating_mul(marker_columns)
                            .saturating_add(x % marker_columns);
                        line_points(size, (x, base), (x, y), &mut draw_point);
                    }
                }
            }
        }
    }
}

fn series_mode(series: &ChartSeries, modes: &[Option<MarkerMode>], index: usize) -> MarkerMode {
    modes
        .get(index)
        .copied()
        .flatten()
        .unwrap_or_else(|| MarkerMode::Custom(marker(series)))
}

fn marker(series: &ChartSeries) -> char {
    series.marker.unwrap_or(match series.kind {
        SeriesKind::Line => '·',
        SeriesKind::Scatter => '●',
        SeriesKind::Bar => '█',
    })
}

pub(crate) fn plot_style(index: usize) -> TextStyle {
    let colors = [6, 5, 3, 2, 4, 1];
    TextStyle {
        foreground: Some(Color::Indexed(colors[index % colors.len()])),
        ..TextStyle::default()
    }
}

fn label_into(surface: &mut Raster, mut x: i32, y: i32, label: &str, style: TextStyle) -> i32 {
    for glyph in label.chars().take_while(|glyph| !glyph.is_control()) {
        if x >= i32::from(surface.width) {
            break;
        }
        surface.point(
            x,
            y,
            if crate::text::is_narrow_char(glyph, &crate::text::active_profile()) {
                glyph
            } else {
                '?'
            },
            style,
        );
        x += 1;
    }
    x
}
