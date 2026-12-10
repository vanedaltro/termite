//! An embeddable event loop: cross-thread wakeups, posted application
//! messages, the next deadline, an opt-in OS readiness handle and an
//! executor-agnostic `next_event` future.
//!
//! A [`Session`] belongs to the thread that created it. Everything in this
//! module that takes a [`Waker`] may run on any thread; everything that takes
//! the session runs on its owner thread.
//!
//! The readiness contract is level-triggered with spurious wakeups allowed:
//! while the session has work (terminal input, posted messages, a pending
//! wake, a finished worker or a due deadline) the handle stays ready. After
//! it becomes ready, call the non-blocking polls (`poll_posted`,
//! `poll_interaction(Duration::ZERO)` or `poll(Duration::ZERO)`, and
//! `poll_runtime`) until each returns nothing; the idle poll re-arms it.

use std::{
    collections::VecDeque,
    fmt,
    future::Future,
    io,
    pin::Pin,
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    task::{Context, Poll},
    time::{Duration, Instant},
};

use crate::{Error, RoutedInput, RuntimeEvent, Session};

/// The most messages a session queues before [`Waker::post`] reports
/// [`PostError::Full`].
pub const MAX_POSTED_MESSAGES: usize = 65_536;

/// The largest posted payload, in UTF-8 bytes.
pub const MAX_POSTED_PAYLOAD: usize = 1_048_576;

/// The cadence at which an active animation asks for a new frame.
pub const ANIMATION_FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The OS readiness handle a session exposes: a file descriptor on Unix and
/// an event `HANDLE` on Windows.
#[cfg(unix)]
pub type RawWaitHandle = std::os::fd::RawFd;
/// The OS readiness handle a session exposes: a file descriptor on Unix and
/// an event `HANDLE` on Windows.
#[cfg(windows)]
pub type RawWaitHandle = std::os::windows::io::RawHandle;

/// An application message posted from any thread and received, in posting
/// order, on the session owner thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedMessage {
    /// An opaque application tag.
    pub tag: u64,
    /// Optional UTF-8 text, often a JSON document.
    pub payload: Option<String>,
}

/// Why a message could not be posted.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PostError {
    /// The session has closed.
    Closed,
    /// The session already holds [`MAX_POSTED_MESSAGES`] unread messages.
    Full,
    /// The payload exceeds [`MAX_POSTED_PAYLOAD`] bytes.
    TooLarge,
}

impl fmt::Display for PostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Closed => "session is closed",
            Self::Full => "posted message queue is full",
            Self::TooLarge => "posted payload exceeds 1 MiB",
        })
    }
}

impl std::error::Error for PostError {}

/// One item of a session's event stream.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SessionEvent {
    /// Routed terminal or injected input with its semantic outcome.
    Input(RoutedInput),
    /// A message posted through a [`Waker`].
    Posted(PostedMessage),
    /// A timer tick, finished worker or completed scroll.
    Runtime(RuntimeEvent),
    /// [`Waker::wake`] was called with no message.
    Woken,
    /// An animation step, toast expiry or tooltip reveal is due: draw.
    Frame,
}

// Only targets with OS handles run the watcher that reads these.
#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
#[derive(Default)]
struct Watch {
    armed: bool,
    generation: u64,
    deadline: Option<Instant>,
    input: bool,
}

#[derive(Default)]
struct State {
    posted: VecDeque<PostedMessage>,
    woken: bool,
    runtime_pending: bool,
    closed: bool,
    task: Option<std::task::Waker>,
    ready_signalled: bool,
    watch: Watch,
}

pub(crate) struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    /// Interrupts the owner thread's blocking live poll.
    interrupt: OnceLock<os::Notifier>,
    /// The external readiness handle.
    ready: OnceLock<os::Notifier>,
    /// Tells the watcher thread its arming changed.
    control: OnceLock<os::Notifier>,
}

