use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fmt,
};

mod transition;

pub(crate) use transition::StyleMotion;

use crate::{
    Color, ComponentKind, Edge, Invalidation, Key, Node, ScrollbarVisibility, Scrollbars, Style,
    TextAlign, TextAttributeOverrides, TextFlow, TextOverflow, TextStyle, ThemeAppearance,
    border_merge::BorderMerge,
    component::Components,
    decoration::{EdgeColorRole, EdgeInsets, KeylineWeight, LineKind},
    layout::FlowLimit,
    scroll::ScrollSettings,
};

/// How many colors the session paints with.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    /// 24-bit RGB colors.
    #[default]
    TrueColor,
    /// The 256-color palette: RGB colors map to the nearest entry.
    Indexed,
    /// No color: every color paints as the terminal default.
    Monochrome,
}

/// The closest neutral entry of the fixed xterm cube and gray ramp.
fn nearest_neutral(level: u8) -> Color {
    const CUBE: [(u8, u8); 6] = [
        (16, 0),
        (59, 95),
        (102, 135),
        (145, 175),
        (188, 215),
        (231, 255),
    ];
    CUBE.into_iter()
        .chain((232..=255).map(|index| (index, 8 + (index - 232) * 10)))
        .min_by_key(|&(index, value)| (value.abs_diff(level), index))
        .map_or(Color::Default, |(index, _)| Color::Indexed(index))
}

impl ColorDepth {
    pub(crate) fn resolve(self, color: Color) -> Color {
        match (self, color) {
            (Self::Monochrome, _) => Color::Default,
            (Self::Indexed, Color::Rgb(red, green, blue)) => {
                let bucket = |component: u8| ((u16::from(component) * 5 + 127) / 255) as u8;
                Color::Indexed(16 + 36 * bucket(red) + 6 * bucket(green) + bucket(blue))
            }
            _ => color,
        }
    }
}

/// A stylesheet that could not be parsed.
///
/// New fields may be added in a minor release.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StyleError {
    /// The byte offset of the error in the stylesheet.
    pub offset: usize,
    /// What went wrong.
    pub message: &'static str,
}

impl fmt::Display for StyleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stylesheet byte {}: {}", self.offset, self.message)
    }
}

impl Error for StyleError {}

#[derive(Default, Clone)]
pub(crate) struct Styles {
    rules: Vec<Rule>,
    pub(crate) tokens: BTreeMap<String, Color>,
    pub(crate) palette_tokens: BTreeMap<String, Color>,
    /// Tokens below the palette: a selected palette that defines the name replaces them.
    pub(crate) fallback_tokens: BTreeMap<String, Color>,
    resolved_tokens: BTreeMap<String, Color>,
    resolved_paint_tokens: BTreeMap<&'static str, PaintColor>,
    pub(crate) appearance: Option<ThemeAppearance>,
    pub(crate) depth: ColorDepth,
    pub(crate) color_policy: crate::ColorPolicy,
    pub(crate) no_color_preference: bool,
    uses_layout_styles: bool,
    hover_invalidation: Option<Invalidation>,
    uses_sibling_positions: bool,
    uses_surfaces: bool,
    uses_borders: bool,
    uses_padding: bool,
    pub(crate) uses_margins: bool,
    /// Set once a submitted view contains a rule, whose default margins
    /// take part in the cascade even without authored margins.
    pub(crate) rule_margins: bool,
    pub(crate) uses_visibility: bool,
    pub(crate) uses_display: bool,
    uses_offsets: bool,
    uses_constraints: bool,
    pub(crate) uses_screen_overlays: bool,
    uses_layer_rules: bool,
    pub(crate) uses_shadows: bool,
    pub(crate) uses_overflow: bool,
    pub(crate) uses_position: bool,
    pub(crate) uses_flow_edges: bool,
    uses_layout_override: bool,
    uses_alignment: bool,
    pub(crate) uses_box_dimensions: bool,
    pub(crate) uses_width_expansion: bool,
    uses_action_links: bool,
    uses_parts: bool,
    inherited_text_rules: Vec<usize>,
    pub(crate) uses_action_link_hover: bool,
    uses_pointer_shapes: bool,
    uses_text_flow: bool,
    uses_direction: bool,
    /// Properties named by any transition declaration, tracked on every node.
    transition_properties: Vec<Property>,
    pub(crate) motion: StyleMotion,
}

#[derive(Clone)]
struct Rule {
    selectors: Vec<Selector>,
    declarations: Vec<Declaration>,
    /// The declarations as authored, before shorthand expansion, for inspection.
    authored: Vec<AuthoredDeclaration>,
}

/// One declaration as written in the stylesheet, with variables expanded.
#[derive(Clone)]
pub(crate) struct AuthoredDeclaration {
    pub(crate) property: String,
    pub(crate) value: String,
    pub(crate) important: bool,
}

/// A stylesheet rule that matches an inspected node, with the selector of
/// that rule that matched with the highest specificity.
pub(crate) struct MatchedRule<'a> {
    /// The rule's position in the stylesheet, which breaks specificity ties.
    pub(crate) index: usize,
    pub(crate) selector: &'a str,
    pub(crate) specificity: (usize, usize, usize),
    pub(crate) declarations: &'a [AuthoredDeclaration],
}

struct RuleScope {
    index: usize,
    expressions: Vec<String>,
    body_start: usize,
}

#[derive(Clone)]
struct Selector {
    first: Compound,
    rest: Vec<(Relation, Compound)>,
    specificity: (usize, usize, usize),
    /// The selector as written after nesting expansion, for inspection.
    text: String,
}

#[derive(Clone, Copy)]
enum Relation {
    Child,
    Descendant,
}

#[derive(Default, Clone)]
struct Compound {
    kind: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    states: Vec<State>,
}

#[derive(Clone)]
enum State {
    Focus,
    CanFocus,
    Blur,
    FocusWithin,
    Hover,
    Disabled,
    Enabled,
    Empty,
    Inline,
    Ansi,
    NoColor,
    MaximizedView,
    Appearance(ThemeAppearance),
    Sibling(SiblingSelector),
}

#[derive(Clone)]
enum SiblingSelector {
    First,
    Last,
    FirstOfType,
    LastOfType,
    Odd,
    Even,
}

#[derive(Clone, Copy)]
struct SiblingPosition {
    ordinal: usize,
    last: bool,
    first_of_type: bool,
    last_of_type: bool,
}

pub(crate) struct SiblingPositions {
    displayed: HashMap<Key, SiblingPosition>,
    parents_with_children: HashSet<Key>,
    before_display: Option<Box<Self>>,
    visible_odd: Option<HashSet<Key>>,
}

impl SiblingPositions {
    fn new(root: &Node, displayed: impl Fn(&[&Node]) -> bool) -> Self {
        let mut positions = Self {
            displayed: HashMap::from([(
                root.key,
                SiblingPosition {
                    ordinal: 1,
                    last: true,
                    first_of_type: true,
                    last_of_type: true,
                },
            )]),
            parents_with_children: HashSet::new(),
            before_display: None,
            visible_odd: None,
        };
        positions.record_children(root, &mut HashMap::new(), &mut vec![root], &displayed);
        positions
    }

