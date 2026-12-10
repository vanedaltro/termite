//! Managed, timed application notifications painted as a toast stack.

use std::{
    collections::VecDeque,
    io,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, Color, ComponentId, Error, InteractionInput, Invalidation, Key,
    PointerButton, PointerKind, Rect, RenderedFrame, Session, Style, TextAlign, TextOverflow,
    TextTarget, render::NotificationPaint,
};

/// The default lifetime of a managed notification.
pub const DEFAULT_NOTIFICATION_TIMEOUT: Duration = Duration::from_secs(5);

const MAX_TOAST_WIDTH: u16 = 60;
const MAX_PENDING: usize = 256;

/// The severity of a managed notification, which selects its accent color.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationSeverity {
    /// An informational message.
    #[default]
    Information,
    /// A warning.
    Warning,
    /// An error.
    Error,
}

/// A timed notification shown in the application-wide toast stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// A title above the body.
    pub title: Option<String>,
    /// The severity, which selects the accent color.
    pub severity: NotificationSeverity,
    /// The body: plain text, spans or markup.
    pub body: AttributedRichText,
    /// The lifetime from submission. `None` uses the five-second default.
    pub timeout: Option<Duration>,
    /// Tie the notification to the current mount generation of a component.
    pub owner: Option<Key>,
}

impl Notification {
    /// An information notification with a body of plain text, spans or markup.
    pub fn new(body: impl Into<AttributedRichText>) -> Self {
        Self {
            title: None,
            severity: NotificationSeverity::default(),
            body: body.into(),
            timeout: None,
            owner: None,
        }
    }

    /// Set the title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the severity.
    pub fn with_severity(mut self, severity: NotificationSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Expire the notification after this nonzero duration.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Dismiss the notification when this mounted component is removed.
    pub fn with_owner(mut self, owner: Key) -> Self {
        self.owner = Some(owner);
        self
    }
}

/// A managed notification that has not expired or been dismissed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotificationInfo {
    /// The notification's id.
    pub id: u64,
    /// Its title.
    pub title: Option<String>,
    /// Its severity.
    pub severity: NotificationSeverity,
    /// The component it belongs to, if any.
    pub owner: Option<Key>,
    /// Session-clock time at which the notification expires.
    #[serde(skip)]
    pub deadline: Duration,
    /// Time left before expiry, in milliseconds.
    pub remaining_ms: u64,
}

/// A completed primary click that dismissed a visible notification. The
/// target is the inline action or link under both the press and release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotificationClick {
    /// The dismissed notification.
    pub id: u64,
    /// The inline action or link clicked, if any.
    pub target: Option<TextTarget>,
}

#[derive(Default)]
struct Pending {
    next_id: u64,
    queue: VecDeque<(u64, Notification)>,
}

impl Pending {
    fn allocate(&mut self) -> io::Result<u64> {
        let id = self
            .next_id
            .checked_add(1)
            .ok_or(io::ErrorKind::OutOfMemory)?;
        self.next_id = id;
        Ok(id)
    }
}

/// A thread-safe handle that queues notifications for owner-thread delivery
/// on the next poll or draw.
#[derive(Clone)]
pub struct NotificationSender {
    pending: Weak<Mutex<Pending>>,
}

impl NotificationSender {
    /// Queue a notification and return its session-local ID. A closed
    /// session returns `BrokenPipe`, a full queue `WouldBlock`, and a zero
    /// timeout `InvalidInput`. An owner that is gone on delivery drops it.
    pub fn send(&self, notification: Notification) -> io::Result<u64> {
        if notification.timeout == Some(Duration::ZERO) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let pending = self.pending.upgrade().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut pending = pending.lock().expect("notification queue");
        if pending.queue.len() >= MAX_PENDING {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let id = pending.allocate()?;
        pending.queue.push_back((id, notification));
        Ok(id)
    }
}

struct Record {
    id: u64,
    title: Option<String>,
    severity: NotificationSeverity,
    body: AttributedRichText,
    deadline: Duration,
    owner: Option<ComponentId>,
}

#[derive(Default)]
pub(crate) struct Notifications {
    pending: Arc<Mutex<Pending>>,
    /// Oldest first.
    records: Vec<Record>,
    press: Option<(u64, Option<TextTarget>)>,
    clicks: VecDeque<NotificationClick>,
}

impl Notifications {
    /// Drop records owned by an unmounted generation.
    pub(crate) fn unmount(&mut self, id: ComponentId) -> bool {
        self.retain(|record| record.owner != Some(id))
    }

    /// The session-clock time at which the next toast expires.
    pub(crate) fn next_expiry(&self) -> Option<Duration> {
        self.records.iter().map(|record| record.deadline).min()
    }