impl Shared {
    fn new() -> Self {
        Self {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            interrupt: OnceLock::new(),
            ready: OnceLock::new(),
            control: OnceLock::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Wake every waiter: the async task, the readiness handle, a blocking
    /// poll and the headless condition variable.
    fn notify(&self, state: &mut State) {
        self.notify_due(state);
        if let Some(interrupt) = self.interrupt.get() {
            interrupt.signal();
        }
        self.changed.notify_all();
    }

    /// Mark the readiness handle ready and wake the async task.
    fn notify_due(&self, state: &mut State) {
        if let Some(task) = state.task.take() {
            task.wake();
        }
        if let Some(ready) = self.ready.get()
            && !state.ready_signalled
        {
            ready.signal();
            state.ready_signalled = true;
        }
    }

    fn post(&self, message: PostedMessage) -> Result<(), PostError> {
        if message
            .payload
            .as_ref()
            .is_some_and(|payload| payload.len() > MAX_POSTED_PAYLOAD)
        {
            return Err(PostError::TooLarge);
        }
        let mut state = self.lock();
        if state.closed {
            return Err(PostError::Closed);
        }
        if state.posted.len() >= MAX_POSTED_MESSAGES {
            return Err(PostError::Full);
        }
        state.posted.push_back(message);
        self.notify(&mut state);
        Ok(())
    }

    fn wake(&self) -> bool {
        let mut state = self.lock();
        if state.closed {
            return false;
        }
        state.woken = true;
        self.notify(&mut state);
        true
    }

    /// A worker thread published a result.
    pub(crate) fn runtime_ready(&self) {
        let mut state = self.lock();
        if !state.closed {
            state.runtime_pending = true;
            self.notify(&mut state);
        }
    }

    /// Whether a blocking poll should return early.
    pub(crate) fn interrupt_pending(&self) -> bool {
        let state = self.lock();
        state.closed || state.woken || state.runtime_pending || !state.posted.is_empty()
    }

    #[cfg(any(unix, windows))]
    pub(crate) fn interrupt_notifier(&self) -> io::Result<&os::Notifier> {
        get_or_create(&self.interrupt)
    }
}

#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
fn get_or_create(cell: &OnceLock<os::Notifier>) -> io::Result<&os::Notifier> {
    if let Some(notifier) = cell.get() {
        return Ok(notifier);
    }
    // Only the owner thread creates notifiers, so this never races.
    let _ = cell.set(os::Notifier::new()?);
    Ok(cell.get().expect("notifier set"))
}

/// A cheap, cloneable, `Send + Sync` handle that wakes a session's owner
/// thread and posts messages to it from any thread.
#[derive(Clone)]
pub struct Waker {
    shared: Arc<Shared>,
}

impl Waker {
    /// Interrupt a blocking `poll` or `poll_interaction`, make the readiness
    /// handle ready and resume a pending [`Session::next_event`]. Returns
    /// false when the session has closed. Wakes coalesce until the owner
    /// observes one.
    pub fn wake(&self) -> bool {
        self.shared.wake()
    }

    /// Queue a message for the owner thread and wake it. Messages from one
    /// thread arrive in the order that thread posted them.
    pub fn post(&self, tag: u64, payload: Option<String>) -> Result<(), PostError> {
        self.shared.post(PostedMessage { tag, payload })
    }

    /// Queue a message with a text payload.
    pub fn post_text(&self, tag: u64, payload: impl Into<String>) -> Result<(), PostError> {
        self.post(tag, Some(payload.into()))
    }

    /// Queue an already built message.
    pub fn post_message(&self, message: PostedMessage) -> Result<(), PostError> {
        self.shared.post(message)
    }

    /// Whether the session has closed; later posts fail.
    pub fn is_closed(&self) -> bool {
        self.shared.lock().closed
    }
}

impl fmt::Debug for Waker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waker")
            .field("closed", &self.is_closed())
            .finish()
    }
}

/// The owner-thread side of a session's event loop.
pub(crate) struct LoopState {
    shared: Arc<Shared>,
    /// Blocking polls listen for wakeups once a waker or handle exists.
    enabled: bool,
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    watcher: bool,
    turn: u8,
}

impl Default for LoopState {
    fn default() -> Self {
        Self {
            shared: Arc::new(Shared::new()),
            enabled: false,
            watcher: false,
            turn: 0,
        }
    }
}

impl LoopState {
    pub(crate) fn waker(&mut self) -> Waker {
        self.enabled = true;
        Waker {
            shared: Arc::clone(&self.shared),
        }
    }

