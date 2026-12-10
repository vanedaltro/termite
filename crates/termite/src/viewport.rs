//! Session backend selection and viewport-local coordinates.

use serde::{Deserialize, Serialize};

use crate::{
    AccessibilityOptions, Error, InputModes, Rect, Session, Size, Theme, terminal::LiveTerminal,
};

/// The terminal I/O library a session writes through.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Backend {
    /// No terminal: a headless session in memory.
    Memory,
    /// Crossterm, available on every platform.
    Crossterm,
    /// Termina, with the `backend-termina` feature on Unix.
    Termina,
    /// Termion, with the `backend-termion` feature on Unix.
    Termion,
    /// Termwiz, with the `backend-termwiz` feature on Unix.
    Termwiz,
}

impl Backend {
    /// Every backend, available in this build or not.
    pub const ALL: &[Self] = &[
        Self::Memory,
        Self::Crossterm,
        Self::Termina,
        Self::Termion,
        Self::Termwiz,
    ];

    /// Whether this build includes the backend.
    pub const fn available(self) -> bool {
        match self {
            Self::Memory | Self::Crossterm => true,
            Self::Termina => cfg!(all(unix, feature = "backend-termina")),
            Self::Termion => cfg!(all(unix, feature = "backend-termion")),
            Self::Termwiz => cfg!(all(unix, feature = "backend-termwiz")),
        }
    }

    /// Whether the backend is available and supports `viewport`. Memory takes only headless viewports, Crossterm every terminal viewport, and the others only full screen.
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

/// Where a session draws.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum Viewport {
    /// No terminal: an in-memory screen of this size.
    Headless {
        /// The width in cells.
        columns: u16,
        /// The height in cells.
        rows: u16,
    },
    /// The whole terminal, on the alternate screen.
    Fullscreen,
    /// A fixed rectangle of the terminal.
    Fixed {
        /// The left column.
        x: u16,
        /// The top row.
        y: u16,
        /// The width in cells.
        columns: u16,
        /// The height in cells.
        rows: u16,
    },
    /// Rows below the shell prompt, in the main screen and its scrollback.
    Inline {
        /// The height in rows.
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

/// How [`Session::open`] opens a session.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal,
/// which does not compile outside the crate:
///
/// ```compile_fail,E0639
/// use termite::{Backend, SessionOptions};
///
/// let options = SessionOptions {
///     backend: Backend::Memory,
///     ..SessionOptions::default()
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct SessionOptions {
    /// The terminal I/O library.
    pub backend: Backend,
    /// Where the session draws.
    pub viewport: Viewport,
    /// The optional input reports to request.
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

impl SessionOptions {
    /// A fullscreen Crossterm session with the default input reports, the
    /// same as `Default`.
    ///
    /// ```
    /// use termite::{Backend, SessionOptions, Viewport};
    ///
    /// let options = SessionOptions::new()
    ///     .with_backend(Backend::Memory)
    ///     .with_viewport(Viewport::Headless { columns: 40, rows: 10 });
    /// assert_eq!(options.backend, Backend::Memory);
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// A headless session `size` cells large on the memory backend, with
    /// every optional input report on, as [`Session::headless`] opens.
    ///
    /// ```
    /// use termite::{InputModes, Session, SessionOptions, Size, Theme};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let options = SessionOptions::headless(Size::new(20, 4)).with_input(InputModes::NONE);
    /// let session = Session::open(options, Theme::default())?;
    /// assert_eq!(session.input_modes()?, InputModes::NONE);
    /// # Ok(())
    /// # }
    /// ```
    pub fn headless(size: Size) -> Self {
        Self::new()
            .with_backend(Backend::Memory)
            .with_viewport(Viewport::Headless {
                columns: size.columns,
                rows: size.rows,
            })
            .with_input(InputModes::ALL)
    }

    /// Write through `backend`.
    pub fn with_backend(mut self, backend: Backend) -> Self {
        self.backend = backend;
        self
    }

    /// Draw in `viewport`.
    pub fn with_viewport(mut self, viewport: Viewport) -> Self {
        self.viewport = viewport;
        self
    }

    /// Request the optional input reports in `input`.
    pub fn with_input(mut self, input: InputModes) -> Self {
        self.input = input;
        self
    }

    /// Enable scroll margins when the fullscreen terminal supports them, or not.
    pub fn with_scrolling_regions(mut self, enabled: bool) -> Self {
        self.scrolling_regions = enabled;
        self
    }

    /// Open with the screen-reader mode and reduced motion in `accessibility`.
    pub fn with_accessibility(mut self, accessibility: AccessibilityOptions) -> Self {
        self.accessibility = accessibility;
        self
    }
}

/// A cell position in the viewport.
///
/// This type is closed: it stays exhaustive and gains no field or variant
/// before a major release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    /// The column, from zero.
    pub column: u16,
    /// The row, from zero.
    pub row: u16,
}

/// What a session's transport supports, from [`Session::transport_capabilities`].
///
/// New fields may be added in a minor release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct TransportCapabilities {
    /// The terminal I/O library in use.
    pub backend: Backend,
    /// Where the session draws.
    pub viewport: Viewport,
    /// The viewport's area on the terminal screen.
    pub area: Rect,
    /// The input reports the transport delivers.
    pub input: InputModes,
    /// The input reports the application requested.
    pub requested_input: InputModes,
    /// The application can place the terminal cursor.
    pub cursor: bool,
    /// Output above the viewport stays in the terminal's scrollback (inline viewports).
    pub scrollback: bool,
    /// The terminal supports scroll margins for fast scrolling.
    pub scrolling_regions: bool,
    /// Link text is written as terminal hyperlinks.
    pub hyperlinks: bool,
    /// Copies are exported to the host clipboard. Browser clients write only during a gesture.
    pub clipboard_export: bool,
    /// A bell request reaches the live terminal.
    pub bell: bool,
}

impl Session {
    /// Open a session with `options`, failing with [`Error::UnsupportedOperation`] when the backend does not accept the viewport.
    ///
    /// ```
    /// use termite::{Backend, Session, SessionOptions, Theme, Viewport};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let options = SessionOptions::new()
    ///     .with_backend(Backend::Memory)
    ///     .with_viewport(Viewport::Headless { columns: 40, rows: 10 });
    /// let session = Session::open(options, Theme::default())?;
    /// assert_eq!(session.transport_capabilities()?.backend, Backend::Memory);
    /// # Ok(())
    /// # }
    /// ```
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
            return Err(Error::unsupported("backend and viewport combination"));
        }
        match options.viewport {
            Viewport::Headless { columns, rows } => {
                Self::headless_session(Size::new(columns, rows), theme, options.input)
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
                _ => Err(Error::unsupported("terminal suspension")),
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
                _ => Err(Error::unsupported("terminal suspension")),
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

    /// Whether a live session has handed the terminal back, for example to run a child process.
    pub fn terminal_suspended(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(matches!(&self.mode, crate::Mode::Suspended(_)))
    }

    /// What the session's transport supports.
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

    /// Place the terminal cursor at a viewport cell, or hide it with `None`. A cell outside the viewport fails with [`Error::InvalidSize`].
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

    /// The cursor position set with [`Session::set_cursor`], if it is inside the viewport.
    pub fn cursor(&self) -> Result<Option<Cursor>, Error> {
        self.ensure_open()?;
        Ok(self
            .cursor
            .filter(|point| point.column < self.size.columns && point.row < self.size.rows))
    }

    /// Clear a live terminal's viewport. Does nothing on a headless session.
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
            return Err(Error::unsupported("terminal scrolling regions"));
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
            return Err(Error::unsupported("inline scrollback"));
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
