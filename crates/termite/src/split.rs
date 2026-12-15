//! Resizable split containers.
//!
//! A split arranges two or more panes along one axis with a one-cell
//! divider between neighbours. The user resizes panes by dragging a divider
//! with the pointer, or with the keyboard while the split has focus, and can
//! collapse and expand collapsible panes. The resolved sizes are retained by
//! keyed resubmission, reported in `widget_state` and as
//! [`crate::WidgetOutcome::SplitResized`] events, and can be set with
//! [`crate::Session::set_split_sizes`].

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, ComponentId, Error, InteractionInput,
    Invalidation, Key, KeyPhase, KeySymbol, Modifiers, Node, PointerButton, PointerClick,
    PointerKind, Rect, Session, TextAlign, TextOverflow, TextStyle, ViewError, WidgetOutcome,
    parts::{Part, PartStyle, WidgetParts},
    view::Kind,
};

/// The axis along which a split arranges its panes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitOrientation {
    /// Panes side by side from left to right, separated by vertical dividers.
    #[default]
    Horizontal,
    /// Panes stacked from top to bottom, separated by horizontal dividers.
    Vertical,
}

impl SplitOrientation {
    fn select<T>(self, horizontal: T, vertical: T) -> T {
        match self {
            Self::Horizontal => horizontal,
            Self::Vertical => vertical,
        }
    }

    pub(crate) fn extent(self, rect: Rect) -> u16 {
        self.select(rect.width, rect.height)
    }

    /// The length of a rectangle across the split axis.
    pub(crate) fn cross(self, rect: Rect) -> u16 {
        self.select(rect.height, rect.width)
    }

    fn position(self, column: i32, row: i32) -> i32 {
        self.select(column, row)
    }

    fn start(self, rect: Rect) -> i32 {
        self.select(rect.x, rect.y)
    }
}

/// A pane length along the split axis: a cell count or a fraction of the
/// space left after the dividers.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SplitLength {
    /// A number of cells.
    Cells(u16),
    /// A fraction from 0 to 1 of the space shared by the panes.
    Fraction(f32),
}

impl PartialEq for SplitLength {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Cells(a), Self::Cells(b)) => a == b,
            (Self::Fraction(a), Self::Fraction(b)) => a.to_bits() == b.to_bits(),
            _ => false,
        }
    }
}

impl Eq for SplitLength {}

impl SplitLength {
    /// A length of `cells` cells.
    pub fn cells(cells: u16) -> Self {
        Self::Cells(cells)
    }

    /// A fraction from 0 to 1 of the space shared by the panes.
    pub fn fraction(fraction: f32) -> Self {
        Self::Fraction(fraction)
    }

    fn valid(self) -> bool {
        match self {
            Self::Cells(_) => true,
            Self::Fraction(value) => value.is_finite() && (0.0..=1.0).contains(&value),
        }
    }

    pub(crate) fn resolve(self, space: u16) -> u16 {
        match self {
            Self::Cells(cells) => cells,
            Self::Fraction(value) => (f64::from(value) * f64::from(space)).round() as u16,
        }
    }
}

/// One pane of a split: its node and its sizing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPane {
    /// The pane's content.
    pub node: Node,
    /// The initial length. Panes without one share the remaining space equally.
    pub size: Option<SplitLength>,
    /// The smallest length the user can resize the pane to. One cell when unset.
    pub min: Option<SplitLength>,
    /// The largest length the user can resize the pane to. Unlimited when unset.
    pub max: Option<SplitLength>,
    /// Whether the pane can collapse to no cells and expand again.
    pub collapsible: bool,
    /// Whether a collapsible pane starts collapsed.
    pub collapsed: bool,
}

impl SplitPane {
    /// A pane of `node` that shares the remaining space, with no limits, not collapsible.
    pub fn new(node: Node) -> Self {
        Self {
            node,
            size: None,
            min: None,
            max: None,
            collapsible: false,
            collapsed: false,
        }
    }

    /// Set the initial length.
    pub fn with_size(mut self, size: SplitLength) -> Self {
        self.size = Some(size);
        self
    }

    /// Set the smallest length.
    pub fn with_min(mut self, min: SplitLength) -> Self {
        self.min = Some(min);
        self
    }

    /// Set the largest length.
    pub fn with_max(mut self, max: SplitLength) -> Self {
        self.max = Some(max);
        self
    }

    /// Allow the pane to collapse with a double click on an adjacent
    /// divider, Enter or Space on the focused split, or
    /// [`crate::Session::set_split_collapsed`].
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Start a collapsible pane collapsed.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

/// Sizes resolved by user input or [`crate::Session::set_split_sizes`], with
/// the space they were resolved for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SplitState {
    sizes: Vec<u16>,
    basis: u16,
}

