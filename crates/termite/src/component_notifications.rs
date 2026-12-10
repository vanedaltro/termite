use std::collections::{BTreeMap, VecDeque};

use crate::{ComponentId, Error, Key, RenderedFrame, Session, Size};

/// The most notifications a session retains before dropping the oldest.
pub const MAX_COMPONENT_NOTIFICATIONS: usize = 256;

/// One visibility, size or pointer capture transition of a subscribed component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ComponentNotification {
    /// The component became displayed with a nonempty allocation.
    Show {
        /// The component.
        component: ComponentId,
    },
    /// The component stopped being displayed.
    Hide {
        /// The component.
        component: ComponentId,
    },
    /// The displayed component's content size or scrollable size changed.
    Resize {
        /// The component.
        component: ComponentId,
        /// Its content size.
        #[serde(serialize_with = "size_json")]
        size: Size,
        /// Its scrollable size.
        #[serde(serialize_with = "size_json")]
        virtual_size: Size,
    },
    /// The component gained pointer capture.
    Capture {
        /// The component.
        component: ComponentId,
    },
    /// The component lost pointer capture.
    Release {
        /// The component.
        component: ComponentId,
    },
}

impl ComponentNotification {
    /// The component that receives this notification.
    pub fn component(&self) -> ComponentId {
        match *self {
            Self::Show { component }
            | Self::Hide { component }
            | Self::Resize { component, .. }
            | Self::Capture { component }
            | Self::Release { component } => component,
        }
    }
}

fn size_json<S: serde::Serializer>(size: &Size, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    let mut value = serializer.serialize_struct("Size", 2)?;
    value.serialize_field("columns", &size.columns)?;
    value.serialize_field("rows", &size.rows)?;
    value.end()
}

/// The last state reported to one subscribed mount.
#[derive(Default)]
struct Watch {
    displayed: bool,
    sizes: Option<(Size, Size)>,
    captured: bool,
}

#[derive(Default)]
pub(crate) struct ComponentNotifications {
    watches: BTreeMap<(Key, u64), Watch>,
    ready: VecDeque<ComponentNotification>,
}

impl ComponentNotifications {
    fn push(&mut self, notification: ComponentNotification) {
        if self.ready.len() == MAX_COMPONENT_NOTIFICATIONS {
            self.ready.pop_front();
        }
        self.ready.push_back(notification);
    }

    /// Forget a mount's subscription and every notification still queued for it.
    pub(crate) fn unmount(&mut self, id: ComponentId) {
        if self.watches.remove(&(id.key, id.generation)).is_some() {
            self.ready
                .retain(|notification| notification.component() != id);
        }
    }

    /// Report releases before captures so a moved capture reads in order.
    fn sync_capture(&mut self, owner: Option<ComponentId>) {
        let mut captures = Vec::new();
        let mut releases = Vec::new();
        for (&(key, generation), watch) in &mut self.watches {
            let component = ComponentId { key, generation };
            let captured = owner == Some(component);
            if watch.captured != captured {
                watch.captured = captured;
                if captured {
                    captures.push(ComponentNotification::Capture { component });
                } else {
                    releases.push(ComponentNotification::Release { component });
                }
            }
        }
        for notification in releases.into_iter().chain(captures) {
            self.push(notification);
        }
    }
}

fn displayed_sizes(frame: &RenderedFrame, key: Key) -> Option<(Size, Size)> {
    let content = frame.arranged_content_bounds(key)?;
    let size = Size::new(content.width, content.height);
    Some(match frame.scroll_state(key) {
        Some(state) => (
            Size::new(state.columns, state.rows),
            Size::new(
                state.columns.saturating_add(state.max_x),
                state.rows.saturating_add(state.max_y),
            ),
        ),
        None => (size, size),
    })
}

impl Session {
    /// Subscribe a mounted component to show, hide, resize, capture and release
    /// notifications, or end its subscription. The subscription belongs to the
    /// current mount generation; unmounting discards it with its queued
    /// notifications. The first frame after subscribing reports a displayed
    /// component's `show` and `resize`.
    pub fn set_component_notifications(&mut self, key: Key, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        let id = self.component(key).ok_or(Error::InvalidTask)?.id;
        let slot = (id.key, id.generation);
        if enabled {
            self.component_notifications
                .watches
                .entry(slot)
                .or_default();
        } else {
            self.component_notifications.watches.remove(&slot);
        }
        Ok(())
    }

    /// Read the next component notification in transition order.
    /// The session retains the most recent 256 notifications.
    pub fn poll_component_notification(&mut self) -> Result<Option<ComponentNotification>, Error> {
        self.ensure_open()?;
        if !self.component_notifications.watches.is_empty() {
            self.refresh_stylesheet();
            self.refresh_frame()?;
            self.sync_capture_notifications();
            self.sync_geometry_notifications();
        }
        Ok(self.component_notifications.ready.pop_front())
    }

    pub(crate) fn sync_capture_notifications(&mut self) {
        if self.component_notifications.watches.is_empty() {
            return;
        }
        let owner = self.routing.capture_owner();
        self.component_notifications.sync_capture(owner);
    }

    /// Compare subscribed mounts with the current frame. Mounts on a
    /// suspended screen keep their last reported state.
    pub(crate) fn sync_geometry_notifications(&mut self) {
        if self.component_notifications.watches.is_empty() {
            return;
        }
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        let mut pending = Vec::new();
        for (&(key, generation), watch) in &mut self.component_notifications.watches {
            let component = ComponentId { key, generation };
            if self.components.get(key).map(|mounted| mounted.id) != Some(component) {
                continue;
            }
            let sizes = displayed_sizes(frame, key);
            let displayed = sizes.is_some();
            if watch.displayed != displayed {
                watch.displayed = displayed;
                pending.push(if displayed {
                    ComponentNotification::Show { component }
                } else {
                    ComponentNotification::Hide { component }
                });
            }
            if let Some((size, virtual_size)) = sizes
                && watch.sizes != sizes
            {
                watch.sizes = sizes;
                pending.push(ComponentNotification::Resize {
                    component,
                    size,
                    virtual_size,
                });
            }
        }
        for notification in pending {
            self.component_notifications.push(notification);
        }
    }
}
