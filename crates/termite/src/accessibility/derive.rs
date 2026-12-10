//! Deriving the semantic tree from the arranged frame and the node tree.
//!
//! One pass walks the active screen's node tree in paint order, skips nodes
//! that are not displayed, applies the built-in mapping of each component
//! kind and the application's overrides, and folds presentational layout
//! containers into their parents.

use std::collections::HashMap;

use super::{
    AccessibilityTree, AccessibleNode, AccessibleValue, Checked, Live, Orientation, Role,
    plain_text,
};
use crate::{
    ChoiceKind, Chrome, Key, Node, PaneMode, RadioMode, Rect, RenderedFrame, Session, Widget,
    layout::Geometry, view::Kind,
};

/// Derive the tree of the active screen from `frame`.
pub(crate) fn derive(session: &Session, frame: &RenderedFrame) -> AccessibilityTree {
    let derivations = &session.accessibility.derivations;
    derivations.set(derivations.get().saturating_add(1));
    let mut geometry = HashMap::new();
    for entry in frame.geometry() {
        geometry.entry(entry.key).or_insert(*entry);
    }
    let mut deriver = Deriver {
        session,
        frame,
        geometry,
        nodes: Vec::new(),
        active: None,
    };
    let modal = session.navigation.is_modal();
    let (title, _) = session
        .navigation
        .titles
        .resolve(&session.title, &session.subtitle);
    let mut root = AccessibleNode::new(
        "screen".to_owned(),
        None,
        if modal {
            Role::Dialog
        } else {
            Role::Application
        },
    );
    root.name = Some(if modal || title.is_empty() {
        session.navigation.active_name().to_owned()
    } else {
        title.to_owned()
    });
    root.states.modal = modal;
    let size = frame.size();
    root.bounds = Some(rect(
        session
            .navigation
            .active_bounds(crate::Size::new(size.columns, size.rows)),
    ));
    deriver.nodes.push(root);
    if let Some(node) = session.root.as_ref() {
        deriver.visit(node, "screen", 1);
    }
    let focus = session.focus;
    let active = deriver.active.take().or_else(|| {
        let key = focus?;
        deriver
            .nodes
            .iter()
            .find(|node| node.key == Some(key) && node.item.is_none())
            .map(|node| node.id.clone())
    });
    if let Some(id) = &active
        && let Some(node) = deriver.nodes.iter_mut().find(|node| &node.id == id)
    {
        node.states.focused = true;
    }
    AccessibilityTree {
        focus,
        active,
        nodes: deriver.nodes,
    }
}

pub(crate) fn rect(rect: Rect) -> [i64; 4] {
    [
        rect.x.into(),
        rect.y.into(),
        rect.width.into(),
        rect.height.into(),
    ]
}

/// A synthetic child: a tree item, an option, a tab, a table row or cell.
struct Synthetic {
    node: AccessibleNode,
    children: Vec<Synthetic>,
}

impl Synthetic {
    fn leaf(node: AccessibleNode) -> Self {
        Self {
            node,
            children: Vec::new(),
        }
    }
}

/// How a component's own child nodes join the tree.
enum Children {
    /// Under the component's semantic node.
    Nested,
    /// None: the component paints its content itself.
    Leaf,
    /// Beside the component's node, as the panel it controls: tab panels and
    /// collapsible sections.
    Panel { role: Role, name: String },
    /// Beside the component's node: split panes around the divider.
    Split,
}

/// Where a name came from, which decides the description fallback.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NameSource {
    Builtin,
    Tooltip,
    Help,
    Other,
}

struct Mapped {
    node: AccessibleNode,
    /// A name from the widget itself: its label, prompt or text.
    name: Option<String>,
    synthetic: Vec<Synthetic>,
    children: Children,
}

impl Mapped {
    fn new(node: &Node, role: Role) -> Self {
        Self {
            node: AccessibleNode::new(node.key.to_string(), Some(node.key), role),
            name: None,
            synthetic: Vec::new(),
            children: Children::Leaf,
        }
    }

    fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    fn nested(mut self) -> Self {
        self.children = Children::Nested;
        self
    }
}

struct Deriver<'a> {
    session: &'a Session,
    frame: &'a RenderedFrame,
    geometry: HashMap<Key, Geometry>,
    nodes: Vec<AccessibleNode>,
    /// The active descendant of the focused component, when it has one.
    active: Option<String>,
}

fn panel_id(key: Key) -> String {
    format!("{key}:panel")
}

fn item_id(key: Key, item: Key) -> String {
    format!("{key}:{item}")
}

fn synthetic(owner: Key, item: Key, role: Role, name: impl Into<String>) -> AccessibleNode {
    let mut node = AccessibleNode::new(item_id(owner, item), Some(owner), role);
    node.item = Some(item);
    node.name = Some(name.into()).filter(|name: &String| !name.is_empty());
    node
}

