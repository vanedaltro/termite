use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::{ComponentId, Error};

/// Identifies a timer or worker within its session.
///
/// The session assigns it: [`Session::schedule_timer`](crate::Session::schedule_timer),
/// [`Session::spawn_worker`](crate::Session::spawn_worker) and the host
/// worker methods return one, and callers pass it back. [`TaskId::get`] is
/// the number the scene protocol and the C ABI use for the same task.
///
/// ```
/// use std::time::Duration;
/// use termite::{Node, Session, Size, Theme};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
/// session.submit(Node::label(1, "tick"))?;
/// let timer = session.schedule_timer(1, Duration::from_secs(1), None, 7)?;
/// assert_eq!(timer.get(), 1);
/// assert!(session.cancel_task(timer)?);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct TaskId(u64);

impl TaskId {
    /// A task id from its protocol number. Only the session assigns ids.
    pub(crate) const fn from_raw(id: u64) -> Self {
        Self(id)
    }

    /// The id's number, as the scene protocol and the C ABI report it.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for TaskId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Scheduling options for a one-shot or repeating owner-scoped timer.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct TimerOptions {
    /// Time before the first tick after scheduling or reset.
    pub delay: Duration,
    /// Time between subsequent ticks, or `None` for a one-shot timer.
    pub repeat: Option<Duration>,
    /// Maximum number of delivered ticks. Omitting this keeps an interval repeating.
    pub ticks: Option<u64>,
    /// Wait for the first resume before starting the initial delay.
    pub paused: bool,
    /// How a repeating timer handles deadlines that have already passed.
    pub missed_ticks: TimerMissedTicks,
    /// A name for diagnostics, such as the inspector's timer list.
    pub name: Option<String>,
}

impl TimerOptions {
    /// A one-shot timer that fires `delay` after it is scheduled.
    ///
    /// ```
    /// use std::time::Duration;
    /// use termite::TimerOptions;
    ///
    /// let every_second = TimerOptions::new(Duration::from_secs(1))
    ///     .with_repeat(Duration::from_secs(1))
    ///     .with_ticks(3);
    /// assert_eq!(every_second.ticks, Some(3));
    /// ```
    pub const fn new(delay: Duration) -> Self {
        Self {
            delay,
            repeat: None,
            ticks: None,
            paused: false,
            missed_ticks: TimerMissedTicks::Coalesce,
            name: None,
        }
    }

    /// Repeat every `interval` after the first tick.
    pub const fn with_repeat(mut self, interval: Duration) -> Self {
        self.repeat = Some(interval);
        self
    }

    /// Stop after `ticks` delivered ticks.
    pub const fn with_ticks(mut self, ticks: u64) -> Self {
        self.ticks = Some(ticks);
        self
    }

    /// Wait for the first resume before starting the initial delay, or not.
    pub const fn with_paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Handle passed deadlines of a repeating timer with `policy`.
    pub const fn with_missed_ticks(mut self, policy: TimerMissedTicks) -> Self {
        self.missed_ticks = policy;
        self
    }

    /// Name the timer for diagnostics.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Determines how repeating timers handle deadlines that have already passed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerMissedTicks {
    /// Deliver one overdue tick and restart the interval from the delivery time.
    #[default]
    Coalesce,
    /// Deliver the newest due slot and discard older ones on the original interval.
    Skip,
    /// Keep overdue ticks available, one event per poll.
    CatchUp,
}

/// State of a pending timer on the session clock.
///
/// New fields may be added in a minor release.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct TimerInfo {
    /// The timer's id.
    pub ticket: TaskId,
    /// The component that owns the timer.
    pub owner: ComponentId,
    /// The name the timer was scheduled with, if any.
    pub name: Option<String>,
    /// Whether the timer is paused.
    pub paused: bool,
    /// When the next tick is due on the session clock, if it is scheduled.
    pub deadline: Option<Duration>,
    /// Ticks left before the timer stops, or `None` for no limit.
    pub remaining: Option<u64>,
    /// Ticks delivered so far.
    pub delivered: u64,
    /// Overdue ticks discarded so far.
    pub skipped: u64,
    /// How the timer handles deadlines that have already passed.
    pub missed_ticks: TimerMissedTicks,
}

/// Timing details captured when a timer event is delivered.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TimerTick {
    /// The name the timer was scheduled with, if any.
    pub name: Option<String>,
    /// When the tick was due on the session clock.
    pub deadline: Duration,
    /// When the session observed the tick on its clock.
    pub observed: Duration,
    /// Ticks delivered so far, including this one.
    pub delivered: u64,
    /// Overdue ticks discarded so far.
    pub skipped: u64,
    /// Ticks left before the timer stops, or `None` for no limit.
    pub remaining: Option<u64>,
}

/// Change the state of a scheduled timer.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerControl {
    /// Hold the next scheduled tick until resume.
    Pause,
    /// Restart a paused timer with its saved deadline, if it has one.
    ///
    /// After a pause longer than the remaining time the saved deadline has
    /// passed, so the next tick is due at once.
    Resume,
    /// Restart a paused timer with its saved deadline moved later by the
    /// time it spent paused, so it continues the time it had left.
    ///
    /// A timer created paused, which has no deadline yet, starts its initial
    /// delay now, like [`TimerControl::Resume`].
    Continue,
    /// Start the initial delay again and restore the original tick limit.
    Reset,
}

