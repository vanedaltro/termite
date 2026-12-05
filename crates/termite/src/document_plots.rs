//! Scene shapes for `bar_chart`, `histogram` and `heatmap` nodes (ABI 1.NEXT).

use serde::Deserialize;

use super::{DocumentError, SceneGradientStop, SceneTextStyle, gradient_stops};
use crate::{Error, Key, Node, ViewError};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneRange {
    min: f64,
    max: f64,
}

impl SceneRange {
    fn pair(&self) -> (f64, f64) {
        (self.min, self.max)
    }
}

const fn one() -> u16 {
    1
}

const fn two() -> u16 {
    2
}

const fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneBarSeries {
    name: Option<String>,
    #[serde(default)]
    values: Vec<f64>,
    style: Option<SceneTextStyle>,
    fill: Option<char>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneBarChart {
    rows: u16,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    series: Vec<SceneBarSeries>,
    #[serde(default)]
    layout: crate::BarLayout,
    #[serde(default)]
    orientation: crate::BarOrientation,
    range: Option<SceneRange>,
    bar_width: Option<u16>,
    #[serde(default)]
    bar_gap: u16,
    #[serde(default = "one")]
    group_gap: u16,
    #[serde(default = "yes")]
    axis: bool,
    #[serde(default = "yes")]
    legend: bool,
}

impl SceneBarChart {
    pub(super) fn build(self, key: Key) -> Result<Node, DocumentError> {
        let series = self
            .series
            .into_iter()
            .map(|series| {
                Ok(crate::BarSeries {
                    name: series.name,
                    values: series.values,
                    style: series.style.map(SceneTextStyle::build).transpose()?,
                    fill: series.fill,
                })
            })
            .collect::<Result<_, DocumentError>>()?;
        Ok(Node::bar_chart(
            key,
            crate::BarChart {
                rows: self.rows,
                categories: self.categories,
                series,
                layout: self.layout,
                orientation: self.orientation,
                range: self.range.as_ref().map(SceneRange::pair),
                bar_width: self.bar_width,
                bar_gap: self.bar_gap,
                group_gap: self.group_gap,
                axis: self.axis,
                legend: self.legend,
            },
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneHistogram {
    rows: u16,
    #[serde(default)]
    samples: Vec<f64>,
    /// A fixed bin count. Exclusive with `bin_width`; neither uses Sturges' rule.
    bins: Option<u16>,
    bin_width: Option<f64>,
    range: Option<SceneRange>,
    #[serde(default)]
    cumulative: bool,
    #[serde(default)]
    orientation: crate::BarOrientation,
    name: Option<String>,
    style: Option<SceneTextStyle>,
    fill: Option<char>,
    bar_width: Option<u16>,
    #[serde(default)]
    gap: u16,
    #[serde(default = "yes")]
    axis: bool,
}

impl SceneHistogram {
    pub(super) fn build(self, key: Key) -> Result<Node, DocumentError> {
        let bins = match (self.bins, self.bin_width) {
            (None, None) => crate::HistogramBins::Auto,
            (Some(count), None) => crate::HistogramBins::Count(count),
            (None, Some(width)) => crate::HistogramBins::Width(width),
            (Some(_), Some(_)) => {
                return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into());
            }
        };
        Ok(Node::histogram(
            key,
            crate::Histogram {
                rows: self.rows,
                samples: self.samples,
                bins,
                range: self.range.as_ref().map(SceneRange::pair),
                cumulative: self.cumulative,
                orientation: self.orientation,
                name: self.name,
                style: self.style.map(SceneTextStyle::build).transpose()?,
                fill: self.fill,
                bar_width: self.bar_width,
                gap: self.gap,
                axis: self.axis,
            },
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneHeatmapCalendar {
    #[serde(default)]
    first_weekday: u8,
    days: Vec<Option<f64>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneHeatmap {
    values: Option<Vec<Vec<Option<f64>>>>,
    calendar: Option<SceneHeatmapCalendar>,
    row_labels: Option<Vec<String>>,
    #[serde(default)]
    column_labels: Vec<String>,
    #[serde(default)]
    scale: Vec<SceneGradientStop>,
    range: Option<SceneRange>,
    #[serde(default)]
    cells: crate::HeatmapCells,
    #[serde(default = "two")]
    cell_width: u16,
    #[serde(default)]
    show_values: bool,
    #[serde(default)]
    decimals: u8,
    #[serde(default = "yes")]
    legend: bool,
    #[serde(default)]
    shading: crate::HeatmapShading,
    rows: Option<u16>,
}

impl SceneHeatmap {
    pub(super) fn build(self, key: Key) -> Result<Node, DocumentError> {
        let invalid =
            || -> DocumentError { Error::InvalidView(ViewError::InvalidWidget(key)).into() };
        let mut heatmap = match (self.values, self.calendar) {
            (Some(values), None) => crate::Heatmap::new(values),
            (None, Some(calendar)) if calendar.first_weekday < 7 => {
                crate::Heatmap::calendar(calendar.first_weekday, calendar.days)
            }
            _ => return Err(invalid()),
        };
        if let Some(labels) = self.row_labels {
            heatmap.row_labels = labels;
        }
        heatmap.column_labels = self.column_labels;
        if !self.scale.is_empty() {
            heatmap.scale = gradient_stops(key, self.scale)?;
        }
        heatmap.range = self.range.as_ref().map(SceneRange::pair);
        heatmap.cells = self.cells;
        heatmap.cell_width = self.cell_width;
        heatmap.show_values = self.show_values;
        heatmap.decimals = self.decimals;
        heatmap.legend = self.legend;
        heatmap.shading = self.shading;
        heatmap.rows = self.rows;
        Ok(Node::heatmap(key, heatmap))
    }
}