fn position(index: usize, size: usize) -> Option<[u64; 2]> {
    Some([index as u64 + 1, size as u64])
}

/// Whether a character only draws: box drawing, block elements, braille
/// patterns and the legacy-computing sextants and octants.
fn glyph(character: char) -> bool {
    matches!(
        character,
        '\u{2500}'..='\u{259f}' | '\u{25a0}'..='\u{25ff}' | '\u{2800}'..='\u{28ff}' | '\u{1fb00}'..='\u{1fbff}'
    )
}

/// Text with drawing glyphs removed and whitespace runs collapsed, so a
/// sparkline or a bar drawn into text is never read out.
fn readable(text: &str) -> String {
    text.split(|character: char| character.is_whitespace() || glyph(character))
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn non_empty(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

impl Deriver<'_> {
    /// The arranged geometry of a displayed node; `None` when it is not
    /// painted or is clipped away entirely.
    fn displayed(&self, key: Key) -> Option<Geometry> {
        self.geometry
            .get(&key)
            .copied()
            .filter(|geometry| geometry.clip.width > 0 && geometry.clip.height > 0)
    }

    fn focused(&self, key: Key) -> bool {
        self.session.focus == Some(key)
    }

    fn visit(&mut self, node: &Node, parent: &str, depth: usize) {
        let overrides = node.accessible.as_deref();
        if overrides.is_some_and(|overrides| overrides.hidden) {
            return;
        }
        let Some(geometry) = self.displayed(node.key) else {
            return;
        };
        let mapped = self.map(node, geometry);
        let Mapped {
            node: mut semantic,
            name: builtin_name,
            synthetic,
            children,
        } = mapped;
        // Names fall back from the override to the widget's own label, the
        // border title, the tooltip and the help text.
        let title = node
            .border_title
            .as_ref()
            .map(plain_text)
            .and_then(|text| non_empty(&text));
        let tooltip = node
            .tooltip
            .as_ref()
            .map(plain_text)
            .and_then(|text| non_empty(&text));
        let help = node.help.as_deref().and_then(non_empty);
        let (name, source) = if let Some(name) = builtin_name.and_then(|name| non_empty(&name)) {
            (Some(name), NameSource::Builtin)
        } else if let Some(title) = title.clone() {
            (Some(title), NameSource::Other)
        } else if let Some(tooltip) = tooltip.clone() {
            (Some(tooltip), NameSource::Tooltip)
        } else if let Some(help) = help.clone() {
            (Some(help), NameSource::Help)
        } else {
            (None, NameSource::Other)
        };
        // Images, drawings and text made only of glyphs are decorative unless
        // something names them.
        if matches!(semantic.role, Role::Image | Role::Text)
            && name.is_none()
            && overrides.and_then(|o| o.name.as_ref()).is_none()
        {
            semantic.role = Role::None;
        }
        semantic.name = semantic.name.take().or(name);
        let subtitle = node
            .border_subtitle
            .as_ref()
            .map(plain_text)
            .and_then(|text| non_empty(&text));
        semantic.description = semantic
            .description
            .take()
            .or(subtitle)
            .or_else(|| match source {
                NameSource::Tooltip => help.clone(),
                NameSource::Help => tooltip.clone(),
                _ => tooltip.clone().or_else(|| help.clone()),
            });
        if semantic.description == semantic.name {
            semantic.description = None;
        }
        semantic.bounds = semantic.bounds.or(Some(rect(geometry.bounds)));
        semantic.states.focusable |= self.session.focusable(node.key);
        semantic.states.disabled |= node.disabled_for_style();
        semantic.states.busy |= node.loading.is_some();
        let mut presentational = semantic.role == Role::None;
        if let Some(overrides) = overrides {
            presentational = false;
            if let Some(role) = overrides.role {
                semantic.role = role;
                presentational = role == Role::None && overrides.name.is_none();
            } else if semantic.role == Role::None {
                // An override that only names a layout container makes it a group.
                semantic.role = Role::Group;
            }
            if let Some(name) = &overrides.name {
                semantic.name = Some(name.clone());
            }
            if let Some(description) = &overrides.description {
                semantic.description = Some(description.clone());
            }
            if let Some(text) = &overrides.value_text {
                semantic
                    .value
                    .get_or_insert_with(AccessibleValue::default)
                    .text = Some(text.clone());
            }
            if let Some(live) = overrides.live {
                semantic.live = live;
            }
            if let Some(description) = &overrides.role_description {
                semantic.role_description = Some(description.clone());
            }
            let relations = &mut semantic.relations;
            relations
                .labelled_by
                .extend(overrides.labelled_by.map(|key| key.to_string()));
            relations
                .described_by
                .extend(overrides.described_by.map(|key| key.to_string()));
            relations
                .controls
                .extend(overrides.controls.map(|key| key.to_string()));
        }
        if presentational {
            // A folded node keeps no semantic node; its children join the parent.
            if !matches!(children, Children::Leaf) {
                node.visit_displayed_children(|child| self.visit(child, parent, depth));
            }
            return;
        }
        let id = semantic.id.clone();
        semantic.parent = Some(parent.to_owned());
        semantic.depth = depth;
        self.nodes.push(semantic);
        self.push_synthetic(synthetic, &id, depth + 1);
        match children {
            Children::Leaf => {}
            Children::Nested => {
                node.visit_displayed_children(|child| self.visit(child, &id, depth + 1));
            }
            Children::Panel { role, name } => {
                // The displayed pane follows the header as the panel it controls.
                let mut shown = None;
                node.visit_displayed_children(|child| shown = shown.or(Some(child)));
                if let Some(child) = shown
                    && let Some(child_geometry) = self.displayed(child.key)
                {
                    let mut panel = AccessibleNode::new(panel_id(node.key), Some(node.key), role);
                    panel.name = non_empty(&name);
                    panel.bounds = Some(rect(child_geometry.bounds));
                    panel.parent = Some(parent.to_owned());
                    panel.depth = depth;
                    let panel_id = panel.id.clone();
                    self.nodes.push(panel);
                    self.visit(child, &panel_id, depth + 1);
                }
            }
            Children::Split => {
                // The divider node already stands for the split; its panes
                // follow it as siblings.
                node.visit_displayed_children(|child| self.visit(child, parent, depth));
            }
        }
    }

    fn push_synthetic(&mut self, items: Vec<Synthetic>, parent: &str, depth: usize) {
        for Synthetic { mut node, children } in items {
            node.parent = Some(parent.to_owned());
            node.depth = depth;
            let id = node.id.clone();
            self.nodes.push(node);
            self.push_synthetic(children, &id, depth + 1);
        }
    }

    /// The built-in mapping of one component.
    fn map(&mut self, node: &Node, geometry: Geometry) -> Mapped {
        let key = node.key;
        let focused = self.focused(key);
        match &node.kind {
            Kind::Row(_)
            | Kind::Column(_)
            | Kind::Grid(_)
            | Kind::Dock { .. }
            | Kind::Layers { .. } => {
                let named = node.border_title.is_some() || node.focusable_container();
                Mapped::new(node, if named { Role::Group } else { Role::None }).nested()
            }
            Kind::Scroll { .. } => Mapped::new(
                node,
                if node.border_title.is_some() {
                    Role::Region
                } else {
                    Role::None
                },
            )
            .nested(),
            Kind::Animated { .. } => Mapped::new(node, Role::None).nested(),
            Kind::Label(text) => Mapped::new(node, Role::Text).named(readable(text)),
            Kind::RichText(text) => {
                Mapped::new(node, Role::Text).named(readable(&plain_text(text)))
            }
            Kind::LineGauge(gauge) => {
                let mut mapped = Mapped::new(node, Role::ProgressBar);
                if let Some(label) = &gauge.label {
                    mapped.name = Some(plain_text(label));
                }
                let total = gauge.total as f64;
                let now = gauge.position as f64;
                mapped.node.value = Some(AccessibleValue {
                    text: (total > 0.0).then(|| format!("{}%", (now / total * 100.0).round())),
                    now: Some(now),
                    min: Some(0.0),
                    max: Some(total),
                });
                mapped
            }
            Kind::ProgressBar(bar) => {
                let mut mapped = Mapped::new(node, Role::ProgressBar);
                mapped.node.value = match bar.total {
                    Some(total) if total > 0.0 => Some(AccessibleValue {
                        text: Some(format!(
                            "{}%",
                            (bar.progress / total * 100.0).clamp(0.0, 100.0).round()
                        )),
                        now: Some(bar.progress),
                        min: Some(0.0),
                        max: Some(total),
                    }),
                    // Indeterminate progress has no current value.
                    _ => None,
                };
                mapped.node.states.busy = bar.total.is_none();
                mapped
            }
            Kind::Sparkline(plot) => {
                let mut mapped = Mapped::new(node, Role::Figure);
                mapped.node.role_description = Some("chart".to_owned());
                let values: Vec<i64> = plot
                    .samples
                    .iter()
                    .filter_map(|sample| sample.value)
                    .collect();
                let mut description = format!("sparkline, {} samples", values.len());
                if let (Some(min), Some(max)) = (values.iter().min(), values.iter().max()) {
                    description.push_str(&format!(", from {min} to {max}"));
                }
                if let Some(last) = values.last() {
                    description.push_str(&format!(", latest {last}"));
                }
                mapped.node.description = Some(description);
                mapped
            }
            Kind::Widget(widget) => self.map_widget(node, widget, geometry, focused),
            Kind::MarkedChart { widget, .. } => self.map_widget(node, widget, geometry, focused),
            Kind::ChartPresentation(chart) => {
                let mut mapped = Mapped::new(node, Role::Figure);
                mapped.node.role_description = Some("chart".to_owned());
                mapped.node.description = Some(presentation_description(chart));
                mapped
            }
            Kind::CellPlot(plot) => {
                let mut mapped = Mapped::new(node, Role::Figure);
                mapped.node.role_description = Some("chart".to_owned());
                mapped.node.description = Some(
                    match &**plot {
                        crate::cell_plot::CellPlot::Bars(_) => "bar chart",
                        crate::cell_plot::CellPlot::Histogram(_) => "histogram",
                        crate::cell_plot::CellPlot::Heatmap(_) => "heatmap",
                    }
                    .to_owned(),
                );
                mapped
            }
            Kind::PieChart(chart) => {
                let mut mapped = Mapped::new(node, Role::Figure);
                mapped.node.role_description = Some("chart".to_owned());
                let total: f64 = chart.slices.iter().map(|slice| slice.value).sum();
                let slices: Vec<String> = chart
                    .slices
                    .iter()
                    .map(|slice| {
                        let share = if total > 0.0 {
                            slice.value / total * 100.0
                        } else {
                            0.0
                        };
                        format!("{} {}%", slice.label, share.round())
                    })
                    .collect();
                mapped.node.description = Some(format!("pie chart: {}", slices.join(", ")));
                mapped
            }
            Kind::BigText(text) => Mapped::new(node, Role::Text).named(text.text.clone()),
            Kind::Panes(panes) => self.map_panes(node, panes, focused),
            Kind::Split(split) => {
                let mut mapped = Mapped::new(node, Role::Separator).named("Split");
                mapped.children = Children::Split;
                mapped.node.orientation = Some(match split.orientation {
                    crate::SplitOrientation::Horizontal => Orientation::Vertical,
                    crate::SplitOrientation::Vertical => Orientation::Horizontal,
                });
                let content = self
                    .frame
                    .content_geometry(key)
                    .map_or(geometry.bounds, |content| content.bounds);
                let extent = split.orientation.extent(content);
                let sizes = split.sizes(extent);
                mapped.node.value = Some(AccessibleValue {
                    text: None,
                    now: sizes.first().map(|&size| f64::from(size)),
                    min: Some(0.0),
                    max: Some(f64::from(extent)),
                });
                mapped
            }
            Kind::Header(_) | Kind::Chrome(Chrome::Header) => {
                let (title, subtitle) = self
                    .session
                    .navigation
                    .titles
                    .resolve(&self.session.title, &self.session.subtitle);
                let mut mapped = Mapped::new(node, Role::Banner).named(title);
                mapped.node.description = non_empty(subtitle);
                mapped
            }
            Kind::Footer(_) | Kind::Chrome(Chrome::Footer | Chrome::KeyPanel { .. }) => {
                let mut mapped = Mapped::new(node, Role::Toolbar).named("Keys");
                let hints = self
                    .session
                    .shortcuts
                    .chrome_hints(&self.session.components, self.session.focused_key());
                mapped.synthetic = hints
                    .iter()
                    .filter(|hint| hint.visible())
                    .enumerate()
                    .map(|(index, hint)| {
                        let (chord, label, available) = hint.accessible();
                        let mut button = synthetic(key, index as Key, Role::Button, label);
                        button.description = non_empty(chord);
                        button.states.disabled = !available;
                        Synthetic::leaf(button)
                    })
                    .collect();
                mapped
            }
            Kind::Chrome(chrome) => match chrome {
                Chrome::HelpPanel { .. } | Chrome::BindingTable { help: true, .. } => {
                    Mapped::new(node, Role::Region).named("Help")
                }
                Chrome::BindingTable { help: false, .. } => {
                    Mapped::new(node, Role::Toolbar).named("Keys")
                }
                Chrome::Separator => {
                    let mut mapped = Mapped::new(node, Role::Separator);
                    mapped.node.orientation = Some(Orientation::Horizontal);
                    mapped
                }
                Chrome::Rule(rule) => {
                    let mut mapped = Mapped::new(node, Role::Separator);
                    mapped.node.orientation = Some(match rule.orientation {
                        crate::RuleOrientation::Horizontal => Orientation::Horizontal,
                        crate::RuleOrientation::Vertical => Orientation::Vertical,
                    });
                    mapped
                }
                Chrome::Placeholder(text) => Mapped::new(node, Role::Text).named(text.clone()),
                Chrome::Digits(value) => Mapped::new(node, Role::Text).named(value.to_string()),
                Chrome::FormattedDigits(text) => Mapped::new(node, Role::Text).named(text.clone()),
                Chrome::Welcome { title, subtitle } => {
                    let mut mapped = Mapped::new(node, Role::Text).named(title.clone());
                    mapped.node.description = non_empty(subtitle);
                    mapped
                }
                Chrome::LoadingIndicator => {
                    let mut mapped = Mapped::new(node, Role::Status).named("Loading");
                    mapped.node.states.busy = true;
                    mapped.node.live = Live::Polite;
                    mapped
                }
                Chrome::Header | Chrome::Footer | Chrome::KeyPanel { .. } => {
                    unreachable!("matched above")
                }
            },
            Kind::Canvas(_) | Kind::Buffer(_) | Kind::Immediate { .. } | Kind::Drawing(_) => {
                Mapped::new(node, Role::Image)
            }
            Kind::Image(image) => {
                let mapped = Mapped::new(node, Role::Image);
                match non_empty(&image.alt) {
                    Some(alt) => mapped.named(alt),
                    None => mapped,
                }
            }
            Kind::Custom(custom) => {
                let accessibility = self.session.custom_accessibility(key).unwrap_or_default();
                let mut mapped = Mapped::new(node, custom_role(accessibility.role));
                // A chart says what it is; a generic widget names its type.
                mapped.node.role_description = match accessibility.role {
                    crate::widget_api::Role::Chart => Some("chart".to_owned()),
                    crate::widget_api::Role::Generic => Some(custom.type_name.clone()),
                    _ => None,
                };
                mapped.name = accessibility.label;
                mapped.node.value = accessibility.value.map(AccessibleValue::text);
                mapped
            }
            Kind::Button {
                text,
                enabled,
                styled,
                ..
            } => {
                let label = styled.as_deref().map_or_else(|| text.clone(), plain_text);
                let mut mapped = Mapped::new(node, Role::Button).named(label);
                mapped.node.states.disabled = !enabled;
                mapped
            }
            Kind::List(list) => {
                let selectable = list.enabled();
                let mut mapped = Mapped::new(
                    node,
                    if selectable {
                        Role::ListBox
                    } else {
                        Role::List
                    },
                );
                let count = list.items.len();
                let item_role = if selectable {
                    Role::ListOption
                } else {
                    Role::ListItem
                };
                // Only arranged items join the tree; each keeps its index.
                let items: Vec<(usize, &crate::list::ListItem)> = list
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| self.displayed(item.node.key).is_some())
                    .collect();
                for (index, item) in items {
                    let mut option =
                        synthetic(key, item.node.key, item_role, item_text(&item.node));
                    option.position = position(index, count);
                    if selectable {
                        option.states.selected = Some(list.selected() == Some(item.node.key));
                    }
                    option.states.disabled = item.disabled;
                    if let Some(item_geometry) = self.displayed(item.node.key) {
                        option.bounds = Some(rect(item_geometry.bounds));
                    }
                    if focused && list.cursor() == Some(item.node.key) {
                        self.active = Some(option.id.clone());
                        mapped.node.relations.active_descendant = Some(option.id.clone());
                    }
                    mapped.synthetic.push(Synthetic::leaf(option));
                }
                mapped
            }
        }
    }

    fn map_panes(&mut self, node: &Node, panes: &crate::panes::Panes, focused: bool) -> Mapped {
        let key = node.key;
        let active_label = panes
            .items
            .iter()
            .find(|pane| Some(pane.node.key) == panes.active)
            .map(|pane| pane_label(panes, pane));
        match panes.mode {
            PaneMode::Tabs => {
                let mut mapped = Mapped::new(node, Role::TabList);
                let count = panes.items.len();
                for (index, pane) in panes.items.iter().enumerate() {
                    let mut tab = synthetic(key, pane.node.key, Role::Tab, pane_label(panes, pane));
                    let selected = Some(pane.node.key) == panes.active;
                    tab.states.selected = Some(selected);
                    tab.position = position(index, count);
                    if selected {
                        tab.relations.controls.push(panel_id(key));
                        if focused {
                            self.active = Some(tab.id.clone());
                            mapped.node.relations.active_descendant = Some(tab.id.clone());
                        }
                    }
                    mapped.synthetic.push(Synthetic::leaf(tab));
                }
                mapped.node.orientation = Some(Orientation::Horizontal);
                mapped.children = Children::Panel {
                    role: Role::TabPanel,
                    name: active_label.unwrap_or_default(),
                };
                mapped
            }
            PaneMode::Switcher => {
                let mut mapped = Mapped::new(node, Role::Group).nested();
                mapped.name = active_label;
                mapped
            }
            PaneMode::Collapsible => {
                let label = panes
                    .items
                    .first()
                    .map(|pane| pane_label(panes, pane))
                    .unwrap_or_default();
                let mut mapped = Mapped::new(node, Role::Button).named(label.clone());
                mapped.node.states.expanded = Some(panes.active.is_some());
                if panes.child().is_some() {
                    mapped.node.relations.controls.push(panel_id(key));
                }
                mapped.children = Children::Panel {
                    role: Role::Region,
                    name: label,
                };
                mapped
            }
        }
    }

    fn map_widget(
        &mut self,
        node: &Node,
        widget: &Widget,
        geometry: Geometry,
        focused: bool,
    ) -> Mapped {
        let key = node.key;
        match widget {
            Widget::Editor(editor) => {
                let editor = &editor.editor;
                let multiline = editor.mode() == crate::EditMode::Document;
                let mut mapped = Mapped::new(node, Role::TextBox);
                mapped.name = non_empty(&editor.placeholder);
                let value = match editor.mask {
                    Some(mask) => mask.to_string().repeat(editor.value().chars().count()),
                    None => editor.value().to_owned(),
                };
                mapped.node.value = Some(AccessibleValue::text(value));
                let states = &mut mapped.node.states;
                states.multiline = multiline;
                states.read_only = editor.read_only;
                states.required = editor.required();
                states.invalid = self.session.accessibility.invalid.contains(&key);
                if multiline {
                    let (line, column) = line_and_column(editor.value(), editor.cursor());
                    mapped.node.description = Some(format!("line {line}, column {column}"));
                }
                mapped
            }
            Widget::Choice(choice) => self.map_choice(node, choice, focused),
            Widget::Tree(tree) => {
                let mut mapped = Mapped::new(node, Role::Tree);
                let rows = self
                    .frame
                    .widget_geometry(key)
                    .map_or(geometry.bounds, |geometry| geometry.bounds);
                for (offset, row) in tree.accessible_rows(rows.height).into_iter().enumerate() {
                    let mut item = synthetic(key, row.key, Role::TreeItem, row.label);
                    item.level = Some(row.level);
                    item.position = Some(row.position);
                    item.states.expanded = row.expanded;
                    let current = tree.cursor() == Some(row.key);
                    item.states.selected = Some(current);
                    item.bounds = Some([
                        rows.x.into(),
                        i64::from(rows.y) + offset as i64,
                        rows.width.into(),
                        1,
                    ]);
                    if current && focused {
                        self.active = Some(item.id.clone());
                        mapped.node.relations.active_descendant = Some(item.id.clone());
                    }
                    mapped.synthetic.push(Synthetic::leaf(item));
                }
                mapped
            }
            Widget::Table(table) => {
                let interactive = table.focusable();
                let mut mapped =
                    Mapped::new(node, if interactive { Role::Grid } else { Role::Table });
                let bounds = self
                    .frame
                    .widget_geometry(key)
                    .map_or(geometry.bounds, |geometry| geometry.bounds);
                let view = table.accessible_view(bounds);
                let cell_role = if interactive {
                    Role::GridCell
                } else {
                    Role::Cell
                };
                if view.header {
                    let mut header =
                        AccessibleNode::new(format!("{key}:header"), Some(key), Role::Row);
                    header.position = None;
                    let cells = view
                        .columns
                        .iter()
                        .map(|(column, text)| {
                            let mut cell = AccessibleNode::new(
                                format!("{key}:header:{column}"),
                                Some(key),
                                Role::ColumnHeader,
                            );
                            cell.item = Some(*column);
                            cell.name = non_empty(text);
                            Synthetic::leaf(cell)
                        })
                        .collect();
                    mapped.synthetic.push(Synthetic {
                        node: header,
                        children: cells,
                    });
                }
                let selection = table.selection();
                for row in view.rows {
                    let mut semantic = synthetic(
                        key,
                        row.key,
                        Role::Row,
                        row.label.clone().unwrap_or_default(),
                    );
                    semantic.position = position(row.index, view.total);
                    if interactive {
                        semantic.states.selected = Some(row.selected);
                    }
                    let mut cells = Vec::new();
                    if let Some(label) = &row.label {
                        let mut header = AccessibleNode::new(
                            format!("{key}:{}:label", row.key),
                            Some(key),
                            Role::RowHeader,
                        );
                        header.name = non_empty(label);
                        cells.push(Synthetic::leaf(header));
                    }
                    for (column, text, highlighted) in row.cells {
                        let mut cell = AccessibleNode::new(
                            format!("{key}:{}:{column}", row.key),
                            Some(key),
                            cell_role,
                        );
                        cell.item = Some(column);
                        cell.name = non_empty(&text);
                        if interactive {
                            cell.states.selected = Some(highlighted);
                        }
                        if focused
                            && selection.row == Some(row.key)
                            && selection.column.is_none_or(|selected| selected == column)
                            && self.active.is_none()
                        {
                            self.active = Some(cell.id.clone());
                            mapped.node.relations.active_descendant = Some(cell.id.clone());
                        }
                        cells.push(Synthetic::leaf(cell));
                    }
                    mapped.synthetic.push(Synthetic {
                        node: semantic,
                        children: cells,
                    });
                }
                mapped
            }
            Widget::Calendar(calendar) => {
                let date = calendar.date();
                let mut mapped = Mapped::new(node, Role::Grid).named(format!(
                    "{} {}",
                    month_name(date.month),
                    date.year
                ));
                mapped.node.role_description = Some("calendar".to_owned());
                mapped.node.value = Some(AccessibleValue::text(format!(
                    "{:04}-{:02}-{:02}",
                    date.year, date.month, date.day
                )));
                mapped
            }
            Widget::Chart(chart) => {
                let mut mapped = Mapped::new(node, Role::Figure);
                mapped.node.role_description = Some("chart".to_owned());
                let names: Vec<&str> = chart
                    .series
                    .iter()
                    .map(|series| series.name.as_str())
                    .collect();
                let mut description = format!(
                    "{} series: {}; x from {} to {}; y from {} to {}",
                    names.len(),
                    names.join(", "),
                    chart.x.min,
                    chart.x.max,
                    chart.y.min,
                    chart.y.max
                );
                let latest: Vec<String> = chart
                    .series
                    .iter()
                    .filter_map(|series| {
                        series
                            .points
                            .last()
                            .map(|point| format!("{} {}", series.name, point.y))
                    })
                    .collect();
                if !latest.is_empty() {
                    description.push_str(&format!("; latest {}", latest.join(", ")));
                }
                mapped.node.description = Some(description);
                mapped
            }
            Widget::InteractiveChart(chart) => {
                let mut mapped = Mapped::new(node, Role::Figure);
                mapped.node.role_description = Some("chart".to_owned());
                mapped.node.description = Some(presentation_description(&chart.chart));
                mapped
            }
            Widget::Markdown(_) => Mapped::new(node, Role::Document),
            Widget::Log { view, .. } => {
                let mut mapped = Mapped::new(node, Role::Log);
                mapped.node.live = Live::Polite;
                mapped.node.value = view.last_text().map(AccessibleValue::text);
                mapped
            }
        }
    }

    fn map_choice(&mut self, node: &Node, choice: &crate::Choice, focused: bool) -> Mapped {
        let key = node.key;
        let selected: Vec<Key> = choice.selected().collect();
        let items: Vec<&crate::ChoiceItem> = choice
            .items()
            .iter()
            .filter(|item| !item.separator)
            .collect();
        let checked = |item: &crate::ChoiceItem| {
            Some(if selected.contains(&item.key) {
                Checked::True
            } else {
                Checked::False
            })
        };
        let single = |role: Role| {
            let mut mapped = Mapped::new(node, role);
            if let Some(item) = items.first() {
                mapped.name = Some(choice.item_label(item));
                mapped.node.states.checked = checked(item);
                mapped.node.states.disabled = item.disabled;
            }
            mapped
        };
        match choice.kind() {
            ChoiceKind::Checkbox => single(Role::Checkbox),
            ChoiceKind::Switch => single(Role::Switch),
            ChoiceKind::Radio if choice.radio_mode() == RadioMode::Standalone => {
                single(Role::Radio)
            }
            ChoiceKind::Radio => {
                let mut mapped = Mapped::new(node, Role::RadioGroup);
                for (index, item) in items.iter().enumerate() {
                    let mut radio = synthetic(key, item.key, Role::Radio, choice.item_label(item));
                    radio.states.checked = checked(item);
                    radio.states.disabled = item.disabled;
                    radio.position = position(index, items.len());
                    if focused && choice.cursor() == Some(item.key) {
                        self.active = Some(radio.id.clone());
                        mapped.node.relations.active_descendant = Some(radio.id.clone());
                    }
                    mapped.synthetic.push(Synthetic::leaf(radio));
                }
                mapped
            }
            ChoiceKind::Select => {
                let mut mapped = Mapped::new(node, Role::ComboBox).named(choice.prompt_text());
                let expanded = choice.expanded();
                mapped.node.states.expanded = Some(expanded);
                let value = items
                    .iter()
                    .find(|item| selected.contains(&item.key))
                    .map(|item| choice.item_label(item));
                mapped.node.value = value.map(AccessibleValue::text);
                if expanded {
                    let mut listbox =
                        AccessibleNode::new(format!("{key}:menu"), Some(key), Role::ListBox);
                    listbox.name = Some(choice.prompt_text()).filter(|name| !name.is_empty());
                    let options =
                        self.options(key, choice, &items, &selected, focused, &mut mapped);
                    mapped.node.relations.controls.push(listbox.id.clone());
                    mapped.synthetic.push(Synthetic {
                        node: listbox,
                        children: options,
                    });
                }
                mapped
            }
            kind @ (ChoiceKind::Options | ChoiceKind::List | ChoiceKind::MultiSelect) => {
                let mut mapped = Mapped::new(node, Role::ListBox);
                mapped.node.states.multiselectable = kind == ChoiceKind::MultiSelect;
                mapped.synthetic =
                    self.options(key, choice, &items, &selected, focused, &mut mapped);
                mapped
            }
        }
    }

    fn options(
        &mut self,
        key: Key,
        choice: &crate::Choice,
        items: &[&crate::ChoiceItem],
        selected: &[Key],
        focused: bool,
        mapped: &mut Mapped,
    ) -> Vec<Synthetic> {
        items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let mut option =
                    synthetic(key, item.key, Role::ListOption, choice.item_label(item));
                option.states.selected = Some(selected.contains(&item.key));
                option.states.disabled = item.disabled;
                option.position = position(index, items.len());
                if focused && choice.cursor() == Some(item.key) {
                    self.active = Some(option.id.clone());
                    mapped.node.relations.active_descendant = Some(option.id.clone());
                }
                Synthetic::leaf(option)
            })
            .collect()
    }
}

