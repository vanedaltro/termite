//! Multi-row sparkline rendering with independently styled samples.

use alloc::{string::ToString, vec::Vec};

use serde::Deserialize;
use unicode_width::UnicodeWidthChar;

use crate::{
    AttributedRichText, AttributedTextSpan, TextAlign, TextAttributeOverrides, TextOverflow,
    TextSpan, TextStyle,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SparklineDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SparklineSample {
    pub value: Option<i64>,
    pub style: TextStyle,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sparkline {
    pub samples: Vec<SparklineSample>,
    pub columns: u16,
    pub rows: u16,
    pub bounds: Option<(i64, i64)>,
    pub direction: SparklineDirection,
    /// Symbols for the nine fill levels, from empty to full.
    pub symbols: [char; 9],
    pub absent_symbol: char,
    pub absent_style: TextStyle,
    pub absent_attributes: TextAttributeOverrides,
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
        }
    }
}

impl Sparkline {
    pub fn valid(&self) -> bool {
        self.rows != 0
            && self.bounds.is_none_or(|(min, max)| min <= max)
            && self
                .symbols
                .iter()
                .copied()
                .chain([self.absent_symbol])
                .all(|symbol| !symbol.is_control() && symbol.width() == Some(1))
    }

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
        let mut samples: Vec<_> = self
            .samples
            .iter()
            .take(usize::from(columns))
            .map(|sample| {
                let ticks = sample.value.map(|value| {
                    if range == 0 {
                        return 0;
                    }
                    (i128::from(value.clamp(min, max)) - i128::from(min)) * height / range
                });
                (sample, ticks)
            })
            .collect();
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
            for &(sample, ticks) in &samples {
                let (symbol, style, attributes) = match ticks {
                    Some(ticks) => {
                        let level = (ticks - i128::from(row) * 8).clamp(0, 8) as usize;
                        (self.symbols[level], sample.style, sample.attributes)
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
