//! Axis scales, value ticks with label formatting, reference annotations and
//! the second Y axis of a [`crate::ChartPresentation`] (ABI 1.134).
//!
//! Everything here is opt-in: an axis without a scale or value ticks, a
//! chart without annotations and a dataset bound to the left axis render
//! exactly as before.

use serde::Deserialize;

use crate::{
    AttributedRichText, ChartAxis, ChartDataset, ChartDatasetKind, ChartPresentation, TextStyle,
    chart_presentation::{Grid, Layout, cell_offset, text_width},
    parts::{Part, PartStyle, WidgetParts},
};

/// How an axis maps values to cells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartScale {
    /// Values map to cells in proportion.
    #[default]
    Linear,
    /// Logarithmic, base 10. The axis range must be positive; samples and
    /// annotations at or below zero are not drawn.
    Log10,
    /// Logarithmic, base 2, with the same rules as [`ChartScale::Log10`].
    Log2,
}

impl ChartScale {
    /// The value in the scale's linear space, or `None` when a logarithmic
    /// scale cannot show it.
    pub(crate) fn transform(self, value: f64) -> Option<f64> {
        match self {
            Self::Linear => Some(value),
            Self::Log10 => (value > 0.0).then(|| value.log10()),
            Self::Log2 => (value > 0.0).then(|| value.log2()),
        }
    }

    fn base(self) -> f64 {
        match self {
            Self::Linear | Self::Log10 => 10.0,
            Self::Log2 => 2.0,
        }
    }

    pub(crate) fn is_log(self) -> bool {
        self != Self::Linear
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Log10 => "log10",
            Self::Log2 => "log2",
        }
    }
}

/// How a tick value becomes its label text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartNumberFormat {
    /// Decimal digits, for example `0.5` or `1200`.
    #[default]
    Plain,
    /// SI abbreviations from nano to exa, for example `1.5k`, `10M` or `2m`.
    Si,
    /// The value times 100 followed by `%`, so `0.999` is `99.9%`.
    Percent,
    /// Seconds as a UTC time of day, `HH:MM`. Unix timestamps work too.
    TimeOfDay,
    /// Seconds as a UTC time of day with seconds, `HH:MM:SS`.
    TimeOfDaySeconds,
}

/// Label formatting for value ticks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChartTickFormat {
    /// How numbers are written.
    pub number: ChartNumberFormat,
    /// Fixed decimals, at most 9. `None` picks enough decimals for the tick
    /// step and trims trailing zeros from SI labels. Time labels ignore it.
    pub decimals: Option<u8>,
    /// Text before every label, for example `$`.
    pub prefix: String,
    /// Text after every label, for example ` ms` or `/s`.
    pub suffix: String,
}

impl ChartTickFormat {
    /// A tick format that writes numbers as `number` does, with automatic decimals and no affixes.
    pub fn new(number: ChartNumberFormat) -> Self {
        Self {
            number,
            ..Self::default()
        }
    }

    /// Write labels with this many decimals; at most 9.
    pub fn with_decimals(mut self, decimals: u8) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Write text before every label.
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// Write text after every label.
    pub fn with_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    pub(crate) fn valid(&self) -> bool {
        self.decimals
            .is_none_or(|decimals| decimals <= MAX_DECIMALS)
            && !self
                .prefix
                .chars()
                .chain(self.suffix.chars())
                .any(char::is_control)
    }

    /// Format one value. Non-finite values format as an empty string.
    pub fn format(&self, value: f64) -> String {
        self.format_hinted(value, None)
    }

    /// Format with `hint` decimals when the format has none of its own.
    pub(crate) fn format_hinted(&self, value: f64, hint: Option<u8>) -> String {
        if !value.is_finite() {
            return String::new();
        }
        let decimals = self.decimals.map(|decimals| decimals.min(MAX_DECIMALS));
        let body = match self.number {
            ChartNumberFormat::Plain => match decimals.or(hint) {
                Some(decimals) => fixed(value, decimals),
                None => trimmed(value, 6),
            },
            ChartNumberFormat::Percent => {
                let percent = value * 100.0;
                let text = match decimals.or(hint) {
                    Some(decimals) => fixed(percent, decimals),
                    None => trimmed(percent, 2),
                };
                format!("{text}%")
            }
            ChartNumberFormat::Si => si(value, decimals),
            ChartNumberFormat::TimeOfDay => time_of_day(value, false),
            ChartNumberFormat::TimeOfDaySeconds => time_of_day(value, true),
        };
        format!("{}{body}{}", self.prefix, self.suffix)
    }
}

