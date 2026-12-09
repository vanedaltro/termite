//! A grid of values colored through a sequential scale, with a color bar
//! legend and a shade-glyph fallback for sessions without color (ABI 1.131).

use serde::Deserialize;
use serde_json::json;

use crate::{
    AttributedRichText, Color, GradientStop, TextStyle,
    cell_plot::{PlotContext, PlotGrid, format_plot_value, paint, printable, text_width, truncate},
    parts::PartStyle,
};

/// Shade glyphs from the bottom to the top of the scale.
pub const HEATMAP_SHADES: [char; 5] = [' ', '░', '▒', '▓', '█'];

/// How many value rows share a terminal row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeatmapCells {
    /// One value row per terminal row.
    #[default]
    Full,
    /// Two value rows per terminal row, using `▀` with the upper value as
    /// foreground and the lower value as background.
    HalfBlock,
}

/// When the heatmap paints shade glyphs instead of colored cells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeatmapShading {
    /// Shade glyphs only while the session paints without color.
    #[default]
    Auto,
    /// Always shade glyphs, colored through the scale when color is available.
    Always,
    /// Always colored cells.
    Never,
}

/// A heatmap of rows by columns of optional values.
#[derive(Debug, Clone, PartialEq)]
pub struct Heatmap {
    /// Rows of values. `None` and non-finite values are missing and leave
    /// their cells blank. Rows may have different lengths.
    pub values: Vec<Vec<Option<f64>>>,
    /// Labels before each row, top to bottom.
    pub row_labels: Vec<String>,
    /// Labels above each column, left to right.
    pub column_labels: Vec<String>,
    /// Color stops from 0 to 1. Empty uses a dark blue, teal and yellow scale.
    pub scale: Vec<GradientStop>,
    /// The values at the bottom and top of the scale. Without one the
    /// range spans the present values.
    pub range: Option<(f64, f64)>,
    /// How many value rows share a terminal row.
    pub cells: HeatmapCells,
    /// Columns per value.
    pub cell_width: u16,
    /// Print each value, centered, in full cells wide enough for it.
    pub show_values: bool,
    /// Decimal places of printed values and legend labels, up to 6.
    pub decimals: u8,
    /// Draw the color bar legend row.
    pub legend: bool,
    /// When to paint shade glyphs instead of colored cells.
    pub shading: HeatmapShading,
    /// The preferred height. Without one it fits the labels, grid and legend.
    pub rows: Option<u16>,
}

impl Eq for Heatmap {}

impl Heatmap {
    /// A heatmap of rows of `values`, two columns per value, with a legend and the default color scale.
    ///
    /// ```
    /// use termite::{Heatmap, Node};
    ///
    /// let heatmap = Heatmap::new([[Some(1.0), Some(4.0)], [None, Some(2.5)]])
    ///     .with_row_labels(["a", "b"]);
    /// assert!(heatmap.valid());
    /// let node = Node::heatmap(1, heatmap);
    /// # let _ = node;
    /// ```
    pub fn new<R: IntoIterator<Item = Option<f64>>>(values: impl IntoIterator<Item = R>) -> Self {
        Self {
            values: values
                .into_iter()
                .map(|row| row.into_iter().collect())
                .collect(),
            row_labels: Vec::new(),
            column_labels: Vec::new(),
            scale: Vec::new(),
            range: None,
            cells: HeatmapCells::Full,
            cell_width: 2,
            show_values: false,
            decimals: 0,
            legend: true,
            shading: HeatmapShading::Auto,
            rows: None,
        }
    }

    /// A calendar activity grid: seven weekday rows by as many week columns
    /// as the days need. `first_weekday` is the weekday of the first day,
    /// from 0 for Monday to 6 for Sunday; cells before it and after the
    /// last day are missing.
    pub fn calendar(first_weekday: u8, days: impl IntoIterator<Item = Option<f64>>) -> Self {
        let first = usize::from(first_weekday % 7);
        let days: Vec<_> = days.into_iter().collect();
        let weeks = (first + days.len()).div_ceil(7);
        let mut values = vec![vec![None; weeks]; 7];
        for (index, day) in days.into_iter().enumerate() {
            let slot = first + index;
            values[slot % 7][slot / 7] = day;
        }
        let mut heatmap = Self::new(values);
        heatmap.row_labels = ["Mon", "", "Wed", "", "Fri", "", ""]
            .map(String::from)
            .to_vec();
        heatmap
    }

