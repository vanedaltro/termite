//! Stylesheet-triggered transitions on the session motion clock.
//!
//! The cascade stays stateless. A pass before each frame compares the winning
//! values of every mounted node with the values it saw last, starts motion
//! for properties named by the winning `transition` list, and stores the
//! sampled values that [`Styles::winners`](super::Styles) overlays on the raw
//! cascade while the frame is drawn.

use std::{collections::BTreeMap, time::Duration};

use super::{OffsetAmount, PaintColor, Priority, Property, Value};
use crate::Key;

/// One `property duration easing delay` entry of a transition list.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Entry {
    pub(super) property: Property,
    duration: Duration,
    easing: StyleEasing,
    delay: Duration,
}

/// The pinned stylesheet easing table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum StyleEasing {
    None,
    Round,
    Linear,
    InSine,
    InOutSine,
    OutSine,
    InQuad,
    InOutQuad,
    OutQuad,
    InCubic,
    InOutCubic,
    OutCubic,
    InQuart,
    InOutQuart,
    OutQuart,
    InQuint,
    InOutQuint,
    OutQuint,
    InExpo,
    InOutExpo,
    OutExpo,
    InCirc,
    InOutCirc,
    OutCirc,
    InBack,
    InOutBack,
    OutBack,
    InElastic,
    InOutElastic,
    OutElastic,
    InBounce,
    InOutBounce,
    OutBounce,
}

const EASING_NAMES: [(&str, StyleEasing); 33] = [
    ("none", StyleEasing::None),
    ("round", StyleEasing::Round),
    ("linear", StyleEasing::Linear),
    ("in_sine", StyleEasing::InSine),
    ("in_out_sine", StyleEasing::InOutSine),
    ("out_sine", StyleEasing::OutSine),
    ("in_quad", StyleEasing::InQuad),
    ("in_out_quad", StyleEasing::InOutQuad),
    ("out_quad", StyleEasing::OutQuad),
    ("in_cubic", StyleEasing::InCubic),
    ("in_out_cubic", StyleEasing::InOutCubic),
    ("out_cubic", StyleEasing::OutCubic),
    ("in_quart", StyleEasing::InQuart),
    ("in_out_quart", StyleEasing::InOutQuart),
    ("out_quart", StyleEasing::OutQuart),
    ("in_quint", StyleEasing::InQuint),
    ("in_out_quint", StyleEasing::InOutQuint),
    ("out_quint", StyleEasing::OutQuint),
    ("in_expo", StyleEasing::InExpo),
    ("in_out_expo", StyleEasing::InOutExpo),
    ("out_expo", StyleEasing::OutExpo),
    ("in_circ", StyleEasing::InCirc),
    ("in_out_circ", StyleEasing::InOutCirc),
    ("out_circ", StyleEasing::OutCirc),
    ("in_back", StyleEasing::InBack),
    ("in_out_back", StyleEasing::InOutBack),
    ("out_back", StyleEasing::OutBack),
    ("in_elastic", StyleEasing::InElastic),
    ("in_out_elastic", StyleEasing::InOutElastic),
    ("out_elastic", StyleEasing::OutElastic),
    ("in_bounce", StyleEasing::InBounce),
    ("in_out_bounce", StyleEasing::InOutBounce),
    ("out_bounce", StyleEasing::OutBounce),
];

