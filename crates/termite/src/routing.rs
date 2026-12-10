// The basic `Input` model is deprecated since 0.6 and still served here until 0.7 removes it.
#![allow(deprecated)]

use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use crate::{
    ComponentId, Error, Event, Input, InputModes, InteractionInput, Invalidation, Key, KeyPhase,
    KeySymbol, Mode, Modifiers, PointerBoundary, PointerButton, PointerClick, PointerKind,
    RoutedInput, Session, view::Kind,
};

const FOCUS_HISTORY: usize = 64;
const CLICK_HISTORY: usize = 64;
const DEFAULT_CLICK_INTERVAL: Duration = Duration::from_millis(500);

/// One notification sent to a component when keyboard focus changes.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum FocusEvent {
    /// The component lost focus.
    Blur {
        /// The component.
        component: ComponentId,
    },
    /// The component gained focus.
    Focus {
        /// The component.
        component: ComponentId,
    },
    /// A descendant of the component lost focus.
    DescendantBlur {
        /// The ancestor that is notified.
        component: ComponentId,
        /// The descendant that lost focus.
        descendant: ComponentId,
    },
    /// A descendant of the component gained focus.
    DescendantFocus {
        /// The ancestor that is notified.
        component: ComponentId,
        /// The descendant that gained focus.
        descendant: ComponentId,
    },
}

#[derive(Default)]
pub(crate) struct FocusNotifications {
    path: Vec<ComponentId>,
    ready: VecDeque<Vec<FocusEvent>>,
}

impl FocusNotifications {
    fn synchronize(&mut self, next: Vec<ComponentId>) {
        if self.path == next {
            return;
        }
        let previous = std::mem::replace(&mut self.path, next);
        let next = &self.path;
        let target_changed = previous.first() != next.first();
        let mut events = Vec::new();
        if let Some((&descendant, ancestors)) = previous.split_first() {
            if target_changed {
                events.push(FocusEvent::Blur {
                    component: descendant,
                });
            }
            events.extend(
                ancestors
                    .iter()
                    .copied()
                    .filter(|ancestor| target_changed || !next[1..].contains(ancestor))
                    .map(|component| FocusEvent::DescendantBlur {
                        component,
                        descendant,
                    }),
            );
        }
        if let Some((&descendant, ancestors)) = next.split_first() {
            if target_changed {
                events.push(FocusEvent::Focus {
                    component: descendant,
                });
            }
            events.extend(
                ancestors
                    .iter()
                    .copied()
                    .filter(|ancestor| target_changed || !previous[1..].contains(ancestor))
                    .map(|component| FocusEvent::DescendantFocus {
                        component,
                        descendant,
                    }),
            );
        }
        if !events.is_empty() {
            if self.ready.len() == FOCUS_HISTORY {
                self.ready.pop_front();
            }
            self.ready.push_back(events);
        }
    }
}

/// Completed clicks waiting for the client and the configured chain interval.
pub(crate) struct Clicks {
    interval: Duration,
    pub(crate) ready: VecDeque<PointerClick>,
    /// Whether click chains and the copy key act on screen text selection.
    pub(crate) screen_selection: bool,
}

impl Default for Clicks {
    fn default() -> Self {
        Self {
            interval: DEFAULT_CLICK_INTERVAL,
            ready: VecDeque::new(),
            screen_selection: false,
        }
    }
}

/// A press that can complete a click on the component it started over.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ClickPress {
    owner: ComponentId,
    button: PointerButton,
    capture: Option<ComponentId>,
}

/// The last completed click that a following click can extend.
#[derive(Clone, Copy)]
struct ClickChain {
    owner: ComponentId,
    button: PointerButton,
    cell: (u16, u16),
    completed: Duration,
    count: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PointerPress {
    pub(crate) owner: ComponentId,
    action: Option<crate::ActionId>,
}

#[derive(Default)]
pub(crate) struct Routing {
    pub(crate) capture: Option<ComponentId>,
    pub(crate) editor_capture: Option<ComponentId>,
    pub(crate) pointer_press: Option<PointerPress>,
    pub(crate) label_press: Option<crate::label::LabelPress>,
    click_press: Option<ClickPress>,
    click_chain: Option<ClickChain>,
    hovered: Option<ComponentId>,
    pub(crate) hover_cell: Option<(u16, u16)>,
    pub(crate) table_hover: bool,
    pub(crate) pointer_cell: Option<(u16, u16)>,
    text_recipients: HashSet<ComponentId>,
    pub(crate) scroll_pointer: crate::scroll::ScrollPointer,
    pub(crate) split: crate::split::SplitPointer,
    pub(crate) text_selection: crate::selection::TextSelectionState,
}

impl Routing {
    pub(crate) fn hovered_key(&self) -> Option<Key> {
        self.hovered.map(|component| component.key)
    }

