use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
};

use crate::{
    AttributedRichText, CellBuffer, Chart, ChoiceKind, Chrome, ComponentKind, Dock, DrawText,
    Drawing, DrawingStep, Grid, Layer, MarkerMode, MotionProperty, Pane, PaneMode, RichText, Size,
    Style, TransitionId, Widget,
    component::ComponentDescription,
    drawing::DrawingView,
    panes::{Panes, pane_header_column},
};

pub type Key = u64;
pub type ActionId = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub(crate) key: Key,
    pub(crate) kind: Kind,
    pub(crate) style: Option<Style>,
    pub(crate) selector_id: Option<String>,
    pub(crate) classes: Vec<String>,
    pub(crate) help: Option<String>,
    pub(crate) border_title: Option<AttributedRichText>,
    pub(crate) border_subtitle: Option<AttributedRichText>,
    pub(crate) tooltip: Option<AttributedRichText>,
    pub(crate) flow_scroll: (u16, u16),
    pub(crate) maximizable: Option<bool>,
    pub(crate) text_selection: bool,
    pub(crate) mount: crate::MountMode,
    pub(crate) item_grid: Option<crate::ItemGrid>,
    pub(crate) loading: Option<crate::LoadingCover>,
    /// Markdown paint regions for each span of a static `markdown` text node.
    pub(crate) markdown_regions: Option<std::sync::Arc<[u8]>>,
    /// Opt-in keyboard focus for a `row`, `column` or `grid` container.
    pub(crate) container_focus: Option<crate::container_focus::ContainerFocus>,
    /// Application overrides of the node's accessibility semantics.
    pub(crate) accessible: Option<Box<crate::accessibility::Accessible>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    Row(Vec<Node>),
    Column(Vec<Node>),
    Label(String),
    RichText(AttributedRichText),
    LineGauge(Box<crate::LineGauge>),
    ProgressBar(Box<crate::ProgressBar>),
    Sparkline(Box<crate::Sparkline>),
    Widget(Widget),
    MarkedChart {
        widget: Widget,
        modes: Vec<Option<MarkerMode>>,
    },
    ChartPresentation(Box<crate::ChartPresentation>),
    /// A categorical bar chart, histogram or heatmap (ABI 1.131).
    CellPlot(Box<crate::cell_plot::CellPlot>),
    /// Large block-character text (ABI 1.132).
    BigText(Box<crate::BigText>),
    /// A pie or donut chart (ABI 1.135).
    PieChart(Box<crate::PieChart>),
    Panes(Panes),
    Split(Box<crate::Split>),
    Header(crate::chrome::Header),
    Footer(crate::chrome::Footer),
    Chrome(Chrome),
    Animated {
        id: TransitionId,
        property: MotionProperty,
        child: Box<Node>,
    },
    Grid(Grid),
    Dock {
        docks: Vec<Dock>,
        content: Box<Node>,
    },
    Layers {
        base: Box<Node>,
        overlays: Vec<Layer>,
    },
    Scroll {
        content: Box<Node>,
        size: Size,
        x: u16,
        y: u16,
        scrollbars: crate::Scrollbars,
    },
    Canvas(Vec<DrawText>),
    Buffer(CellBuffer),
    /// An immediate-mode region painted by a callback at its laid-out size.
    Immediate {
        canvas: crate::immediate::ImmediateCanvas,
        size: Size,
    },
    Drawing(DrawingView),
    /// A third-party widget: a Rust `CustomWidget` or a scene-protocol
    /// widget painted with drawing commands.
    Custom(Box<crate::widget_api::CustomNode>),
    Image(Box<crate::ImageView>),
    Button {
        text: String,
        action: ActionId,
        enabled: bool,
        styled: Option<Box<AttributedRichText>>,
    },
    List(Box<crate::StructuredList>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewError {
    DuplicateKey(Key),
    TooDeep,
    TooManyMounts,
    InvalidGrid,
    InvalidTextTarget,
    InvalidWidget(Key),
    UnknownComponent(Key),
    QueryNoMatch,
    QueryKind {
        key: Key,
        expected: ComponentKind,
        actual: ComponentKind,
    },
    UnsupportedProperty(Key),
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateKey(key) => write!(f, "duplicate node key {key}"),
            Self::TooDeep => f.write_str("view exceeds the supported nesting depth"),
            Self::UnknownComponent(key) => write!(f, "component {key} is not mounted"),
            Self::QueryNoMatch => f.write_str("no mounted component matches the selector"),
            Self::QueryKind {
                key,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "query matched {} component {key}, expected {}",
                    actual.as_str(),
                    expected.as_str()
                )
            }
            Self::UnsupportedProperty(key) => {
                write!(f, "component {key} does not support this property")
            }
            Self::InvalidWidget(key) => {
                write!(f, "invalid widget configuration at component {key}")
            }
            Self::InvalidTextTarget => f.write_str("invalid text navigation target or viewport"),
            Self::InvalidGrid => f.write_str("grid children must fit defined rows and columns"),
            Self::TooManyMounts => f.write_str("component generation identifiers exhausted"),
        }
    }
}

impl Error for ViewError {}

/// The retained nodes presented while a component is maximized.
pub(crate) struct MaximizedView<'a> {
    /// The displayed path from the root to the maximized component.
    pub(crate) path: Vec<&'a Node>,
    /// Footer chrome kept at the bottom edge with its ancestors.
    pub(crate) footers: Vec<(Vec<&'a Node>, &'a Node)>,
}

pub(crate) struct ValidatedView {
    pub(crate) buttons: Vec<(Key, ActionId)>,
    pub(crate) components: Vec<ComponentDescription>,
}

impl Node {
    pub fn row(key: Key, children: Vec<Node>) -> Self {
        Self::new(key, Kind::Row(children))
    }

    pub fn column(key: Key, children: Vec<Node>) -> Self {
        Self::new(key, Kind::Column(children))
    }

