use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
};

use crate::{
    ComponentKind, Dock, DrawText, Drawing, Grid, Layer, RichText, Size, Style, Widget,
    component::ComponentDescription,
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    Row(Vec<Node>),
    Column(Vec<Node>),
    Label(String),
    RichText(RichText),
    Widget(Widget),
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
    },
    Canvas(Vec<DrawText>),
    Drawing(Drawing),
    Button {
        text: String,
        action: ActionId,
        enabled: bool,
    },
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
    UnsupportedProperty(Key),
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateKey(key) => write!(f, "duplicate node key {key}"),
            Self::TooDeep => f.write_str("view exceeds the supported nesting depth"),
            Self::UnknownComponent(key) => write!(f, "component {key} is not mounted"),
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
        Self::new(key, Kind::RichText(text))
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
        Self::new(
            key,
            Kind::Scroll {
                content: Box::new(content),
                size,
                x,
                y,
            },
        )
    }

    pub fn drawing(key: Key, drawing: Drawing) -> Self {
        Self::new(key, Kind::Drawing(drawing))
    }

    pub fn canvas(key: Key, commands: Vec<DrawText>) -> Self {
        Self::new(key, Kind::Canvas(commands))
    }

    pub fn disabled(mut self) -> Self {
        if let Kind::Button { enabled, .. } = &mut self.kind {
            *enabled = false;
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

    fn new(key: Key, kind: Kind) -> Self {
        Self {
            key,
            kind,
            style: None,
            selector_id: None,
            classes: Vec::new(),
        }
    }

    pub(crate) fn validate(&self) -> Result<ValidatedView, ViewError> {
        let mut keys = HashSet::new();
        let mut buttons = Vec::new();
        let mut components = Vec::new();
        let mut pending = vec![(self, None, 0)];
        while let Some((node, parent, depth)) = pending.pop() {
            if depth >= 128 {
                return Err(ViewError::TooDeep);
            }
            if !keys.insert(node.key) {
                return Err(ViewError::DuplicateKey(node.key));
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
                Kind::Drawing(drawing) if !drawing.valid() => {
                    return Err(ViewError::InvalidWidget(node.key));
                }
                Kind::Widget(widget) if !widget.valid() => {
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
            _ => {}
        }
    }

    pub(crate) fn has_text_targets(&self) -> bool {
        matches!(&self.kind, Kind::RichText(text) if text.spans.iter().any(|span| span.target.is_some()))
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

    pub(crate) fn retain_widgets(&mut self, previous: &Node) {
        fn index<'a>(root: &'a Node, widgets: &mut HashMap<Key, &'a Widget>) {
            if let Kind::Widget(widget) = &root.kind {
                widgets.insert(root.key, widget);
            }
            root.visit_children(|child| index(child, widgets));
        }
        fn restore(root: &mut Node, widgets: &HashMap<Key, &Widget>) {
            if let Kind::Widget(new) = &mut root.kind
                && let Some(old) = widgets.get(&root.key)
            {
                new.retain(old);
            }
            root.visit_children_mut(|child| restore(child, widgets));
        }
        let mut widgets = HashMap::new();
        index(previous, &mut widgets);
        if !widgets.is_empty() {
            restore(self, &widgets);
        }
    }

    fn visit_children_mut(&mut self, mut visit: impl FnMut(&mut Node)) {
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
            _ => None,
        }
    }

    pub(crate) fn component_kind(&self) -> ComponentKind {
        match &self.kind {
            Kind::Row(_) => ComponentKind::Row,
            Kind::Column(_) => ComponentKind::Column,
            Kind::Label(_) => ComponentKind::Label,
            Kind::RichText(_) => ComponentKind::RichText,
            Kind::Widget(Widget::Editor(_)) => ComponentKind::Editor,
            Kind::Widget(Widget::Choice(_)) => ComponentKind::Choice,
            Kind::Widget(Widget::Tree(_)) => ComponentKind::Tree,
            Kind::Widget(Widget::Table(_)) => ComponentKind::Table,
            Kind::Widget(Widget::Calendar(_)) => ComponentKind::Calendar,
            Kind::Widget(Widget::Chart(_)) => ComponentKind::Chart,
            Kind::Widget(Widget::Log { .. }) => ComponentKind::Log,
            Kind::Button { .. } => ComponentKind::Button,
            Kind::Grid(_) => ComponentKind::Grid,
            Kind::Dock { .. } => ComponentKind::Dock,
            Kind::Layers { .. } => ComponentKind::Layers,
            Kind::Scroll { .. } => ComponentKind::Scroll,
            Kind::Canvas(_) => ComponentKind::Canvas,
            Kind::Drawing(_) => ComponentKind::Drawing,
        }
    }

    pub(crate) fn desired_rows(&self, width: u16) -> u16 {
        match &self.kind {
            Kind::Row(children) if !children.is_empty() => {
                let columns = usize::from(width);
                let count = children.len();
                children
                    .iter()
                    .take(columns)
                    .enumerate()
                    .map(|(index, child)| {
                        child.desired_rows(
                            (columns / count + usize::from(index < columns % count)) as u16,
                        )
                    })
                    .max()
                    .unwrap_or(0)
            }
            Kind::Row(_) => 0,
            Kind::Column(children) => children
                .iter()
                .map(|child| child.desired_rows(width))
                .fold(0, u16::saturating_add),
            Kind::RichText(text) => text.desired_rows(width),
            Kind::Widget(widget) => widget.rows(),
            Kind::Drawing(drawing) => drawing.rows,
            _ => 1,
        }
    }
}
