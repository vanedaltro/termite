//! Application messages delivered one handler at a time on the session owner thread.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ActionId, BindingScope, ComponentId, Error, Key, Session};

const MAX_ROUTES: usize = 64;

/// A named application event with a structured payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    /// The message's name, which handlers register for.
    pub name: String,
    /// Structured data for the handlers.
    #[serde(default)]
    pub payload: Value,
    /// Deliver the message to the target's ancestors too, nearest first. On by default.
    #[serde(default = "bubbles_by_default")]
    pub bubbles: bool,
    /// The name of an action to run after the handlers unless one prevents it.
    #[serde(default)]
    pub default_action: Option<String>,
}

const fn bubbles_by_default() -> bool {
    true
}

/// The outcome of running the current message handler.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MessageControl {
    /// Stop delivering the message to further handlers.
    pub stop: bool,
    /// Skip the default action.
    pub prevent_default: bool,
}

/// What a [`MessageDelivery`] asks the application to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageDeliveryKind {
    /// A handler a component registered for the message.
    Handler,
    /// The message's default action.
    DefaultAction,
}

/// An application callback to dispatch, followed by an optional continuation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MessageDelivery {
    /// Identifies the message's route; pass it to [`Session::advance_message`].
    pub ticket: u64,
    /// The delivery's position in the route; pass it to [`Session::advance_message`].
    pub sequence: u16,
    /// The component the message was sent to.
    pub target: ComponentId,
    /// The component whose handler or default action runs, if any.
    pub recipient: Option<ComponentId>,
    /// The action to run.
    pub action: ActionId,
    /// Whether this is a handler or the default action.
    pub kind: MessageDeliveryKind,
    /// The message.
    pub message: Message,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ActionScope {
    Global,
    Screen(ComponentId),
    Component(ComponentId),
}

struct Route {
    target: ComponentId,
    handlers: VecDeque<(ComponentId, ActionId)>,
    sequence: u16,
    default: Option<(Option<ComponentId>, ActionId)>,
    message: Message,
}

impl Route {
    fn pending(&self) -> bool {
        !self.handlers.is_empty() || self.default.is_some()
    }

    fn next(&mut self, ticket: u64) -> Option<MessageDelivery> {
        let (recipient, action, kind) = if let Some((component, action)) = self.handlers.pop_front()
        {
            (Some(component), action, MessageDeliveryKind::Handler)
        } else {
            let (recipient, action) = self.default.take()?;
            (recipient, action, MessageDeliveryKind::DefaultAction)
        };
        self.sequence += 1;
        Some(MessageDelivery {
            ticket,
            sequence: self.sequence,
            target: self.target,
            recipient,
            action,
            kind,
            message: self.message.clone(),
        })
    }
}

#[derive(Default)]
pub(crate) struct Messages {
    handlers: HashMap<ComponentId, HashMap<String, ActionId>>,
    actions: HashMap<ActionScope, HashMap<String, ActionId>>,
    routes: HashMap<u64, Route>,
    last_ticket: u64,
}

impl Messages {
    pub(crate) fn unmount(&mut self, owner: ComponentId) {
        self.handlers.remove(&owner);
        self.actions.remove(&ActionScope::Screen(owner));
        self.actions.remove(&ActionScope::Component(owner));
        self.routes.retain(|_, route| route.target != owner);
    }

    fn find_action(
        &self,
        name: &str,
        path: &[ComponentId],
        screen: ComponentId,
    ) -> Option<(Option<ComponentId>, ActionId)> {
        path.iter()
            .copied()
            .map(ActionScope::Component)
            .chain([ActionScope::Screen(screen), ActionScope::Global])
            .find_map(|scope| {
                let action = *self.actions.get(&scope)?.get(name)?;
                let owner = match scope {
                    ActionScope::Component(id) | ActionScope::Screen(id) => Some(id),
                    ActionScope::Global => None,
                };
                Some((owner, action))
            })
    }
}

impl Session {
    /// Register or replace a handler for one application message on a mounted owner.
    pub fn bind_message(
        &mut self,
        owner: Key,
        name: impl Into<String>,
        action: ActionId,
    ) -> Result<(), Error> {
        let owner = self.task_owner(owner)?;
        let name = checked_name(name.into())?;
        self.messages
            .handlers
            .entry(owner)
            .or_default()
            .insert(name, action);
        Ok(())
    }

