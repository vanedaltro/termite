//! Multi-row sparkline rendering with independently styled samples.

use alloc::{string::ToString, vec::Vec};
use core::ops::Range;

use crate::{
    AttributedRichText, AttributedTextSpan, TextAlign, TextAttributeOverrides, TextOverflow,
    TextSpan, TextStyle,
};

/// Which end of a sparkline the first sample is drawn at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum SparklineDirection {
    /// First sample at the left.
    #[default]
    LeftToRight,
    /// First sample at the right.
    RightToLeft,
}

/// Reducer for the opt-in bucket summary of a full sample series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum SparklineSummary {
    /// The largest sample in each bucket.
    Maximum,
    /// The smallest sample in each bucket.
    Minimum,
    /// The mean of each bucket.
    Mean,
}

/// Returns the source sample range summarized by each displayed column.
///
/// The series is split into `min(columns, samples)` buckets. Bucket `i` of
/// `k` covers `floor(i * samples / k)..floor((i + 1) * samples / k)`, so every
/// bucket holds at least one sample and the buckets cover the whole series in
/// order. A wider viewport than the data therefore shows one sample per
/// column, and an empty series has no buckets.
pub fn sparkline_buckets(samples: usize, columns: u16) -> impl Iterator<Item = Range<usize>> {
    let count = samples.min(usize::from(columns));
    let edge = move |index: usize| (index as u128 * samples as u128 / count as u128) as usize;
    (0..count).map(move |index| edge(index)..edge(index + 1))
}

/// One sparkline sample.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SparklineSample {
    /// The value, or `None` for a missing sample.
    pub value: Option<i64>,
    /// Colors and weight of its column.
    pub style: TextStyle,
    /// Inline attributes of its column.
    pub attributes: TextAttributeOverrides,
}

impl From<i64> for SparklineSample {
    fn from(value: i64) -> Self {
        Self {
            value: Some(value),
            ..Self::default()
        }
    }
}

/// A small chart of samples drawn with fill-level glyphs.
///
/// ```
/// use termite_render::{Sparkline, SparklineSample};
///
/// let samples = [1, 4, 8].map(SparklineSample::from).to_vec();
/// let sparkline = Sparkline { samples, columns: 3, ..Sparkline::default() };
/// assert!(sparkline.valid());
/// let text = sparkline.display(3, 1);
/// assert_eq!(text.as_text().spans.iter().map(|span| span.text.as_str()).collect::<String>(), "▁▄█");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sparkline {
    /// The samples, in order.
    pub samples: Vec<SparklineSample>,
    /// The widest the sparkline may be, in cells.
    pub columns: u16,
    /// The tallest the sparkline may be, in rows; at least 1.
    pub rows: u16,
    /// The values at the bottom and top, or `None` to span the samples.
    pub bounds: Option<(i64, i64)>,
    /// Which end the first sample is drawn at.
    pub direction: SparklineDirection,
    /// Symbols for the nine fill levels, from empty to full.
    pub symbols: [char; 9],
    /// The glyph of a missing sample.
    pub absent_symbol: char,
    /// Colors and weight of a missing sample.
    pub absent_style: TextStyle,
    /// Inline attributes of a missing sample.
    pub absent_attributes: TextAttributeOverrides,
    /// Summarizes the full series into one bucket per visible column instead
    /// of showing the first individual samples.
    pub summary: Option<SparklineSummary>,
}

impl Default for Sparkline {
    fn default() -> Self {
        Self {
            samples: Vec::new(),
            columns: 16,
            rows: 1,
            bounds: None,
            direction: SparklineDirection::LeftToRight,
            symbols: [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'],
            absent_symbol: '░',
            absent_style: TextStyle::default(),
            absent_attributes: TextAttributeOverrides::default(),
            summary: None,
        }
    }
}

impl Sparkline {
    /// Whether the sparkline is valid: at least one row and ordered bounds.
    pub fn valid(&self) -> bool {
        self.rows != 0
            && self.bounds.is_none_or(|(min, max)| min <= max)
            && self
                .symbols
                .iter()
                .copied()
                .chain([self.absent_symbol])
                // Bar symbols are single-cell in every width profile.
                .all(|symbol| {
                    crate::text::is_narrow_char(symbol, crate::text::WidthProfile::DEFAULT)
                })
    }

