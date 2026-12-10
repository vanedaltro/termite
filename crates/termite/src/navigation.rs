use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::{
    ActionId, Error, Invalidation, Key, Node, Rect, RenderedFrame, Session, Size,
    component::Components, overlay::Overlays, render, routing::Routing,
};

/// A screen stack change, read with [`Session::poll_navigation`].
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum NavigationEvent {
    /// A screen stopped being active, because another screen covered it or it was closed.
    Suspended {
        /// The screen's name.
        screen: String,
    },
    /// A screen became active.
    Resumed {
        /// The screen's name.
        screen: String,
    },
    /// A modal closed with a result.
    ModalResult {
        /// The modal's name.
        screen: String,
        /// The result it closed with.
        result: Option<String>,
    },
}

/// How a pushed screen is shown.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ScreenKind {
    /// A full screen that replaces the view.
    Screen,
    /// A modal drawn over the previous screen.
    Modal {
        /// Where the modal is drawn, in screen cells.
        bounds: Rect,
    },
}

/// Optional overrides for headers on one screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenTitles {
    /// The header title on this screen.
    pub title: Option<String>,
    /// The header subtitle on this screen.
    pub subtitle: Option<String>,
}

impl ScreenTitles {
    pub(crate) fn resolve<'a>(&'a self, title: &'a str, subtitle: &'a str) -> (&'a str, &'a str) {
        (
            self.title.as_deref().unwrap_or(title),
            self.subtitle.as_deref().unwrap_or(subtitle),
        )
    }
}

pub(crate) struct Navigation {
    mode: String,
    inactive_modes: HashMap<String, ScreenMode>,
    active: String,
    pub(crate) kind: ScreenKind,
    pub(crate) titles: ScreenTitles,
    /// Whether Escape restores a maximized component on the active screen.
    pub(crate) escape_restore: bool,
    pub(crate) breakpoints: crate::Breakpoints,
    stack: Vec<SuspendedScreen>,
    ready: VecDeque<NavigationEvent>,
    /// Whether a suspended view temporarily holds the active machinery, so
    /// declared tree expansions wait until that view is active.
    pub(crate) editing_inactive: bool,
    /// Counts screen pushes, pops and mode switches, so the screen-reader
    /// mode can tell when another screen became active.
    pub(crate) revision: u64,
}

const DEFAULT_MODE: &str = "default";

struct ScreenMode {
    active: SuspendedScreen,
    stack: Vec<SuspendedScreen>,
}

struct SuspendedScreen {
    name: String,
    kind: ScreenKind,
    view: ScreenView,
}

struct ScreenView {
    root: Option<Node>,
    components: Components,
    buttons: HashMap<Key, ActionId>,
    focus: Option<Key>,
    focus_reveal: bool,
    maximized: Option<crate::ComponentId>,
    deferred: crate::deferred_mount::DeferredMounts,
    help_panel: bool,
    loading: crate::loading::LoadingCovers,
    routing: Routing,
    overlays: Overlays,
    titles: ScreenTitles,
    escape_restore: bool,
    breakpoints: crate::Breakpoints,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            mode: DEFAULT_MODE.into(),
            inactive_modes: HashMap::new(),
            active: "root".into(),
            kind: ScreenKind::Screen,
            titles: ScreenTitles::default(),
            escape_restore: true,
            breakpoints: crate::Breakpoints::default(),
            stack: Vec::new(),
            ready: VecDeque::new(),
            editing_inactive: false,
            revision: 0,
        }
    }
}

impl Navigation {
    pub(crate) fn permits_pointer(&self, size: Size, column: u16, row: u16) -> bool {
        if column >= size.columns || row >= size.rows {
            return false;
        }
        match self.kind {
            ScreenKind::Screen => true,
            ScreenKind::Modal { bounds } => bounds.contains(column.into(), row.into()),
        }
    }

    /// The bounds that transient surfaces on the active screen may occupy.
    pub(crate) fn active_bounds(&self, size: Size) -> Rect {
        match self.kind {
            ScreenKind::Screen => Rect::new(0, 0, size.columns, size.rows),
            ScreenKind::Modal { bounds } => bounds,
        }
    }

