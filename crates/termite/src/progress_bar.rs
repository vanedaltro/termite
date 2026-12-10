//! A fractional progress bar with an optional gradient and independent status slots.

use std::time::Duration;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, TextAlign, TextAttributeOverrides, TextOverflow,
    TextSpan, TextStyle,
};

/// Cells reserved for the right-aligned percentage slot.
const PERCENTAGE_COLUMNS: u16 = 5;
/// Cells reserved for the right-aligned ETA slot.
const ETA_COLUMNS: u16 = 9;
/// Seconds of recent samples used to estimate speed.
const ESTIMATION_PERIOD: f64 = 60.0;
/// The longest extrapolation after the last sample.
const EXTRAPOLATE_PERIOD: f64 = 30.0;
/// Samples kept before old samples outside the estimation period are pruned.
const PRUNE_LENGTH: usize = 100;

const BAR: char = '━';
const HALF_RIGHT: char = '╸';
const HALF_LEFT: char = '╺';

/// One color stop of a progress gradient. Positions run from 0 to 1.
#[derive(Debug, Clone, Copy)]
pub struct GradientStop {
    /// Where the stop sits, from 0 to 1.
    pub position: f64,
    /// The color at that position.
    pub color: Color,
}

impl PartialEq for GradientStop {
    fn eq(&self, other: &Self) -> bool {
        self.position.to_bits() == other.position.to_bits() && self.color == other.color
    }
}

impl Eq for GradientStop {}

impl GradientStop {
    /// A stop of `color` at `position`.
    pub const fn new(position: f64, color: Color) -> Self {
        Self { position, color }
    }

    /// Evenly spaced stops for two or more colors.
    pub fn even(colors: &[Color]) -> Vec<Self> {
        let last = colors.len().saturating_sub(1).max(1) as f64;
        colors
            .iter()
            .enumerate()
            .map(|(index, &color)| Self::new(index as f64 / last, color))
            .collect()
    }
}

/// The glyph style for the filled or unfilled part of a progress track.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgressBarSegment {
    /// Colors and weight.
    pub style: TextStyle,
    /// Inline attributes.
    pub attributes: TextAttributeOverrides,
}

impl ProgressBarSegment {
    /// A segment with `style` and no attribute overrides.
    pub const fn new(style: TextStyle) -> Self {
        Self {
            style,
            attributes: TextAttributeOverrides {
                dim: None,
                italic: None,
                overline: None,
                underline: None,
                underline_color: None,
                blink: None,
                reverse: None,
                hidden: None,
                strike: None,
            },
        }
    }

    fn span(self, text: String, foreground: Option<Color>) -> AttributedTextSpan {
        let mut style = self.style;
        if foreground.is_some() {
            style.foreground = foreground;
        }
        AttributedTextSpan {
            span: TextSpan::plain(text).styled(style),
            attributes: self.attributes,
        }
    }
}

/// Speed samples for the ETA slot, retained across mounted replacement.
#[derive(Debug, Clone, Default)]
struct ProgressEta {
    /// The total the samples were taken against; `None` before the first observation.
    observed: Option<Option<u64>>,
    samples: Vec<(f64, f64)>,
}

impl PartialEq for ProgressEta {
    fn eq(&self, other: &Self) -> bool {
        self.observed == other.observed
            && self.samples.len() == other.samples.len()
            && self
                .samples
                .iter()
                .zip(&other.samples)
                .all(|(a, b)| a.0.to_bits() == b.0.to_bits() && a.1.to_bits() == b.1.to_bits())
    }
}

impl Eq for ProgressEta {}

impl ProgressEta {
    fn observe(&mut self, now: Duration, total: Option<f64>, ratio: Option<f64>) {
        let total_bits = total.map(f64::to_bits);
        if self.observed != Some(total_bits) {
            self.samples.clear();
            self.observed = Some(total_bits);
        }
        let Some(ratio) = ratio.filter(|_| total.is_some_and(|total| total > 0.0)) else {
            return;
        };
        let time = now.as_secs_f64();
        match self.samples.last() {
            Some(&(_, last)) if last.to_bits() == ratio.to_bits() => return,
            Some(&(_, last)) if last > ratio => self.samples.clear(),
            _ => {}
        }
        self.samples.push((time, ratio));
        if self.samples.len() > PRUNE_LENGTH {
            let cutoff = time - ESTIMATION_PERIOD;
            let keep = self
                .samples
                .iter()
                .position(|&(at, _)| at >= cutoff)
                .unwrap_or(self.samples.len())
                .min(self.samples.len() - 10);
            self.samples.drain(..keep);
        }
    }

