use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    ActionId, ComponentId, Error, InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, Session,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    pub key: KeySymbol,
    #[serde(default)]
    pub modifiers: Modifiers,
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (present, label) in [
            (self.modifiers.control, "Ctrl"),
            (self.modifiers.alt, "Alt"),
            (self.modifiers.shift, "Shift"),
            (self.modifiers.super_key, "Super"),
            (self.modifiers.hyper, "Hyper"),
            (self.modifiers.meta, "Meta"),
        ] {
            if present {
                write!(output, "{label}+")?;
            }
        }
        match &self.key {
            KeySymbol::Character(' ') => output.write_str("Space"),
            KeySymbol::Character(value) => write!(output, "{}", value.to_ascii_uppercase()),
            KeySymbol::Function(value) => write!(output, "F{value}"),
            KeySymbol::Escape => output.write_str("Esc"),
            KeySymbol::Media(value) | KeySymbol::Modifier(value) => output.write_str(value),
            key => write!(output, "{key:?}"),
        }
    }
}

/// A screen binding belongs to the current screen root. Component bindings also
/// apply to descendants of that component while they have focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingScope {
    Global,
    Screen,
    Component(Key),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBinding {
    pub shortcut: Shortcut,
    pub action: ActionId,
    pub label: String,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Global,
    Screen(ComponentId),
    Component(ComponentId),
}

struct Registration {
    owner: Owner,
    binding: KeyBinding,
}

#[derive(Default)]
pub(crate) struct Shortcuts(Vec<Registration>);

impl Shortcuts {
    pub(crate) fn unmount(&mut self, id: ComponentId) {
        self.0.retain(|item| !matches!(item.owner, Owner::Screen(owner) | Owner::Component(owner) if owner == id));
    }

    fn set(&mut self, owner: Owner, binding: KeyBinding) {
        if let Some(existing) = self
            .0
            .iter_mut()
            .find(|item| item.owner == owner && item.binding.shortcut == binding.shortcut)
        {
            existing.binding = binding;
        } else {
            self.0.push(Registration { owner, binding });
        }
    }
}

impl Session {
    pub fn bind_key(&mut self, scope: BindingScope, binding: KeyBinding) -> Result<(), Error> {
        self.ensure_open()?;
        let owner = match scope {
            BindingScope::Global => Owner::Global,
            BindingScope::Screen => Owner::Screen(self.screen_root().ok_or(Error::InvalidTask)?),
            BindingScope::Component(key) => Owner::Component(self.task_owner(key)?),
        };
        self.shortcuts.set(owner, binding);
        self.invalidate(crate::Invalidation::Paint);
        Ok(())
    }

    /// The currently winning registrations in declaration order.
    pub fn key_hints(&self) -> Result<Vec<KeyBinding>, Error> {
        self.ensure_open()?;
        let mut seen = HashSet::new();
        Ok(self
            .shortcuts
            .0
            .iter()
            .filter_map(|item| {
                let chord = &item.binding.shortcut;
                if !seen.insert(chord) {
                    return None;
                }
                self.winning_binding(chord).cloned()
            })
            .collect())
    }

    pub(crate) fn shortcut_action(&self, input: &InteractionInput) -> Option<ActionId> {
        let InteractionInput::Key {
            key,
            modifiers,
            phase,
        } = input
        else {
            return None;
        };
        if *phase == KeyPhase::Release {
            return None;
        }
        let binding = self.winning_binding(&Shortcut {
            key: key.clone(),
            modifiers: *modifiers,
        })?;
        (*phase == KeyPhase::Press || binding.repeat).then_some(binding.action)
    }

    fn screen_root(&self) -> Option<ComponentId> {
        self.components().first().map(|node| node.id)
    }

    fn winning_binding(&self, shortcut: &Shortcut) -> Option<&KeyBinding> {
        let root = self.screen_root();
        let mut path = Vec::new();
        let mut cursor = self.focused_key();
        while let Some(node) = cursor.and_then(|key| self.component(key)) {
            path.push(node.id);
            cursor = node.parent;
        }

        self.shortcuts
            .0
            .iter()
            .filter(|item| item.binding.shortcut == *shortcut)
            .filter_map(|item| {
                let distance = match item.owner {
                    Owner::Global => usize::MAX,
                    Owner::Screen(id) if Some(id) == root => usize::MAX - 1,
                    Owner::Screen(_) => return None,
                    Owner::Component(id) => path.iter().position(|&owner| owner == id)?,
                };
                Some((distance, &item.binding))
            })
            .max_by_key(|&(distance, binding)| (binding.priority, std::cmp::Reverse(distance)))
            .map(|(_, binding)| binding)
    }
}