    /// The name of the active screen.
    pub(crate) fn active_name(&self) -> &str {
        &self.active
    }

    pub(crate) fn is_modal(&self) -> bool {
        matches!(self.kind, ScreenKind::Modal { .. })
    }

    /// Views of suspended screens and inactive modes.
    pub(crate) fn suspended_roots(&self) -> impl Iterator<Item = &Node> {
        self.stack
            .iter()
            .chain(
                self.inactive_modes
                    .values()
                    .flat_map(|mode| std::iter::once(&mode.active).chain(&mode.stack)),
            )
            .filter_map(|screen| screen.view.root.as_ref())
    }
}

impl Session {
    /// Name of the active navigation mode. Sessions start in `default`.
    pub fn active_screen_mode(&self) -> Result<&str, Error> {
        self.ensure_open()?;
        Ok(&self.navigation.mode)
    }

    /// List registered modes by name.
    pub fn screen_modes(&self) -> Result<Vec<&str>, Error> {
        self.ensure_open()?;
        let mut modes: Vec<_> = self
            .navigation
            .inactive_modes
            .keys()
            .map(String::as_str)
            .collect();
        modes.push(&self.navigation.mode);
        modes.sort_unstable();
        Ok(modes)
    }

    /// Register an independent mode whose root screen has the same name.
    pub fn add_screen_mode(&mut self, name: impl Into<String>, root: Node) -> Result<(), Error> {
        self.add_screen_mode_with_titles(name, root, ScreenTitles::default())
    }

    /// Register an independent mode with its own header title overrides.
    pub fn add_screen_mode_with_titles(
        &mut self,
        name: impl Into<String>,
        root: Node,
        titles: ScreenTitles,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let name = name.into();
        if name.trim().is_empty()
            || name == self.navigation.mode
            || self.navigation.inactive_modes.contains_key(&name)
        {
            return Err(Error::InvalidScreen);
        }
        let (mut view, result) = self.edit_inactive_view(None, root);
        result?;
        view.titles = titles;
        self.navigation.inactive_modes.insert(
            name.clone(),
            ScreenMode {
                active: SuspendedScreen {
                    name,
                    kind: ScreenKind::Screen,
                    view,
                },
                stack: Vec::new(),
            },
        );
        Ok(())
    }

    /// Suspend the current stack and restore the requested mode and its remembered focus.
    pub fn switch_screen_mode(&mut self, name: &str) -> Result<(), Error> {
        self.ensure_open()?;
        if name == self.navigation.mode {
            return Ok(());
        }
        let next = self
            .navigation
            .inactive_modes
            .remove(name)
            .ok_or(Error::InvalidScreen)?;
        if let Some(previous) = self.focus {
            self.queue_field_validation(previous, crate::ValidationTrigger::Blur);
        }
        let mut view = self.take_screen_view();
        view.routing.release_pointer();
        self.palette.cancel();
        let previous_mode = std::mem::replace(&mut self.navigation.mode, name.into());
        let previous_screen = std::mem::replace(&mut self.navigation.active, next.active.name);
        let previous_kind = std::mem::replace(&mut self.navigation.kind, next.active.kind);
        let previous_stack = std::mem::replace(&mut self.navigation.stack, next.stack);
        self.navigation.inactive_modes.insert(
            previous_mode,
            ScreenMode {
                active: SuspendedScreen {
                    name: previous_screen.clone(),
                    kind: previous_kind,
                    view,
                },
                stack: previous_stack,
            },
        );
        self.restore_screen_view(next.active.view);
        self.navigation.ready.push_back(NavigationEvent::Suspended {
            screen: previous_screen,
        });
        self.navigation.revision += 1;
        self.navigation.ready.push_back(NavigationEvent::Resumed {
            screen: self.navigation.active.clone(),
        });
        Ok(())
    }

