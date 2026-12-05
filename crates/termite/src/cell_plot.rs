//! Shared cell grid, paint context and number labels for the categorical
//! bar chart, the histogram and the heatmap (ABI 1.NEXT).
//!
//! These plots draw whole and fractional cells directly instead of going
//! through the marker raster, so a bar top can use an eighth block and a
//! heatmap cell can carry its own background color.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{
    AttributedRichText, AttributedTextSpan, TextAlign, TextAttributeOverrides, TextOverflow,
    TextSpan, TextStyle,
    parts::{Part, PartStyle, WidgetParts},
};

/// How a categorical plot is painted in the current session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlotContext {
    /// Paint without color: bar series use distinct fill patterns and a
    /// heatmap in automatic shading uses shade glyphs. A session sets this
    /// from its no-color state (`NO_COLOR` or monochrome depth).
    pub no_color: bool,
    pub(crate) parts: PlotParts,
}

impl PlotContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_no_color(mut self, no_color: bool) -> Self {
        self.no_color = no_color;
        self
    }

    pub(crate) fn with_parts(mut self, parts: Option<&WidgetParts>) -> Self {
        if let Some(parts) = parts {
            self.parts = PlotParts {
                bar_axis: parts.get(Part::BarAxis),
                bar_label: parts.get(Part::BarLabel),
                bar_legend: parts.get(Part::BarLegend),
                heatmap_label: parts.get(Part::HeatmapLabel),
                heatmap_legend: parts.get(Part::HeatmapLegend),
                heatmap_missing: parts.get(Part::HeatmapMissing),
            };
        }
        self
    }
}

/// Stylesheet parts that layer over a plot's default paint.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PlotParts {
    pub(crate) bar_axis: Option<PartStyle>,
    pub(crate) bar_label: Option<PartStyle>,
    pub(crate) bar_legend: Option<PartStyle>,
    pub(crate) heatmap_label: Option<PartStyle>,
    pub(crate) heatmap_legend: Option<PartStyle>,
    pub(crate) heatmap_missing: Option<PartStyle>,
}

/// One mounted categorical plot node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CellPlot {
    Bars(crate::BarChart),
    Histogram(crate::Histogram),
    Heatmap(crate::Heatmap),
}

impl CellPlot {
    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::Bars(chart) => chart.valid(),
            Self::Histogram(histogram) => histogram.valid(),
            Self::Heatmap(heatmap) => heatmap.valid(),
        }
    }

    /// The preferred height in rows.
    pub(crate) fn rows(&self) -> u16 {
        match self {
            Self::Bars(chart) => chart.rows,
            Self::Histogram(histogram) => histogram.rows,
            Self::Heatmap(heatmap) => heatmap.natural_rows(),
        }
    }

    /// The natural width in columns, or zero to fill the allocated width.
    pub(crate) fn intrinsic_columns(&self) -> u16 {
        match self {
            Self::Bars(_) | Self::Histogram(_) => 0,
            Self::Heatmap(heatmap) => heatmap.natural_columns(),
        }
    }

    pub(crate) fn display(
        &self,
        columns: u16,
        height: u16,
        context: PlotContext,
    ) -> AttributedRichText {
        match self {
            Self::Bars(chart) => chart.display_with(columns, height, context),
            Self::Histogram(histogram) => histogram.display_with(columns, height, context),
            Self::Heatmap(heatmap) => heatmap.display_with(columns, height, context),
        }
    }

    /// The `widget_state` reply for the plot.
    pub(crate) fn state(&self, no_color: bool) -> serde_json::Value {
        match self {
            Self::Bars(chart) => chart.state(),
            Self::Histogram(histogram) => histogram.state(),
            Self::Heatmap(heatmap) => heatmap.state(no_color),
        }
    }
}

impl crate::Session {
    /// The categorical plot mounted at `key` on the active view.
    pub(crate) fn cell_plot(&self, key: crate::Key) -> Option<&CellPlot> {
        match &self.root.as_ref()?.find(key)?.kind {
            crate::view::Kind::CellPlot(plot) => Some(plot),
            _ => None,
        }
    }

    /// Whether the session currently paints without color.
    pub(crate) fn plot_no_color(&self) -> bool {
        self.styles.no_color_state()
    }
}

/// A label is printable when it has no control characters.
pub(crate) fn printable(text: &str) -> bool {
    !text.chars().any(char::is_control)
}

pub(crate) fn text_width(text: &str) -> u16 {
    text.graphemes(true)
        .map(|grapheme| grapheme.width().min(2) as u16)
        .fold(0, u16::saturating_add)
}

