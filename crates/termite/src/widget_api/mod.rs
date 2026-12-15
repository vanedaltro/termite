//! The third-party widget contract: one widget, immediate and retained mode.
//!
//! A crate that publishes a Termite widget implements [`CustomWidget`] once.
//! The same value then draws into an immediate-mode [`Frame`] with
//! [`Frame::render_custom`] and mounts in a retained view with
//! [`Node::custom_widget`] and a [`WidgetHandle`], where the session focuses it,
//! routes keys, pointer presses and focus changes to it, styles it from the
//! stylesheet and repaints it after it consumes an event.
//!
//! ```
//! use termite::immediate::{Buffer, CellStyle, ImmediateTerminal};
//! use termite::widget_api::{
//!     CustomWidget, EventContext, EventResult, Measure, RenderContext, WidgetInput,
//! };
//! use termite::{KeySymbol, Rect, Size, Theme};
//!
//! /// A counter that Up and Down change.
//! struct Counter(i32);
//!
//! impl CustomWidget for Counter {
//!     fn type_name(&self) -> &str {
//!         "counter"
//!     }
//!
//!     fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
//!         let style = CellStyle::new().bold().patch(context.part("value"));
//!         buffer.set_string(area.x, area.y, &format!("count {}", self.0), style);
//!     }
//!
//!     fn measure(&self, _available: Size) -> Measure {
//!         Measure::fixed(Size::new(12, 1))
//!     }
//!
//!     fn focusable(&self) -> bool {
//!         true
//!     }
//!
//!     fn handle_event(&mut self, event: &WidgetInput, _: &mut EventContext) -> EventResult {
//!         match event {
//!             WidgetInput::Key { key: KeySymbol::Up, .. } => self.0 += 1,
//!             WidgetInput::Key { key: KeySymbol::Down, .. } => self.0 -= 1,
//!             _ => return EventResult::Ignored,
//!         }
//!         EventResult::Consumed
//!     }
//! }
//!
//! # fn main() -> Result<(), termite::Error> {
//! let mut terminal = ImmediateTerminal::headless(Size::new(12, 1), Theme::default())?;
//! let frame = terminal.draw(|frame| frame.render_custom(&Counter(3), frame.area()))?;
//! assert!(frame.snapshot_text().contains("count 3"));
//! # Ok(())
//! # }
//! ```
//!
//! # Stability policy
//!
//! This module is the contract third-party crates build on, so it follows
//! semantic versioning more strictly than the rest of the crate. Its
//! revision is [`CONTRACT_VERSION`].
//!
//! Breaking changes, which need a new contract version and a new major
//! (or, before 1.0, minor) crate release:
//!
//! - removing or renaming an item of this module, or changing a signature;
//! - adding a required method to [`CustomWidget`], or a supertrait;
//! - changing what a default method returns or does;
//! - changing the coordinates, clipping or event delivery rules documented
//!   on [`CustomWidget`], [`WidgetInput`] and [`Node::custom_widget`];
//! - changing how part and type selectors resolve.
//!
//! Not breaking:
//!
//! - new [`CustomWidget`] methods with a default implementation;
//! - new variants of the `#[non_exhaustive]` enums and new fields of the
//!   `#[non_exhaustive]` structs listed below, so match the enums with a
//!   wildcard arm and build the structs with their constructors, constants
//!   and setters, never a struct literal;
//! - new helper functions and types;
//! - rendering changes inside [`Buffer`] methods that fix a documented bug.
//!
//! These types reach widget code through this module and may grow:
//!
//! - enums: [`WidgetInput`], [`Role`](crate::accessibility::Role), [`KeySymbol`], [`PointerKind`],
//!   [`PointerButton`](crate::PointerButton) and [`InteractionInput`];
//! - structs: [`Measure`], [`Accessibility`], [`Modifiers`] (start from
//!   [`Modifiers::NONE`] or a constant such as [`Modifiers::CONTROL`]),
//!   [`InputModes`](crate::InputModes) (from
//!   [`InputModes::NONE`](crate::InputModes::NONE) or
//!   [`InputModes::ALL`](crate::InputModes::ALL)) and [`CellStyle`].
//!
//! [`KeyPhase`], [`EventResult`], [`Rect`] and [`Size`] are closed and stay
//! exhaustive. The `termite-render` style types ([`Color`](crate::Color),
//! [`TextAttributes`](crate::TextAttributes) and the cell types) become
//! non-exhaustive in 0.7.
//!
//! Contract revisions:
//!
//! - 1 (0.5.0): the first contract.
//! - 2 (0.6.0): the input types and [`CellStyle`] became `#[non_exhaustive]`,
//!   so an exhaustive `match` on [`KeySymbol`] or [`PointerKind`] needs a
//!   wildcard arm, and [`Modifiers`] is built with its constants and
//!   setters.
//! - 3 (0.7.0): [`Accessibility::role`] is the single
//!   [`accessibility::Role`](crate::accessibility::Role); the widget role
//!   enum is gone (`widget_api::Role` is a deprecated alias), `Generic` is
//!   `Role::Group` and `Chart` is `Role::Figure`. The scene protocol names
//!   are unchanged.
//!
//! Widget crates should depend on `termite-tui` with a caret requirement on
//! the release that introduced the contract version they use, and are named
//! `termite-widget-<name>` by convention.

