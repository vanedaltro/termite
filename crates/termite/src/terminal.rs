use std::{
    io::{self, IsTerminal, Stdout},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        KeyboardEnhancementFlags, MouseButton, MouseEventKind, PopKeyboardEnhancementFlags,
        PushKeyboardEnhancementFlags,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{Terminal, backend::CrosstermBackend, style::Color};

use crate::{
    Error, Frame, InputModes, InteractionInput, KeyPhase, KeySymbol, Modifiers, PointerButton,
    PointerKind, Size,
};

static TERMINAL_OWNED: AtomicBool = AtomicBool::new(false);

pub(crate) struct LiveTerminal {
    renderer: Terminal<CrosstermBackend<Stdout>>,
    modes: TerminalModes,
}

struct TerminalModes {
    raw: bool,
    alternate: bool,
    hidden: bool,
    input: InputModes,
}

impl LiveTerminal {
    pub(crate) fn open(requested: InputModes) -> Result<Self, Error> {
        Self::open_after_raw(requested, || Ok(()))
    }

    fn open_after_raw(
        requested: InputModes,
        after_raw: impl FnOnce() -> io::Result<()>,
    ) -> Result<Self, Error> {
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
            input: InputModes::default(),
        };
        if !terminal::is_raw_mode_enabled()? {
            modes.raw = true;
            terminal::enable_raw_mode()?;
        }
        after_raw()?;
        modes.acquire_input(requested)?;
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

    pub(crate) fn configure_input_modes(
        &mut self,
        requested: InputModes,
    ) -> io::Result<InputModes> {
        self.modes.acquire_input(requested)?;
        Ok(self.modes.input)
    }

    pub(crate) fn input_modes(&self) -> InputModes {
        self.modes.input
    }

    pub(crate) fn poll(&mut self, timeout: Duration) -> Result<Option<InteractionInput>, Error> {
        if !event::poll(timeout)? {
            return Ok(None);
        }
        Ok(Some(normalize(event::read()?)))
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
    fn acquire_input(&mut self, requested: InputModes) -> io::Result<()> {
        if !requested.key_phases && self.input.key_phases {
            disable_key_phases()?;
            self.input.key_phases = false;
        }
        if requested.key_phases
            && !self.input.key_phases
            && terminal::supports_keyboard_enhancement().unwrap_or(false)
        {
            self.input.key_phases = true;
            execute!(
                io::stdout(),
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )?;
        }
        if !requested.mouse && self.input.mouse {
            disable_mouse()?;
            self.input.mouse = false;
        }
        if requested.mouse && !self.input.mouse {
            self.input.mouse = true;
            execute!(io::stdout(), EnableMouseCapture)?;
        }
        if !requested.paste && self.input.paste {
            disable_paste()?;
            self.input.paste = false;
        }
        if requested.paste && !self.input.paste {
            self.input.paste = true;
            execute!(io::stdout(), EnableBracketedPaste)?;
        }
        if !requested.focus && self.input.focus {
            disable_focus()?;
            self.input.focus = false;
        }
        if requested.focus && !self.input.focus {
            self.input.focus = true;
            execute!(io::stdout(), EnableFocusChange)?;
        }
        Ok(())
    }

    fn restore(&mut self) -> io::Result<()> {
        let mut error = Ok(());
        for (flag, cleanup) in [
            (&mut self.hidden, show_cursor as fn() -> io::Result<()>),
            (&mut self.input.focus, disable_focus),
            (&mut self.input.paste, disable_paste),
            (&mut self.input.mouse, disable_mouse),
            (&mut self.input.key_phases, disable_key_phases),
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

fn disable_focus() -> io::Result<()> {
    execute!(io::stdout(), DisableFocusChange)
}
fn disable_paste() -> io::Result<()> {
    execute!(io::stdout(), DisableBracketedPaste)
}
fn disable_mouse() -> io::Result<()> {
    execute!(io::stdout(), DisableMouseCapture)
}
fn disable_key_phases() -> io::Result<()> {
    execute!(io::stdout(), PopKeyboardEnhancementFlags)
}

fn normalize(input: Event) -> InteractionInput {
    match input {
        Event::Resize(columns, rows) => InteractionInput::Resize { columns, rows },
        Event::FocusGained => InteractionInput::TerminalFocus { focused: true },
        Event::FocusLost => InteractionInput::TerminalFocus { focused: false },
        Event::Paste(text) => InteractionInput::Paste { text },
        Event::Key(event) => {
            let mut modifiers = Modifiers::from(event.modifiers);
            modifiers.shift |= event.code == KeyCode::BackTab;
            InteractionInput::Key {
                key: key_symbol(event.code),
                phase: match event.kind {
                    KeyEventKind::Press => KeyPhase::Press,
                    KeyEventKind::Repeat => KeyPhase::Repeat,
                    KeyEventKind::Release => KeyPhase::Release,
                },
                modifiers,
            }
        }
        Event::Mouse(event) => InteractionInput::Pointer {
            column: event.column,
            row: event.row,
            modifiers: event.modifiers.into(),
            pointer: match event.kind {
                MouseEventKind::Down(button) => PointerKind::Down(button.into()),
                MouseEventKind::Up(button) => PointerKind::Up(button.into()),
                MouseEventKind::Drag(button) => PointerKind::Drag(button.into()),
                MouseEventKind::Moved => PointerKind::Move,
                MouseEventKind::ScrollDown => PointerKind::Wheel { x: 0, y: 1 },
                MouseEventKind::ScrollUp => PointerKind::Wheel { x: 0, y: -1 },
                MouseEventKind::ScrollLeft => PointerKind::Wheel { x: -1, y: 0 },
                MouseEventKind::ScrollRight => PointerKind::Wheel { x: 1, y: 0 },
            },
        },
    }
}

impl From<MouseButton> for PointerButton {
    fn from(button: MouseButton) -> Self {
        match button {
            MouseButton::Left => Self::Left,
            MouseButton::Middle => Self::Middle,
            MouseButton::Right => Self::Right,
        }
    }
}

impl From<KeyModifiers> for Modifiers {
    fn from(value: KeyModifiers) -> Self {
        Self {
            shift: value.contains(KeyModifiers::SHIFT),
            control: value.contains(KeyModifiers::CONTROL),
            alt: value.contains(KeyModifiers::ALT),
            super_key: value.contains(KeyModifiers::SUPER),
            hyper: value.contains(KeyModifiers::HYPER),
            meta: value.contains(KeyModifiers::META),
        }
    }
}

fn key_symbol(code: KeyCode) -> KeySymbol {
    match code {
        KeyCode::Backspace => KeySymbol::Backspace,
        KeyCode::Enter => KeySymbol::Enter,
        KeyCode::Left => KeySymbol::Left,
        KeyCode::Right => KeySymbol::Right,
        KeyCode::Up => KeySymbol::Up,
        KeyCode::Down => KeySymbol::Down,
        KeyCode::Home => KeySymbol::Home,
        KeyCode::End => KeySymbol::End,
        KeyCode::PageUp => KeySymbol::PageUp,
        KeyCode::PageDown => KeySymbol::PageDown,
        KeyCode::Tab | KeyCode::BackTab => KeySymbol::Tab,
        KeyCode::Delete => KeySymbol::Delete,
        KeyCode::Insert => KeySymbol::Insert,
        KeyCode::F(value) => KeySymbol::Function(value),
        KeyCode::Char(value) => KeySymbol::Character(value),
        KeyCode::Null => KeySymbol::Null,
        KeyCode::Esc => KeySymbol::Escape,
        KeyCode::CapsLock => KeySymbol::CapsLock,
        KeyCode::ScrollLock => KeySymbol::ScrollLock,
        KeyCode::NumLock => KeySymbol::NumLock,
        KeyCode::PrintScreen => KeySymbol::PrintScreen,
        KeyCode::Pause => KeySymbol::Pause,
        KeyCode::Menu => KeySymbol::Menu,
        KeyCode::KeypadBegin => KeySymbol::KeypadBegin,
        KeyCode::Media(value) => KeySymbol::Media(format!("{value:?}")),
        KeyCode::Modifier(value) => KeySymbol::Modifier(format!("{value:?}")),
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
    #[ignore = "run by verify-consumers.sh on a pseudoterminal"]
    fn startup_rollback_pty() {
        assert!(!terminal::is_raw_mode_enabled().unwrap());
        let result = LiveTerminal::open_after_raw(InputModes::default(), || {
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