    /// Bind a named default action at component, screen or application scope.
    pub fn bind_named_action(
        &mut self,
        scope: BindingScope,
        name: impl Into<String>,
        action: ActionId,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let scope = match scope {
            BindingScope::Global => ActionScope::Global,
            BindingScope::Screen => {
                ActionScope::Screen(self.screen_root().ok_or(Error::InvalidCommand)?)
            }
            BindingScope::Component(key) => ActionScope::Component(self.task_owner(key)?),
        };
        let name = checked_name(name.into())?;
        self.messages
            .actions
            .entry(scope)
            .or_default()
            .insert(name, action);
        Ok(())
    }

    /// Deliver a message to an active component and begin walking its ancestors.
    /// If no target is supplied, start at the focused component or screen root.
    pub fn begin_message(
        &mut self,
        target: Option<Key>,
        message: Message,
    ) -> Result<Option<MessageDelivery>, Error> {
        self.ensure_open()?;
        if message.name.trim().is_empty()
            || message
                .default_action
                .as_ref()
                .is_some_and(|name| name.trim().is_empty())
        {
            return Err(Error::InvalidCommand);
        }
        let root = self.root.as_ref().ok_or(Error::InvalidCommand)?;
        let screen = self.screen_root().ok_or(Error::InvalidCommand)?;
        let key = target.or(self.focus).unwrap_or(screen.key);
        if !root.visible(key) {
            return Err(Error::InvalidCommand);
        }
        let target = self.task_owner(key)?;
        let path: Vec<_> = self
            .components
            .ancestors_including(Some(key))
            .map(|node| node.id)
            .collect();
        let count = if message.bubbles { path.len() } else { 1 };
        let handlers = path
            .iter()
            .take(count)
            .copied()
            .filter_map(|owner| {
                self.messages
                    .handlers
                    .get(&owner)?
                    .get(&message.name)
                    .map(|&action| (owner, action))
            })
            .collect();
        let default = message
            .default_action
            .as_deref()
            .and_then(|name| self.messages.find_action(name, &path, screen));
        let ticket = self
            .messages
            .last_ticket
            .checked_add(1)
            .ok_or(Error::InvalidCommand)?;
        let mut route = Route {
            target,
            handlers,
            sequence: 0,
            default,
            message,
        };
        let delivery = route.next(ticket);
        if delivery.is_some() {
            if route.pending() {
                if self.messages.routes.len() >= MAX_ROUTES {
                    return Err(Error::InvalidCommand);
                }
                self.messages.routes.insert(ticket, route);
            }
            self.messages.last_ticket = ticket;
        }
        Ok(delivery)
    }

    /// Continue after the application handled the previous delivery.
    pub fn advance_message(
        &mut self,
        ticket: u64,
        sequence: u16,
        control: MessageControl,
    ) -> Result<Option<MessageDelivery>, Error> {
        self.ensure_open()?;
        let Some(mut route) = self.messages.routes.remove(&ticket) else {
            return Ok(None);
        };
        if route.sequence != sequence {
            self.messages.routes.insert(ticket, route);
            return Err(Error::InvalidCommand);
        }
        let key = route.target.key;
        if !self
            .component(key)
            .is_some_and(|node| node.id == route.target)
            || !self.root.as_ref().is_some_and(|root| root.visible(key))
        {
            return Ok(None);
        }
        let path: Vec<_> = self
            .components
            .ancestors_including(Some(key))
            .map(|node| node.id)
            .collect();
        if control.stop {
            route.handlers.clear();
        } else {
            route.handlers.retain(|(owner, _)| path.contains(owner));
        }
        if control.prevent_default
            || route
                .default
                .is_some_and(|(owner, _)| owner.is_some_and(|owner| !path.contains(&owner)))
        {
            route.default = None;
        }
        let delivery = route.next(ticket);
        if route.pending() {
            self.messages.routes.insert(ticket, route);
        }
        Ok(delivery)
    }

    /// Discard a route whose remaining handlers are no longer needed.
    pub fn cancel_message(&mut self, ticket: u64) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.messages.routes.remove(&ticket).is_some())
    }
}

fn checked_name(name: String) -> Result<String, Error> {
    if name.trim().is_empty() {
        Err(Error::InvalidCommand)
    } else {
        Ok(name)
    }
}
