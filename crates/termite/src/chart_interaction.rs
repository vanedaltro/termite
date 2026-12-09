//! Opt-in chart interaction: a crosshair with a tooltip, and zoom and pan.
//!
//! An [`InteractiveChart`] wraps a [`ChartPresentation`] with interaction
//! options and the user's state: the current view range, the data point
//! under the crosshair, and an active drag. Without interaction a chart
//! presentation renders exactly as before; with interaction and the full
//! view it renders the same cells until a crosshair, tooltip or selection
//! is drawn over it.

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, ChartAxis, ChartPresentation, Error, InteractionInput, Invalidation, Key,
    KeyPhase, KeySymbol, PointerButton, PointerKind, Rect, Session, TextAttributeOverrides,
    TextSpan, TextStyle, ViewError, Widget, WidgetOutcome,
    chart_presentation::{Grid, PlotArea},
    parts::{Part, PartStyle, WidgetParts},
};

/// Which guide lines follow the chart cursor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartCrosshair {
    /// No guide lines. The cursor point and tooltip still show.
    None,
    /// A vertical guide through the cursor point.
    #[default]
    Vertical,
    /// Vertical and horizontal guides crossing at the cursor point.
    Both,
}

/// The axes that zoom and pan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartZoom {
    /// The view stays at the authored range.
    None,
    /// Only the X axis zooms and pans.
    #[default]
    X,
    /// Only the Y axis zooms and pans.
    Y,
    /// Both axes zoom and pan.
    Both,
}

impl ChartZoom {
    fn x(self) -> bool {
        matches!(self, Self::X | Self::Both)
    }

    fn y(self) -> bool {
        matches!(self, Self::Y | Self::Both)
    }
}

/// What a left-button drag over the plot does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartDrag {
    /// A drag does nothing.
    None,
    /// Move the view with the pointer.
    #[default]
    Pan,
    /// Select a range and zoom to it on release.
    Select,
}

/// Interaction options for a chart presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartInteraction {
    /// Which guide lines follow the cursor.
    pub crosshair: ChartCrosshair,
    /// Show a tooltip with the cursor X and each dataset's nearest value.
    pub tooltip: bool,
    /// Which axes zoom and pan.
    pub zoom: ChartZoom,
    /// What a left-button drag does.
    pub drag: ChartDrag,
    /// The largest magnification. The view never spans less than the
    /// authored range divided by this factor. At least 1.
    pub max_zoom: f64,
}

impl Eq for ChartInteraction {}

impl Default for ChartInteraction {
    fn default() -> Self {
        Self {
            crosshair: ChartCrosshair::Vertical,
            tooltip: true,
            zoom: ChartZoom::X,
            drag: ChartDrag::Pan,
            max_zoom: DEFAULT_MAX_ZOOM,
        }
    }
}

impl ChartInteraction {
    /// The default interaction: a vertical crosshair, a tooltip, X zoom and drag to pan.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set which guide lines follow the cursor.
    pub fn with_crosshair(mut self, crosshair: ChartCrosshair) -> Self {
        self.crosshair = crosshair;
        self
    }

    /// Show or hide the tooltip.
    pub fn with_tooltip(mut self, tooltip: bool) -> Self {
        self.tooltip = tooltip;
        self
    }

    /// Set which axes zoom and pan.
    pub fn with_zoom(mut self, zoom: ChartZoom) -> Self {
        self.zoom = zoom;
        self
    }

    /// Set what a left-button drag does.
    pub fn with_drag(mut self, drag: ChartDrag) -> Self {
        self.drag = drag;
        self
    }

    /// Set the largest magnification; at least 1.
    pub fn with_max_zoom(mut self, max_zoom: f64) -> Self {
        self.max_zoom = max_zoom;
        self
    }

    pub(crate) fn valid(&self) -> bool {
        self.max_zoom.is_finite() && self.max_zoom >= 1.0
    }

    fn tracks_cursor(&self) -> bool {
        self.crosshair != ChartCrosshair::None || self.tooltip
    }
}

/// The default largest magnification.
pub const DEFAULT_MAX_ZOOM: f64 = 64.0;

/// Each zoom step scales the view span by this factor.
const ZOOM_STEP: f64 = 0.75;

/// Keyboard pans move the view by this fraction of its span.
const PAN_FRACTION: f64 = 0.25;

/// A visible data range of an interactive chart.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartView {
    /// The smallest visible X value.
    pub x_min: f64,
    /// The largest visible X value.
    pub x_max: f64,
    /// The smallest visible Y value.
    pub y_min: f64,
    /// The largest visible Y value.
    pub y_max: f64,
}

impl Eq for ChartView {}

impl ChartView {
    /// A view of `x_min..x_max` by `y_min..y_max`.
    pub fn new(x_min: f64, x_max: f64, y_min: f64, y_max: f64) -> Self {
        Self {
            x_min,
            x_max,
            y_min,
            y_max,
        }
    }

    pub(crate) fn valid(&self) -> bool {
        [self.x_min, self.x_max, self.y_min, self.y_max]
            .iter()
            .all(|value| value.is_finite())
            && self.x_min < self.x_max
            && self.y_min < self.y_max
    }