/// A resizable split container. Build its node with [`Node::split`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    pub(crate) orientation: SplitOrientation,
    pub(crate) panes: Vec<SplitPane>,
    pub(crate) step: u16,
    pub(crate) keyboard: bool,
    pub(crate) state: Option<SplitState>,
    pub(crate) collapsed: Vec<bool>,
    restore: Vec<u16>,
    pub(crate) active: usize,
}

/// Default pane minimum in cells.
const DEFAULT_MIN: u16 = 1;

/// Pane and divider rectangles of an arranged split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SplitLayout {
    pub(crate) panes: Vec<Rect>,
    pub(crate) dividers: Vec<Rect>,
    pub(crate) sizes: Vec<u16>,
}

impl Split {
    /// A split of `panes` along `orientation`.
    pub fn new(orientation: SplitOrientation, panes: Vec<SplitPane>) -> Self {
        let collapsed = panes
            .iter()
            .map(|pane| pane.collapsible && pane.collapsed)
            .collect();
        let restore = vec![0; panes.len()];
        Self {
            orientation,
            panes,
            step: 1,
            keyboard: true,
            state: None,
            collapsed,
            restore,
            active: 0,
        }
    }

    /// Panes side by side from left to right.
    ///
    /// ```
    /// use termite::{Node, Split, SplitPane};
    ///
    /// let split = Split::horizontal(vec![
    ///     SplitPane::new(Node::label(2, "left")),
    ///     SplitPane::new(Node::label(3, "right")),
    /// ]);
    /// assert_eq!(split.panes().len(), 2);
    /// let node = Node::split(1, split);
    /// # let _ = node;
    /// ```
    pub fn horizontal(panes: Vec<SplitPane>) -> Self {
        Self::new(SplitOrientation::Horizontal, panes)
    }

    /// Panes stacked from top to bottom.
    pub fn vertical(panes: Vec<SplitPane>) -> Self {
        Self::new(SplitOrientation::Vertical, panes)
    }

    /// Cells that one arrow key press moves the focused divider. Defaults to 1.
    pub fn with_step(mut self, step: u16) -> Self {
        self.step = step;
        self
    }

    /// Allow or forbid keyboard focus and keyboard resizing. Enabled by default.
    pub fn with_keyboard(mut self, keyboard: bool) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// Whether panes are side by side or stacked.
    pub fn orientation(&self) -> SplitOrientation {
        self.orientation
    }

    /// The panes.
    pub fn panes(&self) -> &[SplitPane] {
        &self.panes
    }

    pub(crate) fn valid(&self) -> bool {
        !self.panes.is_empty()
            && self.step > 0
            && self.panes.iter().all(|pane| {
                [pane.size, pane.min, pane.max]
                    .into_iter()
                    .flatten()
                    .all(SplitLength::valid)
                    && (!pane.collapsed || pane.collapsible)
                    && match (pane.min, pane.max) {
                        (Some(SplitLength::Cells(min)), Some(SplitLength::Cells(max))) => {
                            min <= max
                        }
                        (Some(SplitLength::Fraction(min)), Some(SplitLength::Fraction(max))) => {
                            min <= max
                        }
                        _ => true,
                    }
            })
    }

    pub(crate) fn dividers(&self) -> usize {
        self.panes.len().saturating_sub(1)
    }

    /// Whether the split takes keyboard focus.
    pub(crate) fn focusable(&self) -> bool {
        self.keyboard && self.dividers() > 0
    }

    /// Keep the user's sizes, collapsed panes and active divider when the
    /// resubmitted split has the same orientation and pane keys.
    pub(crate) fn retain(&mut self, previous: &Self) {
        let same_panes = self.orientation == previous.orientation
            && self.panes.len() == previous.panes.len()
            && self
                .panes
                .iter()
                .zip(&previous.panes)
                .all(|(new, old)| new.node.key == old.node.key);
        if !same_panes {
            return;
        }
        self.state = previous.state.clone();
        self.restore = previous.restore.clone();
        self.collapsed = previous
            .collapsed
            .iter()
            .zip(&self.panes)
            .map(|(&collapsed, pane)| collapsed && pane.collapsible)
            .collect();
        self.active = previous.active.min(self.dividers().saturating_sub(1));
    }

    /// The cells shared by the panes once the dividers are reserved.
    pub(crate) fn space(&self, extent: u16) -> u16 {
        extent.saturating_sub(u16::try_from(self.dividers()).unwrap_or(u16::MAX))
    }

    fn limits(&self, space: u16) -> Vec<(u16, u16)> {
        self.panes
            .iter()
            .zip(&self.collapsed)
            .map(|(pane, &collapsed)| {
                if collapsed {
                    return (0, 0);
                }
                let min = pane
                    .min
                    .map_or(DEFAULT_MIN, |min| min.resolve(space))
                    .min(space);
                let max = pane.max.map_or(u16::MAX, |max| max.resolve(space));
                (min, max.max(min))
            })
            .collect()
    }