impl StyleEasing {
    /// Accept the pinned underscore names and their hyphenated spellings.
    fn parse(name: &str) -> Option<Self> {
        let name = name.replace('-', "_");
        EASING_NAMES
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, easing)| *easing)
    }

    pub(super) fn apply(self, x: f64) -> f64 {
        use std::f64::consts::PI;
        fn out_bounce(x: f64) -> f64 {
            let (n, d) = (7.5625, 2.75);
            if x < 1.0 / d {
                n * x * x
            } else if x < 2.0 / d {
                let x = x - 1.5 / d;
                n * x * x + 0.75
            } else if x < 2.5 / d {
                let x = x - 2.25 / d;
                n * x * x + 0.9375
            } else {
                let x = x - 2.625 / d;
                n * x * x + 0.984375
            }
        }
        match self {
            Self::None => 1.0,
            Self::Round => {
                if x < 0.5 {
                    0.0
                } else {
                    1.0
                }
            }
            Self::Linear => x,
            Self::InSine => 1.0 - (x * PI / 2.0).cos(),
            Self::InOutSine => -((x * PI).cos() - 1.0) / 2.0,
            Self::OutSine => (x * PI / 2.0).sin(),
            Self::InQuad => x * x,
            Self::InOutQuad => {
                if x < 0.5 {
                    2.0 * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(2) / 2.0
                }
            }
            Self::OutQuad => 1.0 - (1.0 - x).powi(2),
            Self::InCubic => x.powi(3),
            Self::InOutCubic => {
                if x < 0.5 {
                    4.0 * x.powi(3)
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
                }
            }
            Self::OutCubic => 1.0 - (1.0 - x).powi(3),
            Self::InQuart => x.powi(4),
            Self::InOutQuart => {
                if x < 0.5 {
                    8.0 * x.powi(4)
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(4) / 2.0
                }
            }
            Self::OutQuart => 1.0 - (1.0 - x).powi(4),
            Self::InQuint => x.powi(5),
            Self::InOutQuint => {
                if x < 0.5 {
                    16.0 * x.powi(5)
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(5) / 2.0
                }
            }
            Self::OutQuint => 1.0 - (1.0 - x).powi(5),
            Self::InExpo => {
                if x == 0.0 {
                    0.0
                } else {
                    2f64.powf(10.0 * x - 10.0)
                }
            }
            Self::InOutExpo => {
                if 0.0 < x && x < 0.5 {
                    2f64.powf(20.0 * x - 10.0) / 2.0
                } else if (0.5..1.0).contains(&x) {
                    (2.0 - 2f64.powf(-20.0 * x + 10.0)) / 2.0
                } else {
                    x
                }
            }
            Self::OutExpo => {
                if x == 1.0 {
                    1.0
                } else {
                    1.0 - 2f64.powf(-10.0 * x)
                }
            }
            Self::InCirc => 1.0 - (1.0 - x * x).sqrt(),
            Self::InOutCirc => {
                if x < 0.5 {
                    (1.0 - (1.0 - (2.0 * x).powi(2)).sqrt()) / 2.0
                } else {
                    ((1.0 - (-2.0 * x + 2.0).powi(2)).sqrt() + 1.0) / 2.0
                }
            }
            Self::OutCirc => (1.0 - (x - 1.0).powi(2)).sqrt(),
            Self::InBack => 2.70158 * x.powi(3) - 1.70158 * x.powi(2),
            Self::InOutBack => {
                let c = 1.70158 * 1.525;
                if x < 0.5 {
                    (2.0 * x).powi(2) * ((c + 1.0) * 2.0 * x - c) / 2.0
                } else {
                    ((2.0 * x - 2.0).powi(2) * ((c + 1.0) * (x * 2.0 - 2.0) + c) + 2.0) / 2.0
                }
            }
            Self::OutBack => 1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2),
            Self::InElastic => {
                let c = 2.0 * PI / 3.0;
                if 0.0 < x && x < 1.0 {
                    -(2f64.powf(10.0 * x - 10.0)) * ((x * 10.0 - 10.75) * c).sin()
                } else {
                    x
                }
            }
            Self::InOutElastic => {
                let c = 2.0 * PI / 4.5;
                if 0.0 < x && x < 0.5 {
                    -(2f64.powf(20.0 * x - 10.0) * ((20.0 * x - 11.125) * c).sin()) / 2.0
                } else if (0.5..1.0).contains(&x) {
                    2f64.powf(-20.0 * x + 10.0) * ((20.0 * x - 11.125) * c).sin() / 2.0 + 1.0
                } else {
                    x
                }
            }
            Self::OutElastic => {
                let c = 2.0 * PI / 3.0;
                if 0.0 < x && x < 1.0 {
                    2f64.powf(-10.0 * x) * ((x * 10.0 - 0.75) * c).sin() + 1.0
                } else {
                    x
                }
            }
            Self::InBounce => 1.0 - out_bounce(1.0 - x),
            Self::InOutBounce => {
                if x < 0.5 {
                    (1.0 - out_bounce(1.0 - 2.0 * x)) / 2.0
                } else {
                    (1.0 + out_bounce(2.0 * x - 1.0)) / 2.0
                }
            }
            Self::OutBounce => out_bounce(x),
        }
    }
}