    /// Remove an inactive custom mode and release the owners in its saved stack.
    pub fn remove_screen_mode(&mut self, name: &str) -> Result<(), Error> {
        self.ensure_open()?;
        if name == DEFAULT_MODE {
            return Err(Error::InvalidScreen);
        }
        let mode = self
            .navigation
            .inactive_modes
            .remove(name)
            .ok_or(Error::InvalidScreen)?;
        for screen in mode.stack.iter().chain(std::iter::once(&mode.active)) {
            for component in screen.view.components.list() {
                if self.notifications.unmount(component.id) {
                    self.dirty = self.dirty.max(crate::Invalidation::Paint);
                }
                self.component_notifications.unmount(component.id);
                self.scheduler.unmount(component.id);
                self.scroll_motion.unmount(component.id);
                self.output.unmount(component.id);
                self.messages.unmount(component.id);
                self.reactive.unmount(component.id);
                self.shortcuts.unmount(component.id);
            }
        }
        Ok(())
    }

    /// Name the active screen. Fails with [`Error::InvalidScreen`] for an empty name or one already on the stack.
    pub fn name_screen(&mut self, name: impl Into<String>) -> Result<(), Error> {
        self.ensure_open()?;
        let name = name.into();
        if name.trim().is_empty()
            || self
                .navigation
                .stack
                .iter()
                .any(|screen| screen.name == name)
        {
            return Err(Error::InvalidScreen);
        }
        self.navigation.active = name;
        Ok(())
    }

    /// The active screen's name.
    pub fn active_screen(&self) -> Result<&str, Error> {
        self.ensure_open()?;
        Ok(&self.navigation.active)
    }

    /// Every screen name, bottom of the stack first and the active screen last.
    pub fn screen_stack(&self) -> Result<Vec<&str>, Error> {
        self.ensure_open()?;
        Ok(self
            .navigation
            .stack
            .iter()
            .map(|screen| screen.name.as_str())
            .chain(std::iter::once(self.navigation.active.as_str()))
            .collect())
    }

    /// Push `view` as a new active screen named `name`.
    pub fn push_screen(
        &mut self,
        name: impl Into<String>,
        kind: ScreenKind,
        view: Node,
    ) -> Result<(), Error> {
        self.push_screen_with_titles(name, kind, view, ScreenTitles::default())
    }

    /// Push a screen with its own header title overrides.
    pub fn push_screen_with_titles(
        &mut self,
        name: impl Into<String>,
        kind: ScreenKind,
        view: Node,
        titles: ScreenTitles,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let name = name.into();
        if name.trim().is_empty()
            || self.screen_stack()?.contains(&name.as_str())
            || matches!(kind, ScreenKind::Modal { bounds } if bounds.empty())
        {
            return Err(Error::InvalidScreen);
        }

        let blur = self
            .focus
            .and_then(|key| self.field_validation_event(key, crate::ValidationTrigger::Blur));
        let mut previous = self.take_screen_view();
        if let Err(error) = self.submit(view) {
            self.restore_screen_view(previous);
            return Err(error);
        }
        self.navigation.titles = titles;
        if let Some(event) = &blur {
            self.note_field_validation(event);
        }
        self.widget_events.extend(blur);
        previous.routing.release_pointer();
        self.palette.cancel();
        let suspended = std::mem::replace(&mut self.navigation.active, name);
        self.navigation.stack.push(SuspendedScreen {
            name: suspended.clone(),
            kind: std::mem::replace(&mut self.navigation.kind, kind),
            view: previous,
        });
        self.navigation
            .ready
            .push_back(NavigationEvent::Suspended { screen: suspended });
        self.navigation.revision += 1;
        self.navigation.ready.push_back(NavigationEvent::Resumed {
            screen: self.navigation.active.clone(),
        });
        Ok(())
    }

    /// Replace a named screen's view, including when it is suspended.
    pub fn replace_screen(&mut self, name: &str, view: Node) -> Result<(), Error> {
        self.ensure_open()?;
        if self.navigation.active == name {
            return self.submit(view);
        }
        let Some(index) = self
            .navigation
            .stack
            .iter()
            .position(|screen| screen.name == name)
        else {
            return Err(Error::InvalidScreen);
        };
        let mut previous = self.navigation.stack.remove(index);
        let (view, result) = self.edit_inactive_view(Some(previous.view), view);
        previous.view = view;
        self.navigation.stack.insert(index, previous);
        result
    }