    /// Sizes the panes start with before any user resizing.
    fn initial(&self, space: u16) -> Vec<u16> {
        let mut sizes = vec![0u16; self.panes.len()];
        let mut fixed = 0u32;
        let mut shared = Vec::new();
        for (index, pane) in self.panes.iter().enumerate() {
            if self.collapsed[index] {
                continue;
            }
            match pane.size {
                Some(size) => {
                    sizes[index] = size.resolve(space);
                    fixed += u32::from(sizes[index]);
                }
                None => shared.push(index),
            }
        }
        let remaining = u32::from(space).saturating_sub(fixed);
        if !shared.is_empty() {
            let count = shared.len() as u32;
            for (order, index) in shared.into_iter().enumerate() {
                let extra = u32::from((order as u32) < remaining % count);
                sizes[index] = (remaining / count + extra) as u16;
            }
        }
        sizes
    }

    /// The pane sizes along the axis when the split spans `extent` cells.
    pub(crate) fn sizes(&self, extent: u16) -> Vec<u16> {
        let space = self.space(extent);
        let desired = match &self.state {
            Some(state) if state.sizes.len() == self.panes.len() => {
                let sizes: Vec<_> = state
                    .sizes
                    .iter()
                    .zip(&self.collapsed)
                    .map(|(&size, &collapsed)| if collapsed { 0 } else { size })
                    .collect();
                if state.basis == space {
                    sizes
                } else {
                    scale(&sizes, state.basis, space)
                }
            }
            _ => self.initial(space),
        };
        fit(desired, &self.limits(space), space)
    }

    /// Pane and divider rectangles inside the split's content box.
    pub(crate) fn arrange(&self, content: Rect) -> SplitLayout {
        let sizes = self.sizes(self.orientation.extent(content));
        let mut offset = self.orientation.start(content);
        let mut panes = Vec::with_capacity(sizes.len());
        let mut dividers = Vec::with_capacity(self.dividers());
        let end = self.orientation.start(content) + i32::from(self.orientation.extent(content));
        for (index, &size) in sizes.iter().enumerate() {
            let size = size.min(extent(end - offset));
            panes.push(self.slot(content, offset, size));
            offset += i32::from(size);
            if index + 1 < sizes.len() {
                let size = u16::from(offset < end);
                dividers.push(self.slot(content, offset, size));
                offset += i32::from(size);
            }
        }
        SplitLayout {
            panes,
            dividers,
            sizes,
        }
    }

    fn slot(&self, content: Rect, offset: i32, size: u16) -> Rect {
        match self.orientation {
            SplitOrientation::Horizontal => Rect {
                x: offset,
                width: size,
                ..content
            },
            SplitOrientation::Vertical => Rect {
                y: offset,
                height: size,
                ..content
            },
        }
    }

    /// Move divider `divider` by `delta` cells from `sizes`, keeping both
    /// neighbours inside their limits. Dragging a collapsed neighbour open
    /// expands it once it reaches its minimum.
    fn moved(
        &self,
        sizes: &[u16],
        collapsed: &[bool],
        space: u16,
        divider: usize,
        delta: i32,
    ) -> (Vec<u16>, Vec<bool>) {
        let mut sizes = sizes.to_vec();
        let mut collapsed = collapsed.to_vec();
        if delta == 0 || divider + 1 >= sizes.len() {
            return (sizes, collapsed);
        }
        let (grow, shrink) = if delta > 0 {
            (divider, divider + 1)
        } else {
            (divider + 1, divider)
        };
        let want = delta.unsigned_abs().min(u32::from(u16::MAX)) as u16;
        let mut open = self.clone();
        open.collapsed = vec![false; self.panes.len()];
        let limits = open.limits(space);
        let available = if collapsed[shrink] {
            0
        } else {
            sizes[shrink].saturating_sub(limits[shrink].0)
        };
        if collapsed[grow] {
            let amount = want.min(available).min(limits[grow].1);
            if amount >= limits[grow].0.max(1) {
                collapsed[grow] = false;
                sizes[grow] = amount;
                sizes[shrink] -= amount;
            }
        } else {
            let room = limits[grow].1.saturating_sub(sizes[grow]);
            let amount = want.min(available).min(room);
            sizes[grow] += amount;
            sizes[shrink] -= amount;
        }
        (sizes, collapsed)
    }

    /// The pane that Enter, Space or a double click on `divider` collapses
    /// or expands: a collapsed neighbour first, then the collapsible one
    /// before the divider, then the one after it.
    fn toggle_target(&self, divider: usize) -> Option<usize> {
        let pair = [divider, divider + 1];
        pair.into_iter()
            .find(|&index| self.collapsed.get(index) == Some(&true))
            .or_else(|| {
                pair.into_iter()
                    .find(|&index| self.panes.get(index).is_some_and(|pane| pane.collapsible))
            })
    }

