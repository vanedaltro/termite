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
    deadline: Duration,
    repeat: Option<Duration>,
    action: u64,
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
        delay: Duration,
        repeat: Option<Duration>,
        action: u64,
    ) -> Result<TaskId, Error> {
        if repeat == Some(Duration::ZERO) {
            return Err(Error::InvalidTask);
        }
        let deadline = self.now().checked_add(delay).ok_or(Error::InvalidTask)?;
        let id = self.allocate_id()?;
        self.timers.insert(
            id,
            Timer {
                owner,
                deadline,
                repeat,
                action,
            },
        );
        Ok(id)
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
            .filter(|(_, timer)| timer.deadline <= now)
            .min_by_key(|(_, timer)| timer.deadline)?;
        let event = RuntimeEvent::Timer {
            id,
            owner: timer.owner,
            action: timer.action,
        };
        // A delayed poll coalesces missed ticks and schedules the next from now.
        if let Some(next) = timer.repeat.and_then(|interval| now.checked_add(interval)) {
            timer.deadline = next;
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
