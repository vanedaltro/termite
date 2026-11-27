use std::{collections::HashSet, error::Error, fmt};

use crate::Style;

pub type Key = u64;
pub type ActionId = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub(crate) key: Key,
    pub(crate) kind: Kind,
    pub(crate) style: Option<Style>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    Row(Vec<Node>),
    Column(Vec<Node>),
    Label(String),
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
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateKey(key) => write!(f, "duplicate node key {key}"),
            Self::TooDeep => f.write_str("view exceeds the supported nesting depth"),
        }
    }
}

impl Error for ViewError {}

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

    fn new(key: Key, kind: Kind) -> Self {
        Self {
            key,
            kind,
            style: None,
        }
    }

    pub(crate) fn validate(&self) -> Result<Vec<(Key, ActionId)>, ViewError> {
        let mut keys = HashSet::new();
        let mut buttons = Vec::new();
        let mut pending = vec![(self, 0)];
        while let Some((node, depth)) = pending.pop() {
            if depth >= 128 {
                return Err(ViewError::TooDeep);
            }
            if !keys.insert(node.key) {
                return Err(ViewError::DuplicateKey(node.key));
            }
            match &node.kind {
                Kind::Row(children) | Kind::Column(children) => {
                    pending.extend(children.iter().rev().map(|child| (child, depth + 1)));
                }
                Kind::Button {
                    action,
                    enabled: true,
                    ..
                } => buttons.push((node.key, *action)),
                _ => {}
            }
        }
        Ok(buttons)
    }

    pub(crate) fn desired_rows(&self) -> u16 {
        match &self.kind {
            Kind::Row(children) => children.iter().map(Self::desired_rows).max().unwrap_or(0),
            Kind::Column(children) => children
                .iter()
                .map(Self::desired_rows)
                .fold(0, u16::saturating_add),
            _ => 1,
        }
    }
}