    fn record_children<'a>(
        &mut self,
        parent: &'a Node,
        last_by_kind: &mut HashMap<ComponentKind, Key>,
        path: &mut Vec<&'a Node>,
        displayed: &impl Fn(&[&Node]) -> bool,
    ) {
        let mut last_child = None;
        last_by_kind.clear();
        let mut ordinal = 0;
        parent.visit_displayed_children(|child| {
            path.push(child);
            let included = displayed(path);
            path.pop();
            if !included {
                return;
            }
            ordinal += 1;
            last_child = Some(child.key);
            let previous = last_by_kind.insert(child.component_kind(), child.key);
            if let Some(position) = previous.and_then(|key| self.displayed.get_mut(&key)) {
                position.last_of_type = false;
            }
            self.displayed.insert(
                child.key,
                SiblingPosition {
                    ordinal,
                    last: false,
                    first_of_type: previous.is_none(),
                    last_of_type: true,
                },
            );
        });
        if let Some(position) = last_child.and_then(|key| self.displayed.get_mut(&key)) {
            position.last = true;
            self.parents_with_children.insert(parent.key);
        }
        parent.visit_children(|child| {
            path.push(child);
            self.record_children(child, last_by_kind, path, displayed);
            path.pop();
        });
    }

    fn record_visible_odd<'a>(
        &self,
        parent: &'a Node,
        inherited_visibility: bool,
        path: &mut Vec<&'a Node>,
        visibility: &impl Fn(&[&Node]) -> Option<bool>,
        odd_keys: &mut HashSet<Key>,
    ) {
        let mut odd = true;
        parent.visit_children(|child| {
            path.push(child);
            let visible = visibility(path).unwrap_or(inherited_visibility);
            if visible && self.displayed.contains_key(&child.key) {
                if odd {
                    odd_keys.insert(child.key);
                }
                odd = !odd;
            }
            self.record_visible_odd(child, visible, path, visibility, odd_keys);
            path.pop();
        });
    }

    fn matches(&self, key: Key, selector: &SiblingSelector, visible_parity: bool) -> bool {
        let position = self.displayed.get(&key);
        if position.is_none()
            && self
                .before_display
                .as_ref()
                .is_some_and(|baseline| baseline.displayed.contains_key(&key))
        {
            return false;
        }
        let is_odd = || {
            if visible_parity && let Some(odd_keys) = &self.visible_odd {
                odd_keys.contains(&key)
            } else {
                position.is_some_and(|position| position.ordinal % 2 == 1)
            }
        };
        match selector {
            SiblingSelector::First => position.is_some_and(|position| position.ordinal == 1),
            SiblingSelector::Last => position.is_some_and(|position| position.last),
            SiblingSelector::FirstOfType => position.is_some_and(|position| position.first_of_type),
            SiblingSelector::LastOfType => position.is_some_and(|position| position.last_of_type),
            SiblingSelector::Odd => is_odd(),
            SiblingSelector::Even => !is_odd(),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SelectorContext<'a> {
    pub(crate) focus: Option<Key>,
    pub(crate) hovered: Option<Key>,
    pub(crate) components: &'a Components,
    pub(crate) routing: &'a crate::routing::Routing,
    pub(crate) siblings: Option<&'a SiblingPositions>,
    pub(crate) visible_parity: bool,
    pub(crate) appearance: Option<ThemeAppearance>,
    pub(crate) inline: bool,
    pub(crate) ansi: bool,
    pub(crate) no_color: bool,
    /// Whether the screen being styled presents a maximized component.
    pub(crate) maximized_view: bool,
    /// Breakpoint classes carried by the active screen's root node.
    pub(crate) screen: crate::breakpoints::ScreenClasses<'a>,
    /// Whether the tree is the tracked active root, whose stylesheet
    /// transition samples apply. Suspended screens drawn from the navigation
    /// stack reuse node keys and must resolve their raw cascade instead.
    pub(crate) motion: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(usize)]
enum Property {
    Foreground,
    Background,
    Bold,
    TextFlags,
    UnderlineColor,
    BackgroundTint,
    Tint,
    Opacity,
    TextOpacity,
    LinkColor,
    LinkBackground,
    LinkStyle,
    LinkColorHover,
    LinkBackgroundHover,
    LinkStyleHover,
    PartCaretColor,
    PartCaretBackground,
    PartCaretStyle,
    PartSelectionColor,
    PartSelectionBackground,
    PartSelectionStyle,
    PartPlaceholderColor,
    PartPlaceholderBackground,
    PartPlaceholderStyle,
    PartSuggestionColor,
    PartSuggestionBackground,
    PartSuggestionStyle,
    PartGutterColor,
    PartGutterBackground,
    PartGutterStyle,
    PartCursorLineColor,
    PartCursorLineBackground,
    PartCursorLineStyle,
    PartBracketMatchColor,
    PartBracketMatchBackground,
    PartBracketMatchStyle,
    PartIndicatorColor,
    PartIndicatorBackground,
    PartIndicatorStyle,
    PartIndicatorSelectedColor,
    PartIndicatorSelectedBackground,
    PartIndicatorSelectedStyle,
    PartOptionHighlightColor,
    PartOptionHighlightBackground,
    PartOptionHighlightStyle,
    PartOptionDisabledColor,
    PartOptionDisabledBackground,
    PartOptionDisabledStyle,
    PartSliderColor,
    PartSliderBackground,
    PartSliderStyle,
    PartOptionSeparatorColor,
    PartOptionSeparatorBackground,
    PartOptionSeparatorStyle,
    PartTreeGuideColor,
    PartTreeGuideBackground,
    PartTreeGuideStyle,
    PartTreeFolderColor,
    PartTreeFolderBackground,
    PartTreeFolderStyle,
    PartTreeFileColor,
    PartTreeFileBackground,
    PartTreeFileStyle,
    PartTreeExtensionColor,
    PartTreeExtensionBackground,
    PartTreeExtensionStyle,
    PartTreeHiddenColor,
    PartTreeHiddenBackground,
    PartTreeHiddenStyle,
    PartTableHeaderCursorColor,
    PartTableHeaderCursorBackground,
    PartTableHeaderCursorStyle,
    PartTableHeaderHoverColor,
    PartTableHeaderHoverBackground,
    PartTableHeaderHoverStyle,
    PartTableFixedCursorColor,
    PartTableFixedCursorBackground,
    PartTableFixedCursorStyle,
    PartTableFixedHoverColor,
    PartTableFixedHoverBackground,
    PartTableFixedHoverStyle,
    PartMarkdownEmphasisColor,
    PartMarkdownEmphasisBackground,
    PartMarkdownEmphasisStyle,
    PartMarkdownStrongColor,
    PartMarkdownStrongBackground,
    PartMarkdownStrongStyle,
    PartMarkdownStrikeColor,
    PartMarkdownStrikeBackground,
    PartMarkdownStrikeStyle,
    PartMarkdownCodeColor,
    PartMarkdownCodeBackground,
    PartMarkdownCodeStyle,
    PartMarkdownTableHeaderColor,
    PartMarkdownTableHeaderBackground,
    PartMarkdownTableHeaderStyle,
    PartMarkdownTableLineColor,
    PartMarkdownTableLineBackground,
    PartMarkdownTableLineStyle,
    PartSyntaxKeywordColor,
    PartSyntaxKeywordBackground,
    PartSyntaxKeywordStyle,
    PartSyntaxStringColor,
    PartSyntaxStringBackground,
    PartSyntaxStringStyle,
    PartSyntaxKeyColor,
    PartSyntaxKeyBackground,
    PartSyntaxKeyStyle,
    PartSyntaxNumberColor,
    PartSyntaxNumberBackground,
    PartSyntaxNumberStyle,
    PartSyntaxCommentColor,
    PartSyntaxCommentBackground,
    PartSyntaxCommentStyle,
    PartSyntaxPunctuationColor,
    PartSyntaxPunctuationBackground,
    PartSyntaxPunctuationStyle,
    PartTabActiveColor,
    PartTabActiveBackground,
    PartTabActiveStyle,
    PartTabTrackColor,
    PartTabTrackBackground,
    PartTabTrackStyle,
    PartTabIndicatorColor,
    PartTabIndicatorBackground,
    PartTabIndicatorStyle,
    PartTreeCursorColor,
    PartTreeCursorBackground,
    PartTreeCursorStyle,
    PartTableCursorColor,
    PartTableCursorBackground,
    PartTableCursorStyle,
    PartSuggestionMenuColor,
    PartSuggestionMenuBackground,
    PartSuggestionMenuStyle,
    PartSuggestionMenuHighlightColor,
    PartSuggestionMenuHighlightBackground,
    PartSuggestionMenuHighlightStyle,
    PartSplitterDividerColor,
    PartSplitterDividerBackground,
    PartSplitterDividerStyle,
    PartSplitterDividerHoverColor,
    PartSplitterDividerHoverBackground,
    PartSplitterDividerHoverStyle,
    PartSplitterDividerActiveColor,
    PartSplitterDividerActiveBackground,
    PartSplitterDividerActiveStyle,
    // Categorical plot parts (ABI 1.131).
    PartBarAxisColor,
    PartBarAxisBackground,
    PartBarAxisStyle,
    PartBarLabelColor,
    PartBarLabelBackground,
    PartBarLabelStyle,
    PartBarLegendColor,
    PartBarLegendBackground,
    PartBarLegendStyle,
    PartHeatmapLabelColor,
    PartHeatmapLabelBackground,
    PartHeatmapLabelStyle,
    PartHeatmapLegendColor,
    PartHeatmapLegendBackground,
    PartHeatmapLegendStyle,
    PartHeatmapMissingColor,
    PartHeatmapMissingBackground,
    PartHeatmapMissingStyle,
    PartGlyphColor,
    PartGlyphBackground,
    PartGlyphStyle,
    PartChartCrosshairColor,
    PartChartCrosshairBackground,
    PartChartCrosshairStyle,
    PartChartCursorColor,
    PartChartCursorBackground,
    PartChartCursorStyle,
    PartChartTooltipColor,
    PartChartTooltipBackground,
    PartChartTooltipStyle,
    PartChartSelectionColor,
    PartChartSelectionBackground,
    PartChartSelectionStyle,
    // Chart annotation parts (ABI 1.134).
    PartChartThresholdColor,
    PartChartThresholdBackground,
    PartChartThresholdStyle,
    PartChartBandColor,
    PartChartBandBackground,
    PartChartBandStyle,
    PartChartAnnotationColor,
    PartChartAnnotationBackground,
    PartChartAnnotationStyle,
    // Candlestick, box plot and pie parts (ABI 1.135).
    PartCandleRisingColor,
    PartCandleRisingBackground,
    PartCandleRisingStyle,
    PartCandleFallingColor,
    PartCandleFallingBackground,
    PartCandleFallingStyle,
    PartCandleVolumeColor,
    PartCandleVolumeBackground,
    PartCandleVolumeStyle,
    PartBoxPlotColor,
    PartBoxPlotBackground,
    PartBoxPlotStyle,
    PartBoxMedianColor,
    PartBoxMedianBackground,
    PartBoxMedianStyle,
    PartBoxOutlierColor,
    PartBoxOutlierBackground,
    PartBoxOutlierStyle,
    PartPieCenterColor,
    PartPieCenterBackground,
    PartPieCenterStyle,
    PartPieLegendColor,
    PartPieLegendBackground,
    PartPieLegendStyle,
    PartPieOtherColor,
    PartPieOtherBackground,
    PartPieOtherStyle,
    PartPreeditColor,
    PartPreeditBackground,
    PartPreeditStyle,
    Pointer,
    OffsetX,
    OffsetY,
    ConstrainX,
    ConstrainY,
    ScreenOverlay,
    Visibility,
    Display,
    Layer,
    Layers,
    Position,
    Dock,
    Split,
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    Expand,
    BoxSizing,
    AlignX,
    AlignY,
    ContentAlignX,
    ContentAlignY,
    Layout,
    GridColumnCount,
    GridRowCount,
    GridColumnGap,
    GridRowGap,
    GridColumns,
    GridRows,
    ColumnSpan,
    RowSpan,
    Shadow,
    PaddingTop,
    PaddingRight,
    PaddingBottom,
    PaddingLeft,
    MarginTop,
    MarginRight,
    MarginBottom,
    MarginLeft,
    TextAlign,
    TextWrap,
    TextOverflow,
    LinePad,
    Hatch,
    Keyline,
    OutlineTop,
    OutlineRight,
    OutlineBottom,
    OutlineLeft,
    BorderTop,
    BorderRight,
    BorderBottom,
    BorderLeft,
    BorderMerge,
    BorderTitleAlign,
    BorderTitleBackground,
    BorderTitleColor,
    BorderTitleStyle,
    BorderSubtitleAlign,
    BorderSubtitleBackground,
    BorderSubtitleColor,
    BorderSubtitleStyle,
    ScrollbarHorizontalSize,
    ScrollbarVerticalSize,
    ScrollbarVisibility,
    OverflowX,
    OverflowY,
    ScrollbarGutter,
    ScrollbarTrack,
    ScrollbarThumb,
    ScrollbarHoverTrack,
    ScrollbarHoverThumb,
    ScrollbarActiveTrack,
    ScrollbarActiveThumb,
    ScrollbarCorner,
    Direction,
    Transition,
}

impl Property {
    const COUNT: usize = Self::Transition as usize + 1;
    const PARTS: [[Self; 3]; crate::parts::Part::COUNT] = [
        [
            Self::PartCaretColor,
            Self::PartCaretBackground,
            Self::PartCaretStyle,
        ],
        [
            Self::PartSelectionColor,
            Self::PartSelectionBackground,
            Self::PartSelectionStyle,
        ],
        [
            Self::PartPlaceholderColor,
            Self::PartPlaceholderBackground,
            Self::PartPlaceholderStyle,
        ],
        [
            Self::PartSuggestionColor,
            Self::PartSuggestionBackground,
            Self::PartSuggestionStyle,
        ],
        [
            Self::PartGutterColor,
            Self::PartGutterBackground,
            Self::PartGutterStyle,
        ],
        [
            Self::PartCursorLineColor,
            Self::PartCursorLineBackground,
            Self::PartCursorLineStyle,
        ],
        [
            Self::PartBracketMatchColor,
            Self::PartBracketMatchBackground,
            Self::PartBracketMatchStyle,
        ],
        [
            Self::PartIndicatorColor,
            Self::PartIndicatorBackground,
            Self::PartIndicatorStyle,
        ],
        [
            Self::PartIndicatorSelectedColor,
            Self::PartIndicatorSelectedBackground,
            Self::PartIndicatorSelectedStyle,
        ],
        [
            Self::PartOptionHighlightColor,
            Self::PartOptionHighlightBackground,
            Self::PartOptionHighlightStyle,
        ],
        [
            Self::PartOptionDisabledColor,
            Self::PartOptionDisabledBackground,
            Self::PartOptionDisabledStyle,
        ],
        [
            Self::PartSliderColor,
            Self::PartSliderBackground,
            Self::PartSliderStyle,
        ],
        [
            Self::PartOptionSeparatorColor,
            Self::PartOptionSeparatorBackground,
            Self::PartOptionSeparatorStyle,
        ],
        [
            Self::PartTreeGuideColor,
            Self::PartTreeGuideBackground,
            Self::PartTreeGuideStyle,
        ],
        [
            Self::PartTreeFolderColor,
            Self::PartTreeFolderBackground,
            Self::PartTreeFolderStyle,
        ],
        [
            Self::PartTreeFileColor,
            Self::PartTreeFileBackground,
            Self::PartTreeFileStyle,
        ],
        [
            Self::PartTreeExtensionColor,
            Self::PartTreeExtensionBackground,
            Self::PartTreeExtensionStyle,
        ],
        [
            Self::PartTreeHiddenColor,
            Self::PartTreeHiddenBackground,
            Self::PartTreeHiddenStyle,
        ],
        [
            Self::PartTableHeaderCursorColor,
            Self::PartTableHeaderCursorBackground,
            Self::PartTableHeaderCursorStyle,
        ],
        [
            Self::PartTableHeaderHoverColor,
            Self::PartTableHeaderHoverBackground,
            Self::PartTableHeaderHoverStyle,
        ],
        [
            Self::PartTableFixedCursorColor,
            Self::PartTableFixedCursorBackground,
            Self::PartTableFixedCursorStyle,
        ],
        [
            Self::PartTableFixedHoverColor,
            Self::PartTableFixedHoverBackground,
            Self::PartTableFixedHoverStyle,
        ],
        [
            Self::PartMarkdownEmphasisColor,
            Self::PartMarkdownEmphasisBackground,
            Self::PartMarkdownEmphasisStyle,
        ],
        [
            Self::PartMarkdownStrongColor,
            Self::PartMarkdownStrongBackground,
            Self::PartMarkdownStrongStyle,
        ],
        [
            Self::PartMarkdownStrikeColor,
            Self::PartMarkdownStrikeBackground,
            Self::PartMarkdownStrikeStyle,
        ],
        [
            Self::PartMarkdownCodeColor,
            Self::PartMarkdownCodeBackground,
            Self::PartMarkdownCodeStyle,
        ],
        [
            Self::PartMarkdownTableHeaderColor,
            Self::PartMarkdownTableHeaderBackground,
            Self::PartMarkdownTableHeaderStyle,
        ],
        [
            Self::PartMarkdownTableLineColor,
            Self::PartMarkdownTableLineBackground,
            Self::PartMarkdownTableLineStyle,
        ],
        [
            Self::PartSyntaxKeywordColor,
            Self::PartSyntaxKeywordBackground,
            Self::PartSyntaxKeywordStyle,
        ],
        [
            Self::PartSyntaxStringColor,
            Self::PartSyntaxStringBackground,
            Self::PartSyntaxStringStyle,
        ],
        [
            Self::PartSyntaxKeyColor,
            Self::PartSyntaxKeyBackground,
            Self::PartSyntaxKeyStyle,
        ],
        [
            Self::PartSyntaxNumberColor,
            Self::PartSyntaxNumberBackground,
            Self::PartSyntaxNumberStyle,
        ],
        [
            Self::PartSyntaxCommentColor,
            Self::PartSyntaxCommentBackground,
            Self::PartSyntaxCommentStyle,
        ],
        [
            Self::PartSyntaxPunctuationColor,
            Self::PartSyntaxPunctuationBackground,
            Self::PartSyntaxPunctuationStyle,
        ],
        [
            Self::PartTabActiveColor,
            Self::PartTabActiveBackground,
            Self::PartTabActiveStyle,
        ],
        [
            Self::PartTabTrackColor,
            Self::PartTabTrackBackground,
            Self::PartTabTrackStyle,
        ],
        [
            Self::PartTabIndicatorColor,
            Self::PartTabIndicatorBackground,
            Self::PartTabIndicatorStyle,
        ],
        [
            Self::PartTreeCursorColor,
            Self::PartTreeCursorBackground,
            Self::PartTreeCursorStyle,
        ],
        [
            Self::PartTableCursorColor,
            Self::PartTableCursorBackground,
            Self::PartTableCursorStyle,
        ],
        [
            Self::PartSuggestionMenuColor,
            Self::PartSuggestionMenuBackground,
            Self::PartSuggestionMenuStyle,
        ],
        [
            Self::PartSuggestionMenuHighlightColor,
            Self::PartSuggestionMenuHighlightBackground,
            Self::PartSuggestionMenuHighlightStyle,
        ],
        [
            Self::PartSplitterDividerColor,
            Self::PartSplitterDividerBackground,
            Self::PartSplitterDividerStyle,
        ],
        [
            Self::PartSplitterDividerHoverColor,
            Self::PartSplitterDividerHoverBackground,
            Self::PartSplitterDividerHoverStyle,
        ],
        [
            Self::PartSplitterDividerActiveColor,
            Self::PartSplitterDividerActiveBackground,
            Self::PartSplitterDividerActiveStyle,
        ],
        [
            Self::PartBarAxisColor,
            Self::PartBarAxisBackground,
            Self::PartBarAxisStyle,
        ],
        [
            Self::PartBarLabelColor,
            Self::PartBarLabelBackground,
            Self::PartBarLabelStyle,
        ],
        [
            Self::PartBarLegendColor,
            Self::PartBarLegendBackground,
            Self::PartBarLegendStyle,
        ],
        [
            Self::PartHeatmapLabelColor,
            Self::PartHeatmapLabelBackground,
            Self::PartHeatmapLabelStyle,
        ],
        [
            Self::PartHeatmapLegendColor,
            Self::PartHeatmapLegendBackground,
            Self::PartHeatmapLegendStyle,
        ],
        [
            Self::PartHeatmapMissingColor,
            Self::PartHeatmapMissingBackground,
            Self::PartHeatmapMissingStyle,
        ],
        [
            Self::PartGlyphColor,
            Self::PartGlyphBackground,
            Self::PartGlyphStyle,
        ],
        [
            Self::PartChartCrosshairColor,
            Self::PartChartCrosshairBackground,
            Self::PartChartCrosshairStyle,
        ],
        [
            Self::PartChartCursorColor,
            Self::PartChartCursorBackground,
            Self::PartChartCursorStyle,
        ],
        [
            Self::PartChartTooltipColor,
            Self::PartChartTooltipBackground,
            Self::PartChartTooltipStyle,
        ],
        [
            Self::PartChartSelectionColor,
            Self::PartChartSelectionBackground,
            Self::PartChartSelectionStyle,
        ],
        // Chart annotation parts (ABI 1.134).
        [
            Self::PartChartThresholdColor,
            Self::PartChartThresholdBackground,
            Self::PartChartThresholdStyle,
        ],
        [
            Self::PartChartBandColor,
            Self::PartChartBandBackground,
            Self::PartChartBandStyle,
        ],
        [
            Self::PartChartAnnotationColor,
            Self::PartChartAnnotationBackground,
            Self::PartChartAnnotationStyle,
        ],
        // Candlestick, box plot and pie parts (ABI 1.135).
        [
            Self::PartCandleRisingColor,
            Self::PartCandleRisingBackground,
            Self::PartCandleRisingStyle,
        ],
        [
            Self::PartCandleFallingColor,
            Self::PartCandleFallingBackground,
            Self::PartCandleFallingStyle,
        ],
        [
            Self::PartCandleVolumeColor,
            Self::PartCandleVolumeBackground,
            Self::PartCandleVolumeStyle,
        ],
        [
            Self::PartBoxPlotColor,
            Self::PartBoxPlotBackground,
            Self::PartBoxPlotStyle,
        ],
        [
            Self::PartBoxMedianColor,
            Self::PartBoxMedianBackground,
            Self::PartBoxMedianStyle,
        ],
        [
            Self::PartBoxOutlierColor,
            Self::PartBoxOutlierBackground,
            Self::PartBoxOutlierStyle,
        ],
        [
            Self::PartPieCenterColor,
            Self::PartPieCenterBackground,
            Self::PartPieCenterStyle,
        ],
        [
            Self::PartPieLegendColor,
            Self::PartPieLegendBackground,
            Self::PartPieLegendStyle,
        ],
        [
            Self::PartPieOtherColor,
            Self::PartPieOtherBackground,
            Self::PartPieOtherStyle,
        ],
        [
            Self::PartPreeditColor,
            Self::PartPreeditBackground,
            Self::PartPreeditStyle,
        ],
    ];
    const OUTLINE: [Self; 4] = [
        Self::OutlineTop,
        Self::OutlineRight,
        Self::OutlineBottom,
        Self::OutlineLeft,
    ];

    const BORDER: [Self; 4] = [
        Self::BorderTop,
        Self::BorderRight,
        Self::BorderBottom,
        Self::BorderLeft,
    ];
    const PADDING: [Self; 4] = [
        Self::PaddingTop,
        Self::PaddingRight,
        Self::PaddingBottom,
        Self::PaddingLeft,
    ];
    const MARGIN: [Self; 4] = [
        Self::MarginTop,
        Self::MarginRight,
        Self::MarginBottom,
        Self::MarginLeft,
    ];

    fn is_border(self) -> bool {
        Self::BORDER.contains(&self)
    }

    fn is_part(self) -> bool {
        Self::PARTS.iter().flatten().any(|&part| part == self)
    }

    fn part_property(name: &str) -> Option<Self> {
        crate::parts::Part::ALL.iter().find_map(|&part| {
            let [color, background, style] = Self::PARTS[part as usize];
            match name.strip_prefix(part.name())? {
                "-color" => Some(color),
                "-background" => Some(background),
                "-style" => Some(style),
                _ => None,
            }
        })
    }

    fn is_link_hover(self) -> bool {
        matches!(
            self,
            Self::LinkColorHover | Self::LinkBackgroundHover | Self::LinkStyleHover
        )
    }

    fn affects_layout(self) -> bool {
        self.is_border()
            || Self::PADDING.contains(&self)
            || Self::MARGIN.contains(&self)
            || matches!(
                self,
                Self::TextAlign
                    | Self::OffsetX
                    | Self::OffsetY
                    | Self::ConstrainX
                    | Self::ConstrainY
                    | Self::ScreenOverlay
                    | Self::Visibility
                    | Self::Display
                    | Self::Layer
                    | Self::Layers
                    | Self::Position
                    | Self::Dock
                    | Self::Split
                    | Self::Width
                    | Self::Height
                    | Self::MinWidth
                    | Self::MinHeight
                    | Self::MaxWidth
                    | Self::MaxHeight
                    | Self::Expand
                    | Self::BoxSizing
                    | Self::AlignX
                    | Self::AlignY
                    | Self::ContentAlignX
                    | Self::ContentAlignY
                    | Self::Layout
                    | Self::GridColumnCount
                    | Self::GridRowCount
                    | Self::GridColumnGap
                    | Self::GridRowGap
                    | Self::GridColumns
                    | Self::GridRows
                    | Self::ColumnSpan
                    | Self::RowSpan
                    | Self::TextWrap
                    | Self::TextOverflow
                    | Self::LinePad
                    | Self::ScrollbarHorizontalSize
                    | Self::ScrollbarVerticalSize
                    | Self::ScrollbarVisibility
                    | Self::OverflowX
                    | Self::OverflowY
                    | Self::ScrollbarGutter
            )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PaintColor {
    color: Color,
    opacity: u8,
    automatic: bool,
}

impl From<Color> for PaintColor {
    fn from(color: Color) -> Self {
        Self {
            color,
            opacity: 255,
            automatic: false,
        }
    }
}

impl PaintColor {
    pub(crate) fn automatic(color: Color, opacity: u8) -> Self {
        Self {
            color,
            opacity,
            automatic: true,
        }
    }

    pub(crate) fn with_opacity(mut self, opacity: u8) -> Self {
        self.opacity = ((u16::from(self.opacity) * u16::from(opacity) + 127) / 255) as u8;
        self
    }

    pub(crate) fn transparent(self) -> bool {
        self.opacity == 0
    }

    pub(crate) fn tint(self, mut style: Style) -> Style {
        style.foreground = self.composite(style.foreground);
        style.background = self.composite(style.background);
        style
    }

    pub(crate) fn foreground(self) -> PaintStyle {
        PaintStyle {
            foreground: self,
            background: PaintColor {
                opacity: 0,
                ..Color::Default.into()
            },
            bold: false,
            attributes: crate::TextAttributes::default(),
            hide_glyphs: false,
        }
    }

    pub(crate) fn mix(color: Color, background: Color, opacity: u8) -> Color {
        Self {
            opacity,
            ..Self::from(color)
        }
        .composite(background)
    }

    fn composite(self, background: Color) -> Color {
        let color = if self.automatic {
            contrast_color(background).unwrap_or(self.color)
        } else {
            self.color
        };
        match self.opacity {
            0 => background,
            255 => color,
            opacity => {
                let Some(source) = color.rgb() else {
                    return background;
                };
                let under = background.rgb().unwrap_or([0; 3]);
                let weight = u16::from(opacity);
                let channel = |i: usize| {
                    ((weight * u16::from(source[i]) + (255 - weight) * u16::from(under[i]) + 127)
                        / 255) as u8
                };
                Color::Rgb(channel(0), channel(1), channel(2))
            }
        }
    }
}

fn contrast_color(color: Color) -> Option<Color> {
    let [red, green, blue] = color.rgb()?;
    let brightness = 299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue);
    Some(if brightness < 127_500 {
        Color::BrightWhite
    } else {
        Color::Rgb(0, 0, 0)
    })
}

#[derive(Clone, Copy)]
pub(crate) struct PaintStyle {
    foreground: PaintColor,
    background: PaintColor,
    bold: bool,
    pub(crate) attributes: crate::TextAttributes,
    hide_glyphs: bool,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct LinkStyles {
    regular: LinkStyle,
    hover: LinkStyle,
}

#[derive(Default, Clone, Copy)]
struct LinkStyle {
    foreground: Option<PaintColor>,
    background: Option<PaintColor>,
    flags: TextFlags,
}

impl LinkStyles {
    pub(crate) fn apply(self, mut style: PaintStyle, hovered: bool) -> PaintStyle {
        let hover = if hovered {
            self.hover
        } else {
            LinkStyle::default()
        };
        let foreground = hover.foreground.or(self.regular.foreground);
        let background = hover.background.or(self.regular.background);
        if let Some(mut foreground) = foreground {
            if foreground.automatic {
                foreground.color = style.foreground.color;
            }
            style.foreground = foreground;
        }
        if let Some(background) = background {
            style.background = background;
        }
        self.regular.flags.apply(&mut style);
        hover.flags.apply(&mut style);
        style
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
struct TextFlags {
    bold: Option<bool>,
    attributes: TextAttributeOverrides,
}

impl TextFlags {
    const NONE: Self = Self {
        bold: Some(false),
        attributes: {
            let mut value = TextAttributeOverrides::CLEAR;
            value.underline_color = None;
            value
        },
    };

    fn apply(self, style: &mut PaintStyle) {
        style.bold = self.bold.unwrap_or(style.bold);
        style.attributes = self.attributes.apply(style.attributes);
    }
}

impl From<Style> for PaintStyle {
    fn from(style: Style) -> Self {
        Self {
            foreground: style.foreground.into(),
            background: style.background.into(),
            bold: style.bold,
            attributes: crate::TextAttributes::default(),
            hide_glyphs: false,
        }
    }
}

impl PaintStyle {
    pub(crate) fn apply_attributes(mut self, attributes: TextAttributeOverrides) -> Self {
        self.attributes = attributes.apply(self.attributes);
        self
    }

    pub(crate) fn with_attributes(mut self, attributes: crate::TextAttributes) -> Self {
        self.attributes = attributes;
        self
    }

    pub(crate) fn on_painted_background(mut self) -> Self {
        self.background.opacity = 0;
        self
    }

    pub(crate) fn inherit_default_background(self) -> Self {
        if self.background.color == Color::Default && self.background.opacity == 255 {
            self.on_painted_background()
        } else {
            self
        }
    }

    pub(crate) fn apply(self, style: TextStyle) -> Self {
        Self {
            foreground: style
                .foreground
                .map(PaintColor::from)
                .unwrap_or(self.foreground),
            background: style
                .background
                .map(PaintColor::from)
                .unwrap_or(self.background),
            bold: style.bold.unwrap_or(self.bold),
            attributes: self.attributes,
            hide_glyphs: self.hide_glyphs,
        }
    }

    pub(crate) fn text_opacity(mut self, opacity: u8) -> Self {
        if (1..255).contains(&opacity)
            && self.foreground.color == Color::Default
            && !self.foreground.automatic
        {
            self.foreground.color = Color::BrightWhite;
        }
        self.foreground.opacity =
            ((u16::from(self.foreground.opacity) * u16::from(opacity) + 127) / 255) as u8;
        self.hide_glyphs |= opacity == 0;
        self
    }

    pub(crate) fn bold(self) -> bool {
        self.bold
    }

    pub(crate) fn hides_glyphs(self) -> bool {
        self.hide_glyphs
    }

    pub(crate) fn composite(self, under: Color) -> Style {
        let background = self.background.composite(under);
        let background = if background == Color::Default && self.foreground.opacity < 255 {
            under
        } else {
            background
        };
        let contrast_background = if self.foreground.automatic && background == Color::Default {
            under
        } else {
            background
        };
        Style::new()
            .with_foreground(self.foreground.composite(contrast_background))
            .with_background(background)
            .with_bold(self.bold)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SurfaceStyle<'a> {
    background: Option<PaintColor>,
    background_tint: Option<PaintColor>,
    tint: Option<PaintColor>,
    pub(crate) hatch: Option<Hatch<'a>>,
    pub(crate) keyline: Option<Keyline>,
    pub(crate) outline: [Option<LineEdge>; 4],
    pub(crate) border: [Option<LineEdge>; 4],
    pub(crate) border_merge: Option<BorderMerge>,
    pub(crate) padding: EdgeInsets,
    pub(crate) shadow: Option<Shadow<'a>>,
    pub(crate) border_title: CaptionStyle,
    pub(crate) border_subtitle: CaptionStyle,
    pub(crate) opacity: u8,
    pub(crate) text_opacity: u8,
}

impl Default for SurfaceStyle<'_> {
    fn default() -> Self {
        Self {
            background: None,
            background_tint: None,
            tint: None,
            hatch: None,
            keyline: None,
            outline: [None; 4],
            border: [None; 4],
            border_merge: None,
            padding: EdgeInsets::default(),
            shadow: None,
            border_title: CaptionStyle::default(),
            border_subtitle: CaptionStyle::default(),
            opacity: 255,
            text_opacity: 255,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Shadow<'a> {
    pub x: i16,
    pub y: i16,
    pub glyph: Option<&'a str>,
    pub color: PaintColor,
}

#[derive(Clone, Copy)]
pub(crate) struct Hatch<'a> {
    pub(crate) glyph: &'a str,
    pub(crate) color: PaintColor,
}

#[derive(Clone, Copy)]
pub(crate) struct Keyline {
    pub(crate) weight: KeylineWeight,
    pub(crate) color: PaintColor,
}

#[derive(Clone, Copy)]
pub(crate) struct LineEdge {
    pub(crate) kind: LineKind,
    pub(crate) color: PaintColor,
}

impl LineEdge {
    pub(crate) fn paint(
        self,
        role: EdgeColorRole,
        inner: Color,
        outer: Color,
        flip: bool,
    ) -> PaintStyle {
        use EdgeColorRole::{Current, Inner, InnerInk, Outer, OuterInk};
        if matches!(role, Current) {
            return self.color.foreground();
        }
        let border = self.color.composite(outer);
        let (mut foreground, mut background) = match role {
            Current => unreachable!("ordinary edge color handled above"),
            Inner => (border, inner),
            Outer => (border, outer),
            OuterInk => (outer, border),
            InnerInk => (inner, border),
        };
        if flip {
            std::mem::swap(&mut foreground, &mut background);
        }
        Style::new()
            .with_foreground(foreground)
            .with_background(background)
            .with_bold(false)
            .into()
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct CaptionStyle {
    pub(crate) align: TextAlign,
    foreground: Option<PaintColor>,
    background: Option<PaintColor>,
    flags: TextFlags,
}

impl CaptionStyle {
    pub(crate) fn paint(self, edge: LineEdge, mut style: PaintStyle) -> PaintStyle {
        style.bold = false;
        self.flags.apply(&mut style);
        if let Some(background) = self.background {
            style.background = background;
        }
        if let Some(mut foreground) = self.foreground {
            if foreground.automatic {
                foreground.color = edge.color.color;
            }
            style.foreground = foreground;
        }
        style
    }
}

impl SurfaceStyle<'_> {
    pub(crate) fn paints_background(self) -> bool {
        self.background.is_some() || self.background_tint.is_some()
    }

    pub(crate) fn clears_glyphs(self) -> bool {
        self.background.is_some_and(|color| color.opacity > 0)
    }

    pub(crate) fn paints_tint(self) -> bool {
        self.tint.is_some()
    }

    pub(crate) fn background(self, under: Style) -> Style {
        let mut style = under;
        if let Some(color) = self.background {
            style.background = color.composite(style.background);
        }
        if let Some(color) = self.background_tint {
            style.background = color.composite(style.background);
        }
        style
    }

    pub(crate) fn tint(self, mut under: Style) -> Style {
        if let Some(color) = self.tint {
            under.foreground = color.composite(under.foreground);
            under.background = color.composite(under.background);
        }
        under
    }
}

pub(crate) struct ScrollbarPaint {
    pub(crate) track: PaintStyle,
    pub(crate) thumb: PaintStyle,
    pub(crate) corner: PaintStyle,
    pub(crate) hover_track: Option<PaintStyle>,
    pub(crate) hover_thumb: Option<PaintStyle>,
    pub(crate) active_track: Option<PaintStyle>,
    pub(crate) active_thumb: Option<PaintStyle>,
}

#[derive(Clone, PartialEq)]
enum Value {
    Color(PaintColor),
    Token(String, u8),
    AutoColor(u8),
    Bold(bool),
    TextFlags(TextFlags),
    Pointer(&'static str),
    Align(TextAlign),
    Overflow(TextOverflow),
    Direction(crate::TextDirection),
    ScrollOverflow(ScrollbarVisibility),
    WordWrap(bool),
    /// `text-wrap: unicode`: word wrap at UAX #14 line-break opportunities.
    UnicodeWrap,
    Layer(String),
    Layers(Vec<String>),
    Absolute(bool),
    Edge(Edge),
    Layout(LayoutKind),
    GridTracks(Vec<GridTrack>),
    Shadow(i16, i16, Option<String>, Box<Value>),
    Opacity(u8),
    Cells(u16),
    Spacing(i16),
    Offset(OffsetAmount),
    Constraint(PlacementConstraint),
    ScreenOverlay(bool),
    AutoSize,
    BoxFraction(f64),
    WidthExpansion(WidthExpansion),
    ContentBox(bool),
    Alignment(AxisAlignment),
    Visible(bool),
    Stable(bool),
    Hatch(String, Box<Value>),
    Keyline(KeylineWeight, Box<Value>),
    LineEdge(LineKind, Box<Value>),
    BorderMerge(BorderMerge),
    Transitions(Vec<transition::Entry>),
    Initial,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct OffsetAmount {
    value: f64,
    unit: OffsetUnit,
}

#[derive(Clone, Copy, PartialEq)]
enum OffsetUnit {
    Cells,
    Percent,
    Width,
    Height,
    ViewportWidth,
    ViewportHeight,
}

impl OffsetAmount {
    fn parse(text: &str) -> Option<Self> {
        let split = text
            .find(|character: char| character.is_ascii_alphabetic() || character == '%')
            .unwrap_or(text.len());
        let (number, suffix) = text.split_at(split);
        let unit = match suffix {
            "" | "fr" => OffsetUnit::Cells,
            "%" => OffsetUnit::Percent,
            "w" => OffsetUnit::Width,
            "h" => OffsetUnit::Height,
            "vw" => OffsetUnit::ViewportWidth,
            "vh" => OffsetUnit::ViewportHeight,
            _ => return None,
        };
        let value: f64 = number.parse().ok()?;
        value.is_finite().then_some(Self { value, unit })
    }

    fn scaled(self, axis: u16, bounds: crate::Rect, viewport: crate::Size) -> f64 {
        let scale = match self.unit {
            OffsetUnit::Cells => 1.0,
            OffsetUnit::Percent => f64::from(axis) / 100.0,
            OffsetUnit::Width => f64::from(bounds.width) / 100.0,
            OffsetUnit::Height => f64::from(bounds.height) / 100.0,
            OffsetUnit::ViewportWidth => f64::from(viewport.columns) / 100.0,
            OffsetUnit::ViewportHeight => f64::from(viewport.rows) / 100.0,
        };
        self.value * scale
    }

    fn cells(self, axis: u16, bounds: crate::Rect, viewport: crate::Size) -> i32 {
        let limit = f64::from(u16::MAX);
        self.scaled(axis, bounds, viewport)
            .round_ties_even()
            .clamp(-limit, limit) as i32
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum GridTrack {
    Auto,
    Fraction(f64),
    Length(OffsetAmount),
}

impl GridTrack {
    fn parse(text: &str) -> Option<Self> {
        if text == "auto" {
            return Some(Self::Auto);
        }
        let length = OffsetAmount::parse(text)?;
        if !(0.0..=f64::from(u16::MAX)).contains(&length.value) {
            return None;
        }
        if text.ends_with("fr") {
            Some(Self::Fraction(length.value))
        } else {
            Some(Self::Length(length))
        }
    }

    pub(crate) fn resolve(self, axis: u16, bounds: crate::Rect, viewport: crate::Size) -> f64 {
        match self {
            Self::Length(length) => length.scaled(axis, bounds, viewport),
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GridStyle<'a> {
    pub(crate) columns: u16,
    pub(crate) rows: u16,
    pub(crate) column_gap: u16,
    pub(crate) row_gap: u16,
    pub(crate) column_tracks: &'a [GridTrack],
    pub(crate) row_tracks: &'a [GridTrack],
    /// Set for an item grid, whose column count follows its width.
    pub(crate) item: Option<crate::ItemGrid>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutKind {
    Horizontal,
    Vertical,
    Stream,
    Grid,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxisAlignment {
    #[default]
    Start,
    Center,
    End,
}

impl AxisAlignment {
    pub(crate) fn offset(self, available: u16, occupied: u16) -> u16 {
        let free = available.saturating_sub(occupied);
        match self {
            Self::Start => 0,
            Self::Center => free / 2,
            Self::End => free,
        }
    }
}

#[derive(Clone, Copy)]
enum BoxLength {
    Default,
    Auto,
    Cells(BoxCells),
    Fraction(f64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WidthExpansion {
    Greedy,
    Optimal,
}

#[derive(Clone, Copy)]
struct BoxCells {
    rounded: u16,
    exact: f64,
}

#[derive(Clone, Copy)]
enum BoxLimit {
    Cells(BoxCells),
    Fraction(FlowLimit),
}

impl BoxLimit {
    fn flow(self) -> FlowLimit {
        match self {
            Self::Cells(cells) => FlowLimit::Fixed(cells.exact),
            Self::Fraction(limit) => limit,
        }
    }

    fn rounded(self, basis: Option<u16>, fallback: u16) -> u16 {
        match self {
            Self::Cells(cells) => cells.rounded,
            Self::Fraction(limit) => basis.map_or(fallback, |basis| {
                limit.at(f64::from(basis)).round_ties_even() as u16
            }),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BoxAxis {
    length: BoxLength,
    min: BoxLimit,
    max: BoxLimit,
    basis: u16,
    pub(crate) fraction_insets: u16,
    expansion: Option<WidthExpansion>,
}

impl BoxAxis {
    pub(crate) fn greedy_width(self) -> bool {
        self.expansion == Some(WidthExpansion::Greedy)
            && self.fraction(None).is_some_and(|weight| weight > 0.0)
    }

    pub(crate) fn optimal_width(self) -> bool {
        self.expansion == Some(WidthExpansion::Optimal)
            && self.fraction(None).is_some_and(|weight| weight > 0.0)
    }

    fn constrain(self, size: u16, basis: Option<u16>) -> u16 {
        size.max(self.min.rounded(basis, 0))
            .min(self.max.rounded(basis, u16::MAX))
    }

    pub(crate) fn flow_limits(self) -> (FlowLimit, FlowLimit) {
        (self.min.flow(), self.max.flow())
    }

    pub(crate) fn flow_fixed(self, fitted: bool, intrinsic: impl FnOnce() -> u16) -> f64 {
        let size = match self.length {
            BoxLength::Cells(cells) => cells.exact,
            _ => f64::from(intrinsic()),
        };
        let independent_limit = |limit: BoxLimit, fallback| match limit {
            BoxLimit::Fraction(_) if !fitted => fallback,
            _ => limit.flow().at(f64::from(self.basis)),
        };
        size.max(independent_limit(self.min, 0.0))
            .min(independent_limit(self.max, f64::from(u16::MAX)))
    }

    /// Measure an automatic track before a fractional allocation is known.
    pub(crate) fn measure_track(self, intrinsic: impl FnOnce() -> u16) -> u16 {
        let size = match self.length {
            BoxLength::Cells(size) => size.rounded,
            _ => intrinsic(),
        };
        self.constrain(size, None)
    }

    pub(crate) fn resolve(self, default: Option<u16>, intrinsic: impl FnOnce() -> u16) -> u16 {
        let size = match self.length {
            BoxLength::Default => default.unwrap_or_else(intrinsic),
            BoxLength::Auto => intrinsic(),
            BoxLength::Cells(size) => size.rounded,
            BoxLength::Fraction(weight) => {
                let basis = default.unwrap_or_else(intrinsic);
                ((weight * f64::from(basis)).round_ties_even() as u16)
                    .saturating_add(self.fraction_insets)
            }
        };
        self.constrain(size, Some(self.basis))
    }

    pub(crate) fn fraction(self, default: Option<f64>) -> Option<f64> {
        match self.length {
            BoxLength::Fraction(weight) => Some(weight),
            BoxLength::Default => default,
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FlowEdge {
    Dock(Edge),
    Split(Edge),
}

#[derive(Default)]
pub(crate) struct PlacementStyle {
    pub visible: Option<bool>,
    pub offset: (i32, i32),
    pub constraints: [PlacementConstraint; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct ResolvedTextFlow {
    pub flow: TextFlow,
    line_pad: u16,
}

impl ResolvedTextFlow {
    fn padding(self, width: u16) -> u16 {
        self.line_pad.min(width.saturating_sub(1) / 2)
    }

    pub(crate) fn width(self, width: u16) -> u16 {
        width - 2 * self.padding(width)
    }

    pub(crate) fn inset(self, bounds: crate::Rect) -> crate::Rect {
        crate::Rect {
            x: bounds
                .x
                .saturating_add(i32::from(self.padding(bounds.width))),
            width: self.width(bounds.width),
            ..bounds
        }
    }

    pub(crate) fn intrinsic_width(self, columns: u16) -> u16 {
        columns.saturating_add(self.line_pad.saturating_mul(2))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PlacementConstraint {
    #[default]
    None,
    Inside,
    Inflect,
}

impl PlacementConstraint {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "inside" => Some(Self::Inside),
            "inflect" => Some(Self::Inflect),
            _ => None,
        }
    }
}

impl Value {
    fn token(&self) -> Option<&str> {
        match self {
            Self::Token(name, _) => Some(name),
            Self::Hatch(_, color) | Self::LineEdge(_, color) | Self::Keyline(_, color) => {
                color.token()
            }
            Self::Shadow(_, _, _, color) => color.token(),
            _ => None,
        }
    }
}

#[derive(Clone)]
struct Declaration {
    property: Property,
    value: Value,
    important: bool,
}

type Priority = (bool, (usize, usize, usize), usize, usize);
type Winners<'a> = [Option<(Priority, &'a Value)>; Property::COUNT];

fn rule_cells(values: &Winners<'_>, property: Property) -> u16 {
    match values[property as usize] {
        Some((_, Value::Cells(cells))) => *cells,
        _ => 0,
    }
}

const MAX_EXPANDED_BYTES: usize = 8 * 1024 * 1024;

impl Styles {
    pub(crate) fn replace(&mut self, text: &str) -> Result<Invalidation, StyleError> {
        let rules = parse_rules(text, self)?;
        let uses_layout_styles = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property.affects_layout());
        let invalidation = if self.uses_layout_styles || uses_layout_styles {
            Invalidation::Layout
        } else {
            Invalidation::Paint
        };
        self.hover_invalidation = rules
            .iter()
            .filter(|rule| {
                rule.selectors
                    .iter()
                    .any(|selector| selector.has_state(|state| matches!(state, State::Hover)))
            })
            .flat_map(|rule| &rule.declarations)
            .map(|declaration| {
                if declaration.property.affects_layout() {
                    Invalidation::Layout
                } else {
                    Invalidation::Paint
                }
            })
            .max();
        self.uses_borders = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property.is_border());
        self.uses_padding = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| Property::PADDING.contains(&declaration.property));
        self.uses_margins = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| Property::MARGIN.contains(&declaration.property));
        self.uses_visibility = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Visibility);
        self.uses_display = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Display);
        self.uses_sibling_positions = rules
            .iter()
            .flat_map(|rule| &rule.selectors)
            .any(|selector| selector.uses_sibling_positions(self.uses_display));
        self.uses_offsets = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| {
                matches!(declaration.property, Property::OffsetX | Property::OffsetY)
            });
        self.uses_constraints =
            rules
                .iter()
                .flat_map(|rule| &rule.declarations)
                .any(|declaration| {
                    matches!(
                        declaration.property,
                        Property::ConstrainX | Property::ConstrainY
                    )
                });
        self.uses_screen_overlays = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::ScreenOverlay);
        self.uses_layer_rules = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| matches!(declaration.property, Property::Layer | Property::Layers));
        self.uses_position = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Position);
        self.uses_flow_edges = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| matches!(declaration.property, Property::Dock | Property::Split));
        self.uses_layout_override = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Layout);
        self.uses_alignment = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| {
                matches!(
                    declaration.property,
                    Property::AlignX
                        | Property::AlignY
                        | Property::ContentAlignX
                        | Property::ContentAlignY
                )
            });
        self.uses_box_dimensions =
            rules
                .iter()
                .flat_map(|rule| &rule.declarations)
                .any(|declaration| {
                    matches!(
                        declaration.property,
                        Property::Width
                            | Property::Height
                            | Property::MinWidth
                            | Property::MinHeight
                            | Property::MaxWidth
                            | Property::MaxHeight
                            | Property::BoxSizing
                    )
                });
        self.uses_width_expansion = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Expand);
        self.uses_shadows = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Shadow);
        self.uses_overflow = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| {
                matches!(
                    declaration.property,
                    Property::OverflowX | Property::OverflowY
                )
            });
        self.uses_action_link_hover = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property.is_link_hover());
        self.uses_pointer_shapes = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Pointer);
        self.uses_direction = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property == Property::Direction);
        self.uses_text_flow = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| {
                matches!(
                    declaration.property,
                    Property::TextAlign
                        | Property::TextWrap
                        | Property::TextOverflow
                        | Property::LinePad
                )
            });
        self.uses_action_links = self.uses_action_link_hover
            || rules
                .iter()
                .flat_map(|rule| &rule.declarations)
                .any(|declaration| {
                    matches!(
                        declaration.property,
                        Property::LinkColor | Property::LinkBackground | Property::LinkStyle
                    )
                });
        self.uses_parts = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .any(|declaration| declaration.property.is_part());
        self.inherited_text_rules = rules
            .iter()
            .enumerate()
            .filter_map(|(index, rule)| {
                rule.declarations
                    .iter()
                    .any(|declaration| {
                        matches!(
                            declaration.property,
                            Property::TextFlags | Property::UnderlineColor
                        )
                    })
                    .then_some(index)
            })
            .collect();
        self.uses_surfaces = self.uses_borders
            || self.uses_shadows
            || self.uses_padding
            || rules
                .iter()
                .flat_map(|rule| &rule.declarations)
                .any(|declaration| {
                    matches!(
                        declaration.property,
                        Property::Background
                            | Property::BackgroundTint
                            | Property::Tint
                            | Property::Opacity
                            | Property::TextOpacity
                            | Property::Hatch
                            | Property::Keyline
                            | Property::OutlineTop
                            | Property::OutlineRight
                            | Property::OutlineBottom
                            | Property::OutlineLeft
                    )
                });
        let mut transition_properties: Vec<Property> = rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .filter_map(|declaration| match &declaration.value {
                Value::Transitions(entries) => Some(entries),
                _ => None,
            })
            .flatten()
            .map(|entry| entry.property)
            .collect();
        transition_properties.sort_unstable();
        transition_properties.dedup();
        self.transition_properties = transition_properties;
        self.uses_layout_styles = uses_layout_styles;
        self.rules = rules;
        Ok(invalidation)
    }

    pub(crate) fn state_invalidation(&self) -> Invalidation {
        if self.uses_layout_styles {
            Invalidation::Layout
        } else {
            Invalidation::Paint
        }
    }

    pub(crate) fn hover_invalidation(&self) -> Option<Invalidation> {
        self.hover_invalidation
    }

    pub(crate) fn action_link_styles(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<LinkStyles> {
        if !self.uses_action_links {
            return None;
        }
        let winners = self.winners(path, context);
        let color = |property: Property| {
            winners[property as usize]
                .filter(|(_, value)| !matches!(value, Value::Initial))
                .map(|(_, value)| self.color(value, Color::Default.into()))
        };
        let style = |foreground, background, style: Property| LinkStyle {
            foreground: color(foreground),
            background: color(background),
            flags: flags_from(winners[style as usize].map(|(_, value)| value)),
        };
        Some(LinkStyles {
            regular: style(
                Property::LinkColor,
                Property::LinkBackground,
                Property::LinkStyle,
            ),
            hover: style(
                Property::LinkColorHover,
                Property::LinkBackgroundHover,
                Property::LinkStyleHover,
            ),
        })
    }

    /// Resolve every declared widget part for a node in its current state.
    pub(crate) fn widget_parts(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<crate::parts::WidgetParts> {
        if !self.uses_parts {
            return None;
        }
        let winners = self.winners(path, context);
        let value = |property: Property| {
            winners[property as usize]
                .map(|(_, value)| value)
                .filter(|value| !matches!(value, Value::Initial))
        };
        let color =
            |property| value(property).map(|value| self.color(value, Color::Default.into()).color);
        let parts = Property::PARTS.map(|[foreground, background, style]| {
            let flags = value(style).map(|value| flags_from(Some(value)));
            let (foreground, background) = (color(foreground), color(background));
            (foreground.is_some() || background.is_some() || flags.is_some()).then(|| {
                let flags = flags.unwrap_or_default();
                crate::parts::PartStyle {
                    style: {
                        let mut value = crate::TextStyle::new();
                        value.foreground = foreground;
                        value.background = background;
                        value.bold = flags.bold;
                        value
                    },
                    attributes: flags.attributes,
                }
            })
        });
        let parts = crate::parts::WidgetParts::new(parts);
        (parts != crate::parts::WidgetParts::default()).then_some(parts)
    }

    /// The cell style patch the stylesheet declares for the last node of
    /// `path`, with only declared fields set. Custom widget parts resolve
    /// through it with a virtual child node.
    pub(crate) fn declared_patch(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> crate::immediate::CellStyle {
        let winners = self.winners(path, context);
        let value = |property: Property| {
            winners[property as usize]
                .map(|(_, value)| value)
                .filter(|value| !matches!(value, Value::Initial))
        };
        let color =
            |property| value(property).map(|value| self.color(value, Color::Default.into()).color);
        let flags = value(Property::TextFlags).map(|value| flags_from(Some(value)));
        let legacy_bold = value(Property::Bold).and_then(|value| match value {
            Value::Bold(bold) => Some(*bold),
            _ => None,
        });
        crate::immediate::CellStyle {
            foreground: color(Property::Foreground),
            background: color(Property::Background),
            bold: flags.and_then(|flags| flags.bold).or(legacy_bold),
            attributes: flags.map(|flags| flags.attributes).unwrap_or_default(),
        }
    }

    pub(crate) fn sibling_positions(
        &self,
        root: &Node,
        context: SelectorContext<'_>,
    ) -> Option<SiblingPositions> {
        self.uses_sibling_positions
            .then(|| self.build_sibling_positions(root, context))
    }

    fn build_sibling_positions(
        &self,
        root: &Node,
        context: SelectorContext<'_>,
    ) -> SiblingPositions {
        let baseline = SiblingPositions::new(root, |_| true);
        let mut positions = if self.uses_display {
            let mut displayed = SiblingPositions::new(root, |path| {
                self.displayed(
                    path,
                    SelectorContext {
                        siblings: Some(&baseline),
                        ..context
                    },
                )
            });
            displayed.before_display = Some(Box::new(baseline));
            displayed
        } else {
            baseline
        };
        if self.uses_visibility {
            let context = SelectorContext {
                siblings: Some(&positions),
                ..context
            };
            let visibility = |path: &[&Node]| self.visibility(path, context);
            let root_visible = visibility(&[root]).unwrap_or(true);
            let mut odd_keys = HashSet::from([root.key]);
            positions.record_visible_odd(
                root,
                root_visible,
                &mut vec![root],
                &visibility,
                &mut odd_keys,
            );
            positions.visible_odd = Some(odd_keys);
        }
        positions
    }

    pub(crate) fn displayed(&self, path: &[&Node], context: SelectorContext<'_>) -> bool {
        if !self.uses_display {
            return true;
        }
        // Resolve display against the mounted sibling order before excluding boxes.
        let siblings = context
            .siblings
            .map(|positions| positions.before_display.as_deref().unwrap_or(positions));
        let context = SelectorContext {
            siblings,
            visible_parity: false,
            ..context
        };
        !matches!(
            self.winners(path, context)[Property::Display as usize],
            Some((_, Value::Visible(false)))
        )
    }

    pub(crate) fn filters_presentation(&self) -> bool {
        self.uses_display || self.uses_visibility
    }

    pub(crate) fn absolute(&self, path: &[&Node], context: SelectorContext<'_>) -> bool {
        self.uses_position
            && matches!(
                self.winners(path, context)[Property::Position as usize],
                Some((_, Value::Absolute(true)))
            )
    }

    pub(crate) fn screen_overlay(&self, path: &[&Node], context: SelectorContext<'_>) -> bool {
        self.uses_screen_overlays
            && matches!(
                self.winners(path, context)[Property::ScreenOverlay as usize],
                Some((_, Value::ScreenOverlay(true)))
            )
    }

    pub(crate) fn flow_edge(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<FlowEdge> {
        if !self.uses_flow_edges {
            return None;
        }
        let values = self.winners(path, context);
        if matches!(
            values[Property::Position as usize],
            Some((_, Value::Absolute(true)))
        ) {
            return None;
        }
        if let Some((_, Value::Edge(edge))) = values[Property::Split as usize] {
            Some(FlowEdge::Split(*edge))
        } else if let Some((_, Value::Edge(edge))) = values[Property::Dock as usize] {
            Some(FlowEdge::Dock(*edge))
        } else {
            None
        }
    }

    pub(crate) fn box_dimensions(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        parent: crate::Rect,
        viewport: crate::Size,
    ) -> [BoxAxis; 2] {
        let values = self.winners(path, context);
        let insets = Self::resolved_content_insets(&values);
        let content_box = matches!(
            values[Property::BoxSizing as usize],
            Some((_, Value::ContentBox(true)))
        );
        [
            (
                Property::Width,
                Property::MinWidth,
                Property::MaxWidth,
                parent.width,
                insets.left + insets.right,
            ),
            (
                Property::Height,
                Property::MinHeight,
                Property::MaxHeight,
                parent.height,
                insets.vertical(),
            ),
        ]
        .map(|(property, min, max, axis, insets)| {
            let insets = crate::decoration::extent(insets);
            let resolve = |length: OffsetAmount| {
                let cells = length.cells(axis, parent, viewport) as u16;
                let limit = f64::from(u16::MAX);
                let exact = length.scaled(axis, parent, viewport).clamp(0.0, limit);
                let exact_insets = f64::from(insets);
                let (rounded, exact) = if content_box {
                    (
                        cells.saturating_add(insets),
                        (exact + exact_insets).min(limit),
                    )
                } else {
                    (cells.max(insets), exact.max(exact_insets))
                };
                BoxCells { rounded, exact }
            };
            let limit = |property: Property, fallback: u16| match values[property as usize] {
                Some((_, Value::Offset(length))) => BoxLimit::Cells(resolve(*length)),
                Some((_, Value::BoxFraction(weight))) => BoxLimit::Fraction(FlowLimit::Fraction {
                    weight: *weight,
                    insets,
                    content_box,
                }),
                _ => BoxLimit::Cells(BoxCells {
                    rounded: fallback,
                    exact: f64::from(fallback),
                }),
            };
            BoxAxis {
                length: match values[property as usize] {
                    Some((_, Value::Offset(length))) => BoxLength::Cells(resolve(*length)),
                    Some((_, Value::AutoSize)) => BoxLength::Auto,
                    Some((_, Value::BoxFraction(weight))) => BoxLength::Fraction(*weight),
                    _ => BoxLength::Default,
                },
                min: limit(min, 0),
                max: limit(max, u16::MAX),
                basis: axis,
                fraction_insets: if content_box { insets } else { 0 },
                expansion: match (property, values[Property::Expand as usize]) {
                    (Property::Width, Some((_, Value::WidthExpansion(expansion)))) => {
                        Some(*expansion)
                    }
                    _ => None,
                },
            }
        })
    }

    pub(crate) fn stream_height_limits(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> (u16, u16) {
        if !self.uses_box_dimensions {
            return (0, u16::MAX);
        }
        let values = self.winners(path, context);
        let insets = crate::decoration::extent(Self::resolved_content_insets(&values).vertical());
        let content_box = matches!(
            values[Property::BoxSizing as usize],
            Some((_, Value::ContentBox(true)))
        );
        let limit = |property: Property, fallback| match values[property as usize] {
            Some((_, Value::Offset(length))) if matches!(length.unit, OffsetUnit::Cells) => {
                let cells = length.value.round_ties_even() as u16;
                if content_box {
                    cells.saturating_add(insets)
                } else {
                    cells.max(insets)
                }
            }
            _ => fallback,
        };
        (
            limit(Property::MinHeight, 0),
            limit(Property::MaxHeight, u16::MAX),
        )
    }

    pub(crate) fn alignment(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        content: bool,
    ) -> [AxisAlignment; 2] {
        if !self.uses_alignment {
            return [AxisAlignment::Start; 2];
        }
        let values = self.winners(path, context);
        let axes = if content {
            [Property::ContentAlignX, Property::ContentAlignY]
        } else {
            [Property::AlignX, Property::AlignY]
        };
        axes.map(|axis| match values[axis as usize] {
            Some((_, Value::Alignment(value))) => *value,
            _ => AxisAlignment::Start,
        })
    }

    pub(crate) fn grid(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<GridStyle<'_>> {
        if !self.uses_layout_override {
            return None;
        }
        let values = self.winners(path, context);
        if !matches!(
            values[Property::Layout as usize],
            Some((_, Value::Layout(LayoutKind::Grid)))
        ) {
            return None;
        }
        let tracks = |property: Property| match values[property as usize] {
            Some((_, Value::GridTracks(tracks))) => tracks.as_slice(),
            _ => &[],
        };
        Some(GridStyle {
            columns: rule_cells(&values, Property::GridColumnCount).max(1),
            rows: rule_cells(&values, Property::GridRowCount),
            column_gap: rule_cells(&values, Property::GridColumnGap),
            row_gap: rule_cells(&values, Property::GridRowGap),
            column_tracks: tracks(Property::GridColumns),
            row_tracks: tracks(Property::GridRows),
            item: None,
        })
    }

    /// The grid of an item grid `width` cells wide with `children` placed
    /// children. The stylesheet supplies gutters and tracks, and the layout
    /// property is ignored.
    pub(crate) fn item_grid(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        item: crate::ItemGrid,
        width: u16,
        children: usize,
    ) -> GridStyle<'_> {
        let values = self.winners(path, context);
        let tracks = |property: Property| match values[property as usize] {
            Some((_, Value::GridTracks(tracks))) => tracks.as_slice(),
            _ => &[],
        };
        let column_gap = rule_cells(&values, Property::GridColumnGap);
        GridStyle {
            columns: item.columns(width, column_gap, children),
            rows: 0,
            column_gap,
            row_gap: rule_cells(&values, Property::GridRowGap),
            column_tracks: tracks(Property::GridColumns),
            row_tracks: tracks(Property::GridRows),
            item: Some(item),
        }
    }

    pub(crate) fn layout(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<LayoutKind> {
        if !self.uses_layout_override {
            return None;
        }
        match self.winners(path, context)[Property::Layout as usize] {
            Some((_, Value::Layout(layout))) => Some(*layout),
            _ => None,
        }
    }

    pub(crate) fn grid_span(&self, path: &[&Node], context: SelectorContext<'_>) -> [u16; 2] {
        let values = self.winners(path, context);
        [
            rule_cells(&values, Property::ColumnSpan).max(1),
            rule_cells(&values, Property::RowSpan).max(1),
        ]
    }

    pub(crate) fn layer_order(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<&[String]> {
        if !self.uses_layer_rules {
            return None;
        }
        match self.winners(path, context)[Property::Layers as usize] {
            Some((_, Value::Layers(layers))) => Some(layers),
            _ => None,
        }
    }

    pub(crate) fn layer_index(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        order: &[String],
    ) -> usize {
        let name = match self.winners(path, context)[Property::Layer as usize] {
            Some((_, Value::Layer(layer))) => layer,
            _ => "default",
        };
        order
            .iter()
            .rposition(|candidate| candidate == name)
            .unwrap_or(0)
    }

    pub(crate) fn text_flow(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        align: TextAlign,
        overflow: TextOverflow,
        default_wrap: bool,
    ) -> Option<ResolvedTextFlow> {
        if !self.uses_text_flow {
            return None;
        }
        let winners = self.winners(path, context);
        let text_align = winners[Property::TextAlign as usize];
        let text_wrap = winners[Property::TextWrap as usize];
        let text_overflow = winners[Property::TextOverflow as usize];
        let line_pad = match winners[Property::LinePad as usize] {
            Some((_, Value::Cells(cells)))
                if !matches!(text_wrap, Some((_, Value::WordWrap(false)))) =>
            {
                *cells
            }
            _ => 0,
        };
        if line_pad == 0 && text_align.is_none() && text_wrap.is_none() && text_overflow.is_none() {
            return None;
        }
        let align = match text_align {
            Some((_, Value::Align(align))) => *align,
            _ => align,
        };
        Some(ResolvedTextFlow {
            line_pad,
            flow: TextFlow::new()
                .with_align(align)
                .with_overflow(match text_overflow {
                    Some((_, Value::Overflow(overflow))) => *overflow,
                    _ if line_pad > 0
                        || matches!(
                            text_wrap,
                            Some((_, Value::WordWrap(true) | Value::UnicodeWrap))
                        ) =>
                    {
                        TextOverflow::Wrap
                    }
                    _ => overflow,
                })
                .with_word_wrap(match text_wrap {
                    Some((_, Value::WordWrap(wrap))) => *wrap,
                    Some((_, Value::UnicodeWrap)) => true,
                    _ if line_pad > 0 => true,
                    None => {
                        (default_wrap || align == TextAlign::Justify)
                            && overflow == TextOverflow::Wrap
                    }
                    Some(_) => false,
                })
                .with_line_breaks(if matches!(text_wrap, Some((_, Value::UnicodeWrap))) {
                    crate::text::LineBreaks::Unicode
                } else {
                    crate::text::LineBreaks::Spaces
                }),
        })
    }

    /// The paragraph direction of the last node in `path`: the `direction`
    /// declared on it or, as in CSS, inherited from its nearest ancestor.
    pub(crate) fn direction(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Option<crate::TextDirection> {
        if !self.uses_direction {
            return None;
        }
        (1..=path.len()).rev().find_map(|end| {
            match self.winners(&path[..end], context)[Property::Direction as usize] {
                Some((_, Value::Direction(direction))) => Some(*direction),
                _ => None,
            }
        })
    }

    pub(crate) fn editor_wrap(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        default: bool,
    ) -> bool {
        if self.uses_text_flow {
            match self.winners(path, context)[Property::TextWrap as usize] {
                Some((_, Value::WordWrap(value))) => return *value,
                // Editors soft-wrap after spaces; `unicode` turns soft wrap on.
                Some((_, Value::UnicodeWrap)) => return true,
                _ => {}
            }
        }
        default
    }

    pub(crate) fn pointer_shape(
        &self,
        mut path: &[&Node],
        context: SelectorContext<'_>,
        default: impl Fn(&Node) -> Option<&'static str>,
    ) -> Option<&'static str> {
        let siblings = if self.uses_pointer_shapes {
            path.first()
                .and_then(|root| self.sibling_positions(root, context))
        } else {
            None
        };
        let context = SelectorContext {
            siblings: siblings.as_ref(),
            ..context
        };
        while let Some((&node, ancestors)) = path.split_last() {
            let declaration = self
                .uses_pointer_shapes
                .then(|| self.winners(path, context)[Property::Pointer as usize])
                .flatten();
            let shape = match declaration {
                Some((_, Value::Pointer(shape))) if *shape != "default" => Some(*shape),
                Some(_) => None,
                None => default(node),
            };
            if shape.is_some() {
                return shape;
            }
            path = ancestors;
        }
        None
    }

    fn winners(&self, path: &[&Node], context: SelectorContext<'_>) -> Winners<'_> {
        let mut winners = self.winners_for(path, context, self.rules.iter().enumerate());
        self.overlay_motion(path, context, &mut winners);
        winners
    }

    /// Overlay the sampled stylesheet transitions of the last node in `path`
    /// on its raw cascade.
    fn overlay_motion<'a>(
        &'a self,
        path: &[&Node],
        context: SelectorContext<'_>,
        winners: &mut Winners<'a>,
    ) {
        if context.motion
            && self.motion.has_samples()
            && let Some(node) = path.last()
        {
            for &property in &self.transition_properties {
                if let Some((priority, value)) = self.motion.sample(node.key, property) {
                    winners[property as usize] = value.as_ref().map(|value| (*priority, value));
                }
            }
        }
    }

    pub(crate) fn has_transition_state(&self) -> bool {
        !self.transition_properties.is_empty() || !self.motion.is_empty()
    }

    /// Compare the winning values of every mounted node with the previous
    /// pass, start or retarget stylesheet transitions and resample them.
    /// Returns whether any sampled value changed.
    pub(crate) fn sync_transitions(
        &mut self,
        root: Option<&Node>,
        context: SelectorContext<'_>,
        now: std::time::Duration,
        reduced: bool,
    ) -> bool {
        let Some(root) = root.filter(|_| !self.transition_properties.is_empty()) else {
            return self.motion.clear();
        };
        let siblings = self.sibling_positions(root, context);
        let context = SelectorContext {
            siblings: siblings.as_ref(),
            ..context
        };
        let mut observed = Vec::new();
        self.observe_transitions(root, context, &mut Vec::new(), &mut observed);
        self.motion.sync(observed, now, reduced)
    }

    fn observe_transitions<'node>(
        &self,
        node: &'node Node,
        context: SelectorContext<'_>,
        path: &mut Vec<&'node Node>,
        observed: &mut Vec<transition::Observed>,
    ) {
        path.push(node);
        let winners = self.winners_for(path, context, self.rules.iter().enumerate());
        let entries = match winners[Property::Transition as usize] {
            Some((_, Value::Transitions(entries))) => entries.clone(),
            _ => Vec::new(),
        };
        let unset: Priority = (false, (0, 0, 0), 0, 0);
        let targets = self
            .transition_properties
            .iter()
            .map(|&property| match winners[property as usize] {
                Some((priority, Value::Initial)) => (property, None, priority),
                Some((priority, value @ Value::Token(..))) => (
                    property,
                    Some(Value::Color(self.color(value, Color::Default.into()))),
                    priority,
                ),
                Some((priority, value)) => (property, Some(value.clone()), priority),
                None => (property, None, unset),
            })
            .collect();
        observed.push(transition::Observed {
            key: node.key,
            generation: context
                .components
                .get(node.key)
                .map_or(0, |component| component.id.generation),
            entries,
            targets,
        });
        node.visit_children(|child| self.observe_transitions(child, context, path, observed));
        path.pop();
    }

    pub(crate) fn stream_layout_signature(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        output: &mut Vec<(usize, usize)>,
    ) {
        let winners = self.winners(path, context);
        output.push((usize::MAX, usize::from(self.displayed(path, context))));
        output.extend(self.rules.iter().enumerate().flat_map(|(rule, value)| {
            value
                .declarations
                .iter()
                .enumerate()
                .filter_map(move |(index, declaration)| {
                    let current = winners[declaration.property as usize]?;
                    (declaration.property.affects_layout()
                        && current.0.2 == rule
                        && current.0.3 == index)
                        .then_some((rule, index))
                })
        }));
    }

    /// The rules whose selectors match the last node of `path`, in
    /// stylesheet order, each with its most specific matching selector.
    pub(crate) fn matched_rules(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> Vec<MatchedRule<'_>> {
        self.rules
            .iter()
            .enumerate()
            .filter_map(|(index, rule)| {
                let selector = rule
                    .selectors
                    .iter()
                    .filter(|selector| selector.matches(path, context))
                    .max_by_key(|selector| selector.specificity)?;
                Some(MatchedRule {
                    index,
                    selector: &selector.text,
                    specificity: selector.specificity,
                    declarations: &rule.authored,
                })
            })
            .collect()
    }

    fn winners_for<'a>(
        &'a self,
        path: &[&Node],
        context: SelectorContext<'_>,
        rules: impl Iterator<Item = (usize, &'a Rule)>,
    ) -> Winners<'a> {
        self.winners_matching(rules, |selector| selector.matches(path, context))
    }

    fn winners_matching<'a>(
        &'a self,
        rules: impl Iterator<Item = (usize, &'a Rule)>,
        matches: impl Fn(&Selector) -> bool,
    ) -> Winners<'a> {
        let mut winners = [None; Property::COUNT];
        for (rule_order, rule) in rules {
            let Some(specificity) = rule
                .selectors
                .iter()
                .filter(|selector| matches(selector))
                .map(|selector| selector.specificity)
                .max()
            else {
                continue;
            };
            for (order, declaration) in rule.declarations.iter().enumerate() {
                if declaration
                    .value
                    .token()
                    .is_some_and(|token| self.token(token).is_none())
                {
                    continue;
                }
                let candidate = (declaration.important, specificity, rule_order, order);
                let target = &mut winners[declaration.property as usize];
                if target
                    .as_ref()
                    .is_none_or(|(priority, _)| *priority <= candidate)
                {
                    *target = Some((candidate, &declaration.value));
                }
            }
        }
        winners
    }

    fn apply_inherited_text(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        style: &mut PaintStyle,
    ) {
        if self.inherited_text_rules.is_empty() {
            return;
        }
        for depth in 1..path.len() {
            let rules = self
                .inherited_text_rules
                .iter()
                .map(|&index| (index, &self.rules[index]));
            let mut winners = self.winners_for(&path[..depth], context, rules);
            // Ancestors pass their moving text values down as well.
            self.overlay_motion(&path[..depth], context, &mut winners);
            let flags = flags_from(winners[Property::TextFlags as usize].map(|(_, value)| value));
            flags.apply(style);
            self.apply_underline_color(style, &winners);
        }
    }

    fn apply_underline_color(&self, style: &mut PaintStyle, winners: &Winners<'_>) {
        if let Some((_, value)) = winners[Property::UnderlineColor as usize] {
            style.attributes.underline_color = self
                .color(value, Color::Default.into())
                .composite(Color::Default);
        }
    }

    pub(crate) fn resolve(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        default: Style,
    ) -> PaintStyle {
        let inline = path.last().and_then(|node| node.style);
        let winners = self.winners(path, context);
        let mut style = PaintStyle::from(inline.unwrap_or(default));
        self.apply_inherited_text(path, context, &mut style);
        if let Some(inline) = inline {
            style.bold = inline.bold;
        }
        let flags_winner = winners[Property::TextFlags as usize];
        let flags = flags_from(flags_winner.map(|(_, value)| value));
        TextFlags {
            bold: None,
            ..flags
        }
        .apply(&mut style);
        let text_bold = flags_winner
            .zip(flags.bold)
            .map(|((priority, _), bold)| (priority, bold));
        let legacy_bold = winners[Property::Bold as usize].map(|(priority, value)| {
            (
                priority,
                match value {
                    Value::Bold(bold) => *bold,
                    _ => default.bold,
                },
            )
        });
        if let Some((priority, bold)) = text_bold
            .into_iter()
            .chain(legacy_bold)
            .max_by_key(|(priority, _)| *priority)
            && (inline.is_none() || priority.0)
        {
            style.bold = bold;
        }
        self.apply_underline_color(&mut style, &winners);
        for property in [Property::Background, Property::Foreground] {
            let Some((priority, value)) = winners[property as usize] else {
                continue;
            };
            if inline.is_some() && !priority.0 {
                continue;
            }
            match property {
                Property::Foreground => {
                    style.foreground = self.color(value, default.foreground.into())
                }
                Property::Background => {
                    style.background = self.color(value, default.background.into())
                }
                _ => unreachable!("resolve only visits cell style properties"),
            }
        }
        style
    }

    pub(crate) fn raised_opacity(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        mut opacity: u8,
    ) -> u8 {
        for end in (1..path.len()).rev() {
            if opacity == 0 {
                break;
            }
            if let Some((_, Value::Opacity(ancestor))) =
                self.winners(&path[..end], context)[Property::Opacity as usize]
            {
                opacity = ((u16::from(opacity) * u16::from(*ancestor) + 127) / 255) as u8;
            }
        }
        opacity
    }

    /// Resolve the automatic tooltip surface. Only rules whose selector is a lone `Tooltip`
    /// type, optionally with `:dark`, `:light` or `:inline`, apply to it.
    pub(crate) fn tooltip_style(
        &self,
        context: SelectorContext<'_>,
        theme: crate::Theme,
    ) -> PaintStyle {
        let default = match (self.token("foreground"), self.token("panel")) {
            (Some(foreground), Some(panel)) => Style::new()
                .with_foreground(foreground.color)
                .with_background(panel.color)
                .with_bold(false),
            _ => Style::new()
                .with_foreground(Color::Indexed(0))
                .with_background(Color::BrightWhite)
                .with_bold(theme.text.bold),
        };
        let winners = self.winners_matching(self.rules.iter().enumerate(), |selector| {
            selector.rest.is_empty() && selector.first.matches_surface("tooltip", context)
        });
        let mut style = PaintStyle::from(default);
        flags_from(winners[Property::TextFlags as usize].map(|(_, value)| value)).apply(&mut style);
        if let Some((_, Value::Bold(bold))) = winners[Property::Bold as usize] {
            style.bold = *bold;
        }
        self.apply_underline_color(&mut style, &winners);
        if let Some((_, value)) = winners[Property::Foreground as usize] {
            style.foreground = self.color(value, default.foreground.into());
        }
        if let Some((_, value)) = winners[Property::Background as usize] {
            style.background = self.color(value, default.background.into());
        }
        style
    }

    pub(crate) fn surface(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        tint_base: Color,
    ) -> SurfaceStyle<'_> {
        if !self.uses_surfaces {
            return SurfaceStyle::default();
        }
        let inline = path.last().is_some_and(|node| node.style.is_some());
        let winners = self.winners(path, context);
        let color = |property: Property| {
            winners[property as usize]
                .filter(|(priority, value)| {
                    !matches!(value, Value::Initial)
                        && (property != Property::Background || !inline || priority.0)
                })
                .map(|(_, value)| self.color(value, Color::Default.into()))
        };
        let background_tint = color(Property::BackgroundTint).filter(|color| color.opacity > 0);
        let background = color(Property::Background).or_else(|| {
            (background_tint.is_some() && tint_base != Color::Default).then(|| tint_base.into())
        });
        let hatch = match winners[Property::Hatch as usize].map(|(_, value)| value) {
            Some(Value::Hatch(glyph, value)) => {
                let color = self.color(value, Color::Default.into());
                (color.opacity > 0).then_some(Hatch { glyph, color })
            }
            _ => None,
        };
        let keyline = match winners[Property::Keyline as usize].map(|(_, value)| value) {
            Some(Value::Keyline(weight, value)) => {
                let color = self.color(value, Color::Default.into());
                (color.opacity > 0).then_some(Keyline {
                    weight: *weight,
                    color,
                })
            }
            _ => None,
        };
        let border = self.line_edges(&winners, Property::BORDER);
        let mut outline = self.line_edges(&winners, Property::OUTLINE);
        for (outline, border) in outline.iter_mut().zip(border) {
            if border.is_some() {
                *outline = None;
            }
        }
        let caption =
            |alignment: Property, foreground, background, style: Property, default_align| {
                CaptionStyle {
                    align: match winners[alignment as usize].map(|(_, value)| value) {
                        Some(Value::Align(align)) => *align,
                        _ => default_align,
                    },
                    foreground: color(foreground),
                    background: color(background),
                    flags: flags_from(winners[style as usize].map(|(_, value)| value)),
                }
            };
        let opacity = |property: Property| match winners[property as usize].map(|(_, value)| value)
        {
            Some(Value::Opacity(opacity)) => *opacity,
            _ => 255,
        };
        SurfaceStyle {
            background,
            background_tint,
            tint: color(Property::Tint).filter(|color| color.opacity > 0),
            hatch,
            keyline,
            outline,
            border,
            border_merge: match winners[Property::BorderMerge as usize] {
                Some((_, Value::BorderMerge(mode))) => Some(*mode),
                _ => None,
            },
            padding: Self::spacing(&winners, Property::PADDING),
            shadow: match winners[Property::Shadow as usize] {
                Some((_, Value::Shadow(x, y, glyph, color))) => Some(Shadow {
                    x: *x,
                    y: *y,
                    glyph: glyph.as_deref(),
                    color: self.color(color, Color::Default.into()),
                }),
                _ => None,
            },
            border_title: caption(
                Property::BorderTitleAlign,
                Property::BorderTitleColor,
                Property::BorderTitleBackground,
                Property::BorderTitleStyle,
                TextAlign::Start,
            ),
            border_subtitle: caption(
                Property::BorderSubtitleAlign,
                Property::BorderSubtitleColor,
                Property::BorderSubtitleBackground,
                Property::BorderSubtitleStyle,
                TextAlign::End,
            ),
            opacity: opacity(Property::Opacity),
            text_opacity: opacity(Property::TextOpacity),
        }
    }

    pub(crate) fn content_insets(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
    ) -> EdgeInsets {
        if !self.uses_borders && !self.uses_padding {
            return EdgeInsets::default();
        }
        Self::resolved_content_insets(&self.winners(path, context))
    }

    fn resolved_content_insets(winners: &Winners<'_>) -> EdgeInsets {
        EdgeInsets::from_edges(
            Property::BORDER.map(|property| {
                matches!(winners[property as usize], Some((_, Value::LineEdge(..))))
            }),
        )
        .combined(Self::spacing(winners, Property::PADDING))
    }

    pub(crate) fn margins_enabled(&self) -> bool {
        self.uses_margins || self.rule_margins
    }

    /// The resolved margin. A rule supplies orientation defaults for each
    /// side that no matching declaration sets.
    pub(crate) fn margin(&self, path: &[&Node], context: SelectorContext<'_>) -> EdgeInsets {
        let defaults = match path.last().map(|node| &node.kind) {
            Some(crate::view::Kind::Chrome(crate::Chrome::Rule(rule))) => rule.default_margin(),
            _ => [0; 4],
        };
        if !self.uses_margins {
            return EdgeInsets::new(defaults);
        }
        let winners = self.winners(path, context);
        let mut sides = defaults;
        for (side, property) in sides.iter_mut().zip(Property::MARGIN) {
            match winners[property as usize] {
                Some((_, Value::Spacing(cells))) => *side = i32::from(*cells),
                Some(_) => *side = 0,
                None => {}
            }
        }
        EdgeInsets::new(sides)
    }

    pub(crate) fn placement(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        bounds: crate::Rect,
        viewport: crate::Size,
    ) -> PlacementStyle {
        let visible = self.visibility(path, context);
        if !self.uses_offsets && !self.uses_constraints {
            return PlacementStyle {
                visible,
                ..PlacementStyle::default()
            };
        }
        let winners = self.winners(path, context);
        let offset = |property: Property, axis| match winners[property as usize] {
            Some((_, Value::Offset(amount))) => amount.cells(axis, bounds, viewport),
            _ => 0,
        };
        PlacementStyle {
            visible,
            offset: (
                offset(Property::OffsetX, bounds.width),
                offset(Property::OffsetY, bounds.height),
            ),
            constraints: [Property::ConstrainX, Property::ConstrainY].map(|property| match winners
                [property as usize]
            {
                Some((_, Value::Constraint(constraint))) => *constraint,
                _ => PlacementConstraint::None,
            }),
        }
    }

    pub(crate) fn path_visible(&self, path: &[&Node], context: SelectorContext<'_>) -> bool {
        let siblings = path
            .first()
            .and_then(|root| self.sibling_positions(root, context));
        let context = SelectorContext {
            siblings: siblings.as_ref(),
            ..context
        };
        (1..=path.len()).all(|length| self.displayed(&path[..length], context))
            && (1..=path.len())
                .rev()
                .find_map(|length| self.visibility(&path[..length], context))
                .unwrap_or(true)
    }

    fn visibility(&self, path: &[&Node], context: SelectorContext<'_>) -> Option<bool> {
        if !self.uses_visibility {
            return None;
        }
        // Resolve visibility before applying the visibility-adjusted parity.
        let context = SelectorContext {
            visible_parity: false,
            ..context
        };
        match self.winners(path, context)[Property::Visibility as usize] {
            Some((_, Value::Visible(value))) => Some(*value),
            _ => None,
        }
    }

    fn spacing(winners: &Winners<'_>, properties: [Property; 4]) -> EdgeInsets {
        EdgeInsets::new(properties.map(|property| match winners[property as usize] {
            Some((_, Value::Spacing(cells))) => i32::from(*cells),
            _ => 0,
        }))
    }

    fn line_edges(
        &self,
        winners: &Winners<'_>,
        properties: [Property; 4],
    ) -> [Option<LineEdge>; 4] {
        properties.map(|property| {
            let (_, value) = winners[property as usize]?;
            let Value::LineEdge(kind, value) = value else {
                return None;
            };
            Some(LineEdge {
                kind: *kind,
                color: self.color(value, Color::Default.into()),
            })
        })
    }

    pub(crate) fn resolve_scrollbars(
        &self,
        path: &[&Node],
        context: SelectorContext<'_>,
        mut bars: Scrollbars,
    ) -> (ScrollSettings, ScrollbarPaint) {
        let winners = self.winners(path, context);
        let value = |property: Property| winners[property as usize].map(|(_, value)| value);
        if let Some(Value::Cells(size)) = value(Property::ScrollbarHorizontalSize) {
            bars.horizontal.thickness = *size;
        }
        if let Some(Value::Cells(size)) = value(Property::ScrollbarVerticalSize) {
            bars.vertical.thickness = *size;
        }
        let mut configured = [false; 2];
        let locked = [
            (Property::OverflowX, &mut bars.horizontal),
            (Property::OverflowY, &mut bars.vertical),
        ]
        .map(|(property, axis)| {
            let overflow = match value(property) {
                Some(Value::ScrollOverflow(visibility)) => Some(*visibility),
                _ => None,
            };
            if let Some(overflow) = overflow {
                configured[usize::from(property == Property::OverflowY)] = true;
                axis.visibility = overflow;
            }
            match value(Property::ScrollbarVisibility) {
                Some(Value::Visible(false)) => axis.visibility = ScrollbarVisibility::Hidden,
                Some(Value::Visible(true))
                    if overflow.is_none() && axis.visibility == ScrollbarVisibility::Hidden =>
                {
                    axis.visibility = ScrollbarVisibility::Auto;
                }
                _ => {}
            }
            overflow == Some(ScrollbarVisibility::Hidden)
        });
        let mut vertical_gutter = bars.stable_gutter;
        if let Some(Value::Stable(stable)) = value(Property::ScrollbarGutter) {
            vertical_gutter = *stable;
        }

        let override_color = |property, mut style: PaintStyle, background| {
            if let Some(value) = value(property) {
                let channel = if background {
                    &mut style.background
                } else {
                    &mut style.foreground
                };
                *channel = self.color(value, *channel);
            }
            style
        };
        let track = override_color(Property::ScrollbarTrack, bars.track.into(), true);
        let thumb = override_color(Property::ScrollbarThumb, bars.thumb.into(), false);
        let corner = override_color(Property::ScrollbarCorner, bars.corner.into(), true);
        let color_override = |property, style: Option<Style>, fallback: PaintStyle, background| {
            if value(property).is_none_or(|value| matches!(value, Value::Initial)) {
                return style.map(PaintStyle::from);
            }
            Some(override_color(
                property,
                style.map(PaintStyle::from).unwrap_or(fallback),
                background,
            ))
        };
        let hover_track =
            color_override(Property::ScrollbarHoverTrack, bars.hover_track, track, true);
        let hover_thumb = color_override(
            Property::ScrollbarHoverThumb,
            bars.hover_thumb,
            thumb,
            false,
        );
        let active_track = color_override(
            Property::ScrollbarActiveTrack,
            bars.active_track,
            hover_track.unwrap_or(track),
            true,
        );
        let active_thumb = color_override(
            Property::ScrollbarActiveThumb,
            bars.active_thumb,
            hover_thumb.unwrap_or(thumb),
            false,
        );
        (
            ScrollSettings {
                bars,
                vertical_gutter,
                locked,
                configured,
            },
            ScrollbarPaint {
                track,
                thumb,
                corner,
                hover_track,
                hover_thumb,
                active_track,
                active_thumb,
            },
        )
    }

    pub(crate) fn has_scroll_overflow(&self, path: &[&Node], context: SelectorContext<'_>) -> bool {
        let siblings = path
            .first()
            .and_then(|root| self.sibling_positions(root, context));
        let winners = self.winners(
            path,
            SelectorContext {
                siblings: siblings.as_ref(),
                ..context
            },
        );
        [Property::OverflowX, Property::OverflowY]
            .into_iter()
            .any(|property| {
                matches!(
                    winners[property as usize],
                    Some((_, Value::ScrollOverflow(_)))
                )
            })
    }

    pub(crate) fn quantize(&self, style: Style) -> Style {
        style
            .with_foreground(self.project(style.foreground))
            .with_background(self.project(style.background))
    }

    /// A resolved theme or stylesheet color token.
    pub(crate) fn token_color(&self, name: &str) -> Option<Color> {
        self.resolved_tokens.get(name).copied()
    }

    /// Whether the final frame needs a color conversion pass.
    pub(crate) fn projects_colors(&self) -> bool {
        self.depth != ColorDepth::TrueColor
            || self.no_color_preference
            || self.color_policy.palette == crate::PaletteHandling::Rgb
    }

    /// `:ansi` follows palette handling only.
    pub(crate) fn ansi_state(&self) -> bool {
        self.color_policy.palette == crate::PaletteHandling::Native
    }

    /// `:nocolor` follows the explicit or sampled preference and monochrome depth.
    pub(crate) fn no_color_state(&self) -> bool {
        self.no_color_preference || self.depth == ColorDepth::Monochrome
    }

    /// Convert one completed-frame color through the session policy and depth.
    pub(crate) fn project(&self, color: Color) -> Color {
        if self.depth == ColorDepth::Monochrome {
            return Color::Default;
        }
        match self.color_policy.palette {
            crate::PaletteHandling::Native if self.no_color_preference => Color::Default,
            crate::PaletteHandling::Native => self.depth.resolve(color),
            crate::PaletteHandling::Rgb => {
                let Some([red, green, blue]) = self.color_policy.export_rgb(color) else {
                    return Color::Default;
                };
                if !self.no_color_preference {
                    return self.depth.resolve(Color::Rgb(red, green, blue));
                }
                let level = ((2126 * u32::from(red)
                    + 7152 * u32::from(green)
                    + 722 * u32::from(blue)
                    + 5000)
                    / 10000) as u8;
                if self.depth == ColorDepth::Indexed {
                    nearest_neutral(level)
                } else {
                    Color::Rgb(level, level, level)
                }
            }
        }
    }

    fn token(&self, name: &str) -> Option<PaintColor> {
        self.resolved_tokens
            .get(name)
            .copied()
            .map(PaintColor::from)
            .or_else(|| self.resolved_paint_tokens.get(name).copied())
    }

    pub(crate) fn refresh_tokens(&mut self) {
        // Fallbacks, then the selected palette, then explicit session tokens.
        self.resolved_tokens.clone_from(&self.fallback_tokens);
        self.resolved_tokens.extend(
            self.palette_tokens
                .iter()
                .map(|(name, &color)| (name.clone(), color)),
        );
        self.resolved_tokens.extend(
            self.tokens
                .iter()
                .map(|(name, &color)| (name.clone(), color)),
        );
        crate::theme::derive_tokens(&mut self.resolved_tokens, self.appearance);
        self.resolved_paint_tokens = if self.appearance.is_some() {
            crate::theme::derive_paint_tokens(&self.resolved_tokens)
        } else {
            BTreeMap::new()
        };
    }

    pub(crate) fn effective_tokens(&self) -> BTreeMap<String, Color> {
        self.resolved_tokens.clone()
    }

    fn color(&self, value: &Value, default: PaintColor) -> PaintColor {
        match value {
            Value::Color(color) => *color,
            Value::Token(token, opacity) => self
                .token(token)
                .unwrap_or_else(|| PaintColor::from(default.color))
                .with_opacity(*opacity),
            Value::AutoColor(opacity) => PaintColor::automatic(default.color, *opacity),
            _ => default,
        }
    }
}

fn parse_rules(source: &str, styles: &Styles) -> Result<Vec<Rule>, StyleError> {
    let (text, delimiters) = scan_source(source)?;
    let mut rules = Vec::<Rule>::new();
    let mut scopes = Vec::<RuleScope>::new();
    let mut variables = Variables {
        definitions: BTreeMap::new(),
        styles,
        expanded_bytes: 0,
    };
    let mut expanded_bytes = 0_usize;
    let mut start = 0;
    let mut first_content = 0;
    for (offset, delimiter) in delimiters {
        let part = &text[start..offset];
        if scopes.is_empty() {
            let prefix = &text[first_content..offset];
            first_content += prefix.len() - prefix.trim_start().len();
            if text[first_content..offset].starts_with('$') && matches!(delimiter, ";" | "\n") {
                variables.define(part, start)?;
                start = offset + 1;
                first_content = start;
                continue;
            }
        }
        if delimiter == "\n" {
            continue;
        }
        let error = |message| StyleError {
            offset: start,
            message,
        };
        match delimiter {
            "{" => {
                let parents = scopes.last().map(|scope| scope.expressions.as_slice());
                let (expressions, selectors) =
                    expand_selectors(part, parents, &mut expanded_bytes).map_err(error)?;
                scopes.push(RuleScope {
                    index: rules.len(),
                    expressions,
                    body_start: offset + 1,
                });
                rules.push(Rule {
                    selectors,
                    declarations: Vec::new(),
                    authored: Vec::new(),
                });
            }
            _ => {
                let Some(scope) = scopes.last() else {
                    return Err(error("expected a rule block"));
                };
                if !part.trim().is_empty() {
                    let (property, value) = part
                        .split_once(':')
                        .ok_or_else(|| error("invalid style declaration"))?;
                    let value = variables.expand(value, start + property.len() + 1)?;
                    let declarations = parse_declaration(property, &value)
                        .ok_or_else(|| error("invalid style declaration"))?;
                    let rule = &mut rules[scope.index];
                    rule.declarations.extend(declarations);
                    let value = value.trim();
                    let important = value.ends_with("!important");
                    rule.authored.push(AuthoredDeclaration {
                        property: property.trim().to_owned(),
                        value: value
                            .strip_suffix("!important")
                            .unwrap_or(value)
                            .trim()
                            .to_owned(),
                        important,
                    });
                }
                if delimiter == "}" {
                    scopes.pop();
                }
            }
        }
        start = offset + 1;
        first_content = start;
    }
    if let Some(scope) = scopes.last() {
        return Err(StyleError {
            offset: scope.body_start,
            message: "unclosed rule block",
        });
    }
    let tail = &text[start..];
    if tail.trim_start().starts_with('$') {
        variables.define(tail, start)?;
    } else if !tail.trim().is_empty() {
        return Err(StyleError {
            offset: start,
            message: "expected a rule block",
        });
    }
    Ok(rules)
}

struct Variables<'source, 'tokens> {
    definitions: BTreeMap<&'source str, String>,
    styles: &'tokens Styles,
    expanded_bytes: usize,
}

impl<'source> Variables<'source, '_> {
    fn define(&mut self, part: &'source str, start: usize) -> Result<(), StyleError> {
        let error = || StyleError {
            offset: start + part.len() - part.trim_start().len(),
            message: "invalid stylesheet variable",
        };
        let (prefix, value) = part.split_once(':').ok_or_else(error)?;
        let mut identifier = prefix.trim().strip_prefix('$').ok_or_else(error)?;
        let name = take_identifier(&mut identifier).ok_or_else(error)?;
        if !identifier.is_empty() || value.trim().is_empty() {
            return Err(error());
        }
        let value = self.expand(value, start + prefix.len() + 1)?;
        self.definitions.insert(name, value.trim().to_owned());
        Ok(())
    }

    fn expand<'value>(
        &mut self,
        value: &'value str,
        start: usize,
    ) -> Result<Cow<'value, str>, StyleError> {
        if !value.contains('$') {
            return Ok(Cow::Borrowed(value));
        }
        let mut expanded = String::new();
        let mut remaining = value;
        while let Some(dollar) = remaining.find(['$', '"', '\'']) {
            let offset = start + value.len() - remaining.len() + dollar;
            if remaining.as_bytes()[dollar] != b'$' {
                let end = quoted_end(remaining, dollar).ok_or(StyleError {
                    offset,
                    message: "unclosed stylesheet string",
                })?;
                expanded.push_str(&remaining[..end]);
                remaining = &remaining[end..];
                continue;
            }
            expanded.push_str(&remaining[..dollar]);
            remaining = &remaining[dollar + 1..];
            let name = take_identifier(&mut remaining).ok_or(StyleError {
                offset,
                message: "invalid stylesheet variable reference",
            })?;
            let definition = self.definitions.get(name);
            if definition.is_none() && self.styles.token(name).is_none() {
                return Err(StyleError {
                    offset,
                    message: "unknown stylesheet variable",
                });
            }
            let size = definition.map_or("var(--)".len() + name.len(), String::len);
            self.expanded_bytes = self.expanded_bytes.saturating_add(size);
            if self.expanded_bytes > MAX_EXPANDED_BYTES {
                return Err(StyleError {
                    offset,
                    message: "stylesheet variable expansion exceeds limit",
                });
            }
            if let Some(definition) = definition {
                expanded.push_str(definition);
            } else {
                expanded.push_str("var(--");
                expanded.push_str(name);
                expanded.push(')');
            }
        }
        expanded.push_str(remaining);
        Ok(Cow::Owned(expanded))
    }
}

fn expand_selectors(
    list: &str,
    parents: Option<&[String]>,
    expanded_bytes: &mut usize,
) -> Result<(Vec<String>, Vec<Selector>), &'static str> {
    // Nested selector lists multiply. Bound the work before materializing an expansion.
    let top_level = [String::new()];
    let parents = parents.unwrap_or(&top_level);
    let mut expressions = Vec::new();
    let mut selectors = Vec::new();
    for selector in list.split(',').map(str::trim) {
        if selector.is_empty() {
            return Err("invalid selector");
        }
        for parent in parents {
            let (separator, suffix) = match selector.strip_prefix('&') {
                Some(suffix)
                    if !parent.is_empty()
                        && (suffix.is_empty()
                            || suffix.starts_with(['.', '#', ':', '>'])
                            || suffix.starts_with(char::is_whitespace)) =>
                {
                    ("", suffix)
                }
                Some(_) => return Err("invalid selector"),
                None => (if parent.is_empty() { "" } else { " " }, selector),
            };
            let size = parent
                .len()
                .saturating_add(separator.len())
                .saturating_add(suffix.len());
            *expanded_bytes = expanded_bytes.saturating_add(size);
            if *expanded_bytes > MAX_EXPANDED_BYTES {
                return Err("stylesheet selector expansion exceeds limit");
            }
            let expression = format!("{parent}{separator}{suffix}");
            selectors.push(parse_selector(&expression).ok_or("invalid selector")?);
            expressions.push(expression);
        }
    }
    Ok((expressions, selectors))
}

type ScannedSource<'a> = (Cow<'a, str>, Vec<(usize, &'a str)>);

fn scan_source(source: &str) -> Result<ScannedSource<'_>, StyleError> {
    let mut text = Cow::Borrowed(source);
    let mut delimiters = Vec::new();
    let mut resume = 0;
    for (offset, token) in source.match_indices(['{', '}', ';', '\n', '/', '"', '\'']) {
        if offset < resume {
            continue;
        }
        match token {
            "/" if source[offset..].starts_with("/*") => {
                let close = source[offset + 2..].find("*/").ok_or(StyleError {
                    offset,
                    message: "unclosed stylesheet comment",
                })?;
                resume = offset + close + 4;
                // Keep diagnostic offsets in the original UTF-8 source.
                text.to_mut()
                    .replace_range(offset..resume, &" ".repeat(resume - offset));
            }
            "/" => {}
            "\"" | "'" => {
                resume = quoted_end(source, offset).ok_or(StyleError {
                    offset,
                    message: "unclosed stylesheet string",
                })?;
            }
            _ => delimiters.push((offset, token)),
        }
    }
    Ok((text, delimiters))
}

fn quoted_end(source: &str, opening: usize) -> Option<usize> {
    let quote = source.as_bytes()[opening];
    let mut escaped = false;
    for (index, byte) in source[opening + 1..].bytes().enumerate() {
        if matches!(byte, b'\n' | b'\r') {
            return None;
        }
        if !escaped && byte == quote {
            return Some(opening + index + 2);
        }
        escaped = !escaped && byte == b'\\';
    }
    None
}

impl Compound {
    fn matches(&self, node: &Node, context: SelectorContext<'_>) -> bool {
        self.kind.as_deref().is_none_or(|kind| {
            kind == node.component_kind().as_str()
                || node
                    .custom_node()
                    .is_some_and(|custom| custom.type_name == kind)
        }) && self
            .id
            .as_deref()
            .is_none_or(|id| node.selector_id.as_deref() == Some(id))
            && self.classes.iter().all(|class| {
                node.classes.iter().any(|value| value == class)
                    || node.custom_node().is_some_and(|custom| {
                        custom.state_classes.iter().any(|value| value == class)
                    })
                    || context.screen.matches(node.key, class)
            })
            && self.states.iter().all(|state| match state {
                State::Focus => Some(node.key) == context.focus,
                State::CanFocus => node.can_focus_for_style(
                    context
                        .components
                        .get(node.key)
                        .is_some_and(|component| context.routing.accepts_text(component.id)),
                ),
                State::Blur => Some(node.key) != context.focus,
                State::FocusWithin => context
                    .components
                    .ancestors_including(context.focus)
                    .any(|ancestor| ancestor.id.key == node.key),
                State::Hover => Some(node.key) == context.hovered,
                State::Disabled => node.disabled_for_style(),
                State::Enabled => !node.disabled_for_style(),
                State::Empty => context.siblings.map_or_else(
                    || !node.has_displayed_children(),
                    |siblings| !siblings.parents_with_children.contains(&node.key),
                ),
                State::Inline => context.inline,
                State::Ansi => context.ansi,
                State::NoColor => context.no_color,
                State::MaximizedView => context.maximized_view,
                State::Appearance(appearance) => context.appearance == Some(*appearance),
                State::Sibling(selector) => context.siblings.is_some_and(|siblings| {
                    siblings.matches(node.key, selector, context.visible_parity)
                }),
            })
    }
}

impl Compound {
    /// Match a runtime surface that has a type name but no node, id, classes or interaction.
    fn matches_surface(&self, kind: &str, context: SelectorContext<'_>) -> bool {
        self.kind.as_deref() == Some(kind)
            && self.id.is_none()
            && self.classes.is_empty()
            && self.states.iter().all(|state| match state {
                State::Inline => context.inline,
                State::Appearance(appearance) => context.appearance == Some(*appearance),
                _ => false,
            })
    }
}

impl Selector {
    fn has_state(&self, predicate: impl Fn(&State) -> bool) -> bool {
        self.first.states.iter().any(&predicate)
            || self
                .rest
                .iter()
                .any(|(_, compound)| compound.states.iter().any(&predicate))
    }

    fn uses_sibling_positions(&self, uses_display: bool) -> bool {
        self.has_state(|state| {
            matches!(state, State::Sibling(_)) || (uses_display && matches!(state, State::Empty))
        })
    }

    fn matches(&self, path: &[&Node], context: SelectorContext<'_>) -> bool {
        if self.rest.is_empty() {
            return path
                .last()
                .is_some_and(|node| self.first.matches(node, context));
        }
        let mut prefixes: Vec<_> = path
            .iter()
            .map(|node| self.first.matches(node, context))
            .collect();
        for (relation, compound) in &self.rest {
            let mut previous = false;
            let mut ancestor = false;
            for (index, possible) in prefixes.iter_mut().enumerate() {
                let matched = *possible;
                *possible = (match relation {
                    Relation::Child => previous,
                    Relation::Descendant => ancestor,
                }) && compound.matches(path[index], context);
                previous = matched;
                ancestor |= matched;
            }
        }
        prefixes.last().copied().unwrap_or(false)
    }
}

pub(crate) fn visit_query(
    styles: &Styles,
    root: &Node,
    expression: &str,
    context: SelectorContext<'_>,
    scope: Option<(Key, bool)>,
    mut matched: impl FnMut(Key, usize),
) -> Result<(), StyleError> {
    let mut expanded_bytes = 0;
    let (_, selectors) = expand_selectors(expression, None, &mut expanded_bytes)
        .map_err(|message| StyleError { offset: 0, message })?;
    let siblings = selectors
        .iter()
        .any(|selector| selector.uses_sibling_positions(styles.uses_display))
        .then(|| styles.build_sibling_positions(root, context));
    let context = SelectorContext {
        siblings: siblings.as_ref(),
        ..context
    };
    fn visit<'node>(
        node: &'node Node,
        selectors: &[Selector],
        context: SelectorContext<'_>,
        scope: Option<(Key, bool)>,
        path: &mut Vec<&'node Node>,
        matched: &mut impl FnMut(Key, usize),
    ) {
        let eligible = scope.is_none_or(|(parent, direct)| {
            if direct {
                path.last().is_some_and(|ancestor| ancestor.key == parent)
            } else {
                path.iter().any(|ancestor| ancestor.key == parent)
            }
        });
        path.push(node);
        if eligible
            && selectors
                .iter()
                .any(|selector| selector.matches(path, context))
        {
            matched(node.key, path.len());
        }
        node.visit_children(|child| visit(child, selectors, context, scope, path, matched));
        path.pop();
    }
    visit(
        root,
        &selectors,
        context,
        scope,
        &mut Vec::new(),
        &mut matched,
    );
    Ok(())
}

