//! Deferred and staged subtree mounting.
//!
//! A deferred node mounts after the first frame painted while it is pending.
//! A staged row or column mounts its children one at a time: the first after
//! the container's first frame and each later child on a later clock step at
//! least one interval after the previous one. Pending nodes are absent from
//! the active tree, so queries, focus, layout and input ignore them.

use std::{collections::VecDeque, time::Duration};

use crate::{
    ComponentKind, Error, Key, Lifecycle, Node, Session, ViewError, component::Components,
    view::Kind,
};

/// When a node mounts relative to its parent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MountMode {
    /// Mount with the parent.
    #[default]
    Immediate,
    /// Mount after the first frame painted without the node. Only children of
    /// rows and columns can be deferred.
    Deferred,
    /// Mount with the parent, but reveal this row's or column's children one
    /// at a time. The interval must be nonzero.
    Staged {
        /// The session time between successive reveals.
        interval: Duration,
    },
}

struct Pending {
    parent: Key,
    /// Authored siblings before this node, used to restore its position.
    preceding: Vec<Key>,
    node: Node,
    staged: bool,
}

struct Stage {
    container: Key,
    generation: Option<u64>,
    interval: Duration,
    last: Option<Duration>,
}

/// The pending nodes of one screen.
#[derive(Default)]
pub(crate) struct DeferredMounts {
    pending: Vec<Pending>,
    stages: Vec<Stage>,
    /// A frame was painted while nodes were pending.
    pub(crate) painted: bool,
}

/// Mount lifecycle reported after a deferred or staged release.
#[derive(Default)]
pub(crate) struct MountEvents {
    ready: VecDeque<Lifecycle>,
}

impl MountEvents {
    pub(crate) fn clear(&mut self) {
        self.ready.clear();
    }
}

impl Node {
    /// Mount this node after the first frame painted without it. Only a
    /// child of a row or column can be deferred.
    pub fn deferred(self) -> Self {
        self.with_mount(MountMode::Deferred)
    }

    /// Reveal this row's or column's children one at a time, with at least
    /// `interval` of session time between successive mounts.
    pub fn staged(self, interval: Duration) -> Self {
        self.with_mount(MountMode::Staged { interval })
    }

    /// Set how the node mounts.
    pub fn with_mount(mut self, mode: MountMode) -> Self {
        self.mount = mode;
        self
    }

    /// Reject a stage outside a row or column, a zero interval, and a
    /// deferred child outside a row or column.
    pub(crate) fn validate_mount(&self) -> Result<(), ViewError> {
        let sequence = matches!(self.kind, Kind::Row(_) | Kind::Column(_));
        if let MountMode::Staged { interval } = self.mount
            && (interval.is_zero() || !sequence)
        {
            return Err(ViewError::UnsupportedProperty(self.key));
        }
        let mut misplaced = None;
        if !sequence {
            self.visit_children(|child| {
                if child.mount == MountMode::Deferred {
                    misplaced.get_or_insert(child.key);
                }
            });
        }
        misplaced.map_or(Ok(()), |key| Err(ViewError::UnsupportedProperty(key)))
    }
}

fn child_nodes_mut(node: &mut Node) -> Vec<&mut Node> {
    match &mut node.kind {
        Kind::Row(children) | Kind::Column(children) => children.iter_mut().collect(),
        Kind::Grid(grid) => grid
            .children
            .iter_mut()
            .map(|item| &mut item.node)
            .collect(),
        Kind::Dock { docks, content } => docks
            .iter_mut()
            .map(|dock| &mut dock.node)
            .chain(std::iter::once(&mut **content))
            .collect(),
        Kind::Layers { base, overlays } => std::iter::once(&mut **base)
            .chain(overlays.iter_mut().map(|layer| &mut layer.node))
            .collect(),
        Kind::Scroll { content, .. } => vec![&mut **content],
        Kind::Animated { child, .. } => vec![&mut **child],
        Kind::Panes(panes) => panes.items.iter_mut().map(|pane| &mut pane.node).collect(),
        Kind::Split(split) => split.panes.iter_mut().map(|pane| &mut pane.node).collect(),
        _ => Vec::new(),
    }
}

/// Remove nodes that are not mounted yet from a validated tree.
fn strip(
    node: &mut Node,
    mounted: &impl Fn(Key, ComponentKind) -> bool,
    pending: &mut Vec<Pending>,
    stages: &mut Vec<Stage>,
) {
    let staged = match node.mount {
        MountMode::Staged { interval } => Some(interval),
        _ => None,
    };
    let parent = node.key;
    if let Kind::Row(children) | Kind::Column(children) = &mut node.kind {
        let mut preceding = Vec::new();
        let mut kept = Vec::with_capacity(children.len());
        let mut staged_children = false;
        for child in children.drain(..) {
            let key = child.key;
            let delayed = staged.is_some() || child.mount == MountMode::Deferred;
            if delayed && !mounted(key, child.component_kind()) {
                staged_children |= staged.is_some();
                pending.push(Pending {
                    parent,
                    preceding: preceding.clone(),
                    node: child,
                    staged: staged.is_some(),
                });
            } else {
                kept.push(child);
            }
            preceding.push(key);
        }
        *children = kept;
        if let (true, Some(interval)) = (staged_children, staged) {
            stages.push(Stage {
                container: parent,
                generation: None,
                interval,
                last: None,
            });
        }
    }
    for child in child_nodes_mut(node) {
        strip(child, mounted, pending, stages);
    }
}

