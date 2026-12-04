//! Loading indicators and component covers.

use std::{collections::HashMap, time::Duration};

use crate::{
    Color, ComponentId, Error, Invalidation, Key, Node, RichText, Session, TextSpan, TextStyle,
    ViewError, Widget, view::Kind,
};

/// What a loading component displays over its allocated rectangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadingCover {
    /// The standalone loading indicator: animated dots, or a static label
    /// under reduced motion.
    Indicator,
    /// A caller-supplied visual subtree. It is laid out in the covered box and
    /// never receives input. Interactive widgets, scroll regions, panes,
    /// buttons, headers, footers and nested loading state are rejected.
    Custom(Box<Node>),
}

/// The label shown instead of the dots under reduced motion.
pub(crate) const STATIC_LABEL: &str = "Loading...";
/// How long each animation phase lasts on the session clock.
pub(crate) const PHASE: Duration = Duration::from_millis(250);
const DOTS: u64 = 5;

/// The session-clock phase that indicators paint at `now`.
pub(crate) fn phase(now: Duration) -> u64 {
    (now.as_millis() / PHASE.as_millis()) as u64
}

/// The indicator text for a phase, or the static label under reduced motion.
/// The leading dot is bold and accented, the one behind it is accented, and
/// the remaining dots are dimmed.
pub(crate) fn indicator_text(now: Duration, reduced_motion: bool) -> RichText {
    let spans = if reduced_motion {
        vec![TextSpan::plain(STATIC_LABEL)]
    } else {
        let head = phase(now) % DOTS;
        let mut spans = Vec::new();
        for dot in 0..DOTS {
            let style = match (head + DOTS - dot) % DOTS {
                0 => TextStyle {
                    foreground: Some(Color::Cyan),
                    bold: Some(true),
                    ..TextStyle::default()
                },
                1 => TextStyle {
                    foreground: Some(Color::Cyan),
                    ..TextStyle::default()
                },
                _ => TextStyle {
                    foreground: Some(Color::Indexed(8)),
                    ..TextStyle::default()
                },
            };
            if dot > 0 {
                spans.push(TextSpan::plain(" "));
            }
            spans.push(TextSpan::plain("●").styled(style));
        }
        spans
    };
    RichText {
        spans,
        overflow: crate::TextOverflow::Clip,
        rows: Some(1),
        ..RichText::default()
    }
}

/// Reject a custom cover that could take input or nest loading state.
pub(crate) fn validate_cover(cover: &Node) -> Result<(), ViewError> {
    fn visual(node: &Node) -> Result<(), ViewError> {
        let allowed = match &node.kind {
            Kind::Widget(Widget::Chart(_)) | Kind::MarkedChart { .. } => true,
            Kind::Widget(_)
            | Kind::Panes(_)
            | Kind::Split(_)
            | Kind::Header(_)
            | Kind::Footer(_)
            | Kind::Scroll { .. }
            | Kind::Button { .. } => false,
            _ => true,
        };
        if !allowed || node.loading.is_some() || node.text_selection {
            return Err(ViewError::InvalidWidget(node.key));
        }
        let mut result = Ok(());
        node.visit_children(|child| {
            if result.is_ok() {
                result = visual(child);
            }
        });
        result
    }
    cover.validate()?;
    visual(cover)
}

/// Loading covers of the components mounted on one screen.
#[derive(Debug, Default, Clone)]
pub(crate) struct LoadingCovers(HashMap<Key, (ComponentId, LoadingCover)>);