const MAX_DECIMALS: u8 = 9;

fn fixed(value: f64, decimals: u8) -> String {
    let text = format!("{value:.*}", usize::from(decimals));
    // Never show a negative zero such as `-0.0`.
    if text.starts_with('-') && text[1..].chars().all(|c| c == '0' || c == '.') {
        text[1..].to_owned()
    } else {
        text
    }
}

fn trimmed(value: f64, decimals: u8) -> String {
    let text = fixed(value, decimals);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn si(value: f64, decimals: Option<u8>) -> String {
    const PREFIXES: [&str; 11] = ["n", "µ", "m", "", "k", "M", "G", "T", "P", "E", ""];
    if value == 0.0 {
        return decimals.map_or_else(|| "0".to_owned(), |decimals| fixed(0.0, decimals));
    }
    let mut group = ((value.abs().log10() / 3.0).floor() as i32).clamp(-3, 6);
    loop {
        let scaled = value / 1000f64.powi(group);
        let text = match decimals {
            Some(decimals) => fixed(scaled, decimals),
            None => trimmed(scaled, 2),
        };
        // Rounding can carry into the next group, for example 999.996.
        let carried = text.trim_start_matches('-').parse::<f64>().unwrap_or(0.0) >= 1000.0;
        if carried && group < 6 {
            group += 1;
            continue;
        }
        return format!("{text}{}", PREFIXES[(group + 3) as usize]);
    }
}

fn time_of_day(value: f64, seconds: bool) -> String {
    let total = (value.round() % 86_400.0 + 86_400.0) % 86_400.0;
    let total = total as u32 % 86_400;
    let (hours, minutes, rest) = (total / 3600, total / 60 % 60, total % 60);
    if seconds {
        format!("{hours:02}:{minutes:02}:{rest:02}")
    } else {
        format!("{hours:02}:{minutes:02}")
    }
}

/// Ticks placed at data values and labelled from those values. Without
/// explicit values the axis chooses round values that fit: steps of 1, 2
/// and 5 on a linear axis (or whole clock units for time-of-day labels) and
/// whole powers on a logarithmic one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartTicks {
    /// How labels are written.
    pub format: ChartTickFormat,
    /// Explicit tick values. Values outside the axis, and values at or below
    /// zero on a logarithmic axis, are dropped.
    pub values: Vec<f64>,
    /// Mark unlabelled minor ticks on the axis rule: 2 to 9 times each
    /// power on a base-10 logarithmic axis and half steps on a linear one.
    pub minor: bool,
}

impl Eq for ChartTicks {}

impl ChartTicks {
    /// Generated ticks with `format`, no explicit values and no minor ticks.
    pub fn new(format: ChartTickFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    /// Place ticks at these values instead of generated ones.
    pub fn with_values(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        self.values = values.into_iter().collect();
        self
    }

    /// Mark unlabelled minor ticks on the axis rule.
    pub fn with_minor(mut self, minor: bool) -> Self {
        self.minor = minor;
        self
    }

    pub(crate) fn valid(&self) -> bool {
        self.format.valid() && self.values.iter().all(|value| value.is_finite())
    }
}

/// Which Y axis a dataset or horizontal annotation is measured against.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartAxisSide {
    /// The left Y axis.
    #[default]
    Left,
    /// The chart's second Y axis. The chart is rejected without one.
    Right,
}

/// How an annotation line is drawn. Glyphs, not colour, tell the styles
/// apart, so they survive `NO_COLOR` and monochrome terminals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartLineStyle {
    /// `─` and `│`.
    #[default]
    Solid,
    /// `╌` and `╎`.
    Dashed,
    /// `┈` and `┊`.
    Dotted,
}

impl ChartLineStyle {
    pub(crate) fn glyph(self, vertical: bool) -> &'static str {
        match (self, vertical) {
            (Self::Solid, false) => "─",
            (Self::Solid, true) => "│",
            (Self::Dashed, false) => "╌",
            (Self::Dashed, true) => "╎",
            (Self::Dotted, false) => "┈",
            (Self::Dotted, true) => "┊",
        }
    }
}

/// The shape of a chart annotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChartMark {
    /// A reference line across the plot at a Y value, such as a threshold.
    HorizontalLine(f64),
    /// A reference line down the plot at an X value, such as an event.
    VerticalLine(f64),
    /// A shaded band between two Y values, such as a warning zone.
    HorizontalBand(f64, f64),
    /// A shaded band between two X values, such as a maintenance window.
    VerticalBand(f64, f64),
}

