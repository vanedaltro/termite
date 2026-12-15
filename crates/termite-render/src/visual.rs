//! Terminal-safe indicators and compact data views.

use alloc::{
    format,
    string::{String, ToString},
    vec,
};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, RichText, TextAlign, TextAttributeOverrides,
    TextOverflow, TextSpan, TextStyle,
};

/// How a [`Progress`] is drawn.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ProgressKind {
    /// A `█░` bar followed by the percentage.
    #[default]
    Bar,
    /// A `▰▱` gauge followed by the percentage.
    Gauge,
    /// Only the percentage, or a spinner while the total is unknown.
    Inline,
    /// A spinner while the total is unknown, otherwise the percentage.
    Busy,
}

/// A one-row progress indicator after an optional label.
///
/// New fields may be added in a minor release, so build the value with
/// [`Progress::new`] (or `Default`) and the `with_*` setters rather than a
/// struct literal.
///
/// ```
/// use termite_render::{Progress, ProgressKind};
///
/// let progress = Progress::new(1, Some(4)).with_kind(ProgressKind::Inline);
/// let text = progress.display();
/// assert_eq!(text.spans.last().map(|span| span.text.as_str()), Some("25%"));
/// ```
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Progress {
    /// Text before the indicator.
    pub label: String,
    /// The completed amount.
    pub position: u64,
    /// The amount that completes it; `None` or zero shows indeterminate progress.
    pub total: Option<u64>,
    /// The animation step of a spinner or an indeterminate bar.
    pub phase: u64,
    /// The bar's width in cells.
    pub columns: u16,
    /// How it is drawn.
    pub kind: ProgressKind,
}

impl Progress {
    /// A bar at `position` of `total`, with no label and no columns; `None`
    /// or a zero total shows indeterminate progress.
    pub fn new(position: u64, total: Option<u64>) -> Self {
        Self {
            position,
            total,
            ..Self::default()
        }
    }

    /// The same indicator after the label `value`.
    #[must_use]
    pub fn with_label(mut self, value: impl Into<String>) -> Self {
        self.label = value.into();
        self
    }

    /// The same indicator at the completed amount `value`.
    #[must_use]
    pub const fn with_position(mut self, value: u64) -> Self {
        self.position = value;
        self
    }

    /// The same indicator with the total `value`; `None` or zero is indeterminate.
    #[must_use]
    pub const fn with_total(mut self, value: Option<u64>) -> Self {
        self.total = value;
        self
    }

    /// The same indicator at animation step `value`.
    #[must_use]
    pub const fn with_phase(mut self, value: u64) -> Self {
        self.phase = value;
        self
    }

    /// The same indicator with a bar `value` cells wide.
    #[must_use]
    pub const fn with_columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// The same indicator drawn as `value`.
    #[must_use]
    pub const fn with_kind(mut self, value: ProgressKind) -> Self {
        self.kind = value;
        self
    }

    /// Draw the indicator on one row.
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
        let accent = TextStyle::new().with_foreground(Color::BrightCyan);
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
        RichText::new(spans)
            .with_overflow(TextOverflow::Clip)
            .with_rows(Some(1))
    }
}

/// One segment of a thin, single-row gauge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineGaugeSegment {
    /// The glyph the segment repeats; it must be one cell wide.
    pub symbol: char,
    /// Colors and weight.
    pub style: TextStyle,
    /// Inline attributes.
    pub attributes: TextAttributeOverrides,
}

impl LineGaugeSegment {
    fn valid(self) -> bool {
        // Gauge symbols are single-cell in every width profile.
        crate::text::is_narrow_char(self.symbol, crate::text::WidthProfile::DEFAULT)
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
///
/// ```
/// use termite_render::LineGauge;
///
/// let gauge = LineGauge { position: 50, total: 100, ..LineGauge::default() };
/// let text = gauge.display(10);
/// let row: String = text.as_text().spans.iter().map(|span| span.text.as_str()).collect();
/// // Without a label the gauge shows its percentage, then one space and the bar.
/// assert_eq!(row, " 50% ━━───");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineGauge {
    /// The completed amount.
    pub position: u64,
    /// The amount that fills the gauge.
    pub total: u64,
    /// Text before the bar; `None` shows the rounded percentage.
    pub label: Option<AttributedRichText>,
    /// The filled part.
    pub filled: LineGaugeSegment,
    /// The unfilled part.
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
                style: TextStyle::new().with_foreground(Color::BrightCyan),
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
    /// Whether both segment glyphs are one cell wide.
    pub fn valid(&self) -> bool {
        self.filled.valid() && self.unfilled.valid()
    }

    /// Draw the label and the bar in `columns` cells.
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
    RichText::plain(line)
        .with_overflow(TextOverflow::Clip)
        .with_rows(Some(1))
}
