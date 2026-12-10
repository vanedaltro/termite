//! Clock-driven transitions for visual and geometric values.

use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use crate::{Error, Session};

/// Identifies a transition within its session.
///
/// The application chooses the number: the same id ties
/// [`Session::start_transition`] to the [`Node::animated`](crate::Node::animated)
/// wrappers it drives. The methods that take one accept a plain `u64` too.
///
/// ```
/// use termite::TransitionId;
///
/// let fade = TransitionId::new(3);
/// assert_eq!(fade.get(), 3);
/// assert_eq!(TransitionId::from(3), fade);
/// ```
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(transparent)]
pub struct TransitionId(u64);

impl TransitionId {
    /// The transition with number `id`, as the scene protocol names it.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// The id's number.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl From<u64> for TransitionId {
    fn from(id: u64) -> Self {
        Self(id)
    }
}

impl std::fmt::Display for TransitionId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A value a transition moves through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionValue {
    /// A number, such as an offset or a size in cells.
    Number(i32),
    /// An offset in cells.
    Position {
        /// Columns to the right.
        x: i32,
        /// Rows down.
        y: i32,
    },
    /// An RGB color.
    Rgb {
        /// The red channel.
        red: u8,
        /// The green channel.
        green: u8,
        /// The blue channel.
        blue: u8,
    },
}

/// How long a transition takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotionTiming {
    /// A fixed duration.
    Duration(Duration),
    /// Units per second, using the largest component change.
    Speed(f64),
}

/// How a transition's progress follows time.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    /// Constant speed.
    #[default]
    Linear,
    /// Slow start.
    EaseIn,
    /// Slow end.
    EaseOut,
    /// Slow start and end.
    EaseInOut,
}

impl Easing {
    pub(crate) fn apply(self, fraction: f64) -> f64 {
        match self {
            Self::Linear => fraction,
            Self::EaseIn => fraction * fraction,
            Self::EaseOut => fraction * (2.0 - fraction),
            Self::EaseInOut => fraction * fraction * (3.0 - 2.0 * fraction),
        }
    }
}

/// A transition from one value to another of the same kind.
///
/// ```
/// use std::time::Duration;
/// use termite::{Easing, Motion, MotionTiming, MotionValue, Session, Size, Theme};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = Session::headless(Size::new(10, 2), Theme::default())?;
/// let motion = Motion {
///     from: MotionValue::Number(0),
///     to: MotionValue::Number(8),
///     timing: MotionTiming::Duration(Duration::from_millis(200)),
///     delay: Duration::ZERO,
///     easing: Easing::Linear,
/// };
/// session.start_transition(1, motion)?;
/// assert_eq!(session.transition_value(1)?, Some(MotionValue::Number(0)));
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// The starting value.
    pub from: MotionValue,
    /// The final value.
    pub to: MotionValue,
    /// The duration or speed.
    pub timing: MotionTiming,
    /// The wait before the transition starts.
    pub delay: Duration,
    /// The easing curve.
    pub easing: Easing,
}

/// A transition finished or was cancelled.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum MotionEvent {
    /// The transition reached its final value.
    Completed {
        /// The transition.
        id: TransitionId,
        /// Its final value.
        value: MotionValue,
    },
    /// The transition was cancelled before it finished.
    Cancelled {
        /// The transition.
        id: TransitionId,
        /// Its value when it stopped.
        value: MotionValue,
    },
}

/// A rendered property driven by a transition sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionProperty {
    /// Offset the child's position by a [`MotionValue::Position`].
    Position,
    /// Offset the child's column by a [`MotionValue::Number`].
    X,
    /// Offset the child's row by a [`MotionValue::Number`].
    Y,
    /// Set the child's width from a [`MotionValue::Number`].
    Width,
    /// Set the child's height from a [`MotionValue::Number`].
    Height,
    /// Set the child's foreground from a [`MotionValue::Rgb`].
    Foreground,
    /// Set the child's background from a [`MotionValue::Rgb`].
    Background,
}