impl ChartMark {
    fn values(self) -> [f64; 2] {
        match self {
            Self::HorizontalLine(value) | Self::VerticalLine(value) => [value, value],
            Self::HorizontalBand(from, to) | Self::VerticalBand(from, to) => [from, to],
        }
    }

    pub(crate) fn vertical(self) -> bool {
        matches!(self, Self::VerticalLine(_) | Self::VerticalBand(..))
    }

    pub(crate) fn band(self) -> bool {
        matches!(self, Self::HorizontalBand(..) | Self::VerticalBand(..))
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::HorizontalLine(_) => "horizontal_line",
            Self::VerticalLine(_) => "vertical_line",
            Self::HorizontalBand(..) => "horizontal_band",
            Self::VerticalBand(..) => "vertical_band",
        }
    }
}

/// A reference line or band drawn beneath the datasets, with an optional
/// label drawn above them.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartAnnotation {
    /// The line or band.
    pub mark: ChartMark,
    /// The label drawn above the datasets, if any.
    pub label: Option<AttributedRichText>,
    /// Line glyphs. Bands always use the `░` shade pattern.
    pub line: ChartLineStyle,
    /// Where the label sits along the mark: the left, middle or right of a
    /// horizontal mark, or the top, middle or bottom of a vertical one.
    pub label_position: crate::ChartAlignment,
    /// The Y axis of a horizontal mark. Vertical marks use the X axis.
    pub axis: ChartAxisSide,
    /// Applied over the `chart-threshold`, `chart-band` and
    /// `chart-annotation` stylesheet parts.
    pub style: Option<TextStyle>,
}

impl Eq for ChartAnnotation {}

impl ChartAnnotation {
    /// An annotation of `mark` with no label, measured against the left Y axis.
    pub fn new(mark: ChartMark) -> Self {
        Self {
            mark,
            label: None,
            line: ChartLineStyle::Solid,
            label_position: crate::ChartAlignment::End,
            axis: ChartAxisSide::Left,
            style: None,
        }
    }

    /// A horizontal reference line at `y`.
    pub fn horizontal_line(y: f64) -> Self {
        Self::new(ChartMark::HorizontalLine(y))
    }

    /// A vertical reference line at `x`.
    pub fn vertical_line(x: f64) -> Self {
        Self::new(ChartMark::VerticalLine(x))
    }

    /// A horizontal band from `from` to `to` on the Y axis.
    pub fn horizontal_band(from: f64, to: f64) -> Self {
        Self::new(ChartMark::HorizontalBand(from, to))
    }

    /// A vertical band from `from` to `to` on the X axis.
    pub fn vertical_band(from: f64, to: f64) -> Self {
        Self::new(ChartMark::VerticalBand(from, to))
    }

    /// Set the label.
    pub fn with_label(mut self, label: impl Into<AttributedRichText>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the line glyphs.
    pub fn with_line(mut self, line: ChartLineStyle) -> Self {
        self.line = line;
        self
    }

    /// Set where the label sits along the mark.
    pub fn with_label_position(mut self, position: crate::ChartAlignment) -> Self {
        self.label_position = position;
        self
    }

    /// Measure a horizontal mark against the left or right Y axis.
    pub fn with_axis(mut self, axis: ChartAxisSide) -> Self {
        self.axis = axis;
        self
    }

    /// Replace the default style.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub(crate) fn valid(&self, has_right: bool) -> bool {
        self.mark.values().iter().all(|value| value.is_finite())
            && (self.axis == ChartAxisSide::Left || (has_right && !self.mark.vertical()))
    }
}

/// One resolved tick: its normalized position from 0 to 1 along the axis,
/// its value and its label.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlacedTick {
    pub(crate) position: f64,
    pub(crate) value: f64,
    pub(crate) label: String,
}

/// Value ticks resolved for one axis length.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PlacedTicks {
    pub(crate) major: Vec<PlacedTick>,
    /// Normalized positions of minor ticks.
    pub(crate) minor: Vec<f64>,
}

/// The most ticks an axis considers before thinning them out.
const MAX_TICKS: f64 = 64.0;