/// How a worker finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkResult {
    /// The worker succeeded with this value.
    Completed(u64),
    /// The worker failed with this message.
    Failed(String),
    /// The worker was cancelled before it finished.
    Cancelled,
}

/// A timer tick, worker result or scroll completion for the application.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuntimeEvent {
    /// A timer is due.
    Timer {
        /// The timer's id.
        id: TaskId,
        /// The component that owns the timer.
        owner: ComponentId,
        /// The action the timer was scheduled with.
        action: u64,
    },
    /// A worker finished, failed or was cancelled.
    Worker {
        /// The worker's id.
        id: TaskId,
        /// The component that owns the worker.
        owner: ComponentId,
        /// How it finished.
        result: WorkResult,
    },
    /// Every axis of an animated scroll or reveal reached its destination.
    ScrollComplete {
        /// The scrolled component.
        owner: ComponentId,
        /// The action the scroll was started with.
        action: u64,
    },
}

/// Worker grouping and replacement policy.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct WorkerOptions {
    /// Group identifier within the owner. `None` identifies the unnamed group.
    pub group: Option<u64>,
    /// Cancel existing workers with the same mounted owner and group.
    pub exclusive: bool,
    /// Publish the worker's state changes to the session queue
    /// ([`Session::poll_worker_state`](crate::Session::poll_worker_state)).
    pub notify: bool,
}

impl WorkerOptions {
    /// A worker in the unnamed group that leaves other workers running, the
    /// same as `Default`.
    pub const fn new() -> Self {
        Self {
            group: None,
            exclusive: false,
            notify: false,
        }
    }

    /// Put the worker in `group` within its owner.
    pub const fn with_group(mut self, group: u64) -> Self {
        self.group = Some(group);
        self
    }

    /// Cancel the owner's other workers in the same group, or not.
    pub const fn with_exclusive(mut self, exclusive: bool) -> Self {
        self.exclusive = exclusive;
        self
    }

    /// Publish the worker's state changes to the session queue, or not.
    pub const fn with_notify(mut self, notify: bool) -> Self {
        self.notify = notify;
        self
    }
}

/// A worker awaiting completion or cancellation.
///
/// New fields may be added in a minor release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct WorkerInfo {
    /// The worker's id.
    pub ticket: TaskId,
    /// The component that owns the worker.
    pub owner: ComponentId,
    /// The worker's group within its owner, or `None` for the unnamed group.
    pub group: Option<u64>,
}

/// Worker launch and state notification controls for host work.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct WorkerLaunch {
    /// Start the worker as pending; it runs once the application starts it.
    pub deferred: bool,
    /// Report the worker's state changes as [`WorkerStatusEvent`]s.
    pub notify: bool,
}

impl WorkerLaunch {
    /// A worker that starts at once without state notifications, the same
    /// as `Default`.
    pub const fn new() -> Self {
        Self {
            deferred: false,
            notify: false,
        }
    }

    /// Start the worker as pending until the application starts it, or not.
    pub const fn with_deferred(mut self, deferred: bool) -> Self {
        self.deferred = deferred;
        self
    }

    /// Report the worker's state changes, or not.
    pub const fn with_notify(mut self, notify: bool) -> Self {
        self.notify = notify;
        self
    }
}

/// A worker's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerStatus {
    /// Waiting to start.
    Pending,
    /// Running.
    Running,
    /// Finished with a value.
    Success,
    /// Finished with a failure.
    Error,
    /// Cancelled.
    Cancelled,
}

/// A worker state snapshot or a state transition in ticket and mount scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct WorkerStatusEvent {
    /// The worker.
    #[serde(flatten)]
    pub worker: WorkerInfo,
    /// Its state.
    pub state: WorkerStatus,
}

/// A worker's progress in application-defined units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkerProgress {
    /// Steps completed so far.
    pub completed_steps: u64,
    /// The total number of steps, or `None` when it is not known.
    pub total_steps: Option<u64>,
}

impl WorkerProgress {
    /// Percentage completed, clamped to 100. Unknown or zero totals report zero.
    pub fn percent(self) -> f64 {
        match self.total_steps {
            Some(total) if total > 0 => {
                (self.completed_steps.min(total) as f64 / total as f64) * 100.0
            }
            _ => 0.0,
        }
    }
}

/// Set a known total or explicitly return a worker to indeterminate progress.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(
    tag = "kind",
    content = "steps",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum WorkerTotal {
    /// The worker has this many steps in total.
    Known(u64),
    /// The total is not known.
    Indeterminate,
}

enum WorkerState {
    Active(WorkerProgress),
    Completed,
    Cancelled,
}

/// A cloneable, thread-safe flag that reports whether a worker was cancelled.
#[derive(Clone)]
pub struct Cancellation {
    state: Arc<Mutex<WorkerState>>,
}

