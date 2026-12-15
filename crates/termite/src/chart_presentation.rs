//! Opt-in chart presentation with tick labels, overlay legends and
//! fractional datasets.
//!
//! The legacy [`crate::Chart`] keeps its integer document shape. This
//! presentation measures both axes before projecting, keeps one plot
//! rectangle for every dataset, and draws the legend as an overlay so its
//! visibility never moves the plotted data.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, MarkerMode, TextAlign, TextAttributeOverrides,
    TextOverflow, TextSpan, TextStyle,
    chart_axes::{
        ChartAnnotation, ChartAxisSide, ChartScale, ChartTicks, PlacedTicks, place_ticks,
    },
    raster::{MarkerRaster, line_points},
};

// Candlestick, box plot and pie charts (ABI 1.135).
pub(crate) mod box_plot;
pub(crate) mod candlestick;
pub(crate) mod pie;

pub use box_plot::{BoxStats, ChartBox, ChartBoxData, ChartOrientation};
pub use candlestick::{Candle, CandleDirection};
pub use pie::{PieChart, PieFill, PieLegendPosition, PieShare, PieSlice};

/// Where a tick label sits relative to its tick position.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartAlignment {
    /// X labels start at the tick. Y labels start at the left of the gutter.
    #[default]
    Start,
    /// X labels are centered on the tick. Y labels are centered in the gutter.
    Center,
    /// X labels end at the tick. Y labels end next to the axis rule.
    End,
}

/// One axis of a [`ChartPresentation`].
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ChartAxis {
    /// The value at the start of the axis.
    pub min: f64,
    /// The value at the end of the axis; must exceed `min`.
    pub max: f64,
    /// The axis title, if any.
    pub title: Option<AttributedRichText>,
    /// Tick labels from the minimum to the maximum. An empty list leaves
    /// the axis gutter and rule absent.
    pub ticks: Vec<AttributedRichText>,
    /// Where tick labels sit relative to their positions.
    pub alignment: ChartAlignment,
    /// Applied to the axis rule and beneath the title and tick spans.
    pub style: TextStyle,
    /// Linear by default. A logarithmic axis needs a positive range (ABI 1.134).
    pub scale: ChartScale,
    /// Ticks placed at data values with formatted labels. `ticks` must be
    /// empty when this is set (ABI 1.134).
    pub value_ticks: Option<ChartTicks>,
}

impl Eq for ChartAxis {}

impl ChartAxis {
    /// A linear axis from `min` to `max` with no title or tick labels.
    pub fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            title: None,
            ticks: Vec::new(),
            alignment: ChartAlignment::Start,
            style: TextStyle::default(),
            scale: ChartScale::Linear,
            value_ticks: None,
        }
    }

    /// Use `scale` to map values onto the axis.
    pub fn with_scale(mut self, scale: ChartScale) -> Self {
        self.scale = scale;
        self
    }

    /// Place tick labels at generated value ticks.
    pub fn with_value_ticks(mut self, ticks: ChartTicks) -> Self {
        self.value_ticks = Some(ticks);
        self
    }

    /// Set the axis title.
    pub fn with_title(mut self, title: impl Into<AttributedRichText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the tick labels, spread from the minimum to the maximum.
    pub fn with_ticks<T: Into<AttributedRichText>>(
        mut self,
        ticks: impl IntoIterator<Item = T>,
    ) -> Self {
        self.ticks = ticks.into_iter().map(Into::into).collect();
        self
    }

    /// Set where tick labels sit relative to their positions.
    pub fn with_alignment(mut self, alignment: ChartAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Set the style of the axis rule, title and tick labels.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    fn valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min < self.max
            && self.title.iter().chain(&self.ticks).all(printable)
            && (!self.scale.is_log() || self.min > 0.0)
            && self
                .value_ticks
                .as_ref()
                .is_none_or(|ticks| ticks.valid() && self.ticks.is_empty())
    }

    /// Whether the axis draws a rule and labels.
    fn has_ticks(&self) -> bool {
        !self.ticks.is_empty() || self.value_ticks.is_some()
    }

    /// The axis in its scale's linear space: itself when linear.
    fn linearized(&self) -> std::borrow::Cow<'_, Self> {
        match (
            self.scale.transform(self.min),
            self.scale.transform(self.max),
        ) {
            _ if !self.scale.is_log() => std::borrow::Cow::Borrowed(self),
            (Some(min), Some(max)) => std::borrow::Cow::Owned(Self::new(min, max)),
            _ => std::borrow::Cow::Borrowed(self),
        }
    }

    /// The scale-aware normalized position of `value`, unclamped, or `None`
    /// when a logarithmic axis cannot show it.
    pub(crate) fn position(&self, value: f64) -> Option<f64> {
        let axis = self.linearized();
        Some(axis.normalize(self.scale.transform(value)?))
    }

    fn place(&self, cells: u16, vertical: bool) -> Option<PlacedTicks> {
        let ticks = self.value_ticks.as_ref()?;
        Some(place_ticks(
            ticks,
            self.scale,
            (self.min, self.max),
            cells,
            vertical,
        ))
    }

    fn contains(&self, value: f64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    /// Normalize against the ordered range so the bounds map to 0 and 1.
    ///
    /// The direct difference is exact enough and keeps subnormal ranges
    /// apart, where halving would round a span such as `0..5e-324` to zero
    /// and make every position NaN. Halving first is the fallback that keeps
    /// the extremes of `f64` finite when a difference overflows.
    fn normalize(&self, value: f64) -> f64 {
        let span = self.max - self.min;
        let offset = value - self.min;
        let normalized = if span.is_finite() && offset.is_finite() {
            offset / span
        } else {
            (value / 2.0 - self.min / 2.0) / (self.max / 2.0 - self.min / 2.0)
        };
        normalized.clamp(-NORMALIZED_LIMIT, NORMALIZED_LIMIT)
    }

    fn project(&self, value: f64, cells: i32) -> f64 {
        self.normalize(value) * f64::from(cells - 1)
    }

    /// Like [`Self::project`], through the axis scale. Values a logarithmic
    /// axis cannot show fall far below it. Candlesticks and box plots
    /// project through this.
    fn project_scaled(&self, value: f64, cells: i32) -> f64 {
        self.position(value).unwrap_or(-NORMALIZED_LIMIT) * f64::from(cells - 1)
    }
}