/// Powers between labelled ticks on a logarithmic axis, from dense to
/// sparse. The last ones cover the whole exponent range of `f64`.
const LOG_STRIDES: [f64; 23] = [
    1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 100.0, 150.0,
    200.0, 250.0, 300.0, 400.0, 500.0, 600.0, 1000.0,
];

/// Resolve value ticks along `cells` cells of an axis.
/// `position` maps a value to its normalized position, or `None` when the
/// axis cannot show it.
pub(crate) fn place_ticks(
    ticks: &ChartTicks,
    scale: ChartScale,
    (min, max): (f64, f64),
    cells: u16,
    vertical: bool,
) -> PlacedTicks {
    let Some((low, high)) = scale.transform(min).zip(scale.transform(max)) else {
        return PlacedTicks::default();
    };
    let position = |value: f64| {
        let t = scale.transform(value)?;
        let normalized = (t / 2.0 - low / 2.0) / (high / 2.0 - low / 2.0);
        (-1e-9..=1.0 + 1e-9)
            .contains(&normalized)
            .then_some(normalized.clamp(0.0, 1.0))
    };
    let label = |value: f64, hint: Option<u8>| ticks.format.format_hinted(value, hint);
    if !ticks.values.is_empty() {
        let major = ticks
            .values
            .iter()
            .filter_map(|&value| {
                Some(PlacedTick {
                    position: position(value)?,
                    value,
                    label: label(value, None),
                })
            })
            .collect();
        return PlacedTicks {
            major,
            minor: Vec::new(),
        };
    }
    let fits = |major: &[PlacedTick]| fits(major, cells, vertical);
    if scale.is_log() {
        let base = scale.base();
        let first = (low - 1e-9).ceil();
        let last = (high + 1e-9).floor();
        if first <= last {
            for stride in LOG_STRIDES {
                if (last - first) / stride + 1.0 > MAX_TICKS {
                    continue;
                }
                let start = (first / stride).ceil() * stride;
                let mut major = Vec::new();
                let mut exponent = start;
                while exponent <= last {
                    let value = base.powf(exponent);
                    let hint = if exponent < 0.0 {
                        Some(decimals_for(value))
                    } else {
                        Some(0)
                    };
                    let hint = match ticks.format.number {
                        ChartNumberFormat::Percent => hint.map(|h| h.saturating_sub(2)),
                        _ => hint,
                    };
                    if let Some(position) = position(value) {
                        major.push(PlacedTick {
                            position,
                            value,
                            label: label(value, hint),
                        });
                    }
                    exponent += stride;
                }
                if fits(&major) || major.len() <= 1 {
                    let mut minor = Vec::new();
                    if ticks.minor && scale == ChartScale::Log10 && stride == 1.0 {
                        let mut exponent = (low - 1e-9).floor();
                        while exponent <= last {
                            for multiple in 2..=9 {
                                let value = f64::from(multiple) * 10f64.powf(exponent);
                                minor.extend(position(value));
                            }
                            exponent += 1.0;
                        }
                    }
                    return PlacedTicks { major, minor };
                }
            }
            return PlacedTicks::default();
        }
        // No whole power inside the range: fall back to round linear values.
    }
    let span = max / 2.0 - min / 2.0;
    let time = matches!(
        ticks.format.number,
        ChartNumberFormat::TimeOfDay | ChartNumberFormat::TimeOfDaySeconds
    );
    for step in step_candidates(span, time) {
        let first = (min / step).ceil();
        let last = (max / step).floor();
        if !(first.is_finite() && last.is_finite()) || last - first + 1.0 > MAX_TICKS {
            continue;
        }
        let hint = match ticks.format.number {
            ChartNumberFormat::Percent => Some(decimals_for(step * 100.0)),
            _ => Some(decimals_for(step)),
        };
        let values = (0..=(last - first) as i64).map(|index| {
            let value = (first + index as f64) * step;
            if value.abs() < step * 1e-9 {
                0.0
            } else {
                value
            }
        });
        let major: Vec<_> = values
            .filter_map(|value| {
                Some(PlacedTick {
                    position: position(value)?,
                    value,
                    label: label(value, hint),
                })
            })
            .collect();
        if fits(&major) || major.len() <= 1 {
            let minor = if ticks.minor {
                let half = step / 2.0;
                (0..=(last - first) as i64 + 1)
                    .filter_map(|index| position((first + index as f64) * step - half))
                    .collect()
            } else {
                Vec::new()
            };
            return PlacedTicks { major, minor };
        }
    }
    PlacedTicks::default()
}