mod node;
pub mod testing;

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

pub use node::CustomEvent;
pub(crate) use node::{CustomNode, CustomSource};

use crate::{
    InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, Node, PointerKind, Rect, Size, Theme,
    immediate::{Buffer, CellStyle, Frame},
};

/// The revision of this contract. It changes only with a breaking change
/// listed in the [stability policy](self#stability-policy).
pub const CONTRACT_VERSION: u32 = 3;

/// A widget written once for immediate and retained mode.
///
/// Only [`type_name`](CustomWidget::type_name) and
/// [`render`](CustomWidget::render) are required. The other methods have
/// defaults, so later contract additions arrive as defaulted methods.
///
/// Coordinates: `render` gets the absolute rectangle to fill. In a retained
/// view that is a buffer of the widget's laid-out size with its top-left
/// cell at (0, 0); in an immediate frame it is the area passed to
/// [`Frame::render_custom`]. Cells drawn outside the area are discarded in
/// both modes. Pointer positions in [`WidgetInput::Pointer`] are always
/// relative to the widget's top-left cell.
///
/// `render` must draw the same cells for the same state, because a
/// retained view repaints whenever anything on screen changes.
pub trait CustomWidget {
    /// The widget's stylesheet type name, such as `knob`. It is matched by
    /// type selectors (`knob { color: red; }`) and prefixes the part classes
    /// (`.knob--needle`). Use lowercase ASCII letters, digits, `-` and `_`,
    /// starting with a letter.
    fn type_name(&self) -> &str;

    /// Draw the widget into `area` of `buffer`.
    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>);

    /// The widget's minimum and preferred size when `available` cells are
    /// offered. A retained view sizes the widget by `preferred` when the
    /// stylesheet gives it no width or height; immediate-mode layouts can
    /// read it for [`Constraint`](crate::immediate::Constraint)s.
    fn measure(&self, available: Size) -> Measure {
        let _ = available;
        Measure::fixed(Size::new(1, 1))
    }

    /// Whether the widget takes keyboard focus. A retained view puts it in
    /// the Tab order and focuses it on a left press.
    fn focusable(&self) -> bool {
        false
    }

    /// React to an input. Return [`EventResult::Consumed`] when the input
    /// changed the widget or should not reach anything else; a retained
    /// view then repaints. [`EventContext::emit`] sends messages to the
    /// application.
    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        let _ = (event, context);
        EventResult::Ignored
    }

    /// The names of the parts the widget styles through
    /// [`RenderContext::part`], for documentation and the inspector.
    fn parts(&self) -> &[&str] {
        &[]
    }

    /// Classes that reflect the widget's state, such as `-active`. A
    /// retained view matches them in selectors alongside the node's own
    /// classes and reads them again after every consumed event.
    fn classes(&self) -> Vec<String> {
        Vec::new()
    }

    /// Accessibility metadata. Termite stores and reports it
    /// ([`Session::custom_accessibility`](crate::Session::custom_accessibility))
    /// and maps it into the semantic tree
    /// ([`Session::accessibility_tree`](crate::Session::accessibility_tree)).
    fn accessibility(&self) -> Accessibility {
        Accessibility::default()
    }
}

