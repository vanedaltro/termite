//! Opt-in chart presentation with tick labels, overlay legends and
//! fractional datasets.
//!
//! The legacy [`crate::Chart`] keeps its integer document shape. This
//! presentation measures both axes before projecting, keeps one plot
//! rectangle for every dataset, and draws the legend as an overlay so its
//! visibility never moves the plotted data.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, MarkerMode, TextAlign, TextAttributeOverrides,
    TextOverflow, TextSpan, TextStyle,
    raster::{MarkerRaster, line_points},
};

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
#[derive(Debug, Clone, PartialEq)]
pub struct ChartAxis {
    pub min: f64,
    pub max: f64,
    pub title: Option<AttributedRichText>,
    /// Tick labels from the minimum to the maximum. An empty list leaves
    /// the axis gutter and rule absent.
    pub ticks: Vec<AttributedRichText>,
    pub alignment: ChartAlignment,
    /// Applied to the axis rule and beneath the title and tick spans.
    pub style: TextStyle,
}

impl Eq for ChartAxis {}

impl ChartAxis {
    pub fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            title: None,
            ticks: Vec::new(),
            alignment: ChartAlignment::Start,
            style: TextStyle::default(),
        }
    }

    pub fn with_title(mut self, title: impl Into<AttributedRichText>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_ticks<T: Into<AttributedRichText>>(
        mut self,
        ticks: impl IntoIterator<Item = T>,
    ) -> Self {
        self.ticks = ticks.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_alignment(mut self, alignment: ChartAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    fn valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min < self.max
            && self.title.iter().chain(&self.ticks).all(printable)
    }

    fn contains(&self, value: f64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    /// Normalize against the ordered range so the bounds map to 0 and 1.
    /// Halving first keeps the extremes of `f64` finite.
    fn normalize(&self, value: f64) -> f64 {
        let span = self.max / 2.0 - self.min / 2.0;
        ((value / 2.0 - self.min / 2.0) / span).clamp(-NORMALIZED_LIMIT, NORMALIZED_LIMIT)
    }

    fn project(&self, value: f64, cells: i32) -> f64 {
        self.normalize(value) * f64::from(cells - 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartDatasetKind {
    Line,
    Scatter,
    Bar,
    /// A line filled towards the dataset's Y baseline.
    Area,
}

/// One dataset of a [`ChartPresentation`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChartDataset {
    /// Named datasets appear in the legend. An empty name keeps a legend
    /// row with only the marker, while an absent name omits the dataset.
    pub name: Option<AttributedRichText>,
    pub kind: ChartDatasetKind,
    pub points: Vec<(f64, f64)>,
    /// Replaces the palette color when present. It is applied over each
    /// separately styled span of the legend name.
    pub style: Option<TextStyle>,
    /// A named marker mode. Without one the dataset uses its kind's cell glyph.
    pub marker: Option<MarkerMode>,
    /// The Y value towards which bars and areas extend.
    pub baseline: f64,
}

impl Eq for ChartDataset {}

impl ChartDataset {
    pub fn new(kind: ChartDatasetKind, points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        Self {
            name: None,
            kind,
            points: points.into_iter().collect(),
            style: None,
            marker: None,
            baseline: 0.0,
        }
    }

    pub fn with_name(mut self, name: impl Into<AttributedRichText>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn with_marker(mut self, marker: MarkerMode) -> Self {
        self.marker = Some(marker);
        self
    }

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
    }

    fn mode(&self) -> MarkerMode {
        self.marker.unwrap_or(MarkerMode::Custom(match self.kind {
            ChartDatasetKind::Line => '·',
            ChartDatasetKind::Scatter => '●',
            ChartDatasetKind::Bar | ChartDatasetKind::Area => '█',
        }))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartLegendPosition {
    TopLeft,
    Top,
    #[default]
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

/// The largest legend dimension that remains visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChartLegendLimit {
    Cells(u16),
    /// A fraction of the plot dimension from zero to one.
    Fraction(f64),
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChartLegend {
    pub position: ChartLegendPosition,
    pub width: ChartLegendLimit,
    pub height: ChartLegendLimit,
}

impl ChartLegend {
    pub fn new(position: ChartLegendPosition) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub fn with_width(mut self, width: ChartLegendLimit) -> Self {
        self.width = width;
        self
    }

    pub fn with_height(mut self, height: ChartLegendLimit) -> Self {
        self.height = height;
        self
    }
}

/// A chart with measured tick labels, an overlay legend and fractional data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartPresentation {
    pub rows: u16,
    pub x: ChartAxis,
    pub y: ChartAxis,
    pub datasets: Vec<ChartDataset>,
    /// `None` hides the legend explicitly.
    pub legend: Option<ChartLegend>,
    /// Rolling-buffer and sliding-axis policy for live series (ABI 1.132).
    pub live: Option<crate::ChartLive>,
}

impl ChartPresentation {
    pub fn new(rows: u16, x: ChartAxis, y: ChartAxis) -> Self {
        Self {
            rows,
            x,
            y,
            datasets: Vec::new(),
            legend: Some(ChartLegend::default()),
            live: None,
        }
    }

    pub fn with_dataset(mut self, dataset: ChartDataset) -> Self {
        self.datasets.push(dataset);
        self
    }

    pub fn with_legend(mut self, legend: ChartLegend) -> Self {
        self.legend = Some(legend);
        self
    }

    pub fn without_legend(mut self) -> Self {
        self.legend = None;
        self
    }

    pub fn valid(&self) -> bool {
        self.rows > 0
            && self.x.valid()
            && self.y.valid()
            && self.datasets.iter().all(ChartDataset::valid)
            && self
                .legend
                .is_none_or(|legend| legend.width.valid() && legend.height.valid())
            && self.live.is_none_or(|live| live.valid())
    }

    /// Render into `columns` by `height` cells, limited to `rows`.
    pub fn display(&self, columns: u16, height: u16) -> AttributedRichText {
        self.display_with(columns, height, |_, _| {})
    }

    /// Render like [`Self::display`], then let `overlay` draw over the
    /// finished grid inside the plot rectangle. Interactive charts draw
    /// their crosshair, tooltip and selection through this hook.
    pub(crate) fn display_with(
        &self,
        columns: u16,
        height: u16,
        overlay: impl FnOnce(&mut Grid, PlotArea),
    ) -> AttributedRichText {
        let height = height.min(self.rows);
        let mut grid = Grid::new(columns, height);
        if columns == 0 || height == 0 || !self.valid() {
            return grid.into_text();
        }
        // A live chart paints a copy with its followed axis and time ticks.
        if let Some(view) = self.live_view() {
            return view.display_with(columns, height, overlay);
        }
        let layout = Layout::measure(self, columns, height);
        self.draw_axes(&mut grid, &layout);
        self.draw_datasets(&mut grid, &layout);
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
        }
        if let Some(row) = layout.x_labels {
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
        if layout.gutter > 0 {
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
            let style = dataset_style(dataset, index);
            let mode = dataset.mode();
            let size = plot.resolution(mode);
            let mut draw = |x, y| plot.point(x, y, mode, style);
            self.plot_dataset(dataset, size, &mut draw);
        }
        for (column, row, glyph, style) in plot.into_points() {
            let mut buffer = [0; 4];
            grid.glyph(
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
        }
    }

    /// Split a data segment at midpoints until each piece that meets the
    /// plot is short enough to clip precisely in plot space. Midpoints stay
    /// on the segment within the precision of the supplied samples.
    fn reduce(&self, from: (f64, f64), to: (f64, f64)) -> Vec<((f64, f64), (f64, f64))> {
        const SHORT: f64 = 1024.0;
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
            if short || middle == a || middle == b {
                pieces.push((a, b));
                continue;
            }
            pending.push((middle, b));
            pending.push((a, middle));
        }
        pieces
    }

    /// Draw titles inside the plot and return their occupied rectangles.
    fn draw_titles(&self, grid: &mut Grid, layout: &Layout) -> [Option<Span>; 2] {
        let mut placed = [None, None];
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
        placed
    }

    fn draw_legend(&self, grid: &mut Grid, layout: &Layout, titles: [Option<Span>; 2]) {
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
        let inner = entries
            .iter()
            .map(|(_, _, name)| 2 + u32::from(text_width(name)))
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
            let style = dataset_style(dataset, index);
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

struct Layout {
    /// Left plot column.
    x0: u16,
    /// Plot width and height. The plot always starts at the top row.
    width: u16,
    height: u16,
    gutter: u16,
    y_rule: Option<u16>,
    x_rule: Option<u16>,
    x_labels: Option<u16>,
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
        let x_ticks = !chart.x.ticks.is_empty();
        let y_ticks = !chart.y.ticks.is_empty();
        let x_rule = x_ticks && rows >= 2;
        let x_labels = x_ticks && rows >= 3;
        let height = rows - u16::from(x_rule) - u16::from(x_labels);
        let y_rule = y_ticks && columns >= 2;
        let y_labels = if y_ticks {
            chart.y.ticks.iter().map(text_width).max().unwrap_or(0)
        } else {
            0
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
        Self {
            x0,
            width: columns - x0,
            height,
            gutter,
            y_rule: y_rule.then_some(gutter),
            x_rule: x_rule.then_some(height),
            x_labels: x_labels.then_some(height + 1),
        }
    }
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

fn printable(text: &AttributedRichText) -> bool {
    text.as_text()
        .spans
        .iter()
        .all(|span| !span.text.chars().any(char::is_control))
}

fn grapheme_width(grapheme: &str) -> u16 {
    grapheme.width().min(2) as u16
}

fn text_width(text: &AttributedRichText) -> u16 {
    text.as_text()
        .spans
        .iter()
        .flat_map(|span| span.text.graphemes(true))
        .map(grapheme_width)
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
    width: u16,
    height: u16,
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
    fn put(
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
        for covered in column..column + width {
            match self.cells.get(&(row, covered)) {
                Some(Cell::Continuation) if covered > 0 => self.blank(covered - 1, row),
                Some(Cell::Glyph { width: 2, .. }) => self.blank(covered + 1, row),
                _ => {}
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
        if width == 2 {
            self.cells.insert((row, column + 1), Cell::Continuation);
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
            for grapheme in span.span.text.graphemes(true) {
                let width = grapheme_width(grapheme);
                if width == 0 {
                    continue;
                }
                self.put(column, row, grapheme, width, style, span.attributes);
                column += i32::from(width);
            }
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
