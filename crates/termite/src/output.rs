use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::{Arc, Mutex, Weak},
};

use crate::{ComponentId, ComponentKind, Error, Key, Session, TextSpan, ViewError};

const MAX_RECORDS: usize = 128;
const MAX_RECORD_BYTES: usize = 16 * 1024;

/// The source of a captured application output record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputStream {
    Stdout,
    Stderr,
}

struct Route {
    target: ComponentId,
    identity: Arc<()>,
}

struct Record {
    stream: OutputStream,
    target: ComponentId,
    text: String,
}

#[derive(Default)]
struct Queue {
    routes: HashMap<OutputStream, Route>,
    pending: VecDeque<Record>,
}

#[derive(Default)]
pub(crate) struct Output(Arc<Mutex<Queue>>);

/// A thread-safe handle for publishing text to a configured log route.
#[derive(Clone)]
pub struct OutputSender {
    queue: Weak<Mutex<Queue>>,
    identity: Weak<()>,
    stream: OutputStream,
}

impl OutputSender {
    /// Queue one UTF-8 record for the next frame. A full queue returns
    /// `WouldBlock`, a removed route returns `BrokenPipe`, and records larger
    /// than 16 KiB return `InvalidInput`.
    pub fn send(&self, text: &str) -> io::Result<()> {
        if text.len() > MAX_RECORD_BYTES {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let queue = self.queue.upgrade().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut queue = queue.lock().expect("output queue");
        let route = queue
            .routes
            .get(&self.stream)
            .filter(|route| self.identity.as_ptr() == Arc::as_ptr(&route.identity))
            .ok_or(io::ErrorKind::BrokenPipe)?;
        let target = route.target;
        if queue.pending.len() >= MAX_RECORDS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        queue.pending.push_back(Record {
            stream: self.stream,
            target,
            text: text.to_owned(),
        });
        Ok(())
    }
}

impl Output {
    pub(crate) fn unmount(&self, target: ComponentId) {
        let mut queue = self.0.lock().expect("output queue");
        queue.routes.retain(|_, route| route.target != target);
        queue.pending.retain(|record| record.target != target);
    }

    pub(crate) fn close(&self) {
        *self.0.lock().expect("output queue") = Queue::default();
    }
}

impl Session {
    /// Route a stream to a mounted log, or disable it with `None`.
    /// Changing the destination disconnects earlier senders for this stream.
    pub fn route_output(&mut self, stream: OutputStream, key: Option<Key>) -> Result<(), Error> {
        self.ensure_open()?;
        let target = key
            .map(|key| {
                self.component(key)
                    .filter(|component| component.kind == ComponentKind::Log)
                    .map(|component| component.id)
                    .ok_or(Error::InvalidView(ViewError::UnsupportedProperty(key)))
            })
            .transpose()?;
        let mut queue = self.output.0.lock().expect("output queue");
        if queue.routes.get(&stream).map(|route| route.target) == target {
            return Ok(());
        }
        queue.routes.remove(&stream);
        queue.pending.retain(|record| record.stream != stream);
        if let Some(target) = target {
            queue.routes.insert(
                stream,
                Route {
                    target,
                    identity: Arc::new(()),
                },
            );
        }
        Ok(())
    }

    /// Get a producer for a configured output stream.
    pub fn output_sender(&self, stream: OutputStream) -> Option<OutputSender> {
        let queue = self.output.0.lock().expect("output queue");
        let route = queue.routes.get(&stream)?;
        Some(OutputSender {
            queue: Arc::downgrade(&self.output.0),
            identity: Arc::downgrade(&route.identity),
            stream,
        })
    }

    /// Queue an output record on the owner thread. Reports false for an
    /// unconfigured stream so the caller can choose another destination.
    pub fn write_output(&self, stream: OutputStream, text: &str) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(sender) = self.output_sender(stream) else {
            return Ok(false);
        };
        sender.send(text)?;
        Ok(true)
    }

    pub(crate) fn deliver_output(&mut self) -> Result<(), Error> {
        let mut ready = Vec::new();
        self.output
            .0
            .lock()
            .expect("output queue")
            .pending
            .retain_mut(|record| {
                let active = self
                    .components
                    .get(record.target.key)
                    .is_some_and(|component| component.id == record.target);
                if active {
                    ready.push((record.target.key, std::mem::take(&mut record.text)));
                }
                !active
            });
        for (key, text) in ready {
            let text = text
                .replace("\r\n", "\n")
                .replace(|ch: char| ch.is_control() && ch != '\n' && ch != '\t', "�");
            self.append_log(key, vec![TextSpan::plain(text)])?;
        }
        Ok(())
    }
}