impl MotionProperty {
    pub(crate) fn bounds(self, mut bounds: crate::Rect, value: Option<MotionValue>) -> crate::Rect {
        match (self, value) {
            (Self::Position, Some(MotionValue::Position { x, y })) => {
                bounds.x = bounds.x.saturating_add(x);
                bounds.y = bounds.y.saturating_add(y);
            }
            (Self::X, Some(MotionValue::Number(x))) => bounds.x = bounds.x.saturating_add(x),
            (Self::Y, Some(MotionValue::Number(y))) => bounds.y = bounds.y.saturating_add(y),
            (Self::Width, Some(MotionValue::Number(width))) => {
                bounds.width = width.clamp(0, i32::from(u16::MAX)) as u16;
            }
            (Self::Height, Some(MotionValue::Number(height))) => {
                bounds.height = height.clamp(0, i32::from(u16::MAX)) as u16;
            }
            _ => {}
        }
        bounds
    }

    pub(crate) fn style(
        self,
        mut style: crate::TextStyle,
        value: Option<MotionValue>,
    ) -> crate::TextStyle {
        if let Some(MotionValue::Rgb { red, green, blue }) = value {
            let color = Some(crate::Color::Rgb(red, green, blue));
            match self {
                Self::Foreground => style.foreground = color,
                Self::Background => style.background = color,
                _ => {}
            }
        }
        style
    }
}

struct Transition {
    from: MotionValue,
    to: MotionValue,
    starts_at: Duration,
    duration: Duration,
    easing: Easing,
}

impl Transition {
    fn sample(&self, now: Duration) -> MotionValue {
        if now < self.starts_at {
            return self.from;
        }
        let elapsed = now - self.starts_at;
        if elapsed >= self.duration {
            return self.to;
        }
        let fraction = elapsed.as_secs_f64() / self.duration.as_secs_f64();
        self.from.interpolate(self.to, self.easing.apply(fraction))
    }

    fn finished(&self, now: Duration) -> bool {
        now >= self.starts_at && now - self.starts_at >= self.duration
    }
}

impl MotionValue {
    fn distance(self, other: Self) -> Option<u32> {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => Some(a.abs_diff(b)),
            (Self::Position { x: ax, y: ay }, Self::Position { x: bx, y: by }) => {
                Some(ax.abs_diff(bx).max(ay.abs_diff(by)))
            }
            (
                Self::Rgb {
                    red: ar,
                    green: ag,
                    blue: ab,
                },
                Self::Rgb {
                    red: br,
                    green: bg,
                    blue: bb,
                },
            ) => Some(u32::from(
                ar.abs_diff(br).max(ag.abs_diff(bg)).max(ab.abs_diff(bb)),
            )),
            _ => None,
        }
    }

    fn interpolate(self, other: Self, fraction: f64) -> Self {
        let blend = |a, b| (f64::from(a) + (f64::from(b) - f64::from(a)) * fraction).round() as i32;
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => Self::Number(blend(a, b)),
            (Self::Position { x: ax, y: ay }, Self::Position { x: bx, y: by }) => Self::Position {
                x: blend(ax, bx),
                y: blend(ay, by),
            },
            (
                Self::Rgb {
                    red: ar,
                    green: ag,
                    blue: ab,
                },
                Self::Rgb {
                    red: br,
                    green: bg,
                    blue: bb,
                },
            ) => Self::Rgb {
                red: blend(ar.into(), br.into()) as u8,
                green: blend(ag.into(), bg.into()) as u8,
                blue: blend(ab.into(), bb.into()) as u8,
            },
            _ => self,
        }
    }
}

#[derive(Default)]
pub(crate) struct Timeline {
    active: BTreeMap<TransitionId, Transition>,
    values: BTreeMap<TransitionId, MotionValue>,
    events: VecDeque<MotionEvent>,
    pub(crate) reduced_motion: bool,
    /// Session time of the last focus change or editor input, from which a
    /// blinking caret counts its visible and hidden phases.
    pub(crate) caret_epoch: Duration,
}

impl Timeline {
    pub(crate) fn settle(&mut self, now: Duration) -> bool {
        let before = self.active.len();
        self.active.retain(|&id, transition| {
            if self.reduced_motion || transition.finished(now) {
                let value = transition.to;
                self.values.insert(id, value);
                self.events.push_back(MotionEvent::Completed { id, value });
                false
            } else {
                true
            }
        });
        self.active.len() != before
    }

    pub(crate) fn active(&self) -> bool {
        !self.active.is_empty()
    }