impl LoadingCovers {
    pub(crate) fn cover(&self, key: Key) -> Option<&LoadingCover> {
        self.0.get(&key).map(|(_, cover)| cover)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn covers(&self, id: ComponentId) -> bool {
        self.0.get(&id.key).is_some_and(|(owner, _)| *owner == id)
    }

    /// Drop the cover of an unmounted generation.
    pub(crate) fn unmount(&mut self, id: ComponentId) {
        if self.covers(id) {
            self.0.remove(&id.key);
        }
    }
}

impl Session {
    /// Cover a mounted component with a loading cover, or clear it with `None`.
    ///
    /// The cover takes the component's allocated rectangle, clipped like the
    /// component, while the component and its siblings keep their layout.
    /// Covered descendants stay mounted and keep their state, but leave the
    /// focus order and receive no pointer or keyboard input. The state belongs
    /// to the current mounted generation. A custom cover is validated before
    /// anything changes. Returns whether the state changed.
    pub fn set_loading(&mut self, key: Key, cover: Option<LoadingCover>) -> Result<bool, Error> {
        self.ensure_open()?;
        let component = self
            .component(key)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        if let Some(LoadingCover::Custom(node)) = &cover {
            validate_cover(node).map_err(Error::InvalidView)?;
        }
        let changed = match cover {
            Some(cover) => {
                let entry = (component.id, cover);
                if self.loading.0.get(&key) == Some(&entry) {
                    false
                } else {
                    self.loading.0.insert(key, entry);
                    true
                }
            }
            None => self.loading.0.remove(&key).is_some(),
        };
        if changed {
            self.invalidate(Invalidation::Layout);
            self.reconcile_covered_input();
        }
        Ok(changed)
    }

    /// Whether a mounted component is behind its own loading cover.
    pub fn loading(&self, key: Key) -> Result<bool, Error> {
        self.ensure_open()?;
        let component = self
            .component(key)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        Ok(self.loading.covers(component.id))
    }

    /// Apply the initial loading state of newly mounted generations.
    pub(crate) fn mount_loading(&mut self, changes: &[crate::Lifecycle]) {
        for change in changes {
            if let crate::Lifecycle::Mounted(component) = change
                && let Some(cover) = self
                    .root
                    .as_ref()
                    .and_then(|root| root.find(component.id.key))
                    .and_then(|node| node.loading.clone())
            {
                self.loading
                    .0
                    .insert(component.id.key, (component.id, cover));
            }
        }
    }

    /// Whether a component or one of its ancestors is behind a loading cover.
    pub(crate) fn covered(&self, key: Key) -> bool {
        !self.loading.is_empty()
            && self
                .components
                .ancestors_including(Some(key))
                .any(|node| self.loading.covers(node.id))
    }

    /// The pointer hit of a popover at a cell: `Some(None)` when the popover
    /// belongs to a covered component, whose cover consumes the input, and
    /// `None` when no popover is there.
    pub(crate) fn popover_hit(&self, column: u16, row: u16) -> Option<Option<Key>> {
        self.overlays
            .pointer_target(column, row)
            .map(|owner| Some(owner).filter(|owner| !self.covered(*owner)))
    }

    /// Release pointer state owned by covered components, clear a covered
    /// hover with its tooltip, and move focus out of covered subtrees.
    pub(crate) fn reconcile_covered_input(&mut self) {
        if self
            .routing
            .hovered_key()
            .is_some_and(|key| self.covered(key))
        {
            let repaint_links =
                self.styles.uses_action_link_hover && self.routing.hover_cell.is_some();
            let table_hover = self.routing.table_hover;
            self.routing.clear_hover();
            self.clear_tooltip();
            if repaint_links || table_hover {
                self.invalidate(Invalidation::Paint);
            }
            if let Some(invalidation) = self.styles.hover_invalidation() {
                self.invalidate(invalidation);
            }
        }
        if self
            .routing
            .pointer_press
            .is_some_and(|press| self.covered(press.owner.key))
        {
            self.routing.pointer_press = None;
        }
        self.release_covered_capture();
        self.reconcile_focus();
    }

    pub(crate) fn release_covered_capture(&mut self) {
        let owner = self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture())
            .or(self.routing.editor_capture);
        if owner.is_some_and(|owner| self.covered(owner.key)) {
            self.routing.capture = None;
            self.routing.editor_capture = None;
            self.clear_scroll_pointer();
            self.clear_split_pointer();
        }
    }