fn parse_selector(text: &str) -> Option<Selector> {
    let mut cursor = text;
    let mut specificity = (0, 0, 0);
    let first = parse_compound(&mut cursor, &mut specificity)?;
    let mut rest = Vec::new();
    while !cursor.is_empty() {
        let trimmed = cursor.trim_start();
        let relation = if let Some(after) = trimmed.strip_prefix('>') {
            cursor = after.trim_start();
            Relation::Child
        } else {
            if trimmed.len() == cursor.len() {
                return None;
            }
            cursor = trimmed;
            Relation::Descendant
        };
        rest.push((relation, parse_compound(&mut cursor, &mut specificity)?));
    }
    Some(Selector {
        first,
        rest,
        specificity,
        text: text.trim().to_owned(),
    })
}

fn parse_compound(cursor: &mut &str, specificity: &mut (usize, usize, usize)) -> Option<Compound> {
    let mut compound = Compound::default();
    let start = cursor.len();
    if let Some(rest) = cursor.strip_prefix('*') {
        *cursor = rest;
    } else if let Some(kind) = take_identifier(cursor) {
        compound.kind = Some(kind.to_ascii_lowercase());
        specificity.2 += 1;
    }

    while let Some(prefix @ ('.' | '#' | ':')) = cursor.chars().next() {
        *cursor = &cursor[1..];
        let name = take_identifier(cursor)?;
        match prefix {
            '.' => {
                compound.classes.push(name.to_owned());
                specificity.1 += 1;
            }
            '#' => {
                if compound.id.replace(name.to_owned()).is_some() {
                    return None;
                }
                specificity.0 += 1;
            }
            _ => {
                compound.states.push(match name {
                    "focus" => State::Focus,
                    "can-focus" => State::CanFocus,
                    "blur" => State::Blur,
                    "focus-within" => State::FocusWithin,
                    "hover" => State::Hover,
                    "disabled" => State::Disabled,
                    "enabled" => State::Enabled,
                    "empty" => State::Empty,
                    "inline" => State::Inline,
                    "ansi" => State::Ansi,
                    "nocolor" => State::NoColor,
                    "maximized-view" => State::MaximizedView,
                    "light" => State::Appearance(ThemeAppearance::Light),
                    "dark" => State::Appearance(ThemeAppearance::Dark),
                    "first-child" => State::Sibling(SiblingSelector::First),
                    "last-child" => State::Sibling(SiblingSelector::Last),
                    "first-of-type" => State::Sibling(SiblingSelector::FirstOfType),
                    "last-of-type" => State::Sibling(SiblingSelector::LastOfType),
                    "odd" => State::Sibling(SiblingSelector::Odd),
                    "even" => State::Sibling(SiblingSelector::Even),
                    _ => return None,
                });
                specificity.1 += 1;
            }
        }
    }
    (cursor.len() < start).then_some(compound)
}

