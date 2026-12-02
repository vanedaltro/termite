use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    ActionId, ComponentId, Error, InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, Session,
    component::Components,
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
    /// A stable identifier that a [`Keymap`] entry can remap to other chords.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

impl KeyBinding {
    pub fn new(shortcut: Shortcut, action: ActionId, label: impl Into<String>) -> Self {
        Self {
            shortcut,
            action,
            label: label.into(),
            priority: 0,
            repeat: false,
            id: None,
        }
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    /// Identifies the binding so that a keymap can replace its chord.
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// Replacement chords for identified bindings. An entry replaces the declared
/// chord of every registration that carries its identifier, in every scope.
/// Entries may name identifiers that are not registered yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Keymap(BTreeMap<String, Vec<Shortcut>>);

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces the chords for one binding identifier.
    pub fn with_entry(
        mut self,
        id: impl Into<String>,
        chords: impl IntoIterator<Item = Shortcut>,
    ) -> Self {
        self.0.insert(id.into(), chords.into_iter().collect());
        self
    }

    pub fn get(&self, id: &str) -> Option<&[Shortcut]> {
        self.0.get(id).map(Vec::as_slice)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &[Shortcut])> {
        self.0
            .iter()
            .map(|(id, chords)| (id.as_str(), chords.as_slice()))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn validate(&self) -> Result<(), Error> {
        for (id, chords) in &self.0 {
            validate_id(id)?;
            let mut seen = HashSet::new();
            if chords.is_empty() || !chords.iter().all(|chord| seen.insert(chord)) {
                return Err(Error::InvalidKeymap);
            }
        }
        Ok(())
    }
}

fn validate_id(id: &str) -> Result<(), Error> {
    if id.trim().is_empty() {
        Err(Error::InvalidKeymap)
    } else {
        Ok(())
    }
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
pub(crate) struct Shortcuts {
    registrations: Vec<Registration>,
    keymap: Keymap,
}

impl Shortcuts {
    /// The chords that currently reach a registration: its keymap entry, or
    /// the declared chord when the keymap does not name its identifier.
    fn chords<'a>(&'a self, registration: &'a Registration) -> &'a [Shortcut] {
        self.remapped(registration)
            .unwrap_or(std::slice::from_ref(&registration.binding.shortcut))
    }

    fn remapped(&self, registration: &Registration) -> Option<&[Shortcut]> {
        registration
            .binding
            .id
            .as_deref()
            .and_then(|id| self.keymap.get(id))
    }

    /// A registration that keeps its declared chord loses it to a remapped
    /// registration of the same owner that takes that chord.
    fn shadowed(&self, registration: &Registration) -> bool {
        self.remapped(registration).is_none()
            && self.registrations.iter().any(|other| {
                other.owner == registration.owner
                    && self
                        .remapped(other)
                        .is_some_and(|chords| chords.contains(&registration.binding.shortcut))
            })
    }

    fn reaches(&self, registration: &Registration, shortcut: &Shortcut) -> bool {
        self.chords(registration).contains(shortcut) && !self.shadowed(registration)
    }

    pub(crate) fn hints_for(&self, components: &Components, focus: Option<Key>) -> Vec<KeyBinding> {
        let context = BindingContext::new(components, focus);
        let mut seen = HashSet::new();
        let mut hints = Vec::new();
        for registration in &self.registrations {
            for shortcut in self.chords(registration) {
                if !seen.insert(shortcut) {
                    continue;
                }
                if let Some(winner) = self.winner(shortcut, &context) {
                    hints.push(KeyBinding {
                        shortcut: shortcut.clone(),
                        ..winner.clone()
                    });
                }
            }
        }
        hints
    }

    /// The highest priority, nearest registration for a chord. Ties keep the
    /// earliest registration.
    fn winner(&self, shortcut: &Shortcut, context: &BindingContext) -> Option<&KeyBinding> {
        let mut best: Option<((i32, std::cmp::Reverse<usize>), &KeyBinding)> = None;
        for item in &self.registrations {
            if !self.reaches(item, shortcut) {
                continue;
            }
            let distance = match item.owner {
                Owner::Global => usize::MAX,
                Owner::Screen(id) if Some(id) == context.root => usize::MAX - 1,
                Owner::Screen(_) => continue,
                Owner::Component(id) => match context.path.iter().position(|&owner| owner == id) {
                    Some(distance) => distance,
                    None => continue,
                },
            };
            let rank = (item.binding.priority, std::cmp::Reverse(distance));
            if best.as_ref().is_none_or(|(current, _)| rank > *current) {
                best = Some((rank, &item.binding));
            }
        }
        best.map(|(_, binding)| binding)
    }

    pub(crate) fn unmount(&mut self, id: ComponentId) {
        self.registrations.retain(|item| !matches!(item.owner, Owner::Screen(owner) | Owner::Component(owner) if owner == id));
    }

    fn set(&mut self, owner: Owner, binding: KeyBinding) {
        if let Some(existing) = self
            .registrations
            .iter_mut()
            .find(|item| item.owner == owner && item.binding.shortcut == binding.shortcut)
        {
            existing.binding = binding;
        } else {
            self.registrations.push(Registration { owner, binding });
        }
    }

    /// Declared bindings that the keymap currently shadows, in registration order.
    fn shadowed_bindings(&self) -> Vec<KeyBinding> {
        self.registrations
            .iter()
            .filter(|registration| self.shadowed(registration))
            .map(|registration| registration.binding.clone())
            .collect()
    }
}

struct BindingContext {
    root: Option<ComponentId>,
    path: Vec<ComponentId>,
}

impl BindingContext {
    fn new(components: &Components, focus: Option<Key>) -> Self {
        Self {
            root: components.list().first().map(|node| node.id),
            path: components
                .ancestors_including(focus)
                .map(|node| node.id)
                .collect(),
        }
    }
}

impl Session {
    pub fn bind_key(&mut self, scope: BindingScope, binding: KeyBinding) -> Result<(), Error> {
        self.ensure_open()?;
        if let Some(id) = &binding.id {
            validate_id(id)?;
        }
        let owner = match scope {
            BindingScope::Global => Owner::Global,
            BindingScope::Screen => Owner::Screen(self.screen_root().ok_or(Error::InvalidTask)?),
            BindingScope::Component(key) => Owner::Component(self.task_owner(key)?),
        };
        self.shortcuts.set(owner, binding);
        self.invalidate_bindings();
        Ok(())
    }

    /// Replaces the whole keymap in one step. Each identified binding takes
    /// its entry's chords and bindings without an entry keep their declared
    /// chord. A rejected keymap leaves the previous one in place. Returns the
    /// declared bindings that lose their chord to a remapped binding of the
    /// same owner.
    pub fn set_keymap(&mut self, keymap: Keymap) -> Result<Vec<KeyBinding>, Error> {
        self.ensure_open()?;
        keymap.validate()?;
        self.shortcuts.keymap = keymap;
        self.invalidate_bindings();
        Ok(self.shortcuts.shadowed_bindings())
    }

    /// Merges entries into the keymap, replacing entries with the same
    /// identifier, and applies the result as [`Session::set_keymap`] does.
    pub fn update_keymap(&mut self, keymap: Keymap) -> Result<Vec<KeyBinding>, Error> {
        self.ensure_open()?;
        keymap.validate()?;
        let mut merged = self.shortcuts.keymap.clone();
        merged.0.extend(keymap.0);
        self.set_keymap(merged)
    }

    pub fn keymap(&self) -> Result<Keymap, Error> {
        self.ensure_open()?;
        Ok(self.shortcuts.keymap.clone())
    }

    fn invalidate_bindings(&mut self) {
        self.invalidate(
            if self
                .frame
                .as_ref()
                .is_some_and(|frame| frame.chrome_measurements.hints)
            {
                crate::Invalidation::Layout
            } else {
                crate::Invalidation::Paint
            },
        );
    }

    /// The currently winning registrations in declaration order. A remapped
    /// binding is reported once for each effective chord, carrying that chord.
    pub fn key_hints(&self) -> Result<Vec<KeyBinding>, Error> {
        self.ensure_open()?;
        Ok(self
            .shortcuts
            .hints_for(&self.components, self.focused_key()))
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
        let binding = self.shortcuts.winner(
            &Shortcut {
                key: key.clone(),
                modifiers: *modifiers,
            },
            &BindingContext::new(&self.components, self.focused_key()),
        )?;
        (*phase == KeyPhase::Press || binding.repeat).then_some(binding.action)
    }

    pub(crate) fn screen_root(&self) -> Option<ComponentId> {
        self.components().first().map(|node| node.id)
    }
}