/// The longest prefix of `text` that fits `width` cells.
pub(crate) fn truncate(text: &str, width: u16) -> &str {
    let mut used = 0u16;
    for (index, grapheme) in text.grapheme_indices(true) {
        let cells = grapheme.width().min(2) as u16;
        if used + cells > width {
            return &text[..index];
        }
        used += cells;
    }
    text
}

/// A compact label for an axis value: up to two decimals with trailing
/// zeros removed, and `k`, `M`, `G` or `T` with one decimal from ten
/// thousand upward.
pub fn format_plot_value(value: f64) -> String {
    let trim = |text: String| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text
        }
    };
    let magnitude = value.abs();
    let text = if magnitude >= 1e4 {
        let (scaled, suffix) = [(1e12, "T"), (1e9, "G"), (1e6, "M"), (1e3, "k")]
            .into_iter()
            .find(|(scale, _)| magnitude >= *scale)
            .map(|(scale, suffix)| (value / scale, suffix))
            .unwrap_or((value, ""));
        if scaled.abs() >= 1e4 {
            format!("{scaled:.0e}{suffix}")
        } else {
            format!("{}{suffix}", trim(format!("{scaled:.1}")))
        }
    } else {
        trim(format!("{value:.2}"))
    };
    if text == "-0" { "0".to_owned() } else { text }
}

#[derive(Clone)]
enum Cell {
    Empty,
    Glyph {
        text: String,
        width: u16,
        paint: PartStyle,
    },
    Continuation,
}

/// A cell grid that keeps grapheme widths and attributes.
pub(crate) struct PlotGrid {
    pub(crate) width: u16,
    pub(crate) height: u16,
    cells: Vec<Cell>,
}

impl PlotGrid {
    pub(crate) fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::Empty; usize::from(width) * usize::from(height)],
        }
    }

    fn index(&self, column: u16, row: u16) -> usize {
        usize::from(row) * usize::from(self.width) + usize::from(column)
    }

    /// Write a single-width glyph.
    pub(crate) fn glyph(&mut self, column: u16, row: u16, glyph: char, paint: PartStyle) {
        let mut buffer = [0; 4];
        self.put(
            i32::from(column),
            row,
            glyph.encode_utf8(&mut buffer),
            1,
            paint,
        );
    }

    /// Write a grapheme only when it fits, clearing any wide glyph it splits.
    fn put(&mut self, column: i32, row: u16, text: &str, width: u16, paint: PartStyle) {
        let Ok(column) = u16::try_from(column) else {
            return;
        };
        if row >= self.height || u32::from(column) + u32::from(width) > u32::from(self.width) {
            return;
        }
        for covered in column..column + width {
            let index = self.index(covered, row);
            match self.cells[index] {
                Cell::Continuation if covered > 0 => {
                    let left = self.index(covered - 1, row);
                    self.cells[left] = Cell::Empty;
                }
                Cell::Glyph { width: 2, .. } if covered + 1 < self.width => {
                    let right = self.index(covered + 1, row);
                    self.cells[right] = Cell::Empty;
                }
                _ => {}
            }
        }
        let index = self.index(column, row);
        self.cells[index] = Cell::Glyph {
            text: text.to_owned(),
            width,
            paint,
        };
        if width == 2 {
            self.cells[index + 1] = Cell::Continuation;
        }
    }

    /// Write text from `column` and return the column after it.
    pub(crate) fn text(&mut self, mut column: i32, row: u16, text: &str, paint: PartStyle) -> i32 {
        for grapheme in text.graphemes(true) {
            let width = grapheme.width().min(2) as u16;
            if width == 0 {
                continue;
            }
            self.put(column, row, grapheme, width, paint);
            column += i32::from(width);
        }
        column
    }

    pub(crate) fn into_text(self) -> AttributedRichText {
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        let width = usize::from(self.width);
        for (row, cells) in self.cells.chunks(width.max(1)).enumerate() {
            if row > 0 {
                spans.push(TextSpan::plain("\n").into());
            }
            let mut blank = 0usize;
            for cell in cells {
                match cell {
                    Cell::Empty => blank += 1,
                    Cell::Continuation => {}
                    Cell::Glyph { text, paint, .. } => {
                        if blank > 0 {
                            spans.push(TextSpan::plain(" ".repeat(blank)).into());
                            blank = 0;
                        }
                        spans.push(paint.span(text.clone()));
                    }
                }
            }
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(self.height))
    }
}

/// A part painted over a default style.
pub(crate) fn paint(part: Option<PartStyle>, style: TextStyle) -> PartStyle {
    PartStyle::layer(
        part,
        PartStyle {
            style,
            attributes: TextAttributeOverrides::default(),
        },
    )
}
