//! Composition and input routing for floating select menus.

use crate::{
    Error, Frame, InteractionInput, Invalidation, Key, PointerButton, PointerKind, Rect, Session,
    Widget, render::SelectMenu,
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

    /// Compose the focused floating select over a drawn screen. Called before
    /// explicit overlays so popovers, tooltips and notifications stay on top.
    pub(crate) fn compose_select_menu(
        &self,
        frame: &mut Frame,
        focus: Option<Key>,
        viewport: Rect,
    ) {
        let Some((key, choice)) = self.floating_select(focus) else {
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
            &lines,
            self.theme.button,
            bordered,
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

    /// The viewport available to transient surfaces on the active screen.
    pub(crate) fn transient_viewport(&self) -> Rect {
        self.navigation.active_bounds(self.size)
    }

    /// Close a floating menu whose anchor is no longer visible.
    pub(crate) fn reconcile_select_menu(&mut self) {
        let Some((key, _)) = self.floating_select(self.focus) else {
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

    /// Route input to an open floating select. Returns `None` for input that
    /// follows the ordinary widget path.
    pub(crate) fn route_select_menu(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<Option<bool>, Error> {
        if self.floating_select(Some(key)).is_none() {
            return Ok(None);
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