impl<W: CustomWidget + ?Sized> CustomWidget for Box<W> {
    fn type_name(&self) -> &str {
        (**self).type_name()
    }
    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
        (**self).render(area, buffer, context);
    }
    fn measure(&self, available: Size) -> Measure {
        (**self).measure(available)
    }
    fn focusable(&self) -> bool {
        (**self).focusable()
    }
    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        (**self).handle_event(event, context)
    }
    fn parts(&self) -> &[&str] {
        (**self).parts()
    }
    fn classes(&self) -> Vec<String> {
        (**self).classes()
    }
    fn accessibility(&self) -> Accessibility {
        (**self).accessibility()
    }
}

/// Whether a widget used an input.
///
/// This type is closed: it stays exhaustive and gains no field or variant
/// before a major release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum EventResult {
    /// The input was not for this widget; it continues to the application.
    Ignored,
    /// The widget used the input; a retained view repaints it.
    Consumed,
}

/// A widget's minimum and preferred size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Measure {
    /// The smallest size the widget can draw meaningfully in.
    pub min: Size,
    /// The size the widget wants.
    pub preferred: Size,
}

impl Measure {
    /// A measurement with a minimum and a preferred size.
    pub const fn new(min: Size, preferred: Size) -> Self {
        Self { min, preferred }
    }

    /// The same minimum and preferred size.
    pub const fn fixed(size: Size) -> Self {
        Self::new(size, size)
    }
}

/// An input delivered to a widget.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WidgetInput {
    /// A key press or repeat while the widget has focus. Tab and Shift+Tab
    /// move focus and are never delivered.
    Key {
        /// The key.
        key: KeySymbol,
        /// The modifiers held with it.
        modifiers: Modifiers,
        /// Whether this is an auto-repeat rather than a press.
        repeat: bool,
    },
    /// A pointer press, release, drag, wheel or move over the widget (or
    /// captured by it), relative to its top-left cell.
    Pointer {
        /// The column relative to the widget's left edge.
        column: u16,
        /// The row relative to the widget's top edge.
        row: u16,
        /// What the pointer did.
        kind: PointerKind,
        /// The modifiers held with it.
        modifiers: Modifiers,
    },
    /// Pasted text while the widget has focus.
    Paste {
        /// The pasted text.
        text: String,
    },
    /// Committed text not tied to one key while the widget has focus: an
    /// input-method commit, a multi-scalar key or dictation (ABI 1.141).
    /// Composition steps themselves are not delivered to custom widgets.
    Text {
        /// The committed text.
        text: String,
    },
    /// The widget gained (`true`) or lost (`false`) keyboard focus.
    Focus {
        /// Whether the widget now has focus.
        focused: bool,
    },
}

impl WidgetInput {
    /// The widget input for a terminal input, for a widget drawn at `area`.
    ///
    /// Key presses and repeats (except Tab and Shift+Tab) pastes and committed text always
    /// convert; the caller decides whether the widget has focus. Pointer
    /// reports convert only inside `area`, made relative to it. Key
    /// releases, resizes and terminal focus reports give `None`.
    pub fn from_interaction(input: &InteractionInput, area: Rect) -> Option<Self> {
        match input {
            InteractionInput::Key {
                key,
                phase: phase @ (KeyPhase::Press | KeyPhase::Repeat),
                modifiers,
            } if *key != KeySymbol::Tab => Some(Self::Key {
                key: key.clone(),
                modifiers: *modifiers,
                repeat: *phase == KeyPhase::Repeat,
            }),
            InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers,
            } => {
                let (x, y) = (i32::from(*column), i32::from(*row));
                area.contains(x, y).then(|| Self::Pointer {
                    column: (x - area.x) as u16,
                    row: (y - area.y) as u16,
                    kind: *pointer,
                    modifiers: *modifiers,
                })
            }
            InteractionInput::Paste { text } => Some(Self::Paste { text: text.clone() }),
            InteractionInput::Text { text } => Some(Self::Text { text: text.clone() }),
            _ => None,
        }
    }
}

/// What a widget can read while it handles an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventContext {
    size: Size,
    messages: Vec<String>,
}

