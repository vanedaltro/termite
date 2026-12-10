use std::collections::HashMap;

use crate::{Key, ViewError};

/// The kind of a mounted component, as its node was built.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ComponentKind {
    /// A horizontal container.
    Row,
    /// A vertical container.
    Column,
    /// Plain text.
    Label,
    /// Styled text spans.
    RichText,
    /// A text editor or field.
    Editor,
    /// A list, select, options list, radio group or check list.
    Choice,
    /// A tree.
    Tree,
    /// A table.
    Table,
    /// A month calendar.
    Calendar,
    /// A chart.
    Chart,
    /// A Markdown viewer.
    #[serde(rename = "markdown_viewer")]
    Markdown,
    /// A drawing.
    Drawing,
    /// An image.
    Image,
    /// A cell buffer or an immediate-mode region.
    Buffer,
    /// Panes, such as tabs.
    Panes,
    /// A split with resizable panes.
    Split,
    /// A container whose child a transition animates.
    Animated,
    /// The application header.
    Header,
    /// The application footer.
    Footer,
    /// A panel of key bindings.
    KeyPanel,
    /// The help panel.
    HelpPanel,
    /// A separator.
    Separator,
    /// A horizontal or vertical rule.
    Rule,
    /// A placeholder.
    Placeholder,
    /// Large numerals.
    Digits,
    /// Large text.
    BigText,
    /// The welcome screen.
    Welcome,
    /// A loading indicator.
    LoadingIndicator,
    /// A log.
    Log,
    /// A button.
    Button,
    /// A grid layout.
    Grid,
    /// A dock layout.
    Dock,
    /// A stack of layers.
    Layers,
    /// A scroll container.
    Scroll,
    /// A canvas of text commands.
    Canvas,
    /// A custom widget.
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
    /// The component's key.
    pub key: Key,
    /// Which mounting this is: a new mount of the key gets a larger generation.
    pub generation: u64,
}

/// A component in the mounted view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MountedComponent {
    /// The component's identity.
    pub id: ComponentId,
    /// The key of the parent component, or `None` for the root.
    pub parent: Option<Key>,
    /// What kind of component it is.
    pub kind: ComponentKind,
}

/// A change to the mounted components after a view submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    /// A component left the view.
    Unmounted(MountedComponent),
    /// A component joined the view.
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