    /// Append samples to a rolling buffer that keeps the newest `capacity`
    /// samples, and return how many of the oldest samples were dropped.
    /// The cost is proportional to the retained buffer, never to the history
    /// pushed before it, so a live series can push one sample per frame
    /// instead of resubmitting the whole sparkline. A zero capacity keeps
    /// one sample.
    pub fn push_samples(
        &mut self,
        samples: impl IntoIterator<Item = SparklineSample>,
        capacity: usize,
    ) -> usize {
        let capacity = capacity.max(1);
        self.samples.extend(samples);
        let excess = self.samples.len().saturating_sub(capacity);
        self.samples.drain(..excess);
        excess
    }

    /// Selects the bucket summary presentation with the given reducer.
    pub fn with_summary(mut self, summary: SparklineSummary) -> Self {
        self.summary = Some(summary);
        self
    }

    /// Draw the sparkline in at most `columns` by `rows` cells.
    pub fn display(&self, columns: u16, rows: u16) -> AttributedRichText {
        let columns = columns.min(self.columns);
        let rows = rows.min(self.rows);
        if columns == 0 || rows == 0 || !self.valid() {
            return AttributedRichText::default();
        }
        let (min, max) = self.bounds.unwrap_or_else(|| {
            self.samples
                .iter()
                .filter_map(|sample| sample.value)
                .fold((0, 0), |(min, max), value| (min.min(value), max.max(value)))
        });
        let range = i128::from(max) - i128::from(min);
        let height = i128::from(rows) * 8;
        let scale = |value: i64| {
            if range == 0 {
                return 0;
            }
            (i128::from(value.clamp(min, max)) - i128::from(min)) * height / range
        };
        let mut samples: Vec<(TextStyle, TextAttributeOverrides, Option<i128>)> = match self.summary
        {
            None => self
                .samples
                .iter()
                .take(usize::from(columns))
                .map(|sample| (sample.style, sample.attributes, sample.value.map(scale)))
                .collect(),
            Some(summary) => sparkline_buckets(self.samples.len(), columns)
                .map(|bucket| {
                    let bucket = &self.samples[bucket];
                    let present = || {
                        bucket
                            .iter()
                            .filter_map(|sample| sample.value.map(|value| (sample, value)))
                    };
                    let chosen = match summary {
                        SparklineSummary::Maximum => present()
                            .reduce(|best, next| if next.1 > best.1 { next } else { best })
                            .map(|(sample, value)| (sample, scale(value))),
                        SparklineSummary::Minimum => present()
                            .reduce(|best, next| if next.1 < best.1 { next } else { best })
                            .map(|(sample, value)| (sample, scale(value))),
                        SparklineSummary::Mean => {
                            let (count, sum) = present()
                                .fold((0i128, 0i128), |(count, sum), (_, value)| {
                                    (count + 1, sum + i128::from(value))
                                });
                            present().next_back().map(|(sample, _)| {
                                let ticks = if range == 0 {
                                    0
                                } else {
                                    let offset =
                                        (sum - i128::from(min) * count).clamp(0, range * count);
                                    offset * height / (range * count)
                                };
                                (sample, ticks)
                            })
                        }
                    };
                    match chosen {
                        Some((sample, ticks)) => (sample.style, sample.attributes, Some(ticks)),
                        None => (
                            TextStyle::default(),
                            TextAttributeOverrides::default(),
                            None,
                        ),
                    }
                })
                .collect(),
        };
        let align = match self.direction {
            SparklineDirection::LeftToRight => TextAlign::Start,
            SparklineDirection::RightToLeft => {
                samples.reverse();
                TextAlign::End
            }
        };
        let mut spans = Vec::new();
        for row in (0..rows).rev() {
            if row != rows - 1 {
                spans.push(TextSpan::plain("\n").into());
            }
            for &(sample_style, sample_attributes, ticks) in &samples {
                let (symbol, style, attributes) = match ticks {
                    Some(ticks) => {
                        let level = (ticks - i128::from(row) * 8).clamp(0, 8) as usize;
                        (self.symbols[level], sample_style, sample_attributes)
                    }
                    None => (
                        self.absent_symbol,
                        self.absent_style,
                        self.absent_attributes,
                    ),
                };
                spans.push(AttributedTextSpan {
                    span: TextSpan::plain(symbol.to_string()).styled(style),
                    attributes,
                });
            }
        }
        AttributedRichText::new(spans)
            .with_flow(align, TextOverflow::Clip)
            .with_viewport(0, 0, Some(rows))
    }
}