/// How a [`ChartDataset`] is drawn.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ChartDatasetKind {
    /// Points joined by lines.
    Line,
    /// Separate points.
    Scatter,
    /// Bars from the dataset's baseline.
    Bar,
    /// A line filled towards the dataset's Y baseline.
    Area,
    /// Open, high, low and close samples from [`ChartDataset::candles`] (ABI 1.135).
    Candlestick,
    /// Box-and-whisker summaries from [`ChartDataset::boxes`] (ABI 1.135).
    BoxPlot,
}

/// One dataset of a [`ChartPresentation`].
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ChartDataset {
    /// Named datasets appear in the legend. An empty name keeps a legend
    /// row with only the marker, while an absent name omits the dataset.
    pub name: Option<AttributedRichText>,
    /// How the dataset is drawn.
    pub kind: ChartDatasetKind,
    /// The `(x, y)` samples.
    pub points: Vec<(f64, f64)>,
    /// Replaces the palette color when present. It is applied over each
    /// separately styled span of the legend name.
    pub style: Option<TextStyle>,
    /// A named marker mode. Without one the dataset uses its kind's cell glyph.
    pub marker: Option<MarkerMode>,
    /// The Y value towards which bars and areas extend.
    pub baseline: f64,
    /// The Y axis the dataset is measured against (ABI 1.134).
    pub axis: ChartAxisSide,
    /// Samples of a [`ChartDatasetKind::Candlestick`] dataset (ABI 1.135).
    pub candles: Vec<Candle>,
    /// Boxes of a [`ChartDatasetKind::BoxPlot`] dataset (ABI 1.135).
    pub boxes: Vec<ChartBox>,
    /// The value axis direction of a box plot. Vertical boxes take their
    /// values from the Y axis, horizontal boxes from the X axis.
    pub orientation: ChartOrientation,
}

impl Eq for ChartDataset {}

impl ChartDataset {
    /// A dataset of `kind` from `points`, on the left Y axis, unnamed and with the palette's color.
    pub fn new(kind: ChartDatasetKind, points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        Self {
            name: None,
            kind,
            points: points.into_iter().collect(),
            style: None,
            marker: None,
            baseline: 0.0,
            axis: ChartAxisSide::Left,
            candles: Vec::new(),
            boxes: Vec::new(),
            orientation: ChartOrientation::Vertical,
        }
    }

    /// Measure the dataset against the left or right Y axis.
    pub fn with_axis(mut self, axis: ChartAxisSide) -> Self {
        self.axis = axis;
        self
    }

    /// Name the dataset in the legend.
    pub fn with_name(mut self, name: impl Into<AttributedRichText>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Replace the palette color.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Draw the dataset with a named marker mode.
    pub fn with_marker(mut self, marker: MarkerMode) -> Self {
        self.marker = Some(marker);
        self
    }

    /// Set the Y value towards which bars and areas extend.
    pub fn with_baseline(mut self, baseline: f64) -> Self {
        self.baseline = baseline;
        self
    }

    fn valid(&self) -> bool {
        self.baseline.is_finite()
            && self
                .points
                .iter()
                .all(|(x, y)| x.is_finite() && y.is_finite())
            && self.marker.is_none_or(MarkerMode::valid)
            && self.name.as_ref().is_none_or(printable)
            && self.valid_summaries()
    }

    fn mode(&self) -> MarkerMode {
        self.marker.unwrap_or(MarkerMode::Custom(match self.kind {
            ChartDatasetKind::Line => '·',
            ChartDatasetKind::Scatter => '●',
            ChartDatasetKind::Bar | ChartDatasetKind::Area => '█',
            ChartDatasetKind::Candlestick => '┃',
            ChartDatasetKind::BoxPlot => '▐',
        }))
    }
}

/// Where the legend sits over the plot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartLegendPosition {
    /// The top-left corner.
    TopLeft,
    /// The top edge, centered.
    Top,
    /// The top-right corner.
    #[default]
    TopRight,
    /// The left edge, centered.
    Left,
    /// The right edge, centered.
    Right,
    /// The bottom-left corner.
    BottomLeft,
    /// The bottom edge, centered.
    Bottom,
    /// The bottom-right corner.
    BottomRight,
}

/// The largest legend dimension that remains visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChartLegendLimit {
    /// A number of cells.
    Cells(u16),
    /// A fraction of the plot dimension from zero to one.
    Fraction(f64),
    /// No limit.
    Uncapped,
}

impl Eq for ChartLegendLimit {}

impl Default for ChartLegendLimit {
    fn default() -> Self {
        Self::Fraction(0.25)
    }
}

impl ChartLegendLimit {
    fn valid(self) -> bool {
        match self {
            Self::Fraction(fraction) => (0.0..=1.0).contains(&fraction),
            _ => true,
        }
    }

    fn resolve(self, cells: u16) -> u16 {
        match self {
            Self::Cells(limit) => limit,
            Self::Fraction(fraction) => (fraction * f64::from(cells)).floor() as u16,
            Self::Uncapped => u16::MAX,
        }
    }
}

/// A legend's position and largest size. By default it sits at the top right, at most a quarter of the plot in each dimension.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChartLegend {
    /// Where the legend sits.
    pub position: ChartLegendPosition,
    /// The widest the legend may be.
    pub width: ChartLegendLimit,
    /// The tallest the legend may be.
    pub height: ChartLegendLimit,
}

impl ChartLegend {
    /// A legend at `position` with the default size limits.
    pub fn new(position: ChartLegendPosition) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    /// Limit the legend's width.
    pub fn with_width(mut self, width: ChartLegendLimit) -> Self {
        self.width = width;
        self
    }

    /// Limit the legend's height.
    pub fn with_height(mut self, height: ChartLegendLimit) -> Self {
        self.height = height;
        self
    }
}