    pub fn label(key: Key, text: impl Into<String>) -> Self {
        Self::new(key, Kind::Label(text.into()))
    }

    pub fn rich_text(key: Key, text: RichText) -> Self {
        Self::attributed_text(key, text.into())
    }

    pub fn attributed_text(key: Key, text: AttributedRichText) -> Self {
        Self::new(key, Kind::RichText(text))
    }

    pub fn line_gauge(key: Key, gauge: crate::LineGauge) -> Self {
        Self::new(key, Kind::LineGauge(Box::new(gauge)))
    }

    /// A one-row progress presentation with optional gradient and status slots.
    pub fn progress_bar(key: Key, bar: crate::ProgressBar) -> Self {
        Self::new(key, Kind::ProgressBar(Box::new(bar)))
    }

    pub fn sparkline(key: Key, plot: crate::Sparkline) -> Self {
        Self::new(key, Kind::Sparkline(Box::new(plot)))
    }

    pub fn animated(key: Key, id: TransitionId, property: MotionProperty, child: Node) -> Self {
        Self::new(
            key,
            Kind::Animated {
                id,
                property,
                child: Box::new(child),
            },
        )
    }

    /// An oriented rule. Horizontal rules use one row and the allocated
    /// width; vertical rules use one column and the allocated height.
    pub fn rule(key: Key, rule: crate::Rule) -> Self {
        Self::new(key, Kind::Chrome(Chrome::Rule(rule)))
    }

    /// Large digits that display and retain a formatted string, such as
    /// `0012.5%`. Unsupported graphemes are painted literally on the bottom
    /// row. Strings with control characters are rejected when submitted.
    pub fn formatted_digits(key: Key, text: impl Into<String>) -> Self {
        Self::new(key, Kind::Chrome(Chrome::FormattedDigits(text.into())))
    }

    /// A standalone loading indicator. Five dots animate on the session clock
    /// at the center of the clipped content box; reduced motion shows a static
    /// `Loading...` label instead.
    pub fn loading_indicator(key: Key) -> Self {
        Self::new(key, Kind::Chrome(Chrome::LoadingIndicator))
    }

    pub fn chrome(key: Key, chrome: Chrome) -> Self {
        match chrome {
            Chrome::Header => Self::header(key, crate::HeaderOptions::default()),
            Chrome::Footer => Self::footer(key, crate::FooterOptions::default()),
            _ => Self::new(key, Kind::Chrome(chrome)),
        }
    }

    pub fn header(key: Key, options: crate::HeaderOptions) -> Self {
        Self::header_with_action(key, options, None)
    }

    pub fn header_with_action(
        key: Key,
        options: crate::HeaderOptions,
        action: impl Into<Option<crate::HeaderAction>>,
    ) -> Self {
        Self::new(
            key,
            Kind::Header(crate::chrome::Header {
                options,
                tall: options.tall,
                action: action.into(),
                styles: None,
                submitted_clock: None,
                clock: None,
            }),
        )
    }

    /// Opt in to styled header title and subtitle runs. The text keeps its inheritance.
    pub fn with_header_title_styles(
        mut self,
        styles: impl Into<Option<crate::HeaderTitleStyles>>,
    ) -> Self {
        if let Kind::Header(header) = &mut self.kind {
            header.styles = styles.into();
        }
        self
    }

    /// Reserve a right-hand clock slot on a header. Has no effect on other nodes.
    pub fn with_header_clock(mut self, clock: impl Into<Option<crate::HeaderClock>>) -> Self {
        if let Kind::Header(header) = &mut self.kind {
            header.submitted_clock = clock.into();
            header.clock = header.submitted_clock.clone();
        }
        self
    }

    pub fn footer(key: Key, options: crate::FooterOptions) -> Self {
        Self::footer_with_presentation(key, options, crate::FooterPresentation::default())
    }

    pub fn footer_with_presentation(
        key: Key,
        options: crate::FooterOptions,
        presentation: crate::FooterPresentation,
    ) -> Self {
        Self::footer_with_groups(key, options, presentation, Vec::new())
    }

    pub fn footer_with_groups(
        key: Key,
        options: crate::FooterOptions,
        presentation: crate::FooterPresentation,
        groups: Vec<crate::FooterGroup>,
    ) -> Self {
        Self::new(
            key,
            Kind::Footer(crate::chrome::Footer {
                options,
                presentation,
                groups,
                palette: None,
                hint_styles: None,
                motion: None,
            }),
        )
    }

    pub fn with_footer_palette(mut self, palette: impl Into<Option<crate::FooterPalette>>) -> Self {
        if let Kind::Footer(footer) = &mut self.kind {
            footer.palette = palette.into();
        }
        self
    }

    /// Opt in to independent shortcut and description styles and padding.
    pub fn with_footer_hint_styles(
        mut self,
        styles: impl Into<Option<crate::FooterHintStyles>>,
    ) -> Self {
        if let Kind::Footer(footer) = &mut self.kind {
            footer.hint_styles = styles.into();
        }
        self
    }

    pub fn panes(key: Key, mode: PaneMode, items: Vec<Pane>, active: Option<Key>) -> Self {
        Self::new(key, Kind::Panes(Panes::new(mode, items, active)))
    }

    /// Build a content switcher that can display no child.
    pub fn switcher_allowing_empty(key: Key, items: Vec<Pane>, active: Option<Key>) -> Self {
        let mut panes = Panes::new(PaneMode::Switcher, items, active);
        panes.allow_empty_selection = true;
        panes.active = active;
        Self::new(key, Kind::Panes(panes))
    }

    /// Configure the header symbols of a collapsible pane node.
    pub fn with_collapsible_symbols(mut self, symbols: crate::CollapsibleSymbols) -> Self {
        if let Kind::Panes(panes) = &mut self.kind {
            panes.collapsible_symbols = Some(symbols);
        }
        self
    }

