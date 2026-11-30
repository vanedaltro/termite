//! Clipped, multi-series terminal charts.

use serde::Deserialize;
use unicode_width::UnicodeWidthChar;

use crate::{
    Color, MarkerMode, RichText, TextStyle,
    raster::{MarkerRaster, Raster, line_points},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartRange {
    pub min: i64,
    pub max: i64,
}

impl ChartRange {
    fn contains(self, value: i64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    fn project(self, value: i64, cells: i32) -> i32 {
        let delta = i128::from(value) - i128::from(self.min);
        let range = i128::from(self.max) - i128::from(self.min);
        let limit = i128::from(cells.saturating_sub(1));
        let scaled = delta * limit / range;
        let scaled = if value < self.min {
            scaled.min(-1)
        } else if value > self.max {
            scaled.max(limit + 1)
        } else {
            scaled
        };
        scaled.clamp(i128::from(i32::MIN / 2), i128::from(i32::MAX / 2)) as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartPoint {
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeriesKind {
    Line,
    Scatter,
    Bar,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartSeries {
    pub name: String,
    pub kind: SeriesKind,
    pub points: Vec<ChartPoint>,
    pub marker: Option<char>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    pub x: ChartRange,
    pub y: ChartRange,
    pub rows: u16,
    #[serde(default)]
    pub legend: bool,
    pub x_label: Option<String>,
    pub y_label: Option<String>,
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
                .all(|s| s.marker.is_none_or(|glyph| glyph.width() == Some(1)))
    }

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
                    line_points(
                        size,
                        project(points[0]),
                        project(points[1]),
                        &mut draw_point,
                    );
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

fn plot_style(index: usize) -> TextStyle {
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
            if glyph.width() == Some(1) { glyph } else { '?' },
            style,
        );
        x += 1;
    }
    x
}