    fn start(&mut self, id: TransitionId, motion: Motion, now: Duration) -> Result<(), Error> {
        // Replacement starts from the currently rendered value, including during a delay.
        let from = self
            .active
            .get(&id)
            .map_or(motion.from, |transition| transition.sample(now));
        let distance = from.distance(motion.to).ok_or(Error::InvalidMotion)?;
        let duration = match motion.timing {
            MotionTiming::Duration(duration) => duration,
            MotionTiming::Speed(speed) if speed.is_finite() && speed > 0.0 => {
                Duration::try_from_secs_f64(f64::from(distance) / speed)
                    .map_err(|_| Error::InvalidMotion)?
            }
            MotionTiming::Speed(_) => return Err(Error::InvalidMotion),
        };
        let starts_at = now.checked_add(motion.delay).ok_or(Error::InvalidMotion)?;

        self.settle(now);
        self.cancel(id, now);
        self.active.insert(
            id,
            Transition {
                from,
                to: motion.to,
                starts_at,
                duration,
                easing: motion.easing,
            },
        );
        self.settle(now);
        Ok(())
    }

    fn cancel(&mut self, id: TransitionId, now: Duration) -> bool {
        if let Some(transition) = self.active.remove(&id) {
            let value = transition.sample(now);
            self.values.insert(id, value);
            self.events.push_back(MotionEvent::Cancelled { id, value });
            true
        } else {
            false
        }
    }

    pub(crate) fn value(&self, id: TransitionId, now: Duration) -> Option<MotionValue> {
        self.active
            .get(&id)
            .map(|transition| transition.sample(now))
            .or_else(|| self.values.get(&id).copied())
    }
}

impl Session {
    /// Start or interrupt a transition on the same clock used by timers.
    pub fn start_transition(
        &mut self,
        id: impl Into<TransitionId>,
        motion: Motion,
    ) -> Result<(), Error> {
        let id = id.into();
        self.ensure_open()?;
        self.timeline.start(id, motion, self.scheduler.now())?;
        self.invalidate(crate::Invalidation::Layout);
        Ok(())
    }

    /// The transition's current value, or its last value after it finished. `None` for an unknown id.
    pub fn transition_value(
        &mut self,
        id: impl Into<TransitionId>,
    ) -> Result<Option<MotionValue>, Error> {
        let id = id.into();
        self.ensure_open()?;
        let now = self.scheduler.now();
        if self.timeline.settle(now) {
            self.invalidate(crate::Invalidation::Layout);
        }
        Ok(self.timeline.value(id, now))
    }

    /// Cancel a running transition, keeping its current value. Returns whether one was running.
    pub fn cancel_transition(&mut self, id: impl Into<TransitionId>) -> Result<bool, Error> {
        let id = id.into();
        self.ensure_open()?;
        let now = self.scheduler.now();
        let settled = self.timeline.settle(now);
        let cancelled = self.timeline.cancel(id, now);
        if settled || cancelled {
            self.invalidate(crate::Invalidation::Layout);
        }
        Ok(cancelled)
    }

    /// Turn reduced motion on or off. While the screen-reader mode is active
    /// it stays on, and the requested setting applies when the mode ends.
    pub fn set_reduced_motion(&mut self, reduced: bool) -> Result<(), Error> {
        self.ensure_open()?;
        let reduced = match self.screen_reader.as_deref_mut() {
            Some(reader) => {
                reader.requested_reduced_motion = reduced;
                true
            }
            None => reduced,
        };
        if self.timeline.reduced_motion != reduced
            && self
                .frame
                .as_ref()
                .is_some_and(|frame| frame.chrome_measurements.loading)
        {
            // Loading indicators switch between their dots and static label.
            self.invalidate(crate::Invalidation::Paint);
        }
        self.timeline.reduced_motion = reduced;
        let now = self.scheduler.now();
        self.advance_scroll_motion(now, true);
        if self.timeline.settle(now) || self.styles.motion.active() {
            self.invalidate(crate::Invalidation::Layout);
        }
        self.advance_widget_motion(
            now,
            self.dirty != crate::Invalidation::Layout && !self.motion_layout_changed(now),
        );
        Ok(())
    }

    /// Whether reduced motion is on. Applications read it to slow or stop
    /// their own decorative animation, such as an indeterminate progress
    /// highlight or a ticker.
    pub fn reduced_motion(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.timeline.reduced_motion)
    }

    /// Read the next finished or cancelled transition, if any.
    pub fn poll_motion(&mut self) -> Result<Option<MotionEvent>, Error> {
        self.ensure_open()?;
        if self.timeline.settle(self.scheduler.now()) {
            self.invalidate(crate::Invalidation::Layout);
        }
        Ok(self.timeline.events.pop_front())
    }
}