    /// Add an animated indicator row beneath a tab strip and center the active tab
    /// when the labels are wider than the strip. Other pane modes reject a track.
    pub fn with_tab_track(mut self, track: crate::TabTrack) -> Self {
        if let Kind::Panes(panes) = &mut self.kind {
            panes.tab_track = Some(track);
        }
        self
    }

    pub fn tabs_with_strip(
        key: Key,
        items: Vec<Pane>,
        active: Option<Key>,
        strip: crate::TabStrip,
    ) -> Self {
        let mut panes = Panes::new(PaneMode::Tabs, items, active);
        panes.tab_strip = strip;
        Self::new(key, Kind::Panes(panes))
    }

    /// Mount a list whose keyed items own measured content.
    pub fn structured_list(key: Key, list: crate::StructuredList) -> Self {
        Self::new(key, Kind::List(Box::new(list)))
    }

    pub fn widget(key: Key, widget: Widget) -> Self {
        Self::new(key, Kind::Widget(widget))
    }

    pub fn button(key: Key, text: impl Into<String>, action: ActionId) -> Self {
        Self::new(
            key,
            Kind::Button {
                text: text.into(),
                action,
                enabled: true,
                styled: None,
            },
        )
    }

    pub fn grid(key: Key, grid: Grid) -> Self {
        Self::new(key, Kind::Grid(grid))
    }

    pub fn dock(key: Key, docks: Vec<Dock>, content: Node) -> Self {
        Self::new(
            key,
            Kind::Dock {
                docks,
                content: Box::new(content),
            },
        )
    }

    pub fn layers(key: Key, base: Node, overlays: Vec<Layer>) -> Self {
        Self::new(
            key,
            Kind::Layers {
                base: Box::new(base),
                overlays,
            },
        )
    }

    pub fn scroll(key: Key, size: Size, x: u16, y: u16, content: Node) -> Self {
        Self::scroll_with_scrollbars(key, size, x, y, content, crate::Scrollbars::default())
    }

    pub fn scroll_with_scrollbars(
        key: Key,
        size: Size,
        x: u16,
        y: u16,
        content: Node,
        scrollbars: crate::Scrollbars,
    ) -> Self {
        Self::new(
            key,
            Kind::Scroll {
                content: Box::new(content),
                size,
                x,
                y,
                scrollbars,
            },
        )
    }

    /// Mount a logical buffer as a custom drawable node.
    pub fn cell_buffer(key: Key, buffer: CellBuffer) -> Self {
        Self::new(key, Kind::Buffer(buffer))
    }

    /// Build a custom drawable node using a stateless painter or captured application state.
    pub fn custom(
        key: Key,
        size: Size,
        paint: impl FnOnce(&mut CellBuffer),
    ) -> Result<Self, crate::Error> {
        let mut buffer = CellBuffer::new(size).ok_or(crate::Error::InvalidSize)?;
        paint(&mut buffer);
        Ok(Self::cell_buffer(key, buffer))
    }

    pub fn drawing(key: Key, drawing: Drawing) -> Self {
        Self::new(key, Kind::Drawing(drawing.into()))
    }

    /// Show a raster image that fits the node's laid-out area.
    pub fn image(key: Key, image: crate::ImageView) -> Self {
        Self::new(key, Kind::Image(Box::new(image)))
    }

    /// Draw cell commands and marker batches in their supplied order.
    pub fn drawing_with_steps(key: Key, size: Size, steps: Vec<DrawingStep>) -> Self {
        Self::new(
            key,
            Kind::Drawing(DrawingView {
                columns: size.columns,
                rows: size.rows,
                steps,
            }),
        )
    }

    /// Apply the given named markers to chart series in dataset order.
    pub fn chart_with_markers(key: Key, chart: Chart, modes: Vec<Option<MarkerMode>>) -> Self {
        Self::new(
            key,
            Kind::MarkedChart {
                widget: Widget::chart(chart),
                modes,
            },
        )
    }

    /// Draw a chart with measured ticks, an overlay legend and fractional datasets.
    pub fn chart_presentation(key: Key, chart: crate::ChartPresentation) -> Self {
        Self::new(key, Kind::ChartPresentation(Box::new(chart)))
    }

    /// Draw grouped, stacked or 100% stacked bars by category.
    pub fn bar_chart(key: Key, chart: crate::BarChart) -> Self {
        Self::new(
            key,
            Kind::CellPlot(Box::new(crate::cell_plot::CellPlot::Bars(chart))),
        )
    }

    /// Bin raw samples and draw them as adjacent bars.
    pub fn histogram(key: Key, histogram: crate::Histogram) -> Self {
        Self::new(
            key,
            Kind::CellPlot(Box::new(crate::cell_plot::CellPlot::Histogram(histogram))),
        )
    }

    /// Draw a grid of values through a sequential color scale.
    pub fn heatmap(key: Key, heatmap: crate::Heatmap) -> Self {
        Self::new(
            key,
            Kind::CellPlot(Box::new(crate::cell_plot::CellPlot::Heatmap(heatmap))),
        )
    }

    /// Draw short text, such as a clock or a headline number, as large
    /// block-character glyphs that fall back to plain text when too small.
    pub fn big_text(key: Key, text: crate::BigText) -> Self {
        Self::new(key, Kind::BigText(Box::new(text)))
    }

    /// Draw a focusable chart presentation with a crosshair, tooltip, zoom
    /// and pan. See [`crate::ChartInteraction`].
    pub fn interactive_chart(
        key: Key,
        chart: crate::ChartPresentation,
        interaction: crate::ChartInteraction,
    ) -> Self {
        Self::widget(key, Widget::interactive_chart(chart, interaction))
    }

    /// Draw a pie or donut chart with a legend of percentages.
    pub fn pie_chart(key: Key, chart: crate::PieChart) -> Self {
        Self::new(key, Kind::PieChart(Box::new(chart)))
    }

    pub fn canvas(key: Key, commands: Vec<DrawText>) -> Self {
        Self::new(key, Kind::Canvas(commands))
    }

