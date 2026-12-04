//! Screen maximize and restore.

use crate::{
    ComponentKind, Error, InteractionInput, Invalidation, Key, KeyPhase, KeySymbol, Modifiers,
    Session, ViewError,
};

impl Session {
    /// Present a mounted component in the active screen's whole presentation
    /// area. Footer chrome of its ancestors stays at the bottom edge, while
    /// other components leave the hit and focus order until restore.
    /// Returns the maximized key.
    pub fn maximize(&mut self, key: Key) -> Result<Key, Error> {
        self.maximize_target(key, false)
    }

    /// Maximize the nearest eligible ancestor of an eligible component, or the
    /// component itself when no ancestor allows maximizing.
    pub fn maximize_container(&mut self, key: Key) -> Result<Key, Error> {
        self.maximize_target(key, true)
    }

    /// Restore the normal arrangement of the active screen without remounting.
    /// Returns the previously maximized key.
    pub fn restore_maximized(&mut self) -> Result<Option<Key>, Error> {
        self.ensure_open()?;
        let previous = self.maximized.map(|id| id.key);
        if previous.is_some() {
            self.clear_maximized();
            self.reconcile_visibility();
        }
        Ok(previous)
    }

    /// The component maximized on the active screen.
    pub fn maximized(&self) -> Result<Option<Key>, Error> {
        self.ensure_open()?;
        Ok(self.maximized.map(|id| id.key))
    }

    /// Choose whether Escape restores a maximized component on the active
    /// screen. Each screen starts with Escape restoring and remembers its
    /// own choice while suspended.
    pub fn set_escape_to_restore(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        self.navigation.escape_restore = enabled;
        Ok(())
    }

    /// Whether Escape restores a maximized component on the active screen.
    pub fn escape_to_restore(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.navigation.escape_restore)
    }

    /// Restore the maximized component for an unmodified Escape press before
    /// any binding, widget or screen handles the key.
    pub(crate) fn escape_restores(&mut self, input: &InteractionInput) -> Result<bool, Error> {
        let escape = matches!(
            input,
            InteractionInput::Key {
                key: KeySymbol::Escape,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if *modifiers == Modifiers::default()
        );
        if !escape || !self.navigation.escape_restore || self.maximized.is_none() {
            return Ok(false);
        }
        self.restore_maximized()?;
        Ok(true)
    }

    fn maximize_target(&mut self, key: Key, container: bool) -> Result<Key, Error> {
        self.ensure_open()?;
        let component = self
            .component(key)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        if !self.maximize_allowed(key) {
            return Err(Error::InvalidScreen);
        }
        let target = if container {
            self.components
                .ancestors_including(component.parent)
                .find(|ancestor| self.maximize_allowed(ancestor.id.key))
                .unwrap_or(component)
        } else {
            component
        };
        if self.maximized != Some(target.id) {
            self.maximized = Some(target.id);
            self.invalidate(Invalidation::Layout);
        }
        self.reconcile_visibility();
        Ok(target.id.key)
    }

    /// Whether a displayed component may be maximized. An explicit node
    /// setting wins; otherwise focusable components other than scroll
    /// containers qualify.
    pub(crate) fn maximize_allowed(&self, key: Key) -> bool {
        if !self.layout_visible(key) {
            return false;
        }
        let explicit = self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .and_then(|node| node.maximizable);
        explicit.unwrap_or_else(|| {
            self.focusable_in_layout(key)
                && !self.scroll_container(key)
                && self.container_focus(key).is_none()
                && !self.is_split(key)
                && self
                    .component(key)
                    .is_some_and(|node| node.kind != ComponentKind::Scroll)
        })
    }

    fn clear_maximized(&mut self) {
        self.maximized = None;
        self.focus_reveal = self.focus.is_some();
        self.invalidate(Invalidation::Layout);
    }

    /// Drop a maximized component that was unmounted, replaced or hidden.
    pub(crate) fn reconcile_maximized(&mut self) {
        let Some(id) = self.maximized else { return };
        let retained =
            self.component(id.key).is_some_and(|node| node.id == id) && self.layout_visible(id.key);
        if !retained {
            self.clear_maximized();
            self.reconcile_visibility();
        }
    }

    /// Whether a component belongs to the maximized subtree, or any component
    /// when nothing is maximized.
    pub(crate) fn within_maximized(&self, key: Key) -> bool {
        let Some(target) = self.maximized else {
            return true;
        };
        self.components
            .ancestors_including(Some(key))
            .any(|node| node.id == target)
    }

    /// Whether a component is displayed by the active screen's current
    /// presentation, including retained footer chrome.
    pub(crate) fn presented(&self, key: Key) -> bool {
        let Some(target) = self.maximized else {
            return true;
        };
        self.within_maximized(key)
            || self
                .root
                .as_ref()
                .and_then(|root| root.maximized_view(target.key))
                .is_some_and(|view| view.footers.iter().any(|(_, footer)| footer.visible(key)))
    }
}