/// A chart with measured tick labels, an overlay legend and fractional data.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChartPresentation {
    /// The height in rows.
    pub rows: u16,
    /// The X axis.
    pub x: ChartAxis,
    /// The left Y axis.
    pub y: ChartAxis,
    /// The datasets, drawn in order.
    pub datasets: Vec<ChartDataset>,
    /// `None` hides the legend explicitly.
    pub legend: Option<ChartLegend>,
    /// Rolling-buffer and sliding-axis policy for live series (ABI 1.132).
    pub live: Option<crate::ChartLive>,
    /// The second Y axis, drawn on the right (ABI 1.134).
    pub y2: Option<ChartAxis>,
    /// Reference lines and bands (ABI 1.134).
    pub annotations: Vec<ChartAnnotation>,
}

impl ChartPresentation {
    /// A chart `rows` tall with the default legend and no datasets.
    pub fn new(rows: u16, x: ChartAxis, y: ChartAxis) -> Self {
        Self {
            rows,
            x,
            y,
            datasets: Vec::new(),
            legend: Some(ChartLegend::default()),
            live: None,
            y2: None,
            annotations: Vec::new(),
        }
    }

    /// Add a second Y axis on the right.
    pub fn with_y2(mut self, axis: ChartAxis) -> Self {
        self.y2 = Some(axis);
        self
    }

    /// Add a reference line or band.
    pub fn with_annotation(mut self, annotation: ChartAnnotation) -> Self {
        self.annotations.push(annotation);
        self
    }

    /// Add a dataset.
    pub fn with_dataset(mut self, dataset: ChartDataset) -> Self {
        self.datasets.push(dataset);
        self
    }

    /// Show the legend with `legend`'s position and limits.
    pub fn with_legend(mut self, legend: ChartLegend) -> Self {
        self.legend = Some(legend);
        self
    }

    /// Hide the legend.
    pub fn without_legend(mut self) -> Self {
        self.legend = None;
        self
    }

    /// Whether the chart is valid: rows, finite and ascending axes, finite data and legend fractions from zero to one.
    pub fn valid(&self) -> bool {
        self.rows > 0
            && self.x.valid()
            && self.y.valid()
            && self.datasets.iter().all(ChartDataset::valid)
            && self
                .legend
                .is_none_or(|legend| legend.width.valid() && legend.height.valid())
            && self.live.is_none_or(|live| live.valid())
            && self.y2.as_ref().is_none_or(ChartAxis::valid)
            && self
                .datasets
                .iter()
                .all(|dataset| dataset.axis == ChartAxisSide::Left || self.y2.is_some())
            && self.annotations.iter().all(|annotation| {
                annotation.valid(self.y2.is_some())
                    && annotation.label.as_ref().is_none_or(printable)
            })
    }

    /// Render into `columns` by `height` cells, limited to `rows`.
    pub fn display(&self, columns: u16, height: u16) -> AttributedRichText {
        self.display_with(columns, height, None, |_, _| {})
    }

    /// Render with the stylesheet parts resolved for the chart node.
    pub(crate) fn display_with_parts(
        &self,
        columns: u16,
        height: u16,
        parts: Option<&crate::parts::WidgetParts>,
    ) -> AttributedRichText {
        self.display_with(columns, height, parts, |_, _| {})
    }

    /// Render like [`Self::display_with_parts`], then let `overlay` draw
    /// over the finished grid inside the plot rectangle. Interactive charts
    /// draw their crosshair, tooltip and selection through this hook.
    pub(crate) fn display_with(
        &self,
        columns: u16,
        height: u16,
        parts: Option<&crate::parts::WidgetParts>,
        overlay: impl FnOnce(&mut Grid, PlotArea),
    ) -> AttributedRichText {
        let height = height.min(self.rows);
        let mut grid = Grid::new(columns, height);
        if columns == 0 || height == 0 || !self.valid() {
            return grid.into_text();
        }
        // A live chart paints a copy with its followed axis and time ticks.
        if let Some(view) = self.live_view() {
            return view.display_with(columns, height, parts, overlay);
        }
        let layout = Layout::measure(self, columns, height);
        self.draw_axes(&mut grid, &layout);
        self.draw_annotation_marks(&mut grid, &layout, parts);
        box_plot::draw_category_labels(self, &mut grid, &layout);
        self.draw_datasets(&mut grid, &layout);
        self.draw_summaries(&mut grid, &layout, parts);
        self.draw_annotation_labels(&mut grid, &layout, parts);
        let titles = self.draw_titles(&mut grid, &layout);
        self.draw_legend(&mut grid, &layout, titles);
        overlay(&mut grid, layout.plot());
        grid.into_text()
    }

    /// The plot rectangle for `columns` by `height` cells, or `None` when
    /// nothing is drawn.
    pub(crate) fn plot_area(&self, columns: u16, height: u16) -> Option<PlotArea> {
        let height = height.min(self.rows);
        (columns > 0 && height > 0 && self.valid())
            .then(|| Layout::measure(self, columns, height).plot())
    }

    /// The marker glyph and style a dataset uses in the legend.
    pub(crate) fn dataset_symbol(&self, index: usize) -> Option<(char, TextStyle)> {
        let dataset = self.datasets.get(index)?;
        let mode = dataset.mode();
        let (columns, rows) = mode.resolution();
        Some((
            mode.symbol((1 << (columns * rows)) - 1),
            dataset_style(dataset, index),
        ))
    }

    /// The Y axis a dataset or horizontal annotation is measured against.
    pub(crate) fn y_axis(&self, side: ChartAxisSide) -> &ChartAxis {
        match (side, &self.y2) {
            (ChartAxisSide::Right, Some(axis)) => axis,
            _ => &self.y,
        }
    }

    /// The plot layout at a size, for widget state reports.
    pub(crate) fn layout(&self, columns: u16, height: u16) -> Option<Layout> {
        let height = height.min(self.rows);
        (columns > 0 && height > 0 && self.valid()).then(|| Layout::measure(self, columns, height))
    }

