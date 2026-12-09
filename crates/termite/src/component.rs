use std::collections::HashMap;

use crate::{Key, ViewError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Row,
    Column,
    Label,
    RichText,
    Editor,
    Choice,
    Tree,
    Table,
    Calendar,
    Chart,
    #[serde(rename = "markdown_viewer")]
    Markdown,
    Drawing,
    Image,
    Buffer,
    Panes,
    Split,
    Animated,
    Header,
    Footer,
    KeyPanel,
    HelpPanel,
    Separator,
    Rule,
    Placeholder,
    Digits,
    BigText,
    Welcome,
    LoadingIndicator,
    Log,
    Button,
    Grid,
    Dock,
    Layers,
    Scroll,
    Canvas,
    Custom,
}

impl ComponentKind {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Row => "row",
            Self::Column => "column",
            Self::Label => "label",
            Self::RichText => "rich_text",
            Self::Editor => "editor",
            Self::Choice => "choice",
            Self::Tree => "tree",
            Self::Table => "table",
            Self::Calendar => "calendar",
            Self::Chart => "chart",
            Self::Markdown => "markdown_viewer",
            Self::Drawing => "drawing",
            Self::Image => "image",
            Self::Buffer => "buffer",
            Self::Panes => "panes",
            Self::Split => "split",
            Self::Animated => "animated",
            Self::Header => "header",
            Self::Footer => "footer",
            Self::KeyPanel => "key_panel",
            Self::HelpPanel => "help_panel",
            Self::Separator => "separator",
            Self::Rule => "rule",
            Self::Placeholder => "placeholder",
            Self::Digits => "digits",
            Self::BigText => "big_text",
            Self::Welcome => "welcome",
            Self::LoadingIndicator => "loading_indicator",
            Self::Log => "log",
            Self::Button => "button",
            Self::Grid => "grid",
            Self::Dock => "dock",
            Self::Layers => "layers",
            Self::Scroll => "scroll",
            Self::Canvas => "canvas",
            Self::Custom => "custom",
        }
    }
}

/// Identifies one mounting of a keyed component within its session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub struct ComponentId {
    pub key: Key,
    pub generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MountedComponent {
    pub id: ComponentId,
    pub parent: Option<Key>,
    pub kind: ComponentKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    Unmounted(MountedComponent),
    Mounted(MountedComponent),
}

pub(crate) struct ComponentDescription {
    pub(crate) key: Key,
    pub(crate) parent: Option<Key>,
    pub(crate) kind: ComponentKind,
}

#[derive(Default)]
pub(crate) struct Components {
    mounted: Vec<MountedComponent>,
    indices: HashMap<Key, usize>,
    generation: u64,
}

impl Components {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn starting_at(generation: u64) -> Self {
        Self {
            generation,
            ..Self::default()
        }
    }

    pub(crate) fn raise_generation(&mut self, minimum: u64) {
        self.generation = self.generation.max(minimum);
    }

    pub(crate) fn reconcile(
        &mut self,
        descriptions: Vec<ComponentDescription>,
    ) -> Result<Vec<Lifecycle>, ViewError> {
        let mut generation = self.generation;
        let mut mounted = Vec::with_capacity(descriptions.len());
        let mut indices = HashMap::with_capacity(descriptions.len());
        let mut new_mounts = Vec::new();

        for description in descriptions {
            let ComponentDescription { key, parent, kind } = description;
            let previous = self.get(key).filter(|component| component.kind == kind);
            let id = if let Some(component) = previous {
                component.id
            } else {
                generation = generation.checked_add(1).ok_or(ViewError::TooManyMounts)?;
                ComponentId { key, generation }
            };
            let component = MountedComponent { id, parent, kind };
            if previous.is_none() {
                new_mounts.push(Lifecycle::Mounted(component));
            }
            indices.insert(key, mounted.len());
            mounted.push(component);
        }

        let mut changes = Vec::new();
        for component in self.mounted.iter().rev() {
            let retained = indices
                .get(&component.id.key)
                .is_some_and(|&index| mounted[index].id == component.id);
            if !retained {
                changes.push(Lifecycle::Unmounted(*component));
            }
        }
        changes.extend(new_mounts);
        *self = Self {
            mounted,
            indices,
            generation,
        };
        Ok(changes)
    }

    pub(crate) fn get(&self, key: Key) -> Option<MountedComponent> {
        self.indices.get(&key).map(|&index| self.mounted[index])
    }

    pub(crate) fn authored_index(&self, key: Key) -> Option<usize> {
        self.indices.get(&key).copied()
    }

    pub(crate) fn list(&self) -> &[MountedComponent] {
        &self.mounted
    }

    pub(crate) fn ancestors_including(
        &self,
        key: Option<Key>,
    ) -> impl Iterator<Item = MountedComponent> + '_ {
        std::iter::successors(key.and_then(|key| self.get(key)), |node| {
            node.parent.and_then(|parent| self.get(parent))
        })
    }

    pub(crate) fn clear(&mut self) {
        self.mounted.clear();
        self.indices.clear();
    }
}
