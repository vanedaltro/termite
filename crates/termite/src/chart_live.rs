//! Live time series: rolling chart datasets and sparklines that grow by
//! cheap appends instead of full resubmission.
//!
//! A [`ChartPresentation`] with a [`ChartLive`] policy keeps each dataset
//! inside a fixed point capacity and an X window. Its X axis can follow the
//! newest point, so the right edge always shows "now", and its X ticks can
//! be generated as clock or elapsed-time labels on every paint.

use serde::Deserialize;

use crate::{
    AttributedRichText, ChartAxis, ChartPresentation, Error, Invalidation, Key, RichText, Session,
    SparklineSample, ViewError, view::Kind,
};

/// How generated X tick labels read the X values, which are seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartTimeLabels {
    /// `HH:MM:SS` of the value modulo one day. Pass local seconds
    /// (Unix seconds plus the UTC offset) for local wall-clock labels.
    Clock,
    /// `HH:MM` of the value modulo one day.
    ClockMinutes,
    /// Time before the right edge of the axis: `-30s`, `-1m30s`, `now`.
    Elapsed,
}

/// The rolling-buffer and sliding-axis policy of a live chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartLive {
    /// The most points each dataset keeps. Older points are dropped first.
    pub capacity: Option<usize>,
    /// The X span each dataset keeps behind its newest point. One older
    /// point stays so a line still enters from the left edge. Without a
    /// window, a following axis keeps its own span.
    pub window: Option<f64>,
    /// Slide the X axis so its maximum is the newest point of any dataset,
    /// keeping the declared span. Before any point arrives the declared
    /// range is shown.
    pub follow: bool,
    /// Replace the X ticks with generated time labels.
    pub time_labels: Option<ChartTimeLabels>,
    /// How many evenly spaced labels to generate, at least two.
    pub tick_count: u16,
}

impl Eq for ChartLive {}

impl Default for ChartLive {
    fn default() -> Self {
        Self {
            capacity: None,
            window: None,
            follow: false,
            time_labels: None,
            tick_count: 3,
        }
    }
}

impl ChartLive {
    /// Keep at most `capacity` points per dataset.
    pub fn with_capacity(mut self, capacity: usize) -> Self {
        self.capacity = Some(capacity);
        self
    }

    /// Keep the X span `window` behind the newest point of each dataset.
    pub fn with_window(mut self, window: f64) -> Self {
        self.window = Some(window);
        self
    }

    /// Slide the X axis with the newest point.
    pub fn following(mut self) -> Self {
        self.follow = true;
        self
    }

    /// Generate `count` X tick labels in the given time format.
    pub fn with_time_labels(mut self, labels: ChartTimeLabels, count: u16) -> Self {
        self.time_labels = Some(labels);
        self.tick_count = count;
        self
    }

    pub(crate) fn valid(&self) -> bool {
        self.capacity != Some(0)
            && self
                .window
                .is_none_or(|window| window.is_finite() && window > 0.0)
            && self.tick_count >= 2
    }
}

/// Identifies a dataset of a chart presentation by position or legend name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChartDatasetSelector {
    /// The dataset at this position, from zero.
    Index(usize),
    /// The plain text of the dataset name; the first match wins.
    Name(String),
}

impl From<usize> for ChartDatasetSelector {
    fn from(index: usize) -> Self {
        Self::Index(index)
    }
}

impl From<&str> for ChartDatasetSelector {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

impl From<String> for ChartDatasetSelector {
    fn from(name: String) -> Self {
        Self::Name(name)
    }
}

/// The result of appending to a rolling series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SeriesAppend {
    /// Points or samples the series holds after the append.
    pub length: usize,
    /// Oldest points or samples the rolling policy dropped.
    pub dropped: usize,
}

fn plain(text: &AttributedRichText) -> String {
    text.as_text()
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect()
}

impl ChartPresentation {
    /// Use a rolling-buffer and sliding-axis policy.
    pub fn with_live(mut self, live: ChartLive) -> Self {
        self.live = Some(live);
        self
    }