    fn draw_axes(&self, grid: &mut Grid, layout: &Layout) {
        let (x0, width, height) = (layout.x0, layout.width, layout.height);
        if let Some(column) = layout.y_rule {
            for row in 0..height {
                grid.glyph(column, row, "│", self.y.style);
            }
        }
        if let Some(row) = layout.x_rule {
            for column in x0..x0 + width {
                grid.glyph(column, row, "─", self.x.style);
            }
            if let Some(column) = layout.y_rule {
                grid.glyph(column, row, "└", self.x.style);
            }
            if let Some(column) = layout.y2_rule {
                grid.glyph(column, row, "┘", self.x.style);
            }
        }
        self.draw_value_ticks(grid, layout);
        if let Some(row) = layout.x_labels.filter(|_| layout.x_placed.is_none()) {
            let count = self.x.ticks.len();
            let mut end = None;
            for (index, tick) in self.x.ticks.iter().enumerate() {
                let label = text_width(tick);
                if label == 0 || label > grid.width {
                    continue;
                }
                let anchor = i32::from(x0) + tick_offset(index, count, width);
                let lead = match self.x.alignment {
                    ChartAlignment::Start => 0,
                    ChartAlignment::Center => (i32::from(label) - 1) / 2,
                    ChartAlignment::End => i32::from(label) - 1,
                };
                let start = (anchor - lead).clamp(0, i32::from(grid.width - label));
                if end.is_some_and(|end| start <= end) {
                    continue;
                }
                grid.text(start, row, tick, self.x.style, None);
                end = Some(start + i32::from(label));
            }
        }
        if layout.gutter > 0 && layout.y_placed.is_none() {
            let count = self.y.ticks.len();
            let mut used = BTreeSet::new();
            for (index, tick) in self.y.ticks.iter().enumerate() {
                let label = text_width(tick);
                let row = i32::from(height) - 1 - tick_offset(index, count, height);
                if label == 0 || label > layout.gutter || !used.insert(row) {
                    continue;
                }
                let start = match self.y.alignment {
                    ChartAlignment::Start => 0,
                    ChartAlignment::Center => (layout.gutter - label) / 2,
                    ChartAlignment::End => layout.gutter - label,
                };
                grid.text(i32::from(start), row as u16, tick, self.y.style, None);
            }
        }
    }

    fn draw_datasets(&self, grid: &mut Grid, layout: &Layout) {
        let mut plot = MarkerRaster::new(layout.width, layout.height, Color::Default);
        for (index, dataset) in self.datasets.iter().enumerate() {
            if dataset.summary() {
                continue;
            }
            let style = dataset_style(dataset, index);
            let mode = dataset.mode();
            let size = plot.resolution(mode);
            let mut draw = |x, y| plot.point(x, y, mode, style);
            // Log scales and the second Y axis plot through a linear view.
            match self.linear_view(dataset) {
                None => self.plot_dataset(dataset, size, &mut draw),
                Some((view, runs)) => {
                    for run in &runs {
                        view.plot_dataset(run, size, &mut draw);
                    }
                }
            }
        }
        for (column, row, glyph, style) in plot.into_points() {
            let mut buffer = [0; 4];
            grid.glyph_over(
                layout.x0 + column,
                row,
                glyph.encode_utf8(&mut buffer),
                style,
            );
        }
    }

    fn plot_dataset(
        &self,
        dataset: &ChartDataset,
        size @ (width, height): (i32, i32),
        draw: &mut impl FnMut(i32, i32),
    ) {
        let project = |(x, y): (f64, f64)| {
            (
                self.x.project(x, width),
                f64::from(height - 1) - self.y.project(y, height),
            )
        };
        let visible = |&(x, y): &(f64, f64)| self.x.contains(x) && self.y.contains(y);
        let baseline = (f64::from(height - 1)
            - self
                .y
                .project(dataset.baseline.clamp(self.y.min, self.y.max), height))
        .round() as i32;
        match dataset.kind {
            ChartDatasetKind::Scatter => {
                for point in dataset.points.iter().filter(|point| visible(point)) {
                    let (x, y) = project(*point);
                    draw(x.round() as i32, y.round() as i32);
                }
            }
            ChartDatasetKind::Bar => {
                for &point in dataset.points.iter().filter(|(x, _)| self.x.contains(*x)) {
                    let (x, y) = project(point);
                    let y = y.clamp(0.0, f64::from(height - 1)).round() as i32;
                    let x = x.round() as i32;
                    line_points(size, (x, baseline), (x, y), &mut *draw);
                }
            }
            ChartDatasetKind::Line | ChartDatasetKind::Area => {
                let area = dataset.kind == ChartDatasetKind::Area;
                let mut visit = |x: i32, y: i32| {
                    if area {
                        line_points(size, (x, y), (x, baseline), &mut *draw);
                    } else {
                        draw(x, y);
                    }
                };
                if let [point] = dataset.points.as_slice() {
                    if visible(point) {
                        let (x, y) = project(*point);
                        visit(x.round() as i32, y.round() as i32);
                    }
                    return;
                }
                let limit = (f64::from(width - 1), f64::from(height - 1));
                let scale = |(x, y): (f64, f64)| (x * limit.0, limit.1 - y * limit.1);
                let normalize = |(x, y): (f64, f64)| (self.x.normalize(x), self.y.normalize(y));
                for pair in dataset.points.windows(2) {
                    for (from, to) in self.reduce(pair[0], pair[1]) {
                        let (from, to) = (scale(normalize(from)), scale(normalize(to)));
                        if let Some((from, to)) = clip(from, to, limit) {
                            line_points(size, from, to, &mut visit);
                        }
                    }
                }
            }
            // Drawn at cell resolution by `draw_summaries`.
            ChartDatasetKind::Candlestick | ChartDatasetKind::BoxPlot => {}
        }
    }