/// The decimals needed to show `step` without rounding it away.
fn decimals_for(step: f64) -> u8 {
    if !(step.is_finite() && step > 0.0) {
        return 0;
    }
    let mut decimals = 0u8;
    let mut scaled = step;
    while decimals < MAX_DECIMALS && (scaled - scaled.round()).abs() > 1e-6 * scaled.max(1.0) {
        scaled *= 10.0;
        decimals += 1;
    }
    decimals
}

/// Candidate steps from fine to coarse. The last candidate leaves at most
/// one tick inside the range.
fn step_candidates(half_span: f64, time: bool) -> Vec<f64> {
    if !(half_span.is_finite() && half_span > 0.0) {
        return Vec::new();
    }
    let span = half_span * 2.0;
    let mut steps = Vec::new();
    if time {
        steps.extend([
            1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
            7200.0, 10800.0, 21600.0, 43200.0, 86400.0,
        ]);
        steps.retain(|&step| span / step <= MAX_TICKS);
        let mut day = 86400.0 * 2.0;
        while span / day >= 1.0 {
            steps.push(day);
            day *= 2.0;
        }
        steps.push(day);
        return steps;
    }
    let exponent = (half_span.log10() + 2f64.log10() - MAX_TICKS.log10()).floor() as i32;
    for power in exponent..=exponent + 4 {
        for multiple in [1.0, 2.0, 5.0] {
            let step = multiple * 10f64.powi(power);
            if step.is_finite() && step > 0.0 {
                steps.push(step);
            }
        }
    }
    steps
}

/// Whether labels at these positions stay apart: two rows between vertical
/// labels, and one blank column between horizontal labels.
fn fits(major: &[PlacedTick], cells: u16, vertical: bool) -> bool {
    let limit = f64::from(cells.saturating_sub(1));
    let width = |tick: &PlacedTick| f64::from(crate::cell_plot::text_width(&tick.label));
    if !vertical && major.iter().any(|tick| width(tick) > f64::from(cells)) {
        return false;
    }
    major.windows(2).all(|pair| {
        // Compare the cells the ticks are drawn at, each rounded on its own.
        let cell = |tick: &PlacedTick| (tick.position * limit).round();
        let distance = (cell(&pair[1]) - cell(&pair[0])).abs();
        if vertical {
            distance >= 2.0
        } else {
            distance >= width(&pair[0]).max(width(&pair[1])) + 1.0
        }
    })
}

/// Where an annotation lands in cells: a row or column for a line, or an
/// inclusive range of rows or columns for a band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extent {
    Row(u16),
    Column(u16),
    Rows(u16, u16),
    Columns(u16, u16),
}

impl ChartPresentation {
    /// A linear view for a dataset on a logarithmic axis or on the second Y
    /// axis: a presentation over the linear ranges of the dataset's axes, and
    /// the dataset's samples in that space. Samples a logarithmic axis cannot
    /// show are dropped, and a line or area is split into runs at them, so an
    /// isolated sample is drawn as a point. `None` when the dataset plots
    /// directly, which keeps every other chart on its original path.
    pub(crate) fn linear_view(
        &self,
        dataset: &ChartDataset,
    ) -> Option<(ChartPresentation, Vec<ChartDataset>)> {
        let y = self.y_axis(dataset.axis);
        if !self.x.scale.is_log() && !y.scale.is_log() && dataset.axis == ChartAxisSide::Left {
            return None;
        }
        let linear = |axis: &ChartAxis| {
            let transform = |value| axis.scale.transform(value).unwrap_or(value);
            ChartAxis::new(transform(axis.min), transform(axis.max))
        };
        let view = ChartPresentation::new(self.rows, linear(&self.x), linear(y));
        // A baseline at or below zero on a log axis reaches its minimum.
        let baseline = y
            .scale
            .transform(dataset.baseline)
            .unwrap_or(f64::NEG_INFINITY);
        let run = || ChartDataset::new(dataset.kind, []).with_baseline(baseline);
        let split = matches!(
            dataset.kind,
            ChartDatasetKind::Line | ChartDatasetKind::Area
        );
        let mut runs = vec![run()];
        for &(px, py) in &dataset.points {
            match self.x.scale.transform(px).zip(y.scale.transform(py)) {
                Some(point) => runs.last_mut().expect("one run").points.push(point),
                None if split && runs.last().is_some_and(|run| !run.points.is_empty()) => {
                    runs.push(run());
                }
                None => {}
            }
        }
        runs.retain(|run| !run.points.is_empty());
        Some((view, runs))
    }