    fn of(chart: &ChartPresentation) -> Self {
        Self::new(chart.x.min, chart.x.max, chart.y.min, chart.y.max)
    }
}

/// The data point under an interactive chart's crosshair.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ChartCursor {
    /// The dataset index.
    pub series: usize,
    /// The point index within the dataset.
    pub index: usize,
    /// The point's X value.
    pub x: f64,
    /// The point's Y value.
    pub y: f64,
}

impl Eq for ChartCursor {}

/// The interaction state an interactive chart reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChartInteractionState {
    /// The visible range.
    pub view: ChartView,
    /// The authored range the view zooms within.
    pub home: ChartView,
    /// Whether the view differs from the authored range.
    pub zoomed: bool,
    /// The data point under the crosshair, if any.
    pub cursor: Option<ChartCursor>,
    /// Whether a pan or selection drag is in progress.
    pub dragging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    /// Plot cell of the press.
    origin: (i32, i32),
    /// Plot cell of the latest pointer report.
    current: (i32, i32),
    /// The view at the press.
    view: ChartView,
}

/// A chart presentation with a crosshair, tooltip, zoom and pan.
#[derive(Debug, Clone, PartialEq)]
pub struct InteractiveChart {
    /// The chart.
    pub chart: ChartPresentation,
    /// The interaction options.
    pub interaction: ChartInteraction,
    view: ChartView,
    cursor: Option<(usize, usize)>,
    drag: Option<Drag>,
}

impl Eq for InteractiveChart {}

/// What one input did to an interactive chart.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChartResponse {
    pub(crate) handled: bool,
    pub(crate) cursor: bool,
    pub(crate) view: bool,
    pub(crate) repaint: bool,
    /// `Some(true)` starts a pointer capture, `Some(false)` ends it.
    pub(crate) capture: Option<bool>,
    pub(crate) focus: bool,
}

impl InteractiveChart {
    /// An interactive chart that starts at the chart's authored range.
    ///
    /// ```
    /// use termite::{ChartAxis, ChartDataset, ChartDatasetKind, ChartInteraction, ChartPresentation, InteractiveChart};
    ///
    /// let chart = ChartPresentation::new(8, ChartAxis::new(0.0, 10.0), ChartAxis::new(0.0, 5.0))
    ///     .with_dataset(ChartDataset::new(ChartDatasetKind::Line, [(0.0, 1.0), (10.0, 4.0)]));
    /// let chart = InteractiveChart::new(chart, ChartInteraction::new());
    /// assert!(!chart.zoomed());
    /// assert_eq!(chart.view().x_max, 10.0);
    /// ```
    pub fn new(chart: ChartPresentation, interaction: ChartInteraction) -> Self {
        let view = ChartView::of(&chart);
        Self {
            chart,
            interaction,
            view,
            cursor: None,
            drag: None,
        }
    }

    /// Interaction zooms and pans the authored range, so a chart with a
    /// rolling [`crate::ChartLive`] policy, whose X axis follows its data,
    /// cannot also be interactive.
    pub(crate) fn valid(&self) -> bool {
        self.chart.valid() && self.chart.live.is_none() && self.interaction.valid()
    }

    pub(crate) fn rows(&self) -> u16 {
        self.chart.rows
    }

    /// The authored range.
    pub fn home(&self) -> ChartView {
        ChartView::of(&self.chart)
    }

    /// The visible range.
    pub fn view(&self) -> ChartView {
        self.view
    }

    /// Whether the view differs from the authored range.
    pub fn zoomed(&self) -> bool {
        self.view != self.home()
    }

    /// The data point under the crosshair, if any.
    pub fn cursor(&self) -> Option<ChartCursor> {
        let (series, index) = self.cursor?;
        let &(x, y) = self.chart.datasets.get(series)?.points.get(index)?;
        Some(ChartCursor {
            series,
            index,
            x,
            y,
        })
    }

    /// The view, cursor and drag state.
    pub fn state(&self) -> ChartInteractionState {
        ChartInteractionState {
            view: self.view,
            home: self.home(),
            zoomed: self.zoomed(),
            cursor: self.cursor(),
            dragging: self.drag.is_some(),
        }
    }

    /// Set the view, clamped to the authored range and the zoom limit, or
    /// restore the authored range with `None`. Returns whether it changed.
    pub fn set_view(&mut self, view: Option<ChartView>) -> bool {
        let next = view.map_or_else(|| self.home(), |view| self.clamp(view));
        let changed = next != self.view;
        self.view = next;
        changed
    }

    /// Keep the user's view and cursor across keyed resubmission.
    pub(crate) fn retain(&mut self, old: &Self) {
        // An unzoomed chart follows its new authored range, so live data
        // that extends the range stays in view.
        if old.zoomed() {
            self.view = self.clamp(old.view);
        }
        self.cursor = old.cursor.filter(|&(series, index)| {
            self.chart
                .datasets
                .get(series)
                .is_some_and(|dataset| index < dataset.points.len())
        });
        self.drag = old.drag;
    }