    /// Split a data segment at midpoints until each piece that meets the
    /// plot is short enough to clip precisely in plot space. Midpoints stay
    /// on the segment within the precision of the supplied samples.
    ///
    /// Only the pieces near the plot are split, so a segment needs a few
    /// pieces per halving. The split budget is a backstop: once it runs out
    /// the remaining pieces are clipped as they are, which costs precision
    /// instead of memory.
    fn reduce(&self, from: (f64, f64), to: (f64, f64)) -> Vec<((f64, f64), (f64, f64))> {
        const SHORT: f64 = 1024.0;
        // Enough for a segment spanning the whole `f64` range against a
        // subnormal axis (about 2,100 halvings, two live pieces each).
        const SPLITS: usize = 1 << 14;
        let mut splits = 0;
        let mut pieces = Vec::new();
        let mut pending = vec![(from, to)];
        while let Some((a, b)) = pending.pop() {
            let meets = a.0.min(b.0) <= self.x.max
                && a.0.max(b.0) >= self.x.min
                && a.1.min(b.1) <= self.y.max
                && a.1.max(b.1) >= self.y.min;
            if !meets {
                continue;
            }
            let short = [a, b].iter().all(|&(x, y)| {
                self.x.normalize(x).abs() <= SHORT && self.y.normalize(y).abs() <= SHORT
            });
            let middle = (a.0 / 2.0 + b.0 / 2.0, a.1 / 2.0 + b.1 / 2.0);
            if short || middle == a || middle == b || splits >= SPLITS {
                pieces.push((a, b));
                continue;
            }
            splits += 1;
            pending.push((middle, b));
            pending.push((a, middle));
        }
        pieces
    }

    /// Draw titles inside the plot and return their occupied rectangles.
    fn draw_titles(&self, grid: &mut Grid, layout: &Layout) -> [Option<Span>; 3] {
        let mut placed = [None, None, None];
        if layout.height < 2 {
            return placed;
        }
        if let Some(title) = &self.y.title {
            let width = text_width(title);
            if width > 0 && width <= layout.width {
                grid.text(i32::from(layout.x0), 0, title, self.y.style, None);
                placed[0] = Some(Span {
                    row: 0,
                    start: 0,
                    end: width,
                });
            }
        }
        if let Some(title) = &self.x.title {
            let width = text_width(title);
            if width > 0 && width <= layout.width {
                let start = layout.width - width;
                let row = layout.height - 1;
                grid.text(i32::from(layout.x0 + start), row, title, self.x.style, None);
                placed[1] = Some(Span {
                    row,
                    start,
                    end: layout.width,
                });
            }
        }
        // The second Y axis title sits at the top right, clear of the first.
        if let Some(axis) = &self.y2
            && let Some(title) = &axis.title
        {
            let width = text_width(title);
            let start = layout.width.saturating_sub(width);
            let clear = placed[0].is_none_or(|left: Span| left.end < start);
            if width > 0 && width <= layout.width && clear {
                grid.text(i32::from(layout.x0 + start), 0, title, axis.style, None);
                placed[2] = Some(Span {
                    row: 0,
                    start,
                    end: layout.width,
                });
            }
        }
        placed
    }

    fn draw_legend(&self, grid: &mut Grid, layout: &Layout, titles: [Option<Span>; 3]) {
        let Some(legend) = self.legend else {
            return;
        };
        let entries: Vec<_> = self
            .datasets
            .iter()
            .enumerate()
            .filter_map(|(index, dataset)| Some((index, dataset, dataset.name.as_ref()?)))
            .collect();
        if entries.is_empty() {
            return;
        }
        // With a dataset on the second axis every entry names its axis, so
        // the binding reads without colour.
        let tagged = self.y2.is_some()
            && self
                .datasets
                .iter()
                .any(|dataset| dataset.axis == ChartAxisSide::Right);
        let tag = |dataset: &ChartDataset| match dataset.axis {
            ChartAxisSide::Left => " (L)",
            ChartAxisSide::Right => " (R)",
        };
        let inner = entries
            .iter()
            .map(|(_, dataset, name)| {
                2 + u32::from(text_width(name)) + if tagged { tag(dataset).len() as u32 } else { 0 }
            })
            .max()
            .unwrap_or(0);
        let (Ok(width), Ok(height)) = (u16::try_from(inner + 2), u16::try_from(entries.len() + 2))
        else {
            return;
        };
        if width > legend.width.resolve(layout.width)
            || height > legend.height.resolve(layout.height)
            || width > layout.width
            || height > layout.height
        {
            return;
        }
        use ChartLegendPosition::*;
        let x = match legend.position {
            TopLeft | Left | BottomLeft => 0,
            Top | Bottom => (layout.width - width) / 2,
            TopRight | Right | BottomRight => layout.width - width,
        };
        let mut y = match legend.position {
            TopLeft | Top | TopRight => 0,
            Left | Right => (layout.height - height) / 2,
            BottomLeft | Bottom | BottomRight => layout.height - height,
        };
        let covers = |y: u16| {
            titles.iter().flatten().any(|title| {
                (y..y + height).contains(&title.row) && title.start < x + width && x < title.end
            })
        };
        // A corner or edge legend steps one row inward to clear a title.
        if covers(y) {
            match legend.position {
                TopLeft | Top | TopRight => y += 1,
                BottomLeft | Bottom | BottomRight if y > 0 => y -= 1,
                _ => return,
            }
        }
        if y + height > layout.height || covers(y) {
            return;
        }
        let (left, top) = (layout.x0 + x, y);
        let (right, bottom) = (left + width - 1, top + height - 1);
        let border = TextStyle::default();
        for column in left..=right {
            for row in top..=bottom {
                let glyph = match (column, row) {
                    (c, r) if c == left && r == top => "┌",
                    (c, r) if c == right && r == top => "┐",
                    (c, r) if c == left && r == bottom => "└",
                    (c, r) if c == right && r == bottom => "┘",
                    (_, r) if r == top || r == bottom => "─",
                    (c, _) if c == left || c == right => "│",
                    _ => " ",
                };
                grid.glyph(column, row, glyph, border);
            }
        }
        for (offset, (index, dataset, name)) in entries.into_iter().enumerate() {
            let style = candlestick::legend_style(dataset, index);
            let mode = dataset.mode();
            let (columns, rows) = mode.resolution();
            let mut buffer = [0; 4];
            let glyph = mode.symbol((1 << (columns * rows)) - 1);
            let row = top + 1 + offset as u16;
            grid.glyph(left + 1, row, glyph.encode_utf8(&mut buffer), style);
            grid.text(
                i32::from(left + 3),
                row,
                name,
                TextStyle::default(),
                Some(style),
            );
            if tagged {
                let column = i32::from(left + 3 + text_width(name));
                grid.text(
                    column,
                    row,
                    &plain(tag(dataset)),
                    TextStyle::default(),
                    Some(style),
                );
            }
        }
    }
}

