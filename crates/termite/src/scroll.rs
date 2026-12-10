//! Retained scroll offsets and routing for mounted scroll regions.

use serde::{Deserialize, Serialize};

use crate::{
    Color, Error, InteractionInput, Invalidation, Key, KeyPhase, KeySymbol, Modifiers,
    PointerButton, PointerKind, Rect, RevealAlignment, ScrollMotion, ScrollOptions, Session, Size,
    Style, ViewError, view::Kind,
};

/// A scroll container's offsets, limits and viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ScrollState {
    /// The horizontal offset in cells.
    pub x: u16,
    /// The vertical offset in rows.
    pub y: u16,
    /// The largest horizontal offset.
    pub max_x: u16,
    /// The largest vertical offset.
    pub max_y: u16,
    /// The viewport's width in cells.
    pub columns: u16,
    /// The viewport's height in rows.
    pub rows: u16,
}

/// Whether an anchored scroll region currently follows its vertical end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollAnchor {
    /// The offset rests at the end and moves to the new end when content grows.
    Following,
    /// A scroll left the end. The offset stays put until it returns there.
    Released,
}

/// When a scroll bar is drawn.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollbarVisibility {
    /// Never.
    #[default]
    Hidden,
    /// Only while the content overflows on its axis.
    Auto,
    /// Always.
    Always,
}

