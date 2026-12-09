use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::{Arc, Mutex, Weak},
};

use crate::{
    ComponentId, ComponentKind, Error, Key, Session, TextSpan, ViewError, widget::WidgetOutcome,
};

const MAX_RECORDS: usize = 128;
const MAX_RECORD_BYTES: usize = 16 * 1024;

/// The source of a captured application output record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputStream {
    /// Standard output.
    Stdout,
    /// Standard error.
    Stderr,
}

/// How a subscribed component receives each matching output record.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputDelivery {
    /// Queue a nonbubbling `output` widget event carrying the source text.
    #[default]
    Event,
    /// Append the record to the subscribing log as inert text.
    Log,
}

/// A component's stream filter and delivery mode for captured output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSubscription {
    stdout: bool,
    stderr: bool,
    delivery: OutputDelivery,
}

impl OutputSubscription {
    /// Subscribe to the listed streams with event delivery.
    pub fn new(streams: &[OutputStream]) -> Self {
        Self {
            stdout: streams.contains(&OutputStream::Stdout),
            stderr: streams.contains(&OutputStream::Stderr),
            delivery: OutputDelivery::Event,
        }
    }

    /// Subscribe to both standard streams with event delivery.
    pub fn all() -> Self {
        Self::new(&[OutputStream::Stdout, OutputStream::Stderr])
    }

    /// Choose how matching records reach the subscriber.
    pub fn delivery(mut self, delivery: OutputDelivery) -> Self {
        self.delivery = delivery;
        self
    }

    /// Whether this subscription matches a stream.
    pub fn includes(&self, stream: OutputStream) -> bool {
        match stream {
            OutputStream::Stdout => self.stdout,
            OutputStream::Stderr => self.stderr,
        }
    }

    /// How the subscribed component receives each record.
    pub fn delivery_mode(&self) -> OutputDelivery {
        self.delivery
    }
}

struct Route {
    target: ComponentId,
    identity: Arc<()>,
}

struct Subscriber {
    owner: ComponentId,
    filter: OutputSubscription,
}

#[derive(Clone, Copy)]
struct Destination {
    target: ComponentId,
    delivery: OutputDelivery,
    routed: bool,
}

struct Record {
    stream: OutputStream,
    destinations: Vec<Destination>,
    text: String,
}

#[derive(Default)]
struct Queue {
    routes: HashMap<OutputStream, Route>,
    subscribers: Vec<Subscriber>,
    pending: VecDeque<Record>,
    closed: bool,
}