    fn progress_at(&self, time: f64) -> (f64, f64) {
        let index = self.samples.partition_point(|&(at, _)| at < time);
        if index >= self.samples.len() {
            return self.samples[self.samples.len() - 1];
        }
        if index == 0 {
            return self.samples[0];
        }
        let (time1, progress1) = self.samples[index - 1];
        let (time2, progress2) = self.samples[index];
        let factor = (time - time1) / (time2 - time1);
        (time, progress1 + (progress2 - progress1) * factor)
    }

    fn speed(&self) -> Option<f64> {
        if self.samples.len() < 2 {
            return None;
        }
        let (recent, progress2) = self.samples[self.samples.len() - 1];
        let (start, progress1) = self.progress_at(recent - ESTIMATION_PERIOD);
        let elapsed = recent - start;
        if elapsed < 1.0 {
            return None;
        }
        Some((progress2 - progress1) / elapsed)
    }

    /// Whole seconds until completion, and whether the estimate changes as time passes.
    fn estimate(&self, now: Duration) -> (Option<u64>, bool) {
        let Some(speed) = self.speed().filter(|speed| *speed > 0.0) else {
            return (None, false);
        };
        let (recent, progress) = self.samples[self.samples.len() - 1];
        let remaining = 1.0 - progress;
        if remaining <= 0.0 {
            return (Some(0), false);
        }
        let since = (now.as_secs_f64() - recent).max(0.0);
        let extrapolated = speed * since.min(EXTRAPOLATE_PERIOD);
        let eta = ((remaining - extrapolated) / speed).max(1.0).ceil();
        let live = since < EXTRAPOLATE_PERIOD && eta > 1.0;
        (Some(eta.min(u64::MAX as f64) as u64), live)
    }
}

/// A one-row progress presentation: a track sized to the remaining width,
/// followed by optional percentage and ETA slots.
///
/// A missing total shows an indeterminate track and unknown status, and a zero
/// total shows completion. Gradient stops color the filled and partially
/// filled cells, while unfilled cells keep the track segment.
#[derive(Debug, Clone)]
pub struct ProgressBar {
    /// The completed amount.
    pub progress: f64,
    /// The amount that completes the bar; `None` is indeterminate.
    pub total: Option<f64>,
    /// Caller-supplied offset of the indeterminate highlight.
    pub phase: u64,
    /// Color stops for the filled cells; empty uses the bar segment.
    pub gradient: Vec<GradientStop>,
    /// The filled part's style.
    pub bar: ProgressBarSegment,
    /// The unfilled track's style.
    pub track: ProgressBarSegment,
    /// Show the bar. On by default.
    pub show_bar: bool,
    /// Show the percentage. On by default.
    pub show_percentage: bool,
    /// Show the estimated time remaining. On by default.
    pub show_eta: bool,
    eta: ProgressEta,
}

/// Bitwise equality keeps scene comparisons total for the floating-point fields.
impl PartialEq for ProgressBar {
    fn eq(&self, other: &Self) -> bool {
        self.progress.to_bits() == other.progress.to_bits()
            && self.total.map(f64::to_bits) == other.total.map(f64::to_bits)
            && self.phase == other.phase
            && self.gradient == other.gradient
            && self.bar == other.bar
            && self.track == other.track
            && self.show_bar == other.show_bar
            && self.show_percentage == other.show_percentage
            && self.show_eta == other.show_eta
            && self.eta == other.eta
    }
}

impl Eq for ProgressBar {}

impl Default for ProgressBar {
    fn default() -> Self {
        Self {
            progress: 0.0,
            total: None,
            phase: 0,
            gradient: Vec::new(),
            bar: ProgressBarSegment::new(TextStyle {
                foreground: Some(Color::Cyan),
                ..TextStyle::default()
            }),
            track: ProgressBarSegment::new(TextStyle {
                foreground: Some(Color::Indexed(240)),
                ..TextStyle::default()
            }),
            show_bar: true,
            show_percentage: true,
            show_eta: true,
            eta: ProgressEta::default(),
        }
    }
}

/// The painted text of a progress bar and whether its ETA counts down without new samples.
pub(crate) struct ProgressBarDisplay {
    pub(crate) text: AttributedRichText,
    pub(crate) live_eta: bool,
}