    /// Set the row labels.
    pub fn with_row_labels<T: Into<String>>(mut self, labels: impl IntoIterator<Item = T>) -> Self {
        self.row_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Set the column labels.
    pub fn with_column_labels<T: Into<String>>(
        mut self,
        labels: impl IntoIterator<Item = T>,
    ) -> Self {
        self.column_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Set the color stops from 0 to 1.
    pub fn with_scale(mut self, scale: Vec<GradientStop>) -> Self {
        self.scale = scale;
        self
    }

    /// Set the values at the bottom and top of the scale.
    pub fn with_range(mut self, min: f64, max: f64) -> Self {
        self.range = Some((min, max));
        self
    }

    /// Set how many value rows share a terminal row.
    pub fn with_cells(mut self, cells: HeatmapCells) -> Self {
        self.cells = cells;
        self
    }

    /// Set the columns per value; at least 1.
    pub fn with_cell_width(mut self, cell_width: u16) -> Self {
        self.cell_width = cell_width;
        self
    }

    /// Print each value with `decimals` decimal places, up to 6.
    pub fn with_values_shown(mut self, decimals: u8) -> Self {
        self.show_values = true;
        self.decimals = decimals;
        self
    }

    /// Draw or hide the color bar legend.
    pub fn with_legend(mut self, legend: bool) -> Self {
        self.legend = legend;
        self
    }

    /// Set when shade glyphs replace colored cells.
    pub fn with_shading(mut self, shading: HeatmapShading) -> Self {
        self.shading = shading;
        self
    }

    /// Set the preferred height.
    pub fn with_rows(mut self, rows: u16) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Whether the heatmap is valid: a nonzero cell width, at most 6 decimals, a valid range and scale and printable labels.
    pub fn valid(&self) -> bool {
        self.cell_width > 0
            && self.decimals <= 6
            && self.rows != Some(0)
            && self.range.is_none_or(crate::chart_bars::valid_range)
            && self
                .row_labels
                .iter()
                .chain(&self.column_labels)
                .all(|label| printable(label))
            && (self.scale.is_empty()
                || (self.scale.len() >= 2
                    && self.scale[0].position == 0.0
                    && self.scale[self.scale.len() - 1].position == 1.0
                    && self
                        .scale
                        .windows(2)
                        .all(|pair| pair[0].position <= pair[1].position)
                    && self.scale.iter().all(|stop| stop.color.rgb().is_some())))
    }

    /// The number of value rows and columns.
    pub fn dimensions(&self) -> (usize, usize) {
        (
            self.values.len(),
            self.values.iter().map(Vec::len).max().unwrap_or(0),
        )
    }

    fn value(&self, row: usize, column: usize) -> Option<f64> {
        self.values
            .get(row)?
            .get(column)
            .copied()
            .flatten()
            .filter(|value| value.is_finite())
    }

    fn present(&self) -> impl Iterator<Item = f64> + '_ {
        self.values
            .iter()
            .flatten()
            .copied()
            .flatten()
            .filter(|value| value.is_finite())
    }

    /// The scale range after automatic fitting.
    pub fn value_range(&self) -> (f64, f64) {
        if let Some(range) = self.range {
            return range;
        }
        let (low, high) = self
            .present()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                (low.min(value), high.max(value))
            });
        if low > high {
            (0.0, 1.0)
        } else if low < high {
            (low, high)
        } else if low.min(0.0) < high.max(0.0) {
            (low.min(0.0), high.max(0.0))
        } else {
            (0.0, 1.0)
        }
    }

    fn header(&self) -> bool {
        self.column_labels.iter().any(|label| !label.is_empty())
    }

    fn grid_rows(&self) -> u16 {
        let rows = self.values.len();
        let rows = match self.cells {
            HeatmapCells::Full => rows,
            HeatmapCells::HalfBlock => rows.div_ceil(2),
        };
        rows.min(usize::from(u16::MAX)) as u16
    }

    fn gutter(&self, columns: u16) -> u16 {
        self.row_labels
            .iter()
            .map(|label| text_width(label))
            .max()
            .unwrap_or(0)
            .min(columns / 3)
    }

    pub(crate) fn natural_rows(&self) -> u16 {
        self.rows.unwrap_or_else(|| {
            self.grid_rows()
                .saturating_add(u16::from(self.header()))
                .saturating_add(u16::from(self.legend))
                .max(1)
        })
    }

    pub(crate) fn natural_columns(&self) -> u16 {
        let gutter = self
            .row_labels
            .iter()
            .map(|label| text_width(label))
            .max()
            .unwrap_or(0);
        let cells = (self.dimensions().1 as u64 * u64::from(self.cell_width))
            .min(u64::from(u16::MAX)) as u16;
        gutter
            .saturating_add(u16::from(gutter > 0))
            .saturating_add(cells)
    }

    fn scale_color(&self, fraction: f64) -> Color {
        if self.scale.is_empty() {
            crate::progress_bar::sample_gradient(&default_scale(), fraction)
        } else {
            crate::progress_bar::sample_gradient(&self.scale, fraction)
        }
    }

    /// Render with color into `columns` by `height` cells.
    pub fn display(&self, columns: u16, height: u16) -> AttributedRichText {
        self.display_with(columns, height, PlotContext::default())
    }

    /// Render with an explicit paint context.
    pub fn display_with(
        &self,
        columns: u16,
        height: u16,
        context: PlotContext,
    ) -> AttributedRichText {
        let height = height.min(self.natural_rows());
        let mut grid = PlotGrid::new(columns, height);
        if columns == 0 || height == 0 || !self.valid() {
            return grid.into_text();
        }
        let shading = match self.shading {
            HeatmapShading::Auto => context.no_color,
            HeatmapShading::Always => true,
            HeatmapShading::Never => false,
        };
        let colored = !context.no_color;
        let (low, high) = self.value_range();
        let fraction = |value: f64| {
            let span = high / 2.0 - low / 2.0;
            ((value / 2.0 - low / 2.0) / span).clamp(0.0, 1.0)
        };
        let level = |fraction: f64| ((fraction * 5.0).floor() as usize).min(4);
        // Rows given up from the legend, then the header, when short.
        let grid_rows = self.grid_rows();
        let mut legend = self.legend;
        let mut header = self.header();
        if height < grid_rows + u16::from(header) + u16::from(legend) {
            legend = false;
        }
        if height < grid_rows + u16::from(header) {
            header = false;
        }
        let top = u16::from(header);
        let gutter = self.gutter(columns);
        let x0 = gutter + u16::from(gutter > 0 && columns > gutter + 1);
        let width = u32::from(self.cell_width);
        let label_paint = paint(context.parts.heatmap_label, TextStyle::default());
        let missing = context.parts.heatmap_missing;

        if header {
            let mut previous = None;
            for (column, label) in self.column_labels.iter().enumerate() {
                let start = u32::from(x0) + column as u32 * width;
                if label.is_empty() || start >= u32::from(columns) {
                    continue;
                }
                if previous.is_some_and(|end| start <= end) {
                    continue;
                }
                let label = truncate(label, (u32::from(columns) - start) as u16);
                previous = Some(grid.text(start as i32, 0, label, label_paint) as u32);
            }
        }

        let (_, data_columns) = self.dimensions();
        for display_row in 0..grid_rows {
            let row = top + display_row;
            if row >= height - u16::from(legend) {
                break;
            }
            let source = match self.cells {
                HeatmapCells::Full => [Some(usize::from(display_row)), None],
                HeatmapCells::HalfBlock => {
                    let upper = usize::from(display_row) * 2;
                    [Some(upper), Some(upper + 1)]
                }
            };
            let label = source
                .iter()
                .flatten()
                .filter_map(|&index| self.row_labels.get(index))
                .find(|label| !label.is_empty());
            if let Some(label) = label {
                let label = truncate(label, gutter);
                grid.text(
                    i32::from(gutter - text_width(label)),
                    row,
                    label,
                    label_paint,
                );
            }
            for column in 0..data_columns {
                let start = u32::from(x0) + column as u32 * width;
                if start >= u32::from(columns) {
                    break;
                }
                let span = width.min(u32::from(columns) - start) as u16;
                let values = source.map(|index| index.and_then(|index| self.value(index, column)));
                let cell: Option<(char, TextStyle)> = if values.iter().all(Option::is_none) {
                    None
                } else if shading {
                    let present: Vec<f64> = values.iter().flatten().copied().collect();
                    let mean = present.iter().map(|&value| fraction(value)).sum::<f64>()
                        / present.len() as f64;
                    let style = TextStyle {
                        foreground: colored.then(|| self.scale_color(mean)),
                        ..TextStyle::default()
                    };
                    Some((HEATMAP_SHADES[level(mean)], style))
                } else {
                    let color =
                        |value: Option<f64>| value.map(|value| self.scale_color(fraction(value)));
                    match (self.cells, color(values[0]), color(values[1])) {
                        (HeatmapCells::Full, Some(color), _) => Some((
                            ' ',
                            TextStyle {
                                background: Some(color),
                                ..TextStyle::default()
                            },
                        )),
                        (_, Some(upper), lower) => Some((
                            '▀',
                            TextStyle {
                                foreground: Some(upper),
                                background: lower,
                                ..TextStyle::default()
                            },
                        )),
                        (_, None, Some(lower)) => Some((
                            '▄',
                            TextStyle {
                                foreground: Some(lower),
                                ..TextStyle::default()
                            },
                        )),
                        _ => None,
                    }
                };
                match cell {
                    Some((glyph, style)) => {
                        for offset in 0..span {
                            grid.glyph(
                                x0 + (start - u32::from(x0)) as u16 + offset,
                                row,
                                glyph,
                                PartStyle::from(style),
                            );
                        }
                        if self.show_values
                            && self.cells == HeatmapCells::Full
                            && let Some(value) = values[0]
                        {
                            let text = format!("{value:.*}", usize::from(self.decimals));
                            let text_cells = text_width(&text);
                            if text_cells <= span {
                                let text_style = if shading {
                                    TextStyle::default()
                                } else {
                                    TextStyle {
                                        foreground: style.background.map(contrast),
                                        ..style
                                    }
                                };
                                let offset = (span - text_cells) / 2;
                                grid.text(
                                    (start + u32::from(offset)) as i32,
                                    row,
                                    &text,
                                    PartStyle::from(text_style),
                                );
                            }
                        }
                    }
                    None => {
                        if let Some(part) = missing {
                            for offset in 0..span {
                                grid.glyph(start as u16 + offset, row, ' ', part);
                            }
                        }
                    }
                }
            }
        }

        if legend {
            let row = height - 1;
            let legend_paint = paint(context.parts.heatmap_legend, TextStyle::default());
            let format = |value: f64| {
                if self.decimals == 0 {
                    format_plot_value(value)
                } else {
                    format!("{value:.*}", usize::from(self.decimals))
                }
            };
            let (min, max) = (format(low), format(high));
            let labels = text_width(&min) + text_width(&max) + 2;
            let start = if columns > x0 + labels + 1 { x0 } else { 0 };
            let bar = (columns - start).saturating_sub(labels).min(16);
            let mut column = grid.text(i32::from(start), row, &min, legend_paint) + 1;
            for index in 0..bar {
                let position = if bar > 1 {
                    f64::from(index) / f64::from(bar - 1)
                } else {
                    1.0
                };
                let color = self.scale_color(position);
                let (glyph, style) = if shading {
                    (
                        HEATMAP_SHADES[level(position)],
                        TextStyle {
                            foreground: colored.then_some(color),
                            ..TextStyle::default()
                        },
                    )
                } else {
                    (
                        ' ',
                        TextStyle {
                            background: Some(color),
                            ..TextStyle::default()
                        },
                    )
                };
                if (0..i32::from(columns)).contains(&column) {
                    grid.glyph(column as u16, row, glyph, PartStyle::from(style));
                }
                column += 1;
            }
            grid.text(column + i32::from(bar > 0), row, &max, legend_paint);
        }
        grid.into_text()
    }

    pub(crate) fn state(&self, no_color: bool) -> serde_json::Value {
        let (rows, columns) = self.dimensions();
        let (low, high) = self.value_range();
        let shading = match self.shading {
            HeatmapShading::Auto => no_color,
            HeatmapShading::Always => true,
            HeatmapShading::Never => false,
        };
        json!({
            "kind": "heatmap",
            "rows": rows,
            "columns": columns,
            "range": [low, high],
            "cells": match self.cells {
                HeatmapCells::Full => "full",
                HeatmapCells::HalfBlock => "half_block",
            },
            "shading": shading,
        })
    }
}

/// The default sequential scale: dark blue, teal and yellow.
fn default_scale() -> [GradientStop; 3] {
    [
        GradientStop::new(0.0, Color::Rgb(0x44, 0x01, 0x54)),
        GradientStop::new(0.5, Color::Rgb(0x21, 0x91, 0x8c)),
        GradientStop::new(1.0, Color::Rgb(0xfd, 0xe7, 0x25)),
    ]
}

/// Black or white, whichever reads better on `background`.
fn contrast(background: Color) -> Color {
    let [red, green, blue] = background.rgb().unwrap_or([0, 0, 0]);
    let luminance = 299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue);
    if luminance >= 128_000 {
        Color::Rgb(0, 0, 0)
    } else {
        Color::Rgb(255, 255, 255)
    }
}
