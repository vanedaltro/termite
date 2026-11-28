//! Terminal-safe indicators and compact data views.

use alloc::{format, string::String, vec};

use serde::Deserialize;

use crate::{Color, RichText, TextOverflow, TextSpan, TextStyle};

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
