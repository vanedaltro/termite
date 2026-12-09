//! Categorical bar charts (grouped, stacked and 100% stacked, vertical or
//! horizontal) and histograms (ABI 1.131).
//!
//! Bars are drawn cell by cell. A solid bar ends in an eighth block, so a
//! bar resolves eight steps per cell along its value axis. A stacked
//! boundary inside one cell paints the lower series as the glyph's
//! foreground and the next series as its background. Without color each
//! series takes its own fill pattern, so series stay distinguishable.

use serde::Deserialize;
use serde_json::json;

use crate::{
    AttributedRichText, TextStyle,
    cell_plot::{PlotContext, PlotGrid, format_plot_value, paint, printable, text_width, truncate},
    parts::PartStyle,
};

/// How several series share a category.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarLayout {
    /// Series side by side within each category.
    #[default]
    Grouped,
    /// Series stacked in one bar. Positive values stack up from zero and
    /// negative values stack down from zero, each in series order.
    Stacked,
    /// Stacked, with each category scaled so its absolute values sum to 100.
    Percent,
}

impl BarLayout {
    fn name(self) -> &'static str {
        match self {
            Self::Grouped => "grouped",
            Self::Stacked => "stacked",
            Self::Percent => "percent",
        }
    }
}

/// The direction bars grow in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarOrientation {
    /// Categories along the bottom, values upward.
    #[default]
    Vertical,
    /// Categories down the left, values to the right.
    Horizontal,
}

impl BarOrientation {
    fn name(self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Horizontal => "horizontal",
        }
    }
}

/// One series of a [`BarChart`], with a value for each category.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSeries {
    /// Named series appear in the legend.
    pub name: Option<String>,
    /// One finite value per category. Missing trailing values are zero.
    pub values: Vec<f64>,
    /// Replaces the palette color when present.
    pub style: Option<TextStyle>,
    /// A single-width fill glyph. Without one, bars are solid (`█`) with
    /// eighth-block ends, or use a pattern by series index without color.
    pub fill: Option<char>,
}

impl Eq for BarSeries {}

impl BarSeries {
    /// A series of `values`, one per category, unnamed and with the palette's color.
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: None,
            values: values.into_iter().collect(),
            style: None,
            fill: None,
        }
    }

    /// Name the series in the legend.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Replace the palette color.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Set a single-width fill glyph.
    pub fn with_fill(mut self, fill: char) -> Self {
        self.fill = Some(fill);
        self
    }

    fn valid(&self) -> bool {
        self.values.iter().all(|value| value.is_finite())
            && self.name.as_deref().is_none_or(printable)
            && self.fill.is_none_or(valid_glyph)
    }
}

/// Fill patterns by series index when the session paints without color.
const PATTERNS: [char; 4] = ['█', '░', '▓', '▒'];
/// Lower and left blocks by eighths, from one to eight.
const LOWER: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const LEFT: [char; 8] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

/// A categorical bar chart.
#[derive(Debug, Clone, PartialEq)]
pub struct BarChart {
    /// The height in rows.
    pub rows: u16,
    /// Category labels in order. The chart has as many categories as the
    /// longer of this list and the longest series.
    pub categories: Vec<String>,
    /// The series, drawn side by side or stacked per category.
    pub series: Vec<BarSeries>,
    /// How series share each category.
    pub layout: BarLayout,
    /// Whether bars grow up or to the right.
    pub orientation: BarOrientation,
    /// The value axis range. Without one it spans zero and every bar end.
    pub range: Option<(f64, f64)>,
    /// Cells across each bar. Without one, bars share the plot evenly.
    pub bar_width: Option<u16>,
    /// Cells between the bars of one group.
    pub bar_gap: u16,
    /// Cells between categories.
    pub group_gap: u16,
    /// Draw the value axis rule and its minimum, maximum and zero labels.
    pub axis: bool,
    /// Draw a legend row for named series.
    pub legend: bool,
}

impl Eq for BarChart {}

