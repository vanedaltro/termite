use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{ComponentId, Error};

pub type TaskId = u64;

/// Scheduling options for a one-shot or repeating owner-scoped timer.
#[derive(Debug, Clone, Copy, Default)]
pub struct TimerOptions {
    /// Time before the first tick after scheduling or reset.
    pub delay: Duration,
    /// Time between subsequent ticks, or `None` for a one-shot timer.
    pub repeat: Option<Duration>,
    /// Maximum number of delivered ticks. Omitting this keeps an interval repeating.
    pub ticks: Option<u64>,
    /// Wait for the first resume before starting the initial delay.
    pub paused: bool,
}

/// Change the state of a scheduled timer.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerControl {
    /// Hold the next scheduled tick until resume.
    Pause,
    /// Restart a paused timer with its saved deadline, if it has one.
    Resume,
    /// Start the initial delay again and restore the original tick limit.
    Reset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkResult {
    Completed(u64),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeEvent {
    Timer {
        id: TaskId,
        owner: ComponentId,
        action: u64,
    },
    Worker {
        id: TaskId,
        owner: ComponentId,
        result: WorkResult,
    },
}

#[derive(Clone)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

struct Timer {
    owner: ComponentId,
    state: TimerState,
    options: TimerOptions,
    remaining: Option<u64>,
    action: u64,
}

#[derive(Clone, Copy)]
enum TimerState {
    Scheduled(Duration),
    // An initially paused timer only acquires a deadline when first started.
    Paused(Option<Duration>),
}

struct Worker {
    owner: ComponentId,
    group: Option<u64>,
    cancellation: Cancellation,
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
    submit: mpsc::Sender<Completion>,
    output: mpsc::Receiver<Completion>,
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
            next_id: 1,
            timers: BTreeMap::new(),
            workers: BTreeMap::new(),
            running: HashSet::new(),
            ready: VecDeque::new(),
            submit,
            output,
        }
    }

    fn allocate_id(&mut self) -> Result<TaskId, Error> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or(Error::InvalidTask)?;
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
        action: u64,
    ) -> Result<TaskId, Error> {
        if options.repeat == Some(Duration::ZERO)
            || options.ticks == Some(0)
            || (options.repeat.is_none() && options.ticks.is_some_and(|ticks| ticks > 1))
        {
            return Err(Error::InvalidTask);
        }
        let state = if options.paused {
            TimerState::Paused(None)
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
                options,
                remaining: options.ticks,
                action,
            },
        );
        Ok(id)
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
                TimerState::Paused(Some(deadline))
            }
            (TimerControl::Resume, TimerState::Paused(deadline)) => {
                TimerState::Scheduled(match deadline {
                    Some(deadline) => deadline,
                    None => from_now()?,
                })
            }
            (TimerControl::Reset, _) => {
                let deadline = from_now()?;
                timer.remaining = timer.options.ticks;
                TimerState::Scheduled(deadline)
            }
            _ => return Ok(false),
        };
        Ok(true)
    }

    pub(crate) fn worker(
        &mut self,
        owner: ComponentId,
        group: Option<u64>,
        work: impl FnOnce(Cancellation) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        self.collect_workers();
        self.check_worker_capacity()?;

        let id = self.allocate_id()?;
        let cancellation = Cancellation(Arc::new(AtomicBool::new(false)));
        let token = cancellation.clone();
        let submit = self.submit.clone();
        thread::Builder::new()
            .name("termite-worker".into())
            .spawn(move || {
                let result = match catch_unwind(AssertUnwindSafe(|| work(token))) {
                    Ok(Ok(value)) => WorkResult::Completed(value),
                    Ok(Err(error)) => WorkResult::Failed(error),
                    Err(_) => WorkResult::Failed("worker panicked".into()),
                };
                let _ = submit.send(Completion { id, result });
            })?;

        self.running.insert(id);
        self.track_worker(id, owner, group, cancellation);
        Ok(id)
    }

    pub(crate) fn begin_host_worker(
        &mut self,
        owner: ComponentId,
        group: Option<u64>,
    ) -> Result<TaskId, Error> {
        self.collect_workers();
        self.check_worker_capacity()?;
        let id = self.allocate_id()?;
        self.track_worker(
            id,
            owner,
            group,
            Cancellation(Arc::new(AtomicBool::new(false))),
        );
        Ok(id)
    }

    pub(crate) fn finish_host_worker(&mut self, id: TaskId, result: WorkResult) -> bool {
        if self.running.contains(&id) {
            return false;
        }
        self.publish(id, result)
    }

    fn check_worker_capacity(&self) -> Result<(), Error> {
        let host = self
            .workers
            .keys()
            .filter(|id| !self.running.contains(id))
            .count();
        if self.running.len() + host >= MAX_WORKERS {
            return Err(Error::WorkerLimit);
        }
        Ok(())
    }

    fn track_worker(
        &mut self,
        id: TaskId,
        owner: ComponentId,
        group: Option<u64>,
        cancellation: Cancellation,
    ) {
        if group.is_some() {
            let previous = self.workers.iter().find_map(|(&id, worker)| {
                (worker.owner == owner && worker.group == group).then_some(id)
            });
            if let Some(id) = previous {
                self.cancel(id);
            }
        }
        self.workers.insert(
            id,
            Worker {
                owner,
                group,
                cancellation,
            },
        );
    }

    pub(crate) fn cancel(&mut self, id: TaskId) -> bool {
        if self.timers.remove(&id).is_some() {
            return true;
        }
        let Some(worker) = self.workers.remove(&id) else {
            return false;
        };
        worker.cancellation.0.store(true, Ordering::Release);
        self.ready.push_back(RuntimeEvent::Worker {
            id,
            owner: worker.owner,
            result: WorkResult::Cancelled,
        });
        true
    }

    pub(crate) fn unmount(&mut self, owner: ComponentId) {
        self.timers.retain(|_, timer| timer.owner != owner);
        self.ready.retain(|event| match event {
            RuntimeEvent::Timer { owner: source, .. } => *source != owner,
            RuntimeEvent::Worker {
                owner: source,
                result,
                ..
            } => *source != owner || *result == WorkResult::Cancelled,
        });
        let owned: Vec<_> = self
            .workers
            .iter()
            .filter_map(|(&id, worker)| (worker.owner == owner).then_some(id))
            .collect();
        for id in owned {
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
        self.ready.push_back(RuntimeEvent::Worker {
            id,
            owner: worker.owner,
            result,
        });
        true
    }

    pub(crate) fn poll(&mut self) -> Option<RuntimeEvent> {
        self.collect_workers();
        if let Some(event) = self.ready.pop_front() {
            return Some(event);
        }
        let now = self.now();
        let (&id, timer) = self
            .timers
            .iter_mut()
            .filter_map(|(id, timer)| match timer.state {
                TimerState::Scheduled(deadline) if deadline <= now => Some((deadline, (id, timer))),
                _ => None,
            })
            .min_by_key(|(deadline, _)| *deadline)?
            .1;
        let event = RuntimeEvent::Timer {
            id,
            owner: timer.owner,
            action: timer.action,
        };
        if let Some(remaining) = &mut timer.remaining {
            *remaining -= 1;
        }
        // A delayed poll coalesces missed ticks and schedules the next from now.
        let next = timer
            .options
            .repeat
            .and_then(|interval| now.checked_add(interval));
        if let Some(next) = next.filter(|_| timer.remaining != Some(0)) {
            timer.state = TimerState::Scheduled(next);
        } else {
            self.timers.remove(&id);
        }
        Some(event)
    }

    pub(crate) fn close(&mut self) {
        self.timers.clear();
        self.ready.clear();
        for (_, worker) in std::mem::take(&mut self.workers) {
            worker.cancellation.0.store(true, Ordering::Release);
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

    #[test]
    fn unmount_discards_late_worker_results() {
        let mut scheduler = Scheduler::new(true);
        let owner = ComponentId {
            key: 8,
            generation: 1,
        };
        let (release, wait) = mpsc::channel();
        let (observed, notices) = mpsc::channel();
        let first = scheduler
            .worker(owner, Some(42), move |cancel| {
                wait.recv().unwrap();
                observed.send(cancel.is_cancelled()).unwrap();
                Ok(1)
            })
            .unwrap();
        let (release_next, wait_next) = mpsc::channel();
        let second = scheduler
            .worker(owner, Some(42), move |cancel| {
                wait_next.recv().unwrap();
                assert!(cancel.is_cancelled());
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
}