    pub(crate) fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.shared)
    }

    pub(crate) const fn enabled(&self) -> bool {
        self.enabled
    }

    /// The shared state a blocking live poll listens to, once enabled.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn blocking(&self) -> Option<Arc<Shared>> {
        self.enabled.then(|| Arc::clone(&self.shared))
    }

    pub(crate) fn pop_posted(&self) -> Option<PostedMessage> {
        self.shared.lock().posted.pop_front()
    }

    pub(crate) fn post(&mut self, message: PostedMessage) -> Result<(), PostError> {
        self.enabled = true;
        self.shared.post(message)
    }

    pub(crate) fn wake(&mut self) -> bool {
        self.enabled = true;
        self.shared.wake()
    }

    pub(crate) fn has_posted(&self) -> bool {
        !self.shared.lock().posted.is_empty()
    }

    pub(crate) fn take_woken(&self) -> bool {
        std::mem::take(&mut self.shared.lock().woken)
    }

    pub(crate) fn woken(&self) -> bool {
        self.shared.lock().woken
    }

    pub(crate) fn interrupt_pending(&self) -> bool {
        self.enabled && self.shared.interrupt_pending()
    }

    pub(crate) fn clear_runtime_pending(&self) {
        self.shared.lock().runtime_pending = false;
    }

    pub(crate) fn has_wait_handle(&self) -> bool {
        self.shared.ready.get().is_some()
    }

    /// Owner-thread input was queued: make the readiness handle ready.
    pub(crate) fn input_queued(&self) {
        if self.has_wait_handle() {
            let mut state = self.shared.lock();
            self.shared.notify_due(&mut state);
        }
    }

    pub(crate) fn register_task(&self, task: &std::task::Waker) {
        let mut state = self.shared.lock();
        match &state.task {
            Some(current) if current.will_wake(task) => {}
            _ => state.task = Some(task.clone()),
        }
    }

    /// Wait on the headless condition variable until a wake, post or worker
    /// result arrives or the timeout passes. Returns whether it was cut short.
    pub(crate) fn wait_headless(&self, timeout: Duration) -> bool {
        let deadline = Instant::now().checked_add(timeout);
        let mut state = self.shared.lock();
        loop {
            if state.closed || state.woken || state.runtime_pending || !state.posted.is_empty() {
                return true;
            }
            let remaining = deadline.map_or(timeout, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            });
            if remaining.is_zero() {
                return false;
            }
            state = self
                .shared
                .changed
                .wait_timeout(state, remaining)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Rotate the order in which `next_event` checks its sources.
    pub(crate) fn next_turn(&mut self) -> u8 {
        let turn = self.turn;
        self.turn = (turn + 1) % 3;
        turn
    }

    /// Create the readiness handle, start watching a live terminal and
    /// report the raw handle.
    #[cfg(any(unix, windows))]
    pub(crate) fn wait_handle(&mut self) -> io::Result<RawWaitHandle> {
        self.enabled = true;
        Ok(get_or_create(&self.shared.ready)?.raw())
    }

    /// Re-arm the readiness handle and the async task after an idle poll.
    ///
    /// `pending` reports owner-side work, `deadline` the time until the next
    /// due timer or frame, and `watch_input` whether a live terminal's input
    /// can make the session ready. Live sessions measure the deadline on the
    /// wall clock; headless ones on their manual clock, so only a zero
    /// deadline counts there.
    pub(crate) fn rearm(
        &mut self,
        pending: bool,
        deadline: Option<Duration>,
        live: bool,
        watch_input: bool,
    ) -> io::Result<()> {
        if live {
            self.start_watcher()?;
        }
        let mut state = self.shared.lock();
        if let Some(ready) = self.shared.ready.get()
            && state.ready_signalled
        {
            ready.drain();
            state.ready_signalled = false;
        }
        if state.closed {
            return Ok(());
        }
        let due = pending
            || state.woken
            || state.runtime_pending
            || !state.posted.is_empty()
            || deadline == Some(Duration::ZERO);
        if due {
            state.watch.armed = false;
            self.shared.notify_due(&mut state);
            return Ok(());
        }
        if live {
            state.watch = Watch {
                armed: true,
                generation: state.watch.generation.wrapping_add(1),
                deadline: deadline.and_then(|deadline| Instant::now().checked_add(deadline)),
                input: watch_input,
            };
            drop(state);
            if let Some(control) = self.shared.control.get() {
                control.signal();
            }
            self.shared.changed.notify_all();
        }
        Ok(())
    }

    #[cfg(any(unix, windows))]
    fn start_watcher(&mut self) -> io::Result<()> {
        if self.watcher {
            return Ok(());
        }
        get_or_create(&self.shared.control)?;
        let shared = Arc::clone(&self.shared);
        std::thread::Builder::new()
            .name("termite-wait".into())
            .spawn(move || watch(&shared))?;
        self.watcher = true;
        Ok(())
    }

    #[cfg(not(any(unix, windows)))]
    fn start_watcher(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub(crate) fn close(&self) {
        let mut state = self.shared.lock();
        if state.closed {
            return;
        }
        state.closed = true;
        state.posted.clear();
        self.shared.notify(&mut state);
        drop(state);
        if let Some(control) = self.shared.control.get() {
            control.signal();
        }
    }
}

impl Drop for LoopState {
    fn drop(&mut self) {
        self.close();
    }
}

/// The watcher thread of a live session: it waits for terminal input, a
/// resize or the armed deadline, then makes the session ready once until
/// the owner re-arms it.
#[cfg(any(unix, windows))]
fn watch(shared: &Shared) {
    let Some(control) = shared.control.get() else {
        return;
    };
    loop {
        // Drain first, so an arming that lands after the read below still
        // interrupts the wait.
        control.drain();
        let (generation, deadline, input) = {
            let mut state = shared.lock();
            loop {
                if state.closed {
                    return;
                }
                if state.watch.armed {
                    break;
                }
                state = shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            (
                state.watch.generation,
                state.watch.deadline,
                state.watch.input,
            )
        };
        let timeout = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
        let fired = if timeout == Some(Duration::ZERO) {
            true
        } else {
            let resize = input.then(os::resize_notifier).flatten();
            let mut handles = vec![control.raw()];
            if input {
                handles.push(os::terminal_input());
            }
            if let Some(resize) = resize {
                handles.push(resize.raw());
            }
            match os::wait(&handles, timeout) {
                Ok(os::Wait::Ready(0) | os::Wait::Interrupted) => false,
                Ok(os::Wait::Ready(index)) => {
                    if index == 2
                        && let Some(resize) = resize
                    {
                        resize.drain();
                    }
                    true
                }
                Ok(os::Wait::Timeout) => true,
                Err(_) => {
                    // Avoid spinning on a handle that cannot be waited on.
                    std::thread::sleep(Duration::from_millis(10));
                    true
                }
            }
        };
        if fired {
            let mut state = shared.lock();
            if state.watch.armed && state.watch.generation == generation {
                state.watch.armed = false;
                shared.notify_due(&mut state);
            }
        }
    }
}

impl Session {
    /// Return a cross-thread waker for this session and make its blocking
    /// polls listen for wakeups and posted messages.
    ///
    /// Call this on the owner thread before handing the waker to other
    /// threads. Every clone shares one queue; wakes and posts after the
    /// session closes are rejected.
    ///
    /// ```
    /// use termite::{Session, Size, Theme};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
    /// let waker = session.waker();
    /// std::thread::spawn(move || waker.post_text(7, "done"))
    ///     .join()
    ///     .expect("the worker thread")
    ///     .expect("the session is open");
    /// let message = session.poll_posted()?.expect("a posted message");
    /// assert_eq!((message.tag, message.payload.as_deref()), (7, Some("done")));
    /// # Ok(())
    /// # }
    /// ```
    pub fn waker(&mut self) -> Waker {
        self.event_loop.waker()
    }

    /// Read the oldest posted message, if any. Owner thread only.
    pub fn poll_posted(&mut self) -> Result<Option<PostedMessage>, Error> {
        self.ensure_open()?;
        let message = self.event_loop.pop_posted();
        if message.is_none() {
            self.rearm_idle()?;
        }
        Ok(message)
    }

    /// Queue a message from the owner thread, exactly as [`Waker::post`]
    /// would from another thread. Like [`Session::waker`], it makes blocking
    /// polls listen for wakeups.
    pub fn post(&mut self, tag: u64, payload: Option<String>) -> Result<(), Error> {
        self.ensure_open()?;
        self.event_loop
            .post(PostedMessage { tag, payload })
            .map_err(|error| match error {
                PostError::Closed => Error::Closed,
                PostError::Full | PostError::TooLarge => Error::InvalidTask,
            })
    }

    /// Wake the session from its owner thread, exactly as [`Waker::wake`]
    /// would from another thread: the next poll returns at once.
    pub fn wake(&mut self) -> Result<(), Error> {
        self.ensure_open()?;
        if self.event_loop.wake() {
            Ok(())
        } else {
            Err(Error::Closed)
        }
    }

    /// How long an external loop may sleep before the session needs
    /// servicing: zero when input, a posted message, a wake or a runtime
    /// result is already pending, otherwise the time until the earliest
    /// timer, animation frame, toast expiry, tooltip reveal or (live) clock
    /// repaint. `None` means only external events can produce work.
    ///
    /// Headless sessions measure the time on their manual clock, so the
    /// value is how far `advance_clock` must move. Owner thread only.
    pub fn next_deadline(&mut self) -> Result<Option<Duration>, Error> {
        self.ensure_open()?;
        Ok(self.service_deadline())
    }

    /// Return the OS readiness handle: a file descriptor on Unix, an event
    /// `HANDLE` on Windows. It becomes ready (readable, or signalled) while
    /// terminal input, a posted message, a wake, a finished worker or a due
    /// deadline needs servicing; injected input makes a headless session
    /// ready. After it is ready, call the non-blocking polls until each
    /// returns nothing, which re-arms it. Spurious readiness is allowed.
    ///
    /// Live sessions start one helper thread that watches the terminal. The
    /// handle stays owned by the session: do not close or read it, and stop
    /// waiting on it once the session closes. Owner thread only.
    #[cfg(any(unix, windows))]
    #[cfg_attr(docsrs, doc(cfg(any(unix, windows))))]
    pub fn wait_handle(&mut self) -> Result<RawWaitHandle, Error> {
        self.ensure_open()?;
        let handle = self.event_loop.wait_handle()?;
        self.rearm_idle()?;
        Ok(handle)
    }

    /// Wait for the next event without blocking the thread: input, a posted
    /// message, a runtime result, a wake or a due frame. It works with any
    /// executor; the session wakes the task from posting threads, finished
    /// workers and (for a live terminal) a helper thread that watches input
    /// and deadlines. Headless deadlines follow the manual clock, so they
    /// never fire on their own.
    pub fn next_event(&mut self) -> NextEvent<'_> {
        NextEvent { session: self }
    }

    /// An event stream over this session. With the `futures` feature it
    /// implements `futures_core::Stream`; [`Events::session`] reaches the
    /// session between items, for example to draw.
    pub fn events(&mut self) -> Events<'_> {
        Events { session: self }
    }

    /// Poll for the next event from a hand-written future or executor.
    pub fn poll_next_event(&mut self, cx: &mut Context<'_>) -> Poll<Result<SessionEvent, Error>> {
        self.event_loop.waker();
        match self.try_next_event() {
            Ok(Some(event)) => return Poll::Ready(Ok(event)),
            Ok(None) => {}
            Err(error) => return Poll::Ready(Err(error)),
        }
        self.event_loop.register_task(cx.waker());
        // A post that raced the first check has already woken the task.
        match self.try_next_event() {
            Ok(Some(event)) => return Poll::Ready(Ok(event)),
            Ok(None) => {}
            Err(error) => return Poll::Ready(Err(error)),
        }
        match self.arm_wait() {
            Ok(()) => Poll::Pending,
            Err(error) => Poll::Ready(Err(error)),
        }
    }

    /// One non-blocking pass over the event sources, rotating which source
    /// goes first so none starves the others.
    fn try_next_event(&mut self) -> Result<Option<SessionEvent>, Error> {
        self.ensure_open()?;
        if self.event_loop.take_woken() {
            return Ok(Some(SessionEvent::Woken));
        }
        let turn = self.event_loop.next_turn();
        for offset in 0..3 {
            match (turn + offset) % 3 {
                0 => {
                    if let Some(message) = self.event_loop.pop_posted() {
                        return Ok(Some(SessionEvent::Posted(message)));
                    }
                }
                1 => loop {
                    if let Some(routed) = self.poll_interaction(Duration::ZERO)? {
                        return Ok(Some(SessionEvent::Input(routed)));
                    }
                    // A filtered input is not idleness: keep reading.
                    if self.input_idle {
                        break;
                    }
                },
                _ => {
                    self.event_loop.clear_runtime_pending();
                    if let Some(event) = self.poll_runtime()? {
                        return Ok(Some(SessionEvent::Runtime(event)));
                    }
                }
            }
        }
        let now = self.scheduler.now();
        if self.settle_transitions(now)
            || self
                .visual_deadline()
                .is_some_and(|deadline| deadline <= now)
        {
            return Ok(Some(SessionEvent::Frame));
        }
        Ok(None)
    }

    /// Arm the wakeup sources for a pending `next_event`.
    fn arm_wait(&mut self) -> Result<(), Error> {
        let deadline = self.service_deadline();
        let (live, watch_input) = self.loop_mode();
        self.event_loop
            .rearm(false, deadline, live, watch_input)
            .map_err(Error::Io)
    }

    /// Re-arm an existing readiness handle after a poll found nothing.
    pub(crate) fn rearm_idle(&mut self) -> Result<(), Error> {
        if !self.event_loop.has_wait_handle() || matches!(&self.mode, crate::Mode::Closed) {
            return Ok(());
        }
        let pending = !self.input_idle;
        let deadline = self.service_deadline();
        let (live, watch_input) = self.loop_mode();
        self.event_loop
            .rearm(pending, deadline, live, watch_input)
            .map_err(Error::Io)
    }

    /// Whether the session has a live terminal (realtime deadlines) and
    /// whether its input is watched.
    fn loop_mode(&self) -> (bool, bool) {
        match &self.mode {
            crate::Mode::Live(_) => (true, true),
            crate::Mode::Suspended(_) => (true, false),
            crate::Mode::Headless | crate::Mode::Closed => (false, false),
        }
    }

    /// The time until the session needs servicing; see `next_deadline`.
    pub(crate) fn service_deadline(&mut self) -> Option<Duration> {
        if self.event_loop.woken()
            || self.event_loop.has_posted()
            || !self.input.is_empty()
            || self.scheduler.has_ready()
        {
            return Some(Duration::ZERO);
        }
        let now = self.scheduler.now();
        if self.settle_transitions(now) {
            return Some(Duration::ZERO);
        }
        let mut deadline = [self.scheduler.next_deadline(), self.visual_deadline()]
            .into_iter()
            .flatten()
            .min()
            .map(|at| at.saturating_sub(now));
        if matches!(&self.mode, crate::Mode::Live(_)) {
            let refresh = self
                .clock_refresh_wait()
                .into_iter()
                .chain(self.loading_refresh_wait())
                .chain(
                    self.devtools_serving()
                        .then_some(crate::devtools::SERVICE_INTERVAL),
                )
                .min();
            deadline = match (deadline, refresh) {
                (Some(deadline), Some(refresh)) => Some(deadline.min(refresh)),
                (deadline, refresh) => deadline.or(refresh),
            };
        }
        deadline
    }

    /// Retire finished transitions, so a completed animation asks for its
    /// final frame once instead of every frame interval.
    fn settle_transitions(&mut self, now: Duration) -> bool {
        let settled = self.timeline.settle(now);
        if settled {
            self.invalidate(crate::Invalidation::Layout);
        }
        settled
    }

    /// The session-clock time of the next visual change that needs a draw:
    /// an animation frame, a toast expiry or a tooltip reveal.
    fn visual_deadline(&self) -> Option<Duration> {
        let animating = self.timeline.active()
            || self.styles.motion.active()
            || !self.scroll_motion.is_empty()
            || self.has_widget_motion;
        let frame = animating.then(|| {
            self.motion_frame_time.map_or(Duration::ZERO, |painted| {
                painted.saturating_add(ANIMATION_FRAME_INTERVAL)
            })
        });
        [
            frame,
            self.notifications.next_expiry(),
            self.tooltip_reveal_time(),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

/// The future returned by [`Session::next_event`].
#[must_use = "futures do nothing unless awaited"]
pub struct NextEvent<'a> {
    session: &'a mut Session,
}

impl Future for NextEvent<'_> {
    type Output = Result<SessionEvent, Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.session.poll_next_event(cx)
    }
}

