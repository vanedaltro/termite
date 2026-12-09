use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    ActionId, ComponentId, Error, Key, RichText, Session, Style, ViewError,
    view::{Kind, Node},
};

/// What a committed reactive update invalidates.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Invalidation {
    #[default]
    None,
    Paint,
    Layout,
}

/// What to refresh when a watched value changes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactiveEffect {
    #[default]
    None,
    Paint,
    Layout,
    Recompose,
}

/// Changes to a mounted component. These edits never replace its identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Property {
    Text(String),
    Style(Option<Style>),
    BorderTitle(Option<RichText>),
    BorderSubtitle(Option<RichText>),
    Scroll {
        x: u16,
        y: u16,
    },
    /// Replace or clear automatic tooltip content. A visible tooltip repaints on its next frame.
    Tooltip(Option<crate::AttributedRichText>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub key: Key,
    pub property: Property,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Changes {
    pub keys: Vec<Key>,
    pub invalidation: Invalidation,
}

impl Node {
    pub(crate) fn apply_update(
        &mut self,
        change: &Update,
        text_invalidation: Invalidation,
    ) -> Result<Invalidation, ViewError> {
        let Some(node) = self.find_mut(change.key) else {
            return Err(ViewError::UnknownComponent(change.key));
        };
        match (&change.property, &mut node.kind) {
            (Property::Style(style), _) => replace(&mut node.style, style, Invalidation::Paint),
            (Property::BorderTitle(title), _) => {
                Ok(replace_legacy_caption(&mut node.border_title, title))
            }
            (Property::BorderSubtitle(subtitle), _) => {
                Ok(replace_legacy_caption(&mut node.border_subtitle, subtitle))
            }
            (Property::Tooltip(tooltip), _) => {
                replace(&mut node.tooltip, tooltip, Invalidation::Paint)
            }
            (Property::Text(value), Kind::Label(text) | Kind::Button { text, .. }) => {
                replace(text, value, text_invalidation)
            }
            (
                Property::Scroll { x, y },
                Kind::Scroll {
                    x: old_x, y: old_y, ..
                },
            ) => {
                if (*old_x, *old_y) == (*x, *y) {
                    return Ok(Invalidation::None);
                }
                (*old_x, *old_y) = (*x, *y);
                Ok(Invalidation::Layout)
            }
            _ => Err(ViewError::UnsupportedProperty(change.key)),
        }
    }

    pub(crate) fn apply_attributed_caption(
        &mut self,
        key: Key,
        title: bool,
        text: &Option<crate::AttributedRichText>,
    ) -> Result<Invalidation, ViewError> {
        let node = self.find_mut(key).ok_or(ViewError::UnknownComponent(key))?;
        let target = if title {
            &mut node.border_title
        } else {
            &mut node.border_subtitle
        };
        replace(target, text, Invalidation::Paint)
    }
}

fn replace_legacy_caption(
    target: &mut Option<crate::AttributedRichText>,
    value: &Option<RichText>,
) -> Invalidation {
    if target.as_ref().map(crate::AttributedRichText::as_text) == value.as_ref()
        && !target
            .as_ref()
            .is_some_and(crate::AttributedRichText::has_attributes)
    {
        return Invalidation::None;
    }
    *target = value.clone().map(Into::into);
    Invalidation::Paint
}

fn replace<T: PartialEq + Clone>(
    target: &mut T,
    value: &T,
    invalidation: Invalidation,
) -> Result<Invalidation, ViewError> {
    if target == value {
        return Ok(Invalidation::None);
    }
    target.clone_from(value);
    Ok(invalidation)
}

/// Validation applied to each input value before a transaction commits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReactiveRule {
    #[default]
    Any,
    Boolean,
    Integer {
        min: Option<i64>,
        max: Option<i64>,
    },
    Text {
        min_length: Option<usize>,
        max_length: Option<usize>,
    },
}