/// A one-row rectangle in plot coordinates.
#[derive(Clone, Copy)]
struct Span {
    row: u16,
    start: u16,
    end: u16,
}

/// The plot rectangle of a measured chart. The plot starts at the top row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlotArea {
    /// Left plot column.
    pub(crate) x0: u16,
    pub(crate) width: u16,
    pub(crate) height: u16,
}

pub(crate) struct Layout {
    /// Left plot column.
    pub(crate) x0: u16,
    /// Plot width and height. The plot always starts at the top row.
    pub(crate) width: u16,
    pub(crate) height: u16,
    gutter: u16,
    y_rule: Option<u16>,
    x_rule: Option<u16>,
    x_labels: Option<u16>,
    /// The second Y axis rule column and the label gutter right of it.
    pub(crate) y2_rule: Option<u16>,
    right_gutter: u16,
    /// Value ticks resolved for this size, when the axis has them.
    pub(crate) x_placed: Option<PlacedTicks>,
    pub(crate) y_placed: Option<PlacedTicks>,
    pub(crate) y2_placed: Option<PlacedTicks>,
}

impl Layout {
    fn plot(&self) -> PlotArea {
        PlotArea {
            x0: self.x0,
            width: self.width,
            height: self.height,
        }
    }

    /// Measure both axes before projecting. Labels give way before the plot.
    fn measure(chart: &ChartPresentation, columns: u16, rows: u16) -> Self {
        let x_ticks =
            chart.x.has_ticks() || box_plot::has_category_labels(chart, ChartOrientation::Vertical);
        let y_ticks = chart.y.has_ticks()
            || box_plot::has_category_labels(chart, ChartOrientation::Horizontal);
        let x_rule = x_ticks && rows >= 2;
        let x_labels = x_ticks && rows >= 3;
        let height = rows - u16::from(x_rule) - u16::from(x_labels);
        let y_rule = y_ticks && columns >= 2;
        let y_placed = chart.y.place(height, true);
        let y_labels = match &y_placed {
            Some(placed) => placed_width(placed),
            None if y_ticks => chart
                .y
                .ticks
                .iter()
                .map(text_width)
                .max()
                .unwrap_or(0)
                .max(box_plot::category_label_width(chart)),
            None => 0,
        };
        let overhang = chart
            .x
            .ticks
            .first()
            .filter(|_| x_labels)
            .map_or(0, |tick| {
                let width = text_width(tick);
                match chart.x.alignment {
                    ChartAlignment::Start => 0,
                    ChartAlignment::Center => width.saturating_sub(1) / 2,
                    ChartAlignment::End => width.saturating_sub(1),
                }
            })
            .saturating_sub(u16::from(y_rule));
        let gutter = y_labels
            .max(overhang)
            .min(columns / 3)
            .min(columns - u16::from(y_rule) - 1);
        let x0 = gutter + u16::from(y_rule);
        // The second Y axis takes its rule and labels from the right, and
        // only while at least one plot column remains.
        let y2 = chart.y2.as_ref().filter(|axis| axis.has_ticks());
        let y2_placed = y2.and_then(|axis| axis.place(height, true));
        let remaining = columns - x0;
        let y2_rule = y2.is_some() && remaining >= 2;
        let right_gutter = match (&y2_placed, y2) {
            _ if !y2_rule => 0,
            (Some(placed), _) => placed_width(placed),
            (None, Some(axis)) => axis.ticks.iter().map(text_width).max().unwrap_or(0),
            (None, None) => 0,
        }
        .min(columns / 3)
        .min(remaining.saturating_sub(2));
        let width = remaining - u16::from(y2_rule) - right_gutter;
        let x_placed = chart.x.place(width, false);
        Self {
            x0,
            width,
            height,
            gutter,
            y_rule: y_rule.then_some(gutter),
            x_rule: x_rule.then_some(height),
            x_labels: x_labels.then_some(height + 1),
            y2_rule: y2_rule.then_some(x0 + width),
            right_gutter,
            x_placed,
            y_placed,
            y2_placed,
        }
    }
}

/// The widest label of resolved value ticks.
fn placed_width(placed: &PlacedTicks) -> u16 {
    placed
        .major
        .iter()
        .map(|tick| str_width(&tick.label))
        .max()
        .unwrap_or(0)
}

pub(crate) fn str_width(text: &str) -> u16 {
    crate::text::clusters(text)
        .map(|(_, cluster)| grapheme_width(cluster))
        .fold(0, u16::saturating_add)
}

/// The cell offset of a normalized position across `cells`.
pub(crate) fn cell_offset(position: f64, cells: u16) -> i32 {
    (position * f64::from(cells.saturating_sub(1))).round() as i32
}