    pub(crate) fn capture_owner(&self) -> Option<ComponentId> {
        self.capture
            .or(self.editor_capture)
            .or(self.split.capture())
    }

    /// Forget the hovered component and its hover cell.
    pub(crate) fn clear_hover(&mut self) {
        self.hovered = None;
        self.hover_cell = None;
        self.table_hover = false;
    }

    pub(crate) fn release_pointer(&mut self) {
        self.capture = None;
        self.editor_capture = None;
        self.pointer_press = None;
        self.label_press = None;
        self.clear_clicks();
        self.hovered = None;
        self.hover_cell = None;
        self.table_hover = false;
        self.pointer_cell = None;
        self.scroll_pointer = Default::default();
        self.split = Default::default();
        self.text_selection.release_pointer();
    }

    fn pointer_boundaries(&mut self, next: Option<ComponentId>) -> Vec<PointerBoundary> {
        let previous = std::mem::replace(&mut self.hovered, next);
        if previous == next {
            return Vec::new();
        }
        previous
            .map(|component| PointerBoundary::Leave { component })
            .into_iter()
            .chain(next.map(|component| PointerBoundary::Enter { component }))
            .collect()
    }

    fn clear_clicks(&mut self) {
        self.click_press = None;
        self.click_chain = None;
    }

    pub(crate) fn unmount(&mut self, id: ComponentId) {
        self.text_recipients.remove(&id);
        if self.click_press.is_some_and(|press| press.owner == id)
            || self.click_chain.is_some_and(|chain| chain.owner == id)
        {
            self.clear_clicks();
        }
        self.scroll_pointer.unmount(id);
        self.split.unmount(id);
        self.text_selection.unmount(id);
        if self.capture == Some(id) {
            self.capture = None;
        }
        if self.editor_capture == Some(id) {
            self.editor_capture = None;
        }
        if self.pointer_press.is_some_and(|press| press.owner == id) {
            self.pointer_press = None;
        }
        if self.hovered == Some(id) {
            self.hovered = None;
            self.hover_cell = None;
            self.table_hover = false;
        }
    }

    pub(crate) fn accepts_text(&self, id: ComponentId) -> bool {
        self.text_recipients.contains(&id)
    }
}

impl Session {
    fn invalidate_hover(&mut self) {
        if let Some(invalidation) = self.styles.hover_invalidation() {
            self.invalidate(invalidation);
        }
    }

    fn clear_table_hover(&mut self) {
        if std::mem::take(&mut self.routing.table_hover) {
            self.invalidate(Invalidation::Paint);
        }
    }

    pub(crate) fn reset_pointer(&mut self) {
        self.clear_table_hover();
        let was_hovering = self.routing.hovered_key().is_some();
        if let Some(component) = self.routing.hovered {
            self.chart_hover_changed(&[component]);
        }
        let repaint_links = self.styles.uses_action_link_hover && self.routing.hover_cell.is_some();
        self.clear_scroll_pointer();
        self.clear_split_pointer();
        self.routing.release_pointer();
        self.clear_tooltip();
        if repaint_links {
            self.invalidate(Invalidation::Paint);
        }
        if was_hovering {
            self.invalidate_hover();
        }
    }

    /// Read the next ordered focus transition, including notifications to ancestors.
    /// The session retains the most recent 64 transitions.
    pub fn poll_focus_events(&mut self) -> Result<Option<Vec<FocusEvent>>, Error> {
        self.ensure_open()?;
        Ok(self.focus_notifications.ready.pop_front())
    }

    /// Read the next completed pointer click with its consecutive click count.
    /// The session retains the most recent 64 clicks.
    pub fn poll_click(&mut self) -> Result<Option<PointerClick>, Error> {
        self.ensure_open()?;
        Ok(self.clicks.ready.pop_front())
    }

    /// The longest time between completed clicks that continues a click chain.
    pub fn click_interval(&self) -> Result<Duration, Error> {
        self.ensure_open()?;
        Ok(self.clicks.interval)
    }

    /// Set the longest time between completed clicks that continues a click chain.
    /// The default is 500 ms. A zero interval is rejected.
    pub fn set_click_interval(&mut self, interval: Duration) -> Result<(), Error> {
        self.ensure_open()?;
        if interval.is_zero() {
            return Err(Error::InvalidMotion);
        }
        self.clicks.interval = interval;
        Ok(())
    }