    fn clamp(&self, view: ChartView) -> ChartView {
        let home = self.home();
        let limit = self.interaction.max_zoom;
        let (x_min, x_max) = clamp_axis((view.x_min, view.x_max), (home.x_min, home.x_max), limit);
        let (y_min, y_max) = clamp_axis((view.y_min, view.y_max), (home.y_min, home.y_max), limit);
        let clamped = ChartView::new(x_min, x_max, y_min, y_max);
        if clamped.valid() { clamped } else { self.view }
    }

    /// The presentation drawn for the current view. Tick labels are
    /// regenerated as evenly spaced values while an axis is zoomed.
    pub(crate) fn presentation(&self) -> ChartPresentation {
        let mut chart = self.chart.clone();
        self.apply_view(&mut chart);
        chart
    }

    /// The presentation's axes for the current view, without datasets.
    fn layout_presentation(&self) -> ChartPresentation {
        let mut chart = ChartPresentation {
            rows: self.chart.rows,
            x: self.chart.x.clone(),
            y: self.chart.y.clone(),
            datasets: Vec::new(),
            legend: None,
            live: None,
            // The right axis takes gutter columns, so it shapes the plot.
            y2: self.chart.y2.clone(),
            annotations: Vec::new(),
        };
        self.apply_view(&mut chart);
        chart
    }

    fn apply_view(&self, chart: &mut ChartPresentation) {
        let view = self.view;
        retick(&mut chart.x, view.x_min, view.x_max);
        retick(&mut chart.y, view.y_min, view.y_max);
    }

    /// Render for `columns` by `height` cells. `show_cursor` draws the
    /// crosshair and tooltip; the owner shows them while focused or hovered.
    pub(crate) fn display(
        &self,
        columns: u16,
        height: u16,
        show_cursor: bool,
        parts: Option<&WidgetParts>,
    ) -> AttributedRichText {
        let chart = self.presentation();
        let cursor = self.cursor().filter(|_| show_cursor);
        let selection = self
            .drag
            .filter(|_| self.interaction.drag == ChartDrag::Select);
        chart.display_with(columns, height, parts, |grid, plot| {
            let part = |part| parts.and_then(|parts| parts.get(part));
            if let Some(cursor) = cursor {
                self.draw_cursor(&chart, grid, plot, cursor, part);
            }
            // The selection layers over everything and keeps the glyphs.
            if let Some(drag) = selection {
                self.draw_selection(grid, plot, drag, part(Part::ChartSelection));
            }
        })
    }

    fn draw_selection(&self, grid: &mut Grid, plot: PlotArea, drag: Drag, part: Option<PartStyle>) {
        let paint = PartStyle::layer(
            part,
            PartStyle {
                style: TextStyle::default(),
                attributes: TextAttributeOverrides {
                    reverse: Some(true),
                    ..TextAttributeOverrides::default()
                },
            },
        );
        let span = |a: i32, b: i32, cells: u16| {
            let last = i32::from(cells) - 1;
            let (a, b) = (a.clamp(0, last), b.clamp(0, last));
            (a.min(b) as u16)..=(a.max(b) as u16)
        };
        let zoom = self.interaction.zoom;
        let columns = if zoom.x() {
            span(drag.origin.0, drag.current.0, plot.width)
        } else {
            0..=plot.width - 1
        };
        let rows = if zoom.y() {
            span(drag.origin.1, drag.current.1, plot.height)
        } else {
            0..=plot.height - 1
        };
        for row in rows {
            for column in columns.clone() {
                grid.layer(plot.x0 + column, row, paint.style, paint.attributes);
            }
        }
    }

    fn draw_cursor(
        &self,
        chart: &ChartPresentation,
        grid: &mut Grid,
        plot: PlotArea,
        cursor: ChartCursor,
        part: impl Fn(Part) -> Option<PartStyle>,
    ) {
        let view = self.view;
        let in_x = (view.x_min..=view.x_max).contains(&cursor.x);
        let in_y = (view.y_min..=view.y_max).contains(&cursor.y);
        if !in_x {
            return;
        }
        let column = project(&chart.x, cursor.x, plot.width);
        let row = (in_y).then(|| plot.height - 1 - project(&chart.y, cursor.y, plot.height));
        let guide = PartStyle::layer(
            part(Part::ChartCrosshair),
            PartStyle {
                style: TextStyle::default(),
                attributes: TextAttributeOverrides {
                    dim: Some(true),
                    ..TextAttributeOverrides::default()
                },
            },
        );
        let crosshair = self.interaction.crosshair;
        if crosshair != ChartCrosshair::None {
            for y in 0..plot.height {
                if grid.is_blank(plot.x0 + column, y) {
                    grid.styled_glyph(plot.x0 + column, y, "┊", guide.style, guide.attributes);
                }
            }
        }
        if let Some(row) = row {
            if crosshair == ChartCrosshair::Both {
                for x in 0..plot.width {
                    if x != column && grid.is_blank(plot.x0 + x, row) {
                        grid.styled_glyph(plot.x0 + x, row, "┈", guide.style, guide.attributes);
                    }
                }
            }
            let (_, style) = chart
                .dataset_symbol(cursor.series)
                .unwrap_or((' ', TextStyle::default()));
            let marker = PartStyle::layer(
                part(Part::ChartCursor),
                PartStyle::from(TextStyle {
                    bold: Some(true),
                    ..style
                }),
            );
            grid.styled_glyph(plot.x0 + column, row, "◆", marker.style, marker.attributes);
        }
        if self.interaction.tooltip {
            self.draw_tooltip(chart, grid, plot, cursor, column, part(Part::ChartTooltip));
        }
    }