pub(crate) fn custom_role(role: crate::widget_api::Role) -> Role {
    use crate::widget_api::Role as Widget;
    match role {
        Widget::Generic => Role::Group,
        Widget::Button => Role::Button,
        Widget::Slider => Role::Slider,
        Widget::ProgressBar => Role::ProgressBar,
        Widget::Meter => Role::Meter,
        Widget::Chart => Role::Figure,
        Widget::List => Role::List,
        Widget::Table => Role::Table,
        Widget::Image => Role::Image,
        Widget::Text => Role::Text,
    }
}

fn pane_label(panes: &crate::panes::Panes, pane: &crate::Pane) -> String {
    panes
        .styled_labels
        .get(&pane.node.key)
        .map_or_else(|| pane.label.clone(), plain_text)
}

/// The text of a structured list item: the names of its text descendants.
fn item_text(node: &Node) -> String {
    let mut parts = Vec::new();
    collect_text(node, &mut parts);
    parts.join(" ")
}

fn collect_text(node: &Node, parts: &mut Vec<String>) {
    match &node.kind {
        Kind::Label(text) => parts.extend(non_empty(text)),
        Kind::RichText(text) => parts.extend(non_empty(&plain_text(text))),
        Kind::Button { text, .. } => parts.extend(non_empty(text)),
        _ => node.visit_children(|child| collect_text(child, parts)),
    }
}