    /// The cells an annotation covers at this layout, or `None` when it
    /// lies outside its axis or a logarithmic axis cannot show its value.
    pub(crate) fn annotation_extent(
        &self,
        annotation: &ChartAnnotation,
        layout: &Layout,
    ) -> Option<Extent> {
        const SLACK: f64 = 1e-9;
        let vertical = annotation.mark.vertical();
        let (axis, cells) = if vertical {
            (&self.x, layout.width)
        } else {
            (self.y_axis(annotation.axis), layout.height)
        };
        if cells == 0 {
            return None;
        }
        let to_cell = |position: f64| -> u16 {
            let offset = cell_offset(position.clamp(0.0, 1.0), cells) as u16;
            if vertical {
                layout.x0 + offset
            } else {
                cells - 1 - offset
            }
        };
        let [from, to] = annotation.mark.values();
        if annotation.mark.band() {
            // A band edge a logarithmic axis cannot show reaches its minimum.
            let edge = |value| axis.position(value).unwrap_or(f64::NEG_INFINITY);
            let (low, high) = (edge(from).min(edge(to)), edge(from).max(edge(to)));
            if high < -SLACK || low > 1.0 + SLACK {
                return None;
            }
            let (a, b) = (to_cell(low), to_cell(high));
            Some(if vertical {
                Extent::Columns(a, b)
            } else {
                Extent::Rows(b, a)
            })
        } else {
            let position = axis.position(from)?;
            if !(-SLACK..=1.0 + SLACK).contains(&position) {
                return None;
            }
            let cell = to_cell(position);
            Some(if vertical {
                Extent::Column(cell)
            } else {
                Extent::Row(cell)
            })
        }
    }

    /// Draw bands and reference lines beneath the datasets.
    pub(crate) fn draw_annotation_marks(
        &self,
        grid: &mut Grid,
        layout: &Layout,
        parts: Option<&WidgetParts>,
    ) {
        let (left, right) = (layout.x0, layout.x0 + layout.width);
        for annotation in &self.annotations {
            let Some(extent) = self.annotation_extent(annotation, layout) else {
                continue;
            };
            let part = if annotation.mark.band() {
                Part::ChartBand
            } else {
                Part::ChartThreshold
            };
            let paint = paint(parts, part, annotation.style);
            let mut put = |column: u16, row: u16, glyph: &str| {
                let mut style = paint.style;
                if style.background.is_none() {
                    style.background = grid.background_at(column, row);
                }
                grid.put(i32::from(column), row, glyph, 1, style, paint.attributes);
            };
            match extent {
                Extent::Row(row) => {
                    for column in left..right {
                        put(column, row, annotation.line.glyph(false));
                    }
                }
                Extent::Column(column) => {
                    for row in 0..layout.height {
                        put(column, row, annotation.line.glyph(true));
                    }
                }
                Extent::Rows(top, bottom) => {
                    for row in top..=bottom {
                        for column in left..right {
                            put(column, row, BAND);
                        }
                    }
                }
                Extent::Columns(first, last) => {
                    for row in 0..layout.height {
                        for column in first..=last {
                            put(column, row, BAND);
                        }
                    }
                }
            }
        }
    }

    /// Draw annotation labels above the datasets. A label that does not fit
    /// inside the plot is omitted.
    pub(crate) fn draw_annotation_labels(
        &self,
        grid: &mut Grid,
        layout: &Layout,
        parts: Option<&WidgetParts>,
    ) {
        use crate::ChartAlignment::{Center, End, Start};
        let (left, width, height) = (layout.x0, layout.width, layout.height);
        for annotation in &self.annotations {
            let Some(label) = &annotation.label else {
                continue;
            };
            let Some(extent) = self.annotation_extent(annotation, layout) else {
                continue;
            };
            let size = text_width(label);
            if size == 0 || size > width {
                continue;
            }
            let paint = paint(parts, Part::ChartAnnotation, annotation.style);
            let row_at = match annotation.label_position {
                Start => 0,
                Center => (height - 1) / 2,
                End => height - 1,
            };
            let (column, row, padded) = match extent {
                Extent::Row(row) | Extent::Rows(row, _) => {
                    // Pad with a blank either side, and keep one line cell
                    // visible at the near edge, when the plot has room.
                    let padded = size + 2 <= width;
                    let total = size + 2 * u16::from(padded);
                    let inset = (width - total).min(1);
                    let start = match annotation.label_position {
                        Start => left + inset,
                        Center => left + (width - total) / 2,
                        End => left + width - total - inset,
                    };
                    (start, row, padded)
                }
                Extent::Column(column) => {
                    let column = if column + 1 + size <= left + width {
                        column + 1
                    } else if column >= left + size {
                        column - size
                    } else {
                        continue;
                    };
                    (column, row_at, false)
                }
                Extent::Columns(first, _) => (first.min(left + width - size), row_at, false),
            };
            let mut column = i32::from(column);
            if padded {
                let end = column + 1 + i32::from(size);
                grid.put(column, row, " ", 1, paint.style, paint.attributes);
                grid.put(end, row, " ", 1, paint.style, paint.attributes);
                column += 1;
            }
            grid.text_painted(column, row, label, paint);
        }
    }

