//! Custom widgets mounted in the retained tree: Rust [`CustomWidget`]s and
//! scene-protocol widgets painted with drawing commands.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use super::{
    Accessibility, CustomWidget, EventContext, EventResult, SharedWidget, WidgetHandle,
    WidgetInput, lock,
};
use crate::{
    Error, InteractionInput, Key, KeySymbol, Modifiers, Node, PointerButton, PointerKind, Session,
    Size,
    drawing::DrawingView,
    view::{Kind, ViewError},
    widget::WidgetOutcome,
};

/// Where a custom node's paint and event handling come from.
#[derive(Clone)]
pub(crate) enum CustomSource {
    /// A Rust widget the session draws and sends events to.
    Rust {
        widget: SharedWidget,
        /// The handle's revision when the node was built.
        revision: u64,
        live: Arc<AtomicU64>,
    },
    /// A scene-protocol widget: fixed drawing commands, with events queued
    /// for the application that owns the paint.
    Scene { drawing: DrawingView },
}

impl PartialEq for CustomSource {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Rust {
                    widget, revision, ..
                },
                Self::Rust {
                    widget: other,
                    revision: other_revision,
                    ..
                },
            ) => {
                std::ptr::addr_eq(Arc::as_ptr(widget), Arc::as_ptr(other))
                    && revision == other_revision
            }
            (Self::Scene { drawing }, Self::Scene { drawing: other }) => drawing == other,
            _ => false,
        }
    }
}

impl Eq for CustomSource {}

/// A custom widget node.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CustomNode {
    pub(crate) type_name: String,
    pub(crate) source: CustomSource,
    pub(crate) can_focus: bool,
    /// The widget's state classes, matched alongside the node's classes.
    pub(crate) state_classes: Vec<String>,
    pub(crate) accessibility: Accessibility,
}

impl fmt::Debug for CustomNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let source = match &self.source {
            CustomSource::Rust { revision, .. } => format!("rust@{revision}"),
            CustomSource::Scene { drawing } => format!("{drawing:?}"),
        };
        f.debug_struct("CustomNode")
            .field("type_name", &self.type_name)
            .field("source", &source)
            .field("can_focus", &self.can_focus)
            .field("state_classes", &self.state_classes)
            .finish()
    }
}

impl CustomNode {
    pub(crate) fn valid(&self) -> bool {
        super::valid_type_name(&self.type_name)
            && match &self.source {
                CustomSource::Rust { .. } => true,
                CustomSource::Scene { drawing } => drawing.valid(),
            }
    }

    /// The width the widget wants when nothing else sizes it.
    pub(crate) fn intrinsic_columns(&self) -> u16 {
        match &self.source {
            CustomSource::Rust { widget, .. } => {
                lock(widget)
                    .measure(Size::new(u16::MAX, u16::MAX))
                    .preferred
                    .columns
            }
            CustomSource::Scene { drawing } => drawing.columns,
        }
    }

    /// The height the widget wants at `width`.
    pub(crate) fn desired_rows(&self, width: u16) -> u16 {
        match &self.source {
            CustomSource::Rust { widget, .. } => {
                lock(widget)
                    .measure(Size::new(width, u16::MAX))
                    .preferred
                    .rows
            }
            CustomSource::Scene { drawing } => drawing.rows,
        }
    }
}