    /// Collapse or expand pane `index` from the current `sizes`, giving its
    /// cells to or taking them from a neighbour.
    fn set_collapsed(&mut self, sizes: &[u16], space: u16, index: usize, collapse: bool) {
        let mut sizes = sizes.to_vec();
        let neighbour = (index + 1..self.panes.len())
            .find(|&other| !self.collapsed[other])
            .or_else(|| (0..index).rev().find(|&other| !self.collapsed[other]));
        if collapse {
            self.restore[index] = sizes[index];
            if let Some(neighbour) = neighbour {
                sizes[neighbour] = sizes[neighbour].saturating_add(sizes[index]);
            }
            sizes[index] = 0;
            self.collapsed[index] = true;
        } else {
            self.collapsed[index] = false;
            let limits = self.limits(space);
            let want = match self.restore[index] {
                0 => self.panes[index]
                    .size
                    .map_or(limits[index].0, |size| size.resolve(space)),
                restore => restore,
            }
            .clamp(limits[index].0, limits[index].1);
            if let Some(neighbour) = neighbour {
                sizes[neighbour] = sizes[neighbour].saturating_sub(want);
            }
            sizes[index] = want;
        }
        let sizes = fit(sizes, &self.limits(space), space);
        self.state = Some(SplitState {
            sizes,
            basis: space,
        });
    }
}

fn extent(value: i32) -> u16 {
    u16::try_from(value.max(0)).unwrap_or(u16::MAX)
}

/// Scale sizes from `from` to `to` cells, distributing rounding remainders
/// to the largest fractions first so the total is preserved.
fn scale(sizes: &[u16], from: u16, to: u16) -> Vec<u16> {
    let total: u64 = sizes.iter().map(|&size| u64::from(size)).sum();
    if total == 0 || from == 0 {
        return sizes.to_vec();
    }
    let target = total * u64::from(to) / u64::from(from);
    let mut scaled = Vec::with_capacity(sizes.len());
    let mut remainders = Vec::with_capacity(sizes.len());
    for (index, &size) in sizes.iter().enumerate() {
        let product = u64::from(size) * target;
        scaled.push(product / total);
        remainders.push((product % total, index));
    }
    let assigned: u64 = scaled.iter().sum();
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, index) in remainders
        .iter()
        .take(usize::try_from(target - assigned).unwrap_or(0))
    {
        scaled[index] += 1;
    }
    scaled
        .into_iter()
        .map(|size| u16::try_from(size).unwrap_or(u16::MAX))
        .collect()
}

