//! Accessibility events: the diff of successive trees and announcements.

use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use serde::Serialize;

use super::{AccessibilityTree, AccessibleNode, Checked, Live, Politeness, Role};

/// How many announcements a session keeps for review and replay.
pub const ANNOUNCEMENT_HISTORY: usize = 50;

/// The shortest interval between two announcements of one live node, on
/// the session clock.
pub const LIVE_COALESCE: Duration = Duration::from_millis(500);

/// The most events a consumer queues before dropping the oldest.
const EVENT_LIMIT: usize = 1024;

/// A message for assistive technology.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Announcement {
    /// The text to read.
    pub text: String,
    /// How urgently it interrupts.
    pub politeness: Politeness,
    /// The session clock in milliseconds when it was queued.
    pub time_ms: u64,
}

/// A change to the semantic tree, or an announcement.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum AccessibilityEvent {
    /// Focus moved to the node `id`, the focused component's node or its
    /// active descendant.
    Focus {
        /// The focused node's id.
        id: String,
        /// Its role.
        role: Role,
        /// Its accessible name.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// The name of a node changed.
    Name {
        /// The node's id.
        id: String,
        /// The previous name.
        from: Option<String>,
        /// The new name.
        to: Option<String>,
    },
    /// The value of a node changed. Progress bars report every tenth of
    /// their range and completion.
    Value {
        /// The node's id.
        id: String,
        /// The previous value text.
        from: Option<String>,
        /// The new value text.
        to: Option<String>,
    },
    /// One state of a node changed. `value` is the new state, `null` when
    /// it no longer applies.
    State {
        /// The node's id.
        id: String,
        /// The state's name, such as `"checked"`.
        state: &'static str,
        /// The new state.
        value: serde_json::Value,
    },
    /// A message to read.
    Announcement(Announcement),
}

/// The bounded announcement history, kept whether or not a consumer exists.
#[derive(Debug, Default)]
pub(crate) struct History {
    entries: VecDeque<Announcement>,
}