impl Cancellation {
    /// Whether the worker was cancelled.
    pub fn is_cancelled(&self) -> bool {
        matches!(
            *self.state.lock().expect("worker state"),
            WorkerState::Cancelled
        )
    }
}

/// Thread-safe progress and cancellation for a native worker.
#[derive(Clone)]
pub struct WorkerContext {
    cancellation: Cancellation,
}

impl WorkerContext {
    fn new() -> Self {
        Self {
            cancellation: Cancellation {
                state: Arc::new(Mutex::new(WorkerState::Active(WorkerProgress::default()))),
            },
        }
    }

    /// A cancellation flag for this worker that can move to other threads.
    pub fn cancellation(&self) -> Cancellation {
        self.cancellation.clone()
    }

    /// Advance completed steps and optionally change the total in one update.
    /// A finished or cancelled worker returns false.
    pub fn update_progress(&self, advance: u64, total: Option<WorkerTotal>) -> bool {
        let mut state = self.cancellation.state.lock().expect("worker state");
        let WorkerState::Active(progress) = &mut *state else {
            return false;
        };
        progress.completed_steps = progress.completed_steps.saturating_add(advance);
        if let Some(total) = total {
            progress.total_steps = match total {
                WorkerTotal::Known(steps) => Some(steps),
                WorkerTotal::Indeterminate => None,
            };
        }
        true
    }

    fn progress(&self) -> Option<WorkerProgress> {
        match *self.cancellation.state.lock().expect("worker state") {
            WorkerState::Active(progress) => Some(progress),
            _ => None,
        }
    }

    fn complete(&self) {
        let mut current = self.cancellation.state.lock().expect("worker state");
        if matches!(*current, WorkerState::Active(_)) {
            *current = WorkerState::Completed;
        }
    }

    fn cancel(&self) {
        *self.cancellation.state.lock().expect("worker state") = WorkerState::Cancelled;
    }
}

struct Timer {
    owner: ComponentId,
    state: TimerState,
    options: TimerOptions,
    remaining: Option<u64>,
    missed_ticks: TimerMissedTicks,
    action: u64,
    name: Option<String>,
    delivered: u64,
    skipped: u64,
}

#[derive(Clone, Copy)]
enum TimerState {
    Scheduled(Duration),
    // An initially paused timer only acquires a deadline when first started.
    // The second field is the session-clock time the timer was paused.
    Paused(Option<Duration>, Duration),
}

impl Timer {
    fn remaining_for(options: &TimerOptions) -> Option<u64> {
        options
            .ticks
            .or_else(|| options.repeat.is_none().then_some(1))
    }

    fn skip_overdue(&mut self, now: Duration) -> bool {
        let (TimerMissedTicks::Skip, TimerState::Scheduled(deadline), Some(interval)) =
            (self.missed_ticks, self.state, self.options.repeat)
        else {
            return true;
        };
        if deadline >= now {
            return true;
        }
        let late = (now - deadline).as_nanos();
        let interval = interval.as_nanos();
        let skipped = late / interval;
        if let Some(remaining) = &mut self.remaining {
            if skipped >= u128::from(*remaining) {
                return false;
            }
            *remaining -= skipped as u64;
        }
        self.skipped = self
            .skipped
            .saturating_add(u64::try_from(skipped).unwrap_or(u64::MAX));
        // Keep the phase and deliver the latest slot even when a live poll arrives late.
        let remainder = late % interval;
        let remainder = Duration::new(
            (remainder / 1_000_000_000) as u64,
            (remainder % 1_000_000_000) as u32,
        );
        self.state = TimerState::Scheduled(now - remainder);
        true
    }
}

struct Worker {
    owner: ComponentId,
    group: Option<u64>,
    context: WorkerContext,
    started: bool,
    notify: bool,
}

impl Worker {
    fn status_event(&self, ticket: TaskId, state: WorkerStatus) -> WorkerStatusEvent {
        WorkerStatusEvent {
            worker: WorkerInfo {
                ticket,
                owner: self.owner,
                group: self.group,
            },
            state,
        }
    }
}

enum Clock {
    Realtime(Instant),
    Manual(Duration),
}

struct Completion {
    id: TaskId,
    result: WorkResult,
}

pub(crate) struct Scheduler {
    clock: Clock,
    next_id: TaskId,
    timers: BTreeMap<TaskId, Timer>,
    workers: BTreeMap<TaskId, Worker>,
    running: HashSet<TaskId>,
    ready: VecDeque<RuntimeEvent>,
    worker_states: VecDeque<WorkerStatusEvent>,
    submit: mpsc::Sender<Completion>,
    output: mpsc::Receiver<Completion>,
    /// Wakes the session's event loop when a worker thread finishes.
    notifier: Option<Arc<crate::event_loop::Shared>>,
}

const MAX_WORKERS: usize = 32;

