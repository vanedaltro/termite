//! Box-and-whisker datasets for [`ChartPresentation`].
//!
//! A box summarizes a distribution by its minimum, first quartile, median,
//! third quartile and maximum, with outliers as separate markers. Boxes are
//! either supplied as precomputed [`BoxStats`] or computed from raw samples:
//! quartiles use linear interpolation between closest ranks (the default of R
//! and NumPy), and the whiskers follow Tukey's rule, reaching the most extreme
//! samples within 1.5 interquartile ranges of the box. Samples beyond those
//! fences are outliers.
//!
//! A vertical box sits at its position on the X axis and takes its values from
//! the Y axis. A horizontal box sits at its position on the Y axis and takes
//! its values from the X axis. Boxes are three cells across when each box has
//! at least four cells of the category axis, up to seven columns wide, and
//! one cell across otherwise.

use std::collections::BTreeSet;

use serde::Deserialize;

use super::{
    ChartDataset, ChartDatasetKind, ChartPresentation, Grid, Layout,
    candlestick::{cell, column_of, row_of},
    printable, text_width,
};
use crate::{
    AttributedRichText, RichText,
    parts::{Part, PartStyle, WidgetParts},
};

/// The five-number summary of one box, with its outliers.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStats {
    /// The lower whisker end.
    pub min: f64,
    /// The first quartile: the box's lower edge.
    pub q1: f64,
    /// The median line.
    pub median: f64,
    /// The third quartile: the box's upper edge.
    pub q3: f64,
    /// The upper whisker end.
    pub max: f64,
    /// Values drawn as separate points beyond the whiskers.
    pub outliers: Vec<f64>,
}

impl Eq for BoxStats {}

impl BoxStats {
    /// A summary with no outliers.
    pub fn new(min: f64, q1: f64, median: f64, q3: f64, max: f64) -> Self {
        Self {
            min,
            q1,
            median,
            q3,
            max,
            outliers: Vec::new(),
        }
    }

    /// Set the outliers.
    pub fn with_outliers(mut self, outliers: impl IntoIterator<Item = f64>) -> Self {
        self.outliers = outliers.into_iter().collect();
        self
    }

    /// Summarize raw samples. Quartiles interpolate linearly between closest
    /// ranks, the whiskers reach the most extreme samples within 1.5
    /// interquartile ranges of the box, and samples beyond them are outliers
    /// in ascending order. Returns `None` for no samples or a non-finite one.
    pub fn from_samples(samples: &[f64]) -> Option<Self> {
        if samples.is_empty() || samples.iter().any(|sample| !sample.is_finite()) {
            return None;
        }
        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);
        let quantile = |p: f64| {
            let rank = (sorted.len() - 1) as f64 * p;
            let low = rank.floor() as usize;
            let high = (low + 1).min(sorted.len() - 1);
            let fraction = rank - low as f64;
            // Weighted endpoints stay finite where a difference could overflow.
            sorted[low] * (1.0 - fraction) + sorted[high] * fraction
        };
        let (q1, median, q3) = (quantile(0.25), quantile(0.5), quantile(0.75));
        let reach = (q3 - q1) * 1.5;
        let (lower, upper) = (q1 - reach, q3 + reach);
        let inside = || sorted.iter().copied().filter(|&v| v >= lower && v <= upper);
        let min = inside().fold(q1, f64::min);
        let max = inside().fold(q3, f64::max);
        let outliers = sorted
            .iter()
            .copied()
            .filter(|&v| v < lower || v > upper)
            .collect();
        Some(Self {
            min,
            q1,
            median,
            q3,
            max,
            outliers,
        })
    }

    fn valid(&self) -> bool {
        let ordered = [self.min, self.q1, self.median, self.q3, self.max];
        ordered.iter().all(|value| value.is_finite())
            && ordered.windows(2).all(|pair| pair[0] <= pair[1])
            && self.outliers.iter().all(|value| value.is_finite())
    }
}

/// Precomputed statistics or raw samples for a box.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartBoxData {
    /// A precomputed summary.
    Stats(BoxStats),
    /// Summarized with [`BoxStats::from_samples`] when drawn.
    Samples(Vec<f64>),
}

impl Eq for ChartBoxData {}

/// One box of a [`ChartDatasetKind::BoxPlot`] dataset.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBox {
    /// The box center on the category axis.
    pub position: f64,
    /// A category label drawn beside the category axis when it has no ticks.
    pub label: Option<String>,
    /// The box's statistics or samples.
    pub data: ChartBoxData,
}

impl Eq for ChartBox {}

impl ChartBox {
    /// A box at `position` from a precomputed summary.
    pub fn new(position: f64, stats: BoxStats) -> Self {
        Self {
            position,
            label: None,
            data: ChartBoxData::Stats(stats),
        }
    }