pub(crate) fn is_identifier(mut value: &str) -> bool {
    take_identifier(&mut value).is_some() && value.is_empty()
}

fn take_identifier<'a>(cursor: &mut &'a str) -> Option<&'a str> {
    let length = cursor
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        .count();
    if length == 0 {
        return None;
    }
    let (identifier, rest) = cursor.split_at(length);
    *cursor = rest;
    Some(identifier)
}

/// Resolve one hyphenated longhand property name.
fn longhand(name: &str) -> Option<Property> {
    Some(match name {
        "color" => Property::Foreground,
        "background" => Property::Background,
        "background-tint" => Property::BackgroundTint,
        "tint" => Property::Tint,
        "opacity" => Property::Opacity,
        "text-opacity" => Property::TextOpacity,
        "link-color" => Property::LinkColor,
        "link-background" => Property::LinkBackground,
        "link-style" => Property::LinkStyle,
        "link-color-hover" => Property::LinkColorHover,
        "link-background-hover" => Property::LinkBackgroundHover,
        "link-style-hover" => Property::LinkStyleHover,
        "pointer" => Property::Pointer,
        "offset-x" => Property::OffsetX,
        "offset-y" => Property::OffsetY,
        "constrain-x" => Property::ConstrainX,
        "constrain-y" => Property::ConstrainY,
        "overlay" => Property::ScreenOverlay,
        "visibility" => Property::Visibility,
        "display" => Property::Display,
        "layer" => Property::Layer,
        "layers" => Property::Layers,
        "position" => Property::Position,
        "dock" => Property::Dock,
        "split" => Property::Split,
        "width" => Property::Width,
        "height" => Property::Height,
        "min-width" => Property::MinWidth,
        "min-height" => Property::MinHeight,
        "max-width" => Property::MaxWidth,
        "expand" => Property::Expand,
        "max-height" => Property::MaxHeight,
        "box-sizing" => Property::BoxSizing,
        "align-horizontal" => Property::AlignX,
        "align-vertical" => Property::AlignY,
        "content-align-horizontal" => Property::ContentAlignX,
        "content-align-vertical" => Property::ContentAlignY,
        "layout" => Property::Layout,
        "grid-size-columns" => Property::GridColumnCount,
        "grid-size-rows" => Property::GridRowCount,
        "grid-gutter-horizontal" => Property::GridColumnGap,
        "grid-gutter-vertical" => Property::GridRowGap,
        "grid-columns" => Property::GridColumns,
        "grid-rows" => Property::GridRows,
        "column-span" => Property::ColumnSpan,
        "row-span" => Property::RowSpan,
        "shadow" => Property::Shadow,
        "padding-top" => Property::PaddingTop,
        "padding-right" => Property::PaddingRight,
        "padding-bottom" => Property::PaddingBottom,
        "padding-left" => Property::PaddingLeft,
        "margin-top" => Property::MarginTop,
        "margin-right" => Property::MarginRight,
        "margin-bottom" => Property::MarginBottom,
        "margin-left" => Property::MarginLeft,
        "text-align" => Property::TextAlign,
        "text-wrap" => Property::TextWrap,
        "text-overflow" => Property::TextOverflow,
        "direction" => Property::Direction,
        "line-pad" => Property::LinePad,
        "hatch" => Property::Hatch,
        "keyline" => Property::Keyline,
        "outline-top" => Property::OutlineTop,
        "outline-right" => Property::OutlineRight,
        "outline-bottom" => Property::OutlineBottom,
        "outline-left" => Property::OutlineLeft,
        "border-top" => Property::BorderTop,
        "border-right" => Property::BorderRight,
        "border-bottom" => Property::BorderBottom,
        "border-left" => Property::BorderLeft,
        "border-merge" => Property::BorderMerge,
        "border-title-align" => Property::BorderTitleAlign,
        "border-title-background" => Property::BorderTitleBackground,
        "border-title-color" => Property::BorderTitleColor,
        "border-title-style" => Property::BorderTitleStyle,
        "border-subtitle-align" => Property::BorderSubtitleAlign,
        "border-subtitle-background" => Property::BorderSubtitleBackground,
        "border-subtitle-color" => Property::BorderSubtitleColor,
        "border-subtitle-style" => Property::BorderSubtitleStyle,
        "bold" => Property::Bold,
        "text-style" => Property::TextFlags,
        "underline-color" => Property::UnderlineColor,
        "scrollbar-size-horizontal" => Property::ScrollbarHorizontalSize,
        "scrollbar-size-vertical" => Property::ScrollbarVerticalSize,
        "scrollbar-visibility" => Property::ScrollbarVisibility,
        "overflow-x" => Property::OverflowX,
        "overflow-y" => Property::OverflowY,
        "scrollbar-gutter" => Property::ScrollbarGutter,
        "scrollbar-background" => Property::ScrollbarTrack,
        "scrollbar-color" => Property::ScrollbarThumb,
        "scrollbar-background-hover" => Property::ScrollbarHoverTrack,
        "scrollbar-color-hover" => Property::ScrollbarHoverThumb,
        "scrollbar-background-active" => Property::ScrollbarActiveTrack,
        "scrollbar-color-active" => Property::ScrollbarActiveThumb,
        "scrollbar-corner-color" => Property::ScrollbarCorner,
        name => Property::part_property(name)?,
    })
}

