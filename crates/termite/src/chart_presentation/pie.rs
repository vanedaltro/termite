//! Pie and donut charts drawn with the subcell marker raster.
//!
//! Slices start at [`PieChart::start_angle`] degrees clockwise from twelve
//! o'clock and follow their order clockwise. Terminal cells are about twice
//! as tall as they are wide, so the circle is measured in cell widths with
//! each row [`PieChart::cell_aspect`] widths tall. Every subcell dot is
//! assigned to the slice under its center, and each cell takes the color of
//! the slice that owns most of its dots. Pattern fill gives every slice a
//! distinct dot pattern, which replaces color under `NO_COLOR` and monochrome
//! output.

use serde::Deserialize;

use super::{Grid, overlay, printable, text_width};
use crate::{
    AttributedRichText, Color, MarkerMode, RichText, TextStyle,
    parts::{Part, PartStyle, WidgetParts},
};

/// One slice of a [`PieChart`].
#[derive(Debug, Clone, PartialEq)]
pub struct PieSlice {
    /// The label in the legend.
    pub label: String,
    /// A finite, positive value. Zero and negative values are rejected.
    pub value: f64,
    /// Replaces the palette color when present.
    pub style: Option<TextStyle>,
}

impl Eq for PieSlice {}

impl PieSlice {
    /// A slice with `label` and `value` in the palette's color.
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            style: None,
        }
    }

    /// Replace the palette color.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }
}

/// How slices are filled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieFill {
    /// Solid color, or patterns while the session has no color (`NO_COLOR`
    /// or monochrome depth).
    #[default]
    Auto,
    /// Solid color.
    Solid,
    /// A distinct dot pattern per slice, cycling after six slices.
    Pattern,
}

/// Where the legend of slice labels and percentages goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieLegendPosition {
    /// Beside the pie, or below it when the side has no room.
    #[default]
    Right,
    /// Below the pie.
    Bottom,
    /// No legend.
    #[serde(rename = "none")]
    Hidden,
}

/// A pie chart, or a donut chart with a nonzero hole.
#[derive(Debug, Clone, PartialEq)]
pub struct PieChart {
    /// The height in rows.
    pub rows: u16,
    /// The slices, clockwise.
    pub slices: Vec<PieSlice>,
    /// The hole radius as a fraction of the outer radius, from zero (a pie)
    /// to less than one.
    pub hole: f64,
    /// Degrees clockwise from twelve o'clock where the first slice starts.
    pub start_angle: f64,
    /// `braille`, `octant`, `sextant`, `quadrant`, `half_block` or `block`.
    pub marker: MarkerMode,
    /// Whether slices are solid or patterned.
    pub fill: PieFill,
    /// Where the legend sits.
    pub legend: PieLegendPosition,
    /// Text centered in a donut's hole, such as the total. It is omitted when
    /// the hole is too small for it.
    pub center_label: Option<String>,
    /// Slices whose share is below this fraction merge into one "Other"
    /// slice when at least two qualify. Zero disables merging.
    pub other_threshold: f64,
    /// The label of the merged slice; `"Other"` by default.
    pub other_label: String,
    /// The height of a cell in cell widths.
    pub cell_aspect: f64,
}

impl Eq for PieChart {}

/// A drawn slice after merging small slices.
#[derive(Debug, Clone, PartialEq)]
pub struct PieShare {
    /// The label.
    pub label: String,
    /// The value, or the sum of the merged slices.
    pub value: f64,
    /// The share of the total, from zero to one.
    pub fraction: f64,
    /// How many input slices this "Other" slice merges, or zero.
    pub merged: usize,
    style: TextStyle,
}

impl PieChart {
    /// A pie `rows` tall of `slices`, drawn with Braille markers from twelve o'clock, with the legend on the right.
    ///
    /// ```
    /// use termite::{Node, PieChart, PieSlice};
    ///
    /// let chart = PieChart::new(8, [PieSlice::new("Rust", 3.0), PieSlice::new("Go", 1.0)]).with_hole(0.5);
    /// assert!(chart.valid());
    /// let node = Node::pie_chart(1, chart);
    /// # let _ = node;
    /// ```
    pub fn new(rows: u16, slices: impl IntoIterator<Item = PieSlice>) -> Self {
        Self {
            rows,
            slices: slices.into_iter().collect(),
            hole: 0.0,
            start_angle: 0.0,
            marker: MarkerMode::Braille,
            fill: PieFill::Auto,
            legend: PieLegendPosition::Right,
            center_label: None,
            other_threshold: 0.0,
            other_label: "Other".to_owned(),
            cell_aspect: 2.0,
        }
    }

