//! Retained scroll offsets and routing for mounted scroll regions.

use serde::{Deserialize, Serialize};

use crate::{
    Color, Error, InteractionInput, Invalidation, Key, KeyPhase, KeySymbol, Modifiers,
    PointerButton, PointerKind, Rect, Session, Size, Style, ViewError, view::Kind,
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

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollbarVisibility {
    #[default]
    Hidden,
    Auto,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScrollbarAxis {
    pub visibility: ScrollbarVisibility,
    pub thickness: u16,
}

impl Default for ScrollbarAxis {
    fn default() -> Self {
        Self {
            visibility: ScrollbarVisibility::Hidden,
            thickness: 1,
        }
    }
}

/// Presentation and gutter options for a scroll region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollbars {
    pub horizontal: ScrollbarAxis,
    pub vertical: ScrollbarAxis,
    pub stable_gutter: bool,
    pub track: Style,
    pub thumb: Style,
    pub corner: Style,
    pub hover_track: Option<Style>,
    pub hover_thumb: Option<Style>,
    pub active_track: Option<Style>,
    pub active_thumb: Option<Style>,
}

impl Default for Scrollbars {
    fn default() -> Self {
        Self {
            horizontal: ScrollbarAxis::default(),
            vertical: ScrollbarAxis::default(),
            stable_gutter: false,
            track: Style {
                foreground: Color::Indexed(8),
                ..Style::default()
            },
            thumb: Style {
                foreground: Color::Cyan,
                ..Style::default()
            },
            corner: Style::default(),
            hover_track: None,
            hover_thumb: None,
            active_track: None,
            active_thumb: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScrollHit {
    owner: crate::ComponentId,
    axis: Axis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    hit: ScrollHit,
    pointer_start: i32,
    grab: i32,
    offset_start: u16,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScrollPointer {
    hover: Option<ScrollHit>,
    drag: Option<Drag>,
}

impl ScrollPointer {
    pub(crate) fn capture(self) -> Option<crate::ComponentId> {
        self.drag.map(|drag| drag.hit.owner)
    }

    pub(crate) fn unmount(&mut self, id: crate::ComponentId) {
        if self.capture() == Some(id) {
            self.drag = None;
        }
        if self.hover.is_some_and(|hover| hover.owner == id) {
            self.hover = None;
        }
    }

    pub(crate) fn retain_visible_bars(&mut self, frame: &crate::Frame) {
        let exists = |hit: ScrollHit| {
            let Some(bar) = frame
                .scroll_layout(hit.owner.key)
                .and_then(|layout| hit.axis.bar(layout))
            else {
                return false;
            };
            frame
                .geometry()
                .iter()
                .any(|node| node.key == hit.owner.key && !node.clip.intersection(bar.track).empty())
        };
        self.hover = self.hover.filter(|hit| exists(*hit));
        self.drag = self.drag.filter(|drag| exists(drag.hit));
    }

    pub(crate) fn styles(
        self,
        key: Key,
        axis: Axis,
        bars: &crate::stylesheet::ScrollbarPaint,
    ) -> (crate::stylesheet::PaintStyle, crate::stylesheet::PaintStyle) {
        let matches = |hit: ScrollHit| hit.owner.key == key && hit.axis == axis;
        let active = self.drag.is_some_and(|drag| matches(drag.hit));
        let hovered = active || self.hover.is_some_and(matches);
        let track = if hovered {
            bars.hover_track.unwrap_or(bars.track)
        } else {
            bars.track
        };
        let thumb = if hovered {
            bars.hover_thumb.unwrap_or(bars.thumb)
        } else {
            bars.thumb
        };
        if active {
            (
                bars.active_track.unwrap_or(track),
                bars.active_thumb.unwrap_or(thumb),
            )
        } else {
            (track, thumb)
        }
    }
}

impl Axis {
    fn select<T>(self, horizontal: T, vertical: T) -> T {
        match self {
            Self::Horizontal => horizontal,
            Self::Vertical => vertical,
        }
    }

    fn bar(self, layout: ScrollLayout) -> Option<ScrollbarLayout> {
        self.select(layout.horizontal, layout.vertical)
    }

    fn replace_offset(self, state: ScrollState, offset: u16) -> (u16, u16) {
        self.select((offset, state.y), (state.x, offset))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScrollbarLayout {
    pub(crate) track: Rect,
    pub(crate) thumb: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScrollLayout {
    pub(crate) viewport: Rect,
    pub(crate) state: ScrollState,
    pub(crate) horizontal: Option<ScrollbarLayout>,
    pub(crate) vertical: Option<ScrollbarLayout>,
    pub(crate) corner: Option<Rect>,
    locked: [bool; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct ScrollSettings {
    pub bars: Scrollbars,
    pub vertical_gutter: bool,
    pub locked: [bool; 2],
    pub configured: [bool; 2],
}

impl ScrollLayout {
    pub(crate) fn horizontal_only(bounds: Rect, columns: u16, offset: u16) -> Self {
        Self {
            viewport: bounds,
            state: ScrollState::new(bounds, Size::new(columns, bounds.height), offset, 0),
            horizontal: None,
            vertical: None,
            corner: None,
            locked: [false, true],
        }
    }

    pub(crate) fn new(bounds: Rect, size: Size, x: u16, y: u16, settings: ScrollSettings) -> Self {
        use ScrollbarVisibility::{Always, Auto, Hidden};
        let ScrollSettings {
            bars,
            vertical_gutter,
            locked,
            ..
        } = settings;

        if bounds.empty() {
            return Self {
                viewport: bounds,
                state: ScrollState::new(bounds, size, x, y),
                horizontal: None,
                vertical: None,
                corner: None,
                locked,
            };
        }

        // Keep a content cell available even when a viewport is narrower than its scrollbar.
        let columns = bars.vertical.thickness.min(bounds.width.saturating_sub(1));
        let rows = bars
            .horizontal
            .thickness
            .min(bounds.height.saturating_sub(1));
        let mut horizontal = rows > 0 && bars.horizontal.visibility == Always;
        let mut vertical = columns > 0 && bars.vertical.visibility == Always;
        let (viewport, gutter_x, gutter_y) = loop {
            let reserve_x = vertical || vertical_gutter && bars.vertical.visibility != Hidden;
            let reserve_y =
                horizontal || bars.stable_gutter && bars.horizontal.visibility != Hidden;
            let gutter_x = if reserve_x { columns } else { 0 };
            let gutter_y = if reserve_y { rows } else { 0 };
            let viewport = Rect {
                width: bounds.width - gutter_x,
                height: bounds.height - gutter_y,
                ..bounds
            };
            let next_horizontal = horizontal
                || rows > 0 && bars.horizontal.visibility == Auto && size.columns > viewport.width;
            let next_vertical = vertical
                || columns > 0 && bars.vertical.visibility == Auto && size.rows > viewport.height;
            if (horizontal, vertical) == (next_horizontal, next_vertical) {
                break (viewport, gutter_x, gutter_y);
            }
            (horizontal, vertical) = (next_horizontal, next_vertical);
        };
        let state = ScrollState::new(viewport, size, x, y);
        Self {
            viewport,
            state,
            horizontal: horizontal.then(|| {
                let track = Rect::new(viewport.x, viewport.bottom(), viewport.width, gutter_y);
                let (start, length) = thumb(viewport.width, state.x, state.max_x);
                ScrollbarLayout {
                    track,
                    thumb: Rect {
                        x: track.x + i32::from(start),
                        width: length,
                        ..track
                    },
                }
            }),
            vertical: vertical.then(|| {
                let track = Rect::new(viewport.right(), viewport.y, gutter_x, viewport.height);
                let (start, length) = thumb(viewport.height, state.y, state.max_y);
                ScrollbarLayout {
                    track,
                    thumb: Rect {
                        y: track.y + i32::from(start),
                        height: length,
                        ..track
                    },
                }
            }),
            corner: (horizontal && vertical)
                .then(|| Rect::new(viewport.right(), viewport.bottom(), gutter_x, gutter_y)),
            locked,
        }
    }

    fn clamped_offset(self, x: u16, y: u16, force: bool) -> (u16, u16) {
        let [lock_x, lock_y] = self.locked;
        (
            if lock_x && !force {
                self.state.x
            } else {
                x.min(self.state.max_x)
            },
            if lock_y && !force {
                self.state.y
            } else {
                y.min(self.state.max_y)
            },
        )
    }
}

fn thumb(length: u16, offset: u16, limit: u16) -> (u16, u16) {
    if limit == 0 {
        return (0, length);
    }
    let length = u64::from(length);
    let limit = u64::from(limit);
    let thumb_length = (length * length / (length + limit)).max(1);
    let start = (u64::from(offset) * (length - thumb_length) + limit / 2) / limit;
    (start as u16, thumb_length as u16)
}

impl ScrollState {
    fn new(bounds: Rect, size: Size, x: u16, y: u16) -> Self {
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

    fn unconsumed_axes(self, state: ScrollState, x: u16, y: u16) -> Option<Self> {
        match self {
            Self::Offset(mut dx, mut dy) => {
                if x != state.x {
                    dx = 0;
                }
                if y != state.y {
                    dy = 0;
                }
                (dx != 0 || dy != 0).then_some(Self::Offset(dx, dy))
            }
            _ => None,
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
        self.scroll_to_with_policy(key, x, y, false)
    }

    /// Move to a clamped position even when stylesheet overflow locks an axis.
    pub fn scroll_to_forced(&mut self, key: Key, x: u16, y: u16) -> Result<(), Error> {
        self.scroll_to_with_policy(key, x, y, true)
    }

    fn scroll_to_with_policy(
        &mut self,
        key: Key,
        x: u16,
        y: u16,
        force: bool,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let layout = self
            .refresh_frame()?
            .scroll_layout(key)
            .ok_or(Error::InvalidView(ViewError::UnsupportedProperty(key)))?;
        let (x, y) = layout.clamped_offset(x, y, force);
        if let Some(footer) = self.footer_mut(key) {
            footer.motion = None;
        }
        if self.store_scroll_offset(key, x, y) {
            self.invalidate(Invalidation::Layout);
        }
        Ok(())
    }

    /// Adjust enclosing scroll regions from inner to outer to reveal a mounted component.
    pub fn reveal_component(&mut self, key: Key) -> Result<bool, Error> {
        self.reveal_with_policy(key, false)
    }

    /// Reveal a mounted component through enclosing scroll regions, including locked axes.
    pub fn reveal_component_forced(&mut self, key: Key) -> Result<bool, Error> {
        self.reveal_with_policy(key, true)
    }

    fn reveal_with_policy(&mut self, key: Key, force: bool) -> Result<bool, Error> {
        self.ensure_open()?;
        if self.component(key).is_none() {
            return Err(Error::InvalidView(ViewError::UnknownComponent(key)));
        }
        self.refresh_frame()?;
        let changed = self.reveal_arranged_component(key, force)?;
        if changed {
            self.flush_log_writes()?;
        }
        Ok(changed)
    }

    pub(crate) fn route_scroll(
        &mut self,
        target: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let wheel = matches!(
            input,
            InteractionInput::Pointer {
                pointer: PointerKind::Wheel { .. },
                ..
            }
        );
        let Some(mut input) = ScrollInput::from_event(input) else {
            return Ok(false);
        };
        let regions = self.scroll_ancestors(target, true);
        if regions.is_empty() {
            return Ok(false);
        }
        self.refresh_frame()?;
        let footer = self
            .root
            .as_ref()
            .and_then(|root| root.find(target))
            .and_then(|node| match &node.kind {
                Kind::Footer(footer) if wheel => Some(footer),
                _ => None,
            });
        let animated = footer.is_some_and(|footer| footer.options.animated_scroll)
            && !self.timeline.reduced_motion;
        let frame = self.frame.as_ref().expect("frame refreshed");
        let mut changes = Vec::new();
        for key in regions {
            let Some(layout) = frame.scroll_layout(key) else {
                continue;
            };
            let mut state = layout.state;
            let animate = animated && key == target;
            if animate && let Some(motion) = footer.and_then(|footer| footer.motion) {
                state.x = motion.to.min(state.max_x);
            }
            let map_vertical =
                footer.is_some() && key == target && matches!(input, ScrollInput::Offset(0, _));
            let (x, y) = match input {
                ScrollInput::Offset(0, dy) if map_vertical => state.offset(dy, 0),
                _ => input.apply(state),
            };
            let (x, y) = layout.clamped_offset(x, y, false);
            if (x, y) != (state.x, state.y) {
                changes.push((key, x, y, animate.then_some(layout.state.x)));
                if map_vertical {
                    break;
                }
                let Some(remaining) = input.unconsumed_axes(state, x, y) else {
                    break;
                };
                input = remaining;
            }
        }
        let mut changed = false;
        for (key, x, y, from) in changes {
            if let Some(from) = from {
                let started = self.scheduler.now();
                let footer = self
                    .footer_mut(key)
                    .expect("animated footer remains mounted");
                footer.motion = (from != x).then_some(crate::chrome::FooterMotion {
                    from,
                    to: x,
                    started,
                });
                self.has_widget_motion |= footer.motion.is_some();
                changed = true;
            } else {
                changed |= self.store_scroll_offset(key, x, y);
            }
        }
        if changed {
            self.invalidate(Invalidation::Layout);
        }
        Ok(changed)
    }

    pub(crate) fn route_scroll_pointer(
        &mut self,
        target: Option<Key>,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            ..
        } = *input
        else {
            return Ok(false);
        };
        let (column, row) = (i32::from(column), i32::from(row));
        if let Some(drag) = self.routing.scroll_pointer.drag {
            match pointer {
                PointerKind::Move | PointerKind::Drag(PointerButton::Left) => {
                    self.drag_scrollbar(drag, column, row)?;
                    return Ok(true);
                }
                PointerKind::Up(PointerButton::Left) => {
                    self.routing.scroll_pointer.drag = None;
                    self.invalidate(Invalidation::Paint);
                }
                _ => return Ok(false),
            }
        }
        if !matches!(
            pointer,
            PointerKind::Move | PointerKind::Down(_) | PointerKind::Up(_)
        ) {
            return Ok(false);
        }
        let hit = self.scrollbar_at(target, column, row)?;
        let hovered = hit.map(|(hit, _, _)| hit);
        if self.routing.scroll_pointer.hover != hovered {
            self.routing.scroll_pointer.hover = hovered;
            self.invalidate(Invalidation::Paint);
        }
        let Some((hit, bar, state)) =
            hit.filter(|_| pointer == PointerKind::Down(PointerButton::Left))
        else {
            return Ok(false);
        };
        let axis = hit.axis;
        let position = axis.select(column, row);
        let thumb_start = axis.select(bar.thumb.x, bar.thumb.y);
        let thumb_end = axis.select(bar.thumb.right(), bar.thumb.bottom());
        let direction = page_direction(position, thumb_start, thumb_end);
        if direction == 0 {
            self.routing.scroll_pointer.drag = Some(Drag {
                hit,
                pointer_start: position,
                grab: position - thumb_start,
                offset_start: axis.select(state.x, state.y),
            });
            self.invalidate(Invalidation::Paint);
        } else {
            let delta = (
                direction * i32::from(state.columns),
                direction * i32::from(state.rows),
            );
            let (dx, dy) = axis.select((delta.0, 0), (0, delta.1));
            let (x, y) = state.offset(dx, dy);
            self.move_scrollbar(hit.owner.key, x, y);
        }
        Ok(true)
    }

    fn scrollbar_at(
        &mut self,
        target: Option<Key>,
        column: i32,
        row: i32,
    ) -> Result<Option<(ScrollHit, ScrollbarLayout, ScrollState)>, Error> {
        let Some(component) = target.and_then(|key| self.component(key)) else {
            return Ok(None);
        };
        let Some(layout) = self.refresh_frame()?.scroll_layout(component.id.key) else {
            return Ok(None);
        };
        Ok([Axis::Horizontal, Axis::Vertical]
            .into_iter()
            .find_map(|axis| {
                let bar = axis.bar(layout)?;
                bar.track.contains(column, row).then_some((
                    ScrollHit {
                        owner: component.id,
                        axis,
                    },
                    bar,
                    layout.state,
                ))
            }))
    }

    fn drag_scrollbar(&mut self, drag: Drag, column: i32, row: i32) -> Result<(), Error> {
        let key = drag.hit.owner.key;
        let axis = drag.hit.axis;
        let Some(layout) = self.refresh_frame()?.scroll_layout(key) else {
            self.clear_scroll_pointer();
            return Ok(());
        };
        let Some(bar) = axis.bar(layout) else {
            self.clear_scroll_pointer();
            return Ok(());
        };
        let limit = axis.select(layout.state.max_x, layout.state.max_y);
        let track_start = axis.select(bar.track.x, bar.track.y);
        let travel = axis.select(
            bar.track.width - bar.thumb.width,
            bar.track.height - bar.thumb.height,
        );
        let position = axis.select(column, row);
        if travel == 0 {
            return Ok(());
        }
        let offset = if position == drag.pointer_start {
            drag.offset_start.min(limit)
        } else {
            let start = (position - drag.grab - track_start).clamp(0, i32::from(travel));
            ((i64::from(start) * i64::from(limit) + i64::from(travel) / 2) / i64::from(travel))
                as u16
        };
        let (x, y) = axis.replace_offset(layout.state, offset);
        self.move_scrollbar(key, x, y);
        Ok(())
    }

    fn move_scrollbar(&mut self, key: Key, x: u16, y: u16) {
        if self.store_scroll_offset(key, x, y) {
            self.invalidate(Invalidation::Layout);
        }
    }

    pub(crate) fn clear_scroll_pointer(&mut self) {
        if std::mem::take(&mut self.routing.scroll_pointer) != ScrollPointer::default() {
            self.invalidate(Invalidation::Paint);
        }
    }

    pub(crate) fn reveal_arranged_component(
        &mut self,
        key: Key,
        force: bool,
    ) -> Result<bool, Error> {
        let mut changed = false;
        let mut inner_clips: Vec<(Key, Option<Key>)> = Vec::new();
        for owner in self.scroll_ancestors(key, false) {
            let Some(frame) = &self.frame else { break };
            let Some(target) = frame.arranged_bounds(key) else {
                break;
            };
            let Some(layout) = frame.scroll_layout(owner) else {
                continue;
            };
            let mut raised = None;
            let child = self
                .components
                .ancestors_including(Some(key))
                .take_while(|component| component.id.key != owner)
                .map(|component| component.id.key)
                .inspect(|&key| raised = raised.or_else(|| frame.raised_viewport(key)))
                .last();
            if child.is_some_and(|key| frame.is_fixed_flow_child(key)) {
                continue;
            }
            // Only the part an inner viewport can display is relevant to an outer reveal.
            let target = inner_clips
                .iter()
                .filter_map(|&(owner, child)| {
                    child
                        .and_then(|key| frame.layer_viewport(key))
                        .or_else(|| frame.scroll_layout(owner).map(|layout| layout.viewport))
                })
                .fold(target, Rect::intersection);
            if target.empty() {
                break;
            }
            let viewport = raised
                .or_else(|| child.and_then(|key| frame.layer_viewport(key)))
                .unwrap_or(layout.viewport);
            if raised.is_none() {
                inner_clips.push((owner, child));
            }
            let dx = reveal_delta(viewport.x, viewport.right(), target.x, target.right());
            let dy = reveal_delta(viewport.y, viewport.bottom(), target.y, target.bottom());
            let (x, y) = layout.state.offset(dx, dy);
            let (x, y) = layout.clamped_offset(x, y, force);
            if self.store_scroll_offset(owner, x, y) {
                changed = true;
                self.invalidate(Invalidation::Layout);
                self.paint_frame_cache()?;
            }
        }
        Ok(changed)
    }

    pub(crate) fn clamp_scroll_offsets(&mut self) {
        let now = self.scheduler.now();
        let (Some(root), Some(frame)) = (&mut self.root, &self.frame) else {
            return;
        };
        for &(key, layout) in frame.scroll_regions() {
            if let Some(node) = root.find_mut(key) {
                if let Kind::Footer(footer) = &mut node.kind {
                    footer.clamp_motion(layout.state.max_x, layout.state.x, now);
                }
                store_node_offset(node, layout.state.x, layout.state.y);
            }
        }
    }

    fn scroll_ancestors(&self, key: Key, include_self: bool) -> Vec<Key> {
        self.components
            .ancestors_including(Some(key))
            .skip(usize::from(!include_self))
            .filter(|node| {
                self.styles.uses_overflow
                    || match node.kind {
                        crate::ComponentKind::Scroll | crate::ComponentKind::Footer => true,
                        // Only the table presentation scrolls; flat panels do not.
                        crate::ComponentKind::KeyPanel | crate::ComponentKind::HelpPanel => self
                            .root
                            .as_ref()
                            .and_then(|root| root.find(node.id.key))
                            .is_some_and(|node| {
                                matches!(
                                    node.kind,
                                    Kind::Chrome(crate::Chrome::BindingTable { .. })
                                )
                            }),
                        _ => false,
                    }
            })
            .map(|node| node.id.key)
            .collect()
    }

    fn store_scroll_offset(&mut self, key: Key, x: u16, y: u16) -> bool {
        self.root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .is_some_and(|node| store_node_offset(node, x, y))
    }

    fn footer_mut(&mut self, key: Key) -> Option<&mut crate::chrome::Footer> {
        match &mut self.root.as_mut()?.find_mut(key)?.kind {
            Kind::Footer(footer) => Some(footer),
            _ => None,
        }
    }
}

fn store_node_offset(node: &mut crate::Node, x: u16, y: u16) -> bool {
    let (old_x, old_y) = match &mut node.kind {
        Kind::Scroll { x, y, .. } => (x, y),
        Kind::Row(_)
        | Kind::Column(_)
        | Kind::Footer(_)
        | Kind::Chrome(crate::Chrome::BindingTable { .. }) => {
            (&mut node.flow_scroll.0, &mut node.flow_scroll.1)
        }
        _ => return false,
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

fn page_direction(position: i32, from: i32, to: i32) -> i32 {
    if position < from {
        -1
    } else {
        i32::from(position >= to)
    }
}
