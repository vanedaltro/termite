//! Render [Ratatui](https://ratatui.rs) widgets through Termite.
//!
//! Two adapters help an application move from Ratatui to Termite one piece
//! at a time:
//!
//! - [`TermiteBackend`] implements Ratatui's [`Backend`] over an
//!   [`ImmediateTerminal`], so an unchanged `ratatui::Terminal` draws
//!   through Termite's renderer: its diffing and terminal output, color
//!   policy, snapshots and SVG export.
//! - [`RatatuiWidget`] and [`StatefulRatatuiWidget`] wrap a Ratatui widget
//!   as a Termite [`ImmediateWidget`], so it can be drawn into a Termite
//!   [`Frame`](termite::immediate::Frame) next to Termite widgets.
//!
//! ```
//! use ratatui_core::{text::Line, widgets::Widget};
//! use termite::{Size, Theme, immediate::ImmediateTerminal};
//! use termite_ratatui_compat::RatatuiWidget;
//!
//! let mut terminal = ImmediateTerminal::headless(Size::new(20, 1), Theme::default()).unwrap();
//! let frame = terminal
//!     .draw(|frame| frame.render_widget(RatatuiWidget(Line::from("from Ratatui")), frame.area()))
//!     .unwrap();
//! assert!(frame.snapshot_text().contains("|from Ratatui        |"));
//! ```
//!
//! This crate is not published and lives outside Termite's workspace, so
//! Termite's own crates and release profiles never depend on Ratatui.

use std::{error::Error as StdError, fmt};

use ratatui_core::{
    backend::{Backend, ClearType, WindowSize},
    buffer::{Buffer as RatatuiBuffer, Cell as RatatuiCell, CellDiffOption},
    layout::{Position, Rect as RatatuiRect, Size as RatatuiSize},
    style::{Color as RatatuiColor, Modifier},
    widgets::{StatefulWidget, Widget},
};
use termite::{
    Blink, Color, Rect, Size, TextAttributes, Underline,
    immediate::{Buffer, CellStyle, ImmediateTerminal, ImmediateWidget, StatefulImmediateWidget},
};

/// Convert a Ratatui color. The sixteen named colors map to the indexed
/// palette entries 0 to 15; `Reset` is the terminal default.
pub fn color(color: RatatuiColor) -> Color {
    match color {
        RatatuiColor::Reset => Color::Default,
        RatatuiColor::Black => Color::Indexed(0),
        RatatuiColor::Red => Color::Indexed(1),
        RatatuiColor::Green => Color::Indexed(2),
        RatatuiColor::Yellow => Color::Indexed(3),
        RatatuiColor::Blue => Color::Indexed(4),
        RatatuiColor::Magenta => Color::Indexed(5),
        RatatuiColor::Cyan => Color::Indexed(6),
        RatatuiColor::Gray => Color::Indexed(7),
        RatatuiColor::DarkGray => Color::Indexed(8),
        RatatuiColor::LightRed => Color::Indexed(9),
        RatatuiColor::LightGreen => Color::Indexed(10),
        RatatuiColor::LightYellow => Color::Indexed(11),
        RatatuiColor::LightBlue => Color::Indexed(12),
        RatatuiColor::LightMagenta => Color::Indexed(13),
        RatatuiColor::LightCyan => Color::Indexed(14),
        RatatuiColor::White => Color::Indexed(15),
        RatatuiColor::Rgb(red, green, blue) => Color::Rgb(red, green, blue),
        RatatuiColor::Indexed(index) => Color::Indexed(index),
    }
}