/// Seconds (`1s`, `0.5s`), milliseconds (`200ms`) or bare seconds (`1`).
fn parse_duration(text: &str) -> Option<Duration> {
    let (number, scale) = if let Some(number) = text.strip_suffix("ms") {
        (number, 0.001)
    } else if let Some(number) = text.strip_suffix('s') {
        (number, 1.0)
    } else {
        (text, 1.0)
    };
    if number.is_empty() || number.starts_with(['+', '-']) {
        return None;
    }
    let seconds = number.parse::<f64>().ok()? * scale;
    Duration::try_from_secs_f64(seconds).ok()
}

/// Parse a comma-separated transition list. `none` and `initial` clear it.
pub(super) fn parse(value: &str) -> Option<Value> {
    if matches!(value, "none" | "initial") {
        return Some(Value::Transitions(Vec::new()));
    }
    let mut entries: Vec<Entry> = Vec::new();
    for group in value.split(',') {
        let mut fields = group.split_ascii_whitespace();
        let properties = super::property_group(fields.next()?)?;
        let duration = fields
            .next()
            .map_or(Some(Duration::from_secs(1)), parse_duration)?;
        let easing = fields
            .next()
            .map_or(Some(StyleEasing::Linear), StyleEasing::parse)?;
        let delay = fields.next().map_or(Some(Duration::ZERO), parse_duration)?;
        if fields.next().is_some() {
            return None;
        }
        for property in properties {
            if property == Property::Transition {
                return None;
            }
            // The last entry for a repeated property wins.
            entries.retain(|entry| entry.property != property);
            entries.push(Entry {
                property,
                duration,
                easing,
                delay,
            });
        }
    }
    Some(Value::Transitions(entries))
}

#[derive(Clone)]
struct Active {
    from: Option<Value>,
    to: Option<Value>,
    priority: Priority,
    starts_at: Duration,
    duration: Duration,
    easing: StyleEasing,
}

impl Active {
    fn finished(&self, now: Duration) -> bool {
        now >= self.starts_at && now - self.starts_at >= self.duration
    }

    fn sample(&self, property: Property, now: Duration) -> Option<Value> {
        if now < self.starts_at {
            return self.from.clone();
        }
        let elapsed = now - self.starts_at;
        if elapsed >= self.duration {
            return self.to.clone();
        }
        let fraction = self
            .easing
            .apply(elapsed.as_secs_f64() / self.duration.as_secs_f64());
        // Discrete values keep the current value until the end of the interval.
        interpolate(property, self.from.as_ref(), self.to.as_ref(), fraction)
            .unwrap_or_else(|| self.from.clone())
    }
}

#[derive(Clone)]
struct NodeMotion {
    generation: u64,
    targets: BTreeMap<Property, (Option<Value>, Priority)>,
    active: BTreeMap<Property, Active>,
}

/// What the cascade resolved for one mounted node during a pass.
pub(super) struct Observed {
    pub(super) key: Key,
    pub(super) generation: u64,
    pub(super) entries: Vec<Entry>,
    pub(super) targets: Vec<(Property, Option<Value>, Priority)>,
}