/// Resolve a property name, including shorthands, to the longhands it sets.
fn property_group(name: &str) -> Option<Vec<Property>> {
    Some(match name {
        "align" => vec![Property::AlignX, Property::AlignY],
        "content-align" => vec![Property::ContentAlignX, Property::ContentAlignY],
        "grid-size" => vec![Property::GridColumnCount, Property::GridRowCount],
        "grid-gutter" => vec![Property::GridRowGap, Property::GridColumnGap],
        "overflow" => vec![Property::OverflowX, Property::OverflowY],
        "offset" => vec![Property::OffsetX, Property::OffsetY],
        "constrain" => vec![Property::ConstrainX, Property::ConstrainY],
        "padding" => Property::PADDING.to_vec(),
        "margin" => Property::MARGIN.to_vec(),
        "scrollbar-size" => vec![
            Property::ScrollbarHorizontalSize,
            Property::ScrollbarVerticalSize,
        ],
        "outline" => Property::OUTLINE.to_vec(),
        "border" => Property::BORDER.to_vec(),
        _ => vec![longhand(name)?],
    })
}

fn parse_declaration(property: &str, value: &str) -> Option<Vec<Declaration>> {
    let property = property.trim();
    let value = value.trim();
    let important = value.ends_with("!important");
    let value = value.strip_suffix("!important").unwrap_or(value).trim();
    let declaration = |property, value| Declaration {
        property,
        value,
        important,
    };
    if property == "transition" {
        return Some(vec![declaration(
            Property::Transition,
            transition::parse(value)?,
        )]);
    }
    if matches!(property, "align" | "content-align") {
        let alignment = if value == "initial" {
            [Value::Initial, Value::Initial]
        } else {
            let mut fields = value.split_ascii_whitespace();
            let horizontal = parse_alignment(fields.next()?, true)?;
            let vertical = parse_alignment(fields.next()?, false)?;
            if fields.next().is_some() {
                return None;
            }
            [Value::Alignment(horizontal), Value::Alignment(vertical)]
        };
        let axes = if property == "align" {
            [Property::AlignX, Property::AlignY]
        } else {
            [Property::ContentAlignX, Property::ContentAlignY]
        };
        return Some(
            axes.into_iter()
                .zip(alignment)
                .map(|(axis, value)| declaration(axis, value))
                .collect(),
        );
    }
    if matches!(property, "grid-size" | "grid-gutter") {
        let sizes = if value == "initial" {
            [Value::Initial, Value::Initial]
        } else {
            let mut fields = value.split_ascii_whitespace();
            let first = fields.next()?.parse().ok()?;
            let default = if property == "grid-size" { 0 } else { first };
            let second = fields
                .next()
                .map_or(Some(default), |field| field.parse().ok())?;
            if fields.next().is_some() {
                return None;
            }
            [Value::Cells(first), Value::Cells(second)]
        };
        let axes = if property == "grid-size" {
            [Property::GridColumnCount, Property::GridRowCount]
        } else {
            [Property::GridRowGap, Property::GridColumnGap]
        };
        return Some(
            axes.into_iter()
                .zip(sizes)
                .map(|(axis, size)| declaration(axis, size))
                .collect(),
        );
    }
    if property == "overflow" {
        let axes = if value == "initial" {
            [Value::Initial, Value::Initial]
        } else {
            let mut modes = value.split_ascii_whitespace();
            let x = parse_scroll_overflow(modes.next()?)?;
            let y = modes.next().map_or(Some(x), parse_scroll_overflow)?;
            if modes.next().is_some() {
                return None;
            }
            [Value::ScrollOverflow(x), Value::ScrollOverflow(y)]
        };
        return Some(
            [Property::OverflowX, Property::OverflowY]
                .into_iter()
                .zip(axes)
                .map(|(property, value)| declaration(property, value))
                .collect(),
        );
    }
    if property == "offset" {
        let offsets = if value == "initial" {
            [Value::Initial, Value::Initial]
        } else {
            let mut fields = value.split_ascii_whitespace();
            let x = OffsetAmount::parse(fields.next()?)?;
            let y = OffsetAmount::parse(fields.next()?)?;
            if fields.next().is_some() {
                return None;
            }
            [Value::Offset(x), Value::Offset(y)]
        };
        return Some(
            [Property::OffsetX, Property::OffsetY]
                .into_iter()
                .zip(offsets)
                .map(|(property, value)| declaration(property, value))
                .collect(),
        );
    }
    if property == "constrain" {
        let axes = if value == "initial" {
            [Value::Initial, Value::Initial]
        } else {
            let mut fields = value.split_ascii_whitespace();
            let x = PlacementConstraint::parse(fields.next()?)?;
            let y = fields.next().map_or(Some(x), PlacementConstraint::parse)?;
            if fields.next().is_some() {
                return None;
            }
            [Value::Constraint(x), Value::Constraint(y)]
        };
        return Some(
            [Property::ConstrainX, Property::ConstrainY]
                .into_iter()
                .zip(axes)
                .map(|(property, value)| declaration(property, value))
                .collect(),
        );
    }
    let spacing = match property {
        "padding" => Some(Property::PADDING),
        "margin" => Some(Property::MARGIN),
        _ => None,
    };
    if let Some(properties) = spacing {
        let values = if value == "initial" {
            [0; 4]
        } else {
            let values: Vec<i16> = value
                .split_ascii_whitespace()
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            match *values.as_slice() {
                [all] => [all; 4],
                [vertical, horizontal] => [vertical, horizontal, vertical, horizontal],
                [top, right, bottom, left] => [top, right, bottom, left],
                _ => return None,
            }
        };
        return Some(
            properties
                .into_iter()
                .zip(values)
                .map(|(property, value)| declaration(property, Value::Spacing(value)))
                .collect(),
        );
    }

    if property == "scrollbar-size" {
        let sizes = if value == "initial" {
            [Value::Initial, Value::Initial]
        } else {
            let mut parts = value.split_ascii_whitespace();
            let horizontal = parts.next()?.parse().ok()?;
            let vertical = parts.next()?.parse().ok()?;
            if parts.next().is_some() {
                return None;
            }
            [Value::Cells(horizontal), Value::Cells(vertical)]
        };
        let [horizontal, vertical] = sizes;
        return Some(vec![
            declaration(Property::ScrollbarHorizontalSize, horizontal),
            declaration(Property::ScrollbarVerticalSize, vertical),
        ]);
    }
    let edge_properties = match property {
        "outline" => Some(Property::OUTLINE),
        "border" => Some(Property::BORDER),
        _ => None,
    };
    if let Some(properties) = edge_properties {
        let value = parse_line_edge(value)?;
        return Some(
            properties
                .map(|property| declaration(property, value.clone()))
                .into(),
        );
    }
    let property = longhand(property)?;
    let value = if value == "initial" {
        Value::Initial
    } else {
        match property {
            Property::Bold => Value::Bold(keyword(value, "true", "false")?),
            Property::Opacity | Property::TextOpacity => {
                let fraction = if let Some(percentage) = value.strip_suffix('%') {
                    percentage.parse::<f64>().ok()? / 100.0
                } else {
                    value.parse::<f64>().ok()?
                };
                if !fraction.is_finite() {
                    return None;
                }
                Value::Opacity((fraction.clamp(0.0, 1.0) * 255.0).round() as u8)
            }
            Property::Hatch => parse_hatch(value)?,
            Property::Keyline => parse_keyline(value)?,
            Property::Pointer => Value::Pointer(parse_pointer_shape(value)?),
            Property::OffsetX | Property::OffsetY => Value::Offset(OffsetAmount::parse(value)?),
            Property::ConstrainX | Property::ConstrainY => {
                Value::Constraint(PlacementConstraint::parse(value)?)
            }
            Property::ScreenOverlay => Value::ScreenOverlay(keyword(value, "screen", "none")?),
            Property::Visibility => Value::Visible(keyword(value, "visible", "hidden")?),
            Property::Display => Value::Visible(keyword(value, "block", "none")?),
            Property::Position => Value::Absolute(keyword(value, "absolute", "relative")?),
            Property::Layout => Value::Layout(match value {
                "horizontal" => LayoutKind::Horizontal,
                "vertical" => LayoutKind::Vertical,
                "stream" => LayoutKind::Stream,
                "grid" => LayoutKind::Grid,
                _ => return None,
            }),
            Property::GridColumns | Property::GridRows => {
                let tracks = value
                    .split_ascii_whitespace()
                    .map(GridTrack::parse)
                    .collect::<Option<Vec<_>>>()?;
                if tracks.is_empty() {
                    return None;
                }
                Value::GridTracks(tracks)
            }
            Property::GridColumnCount
            | Property::GridRowCount
            | Property::GridColumnGap
            | Property::GridRowGap
            | Property::ColumnSpan
            | Property::RowSpan => Value::Cells(value.parse().ok()?),
            Property::Dock | Property::Split => match value {
                "top" => Value::Edge(Edge::Top),
                "right" => Value::Edge(Edge::Right),
                "bottom" => Value::Edge(Edge::Bottom),
                "left" => Value::Edge(Edge::Left),
                "none" => Value::Initial,
                _ => return None,
            },
            Property::Width | Property::Height if value == "auto" => Value::AutoSize,
            Property::Width
            | Property::Height
            | Property::MinWidth
            | Property::MinHeight
            | Property::MaxWidth
            | Property::MaxHeight
                if value.ends_with("fr") =>
            {
                let weight = value.strip_suffix("fr")?.parse::<f64>().ok()?;
                if !(0.0..=f64::from(u16::MAX)).contains(&weight) {
                    return None;
                }
                Value::BoxFraction(weight)
            }
            Property::Width
            | Property::Height
            | Property::MinWidth
            | Property::MinHeight
            | Property::MaxWidth
            | Property::MaxHeight => {
                let length = OffsetAmount::parse(value)?;
                if length.value < 0.0 || value.ends_with("fr") {
                    return None;
                }
                Value::Offset(length)
            }
            Property::BoxSizing => Value::ContentBox(keyword(value, "content-box", "border-box")?),
            Property::Expand => Value::WidthExpansion(match value {
                "greedy" => WidthExpansion::Greedy,
                "optimal" => WidthExpansion::Optimal,
                _ => return None,
            }),
            Property::AlignX | Property::ContentAlignX => {
                Value::Alignment(parse_alignment(value, true)?)
            }
            Property::AlignY | Property::ContentAlignY => {
                Value::Alignment(parse_alignment(value, false)?)
            }
            Property::Shadow => parse_shadow(value)?,
            Property::Layer => {
                let (name, rest) = take_layer_name(value)?;
                if !rest.trim().is_empty() {
                    return None;
                }
                Value::Layer(name.to_owned())
            }
            Property::Layers => {
                let mut names = Vec::new();
                let mut tail = value;
                while !tail.is_empty() {
                    let (name, rest) = take_layer_name(tail)?;
                    names.push(name.to_owned());
                    tail = rest.trim_start();
                }
                if names.is_empty() {
                    return None;
                }
                Value::Layers(names)
            }
            property
                if Property::PADDING.contains(&property)
                    || Property::MARGIN.contains(&property) =>
            {
                Value::Spacing(value.parse().ok()?)
            }
            Property::TextAlign => Value::Align(match value {
                "start" | "left" => TextAlign::Start,
                "center" => TextAlign::Center,
                "end" | "right" => TextAlign::End,
                "justify" => TextAlign::Justify,
                _ => return None,
            }),
            Property::LinePad => Value::Cells(value.parse::<std::num::NonZeroU16>().ok()?.get()),
            Property::TextWrap if value == "unicode" => Value::UnicodeWrap,
            Property::TextWrap => Value::WordWrap(keyword(value, "wrap", "nowrap")?),
            Property::Direction => Value::Direction(crate::TextDirection::from_name(value)?),
            Property::TextOverflow => Value::Overflow(match value {
                "fold" => TextOverflow::Wrap,
                "clip" => TextOverflow::Clip,
                "ellipsis" => TextOverflow::Ellipsis,
                _ => return None,
            }),
            Property::BorderTitleAlign | Property::BorderSubtitleAlign => {
                Value::Align(match value {
                    "left" => TextAlign::Start,
                    "center" => TextAlign::Center,
                    "right" => TextAlign::End,
                    _ => return None,
                })
            }
            Property::TextFlags
            | Property::BorderTitleStyle
            | Property::BorderSubtitleStyle
            | Property::LinkStyle
            | Property::LinkStyleHover => Value::TextFlags(parse_text_flags(value)?),
            Property::UnderlineColor => parse_color(value, false)?,
            Property::BorderTitleColor
            | Property::BorderTitleBackground
            | Property::BorderSubtitleColor
            | Property::BorderSubtitleBackground
            | Property::LinkColor
            | Property::LinkBackground
            | Property::LinkColorHover
            | Property::LinkBackgroundHover => parse_color(value, true)?,
            Property::BorderMerge => match value {
                "exact" => Value::BorderMerge(BorderMerge::Exact),
                "fuzzy" => Value::BorderMerge(BorderMerge::Fuzzy),
                "replace" => Value::Initial,
                _ => return None,
            },
            Property::OutlineTop
            | Property::OutlineRight
            | Property::OutlineBottom
            | Property::OutlineLeft
            | Property::BorderTop
            | Property::BorderRight
            | Property::BorderBottom
            | Property::BorderLeft => parse_line_edge(value)?,
            Property::ScrollbarHorizontalSize | Property::ScrollbarVerticalSize => {
                Value::Cells(value.parse().ok()?)
            }
            Property::ScrollbarVisibility => Value::Visible(keyword(value, "visible", "hidden")?),
            Property::OverflowX | Property::OverflowY => {
                Value::ScrollOverflow(parse_scroll_overflow(value)?)
            }
            Property::ScrollbarGutter => Value::Stable(keyword(value, "stable", "auto")?),
            part if part.is_part() => parse_part_value(part, value)?,
            _ => parse_color(value, property == Property::Foreground)?,
        }
    };
    Some(vec![declaration(property, value)])
}

