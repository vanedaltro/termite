//! A caller-driven terminal UI with a native Rust component API.
mod render;
mod terminal;
mod view;

use std::{collections::VecDeque, error::Error as StdError, fmt, io, time::Duration};

pub use render::{Cell, Color, Frame, Style, Theme};
use terminal::LiveTerminal;
pub use view::{ActionId, Key, Node, ViewError};

#[derive(Debug)]
pub enum Error {
    InvalidView(ViewError),
    InvalidSize,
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
            Self::InvalidSize => f.write_str("viewport exceeds the supported cell limit"),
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
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Idle,
    Updated,
    Resized(Size),
    Action(ActionId),
    Quit,
}

/// Session state belongs to its creating thread.
pub struct Session {
    size: Size,
    theme: Theme,
    root: Option<Node>,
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
            mode,
            root: None,
            buttons: Vec::new(),
            focus: None,
            input: VecDeque::new(),
            owner_thread: std::marker::PhantomData,
        }
    }

    pub fn submit(&mut self, root: Node) -> Result<(), Error> {
        self.ensure_open()?;
        let buttons = root.validate().map_err(Error::InvalidView)?;
        let previous = self.focused_key();
        self.focus = previous
            .and_then(|key| buttons.iter().position(|&(id, _)| id == key))
            .or_else(|| (!buttons.is_empty()).then_some(0));
        self.buttons = buttons;
        self.root = Some(root);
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
                self.focus = self.focus.map(|index| (index + 1) % self.buttons.len());
                Ok(Event::Updated)
            }
            Some(Input::BackTab) => {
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
                Ok(Event::Resized(size))
            }
            Some(Input::Other) => Ok(Event::Updated),
        }
    }

    pub fn draw(&mut self) -> Result<Frame, Error> {
        self.ensure_open()?;
        let frame = render::draw(
            self.size,
            self.theme,
            self.root.as_ref(),
            self.focused_key(),
        )?;
        if let Mode::Live(terminal) = &mut self.mode {
            terminal.draw(&frame)?;
        }
        Ok(frame)
    }

    pub fn close(&mut self) -> Result<(), Error> {
        self.input.clear();
        self.root = None;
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