#[derive(Default, Clone)]
pub(crate) struct StyleMotion {
    nodes: BTreeMap<Key, NodeMotion>,
    samples: BTreeMap<(Key, Property), (Priority, Option<Value>)>,
}

impl StyleMotion {
    pub(crate) fn active(&self) -> bool {
        self.nodes.values().any(|node| !node.active.is_empty())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.samples.is_empty()
    }

    pub(super) fn clear(&mut self) -> bool {
        let had_samples = !self.samples.is_empty();
        self.nodes.clear();
        self.samples.clear();
        had_samples
    }

    pub(super) fn sample(
        &self,
        key: Key,
        property: Property,
    ) -> Option<&(Priority, Option<Value>)> {
        self.samples.get(&(key, property))
    }

    pub(super) fn has_samples(&self) -> bool {
        !self.samples.is_empty()
    }

    /// Apply one pass of observations. Returns whether the sampled overlay changed.
    pub(super) fn sync(&mut self, observed: Vec<Observed>, now: Duration, reduced: bool) -> bool {
        let mut nodes = BTreeMap::new();
        for node in observed {
            let previous = self
                .nodes
                .remove(&node.key)
                .filter(|state| state.generation == node.generation);
            let targets: BTreeMap<_, _> = node
                .targets
                .into_iter()
                .map(|(property, value, priority)| (property, (value, priority)))
                .collect();
            let Some(mut state) = previous else {
                // Initial mount (or a new generation) uses the resolved value immediately.
                nodes.insert(
                    node.key,
                    NodeMotion {
                        generation: node.generation,
                        targets,
                        active: BTreeMap::new(),
                    },
                );
                continue;
            };
            let mut active = BTreeMap::new();
            for (&property, (target, priority)) in &targets {
                let entry = node.entries.iter().find(|entry| entry.property == property);
                let current = state.active.remove(&property);
                let Some(entry) = entry.filter(|_| !reduced) else {
                    // Without a winning entry the current target applies immediately.
                    continue;
                };
                let changed = state
                    .targets
                    .get(&property)
                    .is_none_or(|(old, _)| old != target);
                if changed {
                    let (from, from_priority) = match &current {
                        Some(motion) => (motion.sample(property, now), motion.priority),
                        None => state
                            .targets
                            .get(&property)
                            .cloned()
                            .unwrap_or((None, *priority)),
                    };
                    if from == *target {
                        continue;
                    }
                    let Some(starts_at) = now.checked_add(entry.delay) else {
                        continue;
                    };
                    active.insert(
                        property,
                        Active {
                            from,
                            to: target.clone(),
                            priority: if target.is_some() {
                                *priority
                            } else {
                                from_priority
                            },
                            starts_at,
                            duration: entry.duration,
                            easing: entry.easing,
                        },
                    );
                } else if let Some(motion) = current {
                    active.insert(property, motion);
                }
            }
            active.retain(|_, motion| !motion.finished(now));
            nodes.insert(
                node.key,
                NodeMotion {
                    generation: node.generation,
                    targets,
                    active,
                },
            );
        }
        // Nodes that were not observed have been unmounted.
        self.nodes = nodes;
        let mut samples = BTreeMap::new();
        for (&key, node) in &self.nodes {
            for (&property, motion) in &node.active {
                samples.insert(
                    (key, property),
                    (motion.priority, motion.sample(property, now)),
                );
            }
        }
        let changed = samples.len() != self.samples.len()
            || samples
                .iter()
                .any(|(slot, sample)| self.samples.get(slot) != Some(sample));
        self.samples = samples;
        changed
    }
}

fn blend(a: f64, b: f64, fraction: f64) -> f64 {
    a + (b - a) * fraction
}

fn channel(a: u8, b: u8, fraction: f64) -> u8 {
    blend(f64::from(a), f64::from(b), fraction)
        .trunc()
        .clamp(0.0, 255.0) as u8
}