    /// Mark the painted indicators stale when the animation phase moved.
    pub(crate) fn invalidate_stale_loading(&mut self, now: Duration) {
        if self.animated_loading() && self.loading_sample != Some(phase(now)) {
            self.invalidate(Invalidation::Paint);
        }
    }

    fn animated_loading(&self) -> bool {
        self.frame
            .as_ref()
            .is_some_and(|frame| frame.chrome_measurements.loading_animated)
    }

    /// The longest a live poll may wait before an animated indicator needs
    /// its next phase.
    pub(crate) fn loading_refresh_wait(&self) -> Option<Duration> {
        if !self.animated_loading() {
            return None;
        }
        let now = self.scheduler.now();
        let into = Duration::from_nanos((now.as_nanos() % PHASE.as_nanos()) as u64);
        Some(PHASE - into + Duration::from_millis(1))
    }

    /// Repaint a live terminal whose animated indicator is due, without input.
    pub(crate) fn refresh_due_loading(&mut self) -> Result<(), Error> {
        if matches!(&self.mode, crate::Mode::Live(_))
            && self.animated_loading()
            && self.loading_sample != Some(phase(self.scheduler.now()))
        {
            self.draw()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Size, Theme};

    fn session(root: Node) -> Session {
        let mut session = Session::headless(Size::new(20, 6), Theme::default()).unwrap();
        session.submit(root).unwrap();
        session.draw().unwrap();
        session
    }

    #[test]
    fn only_visible_animated_indicators_schedule_refreshes() {
        let mut session = session(Node::column(
            1,
            vec![Node::loading_indicator(2), Node::label(3, "Idle")],
        ));
        assert_eq!(
            session.loading_refresh_wait(),
            Some(PHASE + Duration::from_millis(1))
        );
        session.advance_clock(Duration::from_millis(100)).unwrap();
        assert_eq!(
            session.loading_refresh_wait(),
            Some(Duration::from_millis(151))
        );
        // A phase boundary marks the painted frame stale.
        session.advance_clock(Duration::from_millis(150)).unwrap();
        session.invalidate_stale_loading(session.scheduler.now());
        assert_ne!(session.dirty, Invalidation::None);
        session.draw().unwrap();
        assert_eq!(session.loading_sample, Some(1));

        // Reduced motion paints a static label and stops scheduling.
        session.set_reduced_motion(true).unwrap();
        session.draw().unwrap();
        assert_eq!(session.loading_refresh_wait(), None);
        session.set_reduced_motion(false).unwrap();
        session.draw().unwrap();
        assert!(session.loading_refresh_wait().is_some());

        // A hidden indicator stops scheduling too.
        session
            .set_stylesheet("#spinner { display: none; }")
            .unwrap();
        session
            .submit(Node::column(
                1,
                vec![
                    Node::loading_indicator(2).identified("spinner"),
                    Node::label(3, "Idle"),
                ],
            ))
            .unwrap();
        session.draw().unwrap();
        assert_eq!(session.loading_refresh_wait(), None);
    }

    #[test]
    fn an_outer_static_cover_suppresses_nested_indicator_scheduling() {
        let mut session = session(Node::column(
            1,
            vec![Node::row(2, vec![Node::loading_indicator(3)])],
        ));
        assert!(session.loading_refresh_wait().is_some());
        session
            .set_loading(
                1,
                Some(LoadingCover::Custom(Box::new(Node::label(100, "Paused")))),
            )
            .unwrap();
        session
            .set_loading(2, Some(LoadingCover::Indicator))
            .unwrap();
        session.draw().unwrap();
        assert_eq!(session.loading_refresh_wait(), None);
        // The default cover animates once the outer cover clears.
        session.set_loading(1, None).unwrap();
        session.draw().unwrap();
        assert!(session.loading_refresh_wait().is_some());
    }
}
