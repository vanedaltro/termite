use std::{
    io::{self, IsTerminal, Stdout},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use crossterm::{
    cursor::{Hide, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{Terminal, backend::CrosstermBackend, style::Color};

use crate::{Error, Frame, Input, Size};

static TERMINAL_OWNED: AtomicBool = AtomicBool::new(false);

pub(crate) struct LiveTerminal {
    renderer: Terminal<CrosstermBackend<Stdout>>,
    modes: TerminalModes,
}

struct TerminalModes {
    raw: bool,
    alternate: bool,
    hidden: bool,
}

impl LiveTerminal {
    pub(crate) fn open() -> Result<Self, Error> {
        Self::open_after_raw(|| Ok(()))
    }

    fn open_after_raw(after_raw: impl FnOnce() -> io::Result<()>) -> Result<Self, Error> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(Error::NoTerminal);
        }
        if TERMINAL_OWNED.swap(true, Ordering::AcqRel) {
            return Err(Error::TerminalInUse);
        }
        let mut modes = TerminalModes {
            raw: false,
            alternate: false,
            hidden: false,
        };
        if !terminal::is_raw_mode_enabled()? {
            modes.raw = true;
            terminal::enable_raw_mode()?;
        }
        after_raw()?;
        modes.alternate = true;
        execute!(io::stdout(), EnterAlternateScreen)?;
        modes.hidden = true;
        execute!(io::stdout(), Hide)?;
        let (columns, rows) = terminal::size()?;
        Size::new(columns, rows).cell_count()?;
        let renderer = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        Ok(Self { renderer, modes })
    }

    pub(crate) fn size(&self) -> io::Result<Size> {
        let area = self.renderer.size()?;
        Ok(Size::new(area.width, area.height))
    }

    pub(crate) fn poll(&mut self, timeout: Duration) -> Result<Option<Input>, Error> {
        if !event::poll(timeout)? {
            return Ok(None);
        }
        let input = match event::read()? {
            Event::Resize(columns, rows) => Input::Resize(Size::new(columns, rows)),
            Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => Input::BackTab,
                KeyCode::Tab => Input::Tab,
                KeyCode::BackTab => Input::BackTab,
                KeyCode::Enter => Input::Enter,
                KeyCode::Esc => Input::Escape,
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    Input::Interrupt
                }
                _ => Input::Other,
            },
            _ => Input::Other,
        };
        Ok(Some(input))
    }

    pub(crate) fn draw(&mut self, frame: &Frame) -> Result<(), Error> {
        self.renderer.draw(|output| {
            let area = output.area();
            let buffer = output.buffer_mut();
            for row in 0..area.height.min(frame.size().rows) {
                for column in 0..area.width.min(frame.size().columns) {
                    let source = frame.cell(column, row).expect("frame bounds");
                    if source.width == 0 || source.width > area.width - column {
                        continue;
                    }
                    let cell = &mut buffer[(column, row)];
                    cell.set_symbol(&source.symbol);
                    cell.set_fg(color(source.style.foreground));
                    cell.set_bg(color(source.style.background));
                    if source.style.bold {
                        cell.modifier.insert(ratatui::style::Modifier::BOLD);
                    }
                }
            }
        })?;
        Ok(())
    }

    pub(crate) fn restore(&mut self) -> io::Result<()> {
        self.modes.restore()
    }
}

impl TerminalModes {
    fn restore(&mut self) -> io::Result<()> {
        let mut error = Ok(());
        for (flag, cleanup) in [
            (&mut self.hidden, show_cursor as fn() -> io::Result<()>),
            (&mut self.alternate, leave_screen),
            (&mut self.raw, terminal::disable_raw_mode),
        ] {
            if *flag {
                match cleanup() {
                    Ok(()) => *flag = false,
                    Err(failure) if error.is_ok() => error = Err(failure),
                    Err(_) => {}
                }
            }
        }
        error
    }
}

impl Drop for TerminalModes {
    fn drop(&mut self) {
        let _ = self.restore();
        TERMINAL_OWNED.store(false, Ordering::Release);
    }
}

fn show_cursor() -> io::Result<()> {
    execute!(io::stdout(), Show)
}
fn leave_screen() -> io::Result<()> {
    execute!(io::stdout(), LeaveAlternateScreen)
}

fn color(color: crate::Color) -> Color {
    match color {
        crate::Color::Default => Color::Reset,
        crate::Color::White => Color::White,
        crate::Color::Cyan => Color::Cyan,
        crate::Color::Indexed(index) => Color::Indexed(index),
        crate::Color::Rgb(red, green, blue) => Color::Rgb(red, green, blue),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "run by verify-foundation.sh on a pseudoterminal"]
    fn startup_rollback_pty() {
        assert!(!terminal::is_raw_mode_enabled().unwrap());
        let result = LiveTerminal::open_after_raw(|| {
            assert!(terminal::is_raw_mode_enabled().unwrap());
            Err(io::Error::other("injected startup failure"))
        });
        assert!(
            matches!(result, Err(Error::Io(error)) if error.to_string() == "injected startup failure")
        );
        assert!(!terminal::is_raw_mode_enabled().unwrap());
        assert!(!TERMINAL_OWNED.load(Ordering::Acquire));
    }
}
