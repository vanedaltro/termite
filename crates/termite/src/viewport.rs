//! Session backend selection and viewport-local coordinates.

use serde::{Deserialize, Serialize};

use crate::{
    AccessibilityOptions, Error, InputModes, Rect, Session, Size, Theme, terminal::LiveTerminal,
};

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
    // Only the terminal writers use this, and WebAssembly has none.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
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
    /// The screen-reader mode and reduced motion, and whether to sample the
    /// environment for them.
    #[serde(default, skip_serializing_if = "AccessibilityOptions::is_default")]
    pub accessibility: AccessibilityOptions,
}

impl Default for SessionOptions {
    /// A fullscreen Crossterm session with the default input reports.
    fn default() -> Self {
        Self {
            backend: Backend::Crossterm,
            viewport: Viewport::Fullscreen,
            input: InputModes::default(),
            scrolling_regions: false,
            accessibility: AccessibilityOptions::default(),
        }
    }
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
    /// Copies are exported to the host clipboard. Browser clients write only during a gesture.
    pub clipboard_export: bool,
    /// A bell request reaches the live terminal.
    pub bell: bool,
}

impl Session {
    pub fn open(mut options: SessionOptions, theme: Theme) -> Result<Self, Error> {
        options.accessibility = options.accessibility.resolved();
        let accessibility = options.accessibility;
        let mut session = Self::open_resolved(options, theme)?;
        if accessibility.reduced_motion {
            session.set_reduced_motion(true)?;
        }
        if accessibility.screen_reader {
            session.start_screen_reader()?;
        }
        Ok(session)
    }

    fn open_resolved(options: SessionOptions, theme: Theme) -> Result<Self, Error> {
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
                session.start_devtools_from_environment();
                session.apply_text_width_environment()?;
                session.apply_bidi_environment()?;
                Ok(session)
            }
        }
    }
}

impl Session {
    /// Release terminal modes until resume, retaining ownership and mounted state.
    /// Returns false if already suspended.
    pub fn suspend_terminal(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        let crate::Mode::Live(_) = &self.mode else {
            return match &self.mode {
                crate::Mode::Suspended(_) => Ok(false),
                _ => Err(Error::UnsupportedOperation("terminal suspension")),
            };
        };
        let crate::Mode::Live(mut terminal) =
            std::mem::replace(&mut self.mode, crate::Mode::Closed)
        else {
            unreachable!();
        };
        if let Err(error) = terminal.restore() {
            drop(terminal);
            let _ = self.close();
            return Err(error.into());
        }
        self.mode = crate::Mode::Suspended(terminal);
        self.reset_pointer();
        Ok(true)
    }

    /// Restore terminal modes and redraw the mounted view at the current size.
    /// Returns false if already live.
    pub fn resume_terminal(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        let crate::Mode::Suspended(_) = &self.mode else {
            return match &self.mode {
                crate::Mode::Live(_) => Ok(false),
                _ => Err(Error::UnsupportedOperation("terminal suspension")),
            };
        };
        let crate::Mode::Suspended(mut terminal) =
            std::mem::replace(&mut self.mode, crate::Mode::Closed)
        else {
            unreachable!();
        };
        match terminal.resume(self.requested_input) {
            Ok(size) => self.size = size,
            Err(error) => {
                drop(terminal);
                let _ = self.close();
                return Err(error);
            }
        }
        self.mode = crate::Mode::Live(terminal);
        self.invalidate(crate::Invalidation::Layout);
        self.screen_reader_reopened();
        self.draw()?;
        Ok(true)
    }

    /// Run a host operation while terminal modes are released.
    /// When the callback panics, attempt to resume before propagating the panic.
    pub fn with_suspended_terminal<T>(&mut self, run: impl FnOnce() -> T) -> Result<T, Error> {
        let changed = self.suspend_terminal()?;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
        let resumed = if changed {
            self.resume_terminal().map(|_| ())
        } else {
            Ok(())
        };
        match outcome {
            Ok(value) => resumed.map(|()| value),
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    pub fn terminal_suspended(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(matches!(&self.mode, crate::Mode::Suspended(_)))
    }

    pub fn transport_capabilities(&self) -> Result<TransportCapabilities, Error> {
        let suspended = self.terminal_suspended()?;
        let (backend, viewport, area, scrolling_regions) = match &self.mode {
            crate::Mode::Live(terminal) | crate::Mode::Suspended(terminal) => (
                terminal.backend(),
                terminal.viewport(),
                terminal.area(),
                terminal.scrolling_regions() && !suspended,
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
            cursor: !suspended,
            scrollback: !suspended && matches!(viewport, Viewport::Inline { .. }),
            scrolling_regions,
            hyperlinks: !suspended && self.hyperlinks && backend != Backend::Memory,
            clipboard_export: self.clipboard_export_available(),
            bell: self.bell_available(),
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