    /// The index of the dataset `selector` names.
    pub fn dataset_index(&self, selector: &ChartDatasetSelector) -> Option<usize> {
        match selector {
            ChartDatasetSelector::Index(index) => (*index < self.datasets.len()).then_some(*index),
            ChartDatasetSelector::Name(name) => self
                .datasets
                .iter()
                .position(|dataset| dataset.name.as_ref().is_some_and(|n| plain(n) == *name)),
        }
    }

    /// Append points to one dataset and apply the live policy to it.
    ///
    /// Every point must be finite, and X values must not decrease, both
    /// within `points` and after the dataset's current last point. A
    /// rejected append changes nothing.
    pub fn append_points(&mut self, dataset: usize, points: &[(f64, f64)]) -> Option<SeriesAppend> {
        let window = self.live.and_then(|live| {
            live.window
                .or_else(|| live.follow.then_some(self.x.max - self.x.min))
        });
        let capacity = self.live.and_then(|live| live.capacity);
        let target = self.datasets.get_mut(dataset)?;
        let mut last = target.points.last().map(|point| point.0);
        for &(x, y) in points {
            if !x.is_finite() || !y.is_finite() || last.is_some_and(|last| x < last) {
                return None;
            }
            last = Some(x);
        }
        let before = target.points.len() + points.len();
        target.points.extend_from_slice(points);
        if let (Some(window), Some(newest)) = (window, last) {
            let limit = newest - window;
            // Keep one point before the window so lines reach the left edge.
            let inside = target.points.partition_point(|point| point.0 < limit);
            target.points.drain(..inside.saturating_sub(1));
        }
        if let Some(capacity) = capacity {
            let excess = target.points.len().saturating_sub(capacity);
            target.points.drain(..excess);
        }
        Some(SeriesAppend {
            length: target.points.len(),
            dropped: before - target.points.len(),
        })
    }

    /// The newest X value of any dataset.
    pub fn newest_x(&self) -> Option<f64> {
        self.datasets
            .iter()
            .filter_map(|dataset| dataset.points.last().map(|point| point.0))
            .reduce(f64::max)
    }

    /// The X axis as painted: following the newest point and carrying
    /// generated time labels when the live policy asks for them.
    pub fn displayed_x_axis(&self) -> ChartAxis {
        let mut axis = self.x.clone();
        let Some(live) = self.live else {
            return axis;
        };
        if live.follow
            && let Some(newest) = self.newest_x()
        {
            // A logarithmic axis keeps its ratio, so it stays positive.
            let min = if self.x.scale.is_log() {
                newest / (self.x.max / self.x.min)
            } else {
                newest - (self.x.max - self.x.min)
            };
            if min.is_finite() && min < newest && (!self.x.scale.is_log() || min > 0.0) {
                axis.min = min;
                axis.max = newest;
            }
        }
        if let Some(labels) = live.time_labels {
            // Generated time labels replace value ticks (ABI 1.134).
            axis.value_ticks = None;
            let count = live.tick_count.max(2);
            let step = (axis.max - axis.min) / f64::from(count - 1);
            axis.ticks = (0..count)
                .map(|index| {
                    let value = if index == count - 1 {
                        axis.max
                    } else {
                        axis.min + step * f64::from(index)
                    };
                    RichText::plain(time_label(labels, value, axis.max)).into()
                })
                .collect();
        }
        axis
    }

    /// A copy to paint when the live policy changes the X axis.
    pub(crate) fn live_view(&self) -> Option<Self> {
        let live = self.live?;
        if !live.follow && live.time_labels.is_none() {
            return None;
        }
        let x = self.displayed_x_axis();
        let mut view = self.clone();
        view.live = None;
        // Paint only the points that can reach the plot: the visible range
        // plus one neighbor on each side, so lines still cross the edges.
        for dataset in &mut view.datasets {
            let points = &mut dataset.points;
            if !points.windows(2).all(|pair| pair[0].0 <= pair[1].0) {
                continue;
            }
            let start = points
                .partition_point(|point| point.0 < x.min)
                .saturating_sub(1);
            let end = (points.partition_point(|point| point.0 <= x.max) + 1).min(points.len());
            if start < end {
                points.truncate(end);
                points.drain(..start);
            }
        }
        view.x = x;
        Some(view)
    }
}