    fn retain(&mut self, mut keep: impl FnMut(&Record) -> bool) -> bool {
        let before = self.records.len();
        self.records.retain(|record| keep(record));
        if let Some((id, _)) = self.press
            && !self.records.iter().any(|record| record.id == id)
        {
            self.press = None;
        }
        before != self.records.len()
    }
}

/// A placed toast in the active viewport.
struct Placement<'a> {
    record: &'a Record,
    surface: Rect,
    title_rows: u16,
    body_rows: u16,
}

fn wrapped(body: &AttributedRichText) -> AttributedRichText {
    body.clone()
        .with_flow(TextAlign::Start, TextOverflow::Wrap)
        .with_wrap_trim(true)
        .with_viewport(0, 0, None)
}

/// Stack toasts from the lower-right corner, newest lowest, keeping only
/// whole toasts and preferring the newest when space runs out.
fn place<'a>(records: &'a [Record], viewport: Rect) -> Vec<Placement<'a>> {
    let rack = viewport.width.saturating_sub(2);
    let width = (rack / 2).min(MAX_TOAST_WIDTH);
    if width < 4 || viewport.height == 0 {
        return Vec::new();
    }
    let content = width - 3;
    let x = viewport.right() - 1 - i32::from(width);
    let mut bottom = viewport.bottom();
    let mut placed = Vec::new();
    for record in records.iter().rev() {
        let title_rows = u16::from(record.title.is_some());
        let body_rows = if record.title.is_some()
            && record
                .body
                .as_text()
                .spans
                .iter()
                .all(|span| span.text.is_empty())
        {
            0
        } else {
            wrapped(&record.body).total_rows(content, None)
        };
        let gap = i32::from(!placed.is_empty());
        let available = bottom - gap - viewport.y;
        let natural = 2 + i32::from(title_rows) + i32::from(body_rows);
        let height = if placed.is_empty() {
            natural.min(available)
        } else if natural <= available {
            natural
        } else {
            break;
        };
        if height <= 0 {
            break;
        }
        bottom -= gap;
        let surface = Rect::new(x, bottom - height, width, height as u16);
        bottom = surface.y;
        placed.push(Placement {
            record,
            surface,
            title_rows: title_rows.min((height as u16).saturating_sub(1)),
            body_rows: body_rows.min((height as u16).saturating_sub(1 + title_rows)),
        });
    }
    placed
}

impl Session {
    /// Show a managed notification and return its session-local ID.
    pub fn notify(&mut self, notification: Notification) -> Result<u64, Error> {
        self.ensure_open()?;
        let id = self
            .notifications
            .pending
            .lock()
            .expect("notification queue")
            .allocate()
            .map_err(|_| Error::InvalidTask)?;
        self.deliver_notification(id, notification, true)?;
        Ok(id)
    }

    /// A thread-safe producer whose notifications appear on the next poll or draw.
    pub fn notification_sender(&self) -> Result<NotificationSender, Error> {
        self.ensure_open()?;
        Ok(NotificationSender {
            pending: Arc::downgrade(&self.notifications.pending),
        })
    }

    /// Dismiss one managed notification. Reports whether it was visible.
    pub fn dismiss_notification(&mut self, id: u64) -> Result<bool, Error> {
        self.ensure_open()?;
        self.expire_notifications();
        let removed = self.notifications.retain(|record| record.id != id);
        if removed {
            self.invalidate(Invalidation::Paint);
        }
        Ok(removed)
    }

    /// Dismiss every managed notification and return how many were removed.
    pub fn clear_notifications(&mut self) -> Result<usize, Error> {
        self.ensure_open()?;
        self.expire_notifications();
        let count = self.notifications.records.len();
        self.notifications.retain(|_| false);
        if count > 0 {
            self.invalidate(Invalidation::Paint);
        }
        Ok(count)
    }

    /// Managed notifications that have not expired, oldest first.
    pub fn notifications(&mut self) -> Result<Vec<NotificationInfo>, Error> {
        self.ensure_open()?;
        self.expire_notifications();
        let now = self.scheduler.now();
        Ok(self
            .notifications
            .records
            .iter()
            .map(|record| NotificationInfo {
                id: record.id,
                title: record.title.clone(),
                severity: record.severity,
                owner: record.owner.map(|owner| owner.key),
                deadline: record.deadline,
                remaining_ms: u64::try_from(record.deadline.saturating_sub(now).as_millis())
                    .unwrap_or(u64::MAX),
            })
            .collect())
    }

    /// The next notification dismissed by a primary click.
    pub fn poll_notification(&mut self) -> Result<Option<NotificationClick>, Error> {
        self.ensure_open()?;
        Ok(self.notifications.clicks.pop_front())
    }