impl Scheduler {
    pub(crate) fn new(manual: bool) -> Self {
        let (submit, output) = mpsc::channel();
        Self {
            clock: if manual {
                Clock::Manual(Duration::ZERO)
            } else {
                Clock::Realtime(Instant::now())
            },
            next_id: TaskId(1),
            timers: BTreeMap::new(),
            workers: BTreeMap::new(),
            running: HashSet::new(),
            ready: VecDeque::new(),
            worker_states: VecDeque::new(),
            submit,
            output,
            notifier: None,
        }
    }

    pub(crate) fn set_notifier(&mut self, notifier: Arc<crate::event_loop::Shared>) {
        self.notifier = Some(notifier);
    }

    /// Whether a runtime event is ready to poll, collecting finished workers.
    pub(crate) fn has_ready(&mut self) -> bool {
        self.collect_workers();
        !self.ready.is_empty()
    }

    /// The session-clock time of the earliest scheduled timer.
    pub(crate) fn next_deadline(&self) -> Option<Duration> {
        self.timers
            .values()
            .filter_map(|timer| match timer.state {
                TimerState::Scheduled(deadline) => Some(deadline),
                TimerState::Paused(..) => None,
            })
            .min()
    }

    fn allocate_id(&mut self) -> Result<TaskId, Error> {
        let id = self.next_id;
        self.next_id = TaskId(id.0.checked_add(1).ok_or(Error::InvalidTask)?);
        Ok(id)
    }

    pub(crate) fn now(&self) -> Duration {
        match self.clock {
            Clock::Realtime(started) => started.elapsed(),
            Clock::Manual(now) => now,
        }
    }

    pub(crate) fn advance(&mut self, elapsed: Duration) -> Result<(), Error> {
        match &mut self.clock {
            Clock::Manual(now) => {
                *now = now.checked_add(elapsed).ok_or(Error::InvalidTask)?;
                Ok(())
            }
            Clock::Realtime(_) => Err(Error::NotHeadless),
        }
    }

    pub(crate) fn timer(
        &mut self,
        owner: ComponentId,
        options: TimerOptions,
        missed_ticks: TimerMissedTicks,
        action: u64,
        name: Option<String>,
    ) -> Result<TaskId, Error> {
        if options.repeat == Some(Duration::ZERO)
            || options.ticks == Some(0)
            || (options.repeat.is_none() && options.ticks.is_some_and(|ticks| ticks > 1))
        {
            return Err(Error::InvalidTask);
        }
        let state = if options.paused {
            TimerState::Paused(None, self.now())
        } else {
            TimerState::Scheduled(
                self.now()
                    .checked_add(options.delay)
                    .ok_or(Error::InvalidTask)?,
            )
        };
        let id = self.allocate_id()?;
        self.timers.insert(
            id,
            Timer {
                owner,
                state,
                remaining: Timer::remaining_for(&options),
                options,
                missed_ticks,
                action,
                name,
                delivered: 0,
                skipped: 0,
            },
        );
        Ok(id)
    }

    pub(crate) fn timer_info(&self, ticket: TaskId) -> Option<TimerInfo> {
        let timer = self.timers.get(&ticket)?;
        let (paused, deadline) = match timer.state {
            TimerState::Scheduled(deadline) => (false, Some(deadline)),
            TimerState::Paused(deadline, _) => (true, deadline),
        };
        Some(TimerInfo {
            ticket,
            owner: timer.owner,
            name: timer.name.clone(),
            paused,
            deadline,
            remaining: timer.remaining,
            delivered: timer.delivered,
            skipped: timer.skipped,
            missed_ticks: timer.missed_ticks,
        })
    }

    pub(crate) fn control_timer(
        &mut self,
        id: TaskId,
        control: TimerControl,
    ) -> Result<bool, Error> {
        let now = self.now();
        let Some(timer) = self.timers.get_mut(&id) else {
            return Ok(false);
        };
        let from_now = || {
            now.checked_add(timer.options.delay)
                .ok_or(Error::InvalidTask)
        };
        timer.state = match (control, timer.state) {
            (TimerControl::Pause, TimerState::Scheduled(deadline)) => {
                TimerState::Paused(Some(deadline), now)
            }
            (TimerControl::Resume, TimerState::Paused(deadline, _)) => {
                TimerState::Scheduled(match deadline {
                    Some(deadline) => deadline,
                    None => from_now()?,
                })
            }
            (TimerControl::Continue, TimerState::Paused(deadline, since)) => {
                TimerState::Scheduled(match deadline {
                    Some(deadline) => deadline
                        .checked_add(now.saturating_sub(since))
                        .ok_or(Error::InvalidTask)?,
                    None => from_now()?,
                })
            }
            (TimerControl::Reset, _) => {
                let deadline = from_now()?;
                timer.remaining = Timer::remaining_for(&timer.options);
                timer.delivered = 0;
                timer.skipped = 0;
                TimerState::Scheduled(deadline)
            }
            _ => return Ok(false),
        };
        Ok(true)
    }