/// An event stream over a borrowed session; see [`Session::events`].
pub struct Events<'a> {
    session: &'a mut Session,
}

impl Events<'_> {
    /// The session, for drawing or updates between events.
    pub fn session(&mut self) -> &mut Session {
        self.session
    }

    /// Wait for the next event; `None` once the session has closed.
    pub async fn next(&mut self) -> Option<Result<SessionEvent, Error>> {
        std::future::poll_fn(|cx| self.poll_item(cx)).await
    }

    fn poll_item(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<SessionEvent, Error>>> {
        match self.session.poll_next_event(cx) {
            Poll::Ready(Err(Error::Closed)) => Poll::Ready(None),
            Poll::Ready(result) => Poll::Ready(Some(result)),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(feature = "futures")]
#[cfg_attr(docsrs, doc(cfg(feature = "futures")))]
impl futures_core::Stream for Events<'_> {
    type Item = Result<SessionEvent, Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.poll_item(cx)
    }
}

/// OS primitives: a self-pipe on Unix and a manual-reset event on Windows.
#[cfg(unix)]
pub(crate) mod os {
    use std::{
        io,
        os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
        sync::OnceLock,
        time::Duration,
    };

    pub(crate) type Raw = RawFd;

    pub(crate) enum Wait {
        Ready(usize),
        Timeout,
        Interrupted,
    }

