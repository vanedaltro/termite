//! Clock-driven transitions for visual and geometric values.

use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use crate::{Error, Session};

pub type TransitionId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionValue {
    Number(i32),
    Position { x: i32, y: i32 },
    Rgb { red: u8, green: u8, blue: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotionTiming {
    Duration(Duration),
    /// Units per second, using the largest component change.
    Speed(f64),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Easing {
    fn apply(self, fraction: f64) -> f64 {
        match self {
            Self::Linear => fraction,
            Self::EaseIn => fraction * fraction,
            Self::EaseOut => fraction * (2.0 - fraction),
            Self::EaseInOut => fraction * fraction * (3.0 - 2.0 * fraction),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    pub from: MotionValue,
    pub to: MotionValue,
    pub timing: MotionTiming,
    pub delay: Duration,
    pub easing: Easing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MotionEvent {
    Completed {
        id: TransitionId,
        value: MotionValue,
    },
    Cancelled {
        id: TransitionId,
        value: MotionValue,
    },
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
    reduced_motion: bool,
}

impl Timeline {
    fn settle(&mut self, now: Duration) {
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

    fn value(&self, id: TransitionId, now: Duration) -> Option<MotionValue> {
        self.active
            .get(&id)
            .map(|transition| transition.sample(now))
            .or_else(|| self.values.get(&id).copied())
    }
}

impl Session {
    /// Start or interrupt a transition on the same clock used by timers.
    pub fn start_transition(&mut self, id: TransitionId, motion: Motion) -> Result<(), Error> {
        self.ensure_open()?;
        self.timeline.start(id, motion, self.scheduler.now())
    }

    pub fn transition_value(&mut self, id: TransitionId) -> Result<Option<MotionValue>, Error> {
        self.ensure_open()?;
        let now = self.scheduler.now();
        self.timeline.settle(now);
        Ok(self.timeline.value(id, now))
    }

    pub fn cancel_transition(&mut self, id: TransitionId) -> Result<bool, Error> {
        self.ensure_open()?;
        let now = self.scheduler.now();
        self.timeline.settle(now);
        Ok(self.timeline.cancel(id, now))
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) -> Result<(), Error> {
        self.ensure_open()?;
        self.timeline.reduced_motion = reduced;
        self.timeline.settle(self.scheduler.now());
        Ok(())
    }

    pub fn poll_motion(&mut self) -> Result<Option<MotionEvent>, Error> {
        self.ensure_open()?;
        self.timeline.settle(self.scheduler.now());
        Ok(self.timeline.events.pop_front())
    }
}
