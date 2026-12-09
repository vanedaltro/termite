use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    ActionId, AttributedRichText, ComponentId, Error, InteractionInput, Key, KeyPhase, KeySymbol,
    Modifiers, RichText, Session, component::Components,
};

/// A key chord: a key and the modifiers held with it. It displays as text such as `Ctrl+S`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    /// The key.
    pub key: KeySymbol,
    /// The modifiers that must be held.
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
    /// Applies on every screen.
    Global,
    /// Applies on the current screen.
    Screen,
    /// Applies while this component or a descendant has focus.
    Component(Key),
}

/// A shortcut that reports an action.
///
/// ```
/// use termite::{BindingScope, KeyBinding, KeySymbol, Modifiers, Session, Shortcut, Size, Theme};
///
/// # fn main() -> Result<(), termite::Error> {
/// let save = Shortcut {
///     key: KeySymbol::Character('s'),
///     modifiers: Modifiers { control: true, ..Modifiers::default() },
/// };
/// assert_eq!(save.to_string(), "Ctrl+S");
/// let mut session = Session::headless(Size::new(20, 2), Theme::default())?;
/// session.bind_key(BindingScope::Global, KeyBinding::new(save, 7, "Save"))?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBinding {
    /// The chord.
    pub shortcut: Shortcut,
    /// The action the chord reports.
    pub action: ActionId,
    /// The description in the footer and binding tables.
    pub label: String,
    /// Among registrations for the same chord, the highest priority wins.
    #[serde(default)]
    pub priority: i32,
    /// Also report the action on key repeats, not only on presses.
    #[serde(default)]
    pub repeat: bool,
    /// A stable identifier that a [`Keymap`] entry can remap to other chords.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

impl KeyBinding {
    /// A binding of `shortcut` to `action` with the description `label`.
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

    /// Set the priority among registrations for the same chord.
    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    /// Also report the action on key repeats.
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
    /// An empty keymap.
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

    /// The replacement chords for `id`, if any.
    pub fn get(&self, id: &str) -> Option<&[Shortcut]> {
        self.0.get(id).map(Vec::as_slice)
    }

    /// Every identifier and its chords.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[Shortcut])> {
        self.0
            .iter()
            .map(|(id, chords)| (id.as_str(), chords.as_slice()))
    }

    /// The number of identifiers.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the keymap has no entries.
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

/// Whether a registration dispatches and whether binding tables list it.
///
/// A listed unavailable registration can still win discovery precedence,
/// while dispatch falls through to the next enabled registration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingAvailability {
    /// The binding dispatches and is listed.
    #[default]
    Enabled,
    /// The binding is listed but does not dispatch.
    Listed,
    /// The binding neither dispatches nor is listed.
    Hidden,
}

/// A key binding with optional binding-table presentation metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingRegistration {
    /// The key binding.
    pub binding: KeyBinding,
    /// Chord text shown instead of the formatted shortcut.
    pub display: Option<String>,
    /// Attributed description; the binding label when absent.
    pub description: Option<AttributedRichText>,
    /// Plain text shown dim after the description.
    pub tooltip: Option<String>,
    /// System bindings dispatch normally but are omitted from binding tables.
    pub system: bool,
    /// Whether the binding dispatches and whether tables list it.
    pub availability: BindingAvailability,
}

impl BindingRegistration {
    /// A registration of `binding` with no presentation overrides.
    pub fn new(binding: KeyBinding) -> Self {
        Self {
            binding,
            display: None,
            description: None,
            tooltip: None,
            system: false,
            availability: BindingAvailability::Enabled,
        }
    }

    /// Show this chord text instead of the formatted shortcut.
    pub fn display(mut self, display: impl Into<String>) -> Self {
        self.display = Some(display.into());
        self
    }