/// Clamp sizes to their limits and make them fill `space`: grow panes below
/// their maximum from the first, shrink panes above their minimum from the
/// last, and when every pane is at its minimum take the overflow from the
/// last panes. Space that every pane's maximum leaves free stays empty.
fn fit(desired: Vec<u16>, limits: &[(u16, u16)], space: u16) -> Vec<u16> {
    let mut sizes: Vec<u16> = desired
        .into_iter()
        .zip(limits)
        .map(|(size, &(min, max))| size.clamp(min, max))
        .collect();
    let total = |sizes: &[u16]| sizes.iter().map(|&size| u32::from(size)).sum::<u32>();
    let space = u32::from(space);
    // Grow round-robin from the first pane while panes are below their maximum.
    let mut deficit = space.saturating_sub(total(&sizes));
    while deficit > 0 {
        let mut grew = false;
        for (size, &(_, max)) in sizes.iter_mut().zip(limits) {
            if deficit > 0 && *size < max {
                *size += 1;
                deficit -= 1;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let mut excess = total(&sizes).saturating_sub(space);
    // Shrink round-robin from the last pane while panes are above their minimum.
    while excess > 0 {
        let mut shrank = false;
        for (size, &(min, _)) in sizes.iter_mut().zip(limits).rev() {
            if excess > 0 && *size > min {
                *size -= 1;
                excess -= 1;
                shrank = true;
            }
        }
        if !shrank {
            break;
        }
    }
    for size in sizes.iter_mut().rev() {
        if excess == 0 {
            break;
        }
        let cut = (*size as u32).min(excess);
        *size -= cut as u16;
        excess -= cut;
    }
    sizes
}

/// The pointer state of split dividers on one screen.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct SplitPointer {
    hover: Option<(ComponentId, usize)>,
    drag: Option<SplitDrag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SplitDrag {
    owner: ComponentId,
    divider: usize,
    origin: i32,
    sizes: Vec<u16>,
    collapsed: Vec<bool>,
    basis: u16,
    moved: bool,
}

impl SplitPointer {
    pub(crate) fn capture(&self) -> Option<ComponentId> {
        self.drag.as_ref().map(|drag| drag.owner)
    }

    pub(crate) fn unmount(&mut self, id: ComponentId) {
        if self.capture() == Some(id) {
            self.drag = None;
        }
        if self.hover.is_some_and(|(owner, _)| owner == id) {
            self.hover = None;
        }
    }

    /// Forget a hovered divider that moved away from the pointer, as after
    /// a resize. Returns whether the hover changed.
    pub(crate) fn retain_hover(
        &mut self,
        root: Option<&Node>,
        frame: &crate::RenderedFrame,
        cell: Option<(u16, u16)>,
    ) -> bool {
        let Some((owner, divider)) = self.hover else {
            return false;
        };
        let still = cell.is_some_and(|(column, row)| {
            let Some(Kind::Split(split)) = root
                .and_then(|root| root.find(owner.key))
                .map(|node| &node.kind)
            else {
                return false;
            };
            let Some(geometry) = frame.content_geometry(owner.key) else {
                return false;
            };
            if frame.hit_test(column, row) != Some(owner.key) {
                return false;
            }
            let (column, row) = (i32::from(column), i32::from(row));
            geometry.clip.contains(column, row)
                && split
                    .arrange(geometry.bounds)
                    .dividers
                    .get(divider)
                    .is_some_and(|rect| rect.contains(column, row))
        });
        if !still {
            self.hover = None;
        }
        !still
    }

    fn hovered(&self, key: Key) -> Option<usize> {
        self.hover
            .filter(|(owner, _)| owner.key == key)
            .map(|(_, divider)| divider)
    }

    fn dragged(&self, key: Key) -> Option<usize> {
        self.drag
            .as_ref()
            .filter(|drag| drag.owner.key == key)
            .map(|drag| drag.divider)
    }
}

/// The current sizes and pointer state of a mounted split.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplitSnapshot {
    /// Whether panes are side by side or stacked.
    pub orientation: SplitOrientation,
    /// Pane sizes along the split axis, in cells.
    pub sizes: Vec<u16>,
    /// Whether each pane is collapsed.
    pub collapsed: Vec<bool>,
    /// Screen positions of the dividers along the split axis.
    pub dividers: Vec<i32>,
    /// The divider that keyboard input moves.
    pub active: usize,
    /// The divider being dragged.
    pub dragging: Option<usize>,
    /// The divider under the pointer.
    pub hovered: Option<usize>,
}

/// Divider glyphs: the line, the grip in its middle, and the grip shown
/// when the pane before or after the divider is collapsed.
fn glyphs(orientation: SplitOrientation) -> [&'static str; 4] {
    orientation.select(["│", "┃", "▸", "◂"], ["─", "━", "▾", "▴"])
}

impl Split {
    /// The divider text for one divider, with stylesheet parts layered over
    /// the default paint.
    pub(crate) fn divider_text(
        &self,
        divider: usize,
        length: u16,
        state: DividerState,
        parts: Option<&WidgetParts>,
    ) -> AttributedRichText {
        let [line, grip, before, after] = glyphs(self.orientation);
        let grip = if self.collapsed.get(divider) == Some(&true) {
            before
        } else if self.collapsed.get(divider + 1) == Some(&true) {
            after
        } else {
            grip
        };
        let default = PartStyle::from(
            TextStyle::new()
                .with_foreground(match state {
                    DividerState::Idle => Color::Indexed(8),
                    DividerState::Hover | DividerState::Active => Color::BrightCyan,
                })
                .with_bold(state == DividerState::Active),
        );
        let part = |part| parts.and_then(|parts| parts.get(part));
        let mut style = PartStyle::layer(part(Part::SplitterDivider), default);
        if state != DividerState::Idle {
            style = PartStyle::layer(part(Part::SplitterDividerHover), style);
        }
        if state == DividerState::Active {
            style = PartStyle::layer(part(Part::SplitterDividerActive), style);
        }
        let middle = length / 2;
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        let separator = self.orientation.select("\n", "");
        for index in 0..length {
            if index > 0 && !separator.is_empty() {
                spans.push(style.span(separator));
            }
            spans.push(style.span(if index == middle { grip } else { line }));
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(self.orientation.select(length, 1)))
    }
}

/// How a divider is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DividerState {
    Idle,
    Hover,
    Active,
}

impl crate::routing::Routing {
    /// The paint state of `divider` of the split with `key`.
    pub(crate) fn divider_state(&self, key: Key, divider: usize, focused: bool) -> DividerState {
        let split = &self.split;
        if split.dragged(key) == Some(divider) {
            DividerState::Active
        } else if split.dragged(key).is_none() && split.hovered(key) == Some(divider) {
            DividerState::Hover
        } else if focused && split.dragged(key).is_none() {
            DividerState::Active
        } else {
            DividerState::Idle
        }
    }
}

impl Node {
    /// A resizable split container. See [`Split`].
    ///
    /// ```
    /// use termite::{Node, Split, SplitPane};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let split = Split::vertical(vec![SplitPane::new(Node::label(2, "top")), SplitPane::new(Node::label(3, "bottom"))]);
    /// let node = Node::split(1, split);
    /// # let mut session = termite::Session::headless(termite::Size::new(40, 12), termite::Theme::default())?;
    /// # session.submit(node)?;
    /// # session.draw()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn split(key: Key, split: Split) -> Self {
        Self::new(key, Kind::Split(Box::new(split)))
    }

    pub(crate) fn split_focusable(&self) -> bool {
        matches!(&self.kind, Kind::Split(split) if split.focusable())
    }
}