    /// A nonblocking, close-on-exec pipe whose read end is readable while
    /// signalled.
    pub(crate) struct Notifier {
        read: OwnedFd,
        write: OwnedFd,
    }

    impl Notifier {
        pub(crate) fn new() -> io::Result<Self> {
            let mut fds = [0; 2];
            // SAFETY: `pipe` writes two descriptors into the owned array.
            if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: both descriptors were just created and are owned here.
            let (read, write) =
                unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
            for fd in [read.as_raw_fd(), write.as_raw_fd()] {
                configure(fd)?;
            }
            Ok(Self { read, write })
        }

        pub(crate) fn signal(&self) {
            signal_fd(self.write.as_raw_fd());
        }

        pub(crate) fn drain(&self) {
            let mut buffer = [0_u8; 64];
            loop {
                // SAFETY: the buffer is writable for its length.
                let read = unsafe {
                    libc::read(
                        self.read.as_raw_fd(),
                        buffer.as_mut_ptr().cast(),
                        buffer.len(),
                    )
                };
                if read > 0 {
                    continue;
                }
                if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
        }

        pub(crate) fn raw(&self) -> Raw {
            self.read.as_raw_fd()
        }
    }

    /// Write one byte; a full pipe is already readable. Async-signal-safe.
    fn signal_fd(fd: RawFd) {
        let byte = 1_u8;
        // SAFETY: one readable byte; `write` is async-signal-safe.
        unsafe { libc::write(fd, (&raw const byte).cast(), 1) };
    }