fn parse_pointer_shape(value: &str) -> Option<&'static str> {
    const SHAPES: [&str; 30] = [
        "alias",
        "cell",
        "copy",
        "crosshair",
        "default",
        "e-resize",
        "ew-resize",
        "grab",
        "grabbing",
        "help",
        "move",
        "n-resize",
        "ne-resize",
        "nesw-resize",
        "no-drop",
        "not-allowed",
        "ns-resize",
        "nw-resize",
        "nwse-resize",
        "pointer",
        "progress",
        "s-resize",
        "se-resize",
        "sw-resize",
        "text",
        "vertical-text",
        "w-resize",
        "wait",
        "zoom-in",
        "zoom-out",
    ];
    SHAPES.binary_search(&value).ok().map(|index| SHAPES[index])
}

fn take_layer_name(value: &str) -> Option<(&str, &str)> {
    if value.starts_with(['\'', '"']) {
        let end = quoted_end(value, 0)?;
        let (quoted, rest) = value.split_at(end);
        let name = &quoted[1..quoted.len() - 1];
        (!name.is_empty() && (rest.is_empty() || rest.starts_with(char::is_whitespace)))
            .then_some((name, rest))
    } else {
        let end = value.find(char::is_whitespace).unwrap_or(value.len());
        let (name, rest) = value.split_at(end);
        is_identifier(name).then_some((name, rest))
    }
}