    /// Set an attributed description in place of the binding label.
    pub fn description(mut self, description: impl Into<AttributedRichText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Show plain text dim after the description.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Omit the binding from binding tables while it still dispatches.
    pub fn system(mut self, system: bool) -> Self {
        self.system = system;
        self
    }

    /// Set whether the binding dispatches and whether tables list it.
    pub fn availability(mut self, availability: BindingAvailability) -> Self {
        self.availability = availability;
        self
    }

    fn valid(&self) -> bool {
        let text = |value: &str| !value.chars().any(char::is_control);
        self.display
            .as_deref()
            .is_none_or(|display| !display.trim().is_empty() && text(display))
            && self.tooltip.as_deref().is_none_or(text)
            && self.description.as_ref().is_none_or(|description| {
                description
                    .as_text()
                    .spans
                    .iter()
                    .all(|span| text(&span.text))
            })
    }
}

/// One row of a binding table: the aliases of one action in one namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingTableRow {
    /// The action.
    pub action: ActionId,
    /// Distinct chord labels in winner order.
    pub keys: Vec<String>,
    /// The description.
    pub description: AttributedRichText,
    /// Plain text shown dim after the description.
    pub tooltip: Option<String>,
    /// False when the row's first alias is listed but unavailable.
    pub available: bool,
}

/// A consecutive run of winning bindings from one namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingTableSection {
    /// The namespace heading, if any.
    pub heading: Option<String>,
    /// The rows.
    pub rows: Vec<BindingTableRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Global,
    Screen(ComponentId),
    Component(ComponentId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Dispatch,
    Display,
}

struct Registration {
    owner: Owner,
    registration: BindingRegistration,
}

#[derive(Default)]
pub(crate) struct Shortcuts {
    registrations: Vec<Registration>,
    keymap: Keymap,
    headings: Vec<(Owner, String)>,
}

impl Shortcuts {
    /// The chords that currently reach a registration: its keymap entry, or
    /// the declared chord when the keymap does not name its identifier.
    fn chords<'a>(&'a self, registration: &'a Registration) -> &'a [Shortcut] {
        self.remapped(registration).unwrap_or(std::slice::from_ref(
            &registration.registration.binding.shortcut,
        ))
    }