    fn draw_tooltip(
        &self,
        chart: &ChartPresentation,
        grid: &mut Grid,
        plot: PlotArea,
        cursor: ChartCursor,
        column: u16,
        part: Option<PartStyle>,
    ) {
        let mut lines = vec![vec![TextSpan::plain(format!(
            "x {}",
            format_value(cursor.x)
        ))]];
        for (series, dataset) in chart.datasets.iter().enumerate() {
            let Some(index) = self.nearest_in(series, cursor.x, true) else {
                continue;
            };
            let (_, y) = dataset.points[index];
            let (glyph, style) = chart
                .dataset_symbol(series)
                .unwrap_or((' ', TextStyle::default()));
            let mut line = vec![
                TextSpan::plain(if series == cursor.series { "›" } else { " " }),
                TextSpan::plain(glyph.to_string()).styled(style),
            ];
            if let Some(name) = &dataset.name {
                let name: String = name
                    .as_text()
                    .spans
                    .iter()
                    .map(|span| span.text.as_str())
                    .collect();
                if !name.is_empty() {
                    line.push(TextSpan::plain(format!(" {name}")));
                }
            }
            line.push(TextSpan::plain(format!(" {}", format_value(y))));
            lines.push(line);
        }
        let inner = lines
            .iter()
            .map(|line| line.iter().map(|span| text_width(&span.text)).sum::<u32>())
            .max()
            .unwrap_or(0);
        let (Ok(width), Ok(height)) = (u16::try_from(inner + 2), u16::try_from(lines.len() + 2))
        else {
            return;
        };
        if width > plot.width || height > plot.height {
            return;
        }
        // Prefer the right of the guide, then its left, then the plot edge.
        let left = if u32::from(column) + 2 + u32::from(width) <= u32::from(plot.width) {
            column + 2
        } else if column > width {
            column - 1 - width
        } else {
            plot.width - width
        };
        let (x0, right, bottom) = (plot.x0 + left, plot.x0 + left + width - 1, height - 1);
        // The part paints the box; dataset markers keep their own colors.
        let part = part.unwrap_or_default();
        for x in x0..=right {
            for y in 0..=bottom {
                let glyph = match (x, y) {
                    (x, 0) if x == x0 => "┌",
                    (x, 0) if x == right => "┐",
                    (x, y) if x == x0 && y == bottom => "└",
                    (x, y) if x == right && y == bottom => "┘",
                    (_, y) if y == 0 || y == bottom => "─",
                    (x, _) if x == x0 || x == right => "│",
                    _ => " ",
                };
                grid.styled_glyph(x, y, glyph, part.style, part.attributes);
            }
        }
        for (offset, line) in lines.into_iter().enumerate() {
            let text = AttributedRichText::new(line.into_iter().map(Into::into).collect());
            let row = 1 + offset as u16;
            grid.text(i32::from(x0 + 1), row, &text, part.style, None);
            for x in x0 + 1..right {
                grid.layer(x, row, TextStyle::default(), part.attributes);
            }
        }
    }