    fn configure(fd: RawFd) -> io::Result<()> {
        // SAFETY: plain flag queries and updates on an owned descriptor.
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
                return Err(io::Error::last_os_error());
            }
            let flags = libc::fcntl(fd, libc::F_GETFD);
            if flags < 0 || libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// The terminal input a live session reads.
    pub(crate) fn terminal_input() -> Raw {
        libc::STDIN_FILENO
    }

    /// A process-wide pipe that a `SIGWINCH` action signals, registered
    /// once next to Crossterm's own resize handler.
    pub(crate) fn resize_notifier() -> Option<&'static Notifier> {
        static RESIZE: OnceLock<Option<Notifier>> = OnceLock::new();
        RESIZE
            .get_or_init(|| {
                let notifier = Notifier::new().ok()?;
                let fd = notifier.write.as_raw_fd();
                // SAFETY: the action only calls `write`, which is
                // async-signal-safe, on a descriptor that is never closed.
                unsafe { signal_hook_registry::register(libc::SIGWINCH, move || signal_fd(fd)) }
                    .ok()?;
                Some(notifier)
            })
            .as_ref()
    }

    /// Wait until one descriptor is readable. Uses `select`, because macOS
    /// `poll` does not support terminal devices, and falls back to `poll`
    /// for descriptors beyond `FD_SETSIZE`.
    // FD_SETSIZE is a `usize` on Linux and macOS but a C integer elsewhere.
    #[allow(clippy::unnecessary_cast)]
    pub(crate) fn wait(fds: &[Raw], timeout: Option<Duration>) -> io::Result<Wait> {
        if fds
            .iter()
            .any(|&fd| fd < 0 || fd as usize >= libc::FD_SETSIZE as usize)
        {
            return wait_poll(fds, timeout);
        }
        // SAFETY: the set is zeroed and only holds descriptors below FD_SETSIZE.
        unsafe {
            let mut set: libc::fd_set = std::mem::zeroed();
            libc::FD_ZERO(&mut set);
            for &fd in fds {
                libc::FD_SET(fd, &mut set);
            }
            let mut time = timeout.map(|timeout| libc::timeval {
                tv_sec: timeout.as_secs().min(i32::MAX as u64) as libc::time_t,
                tv_usec: libc::suseconds_t::from(timeout.subsec_micros() as i32),
            });
            let highest = fds.iter().copied().max().unwrap_or(0);
            let result = libc::select(
                highest + 1,
                &mut set,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                time.as_mut()
                    .map_or(std::ptr::null_mut(), std::ptr::from_mut),
            );
            if result < 0 {
                let error = io::Error::last_os_error();
                return if error.kind() == io::ErrorKind::Interrupted {
                    Ok(Wait::Interrupted)
                } else {
                    Err(error)
                };
            }
            if result == 0 {
                return Ok(Wait::Timeout);
            }
            Ok(fds
                .iter()
                .position(|&fd| libc::FD_ISSET(fd, &set))
                .map_or(Wait::Interrupted, Wait::Ready))
        }
    }

