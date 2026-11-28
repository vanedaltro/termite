//! Session backend selection and viewport-local coordinates.

use serde::{Deserialize, Serialize};

use crate::{Error, InputModes, Rect, Session, Size, Theme, terminal::LiveTerminal};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    Memory,
    Crossterm,
    Termina,
    Termion,
    Termwiz,
}

impl Backend {
    pub const ALL: [Self; 5] = [
        Self::Memory,
        Self::Crossterm,
        Self::Termina,
        Self::Termion,
        Self::Termwiz,
    ];

    pub const fn available(self) -> bool {
        match self {
            Self::Memory | Self::Crossterm => true,
            Self::Termina => cfg!(all(unix, feature = "backend-termina")),
            Self::Termion => cfg!(all(unix, feature = "backend-termion")),
            Self::Termwiz => cfg!(all(unix, feature = "backend-termwiz")),
        }
    }

    pub const fn accepts(self, viewport: Viewport) -> bool {
        if !self.available() {
            return false;
        }
        match self {
            Self::Memory => matches!(viewport, Viewport::Headless { .. }),
            Self::Crossterm => !matches!(viewport, Viewport::Headless { .. }),
            _ => matches!(viewport, Viewport::Fullscreen),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Viewport {
    Headless {
        columns: u16,
        rows: u16,
    },
    Fullscreen,
    Fixed {
        x: u16,
        y: u16,
        columns: u16,
        rows: u16,
    },
    Inline {
        rows: u16,
    },
}

impl Viewport {
    pub(crate) fn fixed_area(self, screen: Size) -> Rect {
        let Self::Fixed {
            x,
            y,
            columns,
            rows,
        } = self
        else {
            unreachable!("fixed viewport geometry")
        };
        Rect::new(
            i32::from(x),
            i32::from(y),
            columns.min(screen.columns.saturating_sub(x)),
            rows.min(screen.rows.saturating_sub(y)),
        )
    }

    pub(crate) fn validate(self) -> Result<(), Error> {
        match self {
            Self::Headless { columns, rows } => {
                crate::cell_count(Size::new(columns, rows)).map(|_| ())
            }
            Self::Fixed { columns, rows, .. } if columns == 0 || rows == 0 => {
                Err(Error::InvalidSize)
            }
            Self::Inline { rows: 0 } => Err(Error::InvalidSize),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SessionOptions {
    pub backend: Backend,
    pub viewport: Viewport,
    #[serde(default)]
    pub input: InputModes,
    /// Enable scroll margins when the selected fullscreen terminal supports them.
    #[serde(default)]
    pub scrolling_regions: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    pub column: u16,
    pub row: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TransportCapabilities {
    pub backend: Backend,
    pub viewport: Viewport,
    pub area: Rect,
    pub input: InputModes,
    pub requested_input: InputModes,
    pub cursor: bool,
    pub scrollback: bool,
    pub scrolling_regions: bool,
    pub hyperlinks: bool,
}

impl Session {
    pub fn open(options: SessionOptions, theme: Theme) -> Result<Self, Error> {
        options.viewport.validate()?;
        if !options.backend.accepts(options.viewport) {
            return Err(Error::UnsupportedOperation(
                "backend and viewport combination",
            ));
        }
        match options.viewport {
            Viewport::Headless { columns, rows } => {
                Self::headless_with_input(Size::new(columns, rows), theme, options.input)
            }
            _ => {
                let terminal = LiveTerminal::open(options)?;
                let size = terminal.size()?;
                crate::cell_count(size)?;
                let mut session = Self::new(size, theme, crate::Mode::Live(terminal));
                session.requested_input = options.input;
                Ok(session)
            }
        }
    }
}

impl Session {
    pub fn transport_capabilities(&self) -> Result<TransportCapabilities, Error> {
        let (backend, viewport, area, scrolling_regions) = match &self.mode {
            crate::Mode::Live(terminal) => (
                terminal.backend(),
                terminal.viewport(),
                terminal.area(),
                terminal.scrolling_regions(),
            ),
            crate::Mode::Headless => (
                Backend::Memory,
                Viewport::Headless {
                    columns: self.size.columns,
                    rows: self.size.rows,
                },
                Rect::new(0, 0, self.size.columns, self.size.rows),
                false,
            ),
            crate::Mode::Closed => return Err(Error::Closed),
        };
        Ok(TransportCapabilities {
            backend,
            viewport,
            area,
            input: self.input_modes()?,
            requested_input: self.requested_input,
            cursor: true,
            scrollback: matches!(viewport, Viewport::Inline { .. }),
            scrolling_regions,
            hyperlinks: self.hyperlinks && backend != Backend::Memory,
        })
    }

    pub fn set_cursor(&mut self, cursor: Option<Cursor>) -> Result<(), Error> {
        self.ensure_open()?;
        if cursor
            .is_some_and(|point| point.column >= self.size.columns || point.row >= self.size.rows)
        {
            return Err(Error::InvalidSize);
        }
        self.cursor = cursor;
        Ok(())
    }

    pub fn cursor(&self) -> Result<Option<Cursor>, Error> {
        self.ensure_open()?;
        Ok(self
            .cursor
            .filter(|point| point.column < self.size.columns && point.row < self.size.rows))
    }

    pub fn clear_viewport(&mut self) -> Result<(), Error> {
        self.ensure_open()?;
        if let crate::Mode::Live(terminal) = &mut self.mode
            && let Err(error) = terminal.clear()
        {
            let _ = self.close();
            return Err(error.into());
        }
        Ok(())
    }

    /// Scroll a fullscreen terminal region using viewport-local rows.
    /// The bottom bound is exclusive. Positive amounts move content up.
    pub fn scroll_rows(&mut self, top: u16, bottom: u16, amount: i16) -> Result<(), Error> {
        self.ensure_open()?;
        let cursor = self.cursor()?;
        let crate::Mode::Live(terminal) = &mut self.mode else {
            return Err(Error::UnsupportedOperation("terminal scrolling regions"));
        };
        match terminal.scroll_rows(top, bottom, amount, cursor) {
            Err(error @ Error::Io(_)) => {
                let _ = self.close();
                Err(error)
            }
            other => other,
        }
    }

    /// Insert clipped plain text lines above an inline terminal viewport.
    pub fn insert_before(&mut self, text: &str) -> Result<(), Error> {
        self.ensure_open()?;
        let crate::Mode::Live(terminal) = &mut self.mode else {
            return Err(Error::UnsupportedOperation("inline scrollback"));
        };
        match terminal.insert_before(text) {
            Err(error @ Error::Io(_)) => {
                let _ = self.close();
                Err(error)
            }
            other => other,
        }
    }
}
