//! Fullscreen backend adapters sharing the logical frame and input lifecycle.

use std::{io, ops::Range};

use ratatui::{
    Terminal,
    backend::{Backend as OutputBackend, CrosstermBackend},
};

use crate::{Backend, Cursor, Error, Frame, Rect, Size, terminal::paint_cells};

pub(crate) trait FullscreenOutput {
    fn paint(&mut self, frame: &Frame, cursor: Option<Cursor>) -> io::Result<Rect>;
    fn dimensions(&self) -> io::Result<Size>;
    fn erase(&mut self) -> io::Result<()>;
    fn scroll(&mut self, region: Range<u16>, amount: i16) -> io::Result<()>;
}

impl<B: OutputBackend<Error = io::Error>> FullscreenOutput for Terminal<B> {
    fn paint(&mut self, frame: &Frame, cursor: Option<Cursor>) -> io::Result<Rect> {
        let completed = self.draw(|output| {
            let area = output.area();
            paint_cells(frame, area, output.buffer_mut());
            if let Some(point) =
                cursor.filter(|point| point.column < area.width && point.row < area.height)
            {
                output.set_cursor_position((point.column, point.row));
            }
        })?;
        Ok(Rect::new(
            i32::from(completed.area.x),
            i32::from(completed.area.y),
            completed.area.width,
            completed.area.height,
        ))
    }

    fn dimensions(&self) -> io::Result<Size> {
        self.size().map(|area| Size::new(area.width, area.height))
    }

    fn erase(&mut self) -> io::Result<()> {
        let size = self.size()?;
        self.resize(size.into())
    }
    fn scroll(&mut self, region: Range<u16>, amount: i16) -> io::Result<()> {
        if amount > 0 {
            self.backend_mut()
                .scroll_region_up(region, amount.unsigned_abs())
        } else {
            self.backend_mut()
                .scroll_region_down(region, amount.unsigned_abs())
        }
    }
}

pub(crate) fn open(backend: Backend) -> Result<Box<dyn FullscreenOutput>, Error> {
    let output: Box<dyn FullscreenOutput> = match backend {
        Backend::Crossterm => Box::new(Terminal::new(CrosstermBackend::new(io::stdout()))?),
        #[cfg(all(unix, feature = "backend-termion"))]
        Backend::Termion => Box::new(Terminal::new(ratatui::backend::TermionBackend::new(
            io::stdout(),
        ))?),
        #[cfg(all(unix, feature = "backend-termina"))]
        Backend::Termina => {
            let terminal = ratatui::termina::PlatformTerminal::new()?;
            Box::new(Terminal::new(ratatui::backend::TerminaBackend::new(
                terminal,
            ))?)
        }
        #[cfg(all(unix, feature = "backend-termwiz"))]
        Backend::Termwiz => Box::new(Terminal::new(termwiz_backend()?)?),
        _ => return Err(Error::UnsupportedOperation("fullscreen backend")),
    };
    Ok(output)
}

#[cfg(all(unix, feature = "backend-termwiz"))]
fn termwiz_backend() -> io::Result<ratatui::backend::TermwizBackend> {
    use ratatui::termwiz::{
        caps::Capabilities,
        terminal::{SystemTerminal, buffered::BufferedTerminal},
    };

    let capabilities = Capabilities::new_from_env().map_err(io::Error::other)?;
    let terminal = SystemTerminal::new_from_stdio(capabilities).map_err(io::Error::other)?;
    let buffered = BufferedTerminal::new(terminal).map_err(io::Error::other)?;
    Ok(ratatui::backend::TermwizBackend::with_buffered_terminal(
        buffered,
    ))
}