impl History {
    pub(crate) fn push(&mut self, announcement: Announcement) {
        if self.entries.len() == ANNOUNCEMENT_HISTORY {
            self.entries.pop_front();
        }
        self.entries.push_back(announcement);
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = &Announcement> {
        self.entries.iter()
    }
}

/// A pending announcement of one live node.
#[derive(Debug)]
struct LiveWindow {
    /// When the window closes and the latest text is announced.
    closes: Duration,
    text: String,
    politeness: Politeness,
}

/// The state kept while something consumes accessibility events: the last
/// tree, queued events and the coalescing windows of live nodes.
#[derive(Debug, Default)]
pub(crate) struct Consumer {
    previous: Option<AccessibilityTree>,
    events: VecDeque<AccessibilityEvent>,
    live: HashMap<String, LiveWindow>,
}

impl Consumer {
    fn queue(&mut self, event: AccessibilityEvent) {
        if self.events.len() == EVENT_LIMIT {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub(crate) fn announce(&mut self, announcement: Announcement) {
        self.queue(AccessibilityEvent::Announcement(announcement));
    }

    /// The tree of the last observed frame.
    #[cfg(feature = "web")]
    pub(crate) const fn latest(&self) -> Option<&AccessibilityTree> {
        self.previous.as_ref()
    }

    /// Keep `tree` as the base of the next comparison without comparing it,
    /// and drop the live windows of the previous screen.
    pub(crate) fn reset(&mut self, tree: AccessibilityTree) {
        self.previous = Some(tree);
        self.live.clear();
    }

    pub(crate) fn next(&mut self) -> Option<AccessibilityEvent> {
        self.events.pop_front()
    }

    /// Announce live windows that have closed by `now`.
    pub(crate) fn flush(&mut self, now: Duration, history: &mut History) {
        let mut closed: Vec<_> = self
            .live
            .iter()
            .filter(|(_, window)| window.closes <= now)
            .map(|(id, window)| (window.closes, id.clone()))
            .collect();
        closed.sort();
        for (_, id) in closed {
            let window = self.live.remove(&id).expect("closed window exists");
            let announcement = Announcement {
                text: window.text,
                politeness: window.politeness,
                time_ms: millis(now),
            };
            history.push(announcement.clone());
            self.announce(announcement);
        }
    }

    /// Compare `tree` with the previous tree, queue the differences and keep
    /// `tree` for the next comparison.
    pub(crate) fn observe(
        &mut self,
        tree: AccessibilityTree,
        now: Duration,
        history: &mut History,
    ) {
        self.flush(now, history);
        let Some(previous) = self.previous.take() else {
            self.previous = Some(tree);
            return;
        };
        if previous.active != tree.active
            && let Some(node) = tree.active.as_deref().and_then(|id| tree.node(id))
        {
            self.queue(AccessibilityEvent::Focus {
                id: node.id.clone(),
                role: node.role,
                name: node.name.clone(),
            });
        }
        let before: HashMap<&str, &AccessibleNode> = previous
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        for node in &tree.nodes {
            let Some(old) = before.get(node.id.as_str()) else {
                continue;
            };
            self.compare(old, node, now);
        }
        self.previous = Some(tree);
    }

    fn compare(&mut self, old: &AccessibleNode, new: &AccessibleNode, now: Duration) {
        let mut live_text = None;
        if old.name != new.name {
            self.queue(AccessibilityEvent::Name {
                id: new.id.clone(),
                from: old.name.clone(),
                to: new.name.clone(),
            });
            live_text = new.name.clone();
        }
        let (from, to) = (old.value_text(), new.value_text());
        if from != to && value_reported(old, new) {
            self.queue(AccessibilityEvent::Value {
                id: new.id.clone(),
                from,
                to: to.clone(),
            });
            live_text = to.or(live_text);
        }
        let (a, b) = (&old.states, &new.states);
        let changes = [
            ("disabled", json_bool(a.disabled), json_bool(b.disabled)),
            ("selected", json_option(a.selected), json_option(b.selected)),
            ("expanded", json_option(a.expanded), json_option(b.expanded)),
            ("checked", json_checked(a.checked), json_checked(b.checked)),
            ("pressed", json_option(a.pressed), json_option(b.pressed)),
            ("read_only", json_bool(a.read_only), json_bool(b.read_only)),
            ("required", json_bool(a.required), json_bool(b.required)),
            ("invalid", json_bool(a.invalid), json_bool(b.invalid)),
            ("busy", json_bool(a.busy), json_bool(b.busy)),
        ];
        for (state, before, after) in changes {
            if before != after {
                self.queue(AccessibilityEvent::State {
                    id: new.id.clone(),
                    state,
                    value: after,
                });
            }
        }
        let politeness = match new.live {
            Live::Off => return,
            Live::Polite => Politeness::Polite,
            Live::Assertive => Politeness::Assertive,
        };
        if let Some(text) = live_text.filter(|text| !text.is_empty()) {
            let window = self
                .live
                .entry(new.id.clone())
                .or_insert_with(|| LiveWindow {
                    closes: now.saturating_add(LIVE_COALESCE),
                    text: String::new(),
                    politeness,
                });
            window.text = text;
            window.politeness = politeness;
        }
    }
}

/// Whether a value change is reported: progress bars report only when the
/// value crosses a tenth of its range or completes.
fn value_reported(old: &AccessibleNode, new: &AccessibleNode) -> bool {
    if new.role != Role::Progressbar {
        return true;
    }
    let step = |node: &AccessibleNode| {
        let value = node.value.as_ref()?;
        let (now, min, max) = (value.now?, value.min.unwrap_or(0.0), value.max?);
        if max <= min {
            return None;
        }
        let fraction = ((now - min) / (max - min)).clamp(0.0, 1.0);
        Some((fraction * 10.0).floor() as i64)
    };
    step(old) != step(new)
}

fn json_bool(value: bool) -> serde_json::Value {
    serde_json::Value::Bool(value)
}

fn json_option(value: Option<bool>) -> serde_json::Value {
    value.map_or(serde_json::Value::Null, serde_json::Value::Bool)
}

fn json_checked(value: Option<Checked>) -> serde_json::Value {
    value.map_or(serde_json::Value::Null, |checked| {
        serde_json::to_value(checked).expect("checked state serializes")
    })
}

pub(crate) fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}
