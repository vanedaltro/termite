//! Fixed and inline terminal regions that only repaint their visible cells.

use std::io::{self, Stdout, Write};

use crossterm::{
    cursor::{self, MoveTo},
    queue,
    style::{Attribute, Print, SetAttribute},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    buffer::Buffer,
    layout::Rect as BackendRect,
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{Cursor, Rect, Size, Viewport};

pub(crate) struct Panel {
    backend: CrosstermBackend<Stdout>,
    viewport: Viewport,
    screen: Size,
    area: Rect,
    previous: Option<Buffer>,
}

impl Panel {
    pub fn new(viewport: Viewport, screen: Size, stdout: Stdout) -> io::Result<Self> {
        let mut panel = Self {
            backend: CrosstermBackend::new(stdout),
            viewport,
            screen,
            area: match viewport {
                Viewport::Fixed { .. } => viewport.fixed_area(screen),
                Viewport::Inline { rows } => {
                    let (_, cursor_row) = cursor::position()?;
                    let height = rows.min(screen.rows);
                    Rect::new(
                        0,
                        i32::from(cursor_row.min(screen.rows)),
                        screen.columns,
                        height,
                    )
                }
                _ => unreachable!("panel viewport"),
            },
            previous: None,
        };
        if let Viewport::Inline { .. } = viewport {
            let overflow = i32::max(0, panel.area.bottom() - i32::from(screen.rows)) as u16;
            panel.scroll_display(overflow)?;
            panel.area.y -= i32::from(overflow);
        }
        Ok(panel)
    }

    pub const fn area(&self) -> Rect {
        self.area
    }

    pub fn resize(&mut self, screen: Size) -> io::Result<()> {
        if screen == self.screen {
            return Ok(());
        }
        let previous = self
            .area
            .intersection(Rect::new(0, 0, screen.columns, screen.rows));
        let next = match self.viewport {
            Viewport::Fixed { .. } => self.viewport.fixed_area(screen),
            Viewport::Inline { rows } => {
                let height = rows.min(screen.rows);
                let y = self.area.y.min(i32::from(screen.rows - height));
                Rect::new(0, y, screen.columns, height)
            }
            _ => unreachable!("panel viewport"),
        };
        self.screen = screen;
        if previous != next && self.previous.is_some() {
            self.clear_area(previous)?;
        }
        self.area = next;
        self.previous = None;
        Ok(())
    }

    pub fn draw(&mut self, frame: &crate::Frame) -> io::Result<()> {
        if self.area.empty() {
            return Ok(());
        }
        let area = BackendRect::new(
            self.area.x as u16,
            self.area.y as u16,
            self.area.width,
            self.area.height,
        );
        let mut next = Buffer::empty(area);
        crate::terminal::paint_cells(frame, area, &mut next);
        if let Some(previous) = &self.previous {
            self.backend.draw(previous.diff(&next).into_iter())?;
        } else {
            self.backend
                .draw(next.content.iter().enumerate().filter_map(|(index, cell)| {
                    let (x, y) = next.pos_of(index);
                    let local_x = x - area.x;
                    let local_y = y - area.y;
                    let start = frame
                        .cell(local_x, local_y)
                        .is_none_or(|cell| cell.width > 0);
                    start.then_some((x, y, cell))
                }))?;
        }
        Backend::flush(&mut self.backend)?;
        self.previous = Some(next);
        Ok(())
    }

    pub fn clear(&mut self) -> io::Result<()> {
        self.clear_area(self.area)?;
        self.previous = None;
        Ok(())
    }

    pub fn insert_before(&mut self, text: &str) -> io::Result<()> {
        if self.area.empty() {
            return Ok(());
        }
        self.previous = None;
        for line in text.split_terminator('\n') {
            let row = self.area.y as u16;
            let line = printable_line(line, self.area.width);
            self.write_line(row, &line)?;
            if self.area.bottom() < i32::from(self.screen.rows) {
                self.area.y += 1;
            } else {
                self.scroll_display(1)?;
            }
        }
        <_ as Write>::flush(&mut self.backend)
    }

    pub fn set_cursor(&mut self, cursor: Cursor) -> io::Result<()> {
        queue!(
            self.backend,
            MoveTo(
                self.area.x as u16 + cursor.column,
                self.area.y as u16 + cursor.row
            )
        )?;
        <_ as Write>::flush(&mut self.backend)
    }

    pub fn finish(&mut self) -> io::Result<()> {
        if matches!(self.viewport, Viewport::Inline { .. }) && !self.area.empty() {
            if self.area.bottom() < i32::from(self.screen.rows) {
                queue!(self.backend, MoveTo(0, self.area.bottom() as u16))?;
                <_ as Write>::flush(&mut self.backend)?;
            } else {
                self.scroll_display(1)?;
            }
        }
        Ok(())
    }

    fn clear_area(&mut self, area: Rect) -> io::Result<()> {
        if area.empty() {
            return Ok(());
        }
        let blank = " ".repeat(usize::from(area.width));
        for row in area.y..area.bottom() {
            queue!(
                self.backend,
                MoveTo(area.x as u16, row as u16),
                SetAttribute(Attribute::Reset),
                Print(&blank)
            )?;
        }
        <_ as Write>::flush(&mut self.backend)
    }

    fn write_line(&mut self, row: u16, line: &str) -> io::Result<()> {
        queue!(
            self.backend,
            MoveTo(0, row),
            SetAttribute(Attribute::Reset),
            Print(line)
        )
    }

    fn scroll_display(&mut self, rows: u16) -> io::Result<()> {
        if rows == 0 || self.screen.rows == 0 {
            return Ok(());
        }
        let newlines = "\r\n".repeat(usize::from(rows));
        queue!(
            self.backend,
            MoveTo(0, self.screen.rows - 1),
            Print(newlines)
        )?;
        <_ as Write>::flush(&mut self.backend)
    }
}

fn printable_line(text: &str, columns: u16) -> String {
    let mut output = String::new();
    let mut remaining = usize::from(columns);
    for grapheme in text.trim_end_matches('\r').graphemes(true) {
        let symbol = crate::rich_text::display_symbol(grapheme);
        let width = symbol.width();
        if width > remaining {
            break;
        }
        if width != 0 {
            output.push_str(symbol);
            remaining -= width;
        }
    }
    output.extend(std::iter::repeat_n(' ', remaining));
    output
}