    pub(crate) fn worker(
        &mut self,
        owner: ComponentId,
        options: WorkerOptions,
        notify: bool,
        work: impl FnOnce(WorkerContext) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        let (id, replaced) = self.prepare_worker(owner, options)?;
        let context = WorkerContext::new();
        let worker = context.clone();
        let submit = self.submit.clone();
        let notifier = self.notifier.clone();
        thread::Builder::new()
            .name("termite-worker".into())
            .spawn(move || {
                let result = match catch_unwind(AssertUnwindSafe(|| work(worker.clone()))) {
                    Ok(Ok(value)) => WorkResult::Completed(value),
                    Ok(Err(error)) => WorkResult::Failed(error),
                    Err(_) => WorkResult::Failed("worker panicked".into()),
                };
                worker.complete();
                if submit.send(Completion { id, result }).is_ok()
                    && let Some(notifier) = notifier
                {
                    notifier.runtime_ready();
                }
            })?;

        self.running.insert(id);
        self.track_worker(
            id,
            Worker {
                owner,
                group: options.group,
                context,
                started: true,
                notify,
            },
            replaced,
        );
        Ok(id)
    }

    pub(crate) fn begin_host_worker(
        &mut self,
        owner: ComponentId,
        options: WorkerOptions,
        launch: WorkerLaunch,
    ) -> Result<TaskId, Error> {
        let (id, replaced) = self.prepare_worker(owner, options)?;
        self.track_worker(
            id,
            Worker {
                owner,
                group: options.group,
                context: WorkerContext::new(),
                started: !launch.deferred,
                notify: launch.notify,
            },
            replaced,
        );
        Ok(id)
    }

    pub(crate) fn finish_host_worker(&mut self, id: TaskId, result: WorkResult) -> bool {
        if self.running.contains(&id) || !self.workers.get(&id).is_some_and(|worker| worker.started)
        {
            return false;
        }
        self.publish(id, result)
    }

    fn prepare_worker(
        &mut self,
        owner: ComponentId,
        options: WorkerOptions,
    ) -> Result<(TaskId, Vec<TaskId>), Error> {
        self.collect_workers();
        let replaced = if options.exclusive {
            self.worker_tickets(owner, |group| group == options.group)
        } else {
            Vec::new()
        };
        // Replaced host tickets free capacity immediately. Native threads
        // still occupy their slots until they exit, even after cancellation.
        let host = self
            .workers
            .keys()
            .filter(|id| !self.running.contains(id) && !replaced.contains(id))
            .count();
        if self.running.len() + host >= MAX_WORKERS {
            return Err(Error::WorkerLimit);
        }
        Ok((self.allocate_id()?, replaced))
    }

    fn track_worker(&mut self, id: TaskId, worker: Worker, replaced: Vec<TaskId>) {
        for previous in replaced {
            self.cancel(previous);
        }
        if worker.notify {
            self.worker_states
                .push_back(worker.status_event(id, WorkerStatus::Pending));
            if worker.started {
                self.worker_states
                    .push_back(worker.status_event(id, WorkerStatus::Running));
            }
        }
        self.workers.insert(id, worker);
    }

    pub(crate) fn start_host_worker(&mut self, id: TaskId) -> bool {
        let Some(worker) = self.workers.get_mut(&id).filter(|worker| !worker.started) else {
            return false;
        };
        worker.started = true;
        if worker.notify {
            self.worker_states
                .push_back(worker.status_event(id, WorkerStatus::Running));
        }
        true
    }

    pub(crate) fn worker_status(&mut self, id: TaskId) -> Option<WorkerStatusEvent> {
        self.collect_workers();
        let worker = self.workers.get(&id)?;
        let state = if worker.started {
            WorkerStatus::Running
        } else {
            WorkerStatus::Pending
        };
        Some(worker.status_event(id, state))
    }

    pub(crate) fn poll_worker_state(&mut self) -> Option<WorkerStatusEvent> {
        self.collect_workers();
        self.worker_states.pop_front()
    }

    pub(crate) fn workers(&mut self) -> Vec<WorkerInfo> {
        self.collect_workers();
        self.workers
            .iter()
            .map(|(&ticket, worker)| WorkerInfo {
                ticket,
                owner: worker.owner,
                group: worker.group,
            })
            .collect()
    }

    pub(crate) fn worker_progress(&mut self, id: TaskId) -> Option<WorkerProgress> {
        self.collect_workers();
        self.workers.get(&id)?.context.progress()
    }

    pub(crate) fn update_host_worker_progress(
        &mut self,
        id: TaskId,
        advance: u64,
        total: Option<WorkerTotal>,
    ) -> bool {
        !self.running.contains(&id)
            && self.workers.get(&id).is_some_and(|worker| {
                worker.started && worker.context.update_progress(advance, total)
            })
    }

    fn worker_tickets(
        &self,
        owner: ComponentId,
        matches_group: impl Fn(Option<u64>) -> bool,
    ) -> Vec<TaskId> {
        self.workers
            .iter()
            .filter(|(_, worker)| worker.owner == owner && matches_group(worker.group))
            .map(|(&id, _)| id)
            .collect()
    }

    pub(crate) fn cancel_workers(&mut self, owner: ComponentId, group: Option<u64>) -> Vec<TaskId> {
        self.collect_workers();
        let tickets = self.worker_tickets(owner, |worker_group| {
            group.is_none_or(|group| worker_group == Some(group))
        });
        for &ticket in &tickets {
            self.cancel(ticket);
        }
        tickets
    }