    /// Make a donut with the given hole fraction.
    pub fn with_hole(mut self, hole: f64) -> Self {
        self.hole = hole;
        self
    }

    /// Start the first slice this many degrees clockwise from twelve o'clock.
    pub fn with_start_angle(mut self, degrees: f64) -> Self {
        self.start_angle = degrees;
        self
    }

    /// Draw with a marker mode: `braille`, `octant`, `sextant`, `quadrant`, `half_block` or `block`.
    pub fn with_marker(mut self, marker: MarkerMode) -> Self {
        self.marker = marker;
        self
    }

    /// Set whether slices are solid or patterned.
    pub fn with_fill(mut self, fill: PieFill) -> Self {
        self.fill = fill;
        self
    }

    /// Set where the legend sits.
    pub fn with_legend(mut self, legend: PieLegendPosition) -> Self {
        self.legend = legend;
        self
    }

    /// Show text in the donut's hole.
    pub fn with_center_label(mut self, label: impl Into<String>) -> Self {
        self.center_label = Some(label.into());
        self
    }

    /// Merge slices below `threshold` of the total into one slice named `label`.
    pub fn with_other(mut self, threshold: f64, label: impl Into<String>) -> Self {
        self.other_threshold = threshold;
        self.other_label = label.into();
        self
    }

    /// Set the height of a cell in cell widths; 2 by default.
    pub fn with_cell_aspect(mut self, aspect: f64) -> Self {
        self.cell_aspect = aspect;
        self
    }

    /// Whether the chart is valid: rows, positive finite values, printable labels and fractions in range.
    pub fn valid(&self) -> bool {
        let text = |text: &str| !text.chars().any(char::is_control);
        self.rows > 0
            && self
                .slices
                .iter()
                .all(|slice| slice.value.is_finite() && slice.value > 0.0 && text(&slice.label))
            && (0.0..1.0).contains(&self.hole)
            && self.start_angle.is_finite()
            && matches!(
                self.marker,
                MarkerMode::Braille
                    | MarkerMode::Octant
                    | MarkerMode::Sextant
                    | MarkerMode::Quadrant
                    | MarkerMode::HalfBlock
                    | MarkerMode::Block
            )
            && self.center_label.as_deref().is_none_or(text)
            && (0.0..1.0).contains(&self.other_threshold)
            && text(&self.other_label)
            && (0.25..=8.0).contains(&self.cell_aspect)
    }

    /// The drawn slices in order, with small slices merged into "Other".
    pub fn shares(&self) -> Vec<PieShare> {
        let largest = self.slices.iter().map(|s| s.value).fold(0.0, f64::max);
        if largest <= 0.0 || !largest.is_finite() {
            return Vec::new();
        }
        // Scale by the largest value so the sum stays finite.
        let scaled = |value: f64| value / largest;
        let total: f64 = self.slices.iter().map(|s| scaled(s.value)).sum();
        let share = |value| scaled(value) / total;
        let small = |slice: &&PieSlice| share(slice.value) < self.other_threshold;
        let merge = self.slices.iter().filter(small).count() >= 2;
        let mut shares: Vec<_> = self
            .slices
            .iter()
            .enumerate()
            .filter(|(_, slice)| !merge || !small(slice))
            .map(|(index, slice)| PieShare {
                label: slice.label.clone(),
                value: slice.value,
                fraction: share(slice.value),
                merged: 0,
                style: slice
                    .style
                    .unwrap_or_else(|| crate::chart::plot_style(index)),
            })
            .collect();
        if merge {
            let merged: Vec<_> = self.slices.iter().filter(small).collect();
            shares.push(PieShare {
                label: self.other_label.clone(),
                value: merged.iter().map(|s| s.value).sum(),
                fraction: merged.iter().map(|s| share(s.value)).sum(),
                merged: merged.len(),
                style: OTHER,
            });
        }
        shares
    }

    /// Whether slices draw with patterns for the given no-color state.
    pub fn patterned(&self, no_color: bool) -> bool {
        match self.fill {
            PieFill::Auto => no_color,
            PieFill::Solid => false,
            PieFill::Pattern => true,
        }
    }