    /// A box at `position` summarized from raw samples when drawn.
    pub fn from_samples(position: f64, samples: impl IntoIterator<Item = f64>) -> Self {
        Self {
            position,
            label: None,
            data: ChartBoxData::Samples(samples.into_iter().collect()),
        }
    }

    /// Set the category label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The drawn statistics, computing them from samples when needed.
    pub fn stats(&self) -> Option<BoxStats> {
        match &self.data {
            ChartBoxData::Stats(stats) => stats.valid().then(|| stats.clone()),
            ChartBoxData::Samples(samples) => BoxStats::from_samples(samples),
        }
    }

    pub(crate) fn valid(&self) -> bool {
        self.position.is_finite()
            && self
                .label
                .as_deref()
                .is_none_or(|label| !label.chars().any(char::is_control))
            && self.stats().is_some()
    }
}

/// Which axis carries a box plot's values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartOrientation {
    /// Boxes stand on X positions and take values from the Y axis.
    #[default]
    Vertical,
    /// Boxes lie on Y positions and take values from the X axis.
    Horizontal,
}

impl ChartDataset {
    /// A box plot dataset with vertical boxes.
    pub fn box_plot(boxes: impl IntoIterator<Item = ChartBox>) -> Self {
        let mut dataset = Self::new(ChartDatasetKind::BoxPlot, []);
        dataset.boxes = boxes.into_iter().collect();
        dataset
    }

    /// Set the value axis direction of a box plot.
    pub fn with_orientation(mut self, orientation: ChartOrientation) -> Self {
        self.orientation = orientation;
        self
    }
}

/// Whether box category labels take the place of ticks on that category axis.
pub(super) fn has_category_labels(
    chart: &ChartPresentation,
    orientation: ChartOrientation,
) -> bool {
    let axis = match orientation {
        ChartOrientation::Vertical => &chart.x,
        ChartOrientation::Horizontal => &chart.y,
    };
    !axis.has_ticks() && labelled(chart, orientation).next().is_some()
}

fn labelled(
    chart: &ChartPresentation,
    orientation: ChartOrientation,
) -> impl Iterator<Item = (&ChartBox, AttributedRichText)> {
    chart
        .datasets
        .iter()
        .filter(move |dataset| {
            dataset.kind == ChartDatasetKind::BoxPlot && dataset.orientation == orientation
        })
        .flat_map(|dataset| &dataset.boxes)
        .filter_map(|entry| {
            let label = entry.label.as_deref()?;
            Some((entry, AttributedRichText::from(RichText::plain(label))))
        })
        .filter(|(_, label)| printable(label))
}

/// The gutter width that horizontal category labels need.
pub(super) fn category_label_width(chart: &ChartPresentation) -> u16 {
    if !has_category_labels(chart, ChartOrientation::Horizontal) {
        return 0;
    }
    labelled(chart, ChartOrientation::Horizontal)
        .map(|(_, label)| text_width(&label))
        .max()
        .unwrap_or(0)
}

/// Draw category labels under vertical boxes or in the gutter beside
/// horizontal ones. A label that would overlap an earlier one is skipped.
pub(super) fn draw_category_labels(chart: &ChartPresentation, grid: &mut Grid, layout: &Layout) {
    if layout.width == 0 || layout.height == 0 {
        return;
    }
    if has_category_labels(chart, ChartOrientation::Vertical)
        && let Some(row) = layout.x_labels
    {
        let mut used: Vec<(i32, i32)> = Vec::new();
        for (entry, label) in labelled(chart, ChartOrientation::Vertical) {
            let width = i32::from(text_width(&label));
            if !chart.x.contains(entry.position) || width == 0 || width > i32::from(grid.width) {
                continue;
            }
            let center = i32::from(layout.x0)
                + i32::from(cell(
                    column_of(&chart.x, entry.position, layout.width),
                    layout.width,
                ));
            let start = (center - (width - 1) / 2).clamp(0, i32::from(grid.width) - width);
            let end = start + width;
            if used.iter().any(|&(from, to)| start < to && from < end) {
                continue;
            }
            used.push((start, end));
            grid.text(start, row, &label, chart.x.style, None);
        }
    }
    if has_category_labels(chart, ChartOrientation::Horizontal) && layout.gutter > 0 {
        let mut used = BTreeSet::new();
        for (entry, label) in labelled(chart, ChartOrientation::Horizontal) {
            let width = text_width(&label);
            if !chart.y.contains(entry.position) || width == 0 || width > layout.gutter {
                continue;
            }
            let row = cell(
                row_of(&chart.y, entry.position, layout.height),
                layout.height,
            );
            if used.insert(row) {
                grid.text(
                    i32::from(layout.gutter - width),
                    row,
                    &label,
                    chart.y.style,
                    None,
                );
            }
        }
    }
}