    fn wait_poll(fds: &[Raw], timeout: Option<Duration>) -> io::Result<Wait> {
        let mut entries: Vec<libc::pollfd> = fds
            .iter()
            .map(|&fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let milliseconds = timeout.map_or(-1, |timeout| {
            timeout
                .as_millis()
                .saturating_add(u128::from(
                    !timeout.subsec_nanos().is_multiple_of(1_000_000),
                ))
                .min(i32::MAX as u128) as i32
        });
        // SAFETY: the entries are valid for their length.
        let result = unsafe {
            libc::poll(
                entries.as_mut_ptr(),
                entries.len() as libc::nfds_t,
                milliseconds,
            )
        };
        if result < 0 {
            let error = io::Error::last_os_error();
            return if error.kind() == io::ErrorKind::Interrupted {
                Ok(Wait::Interrupted)
            } else {
                Err(error)
            };
        }
        if result == 0 {
            return Ok(Wait::Timeout);
        }
        Ok(entries
            .iter()
            .position(|entry| entry.revents != 0)
            .map_or(Wait::Interrupted, Wait::Ready))
    }
}

/// OS primitives: a self-pipe on Unix and a manual-reset event on Windows.
#[cfg(windows)]
pub(crate) mod os {
    use std::{ffi::c_void, io, time::Duration};

    pub(crate) type Raw = *mut c_void;

    pub(crate) enum Wait {
        Ready(usize),
        Timeout,
        #[allow(dead_code)]
        Interrupted,
    }

    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_TIMEOUT: u32 = 258;
    const WAIT_FAILED: u32 = 0xFFFF_FFFF;
    const INFINITE: u32 = 0xFFFF_FFFF;
    const STD_INPUT_HANDLE: u32 = -10_i32 as u32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(
            attributes: *mut c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> Raw;
        fn SetEvent(event: Raw) -> i32;
        fn ResetEvent(event: Raw) -> i32;
        fn CloseHandle(handle: Raw) -> i32;
        fn WaitForMultipleObjects(count: u32, handles: *const Raw, wait_all: i32, ms: u32) -> u32;
        fn GetStdHandle(which: u32) -> Raw;
    }