    /// Render into `columns` by `height` cells, limited to `rows`.
    pub fn display(&self, columns: u16, height: u16, no_color: bool) -> AttributedRichText {
        self.display_with_parts(columns, height, no_color, None)
    }

    pub(crate) fn display_with_parts(
        &self,
        columns: u16,
        height: u16,
        no_color: bool,
        parts: Option<&WidgetParts>,
    ) -> AttributedRichText {
        let height = height.min(self.rows);
        let mut grid = Grid::new(columns, height);
        if columns == 0 || height == 0 || !self.valid() {
            return grid.into_text();
        }
        let part = |part: Part| parts.and_then(|parts| parts.get(part));
        let pattern = self.patterned(no_color);
        let shares = self.shares();
        let paints: Vec<PartStyle> = shares
            .iter()
            .map(|share| {
                let paint = PartStyle::from(share.style);
                if share.merged > 0 {
                    PartStyle::layer(part(Part::PieOther), paint)
                } else {
                    paint
                }
            })
            .collect();
        let legend = self.legend_rows(&shares, pattern);
        let legend_width = legend.iter().map(|(_, text)| 2 + text_width(text)).max();
        let count = u16::try_from(legend.len()).unwrap_or(u16::MAX);
        let side = legend_width
            .filter(|&width| {
                self.legend == PieLegendPosition::Right
                    && u32::from(width) + 5 <= u32::from(columns)
            })
            .map(|width| columns - width - 1);
        let below = side.is_none()
            && self.legend != PieLegendPosition::Hidden
            && count > 0
            && u32::from(count) + 2 <= u32::from(height);
        let (area_width, area_height) = match (side, below) {
            (Some(width), _) => (width, height),
            (None, true) => (columns, height - count),
            (None, false) => (columns, height),
        };
        let aspect = self.cell_aspect;
        let diameter = f64::from(area_width).min(f64::from(area_height) * aspect);
        let used_columns = (diameter.ceil() as u16).clamp(1, area_width);
        let used_rows = ((diameter / aspect).ceil() as u16).clamp(1, area_height);
        let left = if side.is_some() {
            0
        } else {
            (area_width - used_columns) / 2
        };
        let top = if below {
            0
        } else {
            (area_height - used_rows) / 2
        };
        let geometry = Geometry {
            center: (
                f64::from(used_columns) / 2.0,
                f64::from(used_rows) * aspect / 2.0,
            ),
            radius: diameter / 2.0,
            hole: diameter / 2.0 * self.hole,
            aspect,
        };
        self.paint_slices(
            &mut grid,
            (left, top, used_columns, used_rows),
            &geometry,
            &shares,
            &paints,
            pattern,
        );
        if let Some(label) = self.center_label.as_deref().filter(|_| self.hole > 0.0) {
            let label = AttributedRichText::from(RichText::plain(label));
            let paint = PartStyle::layer(
                part(Part::PieCenter),
                PartStyle::from(TextStyle {
                    bold: Some(true),
                    ..TextStyle::default()
                }),
            );
            if let Some((column, row)) = geometry.label_origin(text_width(&label), used_rows) {
                place(&mut grid, left + column, top + row, &label, paint);
            }
        }
        if count == 0 || (side.is_none() && !below) {
            return grid.into_text();
        }
        let (legend_left, legend_top, visible) = match side {
            Some(_) => {
                let visible = count.min(height);
                (used_columns + 1, (height - visible) / 2, visible)
            }
            None => (0, area_height, count),
        };
        let text_paint = PartStyle::layer(part(Part::PieLegend), PartStyle::default());
        for (offset, ((marker, text), paint)) in legend
            .iter()
            .zip(&paints)
            .take(usize::from(visible))
            .enumerate()
        {
            let row = legend_top + offset as u16;
            grid.put(
                i32::from(legend_left),
                row,
                marker,
                1,
                paint.style,
                paint.attributes,
            );
            place(&mut grid, legend_left + 2, row, text, text_paint);
        }
        grid.into_text()
    }

