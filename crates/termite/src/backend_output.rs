//! Terminal adapters for Termite's logical cell frames.

use std::{
    io::{self, Write},
    ops::Range,
    sync::LazyLock,
};

use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Attribute, Print, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};

use crate::{Backend, Cell, Error, Frame, Rect, Size, terminal::terminal_color};

static BLANK: LazyLock<Cell> = LazyLock::new(Cell::default);

pub(crate) fn changed_cells<'a>(
    previous: Option<&'a Frame>,
    frame: &'a Frame,
    size: Size,
    paint_all: bool,
) -> impl Iterator<Item = (u16, u16, &'a Cell)> {
    (0..size.rows).flat_map(move |row| {
        (0..size.columns).filter_map(move |column| {
            let next = visible_cell(Some(frame), size.columns, column, row);
            (next.width > 0
                && (paint_all || next != visible_cell(previous, size.columns, column, row)))
            .then_some((column, row, next))
        })
    })
}

fn visible_cell(frame: Option<&Frame>, columns: u16, column: u16, row: u16) -> &Cell {
    let Some(frame) = frame else {
        return &BLANK;
    };
    let Some(cell) = frame.cell(column, row) else {
        return &BLANK;
    };
    let mut start = column;
    let mut leader = cell;
    while leader.width == 0 {
        let Some(left) = start.checked_sub(1) else {
            return &BLANK;
        };
        start = left;
        leader = frame.cell(start, row).expect("same frame row");
    }
    if leader.width <= columns - start {
        cell
    } else {
        &BLANK
    }
}

pub(crate) fn draw_ansi<'a>(
    output: &mut impl Write,
    area: Rect,
    updates: impl Iterator<Item = (u16, u16, &'a Cell)>,
) -> io::Result<()> {
    let mut commands = io::BufWriter::new(output);
    let mut position = None;
    let mut style = None;
    for (column, row, cell) in updates {
        let x = area.x as u16 + column;
        let y = area.y as u16 + row;
        if position != Some((x, y)) {
            queue!(commands, MoveTo(x, y))?;
        }
        if style != Some(cell.style) {
            queue!(
                commands,
                SetAttribute(Attribute::Reset),
                SetForegroundColor(terminal_color(cell.style.foreground)),
                SetBackgroundColor(terminal_color(cell.style.background))
            )?;
            if cell.style.bold {
                queue!(commands, SetAttribute(Attribute::Bold))?;
            }
            style = Some(cell.style);
        }
        queue!(commands, Print(&cell.symbol))?;
        position = Some((x + cell.width, y));
    }
    if style.is_some() {
        queue!(commands, SetAttribute(Attribute::Reset))?;
        commands.flush()?;
    }
    Ok(())
}

pub(crate) struct Fullscreen {
    device: Device,
    size: Size,
    previous: Option<Frame>,
}

enum Device {
    Crossterm(io::Stdout),
    #[cfg(all(unix, feature = "backend-termion"))]
    Termion(io::Stdout),
    #[cfg(all(unix, feature = "backend-termina"))]
    Termina(termina::PlatformTerminal),
    #[cfg(all(unix, feature = "backend-termwiz"))]
    Termwiz(termwiz::terminal::SystemTerminal),
}

impl Fullscreen {
    pub(crate) fn open(backend: Backend, size: Size) -> Result<Self, Error> {
        let device = match backend {
            Backend::Crossterm => Device::Crossterm(io::stdout()),
            #[cfg(all(unix, feature = "backend-termion"))]
            Backend::Termion => Device::Termion(io::stdout()),
            #[cfg(all(unix, feature = "backend-termina"))]
            Backend::Termina => Device::Termina(termina::PlatformTerminal::new()?),
            #[cfg(all(unix, feature = "backend-termwiz"))]
            Backend::Termwiz => {
                use termwiz::{caps::Capabilities, terminal::SystemTerminal};
                let caps = Capabilities::new_from_env().map_err(io::Error::other)?;
                Device::Termwiz(SystemTerminal::new_from_stdio(caps).map_err(io::Error::other)?)
            }
            _ => return Err(Error::UnsupportedOperation("fullscreen backend")),
        };
        Ok(Self {
            device,
            size,
            previous: None,
        })
    }

    pub(crate) fn paint(&mut self, frame: &Frame) -> io::Result<Rect> {
        let size = self.dimensions()?;
        if size != self.size {
            self.erase()?;
            self.size = size;
        }
        let area = Rect::new(0, 0, size.columns, size.rows);
        let updates = changed_cells(self.previous.as_ref(), frame, size, false);
        match &mut self.device {
            Device::Crossterm(output) => draw_ansi(output, area, updates)?,
            #[cfg(all(unix, feature = "backend-termion"))]
            Device::Termion(output) => draw_ansi(output, area, updates)?,
            #[cfg(all(unix, feature = "backend-termina"))]
            Device::Termina(output) => draw_ansi(output, area, updates)?,
            #[cfg(all(unix, feature = "backend-termwiz"))]
            Device::Termwiz(output) => draw_termwiz(output, updates)?,
        }
        self.previous = Some(frame.clone());
        Ok(area)
    }

    pub(crate) fn dimensions(&self) -> io::Result<Size> {
        let (columns, rows) = match &self.device {
            #[cfg(all(unix, feature = "backend-termion"))]
            Device::Termion(_) => termion::terminal_size()?,
            #[cfg(all(unix, feature = "backend-termina"))]
            Device::Termina(output) => {
                use termina::Terminal;
                let size = output.get_dimensions()?;
                (size.cols, size.rows)
            }
            _ => terminal::size()?,
        };
        Ok(Size::new(columns, rows))
    }