    fn edit_inactive_view(
        &mut self,
        previous: Option<ScreenView>,
        root: Node,
    ) -> (ScreenView, Result<(), Error>) {
        // Updating a suspended view temporarily borrows the active tree machinery.
        let active_notifications = std::mem::take(&mut self.focus_notifications);
        let active_widget_events = std::mem::take(&mut self.widget_events);
        let active = self.take_screen_view();
        self.navigation.editing_inactive = true;
        if let Some(view) = previous {
            self.restore_screen_view(view);
        }
        let result = self.submit(root);
        let updated = self.take_screen_view();
        self.navigation.editing_inactive = false;
        self.restore_screen_view(active);
        self.focus_notifications = active_notifications;
        self.widget_events = active_widget_events;
        (updated, result)
    }

    /// Close the active screen. Only a modal accepts a result.
    pub fn pop_screen(&mut self, result: Option<String>) -> Result<(), Error> {
        self.ensure_open()?;
        let modal = self.navigation.is_modal();
        if result.is_some() && !modal {
            return Err(Error::InvalidScreen);
        }
        let previous = self.navigation.stack.pop().ok_or(Error::InvalidScreen)?;
        if let Some(key) = self.focus {
            self.queue_field_validation(key, crate::ValidationTrigger::Blur);
        }
        self.palette.cancel();
        for component in self.components.list() {
            self.notifications.unmount(component.id);
            self.component_notifications.unmount(component.id);
            self.scheduler.unmount(component.id);
            self.scroll_motion.unmount(component.id);
            self.output.unmount(component.id);
            self.messages.unmount(component.id);
            self.reactive.unmount(component.id);
            self.shortcuts.unmount(component.id);
        }

        let closed = std::mem::replace(&mut self.navigation.active, previous.name);
        self.navigation.kind = previous.kind;
        self.restore_screen_view(previous.view);
        self.navigation.ready.push_back(NavigationEvent::Suspended {
            screen: closed.clone(),
        });
        if modal {
            self.navigation
                .ready
                .push_back(NavigationEvent::ModalResult {
                    screen: closed,
                    result,
                });
        }
        self.navigation.revision += 1;
        self.navigation.ready.push_back(NavigationEvent::Resumed {
            screen: self.navigation.active.clone(),
        });
        Ok(())
    }

    /// Read the next screen stack change, if any.
    pub fn poll_navigation(&mut self) -> Result<Option<NavigationEvent>, Error> {
        self.ensure_open()?;
        Ok(self.navigation.ready.pop_front())
    }

    fn take_screen_view(&mut self) -> ScreenView {
        // A suspended screen keeps its committed choice but not an open menu.
        if let Some(key) = self.focus {
            self.dismiss_select(key);
            self.cancel_preedit(key);
        }
        self.stream_cache.get_mut().clear();
        self.tooltip_screen_changed();
        let same_generation = Components::starting_at(self.components.generation());
        self.invalidate(Invalidation::Layout);
        ScreenView {
            root: self.root.take(),
            components: std::mem::replace(&mut self.components, same_generation),
            buttons: std::mem::take(&mut self.buttons),
            focus: self.focus.take(),
            focus_reveal: std::mem::take(&mut self.focus_reveal),
            maximized: self.maximized.take(),
            deferred: std::mem::take(&mut self.deferred),
            help_panel: std::mem::take(&mut self.help_panel),
            loading: std::mem::take(&mut self.loading),
            routing: std::mem::take(&mut self.routing),
            overlays: std::mem::take(&mut self.overlays),
            titles: std::mem::take(&mut self.navigation.titles),
            escape_restore: std::mem::replace(&mut self.navigation.escape_restore, true),
            breakpoints: std::mem::take(&mut self.navigation.breakpoints),
        }
    }