    /// The component that owns a click at this cell: the application capture owner,
    /// or the uncaptured hit within the active screen.
    fn click_owner(
        &mut self,
        column: u16,
        row: u16,
        outside_viewport: bool,
    ) -> Result<Option<ComponentId>, Error> {
        if outside_viewport {
            return Ok(None);
        }
        if let Some(owner) = self.routing.capture {
            return Ok(Some(owner));
        }
        if self.notification_at(column, row)?.is_some()
            || !self.navigation.permits_pointer(self.size, column, row)
        {
            return Ok(None);
        }
        let key = match self.popover_hit(column, row) {
            Some(hit) => hit,
            None => self.refresh_frame()?.hit_test(column, row),
        };
        Ok(key.and_then(|key| self.component(key)).map(|node| node.id))
    }

    /// Track click chains and return the click this input completes.
    fn track_click(
        &mut self,
        input: &InteractionInput,
        outside_viewport: bool,
    ) -> Result<Option<PointerClick>, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers,
        } = *input
        else {
            return Ok(None);
        };
        match pointer {
            PointerKind::Down(button) => {
                let capture = self.routing.capture;
                self.routing.click_press =
                    self.click_owner(column, row, outside_viewport)?
                        .map(|owner| ClickPress {
                            owner,
                            button,
                            capture,
                        });
                // A press that no component can own still interrupts the chain.
                if self.routing.click_press.is_none() {
                    self.routing.click_chain = None;
                }
            }
            PointerKind::Drag(_) => self.routing.clear_clicks(),
            PointerKind::Up(button) => {
                let Some(press) = self.routing.click_press.take() else {
                    return Ok(None);
                };
                let owner = self.click_owner(column, row, outside_viewport)?;
                if press.button != button
                    || owner != Some(press.owner)
                    || self.routing.capture != press.capture
                {
                    self.routing.click_chain = None;
                    return Ok(None);
                }
                let now = self.scheduler.now();
                let cell = (column, row);
                let count = match self.routing.click_chain {
                    Some(chain)
                        if chain.owner == press.owner
                            && chain.button == button
                            && chain.cell == cell
                            && now.saturating_sub(chain.completed) <= self.clicks.interval =>
                    {
                        chain.count.saturating_add(1)
                    }
                    _ => 1,
                };
                self.routing.click_chain = Some(ClickChain {
                    owner: press.owner,
                    button,
                    cell,
                    completed: now,
                    count,
                });
                if self.clicks.ready.len() == CLICK_HISTORY {
                    self.clicks.ready.pop_front();
                }
                let click = PointerClick {
                    component: press.owner,
                    button,
                    column,
                    row,
                    modifiers,
                    count,
                };
                self.clicks.ready.push_back(click);
                return Ok(Some(click));
            }
            PointerKind::Move | PointerKind::Wheel { .. } => {}
        }
        Ok(None)
    }

    /// Enable focus and paste delivery for a mounted text control.
    pub fn set_text_recipient(&mut self, key: Key, enabled: bool) -> Result<(), Error> {
        let component = self.task_owner(key)?;
        let changed = if enabled {
            self.routing.text_recipients.insert(component)
        } else {
            self.routing.text_recipients.remove(&component)
        };
        if changed {
            self.invalidate(self.styles.state_invalidation());
        }
        self.reconcile_focus();
        Ok(())
    }

    /// Focus an eligible control or scroll region on the current view.
    pub fn focus(&mut self, key: Key) -> Result<(), Error> {
        self.ensure_open()?;
        if !self.focusable(key) {
            return Err(Error::InvalidFocus(key));
        }
        self.set_focus(Some(key));
        Ok(())
    }

    /// Changes pointer capture to the specified mounted component, or releases it.
    pub fn capture_pointer(&mut self, owner: Option<Key>) -> Result<(), Error> {
        self.ensure_open()?;
        self.routing.capture = owner.map(|key| self.task_owner(key)).transpose()?;
        if self.routing.capture.is_some() {
            self.clear_tooltip();
        }
        self.routing.pointer_press = None;
        self.routing.clear_clicks();
        self.clear_table_hover();
        self.routing.editor_capture = None;
        self.clear_scroll_pointer();
        self.clear_split_pointer();
        self.sync_capture_notifications();
        Ok(())
    }

    /// The optional reports enabled for this session. Key phases have a press-only fallback.
    pub fn input_modes(&self) -> Result<InputModes, Error> {
        match &self.mode {
            Mode::Headless => Ok(self.headless_modes),
            Mode::Live(terminal) => Ok(terminal.input_modes()),
            Mode::Suspended(_) => Ok(InputModes::default()),
            Mode::Closed => Err(Error::Closed),
        }
    }

    /// Set the requested optional reports for either a live or headless session.
    pub fn configure_input_modes(&mut self, modes: InputModes) -> Result<InputModes, Error> {
        let effective = match &mut self.mode {
            Mode::Closed => return Err(Error::Closed),
            Mode::Live(terminal) => match terminal.configure_input_modes(modes) {
                Ok(effective) => effective,
                Err(error) => {
                    let _ = self.close();
                    return Err(error.into());
                }
            },
            Mode::Headless => {
                self.headless_modes = modes;
                modes
            }
            Mode::Suspended(_) => InputModes::default(),
        };
        self.requested_input = modes;
        if !effective.mouse {
            self.reset_pointer();
        }
        Ok(effective)
    }

    /// Configure optional reports for a deterministic headless transport.
    pub fn set_headless_input_modes(&mut self, modes: InputModes) -> Result<(), Error> {
        self.ensure_open()?;
        if !matches!(&self.mode, Mode::Headless) {
            return Err(Error::NotHeadless);
        }
        self.headless_modes = modes;
        self.requested_input = modes;
        if !modes.mouse {
            self.reset_pointer();
        }
        Ok(())
    }

    /// Enqueue a normalized input through the same dispatcher as a live terminal.
    /// Returns false when the optional report is disabled for this headless transport.
    pub fn inject_interaction(&mut self, input: InteractionInput) -> Result<bool, Error> {
        self.queue_interaction(input, false)
    }

    pub(crate) fn queue_interaction(
        &mut self,
        input: InteractionInput,
        outside_viewport: bool,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        if !matches!(&self.mode, Mode::Headless) {
            return Err(Error::NotHeadless);
        }
        if !self.headless_modes.accepts(&input) {
            return Ok(false);
        }
        self.input.push_back(if outside_viewport {
            QueuedInput::OutsidePointer(input)
        } else {
            QueuedInput::Interaction(input)
        });
        self.event_loop.input_queued();
        Ok(true)
    }

    /// Poll the next input along with its routing and legacy semantic outcome.
    ///
    /// ```
    /// use std::time::Duration;
    /// use termite::{Event, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Session, Size, Theme};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
    /// session.submit(Node::button(1, "OK", 7))?;
    /// session.inject_interaction(InteractionInput::Key {
    ///     key: KeySymbol::Enter,
    ///     phase: KeyPhase::Press,
    ///     modifiers: Modifiers::default(),
    /// })?;
    /// let routed = session.poll_interaction(Duration::ZERO)?.expect("an input");
    /// assert_eq!(routed.target, Some(1));
    /// assert_eq!(routed.outcome, Event::Action(7));
    /// # Ok(())
    /// # }
    /// ```
    pub fn poll_interaction(&mut self, timeout: Duration) -> Result<Option<RoutedInput>, Error> {
        Ok(self
            .poll_interaction_with_pointer_boundaries(timeout)?
            .map(|(routed, _)| routed))
    }

    /// Poll normalized input and report any component boundary crossings in leave-then-enter order.
    /// Captured pointer moves use the capture owner and produce no boundary events.
    pub fn poll_interaction_with_pointer_boundaries(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<(RoutedInput, Vec<PointerBoundary>)>, Error> {
        let polled = self.with_text_width(|session| session.route_next_interaction(timeout));
        self.sync_capture_notifications();
        if self.devtools.is_some()
            && let Ok(Some((routed, _))) = &polled
        {
            self.record_devtools_routed(routed);
        }
        polled
    }

    fn route_next_interaction(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<(RoutedInput, Vec<PointerBoundary>)>, Error> {
        let next = self.next_input(timeout)?;
        self.expire_notifications();
        let Some(next) = next else {
            return Ok(None);
        };
        if matches!(&self.mode, Mode::Headless)
            && matches!(&next, QueuedInput::Interaction(input) if !self.headless_modes.accepts(input))
        {
            return Ok(None);
        }
        let outside_viewport = matches!(&next, QueuedInput::OutsidePointer(_));
        let (input, legacy) = match next {
            QueuedInput::Legacy(input) => (input.into(), input),
            QueuedInput::Interaction(input) | QueuedInput::OutsidePointer(input) => {
                let legacy = input.legacy();
                (input, legacy)
            }
        };
        self.reconcile_hidden_focus();
        let target = self.target_for(&input, outside_viewport)?;
        if self.devtools.is_some()
            && let Some(outcome) = self.devtools_intercept(&input, target)
        {
            return Ok(Some((
                RoutedInput {
                    input,
                    target,
                    outcome,
                },
                Vec::new(),
            )));
        }
        let click = self.track_click(&input, outside_viewport)?;
        // Resolve toast clicks against the frame that produced the target.
        let notification_action = self.route_notification_pointer(&input, outside_viewport)?;
        if let InteractionInput::Pointer { column, row, .. } = input {
            self.routing.pointer_cell = (!outside_viewport).then_some((column, row));
        }
        let captured = self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture())
            .is_some();
        let ends_outside = outside_viewport
            && self.routing.capture.is_none()
            && matches!(
                input,
                InteractionInput::Pointer {
                    pointer: PointerKind::Up(PointerButton::Left),
                    ..
                }
            );
        let boundaries = if (!captured || ends_outside)
            && let InteractionInput::Pointer {
                column,
                row,
                pointer,
                ..
            } = input
            && (pointer == PointerKind::Move || ends_outside)
        {
            let hover_target = target.filter(|_| !outside_viewport);
            let hovered = hover_target
                .and_then(|key| self.component(key))
                .map(|node| node.id);
            let cell = hovered.map(|_| (column, row));
            let previous = std::mem::replace(&mut self.routing.hover_cell, cell);
            let table_hover = hover_target
                .is_some_and(|key| matches!(self.widget(key), Some(crate::Widget::Table(_))));
            let previous_table_hover =
                std::mem::replace(&mut self.routing.table_hover, table_hover);
            if ((previous != cell || self.routing.hovered != hovered)
                && self.styles.uses_action_link_hover)
                || (table_hover != previous_table_hover)
                || (table_hover && previous != cell)
            {
                self.invalidate(Invalidation::Paint);
            }
            self.hover_tooltip(hovered, (column, row));
            self.routing.pointer_boundaries(hovered)
        } else {
            Vec::new()
        };
        if !boundaries.is_empty() {
            self.invalidate_hover();
            let components: Vec<_> = boundaries
                .iter()
                .map(|boundary| match *boundary {
                    PointerBoundary::Leave { component } | PointerBoundary::Enter { component } => {
                        component
                    }
                })
                .collect();
            self.chart_hover_changed(&components);
        }
        if target == self.routing.hovered_key()
            && matches!(input, InteractionInput::Key {
                key: KeySymbol::Up | KeySymbol::Down | KeySymbol::Left | KeySymbol::Right |
                    KeySymbol::PageUp | KeySymbol::PageDown | KeySymbol::Home | KeySymbol::End |
                    KeySymbol::Enter,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if modifiers == Modifiers::default())
        {
            self.clear_table_hover();
        }
        self.close_field_menu_outside(target, &input);
        let outcome = if self.route_preedit_key(&input)
            || self.route_field_menu_key(&input)?
            || self.escape_restores(&input)?
        {
            Event::Updated
        } else if let Some(action) = self.shortcut_action(&input) {
            if self.screen_reader_action(action) {
                Event::Updated
            } else {
                Event::Action(action)
            }
        } else if let Some(activation) = self.container_activation(target, &input) {
            activation
        } else {
            let hit = target.filter(|_| !outside_viewport);
            let scrollbar =
                self.routing.capture_owner().is_none() && self.route_scroll_pointer(hit, &input)?;
            let scrollbar = scrollbar || self.route_split_pointer(hit, &input, click)?;
            self.route_text_selection(&input, outside_viewport, scrollbar)?;
            if let Some(click) = click.filter(|_| !scrollbar) {
                self.select_clicked_text(&click)?;
            }
            if !scrollbar && !outside_viewport {
                self.route_container_press(hit, &input);
            }
            let label_handled = self.route_label_target(hit.filter(|_| !scrollbar), &input)?;
            let click_action = self.route_click(hit.filter(|_| !scrollbar), &input)?;
            let pointer_action = if scrollbar {
                None
            } else {
                click_action.or(self.footer_action(hit, &input)?)
            }
            .or(notification_action);
            let handled = scrollbar
                || pointer_action.is_some()
                || label_handled
                || match target {
                    Some(key) => {
                        self.route_custom(key, &input)?
                            || self.route_widget(key, &input)?
                            || self.route_pane(key, &input)?
                            || self.route_split(key, &input)?
                            || self.route_text_target(key, &input)?
                            || self.route_list(key, &input)?
                            || self.route_scroll(key, &input)?
                    }
                    None => false,
                };
            match input {
                InteractionInput::Pointer { .. } => pointer_action.map_or_else(
                    || target.map_or(Event::Updated, Event::Targeted),
                    Event::Action,
                ),
                InteractionInput::TerminalFocus { focused: false } => {
                    self.reset_pointer();
                    Event::Updated
                }
                _ if handled => Event::Updated,
                InteractionInput::Key { .. }
                    if legacy == Input::Interrupt && self.copy_screen_selection()? =>
                {
                    Event::Updated
                }
                InteractionInput::Key { .. }
                    if legacy == Input::Escape && self.navigation.is_modal() =>
                {
                    self.pop_screen(None)?;
                    Event::Updated
                }
                _ => self.dispatch_legacy(legacy)?,
            }
        };
        if matches!(
            input,
            InteractionInput::Pointer {
                pointer: PointerKind::Up(crate::PointerButton::Left),
                ..
            }
        ) {
            self.routing.editor_capture = None;
        }
        if self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture())
            .is_some()
        {
            self.clear_tooltip();
        }
        Ok(Some((
            RoutedInput {
                input,
                target,
                outcome,
            },
            boundaries,
        )))
    }

    fn route_click(
        &mut self,
        target: Option<Key>,
        input: &InteractionInput,
    ) -> Result<Option<crate::ActionId>, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            ..
        } = *input
        else {
            return Ok(None);
        };
        if pointer == PointerKind::Drag(PointerButton::Left) {
            self.routing.pointer_press = None;
            return Ok(None);
        }
        if !matches!(
            pointer,
            PointerKind::Down(PointerButton::Left) | PointerKind::Up(PointerButton::Left)
        ) {
            return Ok(None);
        }
        let component = target
            .filter(|_| {
                self.routing.capture_owner().is_none()
                    && self.routing.scroll_pointer.capture().is_none()
                    && self.overlays.pointer_target(column, row).is_none()
            })
            .and_then(|key| self.component(key))
            .map(|component| (component.id, component.kind));
        let hit = match component {
            Some((owner, crate::ComponentKind::Button)) => self
                .buttons
                .get(&owner.key)
                .copied()
                .map(|action| PointerPress {
                    owner,
                    action: Some(action),
                }),
            Some((owner, crate::ComponentKind::Header)) => {
                let action = match self.refresh_frame()?.text_target(column, row) {
                    Some((key, crate::TextTarget::Action(action))) if key == owner.key => {
                        Some(*action)
                    }
                    _ => None,
                };
                let expandable = self
                    .root
                    .as_ref()
                    .and_then(|root| root.find(owner.key))
                    .is_some_and(|node| matches!(&node.kind, Kind::Header(header) if header.options.expand_on_click));
                (action.is_some() || expandable).then_some(PointerPress { owner, action })
            }
            _ => None,
        };
        if pointer == PointerKind::Down(PointerButton::Left) {
            self.routing.pointer_press = hit;
            if let Some((owner, crate::ComponentKind::Button)) = component
                && hit.is_some()
            {
                self.set_focus(Some(owner.key));
            }
        } else if let Some(pressed) = self
            .routing
            .pointer_press
            .take()
            .filter(|&pressed| Some(pressed) == hit)
        {
            if let Some(action) = pressed.action {
                return Ok(Some(action));
            }
            let key = pressed.owner.key;
            self.set_header_tall(key, !self.header_tall(key)?)?;
        }
        Ok(None)
    }

    fn footer_action(
        &mut self,
        target: Option<Key>,
        input: &InteractionInput,
    ) -> Result<Option<crate::ActionId>, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer: PointerKind::Down(crate::PointerButton::Left),
            ..
        } = input
        else {
            return Ok(None);
        };
        let Some(key) = target else {
            return Ok(None);
        };
        if self.routing.capture_owner().is_some()
            || self.component(key).map(|node| node.kind) != Some(crate::ComponentKind::Footer)
        {
            return Ok(None);
        }
        Ok(match self.refresh_frame()?.text_target(*column, *row) {
            Some((owner, crate::TextTarget::Action(action))) if owner == key => Some(*action),
            _ => None,
        })
    }

    fn target_for(
        &mut self,
        input: &InteractionInput,
        outside_viewport: bool,
    ) -> Result<Option<Key>, Error> {
        Ok(match input {
            InteractionInput::Pointer { column, row, .. } => {
                self.reconcile_hidden_capture();
                if self.routing.scroll_pointer.capture().is_some()
                    || self.routing.editor_capture.is_some()
                {
                    self.refresh_frame()?;
                }
                if let Some(owner) = self
                    .routing
                    .capture_owner()
                    .or(self.routing.scroll_pointer.capture())
                {
                    Some(owner.key)
                } else if !outside_viewport
                    && self.notification_at(*column, *row)?.is_none()
                    && self.navigation.permits_pointer(self.size, *column, *row)
                {
                    match self.popover_hit(*column, *row) {
                        Some(hit) => hit,
                        None => self
                            .refresh_frame()?
                            .hit_test(*column, *row)
                            .map(|key| self.disabled_list_owner(key).unwrap_or(key)),
                    }
                } else {
                    None
                }
            }
            InteractionInput::Paste { .. }
            | InteractionInput::Text { .. }
            | InteractionInput::Compose { .. } => self.focused_key().filter(|key| {
                self.custom_focusable(*key).is_some()
                    || self.widget(*key).is_some_and(crate::Widget::accepts_text)
                    || self
                        .component(*key)
                        .is_some_and(|node| self.routing.accepts_text(node.id))
            }),
            InteractionInput::Key { .. } | InteractionInput::TerminalFocus { .. } => {
                self.focused_key()
            }
            _ => None,
        })
    }

    pub(crate) fn focusable(&self, key: Key) -> bool {
        self.within_maximized(key) && self.focusable_in_layout(key) && !self.covered(key)
    }

    /// Focus eligibility in the screen's normal arrangement.
    pub(crate) fn focusable_in_layout(&self, key: Key) -> bool {
        if !self.layout_visible(key) || self.disabled_list_owner(key).is_some() {
            return false;
        }
        if let Some(widget) = self.widget(key) {
            return widget.focusable();
        }
        if let Some(focusable) = self.custom_focusable(key) {
            return focusable;
        }
        if let Some(list) = self.structured_list(key) {
            return list.enabled();
        }
        if self.scroll_container(key) {
            return true;
        }
        self.buttons.contains_key(&key)
            || self
                .root
                .as_ref()
                .and_then(|root| root.find(key))
                .is_some_and(|node| {
                    node.has_text_targets()
                        || node.has_pane_header()
                        || node.focusable_container()
                        || node.split_focusable()
                })
            || self.component(key).is_some_and(|node| {
                node.kind != crate::ComponentKind::Button && self.routing.accepts_text(node.id)
            })
    }

    pub(crate) fn scroll_container(&self, key: Key) -> bool {
        use crate::ComponentKind;
        match self.component(key).map(|node| node.kind) {
            Some(ComponentKind::Scroll) => true,
            Some(ComponentKind::Row | ComponentKind::Column) if self.styles.uses_overflow => {
                let Some(root) = &self.root else { return false };
                let mut path = Vec::new();
                root.find_displayed_path(key, &mut path)
                    && self
                        .styles
                        .has_scroll_overflow(&path, self.selector_context())
            }
            _ => false,
        }
    }

    pub(crate) fn styled_visible(&self, key: Key) -> bool {
        self.layout_visible(key) && self.presented(key)
    }

    /// Visibility in the screen's normal arrangement, ignoring maximization.
    pub(crate) fn layout_visible(&self, key: Key) -> bool {
        let Some(root) = &self.root else { return false };
        if !self.styles.filters_presentation() {
            return root.visible(key);
        }
        let mut path = Vec::new();
        root.find_displayed_path(key, &mut path)
            && self.styles.path_visible(&path, self.selector_context())
    }

    pub(crate) fn reconcile_visibility(&mut self) {
        let hovered = self.routing.hovered_key();
        let captured = self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture());
        if hovered.is_some_and(|key| !self.styled_visible(key))
            || captured.is_some_and(|owner| !self.styled_visible(owner.key))
        {
            self.reset_pointer();
        }
        self.reconcile_focus();
    }

    pub(crate) fn reconcile_hidden_focus(&mut self) {
        if self.focus.is_some_and(|key| {
            (self.styles.filters_presentation() && !self.styled_visible(key)) || self.covered(key)
        }) {
            self.reconcile_focus();
        }
    }

    pub(crate) fn reconcile_hidden_capture(&mut self) {
        let owner = self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture());
        if self.styles.filters_presentation()
            && owner.is_some_and(|owner| !self.styled_visible(owner.key))
        {
            self.routing.capture = None;
            self.routing.editor_capture = None;
            self.clear_scroll_pointer();
            self.clear_split_pointer();
        }
        self.release_covered_capture();
    }

    pub(crate) fn reconcile_focus(&mut self) {
        if let Some(press) = self.routing.pointer_press
            && (!self.styled_visible(press.owner.key)
                || self.component(press.owner.key).is_some_and(|component| {
                    component.kind == crate::ComponentKind::Button
                        && self.buttons.get(&press.owner.key).copied() != press.action
                }))
        {
            self.routing.pointer_press = None;
        }
        let key = self.focus.filter(|&key| self.focusable(key)).or_else(|| {
            self.components()
                .iter()
                .map(|node| node.id.key)
                .find(|&key| self.in_focus_order(key))
        });
        self.set_focus(key);
    }

    /// Drop the open input-method composition of the editor at `key`.
    pub(crate) fn cancel_preedit(&mut self, key: Key) {
        if let Some(crate::Widget::Editor(widget)) = self.widget_mut(key)
            && widget.editor.cancel_preedit()
        {
            self.invalidate(Invalidation::Paint);
        }
    }

    /// While the focused editor composes, keys belong to the input method:
    /// Escape cancels the composition and every key is consumed, so no
    /// binding, focus move or legacy input acts on it.
    fn route_preedit_key(&mut self, input: &InteractionInput) -> bool {
        let InteractionInput::Key { key, phase, .. } = input else {
            return false;
        };
        let Some(focus) = self.focus else {
            return false;
        };
        let Some(crate::Widget::Editor(widget)) = self.widget_mut(focus) else {
            return false;
        };
        if widget.editor.preedit().is_none() {
            return false;
        }
        if *key == KeySymbol::Escape && *phase != KeyPhase::Release {
            self.cancel_preedit(focus);
        }
        true
    }

    pub(crate) fn set_focus(&mut self, key: Option<Key>) {
        if key != self.focus {
            if let Some(previous) = self.focus {
                self.dismiss_select(previous);
                self.cancel_preedit(previous);
                self.queue_field_validation(previous, crate::ValidationTrigger::Blur);
            }
            if self
                .routing
                .editor_capture
                .is_some_and(|owner| Some(owner.key) != key)
            {
                self.routing.editor_capture = None;
            }
            let previous = std::mem::replace(&mut self.focus, key);
            self.restart_caret_blink();
            self.focus_reveal = key.is_some();
            self.invalidate(self.styles.state_invalidation());
            self.custom_focus_changed(previous, key);
        }
        let path = self
            .components
            .ancestors_including(key)
            .map(|node| node.id)
            .collect();
        self.focus_notifications.synchronize(path);
    }

    pub(crate) fn step_focus(&mut self, reverse: bool) {
        let keys: Vec<_> = self
            .components()
            .iter()
            .map(|node| node.id.key)
            .filter(|&key| self.in_focus_order(key))
            .collect();
        let current = keys.iter().position(|key| Some(*key) == self.focus);
        let index = match current {
            Some(index) if reverse => index.checked_sub(1).unwrap_or(keys.len() - 1),
            Some(index) => (index + 1) % keys.len(),
            None if reverse => keys.len().saturating_sub(1),
            None => 0,
        };
        self.set_focus(keys.get(index).copied());
    }
}