    fn deliver_notification(
        &mut self,
        id: u64,
        notification: Notification,
        strict: bool,
    ) -> Result<(), Error> {
        let Notification {
            title,
            severity,
            body,
            timeout,
            owner,
        } = notification;
        let timeout = timeout.unwrap_or(DEFAULT_NOTIFICATION_TIMEOUT);
        let owner = match owner.map(|key| self.task_owner(key)).transpose() {
            Ok(owner) => owner,
            Err(error) if strict => return Err(error),
            Err(_) => return Ok(()),
        };
        if timeout.is_zero() {
            return if strict {
                Err(Error::InvalidTask)
            } else {
                Ok(())
            };
        }
        let Some(deadline) = self.scheduler.now().checked_add(timeout) else {
            return if strict {
                Err(Error::InvalidTask)
            } else {
                Ok(())
            };
        };
        self.announce_notification(severity, title.as_deref(), &body);
        self.notifications.records.push(Record {
            id,
            title,
            severity,
            body,
            deadline,
            owner,
        });
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    /// Deliver queued notifications and drop expired ones.
    pub(crate) fn expire_notifications(&mut self) {
        let queued: Vec<_> = self
            .notifications
            .pending
            .lock()
            .expect("notification queue")
            .queue
            .drain(..)
            .collect();
        for (id, notification) in queued {
            let _ = self.deliver_notification(id, notification, false);
        }
        let now = self.scheduler.now();
        if self.notifications.retain(|record| record.deadline > now) {
            self.invalidate(Invalidation::Paint);
        }
    }

    pub(crate) fn unmount_notifications(&mut self, id: ComponentId) {
        if self.notifications.unmount(id) {
            self.invalidate(Invalidation::Paint);
        }
    }

    /// Paint the toast stack over a composed frame and record its hit regions.
    pub(crate) fn compose_notifications(&self, frame: &mut RenderedFrame) {
        if self.notifications.records.is_empty() {
            return;
        }
        let viewport = Rect::new(0, 0, frame.size().columns, frame.size().rows);
        let token = |name: &str| self.styles.token_color(name);
        let background = token("panel").unwrap_or(self.theme.button.background);
        let foreground = token("foreground").unwrap_or(self.theme.text.foreground);
        let base = Style {
            foreground,
            background,
            bold: false,
        };
        for placement in place(&self.notifications.records, viewport) {
            let record = placement.record;
            let accent = match record.severity {
                NotificationSeverity::Information => token("success").unwrap_or(Color::Indexed(2)),
                NotificationSeverity::Warning => token("warning").unwrap_or(Color::Indexed(3)),
                NotificationSeverity::Error => token("error").unwrap_or(Color::Indexed(1)),
            };
            let surface = placement.surface;
            let body = wrapped(&record.body);
            let content = Rect::new(
                surface.x + 2,
                surface.y + 1 + i32::from(placement.title_rows),
                surface.width - 3,
                placement.body_rows,
            );
            frame.paint_notification(NotificationPaint {
                id: record.id,
                surface,
                clip: surface.intersection(viewport),
                base,
                accent: Style {
                    foreground: accent,
                    ..base
                },
                title: record.title.as_deref().filter(|_| placement.title_rows > 0),
                body: body.layout(content.width, content.height, None),
                content,
            });
        }
    }

    /// The visible notification and inline target at a cell of the current frame.
    pub(crate) fn notification_at(
        &mut self,
        column: u16,
        row: u16,
    ) -> Result<Option<(u64, Option<TextTarget>)>, Error> {
        if self.notifications.records.is_empty() {
            return Ok(None);
        }
        Ok(self.refresh_frame()?.notification_hit(column, row))
    }

    /// Track primary presses on visible toasts and dismiss a toast when the
    /// release completes the click. Returns the inline action to dispatch.
    pub(crate) fn route_notification_pointer(
        &mut self,
        input: &InteractionInput,
        outside_viewport: bool,
    ) -> Result<Option<crate::ActionId>, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            ..
        } = *input
        else {
            return Ok(None);
        };
        let pressed = match pointer {
            PointerKind::Down(PointerButton::Left) => true,
            PointerKind::Up(PointerButton::Left) => false,
            _ => return Ok(None),
        };
        let captured = self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture())
            .is_some();
        let hit = if outside_viewport || captured {
            None
        } else {
            self.notification_at(column, row)?
        };
        if pressed {
            self.notifications.press = hit;
            return Ok(None);
        }
        let Some((pressed_id, pressed_target)) = self.notifications.press.take() else {
            return Ok(None);
        };
        let Some((id, target)) = hit.filter(|(id, _)| *id == pressed_id) else {
            return Ok(None);
        };
        let target = target.filter(|target| pressed_target.as_ref() == Some(target));
        self.notifications.retain(|record| record.id != id);
        self.invalidate(Invalidation::Paint);
        self.notifications.clicks.push_back(NotificationClick {
            id,
            target: target.clone(),
        });
        Ok(match target {
            Some(TextTarget::Action(action)) => Some(action),
            _ => None,
        })
    }
}