/// Insert a released node after its nearest present authored sibling.
fn splice(root: &mut Node, item: Pending) {
    let Some(parent) = root.find_mut(item.parent) else {
        return;
    };
    if let Kind::Row(children) | Kind::Column(children) = &mut parent.kind {
        let index = children
            .iter()
            .rposition(|child| item.preceding.contains(&child.key))
            .map_or(0, |index| index + 1);
        children.insert(index, item.node);
    }
}

impl DeferredMounts {
    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Strip the root's pending nodes. The components are those mounted
    /// before the submission.
    pub(crate) fn strip(root: &mut Node, components: &Components) -> Self {
        let mut deferred = Self::default();
        strip(
            root,
            &|key, kind| components.get(key).is_some_and(|node| node.kind == kind),
            &mut deferred.pending,
            &mut deferred.stages,
        );
        deferred
    }

    /// Adopt newly stripped nodes, keeping the timing of stages whose
    /// container stayed mounted with the same generation.
    pub(crate) fn adopt(&mut self, mut next: Self, components: &Components) {
        for stage in &mut next.stages {
            let generation = components
                .get(stage.container)
                .map(|node| node.id.generation);
            stage.generation = generation;
            if let Some(previous) = self
                .stages
                .iter()
                .find(|old| old.container == stage.container && old.generation == generation)
            {
                stage.last = previous.last;
            }
        }
        *self = next;
    }

    fn merge(&mut self, released: Self, components: &Components) {
        self.pending.extend(released.pending);
        for mut stage in released.stages {
            stage.generation = components
                .get(stage.container)
                .map(|node| node.id.generation);
            self.stages.push(stage);
        }
    }

    /// Take the nodes to mount now. A frame releases every deferred node and
    /// the first child of each stage; any step releases a stage's next child
    /// once its interval has elapsed.
    fn take_due(&mut self, now: Duration, painted: bool, components: &Components) -> Vec<Pending> {
        let mut due = Vec::new();
        if painted {
            let mut index = 0;
            while index < self.pending.len() {
                if self.pending[index].staged {
                    index += 1;
                } else {
                    due.push(self.pending.remove(index));
                }
            }
        }
        self.stages.retain(|stage| {
            components
                .get(stage.container)
                .map(|node| node.id.generation)
                == stage.generation
        });
        for stage in &mut self.stages {
            let ready = match stage.last {
                None => painted,
                Some(last) => last.checked_add(stage.interval).is_some_and(|at| now >= at),
            };
            if !ready {
                continue;
            }
            if let Some(index) = self
                .pending
                .iter()
                .position(|item| item.staged && item.parent == stage.container)
            {
                due.push(self.pending.remove(index));
                stage.last = Some(now);
            }
        }
        let pending = &self.pending;
        self.stages.retain(|stage| {
            pending
                .iter()
                .any(|item| item.staged && item.parent == stage.container)
        });
        due
    }
}

impl Session {
    /// Keys of nodes waiting for a deferred or staged mount on the active
    /// screen, in authored order of discovery.
    pub fn pending_mounts(&self) -> Result<Vec<Key>, Error> {
        self.ensure_open()?;
        Ok(self
            .deferred
            .pending
            .iter()
            .map(|item| item.node.key)
            .collect())
    }

    /// Lifecycle changes from deferred and staged mounts since the last call.
    pub fn poll_deferred_mounts(&mut self) -> Result<Vec<Lifecycle>, Error> {
        self.ensure_open()?;
        Ok(self.mount_events.ready.drain(..).collect())
    }

    /// Mount the pending nodes that are due after a frame or clock step.
    pub(crate) fn release_deferred_mounts(&mut self, painted: bool) -> Result<(), Error> {
        if self.deferred.is_empty() {
            return Ok(());
        }
        let now = self.scheduler.now();
        let due = self.deferred.take_due(now, painted, &self.components);
        if due.is_empty() {
            return Ok(());
        }
        let Some(mut root) = self.root.clone() else {
            return Ok(());
        };
        let mut released = DeferredMounts::default();
        for mut item in due {
            // Nothing below a released node is mounted yet.
            strip(
                &mut item.node,
                &|_, _| false,
                &mut released.pending,
                &mut released.stages,
            );
            splice(&mut root, item);
        }
        let validated = root.validate().map_err(Error::InvalidView)?;
        let changes = self.install_root(root, validated)?;
        self.deferred.merge(released, &self.components);
        self.mount_events.ready.extend(changes);
        Ok(())
    }
}