/// The odd box thickness for `boxes` sharing `cells` of the category axis.
fn thickness(cells: u16, boxes: usize, widest: u16) -> u16 {
    let slot = usize::from(cells) / boxes.max(1);
    let slot = u16::try_from(slot).unwrap_or(u16::MAX).saturating_sub(1);
    let odd = if slot % 2 == 0 {
        slot.saturating_sub(1)
    } else {
        slot
    };
    odd.clamp(1, widest)
}

/// Clamp a projected value to one cell beyond the plot so loops stay short.
fn bounded(position: f64, cells: u16) -> i32 {
    position.round().clamp(-1.0, f64::from(cells)) as i32
}

struct Painter<'a> {
    grid: &'a mut Grid,
    x0: u16,
    width: u16,
    height: u16,
}

impl Painter<'_> {
    fn put(&mut self, column: i32, row: i32, glyph: &str, paint: PartStyle) {
        if (0..i32::from(self.width)).contains(&column)
            && (0..i32::from(self.height)).contains(&row)
        {
            self.grid.put(
                i32::from(self.x0) + column,
                row as u16,
                glyph,
                1,
                paint.style,
                paint.attributes,
            );
        }
    }
}

pub(super) fn draw(
    chart: &ChartPresentation,
    dataset: &ChartDataset,
    index: usize,
    grid: &mut Grid,
    layout: &Layout,
    parts: Option<&WidgetParts>,
) {
    let part = |part: Part| parts.and_then(|parts| parts.get(part));
    let base = PartStyle::layer(
        part(Part::BoxPlot),
        super::dataset_style(dataset, index).into(),
    );
    let mut emphasized = base;
    emphasized.style.bold = emphasized.style.bold.or(Some(true));
    let median = PartStyle::layer(part(Part::BoxMedian), emphasized);
    let outlier = PartStyle::layer(part(Part::BoxOutlier), base);
    let paints = Paints {
        base,
        median,
        outlier,
    };
    let (width, height) = (layout.width, layout.height);
    let mut painter = Painter {
        grid,
        x0: layout.x0,
        width,
        height,
    };
    let count = dataset.boxes.len();
    match dataset.orientation {
        ChartOrientation::Vertical => {
            let thick = thickness(width, count, 7);
            for entry in &dataset.boxes {
                let Some(stats) = entry.stats().filter(|_| chart.x.contains(entry.position)) else {
                    continue;
                };
                let center = i32::from(cell(column_of(&chart.x, entry.position, width), width));
                let rows = |value| bounded(row_of(&chart.y, value, height), height);
                vertical(&mut painter, center, thick, &stats, rows, &paints);
            }
        }
        ChartOrientation::Horizontal => {
            let thick = thickness(height, count, 3);
            for entry in &dataset.boxes {
                let Some(stats) = entry.stats().filter(|_| chart.y.contains(entry.position)) else {
                    continue;
                };
                let center = i32::from(cell(row_of(&chart.y, entry.position, height), height));
                let columns = |value| bounded(column_of(&chart.x, value, width), width);
                horizontal(&mut painter, center, thick, &stats, columns, &paints);
            }
        }
    }
}

struct Paints {
    base: PartStyle,
    median: PartStyle,
    outlier: PartStyle,
}

/// Draw a vertical box. Screen rows grow downwards, so the maximum has the
/// smallest row.
fn vertical(
    painter: &mut Painter<'_>,
    center: i32,
    thick: u16,
    stats: &BoxStats,
    row: impl Fn(f64) -> i32,
    paints: &Paints,
) {
    let [top, upper, middle, lower, bottom] =
        [stats.max, stats.q3, stats.median, stats.q1, stats.min].map(&row);
    let Paints {
        base,
        median,
        outlier,
    } = *paints;
    for whisker in (top + 1..upper).chain(lower + 1..bottom) {
        painter.put(center, whisker, "│", base);
    }
    let half = i32::from(thick / 2);
    let arms = half / 2;
    if top < upper {
        painter.put(center, top, "┬", base);
        for arm in 1..=arms {
            painter.put(center - arm, top, "─", base);
            painter.put(center + arm, top, "─", base);
        }
    }
    if bottom > lower {
        painter.put(center, bottom, "┴", base);
        for arm in 1..=arms {
            painter.put(center - arm, bottom, "─", base);
            painter.put(center + arm, bottom, "─", base);
        }
    }
    if half == 0 {
        for body in upper..=lower {
            painter.put(center, body, "█", base);
        }
        painter.put(center, middle, "━", median);
    } else {
        let (left, right) = (center - half, center + half);
        for column in left..=right {
            painter.put(column, upper, "─", base);
            painter.put(column, lower, "─", base);
        }
        for side in upper + 1..lower {
            painter.put(left, side, "│", base);
            painter.put(right, side, "│", base);
        }
        painter.put(left, upper, "┌", base);
        painter.put(right, upper, "┐", base);
        painter.put(left, lower, "└", base);
        painter.put(right, lower, "┘", base);
        if top < upper {
            painter.put(center, upper, "┴", base);
        }
        if bottom > lower {
            painter.put(center, lower, "┬", base);
        }
        for column in left + 1..right {
            painter.put(column, middle, "═", median);
        }
        painter.put(left, middle, "╞", median);
        painter.put(right, middle, "╡", median);
    }
    for &value in &stats.outliers {
        painter.put(center, row(value), "○", outlier);
    }
}

