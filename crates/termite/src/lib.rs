//! A caller-driven terminal UI with a native Rust component API.
mod component;
pub mod document;
mod layout;
mod reactive;
mod render;
mod scheduler;
mod stylesheet;
mod terminal;
mod view;

use std::{collections::VecDeque, error::Error as StdError, fmt, io, time::Duration};

use component::Components;
pub use component::{ComponentId, ComponentKind, Lifecycle, MountedComponent};
pub use layout::{Dock, DrawText, Edge, Geometry, Grid, GridItem, Layer, Rect, Track};
pub use reactive::{Changes, Invalidation, Property, Update};
pub use render::{Cell, Color, Frame, Style, Theme};
use scheduler::Scheduler;
pub use scheduler::{Cancellation, RuntimeEvent, TaskId, WorkResult};
use stylesheet::Styles;
pub use stylesheet::{ColorDepth, StyleError};
use terminal::LiveTerminal;
pub use view::{ActionId, Key, Node, ViewError};

#[derive(Debug)]
pub enum Error {
    InvalidView(ViewError),
    InvalidStyle(StyleError),
    InvalidSize,
    InvalidTask,
    WorkerLimit,
    Closed,
    NotHeadless,
    TerminalInUse,
    NoTerminal,
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidView(error) => error.fmt(f),
            Self::InvalidStyle(error) => error.fmt(f),
            Self::InvalidSize => f.write_str("viewport exceeds the supported cell limit"),
            Self::InvalidTask => f.write_str("invalid timer, worker, or component owner"),
            Self::WorkerLimit => f.write_str("session has reached its worker limit"),
            Self::Closed => f.write_str("session is closed"),
            Self::NotHeadless => f.write_str("input injection requires a headless session"),
            Self::TerminalInUse => f.write_str("a live session already owns the terminal"),
            Self::NoTerminal => f.write_str("live mode requires terminal input and output"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::InvalidView(error) => Some(error),
            Self::InvalidStyle(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
}

impl Size {
    pub const fn new(columns: u16, rows: u16) -> Self {
        Self { columns, rows }
    }

    fn cell_count(self) -> Result<usize, Error> {
        let count = usize::from(self.columns) * usize::from(self.rows);
        if count > 1_048_576 {
            return Err(Error::InvalidSize);
        }
        Ok(count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Tab,
    BackTab,
    Enter,
    Escape,
    Interrupt,
    Resize(Size),
    Pointer { column: u16, row: u16 },
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Idle,
    Updated,
    Resized(Size),
    Action(ActionId),
    Targeted(Key),
    Quit,
}

/// Session state belongs to its creating thread.
pub struct Session {
    size: Size,
    theme: Theme,
    styles: Styles,
    root: Option<Node>,
    frame: Option<Frame>,
    dirty: Invalidation,
    components: Components,
    scheduler: Scheduler,
    buttons: Vec<(Key, ActionId)>,
    focus: Option<usize>,
    input: VecDeque<Input>,
    mode: Mode,
    // In particular, live input and restoration must stay on the owner thread.
    owner_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

enum Mode {
    Headless,
    Live(LiveTerminal),
    Closed,
}

impl Session {
    pub fn headless(size: Size, theme: Theme) -> Result<Self, Error> {
        size.cell_count()?;
        Ok(Self::new(size, theme, Mode::Headless))
    }

    pub fn live(theme: Theme) -> Result<Self, Error> {
        let terminal = LiveTerminal::open()?;
        let size = terminal.size()?;
        size.cell_count()?;
        Ok(Self::new(size, theme, Mode::Live(terminal)))
    }

    fn new(size: Size, theme: Theme, mode: Mode) -> Self {
        Self {
            size,
            theme,
            styles: Styles::default(),
            scheduler: Scheduler::new(matches!(&mode, Mode::Headless)),
            mode,
            root: None,
            frame: None,
            dirty: Invalidation::Layout,
            components: Components::default(),
            buttons: Vec::new(),
            focus: None,
            input: VecDeque::new(),
            owner_thread: std::marker::PhantomData,
        }
    }

    pub fn submit(&mut self, root: Node) -> Result<(), Error> {
        self.submit_with_lifecycle(root).map(|_| ())
    }

    /// Atomically replace the view and report unmounts followed by mounts.
    pub fn submit_with_lifecycle(&mut self, root: Node) -> Result<Vec<Lifecycle>, Error> {
        self.ensure_open()?;
        let view::ValidatedView {
            buttons,
            components,
        } = root.validate().map_err(Error::InvalidView)?;
        let changes = self
            .components
            .reconcile(components)
            .map_err(Error::InvalidView)?;
        for change in &changes {
            if let Lifecycle::Unmounted(component) = change {
                self.scheduler.unmount(component.id);
            }
        }
        let previous = self.focused_key();
        self.focus = previous
            .and_then(|key| buttons.iter().position(|&(id, _)| id == key))
            .or_else(|| (!buttons.is_empty()).then_some(0));
        self.buttons = buttons;
        self.root = Some(root);
        self.invalidate(Invalidation::Layout);
        Ok(changes)
    }

    /// Mounted components in view traversal order.
    pub fn components(&self) -> &[MountedComponent] {
        self.components.list()
    }

    pub fn component(&self, key: Key) -> Option<MountedComponent> {
        self.components.get(key)
    }

    /// Select mounted components by stylesheet selector, in traversal order.
    pub fn query(&self, selector: &str) -> Result<Vec<Key>, Error> {
        self.ensure_open()?;
        self.root.as_ref().map_or_else(
            || Ok(Vec::new()),
            |root| {
                stylesheet::query(root, selector, self.focused_key()).map_err(Error::InvalidStyle)
            },
        )
    }

    /// Atomically apply changes and report the affected keys once in submission order.
    pub fn update(&mut self, updates: &[Update]) -> Result<Changes, Error> {
        self.ensure_open()?;
        if updates.is_empty() {
            return Ok(Changes::default());
        }
        let mut root = self
            .root
            .clone()
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(
                updates[0].key,
            )))?;
        let mut changes = Changes::default();
        let mut seen = std::collections::HashSet::new();
        for update in updates {
            let invalidation = root.apply_update(update).map_err(Error::InvalidView)?;
            changes.invalidation = changes.invalidation.max(invalidation);
            if invalidation != Invalidation::None && seen.insert(update.key) {
                changes.keys.push(update.key);
            }
        }
        if changes.invalidation != Invalidation::None {
            self.root = Some(root);
            self.invalidate(changes.invalidation);
        }
        Ok(changes)
    }

    /// Advance the virtual time of a headless session.
    pub fn advance_clock(&mut self, elapsed: Duration) -> Result<(), Error> {
        self.ensure_open()?;
        self.scheduler.advance(elapsed)
    }

    /// Schedule a timer for the current generation of an owner node.
    pub fn schedule_timer(
        &mut self,
        owner: Key,
        delay: Duration,
        repeat: Option<Duration>,
        action: ActionId,
    ) -> Result<TaskId, Error> {
        let owner = self.task_owner(owner)?;
        self.scheduler.timer(owner, delay, repeat, action)
    }

    /// Start background work. The closure can observe cooperative cancellation.
    /// A nonempty group replaces earlier running work in the same owner and group.
    pub fn spawn_worker(
        &mut self,
        owner: Key,
        group: Option<u64>,
        work: impl FnOnce(Cancellation) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        let owner = self.task_owner(owner)?;
        self.scheduler.worker(owner, group, work)
    }

    /// Register work performed by the host and return its generation-scoped ticket.
    pub fn begin_host_worker(&mut self, owner: Key, group: Option<u64>) -> Result<TaskId, Error> {
        let owner = self.task_owner(owner)?;
        self.scheduler.begin_host_worker(owner, group)
    }

    /// Publish a host worker result on the owner thread. Stale tickets return false.
    pub fn finish_host_worker(&mut self, id: TaskId, result: WorkResult) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.finish_host_worker(id, result))
    }

    pub fn cancel_task(&mut self, id: TaskId) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.cancel(id))
    }

    /// Read one ready timer or worker event without blocking terminal input.
    pub fn poll_runtime(&mut self) -> Result<Option<RuntimeEvent>, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.poll())
    }

    fn task_owner(&self, key: Key) -> Result<ComponentId, Error> {
        self.ensure_open()?;
        self.component(key)
            .map(|value| value.id)
            .ok_or(Error::InvalidTask)
    }

    pub fn set_stylesheet(&mut self, css: &str) -> Result<(), Error> {
        self.ensure_open()?;
        self.styles.replace(css).map_err(Error::InvalidStyle)?;
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    pub fn set_theme(&mut self, theme: Theme) -> Result<(), Error> {
        self.ensure_open()?;
        self.theme = theme;
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    pub fn set_color_token(&mut self, name: impl Into<String>, color: Color) -> Result<(), Error> {
        self.ensure_open()?;
        self.styles.tokens.insert(name.into(), color);
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    pub fn set_color_depth(&mut self, depth: ColorDepth) -> Result<(), Error> {
        self.ensure_open()?;
        self.styles.depth = depth;
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    pub fn focused_key(&self) -> Option<Key> {
        self.focus.map(|index| self.buttons[index].0)
    }

    pub fn inject(&mut self, input: Input) -> Result<(), Error> {
        self.ensure_open()?;
        if !matches!(&self.mode, Mode::Headless) {
            return Err(Error::NotHeadless);
        }
        self.input.push_back(input);
        Ok(())
    }

    pub fn poll(&mut self, timeout: Duration) -> Result<Event, Error> {
        let input = match &mut self.mode {
            Mode::Closed => return Err(Error::Closed),
            Mode::Live(terminal) => terminal.poll(timeout)?,
            Mode::Headless => {
                let input = self.input.pop_front();
                if input.is_none() && !timeout.is_zero() {
                    std::thread::sleep(timeout);
                }
                input
            }
        };
        match input {
            None => Ok(Event::Idle),
            Some(Input::Tab) => {
                self.invalidate(Invalidation::Paint);
                self.focus = self.focus.map(|index| (index + 1) % self.buttons.len());
                Ok(Event::Updated)
            }
            Some(Input::BackTab) => {
                self.invalidate(Invalidation::Paint);
                self.focus = self
                    .focus
                    .map(|index| index.checked_sub(1).unwrap_or(self.buttons.len() - 1));
                Ok(Event::Updated)
            }
            Some(Input::Enter) => Ok(self
                .focus
                .map_or(Event::Updated, |index| Event::Action(self.buttons[index].1))),
            Some(Input::Escape | Input::Interrupt) => Ok(Event::Quit),
            Some(Input::Resize(size)) => {
                size.cell_count()?;
                self.size = size;
                self.invalidate(Invalidation::Layout);
                Ok(Event::Resized(size))
            }
            Some(Input::Pointer { column, row }) => self
                .refresh_frame()?
                .hit_test(column, row)
                .map_or(Ok(Event::Updated), |key| Ok(Event::Targeted(key))),
            Some(Input::Other) => Ok(Event::Updated),
        }
    }

    fn invalidate(&mut self, kind: Invalidation) {
        self.dirty = self.dirty.max(kind);
    }

    fn refresh_frame(&mut self) -> Result<&Frame, Error> {
        self.frame = match (self.dirty, self.frame.take()) {
            (Invalidation::None, Some(frame)) => Some(frame),
            (Invalidation::Paint, Some(frame)) => Some(render::repaint(
                &frame,
                self.theme,
                &self.styles,
                self.root.as_ref(),
                self.focused_key(),
            )),
            _ => Some(render::draw(
                self.size,
                self.theme,
                &self.styles,
                self.root.as_ref(),
                self.focused_key(),
            )?),
        };
        self.dirty = Invalidation::None;
        Ok(self.frame.as_ref().expect("frame refreshed"))
    }

    pub fn draw(&mut self) -> Result<Frame, Error> {
        self.ensure_open()?;
        self.refresh_frame()?;
        let frame = self.frame.as_ref().expect("frame refreshed");
        if let Mode::Live(terminal) = &mut self.mode {
            terminal.draw(frame)?;
        }
        Ok(frame.clone())
    }

    pub fn close(&mut self) -> Result<(), Error> {
        self.input.clear();
        self.root = None;
        self.frame = None;
        self.components.clear();
        self.scheduler.close();
        self.focus = None;
        self.buttons.clear();
        if let Mode::Live(mut terminal) = std::mem::replace(&mut self.mode, Mode::Closed) {
            terminal.restore()?;
        }
        Ok(())
    }

    fn ensure_open(&self) -> Result<(), Error> {
        if matches!(&self.mode, Mode::Closed) {
            Err(Error::Closed)
        } else {
            Ok(())
        }
    }
}