    pub(crate) fn cancel(&mut self, id: TaskId) -> bool {
        if self.timers.remove(&id).is_some() {
            return true;
        }
        let Some(worker) = self.workers.remove(&id) else {
            return false;
        };
        worker.context.cancel();
        if worker.notify {
            self.worker_states
                .push_back(worker.status_event(id, WorkerStatus::Cancelled));
        }
        self.ready.push_back(RuntimeEvent::Worker {
            id,
            owner: worker.owner,
            result: WorkResult::Cancelled,
        });
        true
    }

    pub(crate) fn push_ready(&mut self, event: RuntimeEvent) {
        self.ready.push_back(event);
    }

    pub(crate) fn unmount(&mut self, owner: ComponentId) {
        self.timers.retain(|_, timer| timer.owner != owner);
        self.worker_states
            .retain(|event| event.worker.owner != owner || event.state == WorkerStatus::Cancelled);
        self.ready.retain(|event| match event {
            RuntimeEvent::Timer { owner: source, .. }
            | RuntimeEvent::ScrollComplete { owner: source, .. } => *source != owner,
            RuntimeEvent::Worker {
                owner: source,
                result,
                ..
            } => *source != owner || *result == WorkResult::Cancelled,
        });
        for id in self.worker_tickets(owner, |_| true) {
            self.cancel(id);
        }
    }

    fn collect_workers(&mut self) {
        for _ in 0..MAX_WORKERS {
            let Ok(completion) = self.output.try_recv() else {
                break;
            };
            self.running.remove(&completion.id);
            self.publish(completion.id, completion.result);
        }
    }

    fn publish(&mut self, id: TaskId, result: WorkResult) -> bool {
        let Some(worker) = self.workers.remove(&id) else {
            return false;
        };
        worker.context.complete();
        if worker.notify {
            let state = match &result {
                WorkResult::Completed(_) => WorkerStatus::Success,
                WorkResult::Failed(_) => WorkerStatus::Error,
                WorkResult::Cancelled => WorkerStatus::Cancelled,
            };
            self.worker_states.push_back(worker.status_event(id, state));
        }
        self.ready.push_back(RuntimeEvent::Worker {
            id,
            owner: worker.owner,
            result,
        });
        true
    }

    pub(crate) fn poll(&mut self) -> Option<RuntimeEvent> {
        self.poll_detailed(false).map(|(event, _)| event)
    }

    pub(crate) fn poll_detailed(
        &mut self,
        details: bool,
    ) -> Option<(RuntimeEvent, Option<TimerTick>)> {
        self.collect_workers();
        if let Some(event) = self.ready.pop_front() {
            return Some((event, None));
        }
        let now = self.now();
        let mut due = None;
        self.timers.retain(|&id, timer| {
            if !timer.skip_overdue(now) {
                return false;
            }
            if let TimerState::Scheduled(deadline) = timer.state
                && deadline <= now
                && due.is_none_or(|current| (deadline, id) < current)
            {
                due = Some((deadline, id));
            }
            true
        });
        let (deadline, id) = due?;
        let timer = self.timers.get_mut(&id).expect("due timer is retained");
        let event = RuntimeEvent::Timer {
            id,
            owner: timer.owner,
            action: timer.action,
        };
        if let Some(remaining) = &mut timer.remaining {
            *remaining -= 1;
        }
        timer.delivered = timer.delivered.saturating_add(1);
        let tick = details.then(|| TimerTick {
            name: timer.name.clone(),
            deadline,
            observed: now,
            delivered: timer.delivered,
            skipped: timer.skipped,
            remaining: timer.remaining,
        });
        let anchor = match timer.missed_ticks {
            TimerMissedTicks::Coalesce => now,
            TimerMissedTicks::Skip | TimerMissedTicks::CatchUp => deadline,
        };
        let next = timer
            .options
            .repeat
            .and_then(|interval| anchor.checked_add(interval));
        if let Some(next) = next.filter(|_| timer.remaining != Some(0)) {
            timer.state = TimerState::Scheduled(next);
        } else {
            self.timers.remove(&id);
        }
        Some((event, tick))
    }

