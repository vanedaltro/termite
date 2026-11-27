use serde::{Deserialize, Serialize};

use crate::{
    ComponentId, Error, Frame, Invalidation, Key, Rect, Session, Style, stylesheet::Styles,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayKind {
    Popover,
    Tooltip,
    Notification,
}

/// A transient surface in the active screen. Popovers can target an owner.
/// Tooltips and notifications are input-transparent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlay {
    pub id: u64,
    pub kind: OverlayKind,
    pub bounds: Rect,
    pub text: String,
    pub style: Style,
    pub owner: Option<Key>,
}

struct VisibleOverlay {
    overlay: Overlay,
    owner: Option<ComponentId>,
}

#[derive(Default)]
pub(crate) struct Overlays(Vec<VisibleOverlay>);

impl Overlays {
    pub(crate) fn unmount(&mut self, id: ComponentId) {
        self.0.retain(|entry| entry.owner != Some(id));
    }

    pub(crate) fn pointer_target(&self, column: u16, row: u16) -> Option<Key> {
        self.0.iter().rev().find_map(|entry| {
            if entry.overlay.kind == OverlayKind::Popover
                && entry.overlay.bounds.contains(column.into(), row.into())
            {
                entry.owner.map(|owner| owner.key)
            } else {
                None
            }
        })
    }

    pub(crate) fn paint(&self, target: &mut Frame, clip: Option<Rect>, styles: &Styles) {
        for entry in &self.0 {
            let overlay = &entry.overlay;
            target.paint_overlay(
                overlay.bounds,
                clip,
                &overlay.text,
                styles.quantize(overlay.style),
            );
        }
    }
}

impl Session {
    /// Show or replace a transient surface on the current screen.
    pub fn show_overlay(&mut self, overlay: Overlay) -> Result<(), Error> {
        self.ensure_open()?;
        if overlay.bounds.empty() {
            return Err(Error::InvalidScreen);
        }
        let owner = overlay.owner.map(|key| self.task_owner(key)).transpose()?;
        self.overlays
            .0
            .retain(|entry| entry.overlay.id != overlay.id);
        self.overlays.0.push(VisibleOverlay { overlay, owner });
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    pub fn dismiss_overlay(&mut self, id: u64) -> Result<bool, Error> {
        self.ensure_open()?;
        let previous = self.overlays.0.len();
        self.overlays.0.retain(|entry| entry.overlay.id != id);
        let removed = previous != self.overlays.0.len();
        if removed {
            self.invalidate(Invalidation::Paint);
        }
        Ok(removed)
    }

    pub fn overlays(&self) -> Result<impl Iterator<Item = &Overlay>, Error> {
        self.ensure_open()?;
        Ok(self.overlays.0.iter().map(|entry| &entry.overlay))
    }
}