    /// One legend marker and `label  percent` text per share, with the
    /// percentages aligned.
    fn legend_rows(&self, shares: &[PieShare], pattern: bool) -> Vec<(String, AttributedRichText)> {
        if self.legend == PieLegendPosition::Hidden {
            return Vec::new();
        }
        let labels: Vec<_> = shares
            .iter()
            .map(|share| AttributedRichText::from(RichText::plain(share.label.as_str())))
            .collect();
        let widest = labels.iter().map(text_width).max().unwrap_or(0);
        shares
            .iter()
            .zip(labels)
            .enumerate()
            .filter(|(_, (_, label))| printable(label))
            .map(|(index, (share, label))| {
                let padding = usize::from(widest - text_width(&label));
                let text = format!(
                    "{}{} {:>6}",
                    share.label,
                    " ".repeat(padding),
                    percent(share.fraction)
                );
                (
                    self.legend_marker(index, pattern),
                    AttributedRichText::from(RichText::plain(text)),
                )
            })
            .collect()
    }

    fn legend_marker(&self, index: usize, pattern: bool) -> String {
        if !pattern {
            return "█".to_owned();
        }
        let (width, height) = self.marker.resolution();
        if (width, height) == (1, 1) || self.marker == MarkerMode::HalfBlock {
            return SHADES[index % SHADES.len()].to_owned();
        }
        let bits = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|&(x, y)| pattern_on(index, i64::from(x), i64::from(y)))
            .fold(0, |bits, (x, y)| bits | 1 << (y * width + x));
        self.marker.symbol(bits as usize).to_string()
    }

    fn paint_slices(
        &self,
        grid: &mut Grid,
        (left, top, columns, rows): (u16, u16, u16, u16),
        geometry: &Geometry,
        shares: &[PieShare],
        paints: &[PartStyle],
        pattern: bool,
    ) {
        if shares.is_empty() {
            return;
        }
        let mut ends = Vec::with_capacity(shares.len());
        let mut sum = 0.0;
        for share in shares {
            sum += share.fraction;
            ends.push(sum);
        }
        // The last slice closes the circle whatever the rounding.
        *ends.last_mut().expect("shares are not empty") = f64::INFINITY;
        let (dot_width, dot_height) = self.marker.resolution();
        let half_block = self.marker == MarkerMode::HalfBlock;
        let shaded = pattern && (half_block || (dot_width, dot_height) == (1, 1));
        let mut owners = Vec::with_capacity((dot_width * dot_height) as usize);
        for row in 0..rows {
            for column in 0..columns {
                owners.clear();
                for dy in 0..dot_height {
                    for dx in 0..dot_width {
                        let x = i64::from(column) * i64::from(dot_width) + i64::from(dx);
                        let y = i64::from(row) * i64::from(dot_height) + i64::from(dy);
                        let point = (
                            (x as f64 + 0.5) / f64::from(dot_width),
                            (y as f64 + 0.5) / f64::from(dot_height) * geometry.aspect,
                        );
                        let slice = geometry
                            .turn(point)
                            .map(|turn| (turn - self.start_angle / 360.0).rem_euclid(1.0))
                            .map(|turn| ends.iter().position(|&end| turn < end).unwrap_or(0));
                        owners.push((slice, x, y));
                    }
                }
                let Some(owner) = majority(owners.iter().filter_map(|(slice, _, _)| *slice)) else {
                    continue;
                };
                let mut paint = paints[owner];
                let glyph = if shaded {
                    SHADES[owner % SHADES.len()].to_owned()
                } else if half_block && !pattern {
                    let (upper, lower) = (owners[0].0, owners[1].0);
                    match (upper, lower) {
                        (Some(upper), Some(lower)) if upper == lower => "█".to_owned(),
                        (Some(upper), Some(lower)) => {
                            paint = paints[upper];
                            paint.style.background = paints[lower].style.foreground;
                            "▀".to_owned()
                        }
                        (Some(upper), None) => {
                            paint = paints[upper];
                            "▀".to_owned()
                        }
                        (None, _) => "▄".to_owned(),
                    }
                } else if (dot_width, dot_height) == (1, 1) {
                    "█".to_owned()
                } else {
                    let bits = owners
                        .iter()
                        .enumerate()
                        .filter(|(_, (slice, x, y))| {
                            slice.is_some_and(|slice| !pattern || pattern_on(slice, *x, *y))
                        })
                        .fold(0usize, |bits, (bit, _)| bits | 1 << bit);
                    if bits == 0 {
                        continue;
                    }
                    self.marker.symbol(bits).to_string()
                };
                grid.put(
                    i32::from(left + column),
                    top + row,
                    &glyph,
                    1,
                    paint.style,
                    paint.attributes,
                );
            }
        }
    }
}

/// Merged slices default to the muted color 8.
const OTHER: TextStyle = TextStyle {
    foreground: Some(Color::Indexed(8)),
    background: None,
    bold: None,
};