/// Draw a horizontal box. Columns grow to the right with the values.
fn horizontal(
    painter: &mut Painter<'_>,
    center: i32,
    thick: u16,
    stats: &BoxStats,
    column: impl Fn(f64) -> i32,
    paints: &Paints,
) {
    let [low, lower, middle, upper, high] =
        [stats.min, stats.q1, stats.median, stats.q3, stats.max].map(&column);
    let Paints {
        base,
        median,
        outlier,
    } = *paints;
    for whisker in (low + 1..lower).chain(upper + 1..high) {
        painter.put(whisker, center, "─", base);
    }
    if low < lower {
        painter.put(low, center, "├", base);
    }
    if high > upper {
        painter.put(high, center, "┤", base);
    }
    if thick < 3 {
        for body in lower..=upper {
            painter.put(body, center, "█", base);
        }
        painter.put(middle, center, "┃", median);
    } else {
        let (above, below) = (center - 1, center + 1);
        for edge in lower..=upper {
            painter.put(edge, above, "─", base);
            painter.put(edge, below, "─", base);
        }
        painter.put(lower, above, "┌", base);
        painter.put(lower, below, "└", base);
        painter.put(upper, above, "┐", base);
        painter.put(upper, below, "┘", base);
        painter.put(lower, center, if low < lower { "┤" } else { "│" }, base);
        painter.put(upper, center, if high > upper { "├" } else { "│" }, base);
        painter.put(middle, above, "╥", median);
        painter.put(middle, center, "║", median);
        painter.put(middle, below, "╨", median);
    }
    for &value in &stats.outliers {
        painter.put(column(value), center, "○", outlier);
    }
}

/// The `widget_state` reply of a chart presentation: each dataset's kind
/// and size, candle directions, and the statistics each box draws.
/// The `widget_state` fields of one dataset: its `kind`, candle direction
/// counts for a candlestick, the drawn statistics for a box plot and the
/// `points` count for the other kinds.
pub(crate) fn dataset_state(dataset: &super::ChartDataset) -> serde_json::Value {
    use super::CandleDirection;
    use serde_json::json;
    match dataset.kind {
        ChartDatasetKind::Candlestick => {
            let count = |direction| {
                dataset
                    .candles
                    .iter()
                    .filter(|candle| candle.direction() == direction)
                    .count()
            };
            json!({
                "kind": "candlestick",
                "candles": dataset.candles.len(),
                "rising": count(CandleDirection::Rising),
                "falling": count(CandleDirection::Falling),
                "doji": count(CandleDirection::Doji),
            })
        }
        ChartDatasetKind::BoxPlot => json!({
            "kind": "box_plot",
            "orientation": match dataset.orientation {
                ChartOrientation::Vertical => "vertical",
                ChartOrientation::Horizontal => "horizontal",
            },
            "boxes": dataset.boxes.iter().map(|entry| {
                let stats = entry.stats();
                json!({
                    "position": entry.position,
                    "label": entry.label,
                    "min": stats.as_ref().map(|s| s.min),
                    "q1": stats.as_ref().map(|s| s.q1),
                    "median": stats.as_ref().map(|s| s.median),
                    "q3": stats.as_ref().map(|s| s.q3),
                    "max": stats.as_ref().map(|s| s.max),
                    "outliers": stats.map(|s| s.outliers).unwrap_or_default(),
                })
            }).collect::<Vec<_>>(),
        }),
        kind => json!({"kind": kind_name(kind), "points": dataset.points.len()}),
    }
}

fn kind_name(kind: ChartDatasetKind) -> &'static str {
    match kind {
        ChartDatasetKind::Line => "line",
        ChartDatasetKind::Scatter => "scatter",
        ChartDatasetKind::Bar => "bar",
        ChartDatasetKind::Area => "area",
        ChartDatasetKind::Candlestick => "candlestick",
        ChartDatasetKind::BoxPlot => "box_plot",
    }
}