    pub(crate) fn close(&mut self) {
        self.timers.clear();
        self.ready.clear();
        self.worker_states.clear();
        for (_, worker) in std::mem::take(&mut self.workers) {
            worker.context.cancel();
        }
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn interval_timer(scheduler: &mut Scheduler, delay: u64, paused: bool) -> TaskId {
        let owner = ComponentId {
            key: 1,
            generation: 1,
        };
        let options = TimerOptions {
            delay: Duration::from_millis(delay),
            repeat: Some(Duration::from_millis(10)),
            ticks: None,
            paused,
            missed_ticks: TimerMissedTicks::Coalesce,
            name: None,
        };
        scheduler
            .timer(owner, options, TimerMissedTicks::Coalesce, 7, None)
            .unwrap()
    }

    fn advance_ms(scheduler: &mut Scheduler, millis: u64) {
        scheduler.advance(Duration::from_millis(millis)).unwrap();
    }

    #[test]
    fn continue_shifts_the_deadline_by_the_paused_time() {
        let mut scheduler = Scheduler::new(true);
        let id = interval_timer(&mut scheduler, 10, false);
        advance_ms(&mut scheduler, 4);
        assert!(scheduler.control_timer(id, TimerControl::Pause).unwrap());
        advance_ms(&mut scheduler, 1000);
        assert!(scheduler.control_timer(id, TimerControl::Continue).unwrap());
        assert!(!scheduler.control_timer(id, TimerControl::Continue).unwrap());
        assert_eq!(
            scheduler.timer_info(id).unwrap().deadline,
            Some(Duration::from_millis(1010))
        );
        assert_eq!(scheduler.poll(), None);
        advance_ms(&mut scheduler, 5);
        assert_eq!(scheduler.poll(), None);
        advance_ms(&mut scheduler, 1);
        assert!(matches!(
            scheduler.poll(),
            Some(RuntimeEvent::Timer { id: ticket, .. }) if ticket == id
        ));
    }

    #[test]
    fn resume_keeps_the_saved_deadline_after_a_long_pause() {
        let mut scheduler = Scheduler::new(true);
        let id = interval_timer(&mut scheduler, 10, false);
        advance_ms(&mut scheduler, 4);
        assert!(scheduler.control_timer(id, TimerControl::Pause).unwrap());
        advance_ms(&mut scheduler, 1000);
        assert!(scheduler.control_timer(id, TimerControl::Resume).unwrap());
        assert!(matches!(
            scheduler.poll(),
            Some(RuntimeEvent::Timer { id: ticket, .. }) if ticket == id
        ));
    }

    #[test]
    fn continue_starts_the_initial_delay_of_a_timer_created_paused() {
        let mut scheduler = Scheduler::new(true);
        let id = interval_timer(&mut scheduler, 20, true);
        advance_ms(&mut scheduler, 500);
        assert!(scheduler.control_timer(id, TimerControl::Continue).unwrap());
        assert_eq!(
            scheduler.timer_info(id).unwrap().deadline,
            Some(Duration::from_millis(520))
        );
        advance_ms(&mut scheduler, 19);
        assert_eq!(scheduler.poll(), None);
        advance_ms(&mut scheduler, 1);
        assert!(scheduler.poll().is_some());
    }

    #[test]
    fn continue_after_pausing_an_overdue_timer_delivers_at_once() {
        let mut scheduler = Scheduler::new(true);
        let id = interval_timer(&mut scheduler, 10, false);
        advance_ms(&mut scheduler, 15);
        assert!(scheduler.control_timer(id, TimerControl::Pause).unwrap());
        advance_ms(&mut scheduler, 100);
        assert!(scheduler.control_timer(id, TimerControl::Continue).unwrap());
        assert_eq!(
            scheduler.timer_info(id).unwrap().deadline,
            Some(Duration::from_millis(110))
        );
        assert!(scheduler.poll().is_some());
    }

    #[test]
    fn continue_leaves_a_scheduled_timer_alone() {
        let mut scheduler = Scheduler::new(true);
        let id = interval_timer(&mut scheduler, 10, false);
        assert!(!scheduler.control_timer(id, TimerControl::Continue).unwrap());
        assert!(
            !scheduler
                .control_timer(TaskId(99), TimerControl::Continue)
                .unwrap()
        );
        assert_eq!(
            scheduler.timer_info(id).unwrap().deadline,
            Some(Duration::from_millis(10))
        );
    }

    #[test]
    fn native_worker_notifications_precede_the_terminal_state() {
        let mut scheduler = Scheduler::new(true);
        let owner = ComponentId {
            key: 8,
            generation: 1,
        };
        let id = scheduler
            .worker(owner, WorkerOptions::default(), true, |_| Ok(42))
            .unwrap();
        for state in [WorkerStatus::Pending, WorkerStatus::Running] {
            let event = scheduler.poll_worker_state().unwrap();
            assert_eq!(
                (event.worker.ticket, event.worker.owner, event.state),
                (id, owner, state)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let event = loop {
            if let Some(event) = scheduler.poll_worker_state() {
                break event;
            }
            assert!(Instant::now() < deadline, "worker did not complete");
            thread::yield_now();
        };
        assert_eq!(event.state, WorkerStatus::Success);
        assert_eq!(
            scheduler.poll(),
            Some(RuntimeEvent::Worker {
                id,
                owner,
                result: WorkResult::Completed(42),
            })
        );
    }

    #[test]
    fn unmount_discards_late_worker_results() {
        let mut scheduler = Scheduler::new(true);
        let owner = ComponentId {
            key: 8,
            generation: 1,
        };
        let options = WorkerOptions {
            group: Some(42),
            exclusive: true,
            notify: false,
        };
        let (release, wait) = mpsc::channel();
        let (observed, notices) = mpsc::channel();
        let first = scheduler
            .worker(owner, options, false, move |cancel| {
                wait.recv().unwrap();
                observed.send(cancel.cancellation().is_cancelled()).unwrap();
                Ok(1)
            })
            .unwrap();
        let (release_next, wait_next) = mpsc::channel();
        let second = scheduler
            .worker(owner, options, false, move |cancel| {
                wait_next.recv().unwrap();
                assert!(cancel.cancellation().is_cancelled());
                Ok(2)
            })
            .unwrap();
        scheduler.unmount(owner);
        for id in [first, second] {
            assert_eq!(
                scheduler.poll(),
                Some(RuntimeEvent::Worker {
                    id,
                    owner,
                    result: WorkResult::Cancelled,
                })
            );
        }

        release.send(()).unwrap();
        release_next.send(()).unwrap();
        assert!(notices.recv_timeout(Duration::from_secs(1)).unwrap());
        let late: Vec<_> = (0..2)
            .map(|_| {
                scheduler
                    .output
                    .recv_timeout(Duration::from_secs(1))
                    .unwrap()
            })
            .collect();
        for completion in late {
            assert!(matches!(completion.result, WorkResult::Completed(1 | 2)));
            assert!(!scheduler.workers.contains_key(&completion.id));
            scheduler.submit.send(completion).unwrap();
            assert_eq!(scheduler.poll(), None);
        }
        assert!(scheduler.running.is_empty());
    }

    #[test]
    fn full_scheduler_reuses_a_host_slot_but_keeps_a_running_thread_slot() {
        let mut scheduler = Scheduler::new(true);
        let owner = ComponentId {
            key: 8,
            generation: 1,
        };
        let (release, wait) = mpsc::channel();
        let native_options = WorkerOptions {
            group: Some(1),
            exclusive: true,
            notify: false,
        };
        let native = scheduler
            .worker(owner, native_options, false, move |cancel| {
                wait.recv().unwrap();
                Ok(u64::from(cancel.cancellation().is_cancelled()))
            })
            .unwrap();
        let host_options = WorkerOptions {
            group: Some(2),
            exclusive: true,
            notify: false,
        };
        let host = scheduler
            .begin_host_worker(owner, host_options, WorkerLaunch::default())
            .unwrap();
        for _ in 0..MAX_WORKERS - 2 {
            scheduler
                .begin_host_worker(owner, WorkerOptions::default(), WorkerLaunch::default())
                .unwrap();
        }

        assert!(matches!(
            scheduler.begin_host_worker(owner, native_options, WorkerLaunch::default()),
            Err(Error::WorkerLimit)
        ));
        assert!(scheduler.workers.contains_key(&native));
        assert_eq!(scheduler.poll(), None);
        let replacement = scheduler
            .begin_host_worker(owner, host_options, WorkerLaunch::default())
            .unwrap();
        assert_eq!(replacement, TaskId((MAX_WORKERS + 1) as u64));
        assert!(!scheduler.finish_host_worker(host, WorkResult::Completed(42)));
        assert_eq!(
            scheduler.poll(),
            Some(RuntimeEvent::Worker {
                id: host,
                owner,
                result: WorkResult::Cancelled,
            })
        );
        assert_eq!(scheduler.workers().len(), MAX_WORKERS);
        release.send(()).unwrap();
        let completion = scheduler
            .output
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        assert_eq!(completion.id, native);
        assert_eq!(completion.result, WorkResult::Completed(0));
    }

    #[test]
    fn native_progress_is_thread_safe_and_stops_on_completion_or_cancellation() {
        let mut scheduler = Scheduler::new(true);
        let owner = ComponentId {
            key: 8,
            generation: 1,
        };
        let (release, wait) = mpsc::channel();
        let (report, reported) = mpsc::channel();
        let id = scheduler
            .worker(owner, WorkerOptions::default(), false, move |context| {
                assert!(context.update_progress(2, Some(WorkerTotal::Known(5))));
                report.send(context.clone()).unwrap();
                wait.recv().unwrap();
                Ok(42)
            })
            .unwrap();
        let context = reported.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(
            scheduler.worker_progress(id),
            Some(WorkerProgress {
                completed_steps: 2,
                total_steps: Some(5)
            })
        );
        assert!(!scheduler.update_host_worker_progress(id, 1, None));
        release.send(()).unwrap();
        let completion = scheduler
            .output
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        assert_eq!(completion.result, WorkResult::Completed(42));
        assert!(!context.update_progress(1, None));
        assert!(!context.cancellation().is_cancelled());
        assert_eq!(scheduler.worker_progress(id), None);

        let id = scheduler
            .begin_host_worker(owner, WorkerOptions::default(), WorkerLaunch::default())
            .unwrap();
        let context = scheduler.workers.get(&id).unwrap().context.clone();
        assert!(scheduler.update_host_worker_progress(id, u64::MAX, Some(WorkerTotal::Known(8))));
        assert!(scheduler.update_host_worker_progress(id, 1, None));
        let progress = scheduler.worker_progress(id).unwrap();
        assert_eq!(progress.completed_steps, u64::MAX);
        assert_eq!(progress.percent(), 100.0);
        assert!(scheduler.cancel(id));
        assert!(!context.update_progress(1, None));
        assert!(context.cancellation().is_cancelled());
    }
}