impl ProgressBar {
    /// A bar at `progress` out of `total`; `None` is an indeterminate total.
    pub fn new(progress: f64, total: Option<f64>) -> Self {
        Self {
            progress,
            total,
            ..Self::default()
        }
    }

    /// Color filled cells from gradient stops.
    #[must_use]
    pub fn with_gradient(mut self, stops: Vec<GradientStop>) -> Self {
        self.gradient = stops;
        self
    }

    /// Choose which of the track, percentage and ETA slots are shown.
    #[must_use]
    pub fn with_slots(mut self, bar: bool, percentage: bool, eta: bool) -> Self {
        self.show_bar = bar;
        self.show_percentage = percentage;
        self.show_eta = eta;
        self
    }

    /// Style the filled and unfilled parts of the track.
    #[must_use]
    pub fn with_segments(mut self, bar: ProgressBarSegment, track: ProgressBarSegment) -> Self {
        self.bar = bar;
        self.track = track;
        self
    }

    /// Finite, non-negative values and an ordered gradient from 0 to 1 whose
    /// colors resolve to RGB.
    pub fn valid(&self) -> bool {
        let finite = |value: f64| value.is_finite() && value >= 0.0;
        finite(self.progress)
            && self.total.is_none_or(finite)
            && (self.gradient.is_empty()
                || (self.gradient.len() >= 2
                    && self.gradient[0].position == 0.0
                    && self.gradient[self.gradient.len() - 1].position == 1.0
                    && self.gradient.windows(2).all(|pair| {
                        pair[0].position <= pair[1].position && pair[1].position.is_finite()
                    })
                    && self.gradient.iter().all(|stop| stop.color.rgb().is_some())))
    }

    /// The completed fraction, `None` while the total is unknown.
    pub fn ratio(&self) -> Option<f64> {
        self.total.map(|total| {
            if total > 0.0 {
                (self.progress / total).clamp(0.0, 1.0)
            } else {
                1.0
            }
        })
    }

    /// The percentage slot's text.
    pub fn percentage_text(&self) -> String {
        self.ratio().map_or_else(
            || "--%".to_owned(),
            |ratio| format!("{}%", (ratio * 100.0).round_ties_even() as u32),
        )
    }

    /// Keep retained ETA samples from the previously mounted bar.
    pub(crate) fn retain(&mut self, previous: &Self) {
        self.eta = previous.eta.clone();
    }

    /// Record the current progress at `now`. A changed or unknown total resets the estimate.
    pub(crate) fn observe(&mut self, now: Duration) {
        let ratio = self.ratio();
        self.eta.observe(now, self.total, ratio);
    }

    /// Whole seconds until completion, or `None` when no estimate is available.
    pub fn eta(&self, now: Duration) -> Option<u64> {
        self.total?;
        self.eta.estimate(now).0
    }

    pub(crate) fn display(&self, columns: u16, now: Duration) -> ProgressBarDisplay {
        let mut live_eta = false;
        let percentage = self.show_percentage.then(|| self.percentage_text());
        let eta = self.show_eta.then(|| {
            let (eta, live) = if self.total.is_some() {
                self.eta.estimate(now)
            } else {
                (None, false)
            };
            live_eta = live;
            eta_text(eta)
        });
        let reserved = u16::from(self.show_percentage) * PERCENTAGE_COLUMNS
            + u16::from(self.show_eta) * ETA_COLUMNS;
        let mut spans = Vec::new();
        if self.show_bar {
            let width = columns.saturating_sub(reserved);
            spans.extend(match self.ratio() {
                Some(ratio) => self.determinate(width, ratio),
                None => self.indeterminate(width),
            });
        }
        for (text, width) in [(percentage, PERCENTAGE_COLUMNS), (eta, ETA_COLUMNS)] {
            if let Some(text) = text {
                spans.push(TextSpan::plain(format!("{text:>w$}", w = usize::from(width))).into());
            }
        }
        ProgressBarDisplay {
            text: AttributedRichText::new(spans)
                .with_flow(TextAlign::Start, TextOverflow::Clip)
                .with_viewport(0, 0, Some(1)),
            live_eta,
        }
    }

