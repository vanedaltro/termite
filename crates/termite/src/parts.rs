//! Paint-only widget parts resolved from stylesheet part properties.

use crate::{TextAttributeOverrides, TextStyle};

/// Colors and text flags for one named widget part. Unset fields inherit the
/// layer underneath, so a part only overrides what its declarations name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PartStyle {
    pub(crate) style: TextStyle,
    pub(crate) attributes: TextAttributeOverrides,
}

impl From<TextStyle> for PartStyle {
    fn from(style: TextStyle) -> Self {
        Self {
            style,
            attributes: TextAttributeOverrides::default(),
        }
    }
}

impl PartStyle {
    /// Layer this part over `under`, field by field.
    pub(crate) fn over(self, under: Self) -> Self {
        let a = self.attributes;
        let b = under.attributes;
        Self {
            style: TextStyle {
                foreground: self.style.foreground.or(under.style.foreground),
                background: self.style.background.or(under.style.background),
                bold: self.style.bold.or(under.style.bold),
            },
            attributes: TextAttributeOverrides {
                dim: a.dim.or(b.dim),
                italic: a.italic.or(b.italic),
                overline: a.overline.or(b.overline),
                underline: a.underline.or(b.underline),
                underline_color: a.underline_color.or(b.underline_color),
                blink: a.blink.or(b.blink),
                reverse: a.reverse.or(b.reverse),
                hidden: a.hidden.or(b.hidden),
                strike: a.strike.or(b.strike),
            },
        }
    }

    pub(crate) fn span(self, text: impl Into<String>) -> crate::AttributedTextSpan {
        crate::AttributedTextSpan {
            span: crate::TextSpan::plain(text).styled(self.style),
            attributes: self.attributes,
        }
    }

    /// Layer an optional part over each attributed span, keeping the span's
    /// own fields wherever the part leaves them unset.
    pub(crate) fn paint_over(
        part: Option<Self>,
        spans: Vec<crate::AttributedTextSpan>,
    ) -> Vec<crate::AttributedTextSpan> {
        let Some(part) = part else {
            return spans;
        };
        spans
            .into_iter()
            .map(|span| {
                let own = Self {
                    style: span.span.style,
                    attributes: span.attributes,
                };
                let painted = part.over(own);
                crate::AttributedTextSpan {
                    span: crate::TextSpan {
                        style: painted.style,
                        ..span.span
                    },
                    attributes: painted.attributes,
                }
            })
            .collect()
    }

    /// Layer an optional part over `under`.
    pub(crate) fn layer(part: Option<Self>, under: Self) -> Self {
        part.map_or(under, |part| part.over(under))
    }
}

/// Every named part, in stylesheet property order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Part {
    Caret,
    Selection,
    Placeholder,
    Suggestion,
    Gutter,
    CursorLine,
    BracketMatch,
    Indicator,
    IndicatorSelected,
    OptionHighlight,
    OptionDisabled,
    Slider,
    OptionSeparator,
    TreeGuide,
    TreeFolder,
    TreeFile,
    TreeExtension,
    TreeHidden,
    TableHeaderCursor,
    TableHeaderHover,
    TableFixedCursor,
    TableFixedHover,
    MarkdownEmphasis,
    MarkdownStrong,
    MarkdownStrike,
    MarkdownCode,
    MarkdownTableHeader,
    MarkdownTableLine,
    SyntaxKeyword,
    SyntaxString,
    SyntaxKey,
    SyntaxNumber,
    SyntaxComment,
    SyntaxPunctuation,
    TabActive,
    TabTrack,
    TabIndicator,
    TreeCursor,
    TableCursor,
    SuggestionMenu,
    SuggestionMenuHighlight,
    SplitterDivider,
    SplitterDividerHover,
    SplitterDividerActive,
    // Categorical plot parts (ABI 1.131).
    BarAxis,
    BarLabel,
    BarLegend,
    HeatmapLabel,
    HeatmapLegend,
    HeatmapMissing,
    /// Ink cells of big text (ABI 1.132).
    Glyph,
    // Interactive chart parts (ABI 1.133).
    ChartCrosshair,
    ChartCursor,
    ChartTooltip,
    ChartSelection,
    // Chart annotation parts (ABI 1.134).
    ChartThreshold,
    ChartBand,
    ChartAnnotation,
    // Candlestick, box plot and pie parts (ABI 1.135).
    CandleRising,
    CandleFalling,
    CandleVolume,
    BoxPlot,
    BoxMedian,
    BoxOutlier,
    PieCenter,
    PieLegend,
    PieOther,
    /// Uncommitted input-method text in a field or editor (ABI 1.NEXT).
    Preedit,
}