impl ChartPresentation {
    /// Draw value ticks on the X and Y rules, both kinds of second-axis
    /// ticks, and the tick marks on the rules. Light marks only, unless
    /// minor ticks are present: then majors are heavy and minors light.
    fn draw_value_ticks(&self, grid: &mut Grid, layout: &Layout) {
        let (x0, width, height) = (layout.x0, layout.width, layout.height);
        let row_of = |position: f64| (i32::from(height) - 1 - cell_offset(position, height)) as u16;
        let marks = |placed: &PlacedTicks, light: &'static str, heavy: &'static str| {
            if placed.minor.is_empty() {
                (light, light)
            } else {
                (heavy, light)
            }
        };
        if let (Some(placed), Some(column)) = (&layout.y_placed, layout.y_rule) {
            let (major, minor) = marks(placed, "┤", "┥");
            for &position in &placed.minor {
                grid.glyph(column, row_of(position), minor, self.y.style);
            }
            let mut used = BTreeSet::new();
            for tick in &placed.major {
                let row = row_of(tick.position);
                grid.glyph(column, row, major, self.y.style);
                let label = str_width(&tick.label);
                if label == 0 || label > layout.gutter || !used.insert(row) {
                    continue;
                }
                let start = match self.y.alignment {
                    ChartAlignment::Start => 0,
                    ChartAlignment::Center => (layout.gutter - label) / 2,
                    ChartAlignment::End => layout.gutter - label,
                };
                grid.text(
                    i32::from(start),
                    row,
                    &plain(&tick.label),
                    self.y.style,
                    None,
                );
            }
        }
        if let (Some(axis), Some(column)) = (&self.y2, layout.y2_rule) {
            for row in 0..height {
                grid.glyph(column, row, "│", axis.style);
            }
            let gutter = layout.right_gutter;
            let start_of = |label: u16| {
                i32::from(column + 1)
                    + i32::from(match axis.alignment {
                        ChartAlignment::Start => 0,
                        ChartAlignment::Center => (gutter - label) / 2,
                        ChartAlignment::End => gutter - label,
                    })
            };
            let mut used = BTreeSet::new();
            if let Some(placed) = &layout.y2_placed {
                let (major, minor) = marks(placed, "├", "┝");
                for &position in &placed.minor {
                    grid.glyph(column, row_of(position), minor, axis.style);
                }
                for tick in &placed.major {
                    let row = row_of(tick.position);
                    grid.glyph(column, row, major, axis.style);
                    let label = str_width(&tick.label);
                    if label == 0 || label > gutter || !used.insert(row) {
                        continue;
                    }
                    grid.text(start_of(label), row, &plain(&tick.label), axis.style, None);
                }
            } else {
                let count = axis.ticks.len();
                for (index, tick) in axis.ticks.iter().enumerate() {
                    let label = text_width(tick);
                    let row = (i32::from(height) - 1 - tick_offset(index, count, height)) as u16;
                    if label == 0 || label > gutter || !used.insert(row) {
                        continue;
                    }
                    grid.text(start_of(label), row, tick, axis.style, None);
                }
            }
        }
        if let Some(placed) = &layout.x_placed {
            if let Some(row) = layout.x_rule {
                let (major, minor) = marks(placed, "┬", "┰");
                for &position in &placed.minor {
                    grid.glyph(
                        x0 + cell_offset(position, width) as u16,
                        row,
                        minor,
                        self.x.style,
                    );
                }
                for tick in &placed.major {
                    let column = x0 + cell_offset(tick.position, width) as u16;
                    grid.glyph(column, row, major, self.x.style);
                }
            }
            if let Some(row) = layout.x_labels {
                let mut end = None;
                for tick in &placed.major {
                    let label = str_width(&tick.label);
                    if label == 0 || label > grid.width {
                        continue;
                    }
                    let anchor = i32::from(x0) + cell_offset(tick.position, width);
                    let lead = match self.x.alignment {
                        ChartAlignment::Start => 0,
                        ChartAlignment::Center => (i32::from(label) - 1) / 2,
                        ChartAlignment::End => i32::from(label) - 1,
                    };
                    let start = (anchor - lead).clamp(0, i32::from(grid.width - label));
                    if end.is_some_and(|end| start <= end) {
                        continue;
                    }
                    grid.text(start, row, &plain(&tick.label), self.x.style, None);
                    end = Some(start + i32::from(label));
                }
            }
        }
    }
}

pub(crate) fn plain(text: &str) -> AttributedRichText {
    crate::RichText::plain(text).into()
}

/// The offset of tick `index` of `count` across `cells`, rounded to nearest.
fn tick_offset(index: usize, count: usize, cells: u16) -> i32 {
    if count < 2 {
        return 0;
    }
    let span = (count - 1) as u64;
    let scaled = (2 * index as u64 * u64::from(cells - 1) + span) / (2 * span);
    scaled as i32
}

/// Normalized coordinates stay finite for any finite sample and range.
const NORMALIZED_LIMIT: f64 = 1e300;

/// Clip a segment to `[0, limit]` in plot space before rasterizing.
fn clip(
    (x, y): (f64, f64),
    (end_x, end_y): (f64, f64),
    (width, height): (f64, f64),
) -> Option<((i32, i32), (i32, i32))> {
    let (dx, dy) = (end_x - x, end_y - y);
    let (mut lower, mut upper) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, x), (dx, width - x), (-dy, y), (dy, height - y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            lower = lower.max(q / p);
        } else {
            upper = upper.min(q / p);
        }
    }
    if lower > upper {
        return None;
    }
    let at = |t: f64| {
        (
            (x + dx * t).clamp(0.0, width).round() as i32,
            (y + dy * t).clamp(0.0, height).round() as i32,
        )
    };
    Some((at(lower), at(upper)))
}

fn dataset_style(dataset: &ChartDataset, index: usize) -> TextStyle {
    dataset
        .style
        .unwrap_or_else(|| crate::chart::plot_style(index))
}

pub(crate) fn printable(text: &AttributedRichText) -> bool {
    text.as_text()
        .spans
        .iter()
        .all(|span| !span.text.chars().any(char::is_control))
}

/// The cells of one cluster under the active width profile.
fn grapheme_width(grapheme: &str) -> u16 {
    crate::cell_plot::cluster_cells(grapheme)
}

pub(crate) fn text_width(text: &AttributedRichText) -> u16 {
    text.as_text()
        .spans
        .iter()
        .flat_map(|span| crate::text::clusters(&span.text))
        .map(|(_, cluster)| grapheme_width(cluster))
        .fold(0, u16::saturating_add)
}

fn overlay(base: TextStyle, top: TextStyle) -> TextStyle {
    TextStyle {
        foreground: top.foreground.or(base.foreground),
        background: top.background.or(base.background),
        bold: top.bold.or(base.bold),
    }
}

#[derive(Clone)]
enum Cell {
    Glyph {
        text: String,
        width: u16,
        style: TextStyle,
        attributes: TextAttributeOverrides,
    },
    Continuation,
}

/// A cell grid that keeps grapheme widths and span attributes.
pub(crate) struct Grid {
    pub(crate) width: u16,
    pub(crate) height: u16,
    cells: BTreeMap<(u16, u16), Cell>,
}