    /// Paint an attributed label on a button instead of its plain text.
    /// Explicit inline actions in the label report text activation on a completed click.
    pub fn with_styled_label(mut self, label: AttributedRichText) -> Self {
        if let Kind::Button { styled, .. } = &mut self.kind {
            *styled = Some(Box::new(label));
        }
        self
    }

    /// Paint an attributed caption for the pane with `pane` as its node key.
    /// A collapsible title wraps its rows; a tab paints its first line in a
    /// slot as wide as its widest line.
    pub fn with_pane_styled_label(mut self, pane: Key, label: AttributedRichText) -> Self {
        if let Kind::Panes(panes) = &mut self.kind {
            panes.styled_labels.insert(pane, label);
        }
        self
    }

    /// Disable a button, or a focusable container (see [`Node::focusable`]),
    /// which then leaves the focus order and matches `:disabled`.
    pub fn disabled(mut self) -> Self {
        if let Kind::Button { enabled, .. } = &mut self.kind {
            *enabled = false;
        }
        if let Some(focus) = &mut self.container_focus {
            focus.enabled = false;
        }
        self
    }

    pub fn styled(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }

    pub fn identified(mut self, id: impl Into<String>) -> Self {
        self.selector_id = Some(id.into());
        self
    }

    pub fn class(mut self, class: impl Into<String>) -> Self {
        self.classes.push(class.into());
        self
    }

    /// Set the Markdown help shown when this node or an eligible descendant has focus.
    pub fn with_help(mut self, markdown: impl Into<String>) -> Self {
        self.help = Some(markdown.into());
        self
    }

    /// Allow or forbid maximizing this component. By default, focusable
    /// components other than scroll containers and focusable layout
    /// containers may be maximized.
    pub fn maximizable(mut self, allowed: bool) -> Self {
        self.maximizable = Some(allowed);
        self
    }

    /// Start each new mounted generation of this component behind a loading
    /// cover. A retained generation keeps its current loading state; use
    /// [`crate::Session::set_loading`] to change it.
    pub fn with_loading(mut self, cover: crate::LoadingCover) -> Self {
        self.loading = Some(cover);
        self
    }

    /// Allow pointer selection of a label's, rich text's or digits display's
    /// source text.
    /// A selection can span successive selectable nodes on the same screen.
    /// Submitting this on any other kind of node is rejected.
    pub fn with_text_selection(mut self, enabled: bool) -> Self {
        self.text_selection = enabled;
        self
    }

