use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    ActionId, AttributedRichText, ComponentId, Error, InteractionInput, Key, KeyPhase, KeySymbol,
    Modifiers, RichText, Session, component::Components,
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

/// Whether a registration dispatches and whether binding tables list it.
///
/// A listed unavailable registration can still win discovery precedence,
/// while dispatch falls through to the next enabled registration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingAvailability {
    #[default]
    Enabled,
    Listed,
    Hidden,
}

/// A key binding with optional binding-table presentation metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingRegistration {
    pub binding: KeyBinding,
    /// Chord text shown instead of the formatted shortcut.
    pub display: Option<String>,
    /// Attributed description; the binding label when absent.
    pub description: Option<AttributedRichText>,
    /// Plain text shown dim after the description.
    pub tooltip: Option<String>,
    /// System bindings dispatch normally but are omitted from binding tables.
    pub system: bool,
    pub availability: BindingAvailability,
}

impl BindingRegistration {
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

    pub fn display(mut self, display: impl Into<String>) -> Self {
        self.display = Some(display.into());
        self
    }

    pub fn description(mut self, description: impl Into<AttributedRichText>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn system(mut self, system: bool) -> Self {
        self.system = system;
        self
    }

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
    pub action: ActionId,
    /// Distinct chord labels in winner order.
    pub keys: Vec<String>,
    pub description: AttributedRichText,
    pub tooltip: Option<String>,
    /// False when the row's first alias is listed but unavailable.
    pub available: bool,
}

/// A consecutive run of winning bindings from one namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingTableSection {
    pub heading: Option<String>,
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
    headings: Vec<(Owner, String)>,
}

impl Shortcuts {
    pub(crate) fn hints_for(&self, components: &Components, focus: Option<Key>) -> Vec<KeyBinding> {
        self.display_winners(components, focus)
            .into_iter()
            .map(|(_, registration)| registration.binding.clone())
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
            .map(|(_, registration)| {
                crate::chrome::KeyHint::new(
                    &registration.binding,
                    registration.availability == BindingAvailability::Enabled,
                )
            })
            .collect()
    }

    fn display_winners(
        &self,
        components: &Components,
        focus: Option<Key>,
    ) -> Vec<(Owner, &BindingRegistration)> {
        let context = BindingContext::new(components, focus);
        let mut seen = HashSet::new();
        self.registrations
            .iter()
            .filter_map(|registration| {
                let shortcut = &registration.registration.binding.shortcut;
                seen.insert(shortcut)
                    .then(|| self.winner(shortcut, &context, Purpose::Display))
                    .flatten()
            })
            .collect()
    }

    pub(crate) fn table_for(
        &self,
        components: &Components,
        focus: Option<Key>,
    ) -> Vec<BindingTableSection> {
        let mut sections: Vec<(Owner, BindingTableSection)> = Vec::new();
        for (owner, registration) in self.display_winners(components, focus) {
            if registration.system {
                continue;
            }
            let binding = &registration.binding;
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

    fn winner(
        &self,
        shortcut: &Shortcut,
        context: &BindingContext,
        purpose: Purpose,
    ) -> Option<(Owner, &BindingRegistration)> {
        self.registrations
            .iter()
            .filter(|item| item.registration.binding.shortcut == *shortcut)
            .filter(|item| match item.registration.availability {
                BindingAvailability::Enabled => true,
                BindingAvailability::Listed => purpose == Purpose::Display,
                BindingAvailability::Hidden => false,
            })
            .filter_map(|item| {
                let distance = match item.owner {
                    Owner::Global => usize::MAX,
                    Owner::Screen(id) if Some(id) == context.root => usize::MAX - 1,
                    Owner::Screen(_) => return None,
                    Owner::Component(id) => context.path.iter().position(|&owner| owner == id)?,
                };
                Some((distance, item))
            })
            .max_by_key(|&(distance, item)| {
                (
                    item.registration.binding.priority,
                    std::cmp::Reverse(distance),
                )
            })
            .map(|(_, item)| (item.owner, &item.registration))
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
        if !registration.valid() {
            return Err(Error::InvalidCommand);
        }
        let owner = self.binding_owner(scope)?;
        self.shortcuts.set(owner, registration);
        self.invalidate_bindings();
        Ok(())
    }

    /// Change the availability of a registered owner and shortcut while
    /// keeping its presentation and registration order.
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

    /// The currently winning registrations in declaration order.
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
