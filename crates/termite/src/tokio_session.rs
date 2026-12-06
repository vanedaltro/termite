//! Tokio integration, behind the `tokio` feature.
//!
//! The session itself stays on the thread that runs the UI loop (it is not
//! `Send`), typically the `#[tokio::main]` task. Tasks spawned on the
//! runtime receive a [`Waker`] and post their results back to that loop.

use std::{
    future::Future,
    ops::{Deref, DerefMut},
};

use crate::{Error, Events, Session, SessionEvent, Waker};

/// A session driven from async code on a Tokio runtime.
///
/// It dereferences to [`Session`], so drawing and updates work as usual
/// between events.
pub struct AsyncSession {
    session: Session,
    waker: Waker,
}

impl AsyncSession {
    /// Wrap a session and enable its cross-thread wakeups.
    pub fn new(mut session: Session) -> Self {
        let waker = session.waker();
        Self { session, waker }
    }

    /// A cloneable handle that posts messages to this session from any task
    /// or thread.
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Wait for the next input, posted message, runtime result, wake or
    /// due frame.
    pub async fn next_event(&mut self) -> Result<SessionEvent, Error> {
        self.session.next_event().await
    }

    /// A `futures_core::Stream` of events; [`Events::session`] reaches the
    /// session between items.
    pub fn events(&mut self) -> Events<'_> {
        self.session.events()
    }

    /// Spawn a task on the current Tokio runtime with a waker for posting
    /// results back to this session. Panics outside a runtime, like
    /// `tokio::spawn`.
    pub fn spawn<F, Fut>(&self, task: F) -> ::tokio::task::JoinHandle<Fut::Output>
    where
        F: FnOnce(Waker) -> Fut,
        Fut: Future + Send + 'static,
        Fut::Output: Send + 'static,
    {
        ::tokio::spawn(task(self.waker.clone()))
    }

    /// Run blocking work on Tokio's blocking pool with a waker for posting
    /// results back to this session.
    pub fn spawn_blocking<F, R>(&self, work: F) -> ::tokio::task::JoinHandle<R>
    where
        F: FnOnce(Waker) -> R + Send + 'static,
        R: Send + 'static,
    {
        let waker = self.waker.clone();
        ::tokio::task::spawn_blocking(move || work(waker))
    }

    /// Return the wrapped session.
    pub fn into_inner(self) -> Session {
        self.session
    }
}

impl From<Session> for AsyncSession {
    fn from(session: Session) -> Self {
        Self::new(session)
    }
}

impl Deref for AsyncSession {
    type Target = Session;

    fn deref(&self) -> &Session {
        &self.session
    }
}

impl DerefMut for AsyncSession {
    fn deref_mut(&mut self) -> &mut Session {
        &mut self.session
    }
}