/// Cell-resolution patterns for half-block and block pies.
const SHADES: [&str; 6] = ["█", "▓", "▒", "░", "▚", "▞"];

/// Six dot patterns that differ inside every 2-wide marker cell.
fn pattern_on(slice: usize, x: i64, y: i64) -> bool {
    match slice % 6 {
        0 => true,
        1 => (x + y) % 2 == 0,
        2 => y % 2 == 0,
        3 => x % 2 == 0,
        4 => x % 2 == 0 && y % 2 == 0,
        _ => (x + y) % 4 < 2,
    }
}

/// The most frequent slice, preferring the earlier slice on a tie.
fn majority(slices: impl Iterator<Item = usize>) -> Option<usize> {
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for slice in slices {
        match counts.iter_mut().find(|(owner, _)| *owner == slice) {
            Some((_, count)) => *count += 1,
            None => counts.push((slice, 1)),
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(slice, _)| slice)
}

/// A percentage with one decimal place.
fn percent(fraction: f64) -> String {
    format!("{:.1}%", fraction * 100.0)
}

fn place(grid: &mut Grid, column: u16, row: u16, text: &AttributedRichText, paint: PartStyle) {
    let style = overlay(TextStyle::default(), paint.style);
    for span in text.clone().into_spans() {
        let mut column = i32::from(column);
        for (_, grapheme) in crate::text::clusters(&span.span.text) {
            let width = super::grapheme_width(grapheme);
            if width == 0 {
                continue;
            }
            grid.put(column, row, grapheme, width, style, paint.attributes);
            column += i32::from(width);
        }
    }
}

/// The circle in cell-width units, with the origin at the area's top left.
struct Geometry {
    center: (f64, f64),
    radius: f64,
    hole: f64,
    aspect: f64,
}

impl Geometry {
    /// The clockwise turn from twelve o'clock, from zero to one, of a point
    /// inside the ring.
    fn turn(&self, (x, y): (f64, f64)) -> Option<f64> {
        let (dx, dy) = (x - self.center.0, y - self.center.1);
        let distance = dx * dx + dy * dy;
        if distance > self.radius * self.radius || distance < self.hole * self.hole {
            return None;
        }
        Some(dx.atan2(-dy).to_degrees().rem_euclid(360.0) / 360.0)
    }

    /// Where a centered label of `width` cells starts inside the hole, on
    /// the row with the widest chord.
    fn label_origin(&self, width: u16, rows: u16) -> Option<(u16, u16)> {
        if width == 0 {
            return None;
        }
        let chord = |row: u16| {
            let (upper, lower) = (
                f64::from(row) * self.aspect,
                f64::from(row + 1) * self.aspect,
            );
            let reach = (upper - self.center.1)
                .abs()
                .max((lower - self.center.1).abs());
            let squared = self.hole * self.hole - reach * reach;
            if squared > 0.0 { squared.sqrt() } else { 0.0 }
        };
        let row = [(rows.saturating_sub(1)) / 2, rows / 2]
            .into_iter()
            .max_by(|a, b| chord(*a).total_cmp(&chord(*b)).then(b.cmp(a)))?;
        let half = chord(row);
        let start = (self.center.0 - f64::from(width) / 2.0).round();
        let fits =
            start >= self.center.0 - half && start + f64::from(width) <= self.center.0 + half;
        (fits && start >= 0.0).then_some((start as u16, row))
    }
}

/// The `widget_state` reply of a pie chart.
pub(crate) fn state(chart: &PieChart, no_color: bool) -> serde_json::Value {
    let shares = chart.shares();
    serde_json::json!({
        "kind": "pie",
        "fill": if chart.patterned(no_color) { "pattern" } else { "solid" },
        "total": chart.slices.iter().map(|slice| slice.value).sum::<f64>(),
        "slices": shares.iter().map(|share| serde_json::json!({
            "label": share.label,
            "value": share.value,
            "fraction": share.fraction,
            "merged": share.merged,
        })).collect::<Vec<_>>(),
    })
}

impl crate::Session {
    /// Read a pie chart on the active view.
    pub fn pie_chart(&self, key: crate::Key) -> Option<&PieChart> {
        match &self.root.as_ref()?.find(key)?.kind {
            crate::view::Kind::PieChart(chart) => Some(chart),
            _ => None,
        }
    }
}