fn time_label(labels: ChartTimeLabels, value: f64, right: f64) -> String {
    match labels {
        ChartTimeLabels::Clock | ChartTimeLabels::ClockMinutes => {
            let seconds = (value.floor() as i64).rem_euclid(86_400);
            let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
            if labels == ChartTimeLabels::Clock {
                format!("{hours:02}:{minutes:02}:{seconds:02}")
            } else {
                format!("{hours:02}:{minutes:02}")
            }
        }
        ChartTimeLabels::Elapsed => {
            let before = (right - value).round().max(0.0) as u64;
            let (hours, minutes, seconds) = (before / 3600, before / 60 % 60, before % 60);
            match (hours, minutes, seconds) {
                (0, 0, 0) => "now".to_owned(),
                (0, 0, s) => format!("-{s}s"),
                (0, m, 0) => format!("-{m}m"),
                (0, m, s) => format!("-{m}m{s}s"),
                (h, 0, _) => format!("-{h}h"),
                (h, m, _) => format!("-{h}h{m}m"),
            }
        }
    }
}

impl Session {
    /// The chart presentation mounted at `key`.
    pub fn chart_presentation(&self, key: Key) -> Option<&ChartPresentation> {
        match &self.root.as_ref()?.find(key)?.kind {
            Kind::ChartPresentation(chart) => Some(chart),
            _ => None,
        }
    }

    /// Append points to one dataset of a mounted chart presentation.
    ///
    /// The payload and the work are proportional to the new points and the
    /// retained window, not to the chart. The component keeps its identity
    /// and only paint is invalidated: the next frame repaints the chart's
    /// cells and leaves the layout alone. Unknown datasets, non-finite
    /// values and decreasing X values are rejected without a change.
    pub fn append_chart_points(
        &mut self,
        key: Key,
        dataset: impl Into<ChartDatasetSelector>,
        points: &[(f64, f64)],
    ) -> Result<SeriesAppend, Error> {
        self.ensure_open()?;
        let selector = dataset.into();
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let Kind::ChartPresentation(chart) = &mut node.kind else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let appended = chart
            .dataset_index(&selector)
            .and_then(|index| chart.append_points(index, points))
            .ok_or(Error::InvalidView(ViewError::InvalidWidget(key)))?;
        if !points.is_empty() {
            self.invalidate(Invalidation::Paint);
        }
        Ok(appended)
    }

    /// Append samples to a mounted sparkline presentation, keeping the
    /// newest `capacity` samples (the sparkline's `columns` by default).
    pub fn append_sparkline_samples(
        &mut self,
        key: Key,
        samples: &[SparklineSample],
        capacity: Option<usize>,
    ) -> Result<SeriesAppend, Error> {
        self.ensure_open()?;
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let Kind::Sparkline(plot) = &mut node.kind else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if capacity == Some(0) {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        let capacity = capacity.unwrap_or(usize::from(plot.columns));
        let dropped = plot.push_samples(samples.iter().copied(), capacity);
        let length = plot.samples.len();
        if !samples.is_empty() || dropped > 0 {
            self.invalidate(Invalidation::Paint);
        }
        Ok(SeriesAppend { length, dropped })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_labels_name_the_distance_from_the_right_edge() {
        let label = |value| time_label(ChartTimeLabels::Elapsed, value, 100.0);
        assert_eq!(label(100.0), "now");
        assert_eq!(label(70.0), "-30s");
        assert_eq!(label(40.0), "-1m");
        assert_eq!(label(10.0), "-1m30s");
        assert_eq!(label(-3500.0), "-1h");
        assert_eq!(label(-3700.0), "-1h3m");
    }

    #[test]
    fn clock_labels_wrap_at_midnight_and_before_the_epoch() {
        assert_eq!(
            time_label(ChartTimeLabels::Clock, 86_399.9, 0.0),
            "23:59:59"
        );
        assert_eq!(
            time_label(ChartTimeLabels::Clock, 86_400.0, 0.0),
            "00:00:00"
        );
        assert_eq!(time_label(ChartTimeLabels::Clock, -1.0, 0.0), "23:59:59");
        assert_eq!(
            time_label(ChartTimeLabels::ClockMinutes, 45_296.0, 0.0),
            "12:34"
        );
    }
}