    /// The nearest point by X of one dataset. With `in_view` only points
    /// within the view's X range count; otherwise points within the
    /// authored X range count. Ties take the earlier point.
    fn nearest_in(&self, series: usize, x: f64, in_view: bool) -> Option<usize> {
        let (low, high) = self.x_bounds(in_view);
        let dataset = self.chart.datasets.get(series)?;
        let mut best: Option<(usize, f64)> = None;
        for (index, &(px, _)) in dataset.points.iter().enumerate() {
            if !(low..=high).contains(&px) {
                continue;
            }
            let distance = (px / 2.0 - x / 2.0).abs();
            if best.is_none_or(|(_, nearest)| distance < nearest) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, _)| index)
    }

    fn x_bounds(&self, in_view: bool) -> (f64, f64) {
        if in_view {
            (self.view.x_min, self.view.x_max)
        } else {
            (self.chart.x.min, self.chart.x.max)
        }
    }

    /// The visible point nearest to `x` across every dataset. Ties take
    /// the earlier dataset.
    fn snap(&self, x: f64) -> Option<(usize, usize)> {
        let mut best: Option<((usize, usize), f64)> = None;
        for series in 0..self.chart.datasets.len() {
            let Some(index) = self.nearest_in(series, x, true) else {
                continue;
            };
            let px = self.chart.datasets[series].points[index].0;
            let distance = (px / 2.0 - x / 2.0).abs();
            if best.is_none_or(|(_, nearest)| distance < nearest) {
                best = Some(((series, index), distance));
            }
        }
        best.map(|(cursor, _)| cursor)
    }

    fn plot(&self, bounds: Rect) -> Option<PlotArea> {
        self.layout_presentation()
            .plot_area(bounds.width, bounds.height)
            .filter(|plot| plot.width > 0 && plot.height > 0)
    }

    /// The data X under a plot column.
    fn column_value(&self, column: i32, width: u16) -> f64 {
        let last = i32::from(width) - 1;
        if last <= 0 {
            return self.view.x_min;
        }
        let t = f64::from(column.clamp(0, last)) / f64::from(last);
        self.view.x_min * (1.0 - t) + self.view.x_max * t
    }

    /// The data Y under a plot row.
    fn row_value(&self, row: i32, height: u16) -> f64 {
        let last = i32::from(height) - 1;
        if last <= 0 {
            return self.view.y_min;
        }
        let t = f64::from(last - row.clamp(0, last)) / f64::from(last);
        self.view.y_min * (1.0 - t) + self.view.y_max * t
    }

    fn set_cursor(&mut self, cursor: Option<(usize, usize)>, response: &mut ChartResponse) {
        if cursor != self.cursor {
            self.cursor = cursor;
            response.cursor = true;
        }
    }

    fn set_view_from_user(&mut self, view: ChartView, response: &mut ChartResponse) {
        let next = self.clamp(view);
        if next != self.view {
            self.view = next;
            response.view = true;
        }
    }

    /// Zoom by `factor` per step around a data anchor on the zoom axes.
    fn zoom(&mut self, steps: i32, anchor: (f64, f64), response: &mut ChartResponse) {
        let zoom = self.interaction.zoom;
        if zoom == ChartZoom::None || steps == 0 {
            return;
        }
        let factor = ZOOM_STEP.powi(steps);
        let mut view = self.view;
        if zoom.x() {
            (view.x_min, view.x_max) = zoom_axis((view.x_min, view.x_max), anchor.0, factor);
        }
        if zoom.y() {
            (view.y_min, view.y_max) = zoom_axis((view.y_min, view.y_max), anchor.1, factor);
        }
        self.set_view_from_user(view, response);
    }

    /// Pan by fractions of the view span along each axis.
    fn pan(&mut self, (dx, dy): (f64, f64), response: &mut ChartResponse) {
        let zoom = self.interaction.zoom;
        let home = self.home();
        let mut view = self.view;
        if zoom.x() && dx != 0.0 {
            let shift = (view.x_max / 2.0 - view.x_min / 2.0) * 2.0 * dx;
            (view.x_min, view.x_max) =
                shift_axis((view.x_min, view.x_max), shift, (home.x_min, home.x_max));
        }
        if zoom.y() && dy != 0.0 {
            let shift = (view.y_max / 2.0 - view.y_min / 2.0) * 2.0 * dy;
            (view.y_min, view.y_max) =
                shift_axis((view.y_min, view.y_max), shift, (home.y_min, home.y_max));
        }
        if view != self.view {
            self.set_view_from_user(view, response);
        }
    }

    fn anchor(&self) -> (f64, f64) {
        match self.cursor() {
            Some(cursor)
                if (self.view.x_min..=self.view.x_max).contains(&cursor.x)
                    && (self.view.y_min..=self.view.y_max).contains(&cursor.y) =>
            {
                (cursor.x, cursor.y)
            }
            _ => (
                self.view.x_min / 2.0 + self.view.x_max / 2.0,
                self.view.y_min / 2.0 + self.view.y_max / 2.0,
            ),
        }
    }

    /// Move the cursor to the previous (`-1`) or next (`1`) X of its dataset.
    fn step_cursor(&mut self, direction: i32, response: &mut ChartResponse) {
        let pannable = self.interaction.zoom.x();
        let Some(current) = self.cursor() else {
            let start = if direction > 0 {
                self.view.x_min
            } else {
                self.view.x_max
            };
            let cursor = self.snap(start);
            self.set_cursor(cursor, response);
            return;
        };
        let (low, high) = self.x_bounds(!pannable);
        let points = &self.chart.datasets[current.series].points;
        let mut best: Option<(usize, f64)> = None;
        for (index, &(x, _)) in points.iter().enumerate() {
            let ahead = if direction > 0 {
                x > current.x
            } else {
                x < current.x
            };
            if !ahead || !(low..=high).contains(&x) {
                continue;
            }
            let distance = (x / 2.0 - current.x / 2.0).abs();
            if best.is_none_or(|(_, nearest)| distance < nearest) {
                best = Some((index, distance));
            }
        }
        let Some((index, _)) = best else {
            return;
        };
        let x = points[index].0;
        self.set_cursor(Some((current.series, index)), response);
        // Reveal a point beyond the view by the smallest pan.
        let mut view = self.view;
        if x < view.x_min {
            view.x_max -= view.x_min - x;
            view.x_min = x;
        } else if x > view.x_max {
            view.x_min += x - view.x_max;
            view.x_max = x;
        }
        if view != self.view {
            self.set_view_from_user(view, response);
        }
    }

    /// Select the previous (`-1`) or next (`1`) dataset with a point at the cursor X.
    fn cycle_series(&mut self, direction: i32, response: &mut ChartResponse) {
        let Some(current) = self.cursor() else {
            let cursor = self.snap(self.view.x_min);
            self.set_cursor(cursor, response);
            return;
        };
        let count = self.chart.datasets.len();
        let in_view = !self.interaction.zoom.x();
        for step in 1..count {
            let series = if direction > 0 {
                (current.series + step) % count
            } else {
                (current.series + count - step) % count
            };
            if let Some(index) = self.nearest_in(series, current.x, in_view) {
                self.set_cursor(Some((series, index)), response);
                return;
            }
        }
    }

    pub(crate) fn input(
        &mut self,
        input: &InteractionInput,
        bounds: Rect,
        captured: bool,
    ) -> ChartResponse {
        let mut response = ChartResponse::default();
        match input {
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } => {
                if modifiers.control
                    || modifiers.alt
                    || modifiers.super_key
                    || modifiers.meta
                    || modifiers.hyper
                {
                    return response;
                }
                response.handled = true;
                let zoom = self.interaction.zoom;
                match (key, modifiers.shift) {
                    (KeySymbol::Left, false) => self.step_cursor(-1, &mut response),
                    (KeySymbol::Right, false) => self.step_cursor(1, &mut response),
                    (KeySymbol::Up, false) => self.cycle_series(-1, &mut response),
                    (KeySymbol::Down, false) => self.cycle_series(1, &mut response),
                    (KeySymbol::Left, true) | (KeySymbol::Character('h'), false) if zoom.x() => {
                        self.pan((-PAN_FRACTION, 0.0), &mut response)
                    }
                    (KeySymbol::Right, true) | (KeySymbol::Character('l'), false) if zoom.x() => {
                        self.pan((PAN_FRACTION, 0.0), &mut response)
                    }
                    (KeySymbol::Up, true) | (KeySymbol::Character('k'), false) if zoom.y() => {
                        self.pan((0.0, PAN_FRACTION), &mut response)
                    }
                    (KeySymbol::Down, true) | (KeySymbol::Character('j'), false) if zoom.y() => {
                        self.pan((0.0, -PAN_FRACTION), &mut response)
                    }
                    (KeySymbol::Character('+' | '='), _) if zoom != ChartZoom::None => {
                        let anchor = self.anchor();
                        self.zoom(1, anchor, &mut response);
                    }
                    (KeySymbol::Character('-' | '_'), _) if zoom != ChartZoom::None => {
                        let anchor = self.anchor();
                        self.zoom(-1, anchor, &mut response);
                    }
                    (KeySymbol::Character('0') | KeySymbol::Home, false) if self.zoomed() => {
                        self.view = self.home();
                        response.view = true;
                    }
                    (KeySymbol::Escape, false) if self.cursor.is_some() => {
                        self.set_cursor(None, &mut response);
                    }
                    _ => response.handled = false,
                }
            }
            &InteractionInput::Pointer {
                column,
                row,
                pointer,
                ..
            } => {
                let Some(plot) = self.plot(bounds) else {
                    return response;
                };
                let cell = (
                    i32::from(column) - bounds.x - i32::from(plot.x0),
                    i32::from(row) - bounds.y,
                );
                let inside = (0..i32::from(plot.width)).contains(&cell.0)
                    && (0..i32::from(plot.height)).contains(&cell.1);
                self.pointer(pointer, cell, inside, plot, captured, &mut response);
            }
            _ => {}
        }
        response
    }

    fn pointer(
        &mut self,
        pointer: PointerKind,
        cell: (i32, i32),
        inside: bool,
        plot: PlotArea,
        captured: bool,
        response: &mut ChartResponse,
    ) {
        let zoom = self.interaction.zoom;
        let drags = self.interaction.drag != ChartDrag::None && zoom != ChartZoom::None;
        match pointer {
            PointerKind::Move if !captured => {
                if self.interaction.tracks_cursor() {
                    let cursor = self.snap(self.column_value(cell.0, plot.width));
                    self.set_cursor(cursor, response);
                    response.handled = true;
                    response.repaint = true;
                }
            }
            PointerKind::Down(PointerButton::Left) => {
                response.focus = true;
                response.handled = true;
                if self.interaction.tracks_cursor() {
                    let cursor = self.snap(self.column_value(cell.0, plot.width));
                    self.set_cursor(cursor, response);
                }
                if drags && inside {
                    self.drag = Some(Drag {
                        origin: cell,
                        current: cell,
                        view: self.view,
                    });
                    response.capture = Some(true);
                    response.repaint = true;
                }
            }
            PointerKind::Drag(PointerButton::Left) if captured => {
                response.handled = true;
                let Some(drag) = self.drag.as_mut() else {
                    return;
                };
                drag.current = cell;
                let drag = *drag;
                response.repaint = true;
                if self.interaction.drag == ChartDrag::Pan {
                    // Recompute from the press so the view does not drift.
                    let (dx, dy) = (cell.0 - drag.origin.0, cell.1 - drag.origin.1);
                    let home = self.home();
                    let mut view = drag.view;
                    if zoom.x() && plot.width > 1 {
                        let step =
                            (view.x_max / 2.0 - view.x_min / 2.0) * 2.0 / f64::from(plot.width - 1);
                        let shift = -f64::from(dx) * step;
                        (view.x_min, view.x_max) =
                            shift_axis((view.x_min, view.x_max), shift, (home.x_min, home.x_max));
                    }
                    if zoom.y() && plot.height > 1 {
                        let step = (view.y_max / 2.0 - view.y_min / 2.0) * 2.0
                            / f64::from(plot.height - 1);
                        let shift = f64::from(dy) * step;
                        (view.y_min, view.y_max) =
                            shift_axis((view.y_min, view.y_max), shift, (home.y_min, home.y_max));
                    }
                    self.view = self.clamp(view);
                }
            }
            PointerKind::Up(PointerButton::Left) if captured => {
                response.handled = true;
                response.capture = Some(false);
                let Some(drag) = self.drag.take() else {
                    return;
                };
                response.repaint = true;
                match self.interaction.drag {
                    ChartDrag::Pan => response.view = self.view != drag.view,
                    ChartDrag::Select => self.select_zoom(drag, cell, plot, response),
                    ChartDrag::None => {}
                }
            }
            PointerKind::Wheel { x, y } if zoom != ChartZoom::None && inside => {
                response.handled = true;
                let anchor = (
                    self.column_value(cell.0, plot.width),
                    self.row_value(cell.1, plot.height),
                );
                self.zoom(-i32::from(y), anchor, response);
                if x != 0 {
                    self.pan((f64::from(x) * PAN_FRACTION / 2.0, 0.0), response);
                }
            }
            _ => {}
        }
    }

    fn select_zoom(
        &mut self,
        drag: Drag,
        cell: (i32, i32),
        plot: PlotArea,
        response: &mut ChartResponse,
    ) {
        let zoom = self.interaction.zoom;
        let mut view = self.view;
        let mut changed = false;
        if zoom.x() && drag.origin.0 != cell.0 {
            let (a, b) = (
                self.column_value(drag.origin.0, plot.width),
                self.column_value(cell.0, plot.width),
            );
            (view.x_min, view.x_max) = (a.min(b), a.max(b));
            changed = true;
        }
        if zoom.y() && drag.origin.1 != cell.1 {
            let (a, b) = (
                self.row_value(drag.origin.1, plot.height),
                self.row_value(cell.1, plot.height),
            );
            (view.y_min, view.y_max) = (a.min(b), a.max(b));
            changed = true;
        }
        if changed {
            self.set_view_from_user(view, response);
        }
    }
}