impl Node {
    /// Mount a [`CustomWidget`] in a retained view.
    ///
    /// The session draws the widget at its laid-out size and resolves its
    /// stylesheet parts. When [`CustomWidget::focusable`] is true it joins
    /// the Tab order and takes focus on a left press. It receives:
    ///
    /// - key presses and repeats while focused, except Tab and Shift+Tab;
    /// - pointer reports over it (or captured by it), relative to its
    ///   top-left cell;
    /// - pastes while focused;
    /// - [`WidgetInput::Focus`] when it gains or loses focus.
    ///
    /// A consumed input repaints the view and is reported as
    /// [`Event::Updated`](crate::Event::Updated); an ignored one continues
    /// as it would without the widget. Messages the widget emits are
    /// queued as `custom_message` widget outcomes.
    ///
    /// The type selector `custom` matches every custom widget, and the
    /// widget's [`type_name`](CustomWidget::type_name) matches it too.
    pub fn custom_widget<W: CustomWidget + Send + 'static>(
        key: Key,
        handle: &WidgetHandle<W>,
    ) -> Self {
        let (widget, live) = handle.shared();
        let (type_name, can_focus, state_classes, accessibility) = {
            let guard = lock(&widget);
            (
                guard.type_name().to_owned(),
                guard.focusable(),
                guard.classes(),
                guard.accessibility(),
            )
        };
        let revision = live.load(Ordering::Relaxed);
        Self::new(
            key,
            Kind::Custom(Box::new(CustomNode {
                type_name,
                source: CustomSource::Rust {
                    widget,
                    revision,
                    live,
                },
                can_focus,
                state_classes,
                accessibility,
            })),
        )
    }

    /// A custom widget painted by the application with drawing commands,
    /// as the scene protocol's `custom` node builds it.
    ///
    /// The session paints `steps` like a [`Node::drawing_with_steps`] of
    /// `size`, and instead of handling inputs itself it queues each one as a
    /// `custom_event` widget outcome ([`Session::poll_widget`]) for the
    /// application, which redraws the widget by submitting new commands.
    /// While focused it takes every key press and repeat except Tab,
    /// Shift+Tab, Escape and Ctrl+C. With `can_focus` it joins the Tab
    /// order and takes focus on a left press.
    ///
    /// ```
    /// use termite::{DrawingCommand, DrawingShape, DrawingStep, Node, Point, Size};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let dot = DrawingCommand::new(DrawingShape::Point { at: Point { x: 1, y: 1 } });
    /// let node = Node::custom_drawing(1, "dial", Size::new(4, 3), vec![DrawingStep::Command(dot)], true);
    /// # let mut session = termite::Session::headless(termite::Size::new(40, 12), termite::Theme::default())?;
    /// # session.submit(node)?;
    /// # session.draw()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn custom_drawing(
        key: Key,
        type_name: impl Into<String>,
        size: Size,
        steps: Vec<crate::DrawingStep>,
        can_focus: bool,
    ) -> Self {
        Self::new(
            key,
            Kind::Custom(Box::new(CustomNode {
                type_name: type_name.into(),
                source: CustomSource::Scene {
                    drawing: DrawingView {
                        columns: size.columns,
                        rows: size.rows,
                        steps,
                    },
                },
                can_focus,
                state_classes: Vec::new(),
                accessibility: Accessibility::default(),
            })),
        )
    }

    /// Attach accessibility metadata to a custom node built with
    /// [`Node::custom_drawing`]. Other nodes ignore it.
    ///
    /// Deprecated since 0.6: use
    /// [`Node::with_accessible`](crate::Node::with_accessible) with
    /// `Accessible::from(accessibility)`, which applies to every node.
    #[deprecated(
        since = "0.6.0",
        note = "use `with_accessible(Accessible::from(accessibility))`"
    )]
    pub fn with_accessibility(mut self, accessibility: Accessibility) -> Self {
        if let Kind::Custom(custom) = &mut self.kind {
            custom.accessibility = accessibility;
        }
        self
    }

    pub(crate) fn custom_node(&self) -> Option<&CustomNode> {
        match &self.kind {
            Kind::Custom(custom) => Some(custom),
            _ => None,
        }
    }

    pub(crate) fn validate_custom(&self) -> Result<(), ViewError> {
        match &self.kind {
            Kind::Custom(custom) if !custom.valid() => Err(ViewError::InvalidWidget(self.key)),
            _ => Ok(()),
        }
    }
}

/// One event a scene-protocol custom widget receives, as reported in a
/// `custom_event` widget outcome.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum CustomEvent {
    /// A key press or repeat.
    Key {
        /// The key.
        key: KeySymbol,
        /// The modifiers held with it.
        modifiers: Modifiers,
        /// Whether this is an auto-repeat.
        repeat: bool,
    },
    /// A pointer input over the widget.
    Pointer {
        /// The column relative to the widget's left edge.
        column: u16,
        /// The row relative to the widget's top edge.
        row: u16,
        /// What the pointer did.
        pointer: PointerKind,
        /// The modifiers held with it.
        modifiers: Modifiers,
    },
    /// Pasted text.
    Paste {
        /// The pasted text.
        text: String,
    },
    /// Committed text not tied to one key (ABI 1.141).
    Text {
        /// The committed text.
        text: String,
    },
    /// The widget gained or lost focus.
    Focus {
        /// Whether the widget now has focus.
        focused: bool,
    },
}

impl From<WidgetInput> for CustomEvent {
    fn from(input: WidgetInput) -> Self {
        match input {
            WidgetInput::Key {
                key,
                modifiers,
                repeat,
            } => Self::Key {
                key,
                modifiers,
                repeat,
            },
            WidgetInput::Pointer {
                column,
                row,
                kind,
                modifiers,
            } => Self::Pointer {
                column,
                row,
                pointer: kind,
                modifiers,
            },
            WidgetInput::Paste { text } => Self::Paste { text },
            WidgetInput::Text { text } => Self::Text { text },
            WidgetInput::Focus { focused } => Self::Focus { focused },
        }
    }
}