impl EventContext {
    /// A context for a widget laid out at `size`.
    pub fn new(size: Size) -> Self {
        Self {
            size,
            messages: Vec::new(),
        }
    }

    /// The widget's laid-out size, for mapping pointer positions.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Send a message to the application. A retained view reports it as a
    /// `custom_message` widget outcome
    /// ([`Session::poll_widget`](crate::Session::poll_widget)); immediate
    /// mode returns it from [`dispatch`].
    pub fn emit(&mut self, message: impl Into<String>) {
        self.messages.push(message.into());
    }

    /// The messages emitted so far.
    pub fn messages(&self) -> &[String] {
        &self.messages
    }

    /// Take the emitted messages.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }
}

/// Styles for named parts, for widgets drawn outside a stylesheet.
///
/// A retained view resolves parts from its stylesheet; an immediate frame
/// has no stylesheet, so an application that wants the same look passes the
/// same patches here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartStyles {
    styles: BTreeMap<String, CellStyle>,
}

impl PartStyles {
    /// No part styles.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add or replace the patch for `part`.
    pub fn with(mut self, part: impl Into<String>, style: CellStyle) -> Self {
        self.set(part, style);
        self
    }

    /// Add or replace the patch for `part`.
    pub fn set(&mut self, part: impl Into<String>, style: CellStyle) {
        self.styles.insert(part.into(), style);
    }

    /// The patch for `part`, or an empty patch when it has none.
    pub fn get(&self, part: &str) -> CellStyle {
        self.styles.get(part).copied().unwrap_or_default()
    }
}

enum PartSource<'a> {
    None,
    Map(&'a PartStyles),
    Resolver(&'a dyn Fn(&str) -> CellStyle),
}

/// What a widget can read while it draws.
pub struct RenderContext<'a> {
    theme: Theme,
    focused: bool,
    hovered: bool,
    parts: PartSource<'a>,
}

impl<'a> RenderContext<'a> {
    /// A context with `theme`, no focus, no hover and no part styles.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            focused: false,
            hovered: false,
            parts: PartSource::None,
        }
    }

    /// Draw as focused or not.
    pub fn with_focus(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Draw as hovered or not.
    pub fn with_hover(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Resolve parts from a fixed map.
    pub fn with_parts(mut self, parts: &'a PartStyles) -> Self {
        self.parts = PartSource::Map(parts);
        self
    }

    pub(crate) fn with_resolver(mut self, resolver: &'a dyn Fn(&str) -> CellStyle) -> Self {
        self.parts = PartSource::Resolver(resolver);
        self
    }

    /// The theme of the terminal or session.
    pub fn theme(&self) -> Theme {
        self.theme
    }

    /// Whether the widget has keyboard focus.
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// Whether the pointer is over the widget.
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// The style patch declared for `part`, with only the declared fields
    /// set. Layer it over the widget's own default:
    /// `CellStyle::new().fg(accent).patch(context.part("needle"))`.
    ///
    /// In a retained view the part is styled like a child element with the
    /// class `<type_name>--<part>`, so `knob > .knob--needle { color: red; }`
    /// or `.knob--needle:focus { ... }` (the part shares the widget's focus
    /// and hover) apply. Unknown parts give an empty patch.
    pub fn part(&self, part: &str) -> CellStyle {
        match &self.parts {
            PartSource::None => CellStyle::new(),
            PartSource::Map(map) => map.get(part),
            PartSource::Resolver(resolve) => resolve(part),
        }
    }
}

/// Accessibility metadata for a widget, mapped into the semantic tree.
///
/// The role is the single [`accessibility::Role`](crate::accessibility::Role).
/// The default, [`Role::Group`](crate::accessibility::Role::Group), is a
/// widget with no more specific role. The scene protocol keeps its own names
/// for the roles a `custom` node may report: `generic` ([`Role::Group`]),
/// `button`, `slider`, `progress_bar` ([`Role::ProgressBar`]), `meter`,
/// `chart` ([`Role::Figure`]), `list`, `table`, `image` ([`Role::Image`]) and
/// `text`.
///
/// [`Role::Group`]: crate::accessibility::Role::Group
/// [`Role::ProgressBar`]: crate::accessibility::Role::ProgressBar
/// [`Role::Figure`]: crate::accessibility::Role::Figure
/// [`Role::Image`]: crate::accessibility::Role::Image
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Accessibility {
    /// The widget's role.
    #[serde(default = "scene_role::default", with = "scene_role")]
    pub role: crate::accessibility::Role,
    /// The accessible name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The value as text, such as `"40%"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self::new(scene_role::default())
    }
}