/// The projected cell of `value` on an axis of `cells`, matching the plot.
fn project(axis: &ChartAxis, value: f64, cells: u16) -> u16 {
    let span = axis.max / 2.0 - axis.min / 2.0;
    let normal = ((value / 2.0 - axis.min / 2.0) / span).clamp(0.0, 1.0);
    (normal * f64::from(cells.saturating_sub(1))).round() as u16
}

/// Clamp an axis range inside `home` with a span of at least `home / limit`.
fn clamp_axis(
    (low, high): (f64, f64),
    (home_low, home_high): (f64, f64),
    limit: f64,
) -> (f64, f64) {
    // A range that overflowed while zooming out stops at the finite edge.
    let (low, high) = (low.max(-f64::MAX), high.min(f64::MAX));
    let home_half = home_high / 2.0 - home_low / 2.0;
    let half = (high / 2.0 - low / 2.0).clamp(home_half / limit, home_half);
    if half >= home_half || !half.is_finite() || half <= 0.0 {
        return (home_low, home_high);
    }
    let low = low.clamp(home_low, home_high - half - half);
    let high = (low + half + half).min(home_high);
    (low, high)
}

/// Move a range by `shift`, stopping at the authored edge so the span is kept.
fn shift_axis(
    (low, high): (f64, f64),
    shift: f64,
    (home_low, home_high): (f64, f64),
) -> (f64, f64) {
    let shift = if shift > 0.0 {
        shift.min(home_high - high).max(0.0)
    } else {
        shift.max(home_low - low).min(0.0)
    };
    (low + shift, high + shift)
}

