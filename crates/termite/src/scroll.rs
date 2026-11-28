//! Retained scroll offsets and routing for mounted scroll regions.

use serde::Serialize;

use crate::{
    Error, InteractionInput, Invalidation, Key, KeyPhase, KeySymbol, Modifiers, PointerKind, Rect,
    Session, Size, ViewError, view::Kind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ScrollState {
    pub x: u16,
    pub y: u16,
    pub max_x: u16,
    pub max_y: u16,
    pub columns: u16,
    pub rows: u16,
}

impl ScrollState {
    pub(crate) fn new(bounds: Rect, size: Size, x: u16, y: u16) -> Self {
        let max_x = size.columns.saturating_sub(bounds.width);
        let max_y = size.rows.saturating_sub(bounds.height);
        Self {
            x: x.min(max_x),
            y: y.min(max_y),
            max_x,
            max_y,
            columns: bounds.width,
            rows: bounds.height,
        }
    }

    fn offset(self, dx: i32, dy: i32) -> (u16, u16) {
        (
            (i32::from(self.x) + dx).clamp(0, i32::from(self.max_x)) as u16,
            (i32::from(self.y) + dy).clamp(0, i32::from(self.max_y)) as u16,
        )
    }
}

#[derive(Clone, Copy)]
enum ScrollInput {
    Offset(i32, i32),
    Page(i32),
    AbsoluteY(bool),
}

impl ScrollInput {
    fn from_event(input: &InteractionInput) -> Option<Self> {
        Some(match input {
            InteractionInput::Pointer {
                pointer: PointerKind::Wheel { x, y },
                ..
            } => Self::Offset(i32::from(*x), i32::from(*y)),
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if *modifiers == Modifiers::default() => match key {
                KeySymbol::Left => Self::Offset(-1, 0),
                KeySymbol::Right => Self::Offset(1, 0),
                KeySymbol::Up => Self::Offset(0, -1),
                KeySymbol::Down => Self::Offset(0, 1),
                KeySymbol::PageUp => Self::Page(-1),
                KeySymbol::PageDown => Self::Page(1),
                KeySymbol::Home => Self::AbsoluteY(false),
                KeySymbol::End => Self::AbsoluteY(true),
                _ => return None,
            },
            _ => return None,
        })
    }

    fn apply(self, state: ScrollState) -> (u16, u16) {
        match self {
            Self::Offset(dx, dy) => state.offset(dx, dy),
            Self::Page(direction) => state.offset(0, direction * i32::from(state.rows)),
            Self::AbsoluteY(end) => (state.x, if end { state.max_y } else { 0 }),
        }
    }
}

impl Session {
    /// Read the effective offsets and limits of a mounted scroll region.
    pub fn scroll_state(&mut self, key: Key) -> Result<ScrollState, Error> {
        self.ensure_open()?;
        self.refresh_frame()?
            .scroll_state(key)
            .ok_or(Error::InvalidView(ViewError::UnsupportedProperty(key)))
    }

    /// Move to an absolute position, clamped to the current content extent.
    pub fn scroll_to(&mut self, key: Key, x: u16, y: u16) -> Result<(), Error> {
        let state = self.scroll_state(key)?;
        if self.store_scroll_offset(key, x.min(state.max_x), y.min(state.max_y)) {
            self.invalidate(Invalidation::Layout);
        }
        Ok(())
    }

    /// Adjust enclosing scroll regions from inner to outer to reveal a mounted component.
    pub fn reveal_component(&mut self, key: Key) -> Result<bool, Error> {
        self.ensure_open()?;
        if self.component(key).is_none() {
            return Err(Error::InvalidView(ViewError::UnknownComponent(key)));
        }
        self.refresh_frame()?;
        self.reveal_arranged_component(key)
    }

    pub(crate) fn route_scroll(
        &mut self,
        target: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let Some(input) = ScrollInput::from_event(input) else {
            return Ok(false);
        };
        let regions = self.scroll_ancestors(target, true);
        if regions.is_empty() {
            return Ok(false);
        }
        let frame = self.refresh_frame()?;
        let change = regions.into_iter().find_map(|key| {
            let state = frame.scroll_state(key)?;
            let (x, y) = input.apply(state);
            ((x, y) != (state.x, state.y)).then_some((key, x, y))
        });
        let Some((key, x, y)) = change else {
            return Ok(false);
        };
        self.store_scroll_offset(key, x, y);
        self.invalidate(Invalidation::Layout);
        Ok(true)
    }

    pub(crate) fn reveal_arranged_component(&mut self, key: Key) -> Result<bool, Error> {
        let mut changed = false;
        for owner in self.scroll_ancestors(key, false) {
            let Some(frame) = &self.frame else { break };
            let Some(target) = frame.arranged_bounds(key) else {
                break;
            };
            let Some(viewport) = frame.arranged_bounds(owner) else {
                continue;
            };
            let Some(state) = frame.scroll_state(owner) else {
                continue;
            };
            let dx = reveal_delta(viewport.x, viewport.right(), target.x, target.right());
            let dy = reveal_delta(viewport.y, viewport.bottom(), target.y, target.bottom());
            let (x, y) = state.offset(dx, dy);
            if self.store_scroll_offset(owner, x, y) {
                changed = true;
                self.invalidate(Invalidation::Layout);
                self.paint_frame_cache()?;
            }
        }
        Ok(changed)
    }

    pub(crate) fn clamp_scroll_offsets(&mut self) {
        let (Some(root), Some(frame)) = (&mut self.root, &self.frame) else {
            return;
        };
        for &(key, state) in frame.scroll_regions() {
            store_offset(root, key, state.x, state.y);
        }
    }

    fn scroll_ancestors(&self, key: Key, include_self: bool) -> Vec<Key> {
        self.components
            .ancestors_including(Some(key))
            .skip(usize::from(!include_self))
            .filter(|node| node.kind == crate::ComponentKind::Scroll)
            .map(|node| node.id.key)
            .collect()
    }

    fn store_scroll_offset(&mut self, key: Key, x: u16, y: u16) -> bool {
        self.root
            .as_mut()
            .is_some_and(|root| store_offset(root, key, x, y))
    }
}

fn store_offset(root: &mut crate::Node, key: Key, x: u16, y: u16) -> bool {
    let Some(node) = root.find_mut(key) else {
        return false;
    };
    let Kind::Scroll {
        x: old_x, y: old_y, ..
    } = &mut node.kind
    else {
        return false;
    };
    if (*old_x, *old_y) == (x, y) {
        return false;
    }
    (*old_x, *old_y) = (x, y);
    true
}

fn reveal_delta(start: i32, end: i32, low: i32, high: i32) -> i32 {
    if low < start || high - low > end - start {
        low - start
    } else {
        (high - end).max(0)
    }
}
