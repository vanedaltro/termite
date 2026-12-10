//! Composition and input routing for floating select menus and the
//! suggestion menus of text fields. Both share one composed surface record,
//! hit testing, paint and pointer routing.

use crate::{
    Color, EditEvent, Error, InteractionInput, Invalidation, Key, KeyPhase, KeySymbol, Modifiers,
    PointerButton, PointerKind, Rect, RenderedFrame, Session, TextStyle, Widget,
    field_suggestion_menu::MenuState, parts::PartStyle, render::SelectMenu,
};

/// Default paint of the highlighted suggestion menu row, matching the
/// highlighted option of a floating select.
const MENU_HIGHLIGHT: TextStyle = TextStyle {
    foreground: Some(Color::Cyan),
    background: None,
    bold: Some(true),
};

impl Session {
    /// The open floating select owned by the focused component, if any.
    fn floating_select(&self, focus: Option<Key>) -> Option<(Key, &crate::Choice)> {
        let key = focus?;
        match self.widget(key)? {
            Widget::Choice(choice) if choice.floating_open() => Some((key, choice)),
            _ => None,
        }
    }

    /// The open suggestion menu of the focused field with its candidates.
    /// The menu is open only while at least one candidate matches.
    fn field_menu(&self, focus: Option<Key>) -> Option<(Key, MenuState, Vec<String>)> {
        let key = focus?;
        let Widget::Editor(widget) = self.widget(key)? else {
            return None;
        };
        let state = *widget.editor.suggestion_menu_state()?;
        if !state.open {
            return None;
        }
        let candidates = widget.editor.suggestion_menu_candidates();
        (!candidates.is_empty()).then_some((key, state, candidates))
    }

    /// Compose the focused floating select over a drawn screen. Called before
    /// explicit overlays so popovers, tooltips and notifications stay on top.
    pub(crate) fn compose_select_menu(
        &self,
        frame: &mut RenderedFrame,
        focus: Option<Key>,
        viewport: Rect,
    ) {
        let Some((key, choice)) = self.floating_select(focus) else {
            self.compose_field_menu(frame, focus, viewport);
            return;
        };
        let viewport =
            viewport.intersection(Rect::new(0, 0, frame.size().columns, frame.size().rows));
        let Some(anchor) = frame.widget_geometry(key) else {
            return;
        };
        if anchor.clip.empty() || viewport.empty() {
            return;
        }
        let height = choice.menu_surface_rows().min(viewport.height);
        let width = anchor.bounds.width;
        if height == 0 || width == 0 {
            return;
        }
        // Prefer the row below the anchor, then shift up to stay within the viewport.
        let y = anchor
            .bounds
            .bottom()
            .min(viewport.bottom() - i32::from(height))
            .max(viewport.y);
        let surface = Rect::new(anchor.bounds.x, y, width, height);
        let clip = surface.intersection(viewport);
        if clip.empty() {
            return;
        }
        let bordered = choice.bordered() && height >= 3 && width >= 2;
        let items = if bordered {
            Rect::new(surface.x + 1, surface.y + 1, width - 2, height - 2)
        } else {
            surface
        };
        let lines = choice.menu_lines(true, items.height);
        frame.paint_select_menu(
            SelectMenu {
                key,
                surface,
                clip,
                items,
            },
            lines,
            self.theme.button,
            bordered,
        );
    }