impl Accessibility {
    /// Metadata with `role` and no label or value.
    pub fn new(role: crate::accessibility::Role) -> Self {
        Self {
            role,
            label: None,
            value: None,
        }
    }

    /// Set the accessible name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the value text.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }
}

/// The role of a widget for assistive technology.
///
/// Deprecated since 0.7: widgets use the single
/// [`accessibility::Role`](crate::accessibility::Role). `Generic` is
/// [`Role::Group`](crate::accessibility::Role::Group) and `Chart` is
/// [`Role::Figure`](crate::accessibility::Role::Figure).
#[deprecated(since = "0.7.0", note = "use `termite::accessibility::Role`")]
pub type Role = crate::accessibility::Role;

/// The scene protocol's role names for `custom` nodes, which predate the
/// single accessibility role and stay on the wire unchanged.
mod scene_role {
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};

    use crate::accessibility::Role;

    const ROLES: [(&str, Role); 10] = [
        ("generic", Role::Group),
        ("button", Role::Button),
        ("slider", Role::Slider),
        ("progress_bar", Role::ProgressBar),
        ("meter", Role::Meter),
        ("chart", Role::Figure),
        ("list", Role::List),
        ("table", Role::Table),
        ("image", Role::Image),
        ("text", Role::Text),
    ];

    const NAMES: &[&str] = &[
        "generic",
        "button",
        "slider",
        "progress_bar",
        "meter",
        "chart",
        "list",
        "table",
        "image",
        "text",
    ];

    pub(super) const fn default() -> Role {
        Role::Group
    }

    pub(super) fn serialize<S: Serializer>(role: &Role, serializer: S) -> Result<S::Ok, S::Error> {
        let name = ROLES
            .iter()
            .find(|(_, known)| known == role)
            .map_or(role.as_str(), |(name, _)| name);
        serializer.serialize_str(name)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Role, D::Error> {
        let name = String::deserialize(deserializer)?;
        ROLES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, role)| *role)
            .ok_or_else(|| D::Error::unknown_variant(&name, NAMES))
    }
}

/// Whether `name` is a valid widget type name: lowercase ASCII letters,
/// digits, `-` and `_`, starting with a letter, at most 64 bytes.
pub fn valid_type_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 64
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

/// The outcome of [`dispatch`]: whether the widget used the input and the
/// messages it emitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatched {
    /// Whether the widget used the input.
    pub result: EventResult,
    /// The messages the widget emitted, in order.
    pub messages: Vec<String>,
}

/// Deliver a terminal input to a widget drawn at `area` in an immediate
/// frame. See [`WidgetInput::from_interaction`] for which inputs convert;
/// the application decides which widget has focus and only dispatches key
/// presses to that one.
pub fn dispatch<W: CustomWidget + ?Sized>(
    widget: &mut W,
    input: &InteractionInput,
    area: Rect,
) -> Dispatched {
    match WidgetInput::from_interaction(input, area) {
        Some(input) => dispatch_input(widget, &input, Size::new(area.width, area.height)),
        None => Dispatched {
            result: EventResult::Ignored,
            messages: Vec::new(),
        },
    }
}

/// Deliver a [`WidgetInput`] (such as a focus change) to a widget laid out
/// at `size`.
pub fn dispatch_input<W: CustomWidget + ?Sized>(
    widget: &mut W,
    input: &WidgetInput,
    size: Size,
) -> Dispatched {
    let mut context = EventContext::new(size);
    let result = widget.handle_event(input, &mut context);
    Dispatched {
        result,
        messages: context.take_messages(),
    }
}

/// Draw a widget into `area` of `buffer`, clipped to `area`.
pub fn render<W: CustomWidget + ?Sized>(
    widget: &W,
    area: Rect,
    buffer: &mut Buffer,
    context: &RenderContext<'_>,
) {
    let area = area.intersection(buffer.area());
    if area.empty() {
        return;
    }
    let Some(mut region) = Buffer::try_empty(area) else {
        return;
    };
    widget.render(area, &mut region, context);
    buffer.merge(&region);
}