/// Scale a range by `factor` while the anchor keeps its relative position.
fn zoom_axis((low, high): (f64, f64), anchor: f64, factor: f64) -> (f64, f64) {
    let half = high / 2.0 - low / 2.0;
    let fraction = ((anchor / 2.0 - low / 2.0) / half).clamp(0.0, 1.0);
    let next = half * factor;
    let low = anchor - fraction * next - fraction * next;
    (low, low + next + next)
}

/// Point an axis at a view range, regenerating its ticks when it moved.
fn retick(axis: &mut ChartAxis, min: f64, max: f64) {
    if (axis.min, axis.max) == (min, max) {
        return;
    }
    axis.min = min;
    axis.max = max;
    let count = axis.ticks.len();
    axis.ticks = (0..count)
        .map(|index| {
            let value = if count < 2 {
                min
            } else {
                let t = index as f64 / (count - 1) as f64;
                if index + 1 == count {
                    max
                } else {
                    min * (1.0 - t) + max * t
                }
            };
            AttributedRichText::from(crate::RichText::plain(format_value(value)))
        })
        .collect();
}

/// Format a value for ticks and tooltips: integers in full, other values
/// with up to two decimals, and very large or small magnitudes in
/// scientific notation.
pub(crate) fn format_value(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let magnitude = value.abs();
    if !(1e-3..1e9).contains(&magnitude) {
        let text = format!("{value:.2e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        return format!("{}e{exponent}", trim_decimals(mantissa));
    }
    if value.fract() == 0.0 {
        return format!("{value:.0}");
    }
    let text = format!("{value:.2}");
    let trimmed = trim_decimals(&text);
    if trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn trim_decimals(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

fn text_width(text: &str) -> u32 {
    crate::text::clusters(text)
        .map(|(_, cluster)| u32::from(crate::cell_plot::cluster_cells(cluster)))
        .sum()
}

impl Session {
    /// Read an interactive chart's view, cursor and drag state.
    pub fn chart_state(&self, key: Key) -> Result<ChartInteractionState, Error> {
        match self.widget(key) {
            Some(Widget::InteractiveChart(chart)) => Ok(chart.state()),
            _ => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
        }
    }

    /// Set an interactive chart's view, clamped to its authored range and
    /// zoom limit, or restore the authored range with `None`. Programmatic
    /// changes queue no `chart_view` event. Returns whether the view changed.
    pub fn set_chart_view(&mut self, key: Key, view: Option<ChartView>) -> Result<bool, Error> {
        self.ensure_open()?;
        if view.is_some_and(|view| !view.valid()) {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        let Some(Widget::InteractiveChart(chart)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let changed = chart.set_view(view);
        if changed {
            self.invalidate(Invalidation::Paint);
        }
        Ok(changed)
    }

    /// Route one input to a mounted interactive chart.
    pub(crate) fn route_chart(
        &mut self,
        key: Key,
        input: &InteractionInput,
        bounds: Rect,
    ) -> Result<bool, Error> {
        let Some(id) = self.component(key).map(|component| component.id) else {
            return Ok(false);
        };
        // Chart drags share the widget pointer capture with editors, so the
        // existing release paths (unmount, focus loss, covered or hidden
        // owners) end them too.
        let captured = self.routing.editor_capture == Some(id);
        let Some(Widget::InteractiveChart(chart)) = self.widget_mut(key) else {
            return Ok(false);
        };
        let response = chart.input(input, bounds, captured);
        let (cursor, view, zoomed) = (chart.cursor(), chart.view(), chart.zoomed());
        if response.focus {
            self.set_focus(Some(key));
        }
        match response.capture {
            Some(true) if self.routing.capture_owner().is_none_or(|owner| owner == id) => {
                self.routing.editor_capture = Some(id);
            }
            Some(false) if captured => self.routing.editor_capture = None,
            _ => {}
        }
        if response.cursor {
            self.queue_widget(key, WidgetOutcome::ChartCursor { cursor });
        }
        if response.view {
            self.queue_widget(key, WidgetOutcome::ChartView { view, zoomed });
        }
        if response.cursor || response.view || response.repaint {
            self.invalidate(Invalidation::Paint);
        }
        Ok(response.handled)
    }

    /// Repaint interactive charts whose hover state changed, since their
    /// crosshair shows only while focused or hovered.
    pub(crate) fn chart_hover_changed(&mut self, components: &[crate::ComponentId]) {
        if components.iter().any(|component| {
            matches!(
                self.widget(component.key),
                Some(Widget::InteractiveChart(_))
            )
        }) {
            self.invalidate(Invalidation::Paint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_format_compactly() {
        assert_eq!(format_value(0.0), "0");
        assert_eq!(format_value(-0.0), "0");
        assert_eq!(format_value(3.0), "3");
        assert_eq!(format_value(-2.5), "-2.5");
        assert_eq!(format_value(1.0 / 3.0), "0.33");
        assert_eq!(format_value(1e12), "1e12");
        assert_eq!(format_value(1.5e-7), "1.5e-7");
        assert_eq!(format_value(-0.001), "0");
    }

    #[test]
    fn axes_clamp_inside_home_with_a_zoom_limit() {
        assert_eq!(clamp_axis((-5.0, 3.0), (0.0, 10.0), 4.0), (0.0, 8.0));
        assert_eq!(clamp_axis((8.0, 12.0), (0.0, 10.0), 4.0), (6.0, 10.0));
        assert_eq!(clamp_axis((4.0, 4.5), (0.0, 10.0), 4.0), (4.0, 6.5));
        assert_eq!(clamp_axis((-20.0, 20.0), (0.0, 10.0), 4.0), (0.0, 10.0));
        let extreme = clamp_axis((-1e308, 1e308), (-f64::MAX, f64::MAX), 64.0);
        assert_eq!(extreme, (-1e308, 1e308));
    }

    #[test]
    fn zoom_keeps_the_anchor_in_place() {
        assert_eq!(zoom_axis((0.0, 8.0), 4.0, 0.5), (2.0, 6.0));
        assert_eq!(zoom_axis((0.0, 8.0), 0.0, 0.5), (0.0, 4.0));
        assert_eq!(zoom_axis((0.0, 8.0), 8.0, 0.5), (4.0, 8.0));
    }
}