/// The complete Termite style of a Ratatui cell.
pub fn cell_style(cell: &RatatuiCell) -> CellStyle {
    let modifier = cell.modifier;
    let attributes = TextAttributes::NONE
        .with_dim(modifier.contains(Modifier::DIM))
        .with_italic(modifier.contains(Modifier::ITALIC))
        .with_underline(if modifier.contains(Modifier::UNDERLINED) {
            Underline::Single
        } else {
            Underline::None
        })
        .with_blink(if modifier.contains(Modifier::RAPID_BLINK) {
            Blink::Rapid
        } else if modifier.contains(Modifier::SLOW_BLINK) {
            Blink::Slow
        } else {
            Blink::None
        })
        .with_reverse(modifier.contains(Modifier::REVERSED))
        .with_hidden(modifier.contains(Modifier::HIDDEN))
        .with_strike(modifier.contains(Modifier::CROSSED_OUT));
    CellStyle::from(termite::AttributedStyle {
        style: termite::Style::new()
            .with_foreground(color(cell.fg))
            .with_background(color(cell.bg))
            .with_bold(modifier.contains(Modifier::BOLD)),
        attributes,
    })
}

fn termite_rect(area: RatatuiRect) -> Rect {
    Rect::new(
        i32::from(area.x),
        i32::from(area.y),
        area.width,
        area.height,
    )
}

/// The Ratatui rectangle covering the part of a Termite rectangle with
/// non-negative coordinates.
fn ratatui_rect(area: Rect) -> RatatuiRect {
    let x = area.x.clamp(0, i32::from(u16::MAX));
    let y = area.y.clamp(0, i32::from(u16::MAX));
    let width = area.right().clamp(x, i32::from(u16::MAX)) - x;
    let height = area.bottom().clamp(y, i32::from(u16::MAX)) - y;
    RatatuiRect::new(x as u16, y as u16, width as u16, height as u16)
}

/// Write one Ratatui cell into a Termite buffer. Returns the column after
/// the written glyph, so callers can skip the continuation cells Ratatui
/// keeps after a wide symbol.
fn put(buffer: &mut Buffer, x: u16, y: u16, cell: &RatatuiCell) -> i32 {
    let (x, y) = (i32::from(x), i32::from(y));
    let symbol = cell.symbol();
    if cell.diff_option == CellDiffOption::Skip || symbol.is_empty() {
        return x + 1;
    }
    let end = buffer.set_string(x, y, symbol, cell_style(cell));
    end.max(x + 1)
}

/// Copy a rendered Ratatui buffer into a Termite buffer at the same
/// coordinates, keeping wide glyphs whole.
pub fn copy_buffer(source: &RatatuiBuffer, target: &mut Buffer) {
    let area = source.area;
    for y in area.top()..area.bottom() {
        let mut next = i32::from(area.left());
        for x in area.left()..area.right() {
            if i32::from(x) < next {
                continue;
            }
            next = put(target, x, y, &source[(x, y)]);
        }
    }
}

/// A Ratatui widget drawn as a Termite immediate widget.
///
/// The widget renders into a Ratatui buffer the size of the area, which is
/// then copied into the frame with the colors and modifiers converted.
pub struct RatatuiWidget<W>(pub W);

impl<W: Widget> ImmediateWidget for RatatuiWidget<W> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = ratatui_rect(area.intersection(buffer.area()));
        let mut source = RatatuiBuffer::empty(area);
        self.0.render(area, &mut source);
        copy_buffer(&source, buffer);
    }
}

/// A Ratatui stateful widget drawn as a Termite immediate widget, with the
/// widget's own Ratatui state.
pub struct StatefulRatatuiWidget<W>(pub W);

impl<W: StatefulWidget> StatefulImmediateWidget for StatefulRatatuiWidget<W> {
    type State = W::State;

    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut W::State) {
        let area = ratatui_rect(area.intersection(buffer.area()));
        let mut source = RatatuiBuffer::empty(area);
        self.0.render(area, &mut source, state);
        copy_buffer(&source, buffer);
    }
}

/// An error from the Termite session behind a [`TermiteBackend`].
#[derive(Debug)]
pub struct BackendError(pub termite::Error);

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl StdError for BackendError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self.0)
    }
}

impl From<termite::Error> for BackendError {
    fn from(error: termite::Error) -> Self {
        Self(error)
    }
}

/// Ratatui's [`Backend`] over a Termite [`ImmediateTerminal`].
///
/// Ratatui sends the cells it changed; the backend keeps the whole screen
/// and presents it as one immediate frame on `flush`, so Termite does the
/// terminal output. Use [`TermiteBackend::terminal_mut`] for Termite's
/// events, waker and session services.
pub struct TermiteBackend {
    terminal: ImmediateTerminal,
    screen: Buffer,
    cursor: Position,
    cursor_visible: bool,
}