impl ReactiveRule {
    fn accepts(&self, value: &Value) -> bool {
        match self {
            Self::Any => true,
            Self::Boolean => value.is_boolean(),
            Self::Integer { min, max } => value.as_i64().is_some_and(|number| {
                min.is_none_or(|min| number >= min) && max.is_none_or(|max| number <= max)
            }),
            Self::Text {
                min_length,
                max_length,
            } => value.as_str().is_some_and(|text| {
                // Grapheme clusters, as the field `length` validator counts.
                let len = crate::text::clusters(text).count();
                min_length.is_none_or(|min| len >= min) && max_length.is_none_or(|max| len <= max)
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactiveTerm {
    Name(String),
    Value(Value),
}

/// A deterministic expression over literals and earlier reactive definitions.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReactiveExpression {
    Copy {
        value: ReactiveTerm,
    },
    Sum {
        terms: Vec<ReactiveTerm>,
    },
    Concat {
        terms: Vec<ReactiveTerm>,
    },
    Equals {
        left: ReactiveTerm,
        right: ReactiveTerm,
    },
    Choose {
        condition: String,
        when_true: Value,
        when_false: Value,
    },
}

impl ReactiveExpression {
    fn evaluate(&self, resolve_name: impl Fn(&str) -> Option<Value>) -> Option<Value> {
        let resolve = |term: &ReactiveTerm| match term {
            ReactiveTerm::Name(name) => resolve_name(name),
            ReactiveTerm::Value(value) => Some(value.clone()),
        };
        match self {
            Self::Copy { value } => resolve(value),
            Self::Sum { terms } => terms
                .iter()
                .try_fold(0i64, |total, term| {
                    total.checked_add(resolve(term)?.as_i64()?)
                })
                .map(Value::from),
            Self::Concat { terms } => {
                let mut text = String::new();
                for term in terms {
                    let value = resolve(term)?;
                    match &value {
                        Value::String(part) => text.push_str(part),
                        Value::Number(_) | Value::Bool(_) => text.push_str(&value.to_string()),
                        _ => return None,
                    }
                }
                Some(Value::String(text))
            }
            Self::Equals { left, right } => Some(Value::Bool(resolve(left)? == resolve(right)?)),
            Self::Choose {
                condition,
                when_true,
                when_false,
            } => Some(
                if resolve_name(condition)?.as_bool()? {
                    when_true
                } else {
                    when_false
                }
                .clone(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactiveEdit {
    pub name: String,
    pub value: Value,
}

/// One registered watcher action after a state transaction commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReactiveNotification {
    pub owner: ComponentId,
    pub action: ActionId,
    pub name: String,
    pub previous: Value,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReactiveError {
    InvalidName,
    Unknown(String),
    Duplicate(String),
    ReadOnly(String),
    Validation(String),
    Expression(String),
}

impl std::fmt::Display for ReactiveError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName => output.write_str("reactive value names must be nonempty"),
            Self::Unknown(name) => write!(output, "unknown reactive value {name:?}"),
            Self::Duplicate(name) => write!(output, "reactive value {name:?} already exists"),
            Self::ReadOnly(name) => write!(output, "derived reactive value {name:?} is read-only"),
            Self::Validation(name) => write!(output, "reactive value {name:?} failed validation"),
            Self::Expression(name) => write!(
                output,
                "reactive expression for {name:?} could not be evaluated"
            ),
        }
    }
}

impl std::error::Error for ReactiveError {}

enum Definition {
    Input(ReactiveRule),
    Derived(ReactiveExpression),
}

struct Entry {
    name: String,
    definition: Definition,
    value: Value,
    watchers: Vec<Watcher>,
}

#[derive(Clone, Copy)]
struct Watcher {
    owner: ComponentId,
    action: ActionId,
    effect: ReactiveEffect,
}

#[derive(Default)]
pub(crate) struct ReactiveState {
    entries: Vec<Entry>,
    indices: HashMap<String, usize>,
    ready: VecDeque<ReactiveNotification>,
    recomposition: Vec<ComponentId>,
}

impl ReactiveState {
    pub(crate) fn unmount(&mut self, owner: ComponentId) {
        for entry in &mut self.entries {
            entry.watchers.retain(|watcher| watcher.owner != owner);
        }
        self.ready.retain(|item| item.owner != owner);
        self.recomposition.retain(|id| *id != owner);
    }

    pub(crate) fn acknowledge_composition(&mut self, components: &crate::component::Components) {
        self.recomposition.retain(|owner| {
            !components
                .get(owner.key)
                .is_some_and(|node| node.id == *owner)
        });
    }

    fn require_new_name(&self, name: &str) -> Result<(), ReactiveError> {
        if name.trim().is_empty() {
            Err(ReactiveError::InvalidName)
        } else if self.indices.contains_key(name) {
            Err(ReactiveError::Duplicate(name.into()))
        } else {
            Ok(())
        }
    }

    fn insert(&mut self, name: String, definition: Definition, value: Value) {
        self.indices.insert(name.clone(), self.entries.len());
        self.entries.push(Entry {
            name,
            definition,
            value,
            watchers: Vec::new(),
        });
    }

    fn index(&self, name: &str) -> Result<usize, ReactiveError> {
        self.indices
            .get(name)
            .copied()
            .ok_or_else(|| ReactiveError::Unknown(name.into()))
    }

    fn prepare(&self, edits: &[ReactiveEdit]) -> Result<Vec<Value>, ReactiveError> {
        let mut values: Vec<_> = self
            .entries
            .iter()
            .map(|entry| entry.value.clone())
            .collect();
        for edit in edits {
            let index = self.index(&edit.name)?;
            let Definition::Input(rule) = &self.entries[index].definition else {
                return Err(ReactiveError::ReadOnly(edit.name.clone()));
            };
            if !rule.accepts(&edit.value) {
                return Err(ReactiveError::Validation(edit.name.clone()));
            }
            values[index].clone_from(&edit.value);
        }
        for (index, entry) in self.entries.iter().enumerate() {
            if let Definition::Derived(expression) = &entry.definition {
                values[index] = expression
                    .evaluate(|name| self.indices.get(name).map(|&index| values[index].clone()))
                    .ok_or_else(|| ReactiveError::Expression(entry.name.clone()))?;
            }
        }
        Ok(values)
    }

    fn commit(&mut self, values: Vec<Value>) -> (Vec<String>, Vec<(ComponentId, ReactiveEffect)>) {
        let mut changed = Vec::new();
        let mut effects = Vec::new();
        for (entry, value) in self.entries.iter_mut().zip(values) {
            if entry.value == value {
                continue;
            }
            let previous = std::mem::replace(&mut entry.value, value);
            changed.push(entry.name.clone());
            for &Watcher {
                owner,
                action,
                effect,
            } in &entry.watchers
            {
                self.ready.push_back(ReactiveNotification {
                    owner,
                    action,
                    name: entry.name.clone(),
                    previous: previous.clone(),
                    value: entry.value.clone(),
                });
                if effect != ReactiveEffect::None {
                    effects.push((owner, effect));
                }
            }
        }
        (changed, effects)
    }
}

impl Session {
    pub fn define_reactive(
        &mut self,
        name: impl Into<String>,
        value: Value,
        rule: ReactiveRule,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let name = name.into();
        self.reactive.require_new_name(&name)?;
        if !rule.accepts(&value) {
            return Err(ReactiveError::Validation(name).into());
        }
        self.reactive.insert(name, Definition::Input(rule), value);
        Ok(())
    }

    /// Define a computed value. References must name existing definitions.
    pub fn derive_reactive(
        &mut self,
        name: impl Into<String>,
        expression: ReactiveExpression,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let name = name.into();
        self.reactive.require_new_name(&name)?;
        let value = expression
            .evaluate(|input| {
                self.reactive
                    .index(input)
                    .ok()
                    .map(|index| self.reactive.entries[index].value.clone())
            })
            .ok_or_else(|| ReactiveError::Expression(name.clone()))?;
        self.reactive
            .insert(name, Definition::Derived(expression), value);
        Ok(())
    }

    pub fn reactive_value(&self, name: &str) -> Result<&Value, Error> {
        self.ensure_open()?;
        let index = self.reactive.index(name)?;
        Ok(&self.reactive.entries[index].value)
    }

    /// Validate and commit a batch, returning each net change once in definition order.
    pub fn set_reactive(&mut self, edits: &[ReactiveEdit]) -> Result<Vec<String>, Error> {
        self.ensure_open()?;
        if edits.is_empty() {
            return Ok(Vec::new());
        }
        let values = self.reactive.prepare(edits)?;
        let (changed, effects) = self.reactive.commit(values);
        for (owner, effect) in effects {
            self.refresh_owner(owner, effect);
        }
        Ok(changed)
    }

    /// Register or replace the watcher action for this mounted component and value.
    pub fn watch_reactive(
        &mut self,
        owner: Key,
        name: &str,
        action: ActionId,
    ) -> Result<(), Error> {
        self.watch_reactive_with_effect(owner, name, action, ReactiveEffect::None)
    }

    /// Register a watcher and an effect to apply after a successful state change.
    pub fn watch_reactive_with_effect(
        &mut self,
        owner: Key,
        name: &str,
        action: ActionId,
        effect: ReactiveEffect,
    ) -> Result<(), Error> {
        let owner = self.task_owner(owner)?;
        let index = self.reactive.index(name)?;
        let watchers = &mut self.reactive.entries[index].watchers;
        let watch = Watcher {
            owner,
            action,
            effect,
        };
        if let Some(watcher) = watchers.iter_mut().find(|watcher| watcher.owner == owner) {
            *watcher = watch;
        } else {
            watchers.push(watch);
        }
        Ok(())
    }

    /// Request repaint, layout or host recomposition for a mounted component.
    pub fn refresh_component(&mut self, key: Key, effect: ReactiveEffect) -> Result<(), Error> {
        let owner = self.task_owner(key)?;
        self.refresh_owner(owner, effect);
        Ok(())
    }

    /// Inspect coalesced composition requests for the active screen.
    /// A successful view submission acknowledges them.
    pub fn pending_recomposition(&self) -> Result<Vec<ComponentId>, Error> {
        self.ensure_open()?;
        Ok(self
            .reactive
            .recomposition
            .iter()
            .copied()
            .filter(|owner| {
                self.component(owner.key)
                    .is_some_and(|node| node.id == *owner)
            })
            .collect())
    }

    fn refresh_owner(&mut self, owner: ComponentId, effect: ReactiveEffect) {
        if effect == ReactiveEffect::Recompose {
            if !self.reactive.recomposition.contains(&owner) {
                self.reactive.recomposition.push(owner);
            }
        } else if self
            .component(owner.key)
            .is_some_and(|node| node.id == owner)
        {
            let kind = match effect {
                ReactiveEffect::Paint => Invalidation::Paint,
                ReactiveEffect::Layout => Invalidation::Layout,
                _ => Invalidation::None,
            };
            self.invalidate(kind);
        }
    }

    /// Read one committed watcher event for the active screen.
    pub fn poll_reactive(&mut self) -> Result<Option<ReactiveNotification>, Error> {
        self.ensure_open()?;
        let position = self.reactive.ready.iter().position(|item| {
            self.components
                .get(item.owner.key)
                .is_some_and(|node| node.id == item.owner)
        });
        Ok(position.and_then(|position| self.reactive.ready.remove(position)))
    }
}
