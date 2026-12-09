//! Candlestick (open, high, low, close) datasets for [`ChartPresentation`].
//!
//! Each candle occupies one plot column at its projected X position. The wick
//! spans the high and low prices with `│`. A rising candle (close above open)
//! has a hollow `║` body and a falling candle a filled `█` body, so the
//! direction stays readable without color. A doji (open equal to close) draws
//! a `─` tick joined to its wick as `┼`, `┴` or `┬`. Optional volumes draw
//! eighth-block bars in the bottom quarter of the plot, under the candles.

use super::{ChartAxis, ChartDataset, ChartDatasetKind, ChartPresentation, Grid, Layout};
use crate::{
    Color, TextAttributeOverrides, TextStyle,
    parts::{Part, PartStyle, WidgetParts},
};

/// One open, high, low and close sample of a candlestick dataset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candle {
    /// The sample's position on the X axis.
    pub x: f64,
    /// The opening value.
    pub open: f64,
    /// The highest value.
    pub high: f64,
    /// The lowest value.
    pub low: f64,
    /// The closing value.
    pub close: f64,
    /// A traded volume drawn as a bar along the bottom of the plot.
    pub volume: Option<f64>,
}

impl Eq for Candle {}

/// How a candle's close compares with its open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandleDirection {
    /// The close is above the open: a hollow body.
    Rising,
    /// The close is below the open: a filled body.
    Falling,
    /// The close equals the open: a horizontal tick.
    Doji,
}

impl Candle {
    /// A sample with no volume.
    pub fn new(x: f64, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            x,
            open,
            high,
            low,
            close,
            volume: None,
        }
    }

    /// Set the traded volume.
    pub fn with_volume(mut self, volume: f64) -> Self {
        self.volume = Some(volume);
        self
    }

    /// Whether the close is above, below or equal to the open.
    pub fn direction(&self) -> CandleDirection {
        if self.close > self.open {
            CandleDirection::Rising
        } else if self.close < self.open {
            CandleDirection::Falling
        } else {
            CandleDirection::Doji
        }
    }

    /// Every price is finite, the low is at most the open and close, the high
    /// is at least both, and a volume is finite and not negative.
    pub(crate) fn valid(&self) -> bool {
        [self.x, self.open, self.high, self.low, self.close]
            .iter()
            .all(|value| value.is_finite())
            && self.low <= self.open.min(self.close)
            && self.high >= self.open.max(self.close)
            && self
                .volume
                .is_none_or(|volume| volume.is_finite() && volume >= 0.0)
    }
}

impl ChartDataset {
    /// A candlestick dataset. Rising and falling candles default to colors 2
    /// and 1; a dataset style replaces both.
    pub fn candlestick(candles: impl IntoIterator<Item = Candle>) -> Self {
        let mut dataset = Self::new(ChartDatasetKind::Candlestick, []);
        dataset.candles = candles.into_iter().collect();
        dataset
    }

    /// Whether this dataset draws at cell resolution after the marker datasets.
    pub(super) fn summary(&self) -> bool {
        matches!(
            self.kind,
            ChartDatasetKind::Candlestick | ChartDatasetKind::BoxPlot
        )
    }

    /// Candles and boxes belong only to their own kinds, and each one is valid.
    pub(super) fn valid_summaries(&self) -> bool {
        let shape = match self.kind {
            ChartDatasetKind::Candlestick => self.points.is_empty() && self.boxes.is_empty(),
            ChartDatasetKind::BoxPlot => self.points.is_empty() && self.candles.is_empty(),
            _ => self.candles.is_empty() && self.boxes.is_empty(),
        };
        // Candles and boxes measure against the left Y axis only.
        let axis = !self.summary() || self.axis == super::ChartAxisSide::Left;
        shape
            && axis
            && self.candles.iter().all(Candle::valid)
            && self.boxes.iter().all(super::ChartBox::valid)
    }
}

impl ChartPresentation {
    /// Draw candlestick and box plot datasets over the marker datasets, in
    /// dataset order.
    pub(super) fn draw_summaries(
        &self,
        grid: &mut Grid,
        layout: &Layout,
        parts: Option<&WidgetParts>,
    ) {
        if layout.width == 0 || layout.height == 0 {
            return;
        }
        for (index, dataset) in self.datasets.iter().enumerate() {
            match dataset.kind {
                ChartDatasetKind::Candlestick => self.draw_candles(dataset, grid, layout, parts),
                ChartDatasetKind::BoxPlot => {
                    super::box_plot::draw(self, dataset, index, grid, layout, parts)
                }
                _ => {}
            }
        }
    }