    fn restore_screen_view(&mut self, mut view: ScreenView) {
        self.stream_cache.get_mut().clear();
        self.tooltip_screen_changed();
        view.components
            .raise_generation(self.components.generation());
        self.root = view.root;
        self.components = view.components;
        self.buttons = view.buttons;
        self.focus = view.focus;
        self.focus_reveal = view.focus_reveal;
        self.maximized = view.maximized;
        self.deferred = view.deferred;
        self.help_panel = view.help_panel;
        self.loading = view.loading;
        self.routing = view.routing;
        self.overlays = view.overlays;
        self.navigation.titles = view.titles;
        self.navigation.escape_restore = view.escape_restore;
        self.navigation.breakpoints = view.breakpoints;
        self.reconcile_focus();
        self.open_initial_trees();
        self.invalidate(Invalidation::Layout);
    }

    pub(crate) fn draw_modal_stack(
        &self,
        details: render::Details<'_>,
    ) -> Result<RenderedFrame, Error> {
        let mut backdrop = None;
        let views = self
            .navigation
            .stack
            .iter()
            .map(|screen| {
                (
                    screen.kind,
                    screen.view.root.as_ref(),
                    screen.view.focus,
                    &screen.view.overlays,
                    Some(&screen.view),
                )
            })
            .chain(std::iter::once((
                self.navigation.kind,
                self.root.as_ref(),
                self.focused_key(),
                &self.overlays,
                None,
            )));
        for (kind, root, focus, overlays, suspended) in views {
            let hints;
            let binding_table;
            let details = if let Some(view) = suspended {
                let components = &view.components;
                let (title, subtitle) = view.titles.resolve(&self.title, &self.subtitle);
                hints = self.shortcuts.chrome_hints(components, focus);
                binding_table = self.shortcuts.table_for(components, focus);
                render::Details {
                    title,
                    subtitle,
                    hints: &hints,
                    binding_table: &binding_table,
                    contextual_help: crate::contextual_help(root, components, focus),
                    selectors: crate::stylesheet::SelectorContext {
                        focus,
                        hovered: None,
                        components,
                        routing: &view.routing,
                        siblings: None,
                        maximized_view: view.maximized.is_some(),
                        screen: crate::breakpoints::resolve(
                            &self.breakpoints,
                            &view.breakpoints,
                            root.map(|root| root.key),
                            self.size,
                        ),
                        // Samples belong to the active root; keys repeat
                        // across screens.
                        motion: false,
                        ..details.selectors
                    },
                    scroll_pointer: Default::default(),
                    hover_cell: None,
                    stream_cache: None,
                    maximized: view.maximized.map(|id| id.key),
                    loading: Some(&view.loading),
                    ..details
                }
            } else {
                details
            };
            let mut frame = match kind {
                ScreenKind::Screen => {
                    render::draw(self.size, self.theme, &self.styles, root, details)?
                }
                ScreenKind::Modal { bounds } => {
                    let mut frame = render::draw_at(
                        self.size,
                        self.theme,
                        &self.styles,
                        root,
                        bounds,
                        details,
                        backdrop.as_ref(),
                    )?;
                    if let Some(previous) = backdrop.take() {
                        // A clock beneath the modal stays visible and due for refresh.
                        frame.chrome_measurements.clock |= previous.chrome_measurements.clock;
                        frame.chrome_measurements.loading |= previous.chrome_measurements.loading;
                        frame.chrome_measurements.loading_animated |=
                            previous.chrome_measurements.loading_animated;
                        frame.cover(previous, bounds);
                    }
                    frame
                }
            };
            if suspended.is_none() {
                self.compose_select_menu(&mut frame, focus, self.transient_viewport());
            }
            match kind {
                ScreenKind::Screen => overlays.paint(&mut frame, None),
                ScreenKind::Modal { bounds } => overlays.paint(&mut frame, Some(bounds)),
            }
            // The most recent full screen replaces earlier views.
            backdrop = Some(frame);
        }
        Ok(backdrop.expect("there is always an active screen"))
    }
}
