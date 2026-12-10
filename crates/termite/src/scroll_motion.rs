//! Aligned reveal placement and clock-driven scroll motion for mounted scroll owners.

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{ActionId, ComponentId, Easing, Error, Key, MotionTiming};

/// Where a reveal places its target within one axis of each enclosing viewport.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RevealPlacement {
    /// Move the least distance that brings the target into view.
    #[default]
    Nearest,
    /// Center the target. A target larger than the viewport keeps its leading edge visible.
    Center,
    /// Align the target's leading edge with the viewport's leading edge.
    Start,
}

/// Reveal placement for the horizontal and vertical axes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RevealAlignment {
    /// The horizontal placement.
    pub x: RevealPlacement,
    /// The vertical placement.
    pub y: RevealPlacement,
}

impl RevealAlignment {
    /// The placement used by `Session::reveal_component` and focus reveal.
    pub const NEAREST: Self = Self::uniform(RevealPlacement::Nearest);

    /// A placement of `x` horizontally and `y` vertically.
    pub const fn new(x: RevealPlacement, y: RevealPlacement) -> Self {
        Self { x, y }
    }

    /// The same placement on both axes.
    pub const fn uniform(placement: RevealPlacement) -> Self {
        Self::new(placement, placement)
    }

    /// Set the horizontal placement.
    pub const fn with_x(mut self, placement: RevealPlacement) -> Self {
        self.x = placement;
        self
    }

    /// Set the vertical placement.
    pub const fn with_y(mut self, placement: RevealPlacement) -> Self {
        self.y = placement;
        self
    }

    pub(crate) fn delta(self, viewport: crate::Rect, target: crate::Rect) -> (i32, i32) {
        (
            self.x
                .delta(viewport.x, viewport.right(), target.x, target.right()),
            self.y
                .delta(viewport.y, viewport.bottom(), target.y, target.bottom()),
        )
    }
}

impl RevealPlacement {
    fn delta(self, start: i32, end: i32, low: i32, high: i32) -> i32 {
        let (view, size) = (end - start, high - low);
        match self {
            Self::Nearest if low < start || size > view => low - start,
            Self::Nearest => (high - end).max(0),
            // An oversized target keeps its leading edge visible.
            Self::Start => low - start,
            Self::Center if size > view => low - start,
            Self::Center => low - start - (view - size) / 2,
        }
    }
}

/// Timing, easing and completion for an animated scroll.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollMotion {
    /// A fixed duration, or cells per second over the largest axis change.
    pub timing: MotionTiming,
    /// The easing curve.
    pub easing: Easing,
    /// Delivered once through `Session::poll_runtime` after every requested axis arrives.
    pub action: Option<ActionId>,
}

impl ScrollMotion {
    /// A scroll with `timing` and linear easing.
    pub fn new(timing: MotionTiming) -> Self {
        Self {
            timing,
            easing: Easing::default(),
            action: None,
        }
    }

    /// A scroll that takes `duration`.
    pub fn duration(duration: Duration) -> Self {
        Self::new(MotionTiming::Duration(duration))
    }

    /// A scroll at `cells_per_second` over the largest axis change.
    pub fn speed(cells_per_second: f64) -> Self {
        Self::new(MotionTiming::Speed(cells_per_second))
    }

    /// Set the easing curve.
    pub fn with_easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Report `action` when the scroll arrives.
    pub fn with_action(mut self, action: ActionId) -> Self {
        self.action = Some(action);
        self
    }

    pub(crate) fn duration_for(self, distance: u16) -> Result<Duration, Error> {
        match self.timing {
            MotionTiming::Duration(duration) => Ok(duration),
            MotionTiming::Speed(speed) if speed.is_finite() && speed > 0.0 => {
                Duration::try_from_secs_f64(f64::from(distance) / speed)
                    .map_err(|_| Error::InvalidMotion)
            }
            MotionTiming::Speed(_) => Err(Error::InvalidMotion),
        }
    }
}

/// Overflow policy and optional motion for programmatic scroll and reveal.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ScrollOptions {
    /// Move along axes locked by stylesheet overflow.
    pub force: bool,
    /// Move over time instead of immediately.
    pub motion: Option<ScrollMotion>,
}

impl ScrollOptions {
    /// An immediate scroll that respects stylesheet overflow, the same as
    /// `Default`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Move along axes locked by stylesheet overflow, or not.
    pub fn with_force(mut self, force: bool) -> Self {
        self.force = force;
        self
    }