    /// A manual-reset event that stays signalled until drained.
    pub(crate) struct Notifier {
        event: Raw,
    }

    // SAFETY: event handles may be signalled and waited on from any thread.
    unsafe impl Send for Notifier {}
    // SAFETY: as above; SetEvent and ResetEvent are thread-safe.
    unsafe impl Sync for Notifier {}

    impl Notifier {
        pub(crate) fn new() -> io::Result<Self> {
            // SAFETY: an unnamed manual-reset event, initially unsignalled.
            let event = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
            if event.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { event })
        }

        pub(crate) fn signal(&self) {
            // SAFETY: the event is open for the notifier's lifetime.
            unsafe { SetEvent(self.event) };
        }

        pub(crate) fn drain(&self) {
            // SAFETY: as above.
            unsafe { ResetEvent(self.event) };
        }

        pub(crate) fn raw(&self) -> Raw {
            self.event
        }
    }

    impl Drop for Notifier {
        fn drop(&mut self) {
            // SAFETY: the notifier owns the handle.
            unsafe { CloseHandle(self.event) };
        }
    }

    /// The console input buffer, which is signalled while it holds records.
    pub(crate) fn terminal_input() -> Raw {
        // SAFETY: a plain query of the standard input handle.
        unsafe { GetStdHandle(STD_INPUT_HANDLE) }
    }

    /// The console reports resizes as input records.
    pub(crate) fn resize_notifier() -> Option<&'static Notifier> {
        None
    }

    pub(crate) fn wait(handles: &[Raw], timeout: Option<Duration>) -> io::Result<Wait> {
        let milliseconds = timeout.map_or(INFINITE, |timeout| {
            timeout
                .as_millis()
                .saturating_add(u128::from(
                    !timeout.subsec_nanos().is_multiple_of(1_000_000),
                ))
                .min(u128::from(INFINITE - 1)) as u32
        });
        // SAFETY: the handles are valid for the call and fewer than 64.
        let result = unsafe {
            WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, milliseconds)
        };
        match result {
            WAIT_TIMEOUT => Ok(Wait::Timeout),
            WAIT_FAILED => Err(io::Error::last_os_error()),
            index if (index - WAIT_OBJECT_0) < handles.len() as u32 => {
                Ok(Wait::Ready((index - WAIT_OBJECT_0) as usize))
            }
            // An abandoned mutex cannot occur with events; treat it as ready.
            _ => Ok(Wait::Ready(0)),
        }
    }
}

/// Targets without OS handles (WebAssembly) wake only through the
/// condition variable and task wakers.
#[cfg(not(any(unix, windows)))]
pub(crate) mod os {
    use std::io;

    pub(crate) struct Notifier(std::convert::Infallible);

    impl Notifier {
        #[allow(dead_code)]
        pub(crate) fn new() -> io::Result<Self> {
            Err(io::ErrorKind::Unsupported.into())
        }

        pub(crate) fn signal(&self) {
            match self.0 {}
        }

        pub(crate) fn drain(&self) {
            match self.0 {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posting_respects_the_limits() {
        let mut state = LoopState::default();
        let waker = state.waker();
        assert_eq!(
            waker.post(1, Some("x".repeat(MAX_POSTED_PAYLOAD + 1))),
            Err(PostError::TooLarge)
        );
        for tag in 0..MAX_POSTED_MESSAGES as u64 {
            waker.post(tag, None).unwrap();
        }
        assert_eq!(waker.post(0, None), Err(PostError::Full));
        assert_eq!(state.pop_posted().map(|message| message.tag), Some(0));
        waker.post(7, None).unwrap();
        state.close();
        assert!(waker.is_closed());
        assert!(!waker.wake());
        assert_eq!(waker.post(8, None), Err(PostError::Closed));
        assert_eq!(state.pop_posted(), None);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn notifiers_signal_until_drained() {
        let notifier = os::Notifier::new().unwrap();
        let handles = [notifier.raw()];
        assert!(matches!(
            os::wait(&handles, Some(Duration::ZERO)).unwrap(),
            os::Wait::Timeout
        ));
        notifier.signal();
        notifier.signal();
        assert!(matches!(
            os::wait(&handles, Some(Duration::from_secs(1))).unwrap(),
            os::Wait::Ready(0)
        ));
        // Readiness is level-triggered until drained.
        assert!(matches!(
            os::wait(&handles, Some(Duration::ZERO)).unwrap(),
            os::Wait::Ready(0)
        ));
        notifier.drain();
        assert!(matches!(
            os::wait(&handles, Some(Duration::from_millis(5))).unwrap(),
            os::Wait::Timeout
        ));
    }
}