impl BarChart {
    /// A grouped, vertical chart `rows` tall with an axis and a legend.
    ///
    /// ```
    /// use termite::{BarChart, BarSeries, Node, Session, Size, Theme};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let chart = BarChart::new(6)
    ///     .with_categories(["Mon", "Tue", "Wed"])
    ///     .with_series(BarSeries::new([3.0, 5.0, 2.0]).with_name("Visits"));
    /// assert!(chart.valid());
    /// let mut session = Session::headless(Size::new(30, 8), Theme::default())?;
    /// session.submit(Node::bar_chart(1, chart))?;
    /// session.draw()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(rows: u16) -> Self {
        Self {
            rows,
            categories: Vec::new(),
            series: Vec::new(),
            layout: BarLayout::Grouped,
            orientation: BarOrientation::Vertical,
            range: None,
            bar_width: None,
            bar_gap: 0,
            group_gap: 1,
            axis: true,
            legend: true,
        }
    }

    /// Set the category labels.
    pub fn with_categories<T: Into<String>>(
        mut self,
        categories: impl IntoIterator<Item = T>,
    ) -> Self {
        self.categories = categories.into_iter().map(Into::into).collect();
        self
    }

    /// Add a series.
    pub fn with_series(mut self, series: BarSeries) -> Self {
        self.series.push(series);
        self
    }

    /// Set how series share each category.
    pub fn with_layout(mut self, layout: BarLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Draw vertical or horizontal bars.
    pub fn with_orientation(mut self, orientation: BarOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Set the value axis range.
    pub fn with_range(mut self, min: f64, max: f64) -> Self {
        self.range = Some((min, max));
        self
    }

    /// Set the cells across each bar.
    pub fn with_bar_width(mut self, cells: u16) -> Self {
        self.bar_width = Some(cells);
        self
    }

    /// Set the cells between the bars of one group.
    pub fn with_bar_gap(mut self, cells: u16) -> Self {
        self.bar_gap = cells;
        self
    }

    /// Set the cells between categories.
    pub fn with_group_gap(mut self, cells: u16) -> Self {
        self.group_gap = cells;
        self
    }

    /// Draw or hide the value axis.
    pub fn with_axis(mut self, axis: bool) -> Self {
        self.axis = axis;
        self
    }

    /// Draw or hide the legend row.
    pub fn with_legend(mut self, legend: bool) -> Self {
        self.legend = legend;
        self
    }

    /// Whether the chart is valid: rows, a valid range, nonzero bar width, printable labels and finite values.
    pub fn valid(&self) -> bool {
        self.rows > 0
            && self.range.is_none_or(valid_range)
            && self.bar_width != Some(0)
            && self.categories.iter().all(|label| printable(label))
            && self.series.iter().all(BarSeries::valid)
    }

    /// The number of categories.
    pub fn category_count(&self) -> usize {
        self.series
            .iter()
            .map(|series| series.values.len())
            .max()
            .unwrap_or(0)
            .max(self.categories.len())
    }

    /// The value axis range after automatic scaling.
    pub fn value_range(&self) -> (f64, f64) {
        if let Some(range) = self.range {
            return range;
        }
        let bars = self.bars();
        if self.layout == BarLayout::Percent {
            let any = |test: fn(f64) -> bool| {
                bars.iter()
                    .flatten()
                    .flatten()
                    .any(|segment| test(segment.to))
            };
            let low = if any(|value| value < 0.0) {
                -100.0
            } else {
                0.0
            };
            let high = if any(|value| value > 0.0) || low == 0.0 {
                100.0
            } else {
                0.0
            };
            return (low, high);
        }
        let (mut low, mut high) = (0.0f64, 0.0f64);
        for segment in bars.iter().flatten().flatten() {
            low = low.min(segment.to);
            high = high.max(segment.to);
        }
        if low == high {
            high = low + 1.0;
        }
        (low, high)
    }

    /// The bars of each category with their segments in value space.
    fn bars(&self) -> Vec<Vec<Vec<Segment>>> {
        let value = |series: &BarSeries, category: usize| {
            series.values.get(category).copied().unwrap_or(0.0)
        };
        (0..self.category_count())
            .map(|category| match self.layout {
                BarLayout::Grouped => self
                    .series
                    .iter()
                    .enumerate()
                    .map(|(index, series)| {
                        vec![Segment {
                            series: index,
                            from: 0.0,
                            to: value(series, category),
                        }]
                    })
                    .collect(),
                BarLayout::Stacked | BarLayout::Percent => {
                    let total: f64 = self
                        .series
                        .iter()
                        .map(|series| value(series, category).abs())
                        .sum();
                    let scale = match self.layout {
                        BarLayout::Percent if total > 0.0 && total.is_finite() => 100.0 / total,
                        BarLayout::Percent => 0.0,
                        _ => 1.0,
                    };
                    let (mut up, mut down) = (0.0f64, 0.0f64);
                    let mut segments = Vec::new();
                    for (index, series) in self.series.iter().enumerate() {
                        let value = value(series, category) * scale;
                        let cumulative = if value >= 0.0 { &mut up } else { &mut down };
                        let from = *cumulative;
                        *cumulative += value;
                        segments.push(Segment {
                            series: index,
                            from,
                            to: *cumulative,
                        });
                    }
                    vec![segments]
                }
            })
            .collect()
    }

    /// Render with color into `columns` by `height` cells, limited to `rows`.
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
        self.render(columns, height, context, None)
    }

    pub(crate) fn render(
        &self,
        columns: u16,
        height: u16,
        context: PlotContext,
        edges: Option<(String, String)>,
    ) -> AttributedRichText {
        let height = height.min(self.rows);
        let mut grid = PlotGrid::new(columns, height);
        if columns == 0 || height == 0 || !self.valid() {
            return grid.into_text();
        }
        let range = self.value_range();
        let scale = Scale::new(range);
        let named = self.legend && self.series.iter().any(|series| series.name.is_some());
        let labelled = edges.is_some() || self.categories.iter().any(|label| !label.is_empty());
        let fills: Vec<Fill> = self
            .series
            .iter()
            .enumerate()
            .map(|(index, series)| Fill::new(series, index, context))
            .collect();
        let axis_paint = paint(context.parts.bar_axis, TextStyle::default());
        let label_paint = paint(context.parts.bar_label, TextStyle::default());
        let ticks = value_ticks(range);
        let vertical = self.orientation == BarOrientation::Vertical;
        // Rows below the plot, given up from the legend upward when short.
        let legend_row = named && height >= 4;
        let (rule, labels) = if vertical {
            (self.axis && height >= 2, labelled && height >= 3)
        } else {
            (self.axis && height >= 2, self.axis && height >= 3)
        };
        let plot_height = height - u16::from(rule) - u16::from(labels) - u16::from(legend_row);
        // The left gutter holds value labels (vertical) or category labels (horizontal).
        let gutter_labels: Vec<u16> = if vertical {
            if self.axis {
                ticks.iter().map(|(_, text)| text_width(text)).collect()
            } else {
                Vec::new()
            }
        } else if let Some((first, last)) = &edges {
            vec![text_width(first), text_width(last)]
        } else {
            self.categories
                .iter()
                .map(|label| text_width(label))
                .collect()
        };
        let gutter = gutter_labels
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .min(columns / 3);
        let separator = if vertical {
            self.axis
        } else {
            self.axis || gutter > 0
        };
        let x0 = gutter + u16::from(separator && columns > gutter + 1);
        let plot_width = columns - x0;
        if plot_width == 0 || plot_height == 0 {
            return grid.into_text();
        }
        let (along, across) = if vertical {
            (plot_height, plot_width)
        } else {
            (plot_width, plot_height)
        };
        let units = i64::from(along) * 8;
        // Snap the zero baseline to a cell edge so both directions start cleanly.
        let baseline = (scale.units(0.0, units) + 4) / 8 * 8;
        let project = |value: f64| {
            if value == 0.0 {
                baseline
            } else {
                scale.units(value, units)
            }
        };
        let bars = self.bars();
        let geometry = Geometry::new(self, bars.len(), across);
        let first_bar_cell = (baseline / 8).min(i64::from(along) - 1);

        // Value axis rule and labels.
        if self.axis && separator && x0 > 0 {
            let rule_column = x0 - 1;
            for row in 0..plot_height {
                grid.glyph(rule_column, row, '│', axis_paint);
            }
            if rule {
                grid.glyph(rule_column, plot_height, '└', axis_paint);
            }
        }
        if rule {
            for column in x0..columns {
                grid.glyph(column, plot_height, '─', axis_paint);
            }
        }
        let tick_cell = |value: f64| -> i64 {
            if value == range.1 {
                i64::from(along) - 1
            } else if value == range.0 {
                0
            } else {
                first_bar_cell
            }
        };
        if self.axis && vertical {
            let mut used = Vec::new();
            for (value, text) in &ticks {
                let row = i64::from(plot_height) - 1 - tick_cell(*value);
                let width = text_width(text);
                if used.contains(&row)
                    || width > gutter
                    || !(0..i64::from(plot_height)).contains(&row)
                {
                    continue;
                }
                used.push(row);
                let row = row as u16;
                grid.text(i32::from(gutter - width), row, text, axis_paint);
                if x0 > 0 && separator {
                    grid.glyph(x0 - 1, row, '┤', axis_paint);
                }
            }
        } else if self.axis && labels {
            let row = plot_height + u16::from(rule);
            let mut placed: Vec<(i32, i32)> = Vec::new();
            for (value, text) in &ticks {
                let width = i32::from(text_width(text));
                let cell = i32::from(x0) + tick_cell(*value) as i32;
                let start = if *value == range.1 {
                    cell + 1 - width
                } else if *value == range.0 {
                    cell
                } else {
                    cell - (width - 1) / 2
                }
                .clamp(0, (i32::from(columns) - width).max(0));
                let end = start + width;
                if width > i32::from(columns)
                    || placed.iter().any(|&(from, to)| start <= to && from <= end)
                {
                    continue;
                }
                placed.push((start, end));
                grid.text(start, row, text, axis_paint);
                if rule && (0..i32::from(columns)).contains(&cell) {
                    grid.glyph(cell as u16, plot_height, '┬', axis_paint);
                }
            }
        }

        // Category labels.
        if vertical && labels {
            let row = plot_height + u16::from(rule);
            if let Some((first, last)) = &edges {
                let start = i32::from(x0) + geometry.offset as i32;
                let end = start + geometry.total as i32;
                let first_end = grid.text(start, row, truncate(first, plot_width), label_paint);
                let width = i32::from(text_width(last));
                let last_start = (end - width).min(i32::from(columns) - width);
                if last_start > first_end {
                    grid.text(last_start, row, last, label_paint);
                }
            } else {
                let mut previous = i32::MIN;
                for (index, label) in self.categories.iter().enumerate() {
                    let available = (geometry.group + i64::from(self.group_gap.saturating_sub(1)))
                        .clamp(0, i64::from(u16::MAX)) as u16;
                    let label = truncate(label, available);
                    let width = i64::from(text_width(label));
                    if width == 0 {
                        continue;
                    }
                    let start = i64::from(x0)
                        + geometry.group_start(index)
                        + (geometry.group - width).div_euclid(2);
                    let start = start.clamp(i64::from(x0), i64::from(columns) - width) as i32;
                    if start < previous {
                        continue;
                    }
                    previous = grid.text(start, row, label, label_paint);
                }
            }
        } else if !vertical && gutter > 0 {
            if let Some((first, last)) = &edges {
                if bars.is_empty() {
                    return grid.into_text();
                }
                let top = geometry.group_start(0);
                let bottom = geometry.group_start(bars.len() - 1) + geometry.group - 1;
                for (text, row) in [(first, top), (last, bottom)] {
                    let width = text_width(text);
                    if width <= gutter && (0..i64::from(plot_height)).contains(&row) {
                        grid.text(i32::from(gutter - width), row as u16, text, label_paint);
                    }
                }
            } else {
                for (index, label) in self.categories.iter().enumerate() {
                    let label = truncate(label, gutter);
                    let width = text_width(label);
                    let row = geometry.group_start(index) + (geometry.group - 1) / 2;
                    if width > 0 && (0..i64::from(plot_height)).contains(&row) {
                        grid.text(i32::from(gutter - width), row as u16, label, label_paint);
                    }
                }
            }
        }

        // Bars.
        for (category, category_bars) in bars.iter().enumerate() {
            for (slot, segments) in category_bars.iter().enumerate() {
                let start = geometry.bar_start(category, slot);
                let projected: Vec<(usize, i64, i64)> = segments
                    .iter()
                    .filter(|segment| segment.from != segment.to)
                    .map(|segment| {
                        let (a, b) = (project(segment.from), project(segment.to));
                        (segment.series, a.min(b), a.max(b))
                    })
                    .filter(|(_, a, b)| a < b)
                    .collect();
                if projected.is_empty() {
                    continue;
                }
                for cell in 0..i64::from(along) {
                    let Some((glyph, style)) =
                        compose(&projected, cell * 8, &fills, vertical, context.no_color)
                    else {
                        continue;
                    };
                    for offset in 0..geometry.bar {
                        let across_cell = start + offset;
                        if !(0..i64::from(across)).contains(&across_cell) {
                            continue;
                        }
                        let (column, row) = if vertical {
                            (
                                i64::from(x0) + across_cell,
                                i64::from(plot_height) - 1 - cell,
                            )
                        } else {
                            (i64::from(x0) + cell, across_cell)
                        };
                        grid.glyph(column as u16, row as u16, glyph, PartStyle::from(style));
                    }
                }
            }
        }

        // Legend.
        if legend_row {
            let row = height - 1;
            let legend_paint = paint(context.parts.bar_legend, TextStyle::default());
            let mut column = 0i32;
            for (index, series) in self.series.iter().enumerate() {
                let Some(name) = &series.name else { continue };
                if column >= i32::from(columns) {
                    break;
                }
                let fill = &fills[index];
                grid.glyph(column as u16, row, fill.glyph, PartStyle::from(fill.style));
                column = grid.text(column + 2, row, name, legend_paint) + 2;
            }
        }
        grid.into_text()
    }

    pub(crate) fn state(&self) -> serde_json::Value {
        let (low, high) = self.value_range();
        json!({
            "kind": "bar_chart",
            "layout": self.layout.name(),
            "orientation": self.orientation.name(),
            "categories": self.category_count(),
            "series": self.series.len(),
            "range": [low, high],
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Segment {
    series: usize,
    from: f64,
    to: f64,
}

/// Normalizes values into eighth-cell units along the value axis.
#[derive(Clone, Copy)]
struct Scale {
    low: f64,
    high: f64,
}

impl Scale {
    fn new((low, high): (f64, f64)) -> Self {
        Self { low, high }
    }

    /// Halving first keeps the extremes of `f64` finite.
    fn units(self, value: f64, units: i64) -> i64 {
        let span = self.high / 2.0 - self.low / 2.0;
        let fraction = ((value / 2.0 - self.low / 2.0) / span).clamp(0.0, 1.0);
        (fraction * units as f64).round() as i64
    }
}

/// Cells along the category axis.
struct Geometry {
    bar: i64,
    bar_gap: i64,
    group: i64,
    group_gap: i64,
    offset: i64,
    total: i64,
}

impl Geometry {
    fn new(chart: &BarChart, categories: usize, across: u16) -> Self {
        let per_group = match chart.layout {
            BarLayout::Grouped => chart.series.len().max(1),
            BarLayout::Stacked | BarLayout::Percent => 1,
        } as i64;
        let count = categories as i64;
        let (bar_gap, group_gap) = (i64::from(chart.bar_gap), i64::from(chart.group_gap));
        let gaps = (count - 1).max(0) * group_gap + count * (per_group - 1) * bar_gap;
        let bar = chart.bar_width.map_or_else(
            || ((i64::from(across) - gaps) / (count * per_group).max(1)).max(1),
            i64::from,
        );
        let group = per_group * bar + (per_group - 1) * bar_gap;
        let total = count * group + (count - 1).max(0) * group_gap;
        Self {
            bar,
            bar_gap,
            group,
            group_gap,
            offset: ((i64::from(across) - total) / 2).max(0),
            total,
        }
    }

    fn group_start(&self, category: usize) -> i64 {
        self.offset + category as i64 * (self.group + self.group_gap)
    }

    fn bar_start(&self, category: usize, slot: usize) -> i64 {
        self.group_start(category) + slot as i64 * (self.bar + self.bar_gap)
    }
}

/// The glyph and style a series fills its cells with.
struct Fill {
    glyph: char,
    style: TextStyle,
}

impl Fill {
    fn new(series: &BarSeries, index: usize, context: PlotContext) -> Self {
        let glyph = series.fill.unwrap_or(if context.no_color {
            PATTERNS[index % PATTERNS.len()]
        } else {
            '█'
        });
        Self {
            glyph,
            style: series
                .style
                .unwrap_or_else(|| crate::chart::plot_style(index)),
        }
    }

    fn solid(&self) -> bool {
        self.glyph == '█'
    }
}

/// The glyph for one cell of a bar, from the segments that overlap the
/// eighth units `[start, start + 8)`.
fn compose(
    segments: &[(usize, i64, i64)],
    start: i64,
    fills: &[Fill],
    vertical: bool,
    no_color: bool,
) -> Option<(char, TextStyle)> {
    let end = start + 8;
    let mut overlaps: Vec<(usize, i64, i64)> = segments
        .iter()
        .map(|&(series, a, b)| (series, a.max(start), b.min(end)))
        .filter(|(_, a, b)| a < b)
        .collect();
    overlaps.sort_by_key(|&(_, a, _)| a);
    let (&first, &last) = (overlaps.first()?, overlaps.last()?);
    if let Some(&(series, _, _)) = overlaps.iter().find(|(_, a, b)| *a == start && *b == end) {
        return Some((fills[series].glyph, fills[series].style));
    }
    let coverage = |(_, a, b): (usize, i64, i64)| b - a;
    if overlaps.iter().all(|&(series, _, _)| fills[series].solid()) {
        if first.1 == start {
            let eighths = coverage(first) as usize;
            let glyph = if vertical { LOWER } else { LEFT }[eighths - 1];
            let mut style = fills[first.0].style;
            if let Some(&next) = overlaps.get(1).filter(|_| !no_color) {
                style.background = fills[next.0].style.foreground;
            }
            return Some((glyph, style));
        }
        if last.2 == end {
            let glyph = match (coverage(last), vertical) {
                (1..=2, true) => '▔',
                (1..=2, false) => '▕',
                (3..=5, true) => '▀',
                (3..=5, false) => '▐',
                _ => '█',
            };
            return Some((glyph, fills[last.0].style));
        }
    }
    let total: i64 = overlaps.iter().copied().map(coverage).sum();
    let widest = overlaps
        .iter()
        .copied()
        .reduce(|best, next| {
            if coverage(next) > coverage(best) {
                next
            } else {
                best
            }
        })
        .expect("overlaps are not empty");
    (total >= 4).then(|| (fills[widest.0].glyph, fills[widest.0].style))
}

/// Labels for the range ends and, inside the range, zero.
fn value_ticks((low, high): (f64, f64)) -> Vec<(f64, String)> {
    let mut ticks = vec![
        (high, format_plot_value(high)),
        (low, format_plot_value(low)),
    ];
    if low < 0.0 && high > 0.0 {
        ticks.push((0.0, "0".to_owned()));
    }
    ticks
}

pub(crate) fn valid_range((low, high): (f64, f64)) -> bool {
    low.is_finite() && high.is_finite() && low < high
}

pub(crate) fn valid_glyph(glyph: char) -> bool {
    crate::cell_plot::marker_glyph(glyph)
}

/// How a [`Histogram`] divides its range into bins.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum HistogramBins {
    /// Sturges' rule: `ceil(log2(n)) + 1` bins for `n` finite samples.
    #[default]
    Auto,
    /// A fixed number of equal bins.
    Count(u16),
    /// Bins of a fixed width from the range minimum. The last bin may end
    /// past the maximum.
    Width(f64),
}

impl Eq for HistogramBins {}

/// The most bins a histogram may have.
pub const MAX_HISTOGRAM_BINS: usize = 4096;

/// The bins a [`Histogram`] computed from its samples.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramBinning {
    /// `counts.len() + 1` ascending bin edges. Each bin includes its lower
    /// edge, and the last bin also includes its upper edge.
    pub edges: Vec<f64>,
    /// Samples in each bin, or running totals in cumulative mode.
    pub counts: Vec<u64>,
    /// Non-finite samples, which are skipped.
    pub skipped: usize,
    /// Finite samples outside an explicit range, which are not counted.
    pub outside: usize,
}

/// A histogram that bins raw samples and draws them as adjacent bars.
#[derive(Debug, Clone, PartialEq)]
pub struct Histogram {
    /// The height in rows.
    pub rows: u16,
    /// Raw samples. Non-finite samples are skipped and reported.
    pub samples: Vec<f64>,
    /// How samples are binned.
    pub bins: HistogramBins,
    /// The binned range. Without one it spans the finite samples.
    pub range: Option<(f64, f64)>,
    /// Show running totals instead of per-bin counts.
    pub cumulative: bool,
    /// Whether bars grow up or to the right.
    pub orientation: BarOrientation,
    /// Shown in a legend row when present.
    pub name: Option<String>,
    /// Replaces the palette color when present.
    pub style: Option<TextStyle>,
    /// A single-width fill glyph.
    pub fill: Option<char>,
    /// Cells across each bar. Without one, bars share the plot evenly.
    pub bar_width: Option<u16>,
    /// Cells between bins. Adjacent by default.
    pub gap: u16,
    /// Draw the value axis.
    pub axis: bool,
}

impl Eq for Histogram {}

impl Histogram {
    /// A vertical histogram `rows` tall of `samples` with automatic bins.
    ///
    /// ```
    /// use termite::{Histogram, HistogramBins, Node};
    ///
    /// let histogram = Histogram::new(6, [1.0, 2.0, 2.5, 3.0, 7.5]).with_bins(HistogramBins::Count(3));
    /// assert!(histogram.valid());
    /// let node = Node::histogram(1, histogram);
    /// # let _ = node;
    /// ```
    pub fn new(rows: u16, samples: impl IntoIterator<Item = f64>) -> Self {
        Self {
            rows,
            samples: samples.into_iter().collect(),
            bins: HistogramBins::Auto,
            range: None,
            cumulative: false,
            orientation: BarOrientation::Vertical,
            name: None,
            style: None,
            fill: None,
            bar_width: None,
            gap: 0,
            axis: true,
        }
    }

    /// Set how samples are binned.
    pub fn with_bins(mut self, bins: HistogramBins) -> Self {
        self.bins = bins;
        self
    }

    /// Set the binned range.
    pub fn with_range(mut self, min: f64, max: f64) -> Self {
        self.range = Some((min, max));
        self
    }

    /// Show running totals instead of per-bin counts.
    pub fn with_cumulative(mut self, cumulative: bool) -> Self {
        self.cumulative = cumulative;
        self
    }

    /// Draw vertical or horizontal bars.
    pub fn with_orientation(mut self, orientation: BarOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Name the histogram in a legend row.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Replace the palette color.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Set a single-width fill glyph.
    pub fn with_fill(mut self, fill: char) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Set the cells across each bar.
    pub fn with_bar_width(mut self, cells: u16) -> Self {
        self.bar_width = Some(cells);
        self
    }

    /// Set the cells between bins.
    pub fn with_gap(mut self, cells: u16) -> Self {
        self.gap = cells;
        self
    }

    /// Draw or hide the value axis.
    pub fn with_axis(mut self, axis: bool) -> Self {
        self.axis = axis;
        self
    }

    /// Whether the histogram is valid: rows, a valid range and bar width, a valid glyph and name, and a usable bin count.
    pub fn valid(&self) -> bool {
        self.rows > 0
            && self.range.is_none_or(valid_range)
            && self.bar_width != Some(0)
            && self.fill.is_none_or(valid_glyph)
            && self.name.as_deref().is_none_or(printable)
            && self.bin_count().is_some()
    }

    fn finite(&self) -> impl Iterator<Item = f64> + '_ {
        self.samples
            .iter()
            .copied()
            .filter(|sample| sample.is_finite())
    }

    /// The binned range: explicit, or the finite samples' extremes.
    fn binned_range(&self) -> (f64, f64) {
        if let Some(range) = self.range {
            return range;
        }
        let (low, high) = self
            .finite()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), sample| {
                (low.min(sample), high.max(sample))
            });
        if low > high {
            (0.0, 1.0)
        } else if low == high {
            (low - 0.5, high + 0.5)
        } else {
            (low, high)
        }
    }

    fn bin_count(&self) -> Option<usize> {
        let (low, high) = self.binned_range();
        let count = match self.bins {
            HistogramBins::Auto => {
                let samples = self.finite().count().max(1) as f64;
                samples.log2().ceil() as usize + 1
            }
            HistogramBins::Count(count) => usize::from(count),
            HistogramBins::Width(width) => {
                if !(width.is_finite() && width > 0.0) {
                    return None;
                }
                let bins = ((high / 2.0 - low / 2.0) / width * 2.0).ceil();
                if !bins.is_finite() || bins > MAX_HISTOGRAM_BINS as f64 {
                    return None;
                }
                (bins as usize).max(1)
            }
        };
        (1..=MAX_HISTOGRAM_BINS).contains(&count).then_some(count)
    }

    /// Bin the samples. Invalid settings produce no bins.
    pub fn binning(&self) -> HistogramBinning {
        let skipped = self.samples.len() - self.finite().count();
        let Some(count) = self
            .bin_count()
            .filter(|_| self.range.is_none_or(valid_range))
        else {
            return HistogramBinning {
                edges: Vec::new(),
                counts: Vec::new(),
                skipped,
                outside: 0,
            };
        };
        let (low, high) = self.binned_range();
        let edges: Vec<f64> = match self.bins {
            HistogramBins::Width(width) => (0..=count).map(|i| low + width * i as f64).collect(),
            _ => (0..=count)
                .map(|i| {
                    let fraction = i as f64 / count as f64;
                    if i == count {
                        high
                    } else {
                        low * (1.0 - fraction) + high * fraction
                    }
                })
                .collect(),
        };
        let last = edges[count];
        let mut counts = vec![0u64; count];
        let mut outside = 0;
        for sample in self.finite() {
            if sample < low || sample > high.min(last) {
                outside += 1;
                continue;
            }
            let index = match self.bins {
                HistogramBins::Width(width) => ((sample - low) / width).floor(),
                _ => ((sample / 2.0 - low / 2.0) / (high / 2.0 - low / 2.0) * count as f64).floor(),
            };
            let mut index = (index.max(0.0) as usize).min(count - 1);
            // Rounding near an edge keeps each sample within its bin's edges.
            while index > 0 && sample < edges[index] {
                index -= 1;
            }
            while index + 1 < count && sample >= edges[index + 1] {
                index += 1;
            }
            counts[index] += 1;
        }
        if self.cumulative {
            let mut total = 0u64;
            for count in &mut counts {
                total += *count;
                *count = total;
            }
        }
        HistogramBinning {
            edges,
            counts,
            skipped,
            outside,
        }
    }

    fn chart(&self, binning: &HistogramBinning) -> BarChart {
        let mut series = BarSeries::new(binning.counts.iter().map(|&count| count as f64));
        series.name = self.name.clone();
        series.style = self.style;
        series.fill = self.fill;
        BarChart {
            rows: self.rows,
            categories: Vec::new(),
            series: vec![series],
            layout: BarLayout::Grouped,
            orientation: self.orientation,
            range: None,
            bar_width: self.bar_width,
            bar_gap: 0,
            group_gap: self.gap,
            axis: self.axis,
            legend: true,
        }
    }

    /// Render with color into `columns` by `height` cells, limited to `rows`.
    pub fn display(&self, columns: u16, height: u16) -> AttributedRichText {
        self.display_with(columns, height, PlotContext::default())
    }

    /// Render with an explicit paint context. The category axis shows the
    /// first and last bin edges.
    pub fn display_with(
        &self,
        columns: u16,
        height: u16,
        context: PlotContext,
    ) -> AttributedRichText {
        if !self.valid() {
            return PlotGrid::new(columns, height.min(self.rows)).into_text();
        }
        let binning = self.binning();
        let edges = (
            format_plot_value(binning.edges[0]),
            format_plot_value(binning.edges[binning.edges.len() - 1]),
        );
        self.chart(&binning)
            .render(columns, height, context, Some(edges))
    }

    pub(crate) fn state(&self) -> serde_json::Value {
        let binning = self.binning();
        json!({
            "kind": "histogram",
            "edges": binning.edges,
            "counts": binning.counts,
            "skipped": binning.skipped,
            "outside": binning.outside,
            "cumulative": self.cumulative,
            "orientation": self.orientation.name(),
        })
    }
}
