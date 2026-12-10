//! Fixed and inline terminal regions that only repaint their visible cells.

use std::io::{self, Stdout, Write};

use crossterm::{
    cursor::{self, MoveTo},
    queue,
    style::{Attribute, Print, SetAttribute},
};

use crate::{
    Cursor, Rect, RenderedFrame, Size, Viewport,
    backend_output::{changed_cells, draw_ansi},
};

pub(crate) struct Panel {
    output: Stdout,
    viewport: Viewport,
    screen: Size,
    area: Rect,
    previous: Option<RenderedFrame>,
}

impl Panel {
    pub fn new(viewport: Viewport, screen: Size, stdout: Stdout) -> io::Result<Self> {
        let mut panel = Self {
            output: stdout,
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

    pub fn draw(&mut self, frame: &RenderedFrame, resync: bool) -> io::Result<()> {
        if self.area.empty() {
            return Ok(());
        }
        let size = Size::new(self.area.width, self.area.height);
        let updates = changed_cells(self.previous.as_ref(), frame, size, self.previous.is_none());
        draw_ansi(&mut self.output, self.area, updates, resync)?;
        self.previous = Some(frame.clone());
        Ok(())
    }

    pub fn write_control(&mut self, command: &[u8]) -> io::Result<()> {
        self.output.write_all(command)?;
        self.output.flush()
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
        self.output.flush()
    }

    pub fn set_cursor(&mut self, cursor: Cursor) -> io::Result<()> {
        queue!(
            self.output,
            MoveTo(
                self.area.x as u16 + cursor.column,
                self.area.y as u16 + cursor.row
            )
        )?;
        self.output.flush()
    }

    pub fn finish(&mut self) -> io::Result<()> {
        if matches!(self.viewport, Viewport::Inline { .. }) && !self.area.empty() {
            if self.area.bottom() < i32::from(self.screen.rows) {
                queue!(self.output, MoveTo(0, self.area.bottom() as u16))?;
                self.output.flush()?;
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
                self.output,
                MoveTo(area.x as u16, row as u16),
                SetAttribute(Attribute::Reset),
                Print(&blank)
            )?;
        }
        self.output.flush()
    }

    fn write_line(&mut self, row: u16, line: &str) -> io::Result<()> {
        queue!(
            self.output,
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
            self.output,
            MoveTo(0, self.screen.rows - 1),
            Print(newlines)
        )?;
        self.output.flush()
    }
}

fn printable_line(text: &str, columns: u16) -> String {
    let mut output = String::new();
    let mut remaining = usize::from(columns);
    for (_, grapheme) in crate::text::clusters(text.trim_end_matches('\r')) {
        if crate::text::is_hard_break(grapheme) {
            break;
        }
        let symbol = crate::text::display_symbol(grapheme);
        let width = crate::text_width::cluster_cells(grapheme);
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