pub(crate) enum QueuedInput {
    Legacy(Input),
    Interaction(InteractionInput),
    OutsidePointer(InteractionInput),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, ScrollbarAxis, ScrollbarVisibility, Scrollbars, Size, Theme};

    #[test]
    fn outside_drag_reaches_the_scrollbar_and_outside_release_ends_capture() {
        let mut session = Session::headless(Size::new(8, 5), Theme::default()).unwrap();
        session
            .submit(Node::scroll_with_scrollbars(
                1,
                Size::new(8, 15),
                0,
                0,
                Node::label(2, "Content"),
                Scrollbars {
                    vertical: ScrollbarAxis {
                        visibility: ScrollbarVisibility::Always,
                        thickness: 1,
                    },
                    ..Scrollbars::default()
                },
            ))
            .unwrap();
        let pointer = |row, pointer| InteractionInput::Pointer {
            column: 7,
            row,
            pointer,
            modifiers: Modifiers::default(),
        };
        session
            .inject_interaction(pointer(0, PointerKind::Down(PointerButton::Left)))
            .unwrap();
        session.poll_interaction(Duration::ZERO).unwrap();
        assert!(session.routing.scroll_pointer.capture().is_some());

        session.input.push_back(QueuedInput::OutsidePointer(pointer(
            12,
            PointerKind::Drag(PointerButton::Left),
        )));
        let drag = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
        assert_eq!(drag.target, Some(1));
        let state = session.scroll_state(1).unwrap();
        assert_eq!(state.y, state.max_y);

        session.input.push_back(QueuedInput::OutsidePointer(pointer(
            12,
            PointerKind::Up(PointerButton::Left),
        )));
        let release = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
        assert_eq!(release.target, Some(1));
        assert!(session.routing.scroll_pointer.capture().is_none());
    }
}
