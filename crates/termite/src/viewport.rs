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
        match (options.backend, options.viewport) {
            (Backend::Memory, Viewport::Headless { columns, rows }) => {
                Self::headless_with_input(Size::new(columns, rows), theme, options.input)
            }
            (
                Backend::Crossterm,
                Viewport::Fullscreen | Viewport::Fixed { .. } | Viewport::Inline { .. },
            ) => {
                let terminal = LiveTerminal::open(options.input, options.viewport)?;
                let size = terminal.size()?;
                crate::cell_count(size)?;
                let mut session = Self::new(size, theme, crate::Mode::Live(terminal));
                session.requested_input = options.input;
                Ok(session)
            }
            _ => Err(Error::UnsupportedOperation(
                "backend and viewport combination",
            )),
        }
    }
}

impl Session {
    pub fn transport_capabilities(&self) -> Result<TransportCapabilities, Error> {
        let (backend, viewport, area) = match &self.mode {
            crate::Mode::Live(terminal) => {
                (Backend::Crossterm, terminal.viewport(), terminal.area())
            }
            crate::Mode::Headless => (
                Backend::Memory,
                Viewport::Headless {
                    columns: self.size.columns,
                    rows: self.size.rows,
                },
                Rect::new(0, 0, self.size.columns, self.size.rows),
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
            scrolling_regions: false,
            hyperlinks: self.hyperlinks && backend == Backend::Crossterm,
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