impl Queue {
    /// Queue one write for the stream's route and its
    /// subscribers in registration order. Reports whether any destination
    /// matched.
    fn submit(&mut self, stream: OutputStream, text: &str) -> io::Result<bool> {
        if self.closed {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let routed = self.routes.get(&stream).map(|route| Destination {
            target: route.target,
            delivery: OutputDelivery::Log,
            routed: true,
        });
        let destinations: Vec<_> = routed
            .into_iter()
            .chain(
                self.subscribers
                    .iter()
                    .filter(|subscriber| subscriber.filter.includes(stream))
                    .map(|subscriber| Destination {
                        target: subscriber.owner,
                        delivery: subscriber.filter.delivery,
                        routed: false,
                    }),
            )
            .collect();
        if destinations.is_empty() {
            return Ok(false);
        }
        if text.len() > MAX_RECORD_BYTES {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if self.pending.len() >= MAX_RECORDS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.pending.push_back(Record {
            stream,
            destinations,
            text: text.to_owned(),
        });
        Ok(true)
    }

    fn discard(&mut self, mut remove: impl FnMut(OutputStream, &Destination) -> bool) {
        self.pending.retain_mut(|record| {
            let stream = record.stream;
            record
                .destinations
                .retain(|destination| !remove(stream, destination));
            !record.destinations.is_empty()
        });
    }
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
    /// than 16 KiB return `InvalidInput`. Matching stream subscribers also
    /// receive the record.
    pub fn send(&self, text: &str) -> io::Result<()> {
        if text.len() > MAX_RECORD_BYTES {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let queue = self.queue.upgrade().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut queue = queue.lock().expect("output queue");
        queue
            .routes
            .get(&self.stream)
            .filter(|route| self.identity.as_ptr() == Arc::as_ptr(&route.identity))
            .ok_or(io::ErrorKind::BrokenPipe)?;
        queue.submit(self.stream, text)?;
        Ok(())
    }
}

/// A thread-safe capture writer for one stream. Each write becomes one
/// record for the stream's route and its current subscribers.
///
/// Unlike [`OutputSender`], a writer is not bound to a route and stays valid
/// until the session closes. Writes with no destination are discarded.
#[derive(Clone)]
pub struct OutputWriter {
    queue: Weak<Mutex<Queue>>,
    stream: OutputStream,
}

impl OutputWriter {
    /// The stream this writer captures.
    pub fn stream(&self) -> OutputStream {
        self.stream
    }

    /// Queue one UTF-8 record and report whether any route or subscriber
    /// matched. A full queue returns `WouldBlock`, a closed session returns
    /// `BrokenPipe`, and records larger than 16 KiB return `InvalidInput`.
    pub fn send(&self, text: &str) -> io::Result<bool> {
        let queue = self.queue.upgrade().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut queue = queue.lock().expect("output queue");
        queue.submit(self.stream, text)
    }
}

impl io::Write for OutputWriter {
    /// Queue the longest UTF-8 prefix of `bytes` that fits in one record.
    /// An incomplete trailing character is left for the next write.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let limit = bytes.len().min(MAX_RECORD_BYTES);
        let end = match std::str::from_utf8(&bytes[..limit]) {
            Ok(_) => limit,
            // Queue the valid prefix; a cut or invalid sequence at its end is
            // reported by the next write.
            Err(error) if error.valid_up_to() > 0 => error.valid_up_to(),
            Err(_) => return Err(io::ErrorKind::InvalidData.into()),
        };
        let text = std::str::from_utf8(&bytes[..end]).expect("valid prefix");
        self.send(text)?;
        Ok(end)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Output {
    pub(crate) fn unmount(&self, target: ComponentId) {
        let mut queue = self.0.lock().expect("output queue");
        queue.routes.retain(|_, route| route.target != target);
        queue
            .subscribers
            .retain(|subscriber| subscriber.owner != target);
        queue.discard(|_, destination| destination.target == target);
    }

    pub(crate) fn close(&self) {
        *self.0.lock().expect("output queue") = Queue {
            closed: true,
            ..Queue::default()
        };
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
        queue.discard(|source, destination| source == stream && destination.routed);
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

    /// Subscribe a mounted component to captured output. Registering the
    /// same component again replaces its filter and keeps its position in
    /// the delivery order. Log delivery requires a mounted log.
    pub fn subscribe_output(
        &mut self,
        key: Key,
        subscription: OutputSubscription,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let invalid = || Error::InvalidView(ViewError::UnsupportedProperty(key));
        let component = self.component(key).ok_or_else(invalid)?;
        if !(subscription.stdout || subscription.stderr)
            || (subscription.delivery == OutputDelivery::Log
                && component.kind != ComponentKind::Log)
        {
            return Err(invalid());
        }
        let owner = component.id;
        let mut queue = self.output.0.lock().expect("output queue");
        if let Some(existing) = queue
            .subscribers
            .iter_mut()
            .find(|subscriber| subscriber.owner == owner)
        {
            existing.filter = subscription;
        } else {
            queue.subscribers.push(Subscriber {
                owner,
                filter: subscription,
            });
        }
        // Records already queued keep the destinations they were submitted with,
        // except for streams this owner no longer receives.
        queue.discard(|stream, destination| {
            !destination.routed && destination.target == owner && !subscription.includes(stream)
        });
        for record in &mut queue.pending {
            for destination in &mut record.destinations {
                if !destination.routed && destination.target == owner {
                    destination.delivery = subscription.delivery;
                }
            }
        }
        Ok(())
    }

    /// Cancel a component's output subscription and discard its pending
    /// records. Other subscribers and direct routes are unaffected.
    pub fn unsubscribe_output(&mut self, key: Key) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(owner) = self.component(key).map(|component| component.id) else {
            return Ok(false);
        };
        let mut queue = self.output.0.lock().expect("output queue");
        let before = queue.subscribers.len();
        queue
            .subscribers
            .retain(|subscriber| subscriber.owner != owner);
        let removed = queue.subscribers.len() != before;
        queue.discard(|_, destination| !destination.routed && destination.target == owner);
        Ok(removed)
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

    /// Get a capture writer for a stream. It feeds the same queue as
    /// [`Session::write_output`] and stays valid until the session closes.
    pub fn output_writer(&self, stream: OutputStream) -> Result<OutputWriter, Error> {
        self.ensure_open()?;
        Ok(OutputWriter {
            queue: Arc::downgrade(&self.output.0),
            stream,
        })
    }

    /// Queue an output record on the owner thread. Reports false when the
    /// stream has neither a route nor a subscriber so the caller can choose
    /// another destination.
    pub fn write_output(&self, stream: OutputStream, text: &str) -> Result<bool, Error> {
        self.ensure_open()?;
        let mut queue = self.output.0.lock().expect("output queue");
        Ok(queue.submit(stream, text)?)
    }

    /// Queue `output` events for active subscribers without drawing.
    pub(crate) fn deliver_output_events(&mut self) {
        self.deliver_ready(false)
            .expect("event delivery does not write logs");
    }

    pub(crate) fn deliver_output(&mut self) -> Result<(), Error> {
        self.deliver_ready(true)
    }

    fn deliver_ready(&mut self, logs: bool) -> Result<(), Error> {
        let mut ready = Vec::new();
        {
            let mut queue = self.output.0.lock().expect("output queue");
            let components = &self.components;
            queue.pending.retain_mut(|record| {
                let stream = record.stream;
                let text = &record.text;
                record.destinations.retain(|destination| {
                    let selected = logs || destination.delivery == OutputDelivery::Event;
                    let active = selected
                        && components
                            .get(destination.target.key)
                            .is_some_and(|component| component.id == destination.target);
                    if active {
                        ready.push((*destination, stream, text.clone()));
                    }
                    !active
                });
                !record.destinations.is_empty()
            });
        }
        for (destination, stream, text) in ready {
            match destination.delivery {
                OutputDelivery::Event => self.queue_widget(
                    destination.target.key,
                    WidgetOutcome::Output { stream, text },
                ),
                OutputDelivery::Log => {
                    let text = text
                        .replace("\r\n", "\n")
                        .replace(|ch: char| ch.is_control() && ch != '\n' && ch != '\t', "�");
                    self.append_log(destination.target.key, vec![TextSpan::plain(text)])?;
                }
            }
        }
        Ok(())
    }
}