    /// Axis scales, value ticks, the plot rectangle and annotation
    /// placement at a size, for `widget_state`.
    pub(crate) fn axes_report(&self, columns: u16, height: u16) -> serde_json::Value {
        use serde_json::json;
        // A live chart reports the axis it paints, not the declared one.
        if let Some(view) = self.live_view() {
            return view.axes_report(columns, height);
        }
        let Some(layout) = self.layout(columns, height) else {
            return json!({});
        };
        let ticks = |placed: &Option<PlacedTicks>, vertical: bool| -> serde_json::Value {
            let cells = if vertical {
                layout.height
            } else {
                layout.width
            };
            let Some(placed) = placed else {
                return json!([]);
            };
            placed
                .major
                .iter()
                .map(|tick| {
                    let offset = cell_offset(tick.position, cells);
                    let offset = if vertical {
                        i32::from(cells) - 1 - offset
                    } else {
                        i32::from(layout.x0) + offset
                    };
                    json!({"value": tick.value, "label": tick.label, "offset": offset})
                })
                .collect()
        };
        let axis = |axis: &ChartAxis, placed: &Option<PlacedTicks>, vertical: bool| {
            json!({
                "scale": axis.scale.name(),
                "min": axis.min,
                "max": axis.max,
                "ticks": ticks(placed, vertical),
            })
        };
        let mut axes = json!({
            "x": axis(&self.x, &layout.x_placed, false),
            "y": axis(&self.y, &layout.y_placed, true),
        });
        if let Some(y2) = &self.y2 {
            axes["y2"] = axis(y2, &layout.y2_placed, true);
        }
        let annotations: Vec<_> = self
            .annotations
            .iter()
            .map(|annotation| {
                let extent = self.annotation_extent(annotation, &layout);
                let mut state =
                    json!({"kind": annotation.mark.name(), "visible": extent.is_some()});
                match extent {
                    Some(Extent::Row(row)) => state["row"] = json!(row),
                    Some(Extent::Column(column)) => state["column"] = json!(column),
                    Some(Extent::Rows(top, bottom)) => state["rows"] = json!([top, bottom]),
                    Some(Extent::Columns(first, last)) => state["columns"] = json!([first, last]),
                    None => {}
                }
                state
            })
            .collect();
        json!({
            "plot": {"x": layout.x0, "y": 0, "width": layout.width, "height": layout.height},
            "axes": axes,
            "annotations": annotations,
        })
    }
}

/// The band shade. A pattern rather than a colour, so bands survive
/// `NO_COLOR` and monochrome terminals.
const BAND: &str = "░";