impl TermiteBackend {
    pub fn new(mut terminal: ImmediateTerminal) -> Result<Self, BackendError> {
        let size = terminal.size()?;
        Ok(Self {
            terminal,
            screen: Buffer::empty(Rect::new(0, 0, size.columns, size.rows)),
            cursor: Position::ORIGIN,
            cursor_visible: false,
        })
    }

    pub fn terminal(&self) -> &ImmediateTerminal {
        &self.terminal
    }

    pub fn terminal_mut(&mut self) -> &mut ImmediateTerminal {
        &mut self.terminal
    }

    pub fn into_terminal(self) -> ImmediateTerminal {
        self.terminal
    }

    /// The screen as the backend holds it, before the next flush.
    pub fn screen(&self) -> &Buffer {
        &self.screen
    }

    fn sync_size(&mut self) -> Result<Size, BackendError> {
        let size = self.terminal.size()?;
        let area = Rect::new(0, 0, size.columns, size.rows);
        if self.screen.area() != area {
            self.screen.resize(area);
        }
        Ok(size)
    }
}

impl Backend for TermiteBackend {
    type Error = BackendError;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a RatatuiCell)>,
    {
        self.sync_size()?;
        for (x, y, cell) in content {
            put(&mut self.screen, x, y, cell);
        }
        Ok(())
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        self.cursor_visible = false;
        Ok(())
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        self.cursor_visible = true;
        Ok(())
    }

    fn get_cursor_position(&mut self) -> Result<Position, Self::Error> {
        Ok(self.cursor)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Self::Error> {
        self.cursor = position.into();
        Ok(())
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.sync_size()?;
        self.screen.reset();
        Ok(())
    }

    fn clear_region(&mut self, clear_type: ClearType) -> Result<(), Self::Error> {
        let area = self.screen.area();
        let (x, y) = (i32::from(self.cursor.x), i32::from(self.cursor.y));
        let width = i32::from(area.width);
        let rows = |from: i32, to: i32| {
            Rect::new(
                0,
                from,
                area.width,
                to.clamp(from, area.bottom()).saturating_sub(from) as u16,
            )
        };
        match clear_type {
            ClearType::All => self.screen.reset(),
            ClearType::AfterCursor => {
                self.screen
                    .clear(Rect::new(x, y, (width - x).max(0) as u16, 1));
                self.screen.clear(rows(y + 1, area.bottom()));
            }
            ClearType::BeforeCursor => {
                self.screen.clear(rows(0, y));
                self.screen.clear(Rect::new(0, y, (x + 1).max(0) as u16, 1));
            }
            ClearType::CurrentLine => self.screen.clear(Rect::new(0, y, area.width, 1)),
            ClearType::UntilNewLine => {
                self.screen
                    .clear(Rect::new(x, y, (width - x).max(0) as u16, 1));
            }
        }
        Ok(())
    }

    fn size(&self) -> Result<RatatuiSize, Self::Error> {
        let area = self.screen.area();
        Ok(RatatuiSize::new(area.width, area.height))
    }

    fn window_size(&mut self) -> Result<WindowSize, Self::Error> {
        let size = self.sync_size()?;
        Ok(WindowSize {
            columns_rows: RatatuiSize::new(size.columns, size.rows),
            pixels: RatatuiSize::new(0, 0),
        })
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        let screen = &self.screen;
        let cursor = self
            .cursor_visible
            .then(|| (i32::from(self.cursor.x), i32::from(self.cursor.y)));
        self.terminal.draw(|frame| {
            frame.buffer_mut().merge(screen);
            if let Some(position) = cursor {
                frame.set_cursor_position(position);
            }
        })?;
        Ok(())
    }
}

/// The area of a Ratatui rectangle as a Termite rectangle.
pub fn rect(area: RatatuiRect) -> Rect {
    termite_rect(area)
}