impl Part {
    pub(crate) const COUNT: usize = Self::Preedit as usize + 1;
    pub(crate) const ALL: [Self; Self::COUNT] = [
        Self::Caret,
        Self::Selection,
        Self::Placeholder,
        Self::Suggestion,
        Self::Gutter,
        Self::CursorLine,
        Self::BracketMatch,
        Self::Indicator,
        Self::IndicatorSelected,
        Self::OptionHighlight,
        Self::OptionDisabled,
        Self::Slider,
        Self::OptionSeparator,
        Self::TreeGuide,
        Self::TreeFolder,
        Self::TreeFile,
        Self::TreeExtension,
        Self::TreeHidden,
        Self::TableHeaderCursor,
        Self::TableHeaderHover,
        Self::TableFixedCursor,
        Self::TableFixedHover,
        Self::MarkdownEmphasis,
        Self::MarkdownStrong,
        Self::MarkdownStrike,
        Self::MarkdownCode,
        Self::MarkdownTableHeader,
        Self::MarkdownTableLine,
        Self::SyntaxKeyword,
        Self::SyntaxString,
        Self::SyntaxKey,
        Self::SyntaxNumber,
        Self::SyntaxComment,
        Self::SyntaxPunctuation,
        Self::TabActive,
        Self::TabTrack,
        Self::TabIndicator,
        Self::TreeCursor,
        Self::TableCursor,
        Self::SuggestionMenu,
        Self::SuggestionMenuHighlight,
        Self::SplitterDivider,
        Self::SplitterDividerHover,
        Self::SplitterDividerActive,
        Self::BarAxis,
        Self::BarLabel,
        Self::BarLegend,
        Self::HeatmapLabel,
        Self::HeatmapLegend,
        Self::HeatmapMissing,
        Self::Glyph,
        Self::ChartCrosshair,
        Self::ChartCursor,
        Self::ChartTooltip,
        Self::ChartSelection,
        Self::ChartThreshold,
        Self::ChartBand,
        Self::ChartAnnotation,
        Self::CandleRising,
        Self::CandleFalling,
        Self::CandleVolume,
        Self::BoxPlot,
        Self::BoxMedian,
        Self::BoxOutlier,
        Self::PieCenter,
        Self::PieLegend,
        Self::PieOther,
        Self::Preedit,
    ];

    /// The stylesheet property prefix, followed by `-color`, `-background` or `-style`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Caret => "caret",
            Self::Selection => "selection",
            Self::Placeholder => "placeholder",
            Self::Suggestion => "suggestion",
            Self::Gutter => "gutter",
            Self::CursorLine => "cursor-line",
            Self::BracketMatch => "bracket-match",
            Self::Indicator => "indicator",
            Self::IndicatorSelected => "indicator-selected",
            Self::OptionHighlight => "option-highlight",
            Self::OptionDisabled => "option-disabled",
            Self::Slider => "slider",
            Self::OptionSeparator => "option-separator",
            Self::TreeGuide => "tree-guide",
            Self::TreeFolder => "tree-folder",
            Self::TreeFile => "tree-file",
            Self::TreeExtension => "tree-extension",
            Self::TreeHidden => "tree-hidden",
            Self::TableHeaderCursor => "table-header-cursor",
            Self::TableHeaderHover => "table-header-hover",
            Self::TableFixedCursor => "table-fixed-cursor",
            Self::TableFixedHover => "table-fixed-hover",
            Self::MarkdownEmphasis => "markdown-emphasis",
            Self::MarkdownStrong => "markdown-strong",
            Self::MarkdownStrike => "markdown-strike",
            Self::MarkdownCode => "markdown-code",
            Self::MarkdownTableHeader => "markdown-table-header",
            Self::MarkdownTableLine => "markdown-table-line",
            Self::SyntaxKeyword => "syntax-keyword",
            Self::SyntaxString => "syntax-string",
            Self::SyntaxKey => "syntax-key",
            Self::SyntaxNumber => "syntax-number",
            Self::SyntaxComment => "syntax-comment",
            Self::SyntaxPunctuation => "syntax-punctuation",
            Self::TabActive => "tab-active",
            Self::TabTrack => "tab-track",
            Self::TabIndicator => "tab-indicator",
            Self::TreeCursor => "tree-cursor",
            Self::TableCursor => "table-cursor",
            Self::SuggestionMenu => "suggestion-menu",
            Self::SuggestionMenuHighlight => "suggestion-menu-highlight",
            Self::SplitterDivider => "splitter-divider",
            Self::SplitterDividerHover => "splitter-divider-hover",
            Self::SplitterDividerActive => "splitter-divider-active",
            Self::BarAxis => "bar-axis",
            Self::BarLabel => "bar-label",
            Self::BarLegend => "bar-legend",
            Self::HeatmapLabel => "heatmap-label",
            Self::HeatmapLegend => "heatmap-legend",
            Self::HeatmapMissing => "heatmap-missing",
            Self::Glyph => "glyph",
            Self::ChartCrosshair => "chart-crosshair",
            Self::ChartCursor => "chart-cursor",
            Self::ChartTooltip => "chart-tooltip",
            Self::ChartSelection => "chart-selection",
            Self::ChartThreshold => "chart-threshold",
            Self::ChartBand => "chart-band",
            Self::ChartAnnotation => "chart-annotation",
            Self::CandleRising => "candle-rising",
            Self::CandleFalling => "candle-falling",
            Self::CandleVolume => "candle-volume",
            Self::BoxPlot => "box-plot",
            Self::BoxMedian => "box-median",
            Self::BoxOutlier => "box-outlier",
            Self::PieCenter => "pie-center",
            Self::PieLegend => "pie-legend",
            Self::PieOther => "pie-other",
            Self::Preedit => "preedit",
        }
    }
}

/// Resolved part styles for one widget in its current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WidgetParts {
    parts: [Option<PartStyle>; Part::COUNT],
}

impl Default for WidgetParts {
    fn default() -> Self {
        Self {
            parts: [None; Part::COUNT],
        }
    }
}

impl WidgetParts {
    pub(crate) fn new(parts: [Option<PartStyle>; Part::COUNT]) -> Self {
        Self { parts }
    }

    pub(crate) fn get(&self, part: Part) -> Option<PartStyle> {
        self.parts[part as usize]
    }
}