impl Session {
    fn split_at(&self, key: Key) -> Result<&Split, Error> {
        let node = self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        match &node.kind {
            Kind::Split(split) => Ok(split),
            _ => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
        }
    }

    fn split_mut(&mut self, key: Key) -> Result<&mut Split, Error> {
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        match &mut node.kind {
            Kind::Split(split) => Ok(split),
            _ => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
        }
    }

    /// Whether `key` names a mounted split on the active view.
    pub fn is_split(&self, key: Key) -> bool {
        self.split_at(key).is_ok()
    }

    /// The split's content box in the current frame, when it is displayed.
    fn split_content(&mut self, key: Key) -> Result<Option<crate::Geometry>, Error> {
        self.split_at(key)?;
        Ok(self.refresh_frame()?.content_geometry(key))
    }

    /// The cells along the split axis, from its arranged content box, or the
    /// screen's when it is not displayed.
    fn split_extent(&mut self, key: Key) -> Result<u16, Error> {
        let orientation = self.split_at(key)?.orientation;
        self.refresh_frame()?;
        let frame = self.frame.as_ref().expect("frame refreshed");
        Ok(match frame.arranged_content_bounds(key) {
            Some(content) => orientation.extent(content),
            None => orientation.select(self.size.columns, self.size.rows),
        })
    }

    /// The current sizes, collapsed panes, divider positions and pointer
    /// state of a split.
    pub fn split_state(&mut self, key: Key) -> Result<SplitSnapshot, Error> {
        self.ensure_open()?;
        let extent = self.split_extent(key)?;
        let content = self.split_content(key)?.map(|geometry| geometry.bounds);
        let split = self.split_at(key)?;
        let dividers = match content {
            Some(content) => split
                .arrange(content)
                .dividers
                .iter()
                .map(|divider| split.orientation.start(*divider))
                .collect(),
            None => Vec::new(),
        };
        Ok(SplitSnapshot {
            orientation: split.orientation,
            sizes: split.sizes(extent),
            collapsed: split.collapsed.clone(),
            dividers,
            active: split.active,
            dragging: self.routing.split.dragged(key),
            hovered: self.routing.split.hovered(key),
        })
    }