    /// Compose the focused field's suggestion menu below the field, or above it
    /// when the rows below would leave the viewport.
    fn compose_field_menu(&self, frame: &mut RenderedFrame, focus: Option<Key>, viewport: Rect) {
        let Some((key, state, candidates)) = self.field_menu(focus) else {
            return;
        };
        let viewport =
            viewport.intersection(Rect::new(0, 0, frame.size().columns, frame.size().rows));
        let Some(anchor) = frame.widget_geometry(key) else {
            return;
        };
        if anchor.clip.empty() || viewport.empty() {
            return;
        }
        let count = candidates.len();
        let wanted = u16::try_from(count)
            .unwrap_or(u16::MAX)
            .min(state.config.rows.get());
        let height = wanted.min(viewport.height);
        let width = anchor.bounds.width;
        if height == 0 || width == 0 {
            return;
        }
        let below = anchor.bounds.bottom();
        let above = anchor.bounds.y - i32::from(height);
        let y = if below + i32::from(height) <= viewport.bottom() {
            below
        } else if above >= viewport.y {
            above
        } else {
            below
                .min(viewport.bottom() - i32::from(height))
                .max(viewport.y)
        };
        let surface = Rect::new(anchor.bounds.x, y, width, height);
        let clip = surface.intersection(viewport);
        if clip.empty() {
            return;
        }
        let parts = frame.field_menu_parts.filter(|parts| parts.key == key);
        let row = PartStyle::layer(parts.and_then(|parts| parts.rows), PartStyle::default());
        let highlighted = PartStyle::layer(
            parts.and_then(|parts| parts.highlight),
            PartStyle::from(MENU_HIGHLIGHT).over(row),
        );
        let rows = usize::from(height);
        let highlight = state.highlight.min(count - 1);
        let scroll = state.scroll.min(count.saturating_sub(rows));
        let columns = usize::from(width);
        // One cell of padding on each side when the field is wide enough.
        let inset = usize::from(columns > 2);
        let lines = candidates
            .iter()
            .enumerate()
            .skip(scroll)
            .take(rows)
            .map(|(index, candidate)| {
                let text = crate::choice::fit_columns(candidate, columns - 2 * inset);
                let used = usize::from(crate::render::text_columns(&text));
                let line = format!(
                    "{}{text}{}",
                    " ".repeat(inset),
                    " ".repeat(columns.saturating_sub(used + inset))
                );
                let style = if index == highlight { highlighted } else { row };
                vec![style.span(line)]
            })
            .collect();
        frame.paint_select_menu(
            SelectMenu {
                key,
                surface,
                clip,
                items: surface,
            },
            lines,
            self.theme.button,
            false,
        );
    }

    /// The visible bounds of an open floating select menu in the composed frame.
    pub fn select_menu_bounds(&mut self, key: Key) -> Result<Option<Rect>, Error> {
        self.ensure_open()?;
        Ok(self
            .refresh_frame()?
            .select_menu()
            .filter(|menu| menu.key == key)
            .map(|menu| menu.clip))
    }

    /// The suggestion menu of a mounted field, or `None` when the field has no
    /// menu configured. The menu is open only while it is painted.
    pub fn field_suggestion_menu(
        &mut self,
        key: Key,
    ) -> Result<Option<crate::FieldSuggestionMenuState>, Error> {
        self.ensure_open()?;
        let rows = self
            .refresh_frame()?
            .select_menu()
            .filter(|menu| menu.key == key)
            .map(|menu| usize::from(menu.items.height));
        let Some(Widget::Editor(widget)) = self.widget(key) else {
            return Err(Error::InvalidView(crate::ViewError::UnsupportedProperty(
                key,
            )));
        };
        if widget.editor.suggestion_menu().is_none() {
            return Ok(None);
        }
        let candidates = widget.editor.suggestion_menu_candidates();
        let count = candidates.len();
        let (highlighted, scroll) = match (widget.editor.suggestion_menu_state(), rows) {
            (Some(menu), Some(rows)) => (
                Some(menu.highlight.min(count.saturating_sub(1))),
                menu.scroll.min(count.saturating_sub(rows)),
            ),
            _ => (None, 0),
        };
        Ok(Some(crate::FieldSuggestionMenuState {
            open: rows.is_some(),
            highlighted,
            scroll,
            candidates,
        }))
    }

    /// The viewport available to transient surfaces on the active screen.
    pub(crate) fn transient_viewport(&self) -> Rect {
        self.navigation.active_bounds(self.size)
    }