    /// Scroll even when the target is already visible.
    pub fn forced(mut self) -> Self {
        self.force = true;
        self
    }

    /// Animate the scroll.
    pub fn with_motion(mut self, motion: ScrollMotion) -> Self {
        self.motion = Some(motion);
        self
    }
}

#[derive(Debug, Clone, Copy)]
struct AxisMotion {
    from: u16,
    to: u16,
    started: Duration,
    duration: Duration,
    easing: Easing,
    request: u64,
}

impl AxisMotion {
    fn sample(&self, now: Duration, reduced: bool) -> (u16, bool) {
        let elapsed = now.saturating_sub(self.started);
        if reduced || elapsed >= self.duration {
            return (self.to, true);
        }
        // Whole nanoseconds keep fractions such as 300/400 exact.
        let fraction = elapsed.as_nanos() as f64 / self.duration.as_nanos() as f64;
        let distance = f64::from(self.to) - f64::from(self.from);
        let value = f64::from(self.from) + distance * self.easing.apply(fraction);
        (value.round().clamp(0.0, f64::from(u16::MAX)) as u16, false)
    }
}

struct OwnerMotion {
    owner: ComponentId,
    axes: [Option<AxisMotion>; 2],
}

struct Request {
    owner: ComponentId,
    action: ActionId,
    remaining: usize,
}

/// Scroll motions bound to mounted owners, sampled on the session clock.
#[derive(Default)]
pub(crate) struct ScrollMotions {
    owners: BTreeMap<Key, OwnerMotion>,
    requests: BTreeMap<u64, Request>,
    next_request: u64,
    pub(crate) sampled: Option<Duration>,
    /// End anchors share the owners' lifetime, so unmounting drops them with motion.
    /// They are keyed by the whole mount, so screens reusing a key keep separate anchors.
    anchors: BTreeMap<(Key, u64), Anchor>,
}

fn mount(id: ComponentId) -> (Key, u64) {
    (id.key, id.generation)
}

#[derive(Clone, Copy)]
struct Anchor {
    owner: ComponentId,
    following: bool,
    /// A timed sample moved the offset before re-layout; judge it against the next extent.
    pending: bool,
}

pub(crate) struct ScrollSample {
    pub offsets: Vec<(Key, [Option<u16>; 2])>,
    pub completed: Vec<(ComponentId, ActionId)>,
}

impl ScrollMotions {
    pub(crate) fn is_empty(&self) -> bool {
        self.owners.is_empty()
    }

    pub(crate) fn has_anchors(&self) -> bool {
        !self.anchors.is_empty()
    }

    pub(crate) fn begin(&mut self, completion: Option<(ComponentId, ActionId)>) -> u64 {
        self.next_request += 1;
        if let Some((owner, action)) = completion {
            self.requests.insert(
                self.next_request,
                Request {
                    owner,
                    action,
                    remaining: 0,
                },
            );
        }
        self.next_request
    }