/// Properties whose missing value is a transparent color rather than a default.
fn transparent_when_unset(property: Property) -> bool {
    matches!(
        property,
        Property::Background
            | Property::BackgroundTint
            | Property::Tint
            | Property::LinkBackground
            | Property::LinkBackgroundHover
    )
}

/// Properties whose lengths the parser keeps at or above zero.
fn is_dimension(property: Property) -> bool {
    matches!(
        property,
        Property::Width
            | Property::Height
            | Property::MinWidth
            | Property::MinHeight
            | Property::MaxWidth
            | Property::MaxHeight
    )
}

/// The continuous sample between two endpoints, or `None` for discrete values.
fn interpolate(
    property: Property,
    from: Option<&Value>,
    to: Option<&Value>,
    fraction: f64,
) -> Option<Option<Value>> {
    let unset_number = |value: Option<&Value>, other: Option<&Value>| -> Option<Value> {
        match value {
            Some(value) => Some(value.clone()),
            None => match property {
                Property::Opacity | Property::TextOpacity => Some(Value::Opacity(255)),
                property
                    if Property::PADDING.contains(&property)
                        || Property::MARGIN.contains(&property) =>
                {
                    Some(Value::Spacing(0))
                }
                Property::OffsetX | Property::OffsetY => match other {
                    Some(Value::Offset(amount)) => Some(Value::Offset(OffsetAmount {
                        value: 0.0,
                        ..*amount
                    })),
                    _ => None,
                },
                _ if transparent_when_unset(property) => match other {
                    Some(Value::Color(color)) => Some(Value::Color(PaintColor {
                        opacity: 0,
                        ..*color
                    })),
                    _ => None,
                },
                _ => None,
            },
        }
    };
    let from = unset_number(from, to)?;
    let to = unset_number(to, Some(&from))?;
    let value = match (&from, &to) {
        (Value::Opacity(a), Value::Opacity(b)) => Value::Opacity(channel(*a, *b, fraction)),
        (Value::Spacing(a), Value::Spacing(b)) => {
            let sample = blend(f64::from(*a), f64::from(*b), fraction).trunc();
            // Overshooting easings keep padding from leaving the box: the
            // sample never drops below zero unless an endpoint already does.
            let floor = if Property::PADDING.contains(&property) {
                f64::from((*a).min(*b).min(0))
            } else {
                f64::from(i16::MIN)
            };
            Value::Spacing(sample.clamp(floor, f64::from(i16::MAX)) as i16)
        }
        (Value::Cells(a), Value::Cells(b)) => {
            // Cell counts parsed as nonzero stay nonzero during motion.
            let floor = if property == Property::LinePad {
                1.0
            } else {
                0.0
            };
            Value::Cells(
                blend(f64::from(*a), f64::from(*b), fraction)
                    .trunc()
                    .clamp(floor, f64::from(u16::MAX)) as u16,
            )
        }
        (Value::Offset(a), Value::Offset(b)) if a.unit == b.unit => {
            let value = blend(a.value, b.value, fraction);
            Value::Offset(OffsetAmount {
                // Dimensions and their limits reject negative lengths, so an
                // overshooting easing stops at zero instead of wrapping.
                value: if is_dimension(property) {
                    value.max(0.0)
                } else {
                    value
                },
                unit: a.unit,
            })
        }
        (Value::Color(a), Value::Color(b)) if !a.automatic && !b.automatic => {
            let ([ar, ag, ab], [br, bg, bb]) = (a.color.rgb()?, b.color.rgb()?);
            Value::Color(PaintColor {
                color: crate::Color::Rgb(
                    channel(ar, br, fraction),
                    channel(ag, bg, fraction),
                    channel(ab, bb, fraction),
                ),
                opacity: channel(a.opacity, b.opacity, fraction),
                automatic: false,
            })
        }
        _ => return None,
    };
    Some(Some(value))
}