    fn determinate(&self, width: u16, ratio: f64) -> Vec<AttributedTextSpan> {
        let width_f = f64::from(width);
        let end = ((width_f * ratio) * 2.0).round_ties_even() / 2.0;
        let full = end.floor() as u16;
        let half = end > f64::from(full);
        let mut spans = Vec::new();
        if end <= 0.0 {
            spans.push(self.track.span(repeat(BAR, width), None));
            return spans;
        }
        let filled = full + u16::from(half);
        for offset in 0..filled {
            let symbol = if half && offset == full {
                HALF_RIGHT
            } else {
                BAR
            };
            let color = self.gradient_color(offset, filled, width);
            spans.push(self.bar.span(symbol.to_string(), color));
        }
        if filled < width {
            let mut tail = String::new();
            if !half {
                tail.push(HALF_LEFT);
            }
            tail.push_str(&repeat(BAR, width - filled - u16::from(!half)));
            spans.push(self.track.span(tail, None));
        }
        merge(spans)
    }

    /// The gradient color of filled cell `offset`. Like the upstream renderer,
    /// the leading edge takes the first stop and earlier cells move along the gradient.
    fn gradient_color(&self, offset: u16, filled: u16, width: u16) -> Option<Color> {
        if self.gradient.is_empty() {
            return None;
        }
        let span = f64::from(width.saturating_sub(1));
        let position = if span == 0.0 {
            0.0
        } else {
            f64::from(filled - offset) / span
        };
        Some(sample_gradient(&self.gradient, position))
    }

    fn indeterminate(&self, width: u16) -> Vec<AttributedTextSpan> {
        if width == 0 {
            return Vec::new();
        }
        let highlight = (width / 4).max(1);
        let start = (self.phase % u64::from(width)) as u16;
        let lit = highlight.min(width - start);
        let mut spans = Vec::new();
        if start > 0 {
            spans.push(self.track.span(repeat(BAR, start), None));
        }
        spans.push(self.bar.span(repeat(BAR, lit), None));
        if start + lit < width {
            spans.push(self.track.span(repeat(BAR, width - start - lit), None));
        }
        spans
    }
}

fn repeat(symbol: char, count: u16) -> String {
    std::iter::repeat_n(symbol, usize::from(count)).collect()
}

/// Join neighboring cells that resolved to identical styles.
fn merge(spans: Vec<AttributedTextSpan>) -> Vec<AttributedTextSpan> {
    let mut merged: Vec<AttributedTextSpan> = Vec::with_capacity(spans.len());
    for run in spans {
        if let Some(last) = merged.last_mut()
            && last.attributes == run.attributes
            && last.span.style == run.span.style
            && last.span.target == run.span.target
        {
            last.span.text.push_str(&run.span.text);
        } else {
            merged.push(run);
        }
    }
    merged
}

/// Blend between the stops around `position`, truncating each channel.
pub(crate) fn sample_gradient(stops: &[GradientStop], position: f64) -> Color {
    let rgb = |color: Color| color.rgb().unwrap_or([0, 0, 0]);
    let position = position.clamp(0.0, 1.0);
    let upper = stops
        .iter()
        .position(|stop| stop.position >= position)
        .unwrap_or(stops.len() - 1);
    if upper == 0 || stops[upper].position == position {
        let [red, green, blue] = rgb(stops[upper].color);
        return Color::Rgb(red, green, blue);
    }
    let (from, to) = (stops[upper - 1], stops[upper]);
    let amount = (position - from.position) / (to.position - from.position);
    let (from, to) = (rgb(from.color), rgb(to.color));
    let channel = |index: usize| {
        let start = f64::from(from[index]);
        (start + (f64::from(to[index]) - start) * amount) as u8
    };
    Color::Rgb(channel(0), channel(1), channel(2))
}

/// Format the ETA slot like the upstream status: `HH:MM:SS`, whole hours past 99,
/// and a capped value past 999999 hours.
pub(crate) fn eta_text(eta: Option<u64>) -> String {
    let Some(eta) = eta else {
        return "--:--:--".to_owned();
    };
    let (minutes, seconds) = (eta / 60, eta % 60);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    if hours > 999_999 {
        "+999999h".to_owned()
    } else if hours > 99 {
        format!("{hours}h")
    } else {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::eta_text;

    #[test]
    fn eta_text_follows_the_upstream_status_format() {
        assert_eq!(eta_text(None), "--:--:--");
        assert_eq!(eta_text(Some(0)), "00:00:00");
        assert_eq!(eta_text(Some(3_723)), "01:02:03");
        assert_eq!(eta_text(Some(99 * 3_600 + 59 * 60 + 59)), "99:59:59");
        assert_eq!(eta_text(Some(100 * 3_600)), "100h");
        assert_eq!(eta_text(Some(999_999 * 3_600 + 3_599)), "999999h");
        assert_eq!(eta_text(Some(1_000_000 * 3_600)), "+999999h");
    }
}