    pub(crate) fn erase(&mut self) -> io::Result<()> {
        self.previous = None;
        match &mut self.device {
            Device::Crossterm(output) => crossterm::execute!(output, Clear(ClearType::All)),
            #[cfg(all(unix, feature = "backend-termion"))]
            Device::Termion(output) => {
                write!(output, "{}", termion::clear::All).and_then(|()| output.flush())
            }
            #[cfg(all(unix, feature = "backend-termina"))]
            Device::Termina(output) => crossterm::execute!(output, Clear(ClearType::All)),
            #[cfg(all(unix, feature = "backend-termwiz"))]
            Device::Termwiz(output) => {
                use termwiz::{color::ColorAttribute, surface::Change, terminal::Terminal};
                output
                    .render(&[Change::ClearScreen(ColorAttribute::Default)])
                    .and_then(|()| output.flush())
                    .map_err(io::Error::other)
            }
        }
    }

    pub(crate) fn scroll(&mut self, region: Range<u16>, amount: i16) -> io::Result<()> {
        let output = match &mut self.device {
            Device::Crossterm(output) => output,
            #[cfg(any(
                all(unix, feature = "backend-termion"),
                all(unix, feature = "backend-termina"),
                all(unix, feature = "backend-termwiz")
            ))]
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "terminal scrolling regions",
                ));
            }
        };
        let direction = if amount > 0 { 'S' } else { 'T' };
        // Always attempt to reset the margins, including after a failed scroll.
        let scrolled = write!(
            output,
            "\x1b[{};{}r\x1b[{}{direction}",
            region.start + 1,
            region.end,
            amount.unsigned_abs()
        );
        let reset = output.write_all(b"\x1b[r").and_then(|()| output.flush());
        scrolled.and(reset)
    }
}

#[cfg(all(unix, feature = "backend-termwiz"))]
fn draw_termwiz<'a>(
    output: &mut termwiz::terminal::SystemTerminal,
    updates: impl Iterator<Item = (u16, u16, &'a Cell)>,
) -> io::Result<()> {
    use termwiz::{
        cell::{CellAttributes, Intensity},
        surface::{Change, Position},
        terminal::Terminal,
    };

    let mut changes = Vec::new();
    let mut position = None;
    let mut style = None;
    for (column, row, cell) in updates {
        if position != Some((column, row)) {
            changes.push(Change::CursorPosition {
                x: Position::Absolute(usize::from(column)),
                y: Position::Absolute(usize::from(row)),
            });
        }
        if style != Some(cell.style) {
            let mut attributes = CellAttributes::default();
            attributes
                .set_foreground(termwiz_color(cell.style.foreground))
                .set_background(termwiz_color(cell.style.background))
                .set_intensity(if cell.style.bold {
                    Intensity::Bold
                } else {
                    Intensity::Normal
                });
            changes.push(Change::AllAttributes(attributes));
            style = Some(cell.style);
        }
        match changes.last_mut() {
            Some(Change::Text(text)) => text.push_str(&cell.symbol),
            _ => changes.push(Change::Text(cell.symbol.clone())),
        }
        position = Some((column + cell.width, row));
    }
    if !changes.is_empty() {
        changes.push(Change::AllAttributes(CellAttributes::default()));
        output
            .render(&changes)
            .and_then(|()| output.flush())
            .map_err(io::Error::other)?;
    }
    Ok(())
}

#[cfg(all(unix, feature = "backend-termwiz"))]
fn termwiz_color(color: crate::Color) -> termwiz::color::ColorAttribute {
    use termwiz::color::{AnsiColor, ColorAttribute, SrgbaTuple};
    match color {
        crate::Color::Default => ColorAttribute::Default,
        crate::Color::White => AnsiColor::White.into(),
        crate::Color::Cyan => AnsiColor::Teal.into(),
        crate::Color::Indexed(index) => ColorAttribute::PaletteIndex(index),
        crate::Color::Rgb(r, g, b) => {
            ColorAttribute::TrueColorWithDefaultFallback(SrgbaTuple::from((r, g, b)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, Session, Theme};

    fn frame(text: &str) -> Frame {
        let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
        session.submit(Node::label(1, text)).unwrap();
        session.draw().unwrap()
    }

    #[test]
    fn replacing_wide_glyphs_repaints_the_released_cells() {
        let wide = frame("界a");
        let narrow = frame("ba");
        let changes = |before, after| {
            changed_cells(Some(before), after, Size::new(4, 1), false)
                .map(|(column, _, cell)| (column, cell.symbol.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            changes(&wide, &narrow),
            [(0, "b".into()), (1, "a".into()), (2, " ".into())]
        );
        assert_eq!(changes(&narrow, &wide), [(0, "界".into()), (2, "a".into())]);
        assert!(changes(&wide, &wide).is_empty());
    }

    #[test]
    fn panel_paint_clears_clipped_glyphs_at_the_right_edge() {
        let frame = frame("a界");
        let updates: Vec<_> = changed_cells(None, &frame, Size::new(2, 1), true)
            .map(|(column, row, cell)| (column, row, cell.symbol.as_str()))
            .collect();
        assert_eq!(updates, [(0, 0, "a"), (1, 0, " ")]);
    }
}