    /// The source text that a pointer selection covers, when this node opted in.
    pub(crate) fn selectable_text(&self) -> Option<std::borrow::Cow<'_, str>> {
        if !self.text_selection {
            return None;
        }
        match &self.kind {
            Kind::Label(text) => Some(text.as_str().into()),
            Kind::RichText(text) => match text.as_text().spans.as_slice() {
                [span] => Some(span.text.as_str().into()),
                spans => Some(
                    spans
                        .iter()
                        .map(|span| span.text.as_str())
                        .collect::<String>()
                        .into(),
                ),
            },
            Kind::Chrome(Chrome::Digits(value)) => Some(value.to_string().into()),
            Kind::Chrome(Chrome::FormattedDigits(text)) => Some(text.as_str().into()),
            _ => None,
        }
    }

    /// Draw a single line of rich text on the top border edge.
    pub fn with_border_title(self, title: RichText) -> Self {
        self.with_attributed_border_title(title.into())
    }

    pub fn with_attributed_border_title(mut self, title: AttributedRichText) -> Self {
        self.border_title = Some(title);
        self
    }

    /// Draw a single line of rich text on the bottom border edge.
    pub fn with_border_subtitle(self, subtitle: RichText) -> Self {
        self.with_attributed_border_subtitle(subtitle.into())
    }

    pub fn with_attributed_border_subtitle(mut self, subtitle: AttributedRichText) -> Self {
        self.border_subtitle = Some(subtitle);
        self
    }

    /// Show styled content in an automatic tooltip after the pointer dwells over this
    /// component or a descendant without content of its own.
    /// Override the node's accessibility semantics: its role, name,
    /// description, value text, live politeness and relationships, or hide
    /// a decorative node and its subtree. Rendering is unchanged.
    pub fn with_accessible(mut self, accessible: crate::accessibility::Accessible) -> Self {
        self.accessible = Some(Box::new(accessible));
        self
    }

    /// The node's accessibility override, if any.
    pub fn accessible(&self) -> Option<&crate::accessibility::Accessible> {
        self.accessible.as_deref()
    }

    pub fn with_tooltip(mut self, tooltip: impl Into<AttributedRichText>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub(crate) fn new(key: Key, kind: Kind) -> Self {
        Self {
            key,
            kind,
            style: None,
            selector_id: None,
            classes: Vec::new(),
            help: None,
            border_title: None,
            border_subtitle: None,
            tooltip: None,
            flow_scroll: (0, 0),
            maximizable: None,
            text_selection: false,
            mount: crate::MountMode::Immediate,
            item_grid: None,
            loading: None,
            markdown_regions: None,
            container_focus: None,
            accessible: None,
        }
    }

    /// Carry Markdown paint regions beside an attributed text node's spans so
    /// the Markdown parts can style it.
    pub(crate) fn with_markdown_regions(mut self, regions: Vec<u8>) -> Self {
        if matches!(self.kind, Kind::RichText(_)) && regions.iter().any(|&region| region != 0) {
            self.markdown_regions = Some(regions.into());
        }
        self
    }

    pub(crate) fn validate(&self) -> Result<ValidatedView, ViewError> {
        let mut keys = HashSet::new();
        let mut buttons = Vec::new();
        let mut components = Vec::new();
        if self.mount == crate::MountMode::Deferred {
            return Err(ViewError::UnsupportedProperty(self.key));
        }
        let mut related = Vec::new();
        let mut pending = vec![(self, None, 0)];
        while let Some((node, parent, depth)) = pending.pop() {
            if depth >= 128 {
                return Err(ViewError::TooDeep);
            }
            if let Some(accessible) = &node.accessible {
                related.extend(accessible.related());
            }
            if !keys.insert(node.key) {
                return Err(ViewError::DuplicateKey(node.key));
            }
            if node.text_selection
                && !matches!(
                    node.kind,
                    Kind::Label(_)
                        | Kind::RichText(_)
                        | Kind::Chrome(Chrome::Digits(_) | Chrome::FormattedDigits(_))
                )
            {
                return Err(ViewError::UnsupportedProperty(node.key));
            }
            node.validate_mount()?;
            node.validate_item_grid()?;
            node.validate_container_focus()?;
            node.validate_custom()?;
            if let Some(crate::LoadingCover::Custom(cover)) = &node.loading {
                crate::loading::validate_cover(cover)?;
            }
            components.push(ComponentDescription {
                key: node.key,
                parent,
                kind: node.component_kind(),
            });
            match &node.kind {
                Kind::Row(children) | Kind::Column(children) => {
                    pending.extend(
                        children
                            .iter()
                            .rev()
                            .map(|child| (child, Some(node.key), depth + 1)),
                    );
                }
                Kind::Grid(grid) => {
                    if grid.columns.is_empty()
                        || grid.rows.is_empty()
                        || grid.children.iter().any(|item| {
                            item.column_span == 0
                                || item.row_span == 0
                                || usize::from(item.column) + usize::from(item.column_span)
                                    > grid.columns.len()
                                || usize::from(item.row) + usize::from(item.row_span)
                                    > grid.rows.len()
                        })
                    {
                        return Err(ViewError::InvalidGrid);
                    }
                    pending.extend(
                        grid.children
                            .iter()
                            .rev()
                            .map(|item| (&item.node, Some(node.key), depth + 1)),
                    );
                }
                Kind::Dock { docks, content } => {
                    pending.push((content, Some(node.key), depth + 1));
                    pending.extend(
                        docks
                            .iter()
                            .rev()
                            .map(|dock| (&dock.node, Some(node.key), depth + 1)),
                    );
                }
                Kind::Layers { base, overlays } => {
                    pending.extend(
                        overlays
                            .iter()
                            .rev()
                            .map(|layer| (&layer.node, Some(node.key), depth + 1)),
                    );
                    pending.push((base, Some(node.key), depth + 1));
                }
                Kind::Scroll { content, .. } => pending.push((content, Some(node.key), depth + 1)),
                Kind::List(list) => {
                    if !list.valid() {
                        return Err(ViewError::InvalidWidget(node.key));
                    }
                    pending.extend(
                        list.items
                            .iter()
                            .rev()
                            .map(|item| (&item.node, Some(node.key), depth + 1)),
                    );
                }
                Kind::Drawing(drawing) if !drawing.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Image(image) if !image.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Animated { child, .. } => pending.push((child, Some(node.key), depth + 1)),
                Kind::Panes(panes) => {
                    if !panes.valid() {
                        return Err(ViewError::InvalidWidget(node.key));
                    }
                    pending.extend(
                        panes
                            .items
                            .iter()
                            .rev()
                            .map(|pane| (&pane.node, Some(node.key), depth + 1)),
                    );
                }
                Kind::Split(split) => {
                    if !split.valid() {
                        return Err(ViewError::InvalidWidget(node.key));
                    }
                    pending.extend(
                        split
                            .panes
                            .iter()
                            .rev()
                            .map(|pane| (&pane.node, Some(node.key), depth + 1)),
                    );
                }
                Kind::Widget(widget) if !widget.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Button {
                    styled: Some(label),
                    ..
                } if !crate::label::valid(label) => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::MarkedChart {
                    widget: Widget::Chart(chart),
                    modes,
                } if !chart.valid() || !chart.valid_marker_modes(modes) => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Footer(footer) if !footer.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::LineGauge(gauge) if !gauge.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::ProgressBar(bar) if !bar.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Sparkline(plot) if !plot.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::ChartPresentation(chart) if !chart.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::CellPlot(plot) if !plot.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::BigText(text) if !text.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::PieChart(chart) if !chart.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Header(header)
                    if header.action.as_ref().is_some_and(|action| !action.valid()) =>
                {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Chrome(Chrome::FormattedDigits(text))
                    if !crate::structural::valid_digits_text(text) =>
                {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Button {
                    action,
                    enabled: true,
                    ..
                } => buttons.push((node.key, *action)),
                _ => {}
            }
        }
        // Accessibility relationships name components of the same view.
        if let Some(&missing) = related.iter().find(|key| !keys.contains(key)) {
            return Err(ViewError::UnknownComponent(missing));
        }
        Ok(ValidatedView {
            buttons,
            components,
        })
    }

    pub(crate) fn visit_children<'a>(&'a self, mut visit: impl FnMut(&'a Node)) {
        match &self.kind {
            Kind::Row(children) | Kind::Column(children) => children.iter().for_each(visit),
            Kind::Grid(grid) => grid.children.iter().for_each(|item| visit(&item.node)),
            Kind::Dock { docks, content } => {
                docks.iter().for_each(|dock| visit(&dock.node));
                visit(content);
            }
            Kind::Layers { base, overlays } => {
                visit(base);
                overlays.iter().for_each(|layer| visit(&layer.node));
            }
            Kind::Scroll { content, .. } => visit(content),
            Kind::Animated { child, .. } => visit(child),
            Kind::Panes(panes) => panes.items.iter().for_each(|pane| visit(&pane.node)),
            Kind::Split(split) => split.panes.iter().for_each(|pane| visit(&pane.node)),
            Kind::List(list) => list.items.iter().for_each(|item| visit(&item.node)),
            _ => {}
        }
    }

    pub(crate) fn visit_displayed_children<'a>(&'a self, mut visit: impl FnMut(&'a Node)) {
        if let Kind::Panes(panes) = &self.kind {
            if let Some(child) = panes.child() {
                visit(child);
            }
        } else if let Kind::Split(split) = &self.kind {
            split
                .panes
                .iter()
                .zip(&split.collapsed)
                .filter(|(_, collapsed)| !**collapsed)
                .for_each(|(pane, _)| visit(&pane.node));
        } else {
            self.visit_children(visit);
        }
    }

    pub(crate) fn has_displayed_children(&self) -> bool {
        let mut has_children = false;
        self.visit_displayed_children(|_| has_children = true);
        has_children
    }

    pub(crate) fn disabled_for_style(&self) -> bool {
        if self.container_focus.is_some_and(|focus| !focus.enabled) {
            return true;
        }
        match &self.kind {
            Kind::Button { enabled, .. } => !enabled,
            Kind::Widget(Widget::Choice(choice)) => {
                (matches!(choice.kind(), ChoiceKind::Checkbox | ChoiceKind::Switch)
                    || choice.radio_mode() == crate::RadioMode::Standalone)
                    && !choice.enabled()
            }
            _ => false,
        }
    }

    pub(crate) fn can_focus_for_style(&self, text_recipient: bool) -> bool {
        if self.focusable_container() {
            return true;
        }
        match &self.kind {
            Kind::Button { .. } | Kind::Scroll { .. } | Kind::List(_) => true,
            Kind::Split(split) => split.focusable(),
            Kind::Widget(widget) => widget.supports_focus(),
            _ => text_recipient || self.has_text_targets() || self.has_pane_header(),
        }
    }

    pub(crate) fn visible(&self, key: Key) -> bool {
        if self.key == key {
            return true;
        }
        let mut visible = false;
        self.visit_displayed_children(|child| visible |= !visible && child.visible(key));
        visible
    }

    pub(crate) fn has_pane_header(&self) -> bool {
        matches!(&self.kind, Kind::Panes(panes) if panes.has_header())
    }

    pub(crate) fn has_text_targets(&self) -> bool {
        match &self.kind {
            Kind::RichText(text) => text
                .as_text()
                .spans
                .iter()
                .any(|span| span.target.is_some()),
            Kind::Widget(Widget::Markdown(view)) => view.has_links(),
            _ => false,
        }
    }

    pub(crate) fn default_pointer_shape(
        &self,
        frame: &crate::Frame,
        routing: &crate::routing::Routing,
        cell: Option<(u16, u16)>,
    ) -> Option<&'static str> {
        match &self.kind {
            Kind::Header(header) if header.options.expand_on_click => Some("pointer"),
            Kind::Button { enabled, .. } => Some(if *enabled { "pointer" } else { "not-allowed" }),
            Kind::Widget(Widget::Editor(_)) => {
                // Rows of an open suggestion menu accept on click.
                let over_menu = cell.is_some_and(|(column, row)| {
                    frame.select_menu().is_some_and(|menu| {
                        menu.key == self.key
                            && menu.clip.contains(i32::from(column), i32::from(row))
                    })
                });
                Some(if over_menu { "pointer" } else { "text" })
            }
            Kind::Panes(panes) => {
                let (column, row) = cell?;
                let x = pane_header_column(frame, self.key, panes, column, row)?;
                panes.click(x).map(|_| "pointer")
            }
            Kind::Split(split) => {
                crate::split::pointer_shape(split, self.key, frame, routing, cell)
            }
            Kind::Widget(Widget::Choice(choice)) => {
                let (column, row) = cell?;
                if let Some(menu) = frame.select_menu().filter(|menu| menu.key == self.key)
                    && menu.clip.contains(i32::from(column), i32::from(row))
                {
                    let items = menu.items.intersection(menu.clip);
                    if !items.contains(i32::from(column), i32::from(row)) {
                        return None;
                    }
                    let row = u16::try_from(i32::from(row) - menu.items.y).ok()?;
                    return choice
                        .menu_row_enabled(row, menu.items.height)
                        .map(|enabled| if enabled { "pointer" } else { "not-allowed" });
                }
                let geometry = frame.widget_geometry(self.key)?;
                if !geometry.clip.contains(i32::from(column), i32::from(row)) {
                    return None;
                }
                let row = u16::try_from(i32::from(row) - geometry.bounds.y).ok()?;
                choice.pointer_shape(row, geometry.bounds.height)
            }
            Kind::RichText(_)
            | Kind::Widget(Widget::Markdown(_))
            | Kind::Header(_)
            | Kind::Footer(_) => {
                let (column, row) = cell?;
                frame
                    .text_target(column, row)
                    .filter(|(owner, _)| *owner == self.key)
                    .map(|_| "pointer")
            }
            _ => None,
        }
    }

    pub(crate) fn find(&self, key: Key) -> Option<&Node> {
        if self.key == key {
            return Some(self);
        }
        let mut found = None;
        self.visit_children(|child| {
            if found.is_none() {
                found = child.find(key);
            }
        });
        found
    }

    /// The displayed path to a maximized component and the footer chrome
    /// that its ancestors keep available, outermost first.
    pub(crate) fn maximized_view(&self, key: Key) -> Option<MaximizedView<'_>> {
        let mut path = Vec::new();
        if !self.find_displayed_path(key, &mut path) {
            return None;
        }
        let mut footers = Vec::new();
        for depth in 0..path.len() - 1 {
            let next = path[depth + 1].key;
            let mut siblings = Vec::new();
            path[depth].visit_displayed_children(|child| {
                if child.key != next && matches!(child.kind, Kind::Footer(_)) {
                    siblings.push(child);
                }
            });
            // The last footer in tree order takes the bottom edge.
            for footer in siblings.into_iter().rev() {
                footers.push((path[..=depth].to_vec(), footer));
            }
        }
        Some(MaximizedView { path, footers })
    }

    pub(crate) fn find_displayed_path<'a>(&'a self, key: Key, path: &mut Vec<&'a Node>) -> bool {
        path.push(self);
        let mut found = self.key == key;
        if !found {
            self.visit_displayed_children(|child| {
                found = found || child.find_displayed_path(key, path);
            });
        }
        if !found {
            path.pop();
        }
        found
    }

    pub(crate) fn retain_widgets(&mut self, previous: &Node) {
        fn index<'a>(root: &'a Node, nodes: &mut HashMap<Key, &'a Node>) {
            if matches!(
                root.kind,
                Kind::Widget(_)
                    | Kind::Panes(_)
                    | Kind::Split(_)
                    | Kind::Header(_)
                    | Kind::Footer(_)
                    | Kind::ProgressBar(_)
                    | Kind::List(_)
            ) || root.flow_scroll != (0, 0)
            {
                nodes.insert(root.key, root);
            }
            root.visit_children(|child| index(child, nodes));
        }
        fn restore(root: &mut Node, nodes: &HashMap<Key, &Node>) {
            let previous = nodes.get(&root.key).copied();
            match (&mut root.kind, previous.map(|node| &node.kind)) {
                (Kind::Widget(new), Some(Kind::Widget(old))) => new.retain(old),
                (Kind::Panes(new), Some(Kind::Panes(old))) => new.retain(old),
                (Kind::Split(new), Some(Kind::Split(old))) => new.retain(old),
                (Kind::List(new), Some(Kind::List(old))) => new.retain(old),
                (Kind::ProgressBar(new), Some(Kind::ProgressBar(old))) => new.retain(old),
                (Kind::Header(new), Some(Kind::Header(old))) => {
                    if new.options == old.options {
                        new.tall = old.tall;
                    }
                    if new.submitted_clock == old.submitted_clock {
                        new.clock = old.clock.clone();
                    }
                }
                (Kind::Footer(new), Some(Kind::Footer(old))) => {
                    root.flow_scroll = previous.map_or((0, 0), |node| node.flow_scroll);
                    if new.options == old.options
                        && new.presentation == old.presentation
                        && new.groups == old.groups
                        && new.palette == old.palette
                        && new.hint_styles == old.hint_styles
                    {
                        new.motion = old.motion;
                    }
                }
                (Kind::Row(_), Some(Kind::Row(_))) | (Kind::Column(_), Some(Kind::Column(_))) => {
                    root.flow_scroll = previous.map_or((0, 0), |node| node.flow_scroll);
                }
                _ => {}
            }
            root.visit_children_mut(|child| restore(child, nodes));
        }
        let mut nodes = HashMap::new();
        index(previous, &mut nodes);
        if !nodes.is_empty() {
            restore(self, &nodes);
        }
    }

    /// Sample every progress bar's current value for its ETA estimate.
    pub(crate) fn observe_progress(&mut self, now: std::time::Duration) {
        if let Kind::ProgressBar(bar) = &mut self.kind {
            bar.observe(now);
        }
        self.visit_children_mut(|child| child.observe_progress(now));
    }

    /// Open the declared branches of mounted trees and collect the directory
    /// requests that expansion issued, in traversal order.
    pub(crate) fn open_initial_trees(
        &mut self,
        ticket: &mut u64,
        requests: &mut Vec<(Key, crate::WidgetOutcome)>,
    ) {
        if let Kind::Widget(crate::Widget::Tree(tree)) = &mut self.kind {
            let key = self.key;
            requests.extend(
                tree.open_initial(ticket)
                    .into_iter()
                    .map(|outcome| (key, outcome)),
            );
        }
        self.visit_children_mut(|child| child.open_initial_trees(ticket, requests));
    }

    pub(crate) fn visit_children_mut(&mut self, mut visit: impl FnMut(&mut Node)) {
        match &mut self.kind {
            Kind::Row(children) | Kind::Column(children) => children.iter_mut().for_each(visit),
            Kind::Grid(grid) => grid
                .children
                .iter_mut()
                .for_each(|item| visit(&mut item.node)),
            Kind::Dock { docks, content } => {
                docks.iter_mut().for_each(|dock| visit(&mut dock.node));
                visit(content);
            }
            Kind::Layers { base, overlays } => {
                visit(base);
                overlays.iter_mut().for_each(|layer| visit(&mut layer.node));
            }
            Kind::Scroll { content, .. } => visit(content),
            Kind::Animated { child, .. } => visit(child),
            Kind::Panes(panes) => panes
                .items
                .iter_mut()
                .for_each(|pane| visit(&mut pane.node)),
            Kind::Split(split) => split
                .panes
                .iter_mut()
                .for_each(|pane| visit(&mut pane.node)),
            Kind::List(list) => list.items.iter_mut().for_each(|item| visit(&mut item.node)),
            _ => {}
        }
    }

    pub(crate) fn find_mut(&mut self, key: Key) -> Option<&mut Node> {
        if self.key == key {
            return Some(self);
        }
        match &mut self.kind {
            Kind::Row(children) | Kind::Column(children) => {
                children.iter_mut().find_map(|node| node.find_mut(key))
            }
            Kind::Grid(grid) => grid
                .children
                .iter_mut()
                .find_map(|item| item.node.find_mut(key)),
            Kind::Dock { docks, content } => docks
                .iter_mut()
                .find_map(|dock| dock.node.find_mut(key))
                .or_else(|| content.find_mut(key)),
            Kind::Layers { base, overlays } => base.find_mut(key).or_else(|| {
                overlays
                    .iter_mut()
                    .find_map(|layer| layer.node.find_mut(key))
            }),
            Kind::Scroll { content, .. } => content.find_mut(key),
            Kind::Animated { child, .. } => child.find_mut(key),
            Kind::Panes(panes) => panes
                .items
                .iter_mut()
                .find_map(|pane| pane.node.find_mut(key)),
            Kind::Split(split) => split
                .panes
                .iter_mut()
                .find_map(|pane| pane.node.find_mut(key)),
            Kind::List(list) => list
                .items
                .iter_mut()
                .find_map(|item| item.node.find_mut(key)),
            _ => None,
        }
    }

    pub(crate) fn component_kind(&self) -> ComponentKind {
        match &self.kind {
            Kind::Row(_) => ComponentKind::Row,
            Kind::Column(_) => ComponentKind::Column,
            Kind::Label(_) => ComponentKind::Label,
            Kind::RichText(_) | Kind::LineGauge(_) | Kind::ProgressBar(_) | Kind::Sparkline(_) => {
                ComponentKind::RichText
            }
            Kind::Widget(Widget::Editor(_)) => ComponentKind::Editor,
            Kind::Widget(Widget::Choice(_)) | Kind::List(_) => ComponentKind::Choice,
            Kind::Widget(Widget::Tree(_)) => ComponentKind::Tree,
            Kind::Widget(Widget::Table(_)) => ComponentKind::Table,
            Kind::Widget(Widget::Calendar(_)) => ComponentKind::Calendar,
            Kind::Widget(Widget::Chart(_) | Widget::InteractiveChart(_))
            | Kind::MarkedChart { .. }
            | Kind::ChartPresentation(_)
            | Kind::CellPlot(_)
            | Kind::PieChart(_) => ComponentKind::Chart,
            Kind::BigText(_) => ComponentKind::BigText,
            Kind::Widget(Widget::Markdown(_)) => ComponentKind::Markdown,
            Kind::Widget(Widget::Log { .. }) => ComponentKind::Log,
            Kind::Panes(_) => ComponentKind::Panes,
            Kind::Split(_) => ComponentKind::Split,
            Kind::Header(_) => ComponentKind::Header,
            Kind::Footer(_) => ComponentKind::Footer,
            Kind::Animated { .. } => ComponentKind::Animated,
            Kind::Chrome(chrome) => match chrome {
                Chrome::Header => ComponentKind::Header,
                Chrome::Footer => ComponentKind::Footer,
                Chrome::KeyPanel { .. } => ComponentKind::KeyPanel,
                Chrome::HelpPanel { .. } | Chrome::BindingTable { help: true, .. } => {
                    ComponentKind::HelpPanel
                }
                Chrome::BindingTable { help: false, .. } => ComponentKind::KeyPanel,
                Chrome::Separator => ComponentKind::Separator,
                Chrome::Placeholder(_) => ComponentKind::Placeholder,
                Chrome::Digits(_) | Chrome::FormattedDigits(_) => ComponentKind::Digits,
                Chrome::Rule(_) => ComponentKind::Rule,
                Chrome::Welcome { .. } => ComponentKind::Welcome,
                Chrome::LoadingIndicator => ComponentKind::LoadingIndicator,
            },
            Kind::Button { .. } => ComponentKind::Button,
            Kind::Grid(_) => ComponentKind::Grid,
            Kind::Dock { .. } => ComponentKind::Dock,
            Kind::Layers { .. } => ComponentKind::Layers,
            Kind::Scroll { .. } => ComponentKind::Scroll,
            Kind::Canvas(_) => ComponentKind::Canvas,
            Kind::Drawing(_) => ComponentKind::Drawing,
            Kind::Custom(_) => ComponentKind::Custom,
            Kind::Image(_) => ComponentKind::Image,
            Kind::Buffer(_) | Kind::Immediate { .. } => ComponentKind::Buffer,
        }
    }

    pub(crate) fn desired_rows<'node>(
        &'node self,
        width: u16,
        mut measure: impl FnMut(&'node Node, u16) -> u16,
    ) -> u16 {
        match &self.kind {
            Kind::Row(children) if !children.is_empty() => {
                let columns = usize::from(width);
                let count = children.len();
                children
                    .iter()
                    .take(columns)
                    .enumerate()
                    .map(|(index, child)| {
                        measure(
                            child,
                            (columns / count + usize::from(index < columns % count)) as u16,
                        )
                    })
                    .max()
                    .unwrap_or(0)
            }
            Kind::Row(_) => 0,
            Kind::Column(children) => children
                .iter()
                .map(|child| measure(child, width))
                .fold(0, u16::saturating_add),
            Kind::RichText(text) => text.desired_rows(width, None),
            Kind::Sparkline(plot) => plot.rows,
            Kind::ChartPresentation(chart) => chart.rows,
            Kind::CellPlot(plot) => plot.rows(),
            Kind::BigText(text) => text.rows(),
            Kind::PieChart(chart) => chart.rows,
            Kind::List(list) => list.rows(),
            Kind::Widget(widget) | Kind::MarkedChart { widget, .. } => widget.rows(),
            Kind::Panes(panes) => {
                let header = panes.header_rows(width);
                header.saturating_add(panes.child().map_or(0, |child| measure(child, width)))
            }
            Kind::Split(split) => match split.orientation {
                crate::SplitOrientation::Horizontal => split
                    .panes
                    .iter()
                    .zip(split.sizes(width))
                    .zip(&split.collapsed)
                    .filter(|(_, collapsed)| !**collapsed)
                    .map(|((pane, size), _)| measure(&pane.node, size))
                    .max()
                    .unwrap_or(0),
                crate::SplitOrientation::Vertical => split
                    .panes
                    .iter()
                    .zip(&split.collapsed)
                    .filter(|(_, collapsed)| !**collapsed)
                    .map(|(pane, _)| measure(&pane.node, width))
                    .fold(
                        u16::try_from(split.dividers()).unwrap_or(u16::MAX),
                        u16::saturating_add,
                    ),
            },

            Kind::Drawing(drawing) => drawing.rows,
            Kind::Image(image) => image.desired_rows(width),
            Kind::Buffer(buffer) => buffer.size().rows,
            Kind::Immediate { size, .. } => size.rows,
            Kind::Custom(custom) => custom.desired_rows(width),
            Kind::Animated { child, .. } => measure(child, width),
            Kind::Chrome(chrome) => chrome.rows(),
            Kind::Header(header) => header.rows(),
            _ => 1,
        }
    }
}