impl Session {
    fn custom_widget_node(&self, key: Key) -> Option<&CustomNode> {
        self.root.as_ref()?.find(key)?.custom_node()
    }

    /// The accessibility metadata of the mounted custom widget `key`.
    pub fn custom_accessibility(&self, key: Key) -> Option<Accessibility> {
        let custom = self.custom_widget_node(key)?;
        Some(match &custom.source {
            CustomSource::Rust { widget, .. } => lock(widget).accessibility(),
            CustomSource::Scene { .. } => custom.accessibility.clone(),
        })
    }

    /// Whether the custom widget `key` takes focus.
    pub(crate) fn custom_focusable(&self, key: Key) -> Option<bool> {
        self.custom_widget_node(key).map(|custom| custom.can_focus)
    }

    /// Route one input to the custom widget `key`. Returns whether the
    /// widget consumed it.
    pub(crate) fn route_custom(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let Some(custom) = self.custom_widget_node(key) else {
            return Ok(false);
        };
        let can_focus = custom.can_focus;
        let scene = matches!(custom.source, CustomSource::Scene { .. });
        let Some(bounds) = self
            .refresh_frame()?
            .widget_geometry(key)
            .map(|geometry| geometry.bounds)
        else {
            return Ok(false);
        };
        let pointer = matches!(input, InteractionInput::Pointer { .. });
        // Keys and pastes reach the widget only while it has focus.
        if !pointer && self.focused_key() != Some(key) {
            return Ok(false);
        }
        if can_focus
            && matches!(
                input,
                InteractionInput::Pointer {
                    pointer: PointerKind::Down(PointerButton::Left),
                    ..
                }
            )
        {
            self.set_focus(Some(key));
        }
        let Some(event) = WidgetInput::from_interaction(input, bounds) else {
            return Ok(false);
        };
        if scene {
            let consumed = match &event {
                WidgetInput::Key { key, modifiers, .. } => {
                    !matches!(key, KeySymbol::Escape)
                        && !(*key == KeySymbol::Character('c') && modifiers.control)
                }
                _ => true,
            };
            self.queue_widget(
                key,
                WidgetOutcome::CustomEvent {
                    event: event.into(),
                },
            );
            return Ok(consumed);
        }
        Ok(self.deliver_custom(key, &event, Size::new(bounds.width, bounds.height)))
    }

    /// Send an input to the Rust widget `key`, repaint when it is consumed
    /// and queue its messages.
    fn deliver_custom(&mut self, key: Key, event: &WidgetInput, size: Size) -> bool {
        let Some(CustomSource::Rust { widget, live, .. }) = self
            .custom_widget_node(key)
            .map(|custom| custom.source.clone())
        else {
            return false;
        };
        let mut context = EventContext::new(size);
        let (result, classes, can_focus) = {
            let mut guard = lock(&widget);
            let result = guard.handle_event(event, &mut context);
            (result, guard.classes(), guard.focusable())
        };
        for message in context.take_messages() {
            self.queue_widget(key, WidgetOutcome::CustomMessage { message });
        }
        let consumed = result == EventResult::Consumed;
        if consumed {
            live.fetch_add(1, Ordering::Relaxed);
            if let Some(Kind::Custom(custom)) = self
                .root
                .as_mut()
                .and_then(|root| root.find_mut(key))
                .map(|node| &mut node.kind)
            {
                custom.state_classes = classes;
                custom.can_focus = can_focus;
            }
            self.invalidate(crate::Invalidation::Layout);
        }
        consumed
    }

    /// Tell custom widgets that focus moved from `previous` to `next`.
    pub(crate) fn custom_focus_changed(&mut self, previous: Option<Key>, next: Option<Key>) {
        for (key, focused) in [(previous, false), (next, true)] {
            let Some(key) = key else { continue };
            let Some(custom) = self.custom_widget_node(key) else {
                continue;
            };
            let event = WidgetInput::Focus { focused };
            if matches!(custom.source, CustomSource::Scene { .. }) {
                self.queue_widget(
                    key,
                    WidgetOutcome::CustomEvent {
                        event: event.into(),
                    },
                );
            } else {
                let size = self
                    .frame
                    .as_ref()
                    .and_then(|frame| frame.widget_geometry(key))
                    .map_or(Size::new(0, 0), |geometry| {
                        Size::new(geometry.bounds.width, geometry.bounds.height)
                    });
                self.deliver_custom(key, &event, size);
            }
        }
    }
}
