//! Terminal-safe indicators and compact data views.

use alloc::{
    format,
    string::{String, ToString},
    vec,
};

use serde::Deserialize;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, RichText, TextAlign, TextAttributeOverrides,
    TextOverflow, TextSpan, TextStyle,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressKind {
    #[default]
    Bar,
    Gauge,
    Inline,
    Busy,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Progress {
    pub label: String,
    pub position: u64,
    pub total: Option<u64>,
    pub phase: u64,
    pub columns: u16,
    pub kind: ProgressKind,
}

impl Progress {
    pub fn display(&self) -> RichText {
        let cols = usize::from(self.columns);
        let fraction = self
            .total
            .filter(|&total| total != 0)
            .map(|total| (u128::from(self.position.min(total)), u128::from(total)));
        let marker = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]
            [usize::try_from(self.phase % 10).expect("spinner index")];
        let mut spans = vec![TextSpan::plain(self.label.clone())];
        if !self.label.is_empty() {
            spans.push(TextSpan::plain(" "));
        }
        let accent = TextStyle {
            foreground: Some(Color::Cyan),
            ..TextStyle::default()
        };
        match (self.kind, fraction) {
            (ProgressKind::Busy, None) => spans.push(TextSpan::plain(marker).styled(accent)),
            (ProgressKind::Inline | ProgressKind::Busy, Some((done, total))) => {
                spans.push(TextSpan::plain(format!("{}%", done * 100 / total)).styled(accent));
            }
            (_, Some((done, total))) => {
                let filled = (done * cols as u128 / total) as usize;
                let (on, off) = if self.kind == ProgressKind::Gauge {
                    ("▰", "▱")
                } else {
                    ("█", "░")
                };
                spans.push(TextSpan::plain(on.repeat(filled)).styled(accent));
                spans.push(TextSpan::plain(off.repeat(cols - filled)));
                spans.push(TextSpan::plain(format!(" {}%", done * 100 / total)));
            }
            (ProgressKind::Inline, None) => spans.push(TextSpan::plain(marker).styled(accent)),
            (_, None) => {
                if cols != 0 {
                    let index = (self.phase % u64::from(self.columns)) as usize;
                    spans.push(TextSpan::plain("░".repeat(index)));
                    spans.push(TextSpan::plain("█").styled(accent));
                    spans.push(TextSpan::plain("░".repeat(cols - index - 1)));
                }
            }
        }
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(1),
            ..RichText::default()
        }
    }
}

/// One segment of a thin, single-row gauge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineGaugeSegment {
    pub symbol: char,
    pub style: TextStyle,
    pub attributes: TextAttributeOverrides,
}

impl LineGaugeSegment {
    fn valid(self) -> bool {
        // Gauge symbols are single-cell in every width profile.
        crate::text::is_narrow_char(self.symbol, &crate::text::WidthProfile::DEFAULT)
    }

    fn span(self, columns: u16) -> AttributedTextSpan {
        AttributedTextSpan {
            span: TextSpan::plain(self.symbol.to_string().repeat(usize::from(columns)))
                .styled(self.style),
            attributes: self.attributes,
        }
    }
}

/// A left-aligned label followed by a thin bar sized to the available columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineGauge {
    pub position: u64,
    pub total: u64,
    pub label: Option<AttributedRichText>,
    pub filled: LineGaugeSegment,
    pub unfilled: LineGaugeSegment,
}

impl Default for LineGauge {
    fn default() -> Self {
        Self {
            position: 0,
            total: 100,
            label: None,
            filled: LineGaugeSegment {
                symbol: '━',
                style: TextStyle {
                    foreground: Some(Color::Cyan),
                    ..TextStyle::default()
                },
                attributes: TextAttributeOverrides::default(),
            },
            unfilled: LineGaugeSegment {
                symbol: '─',
                style: TextStyle::default(),
                attributes: TextAttributeOverrides::default(),
            },
        }
    }
}

impl LineGauge {
    pub fn valid(&self) -> bool {
        self.filled.valid() && self.unfilled.valid()
    }

    pub fn display(&self, columns: u16) -> AttributedRichText {
        if !self.valid() || columns == 0 {
            return AttributedRichText::default();
        }
        let position = u128::from(self.position.min(self.total));
        let total = u128::from(self.total.max(1));
        let label = self.label.clone().unwrap_or_else(|| {
            let percent = (position * 100 + total / 2) / total;
            RichText::plain(format!("{percent:>3}%")).into()
        });
        let mut spans = label.into_spans();
        if let Some((index, end)) = spans
            .iter()
            .enumerate()
            .find_map(|(index, run)| run.span.text.find(['\r', '\n']).map(|end| (index, end)))
        {
            spans.truncate(index + 1);
            spans[index].span.text.truncate(end);
        }
        for run in &mut spans {
            run.span.target = None;
        }
        let label = AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(1));
        let label_width = label
            .layout(columns, 1, None)
            .last()
            .map_or(0, |(glyph, _)| glyph.column.saturating_add(glyph.width));
        let track = columns.saturating_sub(label_width.saturating_add(1));
        let filled = (position * u128::from(track) / total) as u16;
        let mut spans = label.into_spans();
        if track > 0 {
            spans.push(TextSpan::plain(" ").into());
            spans.push(self.filled.span(filled));
            spans.push(self.unfilled.span(track - filled));
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(1))
    }
}

/// Display the newest samples within a fixed cell budget.
pub fn sparkline(samples: &[i64], columns: u16, bounds: Option<(i64, i64)>) -> RichText {
    let glyphs = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let tail = &samples[samples.len().saturating_sub(usize::from(columns))..];
    let (min, max) = bounds.filter(|(min, max)| min < max).unwrap_or_else(|| {
        let min = tail.iter().copied().min().unwrap_or_default();
        let max = tail.iter().copied().max().unwrap_or_default();
        (min, max)
    });
    let range = i128::from(max) - i128::from(min);
    let line: String = tail
        .iter()
        .map(|&sample| {
            let level = if range == 0 {
                0
            } else {
                (i128::from(sample.clamp(min, max)) - i128::from(min)) * 7 / range
            };
            glyphs[level as usize]
        })
        .collect();
    RichText {
        overflow: TextOverflow::Clip,
        rows: Some(1),
        ..RichText::plain(line)
    }
}