    fn remapped(&self, registration: &Registration) -> Option<&[Shortcut]> {
        registration
            .registration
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
                    && self.remapped(other).is_some_and(|chords| {
                        chords.contains(&registration.registration.binding.shortcut)
                    })
            })
    }

    fn reaches(&self, registration: &Registration, shortcut: &Shortcut) -> bool {
        self.chords(registration).contains(shortcut) && !self.shadowed(registration)
    }

    /// The displayed winners with the effective chord each one is reached by.
    /// The returned bindings carry that chord.
    fn display_winners(
        &self,
        components: &Components,
        focus: Option<Key>,
    ) -> Vec<(Owner, &BindingRegistration, KeyBinding)> {
        let context = BindingContext::new(components, focus);
        let mut seen = HashSet::new();
        let mut winners = Vec::new();
        for registration in &self.registrations {
            for shortcut in self.chords(registration) {
                if !seen.insert(shortcut) {
                    continue;
                }
                if let Some((owner, winner)) = self.winner(shortcut, &context, Purpose::Display) {
                    winners.push((
                        owner,
                        winner,
                        KeyBinding {
                            shortcut: shortcut.clone(),
                            ..winner.binding.clone()
                        },
                    ));
                }
            }
        }
        winners
    }

    pub(crate) fn hints_for(&self, components: &Components, focus: Option<Key>) -> Vec<KeyBinding> {
        self.display_winners(components, focus)
            .into_iter()
            .map(|(_, _, binding)| binding)
            .collect()
    }

    /// The displayed winners as chrome hints; listed-unavailable winners are
    /// shown without a dispatch target.
    pub(crate) fn chrome_hints(
        &self,
        components: &Components,
        focus: Option<Key>,
    ) -> Vec<crate::chrome::KeyHint> {
        self.display_winners(components, focus)
            .into_iter()
            .map(|(_, registration, binding)| {
                crate::chrome::KeyHint::new(
                    &binding,
                    registration.availability == BindingAvailability::Enabled,
                )
            })
            .collect()
    }

    pub(crate) fn table_for(
        &self,
        components: &Components,
        focus: Option<Key>,
    ) -> Vec<BindingTableSection> {
        let mut sections: Vec<(Owner, BindingTableSection)> = Vec::new();
        for (owner, registration, binding) in self.display_winners(components, focus) {
            if registration.system {
                continue;
            }
            let description = registration
                .description
                .clone()
                .unwrap_or_else(|| RichText::plain(binding.label.clone()).into());
            let empty = description
                .as_text()
                .spans
                .iter()
                .all(|span| span.text.is_empty());
            if empty && registration.tooltip.as_deref().is_none_or(str::is_empty) {
                continue;
            }
            let key = registration
                .display
                .clone()
                .unwrap_or_else(|| crate::chrome::chord_label(&binding.shortcut));
            if sections.last().is_none_or(|(last, _)| *last != owner) {
                sections.push((
                    owner,
                    BindingTableSection {
                        heading: self.heading(owner).map(str::to_owned),
                        rows: Vec::new(),
                    },
                ));
            }
            let rows = &mut sections.last_mut().expect("section pushed").1.rows;
            let available = registration.availability == BindingAvailability::Enabled;
            if let Some(row) = rows.iter_mut().find(|row| row.action == binding.action) {
                if !row.keys.contains(&key) {
                    row.keys.push(key);
                }
                // A merged row is available when any of its chords dispatches.
                row.available |= available;
            } else {
                rows.push(BindingTableRow {
                    action: binding.action,
                    keys: vec![key],
                    description,
                    tooltip: registration
                        .tooltip
                        .clone()
                        .filter(|tooltip| !tooltip.is_empty()),
                    available,
                });
            }
        }
        sections.into_iter().map(|(_, section)| section).collect()
    }

    fn heading(&self, owner: Owner) -> Option<&str> {
        self.headings
            .iter()
            .find_map(|(item, heading)| (*item == owner).then_some(heading.as_str()))
    }

    /// The highest priority, nearest registration for a chord. Ties keep the
    /// earliest registration.
    fn winner(
        &self,
        shortcut: &Shortcut,
        context: &BindingContext,
        purpose: Purpose,
    ) -> Option<(Owner, &BindingRegistration)> {
        let mut best: Option<((i32, std::cmp::Reverse<usize>), &Registration)> = None;
        for item in &self.registrations {
            let eligible = match item.registration.availability {
                BindingAvailability::Enabled => true,
                BindingAvailability::Listed => purpose == Purpose::Display,
                BindingAvailability::Hidden => false,
            };
            if !eligible || !self.reaches(item, shortcut) {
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
            let rank = (
                item.registration.binding.priority,
                std::cmp::Reverse(distance),
            );
            if best.as_ref().is_none_or(|(current, _)| rank > *current) {
                best = Some((rank, item));
            }
        }
        best.map(|(_, item)| (item.owner, &item.registration))
    }

    pub(crate) fn unmount(&mut self, id: ComponentId) {
        let mounted = |owner: &Owner| !matches!(owner, Owner::Screen(owner) | Owner::Component(owner) if *owner == id);
        self.registrations.retain(|item| mounted(&item.owner));
        self.headings.retain(|(owner, _)| mounted(owner));
    }

    fn set(&mut self, owner: Owner, registration: BindingRegistration) {
        if let Some(existing) = self.registrations.iter_mut().find(|item| {
            item.owner == owner
                && item.registration.binding.shortcut == registration.binding.shortcut
        }) {
            existing.registration = registration;
        } else {
            self.registrations.push(Registration {
                owner,
                registration,
            });
        }
    }

    /// Remove the global registrations of `actions`.
    pub(crate) fn remove_global(&mut self, actions: &[ActionId]) {
        self.registrations.retain(|item| {
            item.owner != Owner::Global || !actions.contains(&item.registration.binding.action)
        });
    }

    fn set_availability(
        &mut self,
        owner: Owner,
        shortcut: &Shortcut,
        availability: BindingAvailability,
    ) -> bool {
        self.registrations
            .iter_mut()
            .find(|item| item.owner == owner && item.registration.binding.shortcut == *shortcut)
            .map(|item| item.registration.availability = availability)
            .is_some()
    }

    fn set_heading(&mut self, owner: Owner, heading: Option<String>) {
        self.headings.retain(|(item, _)| *item != owner);
        if let Some(heading) = heading {
            self.headings.push((owner, heading));
        }
    }

    /// Declared bindings that the keymap currently shadows, in registration order.
    fn shadowed_bindings(&self) -> Vec<KeyBinding> {
        self.registrations
            .iter()
            .filter(|registration| self.shadowed(registration))
            .map(|registration| registration.registration.binding.clone())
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
    fn binding_owner(&self, scope: BindingScope) -> Result<Owner, Error> {
        Ok(match scope {
            BindingScope::Global => Owner::Global,
            BindingScope::Screen => Owner::Screen(self.screen_root().ok_or(Error::InvalidTask)?),
            BindingScope::Component(key) => Owner::Component(self.task_owner(key)?),
        })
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

    /// Register `binding` in `scope`.
    pub fn bind_key(&mut self, scope: BindingScope, binding: KeyBinding) -> Result<(), Error> {
        self.register_binding(scope, BindingRegistration::new(binding))
    }

    /// Register a binding with binding-table presentation metadata.
    ///
    /// Registering the same owner and shortcut again replaces the earlier
    /// registration, including its metadata, at its original position.
    pub fn register_binding(
        &mut self,
        scope: BindingScope,
        registration: BindingRegistration,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        if let Some(id) = &registration.binding.id {
            validate_id(id)?;
        }
        if !registration.valid() {
            return Err(Error::InvalidCommand);
        }
        let owner = self.binding_owner(scope)?;
        self.shortcuts.set(owner, registration);
        self.invalidate_bindings();
        Ok(())
    }

    /// Change the availability of a registered owner and declared shortcut
    /// while keeping its presentation and registration order.
    pub fn set_binding_availability(
        &mut self,
        scope: BindingScope,
        shortcut: &Shortcut,
        availability: BindingAvailability,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let owner = self.binding_owner(scope)?;
        if !self
            .shortcuts
            .set_availability(owner, shortcut, availability)
        {
            return Err(Error::InvalidCommand);
        }
        self.invalidate_bindings();
        Ok(())
    }

    /// Name a binding namespace in binding tables. Screen and component
    /// headings are dropped with their mounted owner.
    pub fn set_binding_heading(
        &mut self,
        scope: BindingScope,
        heading: Option<String>,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        if heading.as_deref().is_some_and(|heading| {
            heading.trim().is_empty() || heading.chars().any(char::is_control)
        }) {
            return Err(Error::InvalidCommand);
        }
        let owner = self.binding_owner(scope)?;
        self.shortcuts.set_heading(owner, heading);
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

    /// The keymap in use.
    pub fn keymap(&self) -> Result<Keymap, Error> {
        self.ensure_open()?;
        Ok(self.shortcuts.keymap.clone())
    }

    /// The currently winning registrations in declaration order. A remapped
    /// binding is reported once for each effective chord, carrying that chord.
    pub fn key_hints(&self) -> Result<Vec<KeyBinding>, Error> {
        self.ensure_open()?;
        Ok(self
            .shortcuts
            .hints_for(&self.components, self.focused_key()))
    }

    /// The binding table shown by panels that use the table presentation.
    pub fn binding_table(&self) -> Result<Vec<BindingTableSection>, Error> {
        self.ensure_open()?;
        Ok(self
            .shortcuts
            .table_for(&self.components, self.focused_key()))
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
        let (_, registration) = self.shortcuts.winner(
            &Shortcut {
                key: key.clone(),
                modifiers: *modifiers,
            },
            &BindingContext::new(&self.components, self.focused_key()),
            Purpose::Dispatch,
        )?;
        let binding = &registration.binding;
        (*phase == KeyPhase::Press || binding.repeat).then_some(binding.action)
    }

    pub(crate) fn screen_root(&self) -> Option<ComponentId> {
        self.components().first().map(|node| node.id)
    }
}
