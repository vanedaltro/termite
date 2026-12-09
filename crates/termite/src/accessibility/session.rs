//! Session methods for the semantic tree, its events and announcements.

use super::{
    AccessibilityEvent, AccessibilityTree, Announcement, Politeness, derive, events, text,
};
use crate::{Error, Key, NotificationSeverity, Session};

impl Session {
    /// The semantic tree of the active screen, derived from the current
    /// frame. Deriving it does not keep it: only an events consumer does.
    ///
    /// ```
    /// use termite::{Node, Session, Size, Theme, accessibility::{Accessible, Role}};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(20, 1), Theme::default())?;
    /// session.submit(Node::button(1, "X", 2).with_accessible(Accessible::new().name("Close")))?;
    /// let tree = session.accessibility_tree()?;
    /// let button = tree.component(1).expect("the button's node");
    /// assert_eq!(button.role, Role::Button);
    /// assert_eq!(button.name.as_deref(), Some("Close"));
    /// # Ok(())
    /// # }
    /// ```
    pub fn accessibility_tree(&mut self) -> Result<AccessibilityTree, Error> {
        self.inspect_frame()?;
        let frame = self.frame.as_ref().expect("frame refreshed");
        Ok(derive::derive(self, frame))
    }

    /// The subtree rooted at the component `key`.
    pub fn accessibility_subtree(&mut self, key: Key) -> Result<AccessibilityTree, Error> {
        if self.component(key).is_none() {
            return Err(Error::InvalidView(crate::ViewError::UnknownComponent(key)));
        }
        let tree = self.accessibility_tree()?;
        Ok(tree.clone().subtree(key).unwrap_or(AccessibilityTree {
            nodes: Vec::new(),
            ..tree
        }))
    }

    /// The linear screen-reader rendering of the active screen: the screen
    /// title, one line per landmark, heading and control, and the focus
    /// line. Lines wrap at `width` characters when it is set.
    pub fn accessibility_text(&mut self, width: Option<u16>) -> Result<String, Error> {
        let tree = self.accessibility_tree()?;
        Ok(text::render(&tree, width))
    }

    /// The next accessibility event: a focus, name, value or state change
    /// since the previous poll, or an announcement.
    ///
    /// The first poll starts the consumer: from then on the session keeps
    /// the last tree and compares each painted frame with it, until
    /// [`stop_accessibility_events`](Self::stop_accessibility_events).
    pub fn poll_accessibility_event(&mut self) -> Result<Option<AccessibilityEvent>, Error> {
        self.ensure_open()?;
        if self.accessibility.consumer.is_none() {
            self.accessibility.consumer = Some(Box::default());
        }
        self.inspect_frame()?;
        self.observe_accessibility();
        Ok(self
            .accessibility
            .consumer
            .as_mut()
            .and_then(|consumer| consumer.next()))
    }

    /// Stop comparing frames and drop the retained tree and queued events.
    pub fn stop_accessibility_events(&mut self) -> Result<(), Error> {
        self.ensure_open()?;
        self.accessibility.consumer = None;
        Ok(())
    }

    /// Whether a consumer of accessibility events keeps the semantic tree.
    pub fn accessibility_retained(&self) -> bool {
        self.accessibility.consumer.is_some()
    }

    /// How many semantic trees the session has derived. A session that never
    /// queried the tree or polled its events reports zero.
    #[doc(hidden)]
    pub fn accessibility_derivations(&self) -> u64 {
        self.accessibility.derivations.get()
    }

    /// Queue a message for assistive technology.
    pub fn announce(
        &mut self,
        text: impl Into<String>,
        politeness: Politeness,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let text = text.into();
        if text.trim().is_empty() {
            return Err(Error::InvalidTask);
        }
        self.push_announcement(text, politeness);
        Ok(())
    }

    /// The last announcements, oldest first, at most
    /// [`ANNOUNCEMENT_HISTORY`](super::ANNOUNCEMENT_HISTORY).
    pub fn announcements(&self) -> Vec<Announcement> {
        self.accessibility.history.entries().cloned().collect()
    }

    pub(crate) fn push_announcement(&mut self, text: String, politeness: Politeness) {
        let announcement = Announcement {
            text,
            politeness,
            time_ms: events::millis(self.scheduler.now()),
        };
        self.accessibility.history.push(announcement.clone());
        if let Some(reader) = self.screen_reader.as_deref_mut() {
            reader.announce(announcement.clone());
        }
        if let Some(consumer) = self.accessibility.consumer.as_mut() {
            consumer.announce(announcement);
        }
    }