fn parse_shadow(value: &str) -> Option<Value> {
    if value == "none" {
        return Some(Value::Initial);
    }
    let (x, tail) = value.split_once(char::is_whitespace)?;
    let (y, tail) = tail.trim_start().split_once(char::is_whitespace)?;
    let tail = tail.trim_start();
    let (glyph, color) = if tail.starts_with(['\'', '"']) {
        let end = quoted_end(tail, 0)?;
        let glyph = &tail[1..end - 1];
        if !narrow_glyph(glyph) {
            return None;
        }
        (Some(glyph.to_owned()), tail[end..].trim_start())
    } else {
        (None, tail)
    };
    Some(Value::Shadow(
        x.parse().ok()?,
        y.parse().ok()?,
        glyph,
        Box::new(parse_color(color, false)?),
    ))
}

fn parse_scroll_overflow(value: &str) -> Option<ScrollbarVisibility> {
    match value {
        "hidden" => Some(ScrollbarVisibility::Hidden),
        "auto" => Some(ScrollbarVisibility::Auto),
        "scroll" => Some(ScrollbarVisibility::Always),
        _ => None,
    }
}

fn parse_line_edge(value: &str) -> Option<Value> {
    if value == "initial" {
        return Some(Value::Initial);
    }
    if value.is_empty() {
        return None;
    }
    let mut kind = Some(LineKind::Solid);
    let mut color = None;
    let mut opacity = 1.0;
    let mut parentheses = 0usize;
    let terms = value.split(|character: char| match character {
        '(' => {
            parentheses += 1;
            false
        }
        ')' => {
            parentheses = parentheses.saturating_sub(1);
            false
        }
        _ => parentheses == 0 && character.is_whitespace(),
    });
    for term in terms.filter(|term| !term.is_empty()) {
        if matches!(term, "none" | "hidden") {
            kind = None;
        } else if let Some(line_kind) = LineKind::parse(term) {
            kind = Some(line_kind);
        } else if term.ends_with('%') {
            opacity = parse_color_percentage(term)?;
        } else if let Some(previous) = color.replace(term) {
            parse_color(previous, false)?;
        }
    }
    let color = parse_color_with_opacity(color.unwrap_or("rgb(0,255,0)"), false, opacity)?;
    Some(kind.map_or(Value::Initial, |kind| {
        Value::LineEdge(kind, Box::new(color))
    }))
}