fn presentation_description(chart: &crate::ChartPresentation) -> String {
    let names: Vec<String> = chart
        .datasets
        .iter()
        .enumerate()
        .map(|(index, dataset)| {
            dataset
                .name
                .as_ref()
                .map(plain_text)
                .and_then(|name| non_empty(&name))
                .unwrap_or_else(|| format!("series {}", index + 1))
        })
        .collect();
    let x = chart.displayed_x_axis();
    let axis = |name: &str, axis: &crate::ChartAxis| {
        let title = axis
            .title
            .as_ref()
            .map(plain_text)
            .and_then(|title| non_empty(&title))
            .map_or_else(String::new, |title| format!(" ({title})"));
        format!(
            "{name}{title} from {} to {}",
            super::format_number(axis.min),
            super::format_number(axis.max)
        )
    };
    let mut description = format!(
        "{} series: {}; {}; {}",
        names.len(),
        names.join(", "),
        axis("x", &x),
        axis("y", &chart.y)
    );
    let latest: Vec<String> = chart
        .datasets
        .iter()
        .zip(&names)
        .filter_map(|(dataset, name)| {
            dataset
                .points
                .last()
                .map(|&(_, y)| format!("{name} {}", super::format_number(y)))
        })
        .collect();
    if !latest.is_empty() {
        description.push_str(&format!("; latest {}", latest.join(", ")));
    }
    description
}

fn line_and_column(text: &str, cursor: usize) -> (usize, usize) {
    let before = &text[..cursor.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |line| line.chars().count())
        + 1;
    (line, column)
}

fn month_name(month: u8) -> &'static str {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    MONTHS
        .get(usize::from(month).saturating_sub(1))
        .copied()
        .unwrap_or("")
}