/// One axis of a scroll container's scroll bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScrollbarAxis {
    /// When the bar is drawn.
    pub visibility: ScrollbarVisibility,
    /// The bar's thickness in cells; 1 by default.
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
    /// The horizontal bar along the bottom edge.
    pub horizontal: ScrollbarAxis,
    /// The vertical bar along the right edge.
    pub vertical: ScrollbarAxis,
    /// Reserve the space of an `auto` bar even while the content fits.
    pub stable_gutter: bool,
    /// The track's style.
    pub track: Style,
    /// The thumb's style.
    pub thumb: Style,
    /// The style of the corner where both bars meet.
    pub corner: Style,
    /// The track's style while the pointer is over the bar.
    pub hover_track: Option<Style>,
    /// The thumb's style while the pointer is over the bar.
    pub hover_thumb: Option<Style>,
    /// The track's style while the thumb is dragged.
    pub active_track: Option<Style>,
    /// The thumb's style while it is dragged.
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

    pub(crate) fn retain_visible_bars(&mut self, frame: &crate::RenderedFrame) {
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
        self.scroll_to_with(key, Some(x), Some(y), ScrollOptions::default())
    }

    /// Move to a clamped position even when stylesheet overflow locks an axis.
    #[deprecated(
        since = "0.6.0",
        note = "use `scroll_to_with` with `ScrollOptions::default().forced()`"
    )]
    pub fn scroll_to_forced(&mut self, key: Key, x: u16, y: u16) -> Result<(), Error> {
        self.scroll_to_with(key, Some(x), Some(y), ScrollOptions::default().forced())
    }

    /// Move the requested axes to absolute offsets, immediately or over time.
    /// An omitted axis keeps its offset and any motion already in progress.
    pub fn scroll_to_with(
        &mut self,
        key: Key,
        x: Option<u16>,
        y: Option<u16>,
        options: ScrollOptions,
    ) -> Result<(), Error> {
        self.scroll_owner_with(key, options, |_| [x, y])
    }

    /// Move the requested axes relative to their current, sampled offsets.
    pub fn scroll_by(
        &mut self,
        key: Key,
        x: Option<i32>,
        y: Option<i32>,
        options: ScrollOptions,
    ) -> Result<(), Error> {
        self.scroll_owner_with(key, options, |state| {
            let shift = |offset: u16, delta: Option<i32>| {
                delta.map(|delta| {
                    (i64::from(offset) + i64::from(delta)).clamp(0, i64::from(u16::MAX)) as u16
                })
            };
            [shift(state.x, x), shift(state.y, y)]
        })
    }

    fn scroll_owner_with(
        &mut self,
        key: Key,
        options: ScrollOptions,
        destination: impl FnOnce(ScrollState) -> [Option<u16>; 2],
    ) -> Result<(), Error> {
        self.ensure_open()?;
        if let Some(motion) = options.motion {
            motion.duration_for(0)?;
        }
        let layout = self
            .refresh_frame()?
            .scroll_layout(key)
            .ok_or(Error::InvalidView(ViewError::UnsupportedProperty(key)))?;
        let state = layout.state;
        let requested = destination(state);
        let (x, y) = layout.clamped_offset(
            requested[0].unwrap_or(state.x),
            requested[1].unwrap_or(state.y),
            options.force,
        );
        let axes = [requested[0].is_some(), requested[1].is_some()];
        if axes[0]
            && let Some(footer) = self.footer_mut(key)
        {
            footer.motion = None;
        }
        match options.motion {
            None => {
                self.scroll_motion.cancel_axes(key, axes);
                if self.store_scroll_offset(key, x, y) {
                    self.invalidate(Invalidation::Layout);
                }
            }
            Some(motion) => {
                let moves = [
                    axes[0].then_some((state.x, x)),
                    axes[1].then_some((state.y, y)),
                ];
                self.start_scroll_motion(key, &[(key, moves)], motion)?;
            }
        }
        Ok(())
    }

    /// Anchor a mounted scroll region to its vertical end, or clear its anchor.
    ///
    /// Anchoring moves the region to its end at once and keeps it there as content
    /// is appended or grows. Any scroll that leaves the end releases the anchor and
    /// keeps the position; returning to the end resumes following. Clearing the
    /// anchor keeps the current offset.
    pub fn anchor_scroll(&mut self, key: Key, anchor: bool) -> Result<(), Error> {
        self.ensure_open()?;
        let owner = self
            .component(key)
            .map(|component| component.id)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let layout = self
            .refresh_frame()?
            .scroll_layout(key)
            .ok_or(Error::InvalidView(ViewError::UnsupportedProperty(key)))?;
        if !anchor {
            self.scroll_motion.release_anchor(owner);
            return Ok(());
        }
        self.scroll_motion.cancel_axes(key, [false, true]);
        self.scroll_motion.anchor(owner);
        if self.store_scroll_offset(key, layout.state.x, layout.state.max_y) {
            self.invalidate(Invalidation::Layout);
        }
        Ok(())
    }

    /// The anchor state of a mounted scroll region, or `None` when it is not anchored.
    pub fn scroll_anchor(&mut self, key: Key) -> Result<Option<ScrollAnchor>, Error> {
        self.ensure_open()?;
        let owner = self
            .component(key)
            .map(|component| component.id)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        self.refresh_frame()?;
        Ok(self.scroll_motion.anchor_state(owner))
    }

    /// Move following regions to the end of the arranged extent and resume
    /// released regions that rest there. Returns whether any offset moved.
    pub(crate) fn follow_scroll_anchors(&mut self) -> bool {
        if !self.scroll_motion.has_anchors() {
            return false;
        }
        let Some(frame) = &self.frame else {
            return false;
        };
        let mut moves = Vec::new();
        let mut observed = Vec::new();
        for (owner, following) in self.scroll_motion.anchored_owners() {
            if self.components.get(owner.key).map(|component| component.id) != Some(owner) {
                continue;
            }
            let Some(state) = frame.scroll_layout(owner.key).map(|layout| layout.state) else {
                continue;
            };
            let at_end = state.y >= state.max_y;
            match following {
                Some(true) if !at_end => moves.push((owner.key, state.x, state.max_y)),
                // Resume a released region at the end, and settle a timed sample
                // against the extent it was arranged in.
                Some(false) if at_end => observed.push((owner, true)),
                None => observed.push((owner, at_end)),
                _ => {}
            }
        }
        for (owner, at_end) in observed {
            self.scroll_motion.observe_anchor(owner, at_end);
        }
        let mut changed = false;
        for (key, x, y) in moves {
            if let Some(root) = self.root.as_mut()
                && let Some(node) = root.find_mut(key)
            {
                changed |= store_node_offset(node, x, y);
            }
        }
        changed
    }

    /// Adjust enclosing scroll regions from inner to outer to reveal a mounted component.
    pub fn reveal_component(&mut self, key: Key) -> Result<bool, Error> {
        self.reveal_component_with(key, RevealAlignment::NEAREST, ScrollOptions::default())
    }

    /// Reveal a mounted component through enclosing scroll regions, including locked axes.
    #[deprecated(
        since = "0.6.0",
        note = "use `reveal_component_with` with `ScrollOptions::default().forced()`"
    )]
    pub fn reveal_component_forced(&mut self, key: Key) -> Result<bool, Error> {
        self.reveal_component_with(
            key,
            RevealAlignment::NEAREST,
            ScrollOptions::default().forced(),
        )
    }

    /// Reveal a mounted component with per-axis placement, immediately or over time.
    /// Returns whether any enclosing region moved or will move.
    pub fn reveal_component_with(
        &mut self,
        key: Key,
        alignment: RevealAlignment,
        options: ScrollOptions,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        if self.component(key).is_none() {
            return Err(Error::InvalidView(ViewError::UnknownComponent(key)));
        }
        if let Some(motion) = options.motion {
            motion.duration_for(0)?;
        }
        self.refresh_frame()?;
        let moves = self.reveal_arranged_component(key, alignment, options.force)?;
        let changed = !moves.is_empty();
        let Some(motion) = options.motion else {
            self.supersede_reveal(&moves);
            if changed {
                self.flush_log_writes()?;
            }
            return Ok(changed);
        };
        // Restore the current offsets, then travel to the calculated destinations.
        for &(owner, from, _) in &moves {
            self.store_scroll_offset(owner, from.0, from.1);
        }
        if changed {
            self.invalidate(Invalidation::Layout);
        }
        let moves: Vec<_> = moves
            .into_iter()
            .map(|(owner, from, to)| {
                (
                    owner,
                    [
                        (from.0 != to.0).then_some((from.0, to.0)),
                        (from.1 != to.1).then_some((from.1, to.1)),
                    ],
                )
            })
            .collect();
        self.start_scroll_motion(key, &moves, motion)?;
        Ok(changed)
    }

    /// Start one request over several owners and axes; `None` leaves an axis untouched.
    fn start_scroll_motion(
        &mut self,
        requester: Key,
        moves: &[(Key, AxisMoves)],
        motion: ScrollMotion,
    ) -> Result<(), Error> {
        let distance = moves
            .iter()
            .flat_map(|(_, axes)| axes.iter().flatten())
            .map(|&(from, to)| from.abs_diff(to))
            .max()
            .unwrap_or(0);
        let duration = motion.duration_for(distance)?;
        let now = self.scheduler.now();
        let immediate = self.timeline.reduced_motion || duration.is_zero();
        let requester = self
            .component(requester)
            .map(|component| component.id)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(requester)))?;
        let request = self
            .scroll_motion
            .begin(motion.action.map(|action| (requester, action)));
        let mut changed = false;
        for &(key, axes) in moves {
            let Some(owner) = self.component(key).map(|component| component.id) else {
                continue;
            };
            for (axis, movement) in axes.into_iter().enumerate() {
                let Some((from, to)) = movement else {
                    continue;
                };
                let selected = [axis == 0, axis == 1];
                if immediate || from == to {
                    self.scroll_motion.cancel_axes(key, selected);
                    if let Some((x, y)) = self.scroll_offset(key) {
                        let (x, y) = if axis == 0 { (to, y) } else { (x, to) };
                        changed |= self.store_scroll_offset(key, x, y);
                    }
                } else {
                    self.scroll_motion.start_axis(
                        key,
                        owner,
                        axis,
                        (from, to),
                        now,
                        duration,
                        motion.easing,
                        request,
                    );
                }
            }
        }
        if let Some((owner, action)) = self.scroll_motion.settle_request(request) {
            self.scheduler
                .push_ready(crate::RuntimeEvent::ScrollComplete { owner, action });
        }
        if changed {
            self.invalidate(Invalidation::Layout);
        }
        Ok(())
    }

    /// Sample scroll motion once per clock reading, or again when forced.
    pub(crate) fn advance_scroll_motion(&mut self, now: std::time::Duration, force: bool) {
        if self.scroll_motion.is_empty() || !force && self.scroll_motion.sampled == Some(now) {
            return;
        }
        self.scroll_motion.sampled = Some(now);
        let components = &self.components;
        let sample = self
            .scroll_motion
            .sample(now, self.timeline.reduced_motion, |key| {
                components.get(key).map(|component| component.id)
            });
        let mut changed = false;
        for (key, [x, y]) in sample.offsets {
            let Some(current) = self.scroll_offset(key) else {
                continue;
            };
            // Judge a vertical sample against the extent it was computed in: the
            // last arranged layout. Content appended since then is followed on the
            // next layout when the sample rests at that end. A horizontal-only
            // sample leaves the anchor alone.
            if let Some(sampled_y) = y
                && let Some(owner) = self.component(key).map(|component| component.id)
            {
                match self
                    .frame
                    .as_ref()
                    .and_then(|frame| frame.scroll_layout(key))
                    .map(|layout| layout.state.max_y)
                {
                    Some(max_y) => self.scroll_motion.observe_anchor(owner, sampled_y >= max_y),
                    None => self.scroll_motion.defer_anchor(owner),
                }
            }
            changed |= self
                .root
                .as_mut()
                .and_then(|root| root.find_mut(key))
                .is_some_and(|node| {
                    store_node_offset(node, x.unwrap_or(current.0), y.unwrap_or(current.1))
                });
        }
        for (owner, action) in sample.completed {
            self.scheduler
                .push_ready(crate::RuntimeEvent::ScrollComplete { owner, action });
        }
        if changed {
            self.invalidate(Invalidation::Layout);
        }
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
                self.scroll_motion
                    .cancel_axes(key, [x != state.x, y != state.y]);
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
            self.scroll_motion
                .cancel_axes(hit.owner.key, axis.select([true, false], [false, true]));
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
            self.move_scrollbar(hit.owner.key, axis, x, y);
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
        self.move_scrollbar(key, axis, x, y);
        Ok(())
    }

    fn move_scrollbar(&mut self, key: Key, axis: Axis, x: u16, y: u16) {
        self.scroll_motion
            .cancel_axes(key, axis.select([true, false], [false, true]));
        if self.store_scroll_offset(key, x, y) {
            self.invalidate(Invalidation::Layout);
        }
    }

    pub(crate) fn clear_scroll_pointer(&mut self) {
        if std::mem::take(&mut self.routing.scroll_pointer) != ScrollPointer::default() {
            self.invalidate(Invalidation::Paint);
        }
    }

    /// Reveal from inner to outer owners, returning each moved owner's old and new offsets.
    pub(crate) fn reveal_arranged_component(
        &mut self,
        key: Key,
        alignment: RevealAlignment,
        force: bool,
    ) -> Result<Vec<RevealMove>, Error> {
        let mut moves = Vec::new();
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
            let (dx, dy) = alignment.delta(viewport, target);
            let (x, y) = layout.state.offset(dx, dy);
            let (x, y) = layout.clamped_offset(x, y, force);
            let from = (layout.state.x, layout.state.y);
            if self.store_scroll_offset(owner, x, y) {
                moves.push((owner, from, (x, y)));
                self.invalidate(Invalidation::Layout);
                self.paint_frame_cache()?;
            }
        }
        Ok(moves)
    }

    /// Stop motion on the axes an immediate reveal moved.
    pub(crate) fn supersede_reveal(&mut self, moves: &[RevealMove]) {
        for &(owner, from, to) in moves {
            self.scroll_motion
                .cancel_axes(owner, [from.0 != to.0, from.1 != to.1]);
        }
    }

    fn scroll_offset(&self, key: Key) -> Option<(u16, u16)> {
        node_offset(self.root.as_ref()?.find(key)?)
    }

    pub(crate) fn clamp_scroll_offsets(&mut self) {
        let now = self.scheduler.now();
        let (Some(root), Some(frame)) = (&mut self.root, &self.frame) else {
            return;
        };
        for &(key, layout) in frame.scroll_regions() {
            self.scroll_motion
                .clamp(key, [layout.state.max_x, layout.state.max_y]);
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
        if self.scroll_motion.has_anchors()
            && let Some(owner) = self.component(key).map(|component| component.id)
            && let Some(layout) = self
                .frame
                .as_ref()
                .and_then(|frame| frame.scroll_layout(key))
        {
            self.scroll_motion
                .observe_anchor(owner, y >= layout.state.max_y);
        }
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

type RevealMove = (Key, (u16, u16), (u16, u16));

/// Start and destination offsets for each requested axis.
type AxisMoves = [Option<(u16, u16)>; 2];

fn node_offset(node: &crate::Node) -> Option<(u16, u16)> {
    match &node.kind {
        Kind::Scroll { x, y, .. } => Some((*x, *y)),
        Kind::Row(_) | Kind::Column(_) | Kind::Footer(_) => Some(node.flow_scroll),
        _ => None,
    }
}

fn page_direction(position: i32, from: i32, to: i32) -> i32 {
    if position < from {
        -1
    } else {
        i32::from(position >= to)
    }
}