impl Grid {
    fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: BTreeMap::new(),
        }
    }

    /// Whether a cell holds nothing or a space.
    pub(crate) fn is_blank(&self, column: u16, row: u16) -> bool {
        match self.cells.get(&(row, column)) {
            None => true,
            Some(Cell::Glyph { text, .. }) => text == " ",
            Some(Cell::Continuation) => false,
        }
    }

    /// Write a one-cell glyph with text attributes.
    pub(crate) fn styled_glyph(
        &mut self,
        column: u16,
        row: u16,
        text: &str,
        style: TextStyle,
        attributes: TextAttributeOverrides,
    ) {
        self.put(i32::from(column), row, text, 1, style, attributes);
    }

    /// Layer `style` and `attributes` over the cell's current paint, keeping
    /// its glyph. An empty cell becomes a styled space.
    pub(crate) fn layer(
        &mut self,
        column: u16,
        row: u16,
        style: TextStyle,
        attributes: TextAttributeOverrides,
    ) {
        if row >= self.height || column >= self.width {
            return;
        }
        match self.cells.get_mut(&(row, column)) {
            Some(Cell::Glyph {
                style: current,
                attributes: own,
                ..
            }) => {
                let layered =
                    crate::parts::PartStyle { style, attributes }.over(crate::parts::PartStyle {
                        style: *current,
                        attributes: *own,
                    });
                *current = layered.style;
                *own = layered.attributes;
            }
            Some(Cell::Continuation) => {}
            None => self.styled_glyph(column, row, " ", style, attributes),
        }
    }

    /// Write a one-cell glyph that keeps the background of the cell it
    /// covers when its own style has none, such as data over a band.
    pub(crate) fn glyph_over(&mut self, column: u16, row: u16, text: &str, mut style: TextStyle) {
        if style.background.is_none()
            && let Some(Cell::Glyph { style: under, .. }) = self.cells.get(&(row, column))
        {
            style.background = under.background;
        }
        self.glyph(column, row, text, style);
    }

    pub(crate) fn glyph(&mut self, column: u16, row: u16, text: &str, style: TextStyle) {
        self.put(
            i32::from(column),
            row,
            text,
            1,
            style,
            TextAttributeOverrides::default(),
        );
    }

    /// Write a grapheme only when it fits, clearing any wide glyph it splits.
    pub(crate) fn put(
        &mut self,
        column: i32,
        row: u16,
        text: &str,
        width: u16,
        style: TextStyle,
        attributes: TextAttributeOverrides,
    ) {
        let Ok(column) = u16::try_from(column) else {
            return;
        };
        if row >= self.height || u32::from(column) + u32::from(width) > u32::from(self.width) {
            return;
        }
        let covered = column..column + width;
        for cell in covered.clone() {
            let glyph = match self.cells.get(&(row, cell)) {
                Some(Cell::Continuation) => true,
                Some(Cell::Glyph { width, .. }) => *width > 1,
                _ => false,
            };
            if glyph {
                // Blank the parts of the glyph this write does not cover.
                let mut start = cell;
                while start > 0 && matches!(self.cells.get(&(row, start)), Some(Cell::Continuation))
                {
                    start -= 1;
                }
                let span = match self.cells.get(&(row, start)) {
                    Some(Cell::Glyph { width, .. }) => (*width).max(1),
                    _ => 1,
                };
                for part in start..start.saturating_add(span).max(cell + 1) {
                    if !covered.contains(&part) {
                        self.blank(part, row);
                    }
                }
            }
        }
        self.cells.insert(
            (row, column),
            Cell::Glyph {
                text: text.to_owned(),
                width,
                style,
                attributes,
            },
        );
        for continuation in 1..width {
            self.cells
                .insert((row, column + continuation), Cell::Continuation);
        }
    }

    fn blank(&mut self, column: u16, row: u16) {
        if let Some(cell) = self.cells.get_mut(&(row, column)) {
            *cell = Cell::Glyph {
                text: " ".to_owned(),
                width: 1,
                style: TextStyle::default(),
                attributes: TextAttributeOverrides::default(),
            };
        }
    }

    /// Write attributed text from `column`, layering the span styles over
    /// `base` and then `top` over each span.
    pub(crate) fn text(
        &mut self,
        mut column: i32,
        row: u16,
        text: &AttributedRichText,
        base: TextStyle,
        top: Option<TextStyle>,
    ) {
        for span in text.clone().into_spans() {
            let mut style = overlay(base, span.span.style);
            if let Some(top) = top {
                style = overlay(style, top);
            }
            for (_, grapheme) in crate::text::clusters(&span.span.text) {
                let width = grapheme_width(grapheme);
                if width == 0 {
                    continue;
                }
                self.put(column, row, grapheme, width, style, span.attributes);
                column += i32::from(width);
            }
        }
    }

    /// Write attributed text over a part style: each span keeps its own
    /// fields and inherits the rest from `paint`.
    pub(crate) fn text_painted(
        &mut self,
        mut column: i32,
        row: u16,
        text: &AttributedRichText,
        paint: crate::parts::PartStyle,
    ) {
        for span in text.clone().into_spans() {
            let own = crate::parts::PartStyle {
                style: span.span.style,
                attributes: span.attributes,
            }
            .over(paint);
            for (_, grapheme) in crate::text::clusters(&span.span.text) {
                let width = grapheme_width(grapheme);
                if width == 0 {
                    continue;
                }
                self.put(column, row, grapheme, width, own.style, own.attributes);
                column += i32::from(width);
            }
        }
    }

    /// The background of the cell at a position, if any.
    pub(crate) fn background_at(&self, column: u16, row: u16) -> Option<Color> {
        match self.cells.get(&(row, column)) {
            Some(Cell::Glyph { style, .. }) => style.background,
            _ => None,
        }
    }

    fn into_text(self) -> AttributedRichText {
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        let mut cursor = (0, 0);
        for ((row, column), cell) in self.cells {
            let Cell::Glyph {
                text,
                width,
                style,
                attributes,
            } = cell
            else {
                continue;
            };
            if row > cursor.0 {
                spans.push(TextSpan::plain("\n".repeat(usize::from(row - cursor.0))).into());
                cursor = (row, 0);
            }
            if column > cursor.1 {
                spans.push(TextSpan::plain(" ".repeat(usize::from(column - cursor.1))).into());
            }
            spans.push(AttributedTextSpan {
                span: TextSpan::plain(text).styled(style),
                attributes,
            });
            cursor.1 = column + width;
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(self.height))
    }
}