/// The paint for an annotation: its own style over its stylesheet part.
fn paint(parts: Option<&WidgetParts>, part: Part, style: Option<TextStyle>) -> PartStyle {
    let layered = PartStyle::layer(
        parts.and_then(|parts| parts.get(part)),
        PartStyle::default(),
    );
    style.map_or(layered, |style| PartStyle::from(style).over(layered))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(number: ChartNumberFormat) -> ChartTickFormat {
        ChartTickFormat::new(number)
    }

    #[test]
    fn plain_and_fixed_labels() {
        assert_eq!(format(ChartNumberFormat::Plain).format(1200.0), "1200");
        assert_eq!(format(ChartNumberFormat::Plain).format(0.125), "0.125");
        assert_eq!(format(ChartNumberFormat::Plain).format(-0.0), "0");
        let fixed = format(ChartNumberFormat::Plain).with_decimals(2);
        assert_eq!(fixed.format(1.23456), "1.23");
        assert_eq!(fixed.format(-0.001), "0.00");
        assert_eq!(fixed.format(f64::NAN), "");
    }

    #[test]
    fn si_labels() {
        let si = format(ChartNumberFormat::Si);
        let labels: Vec<_> = [0.0, 1.0, 10.0, 100.0, 1e3, 1500.0, 1e6, 2.5e9, 0.002, -4e3]
            .map(|value| si.format(value))
            .into();
        assert_eq!(
            labels,
            [
                "0", "1", "10", "100", "1k", "1.5k", "1M", "2.5G", "2m", "-4k"
            ]
        );
        assert_eq!(si.format(999_999.0), "1M");
        assert_eq!(si.clone().with_decimals(1).format(1e3), "1.0k");
        assert_eq!(si.with_suffix("B").format(2048.0), "2.05kB");
    }

    #[test]
    fn percent_and_time_labels() {
        let percent = format(ChartNumberFormat::Percent);
        assert_eq!(percent.format(0.999), "99.9%");
        assert_eq!(percent.format(1.0), "100%");
        let time = format(ChartNumberFormat::TimeOfDay);
        assert_eq!(time.format(0.0), "00:00");
        assert_eq!(time.format(3600.0 * 13.5), "13:30");
        assert_eq!(time.format(-60.0), "23:59");
        assert_eq!(time.format(1_733_400_000.0), "12:00");
        let seconds = format(ChartNumberFormat::TimeOfDaySeconds).with_prefix("t=");
        assert_eq!(seconds.format(3661.0), "t=01:01:01");
    }

    fn labels(placed: &PlacedTicks) -> Vec<&str> {
        placed
            .major
            .iter()
            .map(|tick| tick.label.as_str())
            .collect()
    }

    #[test]
    fn linear_ticks_are_round_and_fit() {
        let ticks = ChartTicks::default();
        let placed = place_ticks(&ticks, ChartScale::Linear, (0.0, 1.0), 11, true);
        assert_eq!(labels(&placed), ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]);
        let placed = place_ticks(&ticks, ChartScale::Linear, (0.0, 100.0), 20, false);
        assert_eq!(labels(&placed), ["0", "20", "40", "60", "80", "100"]);
        let placed = place_ticks(&ticks, ChartScale::Linear, (-3.0, 7.0), 5, true);
        assert_eq!(labels(&placed), ["0", "5"]);
        let placed = place_ticks(&ticks, ChartScale::Linear, (0.0, 1.0), 1, true);
        assert!(placed.major.len() <= 1);
    }

    #[test]
    fn log_ticks_sit_on_powers_with_minor_ticks() {
        let ticks = ChartTicks::new(format(ChartNumberFormat::Si)).with_minor(true);
        let placed = place_ticks(&ticks, ChartScale::Log10, (1.0, 1e6), 13, true);
        assert_eq!(
            labels(&placed),
            ["1", "10", "100", "1k", "10k", "100k", "1M"]
        );
        assert_eq!(placed.minor.len(), 6 * 8);
        let placed = place_ticks(&ticks, ChartScale::Log10, (1.0, 1e6), 7, true);
        assert_eq!(labels(&placed), ["1", "100", "10k", "1M"]);
        assert!(placed.minor.is_empty());
        let base2 = ChartTicks::default();
        let placed = place_ticks(&base2, ChartScale::Log2, (1.0, 16.0), 9, true);
        assert_eq!(labels(&placed), ["1", "2", "4", "8", "16"]);
        // No power inside: round linear values on the log axis.
        let placed = place_ticks(&base2, ChartScale::Log10, (20.0, 80.0), 9, true);
        assert_eq!(labels(&placed), ["20", "40", "60", "80"]);
    }

    #[test]
    fn explicit_values_drop_invisible_ones() {
        let ticks = ChartTicks::new(format(ChartNumberFormat::Percent))
            .with_values([-1.0, 0.0, 0.5, 0.999, 2.0]);
        let placed = place_ticks(&ticks, ChartScale::Log10, (0.1, 1.0), 10, true);
        assert_eq!(labels(&placed), ["50%", "99.9%"]);
    }

    #[test]
    fn time_ticks_use_clock_units() {
        let ticks = ChartTicks::new(format(ChartNumberFormat::TimeOfDay));
        let placed = place_ticks(&ticks, ChartScale::Linear, (0.0, 86400.0), 40, false);
        assert_eq!(
            labels(&placed),
            ["00:00", "06:00", "12:00", "18:00", "00:00"]
        );
    }
}
