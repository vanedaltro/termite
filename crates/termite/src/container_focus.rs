//! Opt-in keyboard focus for layout containers, like Textual's
//! `can_focus = True` on a container widget.
//!
//! A focusable `row`, `column` or `grid` joins the Tab order in tree order,
//! takes focus from a left press inside it that no focusable descendant
//! owns, matches `:focus` and gives its ancestors `:focus-within`, reports
//! focus and blur like other components, and is revealed inside scroll
//! regions when it gains focus. Enter or Space on the focused container
//! reports its activation action as [`crate::Event::Action`], or
//! [`crate::Event::Targeted`] with the container's key when it has none.

use crate::{
    ActionId, Event, InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, Node, PointerButton,
    PointerKind, Session,
    view::{Kind, ViewError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContainerFocus {
    pub(crate) action: Option<ActionId>,
    pub(crate) enabled: bool,
}

impl ContainerFocus {
    const ENABLED: Self = Self {
        action: None,
        enabled: true,
    };
}

impl Node {
    /// Make a `row`, `column` or `grid` container focusable, or not.
    ///
    /// A focusable container joins the Tab and Shift+Tab order in tree order,
    /// takes focus from a left press inside it that no focusable descendant
    /// owns, matches `:focus`, gives its ancestors `:focus-within`, reports
    /// focus and blur notifications, and scrolls into view when it gains
    /// focus. Enter or Space while it has focus reports
    /// [`crate::Event::Targeted`] with its key, or the action set with
    /// [`Node::with_activation`]. Focusable descendants keep their own focus.
    /// [`Node::disabled`] after this call removes it from the focus order.
    /// Submitting a focusable node of another kind is rejected.
    pub fn with_focusable(mut self, enabled: bool) -> Self {
        self.container_focus = if enabled {
            Some(self.container_focus.unwrap_or(ContainerFocus::ENABLED))
        } else {
            None
        };
        self
    }

    /// Make a container, label or rule focusable, or not.
    #[deprecated(since = "0.6.0", note = "renamed to `with_focusable`")]
    pub fn focusable(self, enabled: bool) -> Self {
        self.with_focusable(enabled)
    }

    /// Make this container focusable and report `action` as
    /// [`crate::Event::Action`] when Enter or Space is pressed while it has focus.
    pub fn with_activation(mut self, action: ActionId) -> Self {
        self.container_focus = Some(ContainerFocus {
            action: Some(action),
            ..self.container_focus.unwrap_or(ContainerFocus::ENABLED)
        });
        self
    }

    /// Whether this node is an enabled focusable container.
    pub(crate) fn focusable_container(&self) -> bool {
        self.container_focus.is_some_and(|focus| focus.enabled)
    }

    pub(crate) fn validate_container_focus(&self) -> Result<(), ViewError> {
        if self.container_focus.is_some()
            && !matches!(self.kind, Kind::Row(_) | Kind::Column(_) | Kind::Grid(_))
        {
            return Err(ViewError::UnsupportedProperty(self.key));
        }
        Ok(())
    }
}

impl Session {
    /// The focus options of the container with `key`, when it opted in.
    pub(crate) fn container_focus(&self, key: Key) -> Option<ContainerFocus> {
        self.root
            .as_ref()
            .and_then(|root| root.find(key))
            .and_then(|node| node.container_focus)
    }

    /// Whether `key` takes part in the Tab order: focusable components other
    /// than scroll containers, plus focusable containers that also scroll.
    pub(crate) fn in_focus_order(&self, key: Key) -> bool {
        (!self.scroll_container(key) || self.container_focus(key).is_some()) && self.focusable(key)
    }

    /// Focus the nearest focusable container around a left press, unless a
    /// focusable component inside it is nearer and owns the press.
    pub(crate) fn route_container_press(&mut self, hit: Option<Key>, input: &InteractionInput) {
        if !matches!(
            input,
            InteractionInput::Pointer {
                pointer: PointerKind::Down(PointerButton::Left),
                ..
            }
        ) || self.routing.capture_owner().is_some()
        {
            return;
        }
        let owner = self
            .components
            .ancestors_including(hit)
            .map(|node| node.id.key)
            .find(|&key| self.focusable(key));
        if let Some(key) = owner
            && self.container_focus(key).is_some()
        {
            self.set_focus(Some(key));
        }
    }

    /// The activation reported for Enter or Space on a focused container.
    pub(crate) fn container_activation(
        &self,
        target: Option<Key>,
        input: &InteractionInput,
    ) -> Option<Event> {
        let InteractionInput::Key {
            key: KeySymbol::Enter | KeySymbol::Character(' '),
            phase: KeyPhase::Press,
            modifiers,
        } = *input
        else {
            return None;
        };
        let key = target.filter(|&key| self.focus == Some(key))?;
        if modifiers != Modifiers::default() || !self.focusable(key) {
            return None;
        }
        let focus = self.container_focus(key).filter(|focus| focus.enabled)?;
        Some(focus.action.map_or(Event::Targeted(key), Event::Action))
    }
}