    /// Announce a managed notification as it is shown.
    pub(crate) fn announce_notification(
        &mut self,
        severity: NotificationSeverity,
        title: Option<&str>,
        body: &crate::AttributedRichText,
    ) {
        let (label, politeness) = match severity {
            NotificationSeverity::Information => ("Information", Politeness::Polite),
            NotificationSeverity::Warning => ("Warning", Politeness::Polite),
            NotificationSeverity::Error => ("Error", Politeness::Assertive),
        };
        let body = super::plain_text(body);
        let body = body.trim();
        let text = match (
            title.map(str::trim).filter(|title| !title.is_empty()),
            body.is_empty(),
        ) {
            (Some(title), true) => format!("{label}: {title}"),
            (Some(title), false) => format!("{label}: {title}. {body}"),
            (None, _) => format!("{label}: {body}"),
        };
        self.push_announcement(text, politeness);
    }

    /// Record a field validation outcome: a failure marks the field invalid
    /// and is announced assertively with its messages.
    pub(crate) fn note_field_validation(&mut self, event: &crate::WidgetEvent) {
        let crate::WidgetOutcome::FieldValidation {
            valid, failures, ..
        } = &event.outcome
        else {
            return;
        };
        if *valid {
            self.accessibility.invalid.remove(&event.key);
            return;
        }
        self.accessibility.invalid.insert(event.key);
        let messages: Vec<String> = failures
            .iter()
            .map(|failure| {
                failure
                    .detail
                    .clone()
                    .unwrap_or_else(|| failure.message.to_owned())
            })
            .collect();
        let tree_name = self
            .frame
            .as_ref()
            .filter(|_| self.accessibility.consumer.is_some())
            .and_then(|frame| {
                derive::derive(self, frame)
                    .component(event.key)
                    .and_then(|node| node.name.clone())
            });
        let text = match tree_name {
            Some(name) => format!("{name}: {}", messages.join("; ")),
            None => messages.join("; "),
        };
        self.push_announcement(text, Politeness::Assertive);
    }

    /// The display preferences the host last reported; the defaults until
    /// one does.
    pub fn host_preferences(&self) -> super::HostPreferences {
        self.accessibility.host
    }

    /// Record the user's display preferences as the host reports them. The
    /// browser transport calls it on connect and whenever the page's media
    /// queries change; other hosts may call it too.
    pub fn set_host_preferences(
        &mut self,
        preferences: super::HostPreferences,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        self.accessibility.host = preferences;
        Ok(())
    }

    /// Start the browser mirror's consumer and return the tree of the
    /// current frame with the announcements queued since the last call.
    /// Other events are dropped: the mirror sends whole trees.
    #[cfg(feature = "web")]
    pub(crate) fn mirror_accessibility(
        &mut self,
    ) -> Result<(AccessibilityTree, Vec<Announcement>), Error> {
        self.ensure_open()?;
        if self.accessibility.consumer.is_none() {
            self.accessibility.consumer = Some(Box::default());
        }
        self.inspect_frame()?;
        let observed = self
            .accessibility
            .consumer
            .as_ref()
            .is_some_and(|consumer| consumer.latest().is_some());
        if observed {
            // Close live-region windows that elapsed without a new paint.
            let now = self.scheduler.now();
            let state = &mut self.accessibility;
            if let Some(consumer) = state.consumer.as_mut() {
                consumer.flush(now, &mut state.history);
            }
        } else {
            self.observe_accessibility();
        }
        let consumer = self
            .accessibility
            .consumer
            .as_mut()
            .expect("the mirror consumer was started");
        let tree = consumer.latest().cloned().expect("the frame was observed");
        let mut announcements = Vec::new();
        while let Some(event) = consumer.next() {
            if let AccessibilityEvent::Announcement(announcement) = event {
                announcements.push(announcement);
            }
        }
        Ok((tree, announcements))
    }

    /// Compare the current frame's tree with the retained one.
    pub(crate) fn observe_accessibility(&mut self) {
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        let tree = derive::derive(self, frame);
        let now = self.scheduler.now();
        let state = &mut self.accessibility;
        if let Some(consumer) = state.consumer.as_mut() {
            consumer.observe(tree, now, &mut state.history);
        }
    }
}