impl Frame<'_> {
    /// Draw a [`CustomWidget`] into `area` with the terminal's theme, no
    /// focus and no part styles.
    pub fn render_custom<W: CustomWidget + ?Sized>(&mut self, widget: &W, area: Rect) {
        let context = RenderContext::new(self.theme());
        render(widget, area, self.buffer, &context);
    }

    /// Draw a [`CustomWidget`] into `area` with an explicit context, for
    /// focus, hover or part styles.
    pub fn render_custom_with<W: CustomWidget + ?Sized>(
        &mut self,
        widget: &W,
        area: Rect,
        context: &RenderContext<'_>,
    ) {
        render(widget, area, self.buffer, context);
    }
}

pub(crate) type SharedWidget = Arc<Mutex<dyn CustomWidget + Send>>;

pub(crate) fn lock(widget: &SharedWidget) -> MutexGuard<'_, dyn CustomWidget + Send + 'static> {
    widget.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Shared ownership of a widget mounted in a retained view.
///
/// The application keeps the handle and builds [`Node::custom_widget`] from it on
/// every render; the session and the application see the same widget
/// value, so state changed by an input is there when the application reads
/// it. Access is through closures, so no lock is held across session calls.
pub struct WidgetHandle<W> {
    widget: Arc<Mutex<W>>,
    revision: Arc<AtomicU64>,
}

impl<W> Clone for WidgetHandle<W> {
    fn clone(&self) -> Self {
        Self {
            widget: Arc::clone(&self.widget),
            revision: Arc::clone(&self.revision),
        }
    }
}

impl<W: std::fmt::Debug> std::fmt::Debug for WidgetHandle<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.read(|widget| f.debug_tuple("WidgetHandle").field(widget).finish())
    }
}

impl<W> WidgetHandle<W> {
    /// Read the widget.
    pub fn read<R>(&self, read: impl FnOnce(&W) -> R) -> R {
        read(&self.widget.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Change the widget. A view rebuilt afterwards repaints it.
    pub fn update<R>(&self, update: impl FnOnce(&mut W) -> R) -> R {
        let result = update(&mut self.widget.lock().unwrap_or_else(PoisonError::into_inner));
        self.revision.fetch_add(1, Ordering::Relaxed);
        result
    }
}

impl<W: CustomWidget + Send + 'static> WidgetHandle<W> {
    /// Share `widget` between the application and the session.
    pub fn new(widget: W) -> Self {
        Self {
            widget: Arc::new(Mutex::new(widget)),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }

    /// The retained node for this widget, the same as [`Node::custom_widget`].
    pub fn node(&self, key: Key) -> Node {
        Node::custom_widget(key, self)
    }

    pub(crate) fn shared(&self) -> (SharedWidget, Arc<AtomicU64>) {
        let widget: SharedWidget = self.widget.clone();
        (widget, Arc::clone(&self.revision))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_names_are_lowercase_identifiers() {
        assert!(valid_type_name("knob"));
        assert!(valid_type_name("gantt-chart_2"));
        assert!(!valid_type_name(""));
        assert!(!valid_type_name("Knob"));
        assert!(!valid_type_name("2knob"));
        assert!(!valid_type_name("kn ob"));
        assert!(!valid_type_name(&"k".repeat(65)));
    }

    #[test]
    fn pointer_inputs_are_relative_and_clipped_to_the_area() {
        let area = Rect::new(4, 2, 5, 3);
        let at = |column, row| InteractionInput::Pointer {
            column,
            row,
            pointer: PointerKind::Down(crate::PointerButton::Left),
            modifiers: Modifiers::default(),
        };
        assert_eq!(
            WidgetInput::from_interaction(&at(6, 3), area),
            Some(WidgetInput::Pointer {
                column: 2,
                row: 1,
                kind: PointerKind::Down(crate::PointerButton::Left),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(WidgetInput::from_interaction(&at(9, 3), area), None);
        let tab = InteractionInput::Key {
            key: KeySymbol::Tab,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        };
        assert_eq!(WidgetInput::from_interaction(&tab, area), None);
    }
}