    /// Start one axis of a request, superseding any motion on that axis.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start_axis(
        &mut self,
        key: Key,
        owner: ComponentId,
        axis: usize,
        (from, to): (u16, u16),
        started: Duration,
        duration: Duration,
        easing: Easing,
        request: u64,
    ) {
        self.cancel_axes(key, [axis == 0, axis == 1]);
        let entry = self.owners.entry(key).or_insert(OwnerMotion {
            owner,
            axes: [None, None],
        });
        if entry.owner != owner {
            *entry = OwnerMotion {
                owner,
                axes: [None, None],
            };
        }
        entry.axes[axis] = Some(AxisMotion {
            from,
            to,
            started,
            duration,
            easing,
            request,
        });
        if let Some(request) = self.requests.get_mut(&request) {
            request.remaining += 1;
        }
    }

    /// Complete a request with no moving axes, returning its action.
    pub(crate) fn settle_request(&mut self, request: u64) -> Option<(ComponentId, ActionId)> {
        if self
            .requests
            .get(&request)
            .is_some_and(|request| request.remaining == 0)
        {
            self.requests
                .remove(&request)
                .map(|request| (request.owner, request.action))
        } else {
            None
        }
    }

    /// Stop the selected axes where they are. Their requests can no longer complete.
    pub(crate) fn cancel_axes(&mut self, key: Key, axes: [bool; 2]) {
        let Some(entry) = self.owners.get_mut(&key) else {
            return;
        };
        for (slot, cancel) in entry.axes.iter_mut().zip(axes) {
            if cancel && let Some(motion) = slot.take() {
                self.requests.remove(&motion.request);
            }
        }
        if entry.axes.iter().all(Option::is_none) {
            self.owners.remove(&key);
        }
    }

    pub(crate) fn unmount(&mut self, id: ComponentId) {
        if self
            .owners
            .get(&id.key)
            .is_some_and(|entry| entry.owner == id)
        {
            self.cancel_axes(id.key, [true, true]);
        }
        self.requests.retain(|_, request| request.owner != id);
        self.anchors.remove(&mount(id));
    }

    pub(crate) fn clear(&mut self) {
        self.owners.clear();
        self.requests.clear();
        self.anchors.clear();
    }

    /// Anchor an owner to its vertical end, following it until the offset leaves the end.
    pub(crate) fn anchor(&mut self, owner: ComponentId) {
        self.anchors.insert(
            mount(owner),
            Anchor {
                owner,
                following: true,
                pending: false,
            },
        );
    }

    pub(crate) fn release_anchor(&mut self, owner: ComponentId) {
        self.anchors.remove(&mount(owner));
    }

    pub(crate) fn anchor_state(&self, owner: ComponentId) -> Option<crate::ScrollAnchor> {
        self.anchors.get(&mount(owner)).map(|anchor| {
            if anchor.following {
                crate::ScrollAnchor::Following
            } else {
                crate::ScrollAnchor::Released
            }
        })
    }

    /// Anchored owners with whether they follow, or `None` while a sample awaits its end check.
    pub(crate) fn anchored_owners(&self) -> impl Iterator<Item = (ComponentId, Option<bool>)> + '_ {
        self.anchors
            .values()
            .map(|anchor| (anchor.owner, (!anchor.pending).then_some(anchor.following)))
    }

    /// Record whether an offset stored for an anchored owner rests at its vertical end.
    pub(crate) fn observe_anchor(&mut self, owner: ComponentId, at_end: bool) {
        if let Some(anchor) = self.anchors.get_mut(&mount(owner)) {
            anchor.following = at_end;
            anchor.pending = false;
        }
    }

    /// Defer the end check for an offset sampled before its region was re-arranged.
    pub(crate) fn defer_anchor(&mut self, owner: ComponentId) {
        if let Some(anchor) = self.anchors.get_mut(&mount(owner)) {
            anchor.pending = true;
        }
    }

    /// Keep destinations within a new extent.
    pub(crate) fn clamp(&mut self, key: Key, limits: [u16; 2]) {
        if let Some(entry) = self.owners.get_mut(&key) {
            for (slot, limit) in entry.axes.iter_mut().zip(limits) {
                if let Some(motion) = slot {
                    motion.to = motion.to.min(limit);
                    motion.from = motion.from.min(limit);
                }
            }
        }
    }

    /// Sample active axes of mounted owners and collect finished requests.
    pub(crate) fn sample(
        &mut self,
        now: Duration,
        reduced: bool,
        mounted: impl Fn(Key) -> Option<ComponentId>,
    ) -> ScrollSample {
        let mut offsets = Vec::new();
        let mut finished = Vec::new();
        self.owners.retain(|&key, entry| {
            // Owners on an inactive screen keep their motion until it returns or unmounts.
            if mounted(key) != Some(entry.owner) {
                return true;
            }
            let mut sampled = [None, None];
            for (slot, value) in entry.axes.iter_mut().zip(&mut sampled) {
                if let Some(motion) = *slot {
                    let (offset, done) = motion.sample(now, reduced);
                    *value = Some(offset);
                    if done {
                        *slot = None;
                        finished.push(motion.request);
                    }
                }
            }
            offsets.push((key, sampled));
            entry.axes.iter().any(Option::is_some)
        });
        let mut completed = Vec::new();
        for id in finished {
            if let Some(request) = self.requests.get_mut(&id) {
                request.remaining = request.remaining.saturating_sub(1);
                if request.remaining == 0 {
                    let request = self.requests.remove(&id).expect("request present");
                    completed.push((request.owner, request.action));
                }
            }
        }
        ScrollSample { offsets, completed }
    }
}