    fn draw_candles(
        &self,
        dataset: &ChartDataset,
        grid: &mut Grid,
        layout: &Layout,
        parts: Option<&WidgetParts>,
    ) {
        let part = |part: Part| parts.and_then(|parts| parts.get(part));
        let rising = PartStyle::layer(
            part(Part::CandleRising),
            dataset.style.unwrap_or(RISING).into(),
        );
        let falling = PartStyle::layer(
            part(Part::CandleFalling),
            dataset.style.unwrap_or(FALLING).into(),
        );
        let (width, height) = (layout.width, layout.height);
        let visible = |candle: &&Candle| self.x.contains(candle.x);
        let peak = dataset
            .candles
            .iter()
            .filter(visible)
            .filter_map(|candle| candle.volume)
            .fold(0.0f64, f64::max);
        if peak > 0.0 {
            let band = (height / 4).max(1);
            for candle in dataset.candles.iter().filter(visible) {
                let Some(volume) = candle.volume else {
                    continue;
                };
                let column = layout.x0 + cell(column_of(&self.x, candle.x, width), width);
                let direction = match candle.direction() {
                    CandleDirection::Falling => falling,
                    _ => rising,
                };
                let paint = PartStyle::layer(
                    part(Part::CandleVolume),
                    PartStyle {
                        style: direction.style,
                        attributes: TextAttributeOverrides {
                            dim: Some(true),
                            ..direction.attributes
                        },
                    },
                );
                // Eighths of a cell, so a nonzero volume shows at least `▁`.
                let eighths = ((volume / peak * f64::from(band) * 8.0).round() as u32)
                    .max(u32::from(volume > 0.0));
                for level in 0..band {
                    let filled = eighths.saturating_sub(u32::from(level) * 8).min(8);
                    if filled == 0 {
                        break;
                    }
                    let glyph = EIGHTHS[filled as usize - 1];
                    grid.put(
                        i32::from(column),
                        height - 1 - level,
                        glyph,
                        1,
                        paint.style,
                        paint.attributes,
                    );
                }
            }
        }
        for candle in dataset.candles.iter().filter(visible) {
            let column = layout.x0 + cell(column_of(&self.x, candle.x, width), width);
            let row = |value| row_of(&self.y, value, height).round();
            let (top, bottom) = (row(candle.high), row(candle.low));
            let limit = f64::from(height - 1);
            if bottom < 0.0 || top > limit {
                continue;
            }
            let direction = candle.direction();
            let paint = match direction {
                CandleDirection::Falling => falling,
                _ => rising,
            };
            let body_top = row(candle.open.max(candle.close));
            let body_bottom = row(candle.open.min(candle.close));
            let first = top.max(0.0) as u16;
            let last = bottom.min(limit) as u16;
            for screen_row in first..=last {
                let at = f64::from(screen_row);
                let glyph = if direction == CandleDirection::Doji && at == body_top {
                    match (top < at, bottom > at) {
                        (true, true) => "┼",
                        (true, false) => "┴",
                        (false, true) => "┬",
                        (false, false) => "─",
                    }
                } else if (body_top..=body_bottom).contains(&at) {
                    match direction {
                        CandleDirection::Falling => "█",
                        _ => "║",
                    }
                } else {
                    "│"
                };
                grid.put(
                    i32::from(column),
                    screen_row,
                    glyph,
                    1,
                    paint.style,
                    paint.attributes,
                );
            }
        }
    }
}

/// Rising candles default to green.
const RISING: TextStyle = TextStyle {
    foreground: Some(Color::Indexed(2)),
    background: None,
    bold: None,
};

/// Falling candles default to red.
const FALLING: TextStyle = TextStyle {
    foreground: Some(Color::Indexed(1)),
    background: None,
    bold: None,
};

const EIGHTHS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// The legend marker style: the rising color for candlesticks.
pub(super) fn legend_style(dataset: &ChartDataset, index: usize) -> TextStyle {
    match (dataset.kind, dataset.style) {
        (_, Some(style)) => style,
        (ChartDatasetKind::Candlestick, None) => RISING,
        _ => crate::chart::plot_style(index),
    }
}

/// The unrounded screen row of `value`, with row zero at the top.
pub(super) fn row_of(axis: &ChartAxis, value: f64, height: u16) -> f64 {
    f64::from(height - 1) - axis.project_scaled(value, i32::from(height))
}

/// The unrounded plot column of `value`.
pub(super) fn column_of(axis: &ChartAxis, value: f64, width: u16) -> f64 {
    axis.project_scaled(value, i32::from(width))
}

/// Round a projected position inside the axis to a cell index.
pub(super) fn cell(position: f64, cells: u16) -> u16 {
    position
        .round()
        .clamp(0.0, f64::from(cells.saturating_sub(1))) as u16
}