fn parse_hatch(value: &str) -> Option<Value> {
    if value == "none" {
        return Some(Value::Initial);
    }
    let (glyph, color) = if value.starts_with(['"', '\'']) {
        let end = quoted_end(value, 0)?;
        let glyph_source = &value[1..end - 1];
        let mut glyph = String::new();
        let mut characters = glyph_source.chars();
        while let Some(character) = characters.next() {
            glyph.push(if character == '\\' {
                characters.next()?
            } else {
                character
            });
        }
        let color = &value[end..];
        if !color.starts_with(char::is_whitespace) || !narrow_glyph(&glyph) {
            return None;
        }
        (glyph, color)
    } else {
        let (preset, color) = value.split_once(char::is_whitespace)?;
        let glyph = match preset {
            "cross" => "╳",
            "horizontal" => "─",
            "left" => "╲",
            "right" => "╱",
            "vertical" => "│",
            _ => return None,
        };
        (glyph.to_owned(), color)
    };
    Some(Value::Hatch(
        glyph,
        Box::new(parse_color(color.trim(), false)?),
    ))
}

fn parse_keyline(value: &str) -> Option<Value> {
    let (head, rest) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
    let rest = rest.trim();
    let weight = match head {
        "none" if rest.is_empty() => return Some(Value::Initial),
        "thin" => Some(KeylineWeight::Thin),
        "heavy" => Some(KeylineWeight::Heavy),
        "double" => Some(KeylineWeight::Double),
        _ => None,
    };
    let (weight, color) = if let Some(weight) = weight {
        let color = if rest.is_empty() {
            Value::Color(Color::Rgb(0, 255, 0).into())
        } else {
            parse_color(rest, false)?
        };
        (weight, color)
    } else {
        (KeylineWeight::Thin, parse_color(value, false)?)
    };
    Some(Value::Keyline(weight, Box::new(color)))
}

fn parse_alignment(value: &str, horizontal: bool) -> Option<AxisAlignment> {
    match (horizontal, value) {
        (true, "left") | (false, "top") => Some(AxisAlignment::Start),
        (true, "center") | (false, "middle") => Some(AxisAlignment::Center),
        (true, "right") | (false, "bottom") => Some(AxisAlignment::End),
        _ => None,
    }
}

fn keyword(value: &str, yes: &str, no: &str) -> Option<bool> {
    if value == yes {
        Some(true)
    } else if value == no {
        Some(false)
    } else {
        None
    }
}

fn parse_part_value(property: Property, value: &str) -> Option<Value> {
    if Property::PARTS
        .iter()
        .any(|[_, _, style]| *style == property)
    {
        return Some(Value::TextFlags(parse_text_flags(value)?));
    }
    // Part colors paint inside widget text, so they must be opaque.
    match parse_color(value, false)? {
        Value::Color(color) if color.opacity == 255 => Some(Value::Color(color)),
        Value::Token(token, 255) => Some(Value::Token(token, 255)),
        _ => None,
    }
}

fn flags_from(value: Option<&Value>) -> TextFlags {
    match value {
        Some(Value::TextFlags(flags)) => *flags,
        _ => TextFlags::default(),
    }
}

fn parse_text_flags(value: &str) -> Option<TextFlags> {
    if value == "none" {
        return Some(TextFlags::NONE);
    }
    let mut flags = TextFlags::default();
    let mut words = value.split_ascii_whitespace();
    while let Some(word) = words.next() {
        let (name, enabled) = if word == "not" {
            (words.next()?, false)
        } else {
            (word, true)
        };
        match name {
            "bold" | "b" => flags.bold = Some(enabled),
            name if flags.attributes.set_flag(name, enabled) => {}
            _ => return None,
        }
    }
    Some(flags)
}

fn parse_color(value: &str, allow_auto: bool) -> Option<Value> {
    let (value, percentage) = match value.rsplit_once(char::is_whitespace) {
        Some((color, percentage)) if percentage.ends_with('%') => {
            (color.trim_end(), parse_color_percentage(percentage)?)
        }
        _ => (value, 1.0),
    };
    parse_color_with_opacity(value, allow_auto, percentage)
}

fn parse_color_percentage(value: &str) -> Option<f64> {
    let percentage = value.strip_suffix('%')?.parse::<f64>().ok()?;
    (0.0..=100.0)
        .contains(&percentage)
        .then_some(percentage / 100.0)
}

fn parse_color_with_opacity(value: &str, allow_auto: bool, percentage: f64) -> Option<Value> {
    let opacity = |alpha: f64| (alpha * percentage * 255.0).round() as u8;
    if allow_auto && value == "auto" {
        return Some(Value::AutoColor(opacity(1.0)));
    }
    if let Some(token) = value
        .strip_prefix("var(--")
        .and_then(|value| value.strip_suffix(')'))
    {
        return is_identifier(token).then(|| Value::Token(token.to_owned(), opacity(1.0)));
    }
    let value = value.to_ascii_lowercase();
    let color = match value.as_str() {
        "default" | "ansi_default" => Color::Default,
        "white" => Color::BrightWhite,
        "cyan" => Color::BrightCyan,
        value if value.starts_with("ansi_") => parse_ansi_color(&value[5..])?,
        value if value.starts_with("indexed(") => {
            let index = value[8..].strip_suffix(')')?.trim().parse().ok()?;
            Color::Indexed(index)
        }
        _ => {
            // The CSS parser also understands hex without '#'. Stylesheets require it.
            if value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            if let Some((function, _)) = value.split_once('(')
                && !matches!(function, "rgb" | "rgba" | "hsl" | "hsla")
            {
                return None;
            }
            let color = csscolorparser::parse(&value).ok()?;
            let [red, green, blue, _] = color.to_rgba8();
            return Some(Value::Color(PaintColor {
                color: Color::Rgb(red, green, blue),
                opacity: opacity(f64::from(color.a)),
                automatic: false,
            }));
        }
    };
    Some(Value::Color(PaintColor {
        opacity: opacity(1.0),
        ..color.into()
    }))
}

fn parse_ansi_color(name: &str) -> Option<Color> {
    const ANSI: [&str; 16] = [
        "black",
        "red",
        "green",
        "yellow",
        "blue",
        "magenta",
        "cyan",
        "white",
        "bright_black",
        "bright_red",
        "bright_green",
        "bright_yellow",
        "bright_blue",
        "bright_magenta",
        "bright_cyan",
        "bright_white",
    ];
    ANSI.iter()
        .position(|candidate| *candidate == name)
        .map(|index| Color::Indexed(index as u8))
}

/// Whether a fill or hatch glyph is one printable cluster of one cell under
/// the active width profile (checked when the stylesheet is applied).
fn narrow_glyph(glyph: &str) -> bool {
    crate::text::is_narrow_symbol(glyph, crate::text::active_profile())
}