    /// Resize every pane of a split. Fractions resolve against the space the
    /// panes share, and the result is fitted to each pane's limits. Returns
    /// whether the sizes changed and queues a split resize event when they did.
    pub fn set_split_sizes(&mut self, key: Key, sizes: &[SplitLength]) -> Result<bool, Error> {
        self.ensure_open()?;
        let extent = self.split_extent(key)?;
        let split = self.split_mut(key)?;
        if sizes.len() != split.panes.len() || !sizes.iter().all(|size| size.valid()) {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        let space = split.space(extent);
        let before = split.sizes(extent);
        let desired = sizes
            .iter()
            .zip(&split.collapsed)
            .map(|(size, &collapsed)| if collapsed { 0 } else { size.resolve(space) })
            .collect();
        let fitted = fit(desired, &split.limits(space), space);
        split.state = Some(SplitState {
            sizes: fitted,
            basis: space,
        });
        let changed = split.sizes(extent) != before;
        if changed {
            self.split_changed(key, extent)?;
        }
        Ok(changed)
    }

    /// Collapse or expand the collapsible pane whose node has `pane` as its
    /// key. Returns whether the pane changed and queues a split resize event
    /// when it did.
    pub fn set_split_collapsed(
        &mut self,
        key: Key,
        pane: Key,
        collapsed: bool,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        let extent = self.split_extent(key)?;
        let split = self.split_mut(key)?;
        let Some(index) = split.panes.iter().position(|item| item.node.key == pane) else {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        };
        if !split.panes[index].collapsible {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        if split.collapsed[index] == collapsed {
            return Ok(false);
        }
        let sizes = split.sizes(extent);
        let space = split.space(extent);
        split.set_collapsed(&sizes, space, index, collapsed);
        self.split_changed(key, extent)?;
        self.reconcile_focus();
        Ok(true)
    }

    /// Repaint after a size change and report the resolved sizes.
    fn split_changed(&mut self, key: Key, extent: u16) -> Result<(), Error> {
        self.invalidate(Invalidation::Layout);
        let split = self.split_at(key)?;
        let outcome = WidgetOutcome::SplitResized {
            sizes: split.sizes(extent),
            collapsed: split.collapsed.clone(),
        };
        self.queue_widget(key, outcome);
        Ok(())
    }

    /// The split and divider under a pointer cell.
    fn divider_at(
        &mut self,
        target: Option<Key>,
        column: u16,
        row: u16,
    ) -> Result<Option<(ComponentId, usize)>, Error> {
        let Some(key) = target else {
            return Ok(None);
        };
        let Ok(split) = self.split_at(key) else {
            return Ok(None);
        };
        if split.dividers() == 0 {
            return Ok(None);
        }
        let Some(component) = self.component(key).map(|node| node.id) else {
            return Ok(None);
        };
        let Some(geometry) = self.refresh_frame()?.content_geometry(key) else {
            return Ok(None);
        };
        let (column, row) = (i32::from(column), i32::from(row));
        if !geometry.clip.contains(column, row) {
            return Ok(None);
        }
        let split = self.split_at(key)?;
        Ok(split
            .arrange(geometry.bounds)
            .dividers
            .iter()
            .position(|divider| divider.contains(column, row))
            .map(|divider| (component, divider)))
    }

    /// Route pointer input for divider hover, dragging and double clicks.
    /// Returns whether a split consumed the input.
    pub(crate) fn route_split_pointer(
        &mut self,
        target: Option<Key>,
        input: &InteractionInput,
        click: Option<PointerClick>,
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
        if let Some(drag) = self.routing.split.drag.clone() {
            let key = drag.owner.key;
            match pointer {
                PointerKind::Move | PointerKind::Drag(PointerButton::Left) => {
                    self.drag_divider(&drag, column, row)?;
                    return Ok(true);
                }
                PointerKind::Up(PointerButton::Left) => {
                    self.finish_split_drag()?;
                    let double = click.is_some_and(|click| {
                        click.count == 2 && click.component == drag.owner && !drag.moved
                    });
                    if double {
                        self.toggle_divider(key, drag.divider)?;
                    }
                    let hovered = self.divider_at(Some(key), column, row)?;
                    self.set_divider_hover(hovered);
                    return Ok(true);
                }
                _ => return Ok(false),
            }
        }
        if self.routing.capture.is_some() || self.routing.editor_capture.is_some() {
            return Ok(false);
        }
        if !matches!(
            pointer,
            PointerKind::Move | PointerKind::Down(_) | PointerKind::Up(_)
        ) {
            return Ok(false);
        }
        let hovered = self.divider_at(target, column, row)?;
        self.set_divider_hover(hovered);
        let Some((owner, divider)) =
            hovered.filter(|_| pointer == PointerKind::Down(PointerButton::Left))
        else {
            return Ok(false);
        };
        let extent = self.split_extent(owner.key)?;
        let split = self.split_mut(owner.key)?;
        split.active = divider;
        let drag = SplitDrag {
            owner,
            divider,
            origin: split
                .orientation
                .position(i32::from(column), i32::from(row)),
            sizes: split.sizes(extent),
            collapsed: split.collapsed.clone(),
            basis: split.space(extent),
            moved: false,
        };
        let focusable = split.focusable();
        self.routing.split.drag = Some(drag);
        if focusable && self.focusable(owner.key) {
            self.set_focus(Some(owner.key));
        }
        self.clear_tooltip();
        self.invalidate(Invalidation::Paint);
        Ok(true)
    }

    fn set_divider_hover(&mut self, hovered: Option<(ComponentId, usize)>) {
        if self.routing.split.hover != hovered {
            self.routing.split.hover = hovered;
            self.invalidate(Invalidation::Paint);
        }
    }

    fn drag_divider(&mut self, drag: &SplitDrag, column: u16, row: u16) -> Result<(), Error> {
        let key = drag.owner.key;
        let Ok(split) = self.split_mut(key) else {
            self.routing.split.drag = None;
            return Ok(());
        };
        let position = split
            .orientation
            .position(i32::from(column), i32::from(row));
        let (sizes, collapsed) = split.moved(
            &drag.sizes,
            &drag.collapsed,
            drag.basis,
            drag.divider,
            position - drag.origin,
        );
        let moved = sizes != drag.sizes || collapsed != drag.collapsed;
        let state = Some(SplitState {
            sizes,
            basis: drag.basis,
        });
        let changed = split.state != state || split.collapsed != collapsed;
        split.state = state;
        split.collapsed = collapsed;
        if changed {
            self.invalidate(Invalidation::Layout);
        }
        if let Some(active) = &mut self.routing.split.drag {
            active.moved |= moved;
        }
        Ok(())
    }

    /// End a drag, reporting the sizes when the drag changed them.
    fn finish_split_drag(&mut self) -> Result<(), Error> {
        let Some(drag) = self.routing.split.drag.take() else {
            return Ok(());
        };
        self.invalidate(Invalidation::Paint);
        if drag.moved && self.split_at(drag.owner.key).is_ok() {
            let extent = self.split_extent(drag.owner.key)?;
            self.split_changed(drag.owner.key, extent)?;
            self.reconcile_focus();
        }
        Ok(())
    }

    /// Forget divider hover and any drag, reporting a drag that moved.
    pub(crate) fn clear_split_pointer(&mut self) {
        let _ = self.finish_split_drag();
        if self.routing.split.hover.take().is_some() {
            self.invalidate(Invalidation::Paint);
        }
    }

    fn toggle_divider(&mut self, key: Key, divider: usize) -> Result<bool, Error> {
        let split = self.split_at(key)?;
        let Some(index) = split.toggle_target(divider) else {
            return Ok(false);
        };
        let pane = split.panes[index].node.key;
        let collapse = !split.collapsed[index];
        self.set_split_collapsed(key, pane, collapse)
    }

    /// Route keyboard input to a focused split.
    pub(crate) fn route_split(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let InteractionInput::Key {
            key: symbol,
            phase: KeyPhase::Press | KeyPhase::Repeat,
            modifiers,
        } = input
        else {
            return Ok(false);
        };
        let Ok(split) = self.split_at(key) else {
            return Ok(false);
        };
        if !split.focusable() || *modifiers != Modifiers::default() {
            return Ok(false);
        }
        let (back, forward, previous, next) = split.orientation.select(
            (
                KeySymbol::Left,
                KeySymbol::Right,
                KeySymbol::Up,
                KeySymbol::Down,
            ),
            (
                KeySymbol::Up,
                KeySymbol::Down,
                KeySymbol::Left,
                KeySymbol::Right,
            ),
        );
        let step = i32::from(split.step);
        let dividers = split.dividers();
        let active = split.active.min(dividers - 1);
        let delta = match symbol {
            symbol if *symbol == back => -step,
            symbol if *symbol == forward => step,
            KeySymbol::Home => -i32::from(u16::MAX),
            KeySymbol::End => i32::from(u16::MAX),
            symbol if *symbol == previous || *symbol == next => {
                if dividers < 2 {
                    return Ok(false);
                }
                let target = if *symbol == previous {
                    active.saturating_sub(1)
                } else {
                    (active + 1).min(dividers - 1)
                };
                if target != active {
                    self.split_mut(key)?.active = target;
                    self.invalidate(Invalidation::Paint);
                }
                return Ok(true);
            }
            // Without a collapsible neighbour the key falls through.
            KeySymbol::Enter | KeySymbol::Character(' ') => {
                return self.toggle_divider(key, active);
            }
            _ => return Ok(false),
        };
        let extent = self.split_extent(key)?;
        let split = self.split_mut(key)?;
        let space = split.space(extent);
        let sizes = split.sizes(extent);
        let (moved, collapsed) = split.moved(&sizes, &split.collapsed, space, active, delta);
        if moved != sizes || collapsed != split.collapsed {
            split.state = Some(SplitState {
                sizes: moved,
                basis: space,
            });
            split.collapsed = collapsed;
            self.split_changed(key, extent)?;
            self.reconcile_focus();
        }
        Ok(true)
    }
}

/// The pointer shape over a split divider, or while one is dragged.
pub(crate) fn pointer_shape(
    split: &Split,
    key: Key,
    frame: &crate::RenderedFrame,
    routing: &crate::routing::Routing,
    cell: Option<(u16, u16)>,
) -> Option<&'static str> {
    let shape = split.orientation.select("ew-resize", "ns-resize");
    if routing.split.dragged(key).is_some() {
        return Some(shape);
    }
    let (column, row) = cell?;
    let geometry = frame.content_geometry(key)?;
    let (column, row) = (i32::from(column), i32::from(row));
    if !geometry.clip.contains(column, row) {
        return None;
    }
    split
        .arrange(geometry.bounds)
        .dividers
        .iter()
        .any(|divider| divider.contains(column, row))
        .then_some(shape)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(key: Key) -> SplitPane {
        SplitPane::new(Node::label(key, "x"))
    }

    #[test]
    fn scale_preserves_total() {
        assert_eq!(scale(&[10, 20, 30], 60, 30), vec![5, 10, 15]);
        assert_eq!(scale(&[1, 1, 1], 3, 10).iter().sum::<u16>(), 10);
    }

    #[test]
    fn fit_respects_limits() {
        assert_eq!(fit(vec![5, 5], &[(1, 3), (1, 100)], 10), vec![3, 7]);
        assert_eq!(fit(vec![9, 9], &[(4, 100), (4, 100)], 10), vec![5, 5]);
        assert_eq!(fit(vec![9, 9], &[(6, 100), (6, 100)], 10), vec![6, 4]);
    }

    #[test]
    fn initial_sizes_share_the_remainder() {
        let split = Split::horizontal(vec![
            pane(1).with_size(SplitLength::Cells(10)),
            pane(2),
            pane(3),
        ]);
        // 41 cells, 2 dividers, 39 shared: 10 fixed, 29 split 15/14.
        assert_eq!(split.sizes(41), vec![10, 15, 14]);
    }
}