    /// Close a floating menu whose anchor is no longer visible.
    pub(crate) fn reconcile_select_menu(&mut self) {
        let Some((key, _)) = self.floating_select(self.focus) else {
            self.reconcile_field_menu();
            return;
        };
        if self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.select_menu().is_none_or(|menu| menu.key != key))
        {
            self.dismiss_select(key);
        }
    }

    /// Close a field menu whose anchor is no longer visible. A menu without
    /// candidates stays open so a late provider result can show it.
    fn reconcile_field_menu(&mut self) {
        let Some((key, ..)) = self.field_menu(self.focus) else {
            return;
        };
        if self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.select_menu().is_none_or(|menu| menu.key != key))
        {
            self.dismiss_select(key);
        }
    }

    /// Route menu keys of the focused field before application shortcuts, as
    /// a focused dropdown owns its navigation keys. Down opens a closed menu
    /// that has candidates; Up and Down move the highlight, Enter and Tab
    /// accept it and Escape closes the menu. Returns whether the key was used.
    pub(crate) fn route_field_menu_key(&mut self, input: &InteractionInput) -> Result<bool, Error> {
        let InteractionInput::Key {
            key: symbol,
            phase: KeyPhase::Press | KeyPhase::Repeat,
            modifiers,
        } = input
        else {
            return Ok(false);
        };
        if *modifiers != Modifiers::default()
            || !matches!(
                symbol,
                KeySymbol::Up
                    | KeySymbol::Down
                    | KeySymbol::Enter
                    | KeySymbol::Tab
                    | KeySymbol::Escape
            )
        {
            return Ok(false);
        }
        let Some(key) = self.focus else {
            return Ok(false);
        };
        let Some(Widget::Editor(widget)) = self.widget(key) else {
            return Ok(false);
        };
        let Some(state) = widget.editor.suggestion_menu_state().copied() else {
            return Ok(false);
        };
        let candidates = widget.editor.suggestion_menu_candidates();
        if candidates.is_empty() {
            return Ok(false);
        }
        if !state.open {
            if *symbol != KeySymbol::Down {
                return Ok(false);
            }
            self.with_field_menu(key, |state| state.reset(true));
            self.invalidate(Invalidation::Paint);
            return Ok(true);
        }
        let rows = self
            .refresh_frame()?
            .select_menu()
            .filter(|menu| menu.key == key)
            .map_or(usize::from(state.config.rows.get()), |menu| {
                usize::from(menu.items.height)
            });
        let count = candidates.len();
        match symbol {
            KeySymbol::Up | KeySymbol::Down => {
                let down = *symbol == KeySymbol::Down;
                self.with_field_menu(key, |state| {
                    state.step(down, count, rows);
                });
                self.invalidate(Invalidation::Paint);
            }
            KeySymbol::Escape => self.dismiss_select(key),
            _ => {
                let index = state.highlight.min(count - 1);
                self.accept_field_menu_candidate(key, &candidates[index])?;
            }
        }
        Ok(true)
    }

    fn with_field_menu(&mut self, key: Key, update: impl FnOnce(&mut MenuState)) {
        if let Some(Widget::Editor(widget)) = self.widget_mut(key)
            && let Some(state) = widget.editor.suggestion_menu_state_mut()
        {
            update(state);
        }
    }

    /// Close the focused field's menu when a pointer button goes down
    /// anywhere but on the field or its menu.
    pub(crate) fn close_field_menu_outside(
        &mut self,
        target: Option<Key>,
        input: &InteractionInput,
    ) {
        if !matches!(
            input,
            InteractionInput::Pointer {
                pointer: PointerKind::Down(_),
                ..
            }
        ) {
            return;
        }
        if let Some((key, ..)) = self.field_menu(self.focus)
            && target != Some(key)
        {
            self.dismiss_select(key);
        }
    }

    /// Route pointer input over an open field menu. A primary press on a row
    /// accepts it and the wheel scrolls the rows. Input elsewhere follows the
    /// ordinary editor path.
    fn route_field_menu_pointer(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<Option<bool>, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            ..
        } = *input
        else {
            return Ok(None);
        };
        let Some((_, state, candidates)) = self.field_menu(Some(key)) else {
            return Ok(None);
        };
        let Some(menu) = self
            .refresh_frame()?
            .select_menu()
            .filter(|menu| menu.key == key)
        else {
            return Ok(None);
        };
        let (x, y) = (i32::from(column), i32::from(row));
        if !menu.clip.contains(x, y) {
            return Ok(None);
        }
        let rows = usize::from(menu.items.height);
        let count = candidates.len();
        match pointer {
            PointerKind::Down(PointerButton::Left) => {
                let offset = usize::try_from(y - menu.items.y).unwrap_or(0);
                let index = state.scroll.min(count.saturating_sub(rows)) + offset;
                if let Some(candidate) = candidates.get(index) {
                    let event = self.accept_field_menu_candidate(key, candidate)?;
                    if event == EditEvent::Restricted {
                        self.with_field_menu(key, |state| state.highlight = index);
                    }
                }
                Ok(Some(true))
            }
            PointerKind::Wheel { y: distance, .. } => {
                let mut moved = false;
                self.with_field_menu(key, |state| {
                    moved = state.scroll_by(i16::from(distance), count, rows);
                });
                if moved {
                    self.invalidate(Invalidation::Paint);
                }
                Ok(Some(true))
            }
            PointerKind::Down(_) => Ok(Some(true)),
            _ => Ok(Some(false)),
        }
    }

    /// Route input to an open floating select. Returns `None` for input that
    /// follows the ordinary widget path.
    pub(crate) fn route_select_menu(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<Option<bool>, Error> {
        if self.floating_select(Some(key)).is_none() {
            return self.route_field_menu_pointer(key, input);
        }
        let frame = self.refresh_frame()?;
        let menu = frame.select_menu().filter(|menu| menu.key == key);
        let anchor = frame.widget_geometry(key);
        let now = self.scheduler.now();
        let rows = menu.map_or(1, |menu| menu.items.height.max(1));
        let Some(Widget::Choice(choice)) = self.widget_mut(key) else {
            return Ok(None);
        };
        let outcome = match *input {
            InteractionInput::Pointer {
                column,
                row,
                pointer,
                ..
            } => {
                let (x, y) = (i32::from(column), i32::from(row));
                if let Some(menu) = menu.filter(|menu| menu.clip.contains(x, y)) {
                    match pointer {
                        PointerKind::Down(PointerButton::Left) => {
                            // Borders and padding never commit a value.
                            if !menu.items.intersection(menu.clip).contains(x, y) {
                                return Ok(Some(true));
                            }
                            let hit = u16::try_from(y - menu.items.y).ok();
                            choice.input(input, hit, rows, now)
                        }
                        PointerKind::Wheel { y: distance, .. } => {
                            let movement = choice.wheel(distance, rows);
                            match movement {
                                Some(movement) if movement.before != movement.after => {
                                    Some(movement.outcome())
                                }
                                _ => return Ok(Some(true)),
                            }
                        }
                        _ => return Ok(Some(false)),
                    }
                } else if pointer == PointerKind::Down(PointerButton::Left)
                    && anchor.is_some_and(|anchor| anchor.clip.contains(x, y))
                {
                    choice.close_from_anchor()
                } else {
                    return Ok(None);
                }
            }
            InteractionInput::Key { .. } => {
                let outcome = choice.input(input, None, rows, now);
                if outcome.is_none() && !choice.consumes_key(input) {
                    return Ok(Some(false));
                }
                outcome
            }
            _ => return Ok(None),
        };
        if let Some(outcome) = outcome {
            self.queue_widget(key, outcome);
        }
        self.invalidate(Invalidation::Paint);
        Ok(Some(true))
    }
}
