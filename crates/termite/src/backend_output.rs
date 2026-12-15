//! Terminal adapters for Termite's logical cell frames.

use std::{
    io::{self, Write},
    ops::Range,
    sync::LazyLock,
};

use crossterm::{
    cursor::MoveTo,
    queue,
    style::{
        Attribute, Print, SetAttribute, SetBackgroundColor, SetForegroundColor, SetUnderlineColor,
    },
    terminal::{self, Clear, ClearType},
};

use crate::{
    AttributedStyle, Backend, Blink, Cell, Color, Error, Rect, RenderedFrame, Size, TextAttributes,
    Underline, terminal::terminal_color,
};

static BLANK: LazyLock<Cell> = LazyLock::new(Cell::default);

pub(crate) fn changed_cells<'a>(
    previous: Option<&'a RenderedFrame>,
    frame: &'a RenderedFrame,
    size: Size,
    paint_all: bool,
) -> impl Iterator<Item = (u16, u16, &'a Cell, TextAttributes)> {
    (0..size.rows).flat_map(move |row| {
        (0..size.columns).filter_map(move |column| {
            let next = visible_cell(Some(frame), size.columns, column, row);
            (next.0.width() > 0
                && (paint_all || next != visible_cell(previous, size.columns, column, row)))
            .then_some((column, row, next.0, next.1))
        })
    })
}

fn visible_cell(
    frame: Option<&RenderedFrame>,
    columns: u16,
    column: u16,
    row: u16,
) -> (&Cell, TextAttributes) {
    let blank = (&*BLANK, TextAttributes::default());
    let Some(frame) = frame else {
        return blank;
    };
    let Some(cell) = frame.cell(column, row) else {
        return blank;
    };
    let mut start = column;
    let mut leader = cell;
    while leader.width() == 0 {
        let Some(left) = start.checked_sub(1) else {
            return blank;
        };
        start = left;
        leader = frame.cell(start, row).expect("same frame row");
    }
    if leader.width() <= columns - start {
        (
            cell,
            frame
                .text_attributes(column, row)
                .expect("visible frame cell"),
        )
    } else {
        blank
    }
}

/// Whether the terminal may draw a cluster with another width than the frame
/// gives it: emoji sequences, regional indicators, conjoining jamo, Indic
/// clusters and East Asian ambiguous characters. ASCII never is.
pub(crate) fn uncertain_width(symbol: &str) -> bool {
    !symbol.is_ascii() && crate::text::classify(symbol) != crate::text::ClusterClass::Other
}

/// Write a cluster whose drawn width is uncertain so the rest of the row
/// stays aligned whatever the terminal does: erase its cells (ECH, which
/// does not move the cursor), write it, then move to the column after its
/// cells (CHA). `column` is the zero-based screen column of its first cell.
pub(crate) fn write_resynchronised(
    output: &mut impl Write,
    symbol: &str,
    column: u16,
    width: u16,
) -> io::Result<()> {
    write!(
        output,
        "\x1b[{width}X{symbol}\x1b[{}G",
        u32::from(column) + u32::from(width) + 1
    )
}

/// Write changed cells. With `resync`, clusters of uncertain width
/// ([`uncertain_width`]) are written with [`write_resynchronised`]; every
/// other cell is written exactly as without it.
pub(crate) fn draw_ansi<'a>(
    output: &mut impl Write,
    area: Rect,
    updates: impl Iterator<Item = (u16, u16, &'a Cell, TextAttributes)>,
    resync: bool,
) -> io::Result<()> {
    let mut commands = io::BufWriter::new(output);
    let mut position = None;
    let mut style = None;
    for (column, row, cell, attributes) in updates {
        let x = area.x as u16 + column;
        let y = area.y as u16 + row;
        if position != Some((x, y)) {
            queue!(commands, MoveTo(x, y))?;
        }
        let next_style = AttributedStyle {
            style: cell.style(),
            attributes,
        };
        if style != Some(next_style) {
            write_ansi_style(&mut commands, next_style, false)?;
            style = Some(next_style);
        }
        if resync && uncertain_width(cell.symbol()) {
            write_resynchronised(&mut commands, cell.symbol(), x, cell.width())?;
        } else {
            queue!(commands, Print(cell.symbol()))?;
        }
        position = Some((x + cell.width(), y));
    }
    if style.is_some() {
        queue!(commands, SetAttribute(Attribute::Reset))?;
        commands.flush()?;
    }
    Ok(())
}

pub(crate) fn write_hyperlink_style(
    output: &mut impl Write,
    style: AttributedStyle,
    backend: Backend,
) -> io::Result<()> {
    if backend == Backend::Termwiz {
        write_ansi_style(output, termwiz_style(style), true)
    } else {
        write_ansi_style(output, style, false)
    }
}

fn write_ansi_style(
    output: &mut impl Write,
    style: AttributedStyle,
    legacy_double_underline: bool,
) -> io::Result<()> {
    queue!(
        output,
        SetAttribute(Attribute::Reset),
        SetForegroundColor(terminal_color(style.style.foreground)),
        SetBackgroundColor(terminal_color(style.style.background))
    )?;
    if style.style.bold {
        queue!(output, SetAttribute(Attribute::Bold))?;
    }
    write_ansi_attributes(output, style.attributes, legacy_double_underline)
}

fn write_ansi_attributes(
    output: &mut impl Write,
    attributes: TextAttributes,
    legacy_double_underline: bool,
) -> io::Result<()> {
    for (enabled, attribute) in [
        (attributes.dim, Attribute::Dim),
        (attributes.italic, Attribute::Italic),
        (
            attributes.underline == Underline::Single,
            Attribute::Underlined,
        ),
        (
            attributes.underline == Underline::Double && !legacy_double_underline,
            Attribute::DoubleUnderlined,
        ),
        (attributes.blink == Blink::Slow, Attribute::SlowBlink),
        (attributes.blink == Blink::Rapid, Attribute::RapidBlink),
        (attributes.reverse, Attribute::Reverse),
        (attributes.hidden, Attribute::Hidden),
        (attributes.strike, Attribute::CrossedOut),
    ] {
        if enabled {
            queue!(output, SetAttribute(attribute))?;
        }
    }
    if attributes.underline == Underline::Double && legacy_double_underline {
        // Match the double-underline encoding used by the Termwiz renderer.
        output.write_all(b"\x1b[21m")?;
    }
    if attributes.underline_color != Color::Default {
        queue!(
            output,
            SetUnderlineColor(terminal_color(attributes.underline_color))
        )?;
    }
    if attributes.overline {
        output.write_all(b"\x1b[53m")?;
    }
    Ok(())
}

fn termwiz_style(mut style: AttributedStyle) -> AttributedStyle {
    style.attributes.dim &= !style.style.bold;
    style.attributes.overline = false;
    style.attributes.underline_color = Color::Default;
    style
}

pub(crate) struct Fullscreen {
    device: Device,
    size: Size,
    previous: Option<RenderedFrame>,
}

// One device exists per live session; boxing it would only add indirection.
#[allow(clippy::large_enum_variant)]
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
            _ => return Err(Error::unsupported("fullscreen backend")),
        };
        Ok(Self {
            device,
            size,
            previous: None,
        })
    }

    pub(crate) fn paint(&mut self, frame: &RenderedFrame, resync: bool) -> io::Result<Rect> {
        let size = self.dimensions()?;
        if size != self.size {
            self.erase()?;
            self.size = size;
        }
        let area = Rect::new(0, 0, size.columns, size.rows);
        let updates = changed_cells(self.previous.as_ref(), frame, size, false);
        match &mut self.device {
            Device::Crossterm(output) => draw_ansi(output, area, updates, resync)?,
            #[cfg(all(unix, feature = "backend-termion"))]
            Device::Termion(output) => draw_ansi(output, area, updates, resync)?,
            #[cfg(all(unix, feature = "backend-termina"))]
            Device::Termina(output) => draw_ansi(output, area, updates, resync)?,
            #[cfg(all(unix, feature = "backend-termwiz"))]
            Device::Termwiz(output) => draw_termwiz(output, updates, resync)?,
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

    /// Write an out-of-band control sequence in order with the painted frames.
    pub(crate) fn write_control(&mut self, command: &[u8]) -> io::Result<()> {
        match &mut self.device {
            Device::Crossterm(output) => output.write_all(command).and_then(|()| output.flush()),
            #[cfg(all(unix, feature = "backend-termion"))]
            Device::Termion(output) => output.write_all(command).and_then(|()| output.flush()),
            #[cfg(all(unix, feature = "backend-termina"))]
            Device::Termina(output) => output.write_all(command).and_then(|()| output.flush()),
            #[cfg(all(unix, feature = "backend-termwiz"))]
            Device::Termwiz(output) => {
                use termwiz::terminal::Terminal;
                output.flush().map_err(io::Error::other)?;
                let mut stdout = io::stdout().lock();
                stdout.write_all(command).and_then(|()| stdout.flush())
            }
        }
    }

    // Crossterm is the only device without the optional backends (always on Windows).
    #[allow(clippy::infallible_destructuring_match)]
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
    updates: impl Iterator<Item = (u16, u16, &'a Cell, TextAttributes)>,
    resync: bool,
) -> io::Result<()> {
    use termwiz::{
        cell::{Blink as TermwizBlink, CellAttributes, Intensity, Underline as TermwizUnderline},
        surface::{Change, Position},
        terminal::Terminal,
    };

    let mut changes = Vec::new();
    let mut position = None;
    let mut style = None;
    for (column, row, cell, text_attributes) in updates {
        if position != Some((column, row)) {
            changes.push(Change::CursorPosition {
                x: Position::Absolute(usize::from(column)),
                y: Position::Absolute(usize::from(row)),
            });
        }
        let next = termwiz_style(AttributedStyle {
            style: cell.style(),
            attributes: text_attributes,
        });
        if style != Some(next) {
            let text_attributes = next.attributes;
            let mut attributes = CellAttributes::default();
            attributes
                .set_foreground(termwiz_color(cell.style().foreground))
                .set_background(termwiz_color(cell.style().background))
                .set_intensity(if cell.style().bold {
                    Intensity::Bold
                } else if text_attributes.dim {
                    Intensity::Half
                } else {
                    Intensity::Normal
                })
                .set_italic(text_attributes.italic)
                .set_underline(match text_attributes.underline {
                    Underline::None => TermwizUnderline::None,
                    Underline::Single => TermwizUnderline::Single,
                    Underline::Double => TermwizUnderline::Double,
                    _ => TermwizUnderline::Single,
                })
                .set_blink(match text_attributes.blink {
                    Blink::None => TermwizBlink::None,
                    Blink::Slow => TermwizBlink::Slow,
                    Blink::Rapid => TermwizBlink::Rapid,
                    _ => TermwizBlink::Slow,
                })
                .set_reverse(text_attributes.reverse)
                .set_invisible(text_attributes.hidden)
                .set_strikethrough(text_attributes.strike);
            changes.push(Change::AllAttributes(attributes));
            style = Some(next);
        }
        if resync && uncertain_width(cell.symbol()) {
            // Blank the cells, write the cluster from its first column and
            // continue after its cells, whatever width the terminal drew.
            let spaces = " ".repeat(usize::from(cell.width()));
            match changes.last_mut() {
                Some(Change::Text(text)) => text.push_str(&spaces),
                _ => changes.push(Change::Text(spaces)),
            }
            changes.push(Change::CursorPosition {
                x: Position::Absolute(usize::from(column)),
                y: Position::Absolute(usize::from(row)),
            });
            changes.push(Change::Text(cell.symbol().to_owned()));
            changes.push(Change::CursorPosition {
                x: Position::Absolute(usize::from(column + cell.width())),
                y: Position::Absolute(usize::from(row)),
            });
        } else {
            match changes.last_mut() {
                Some(Change::Text(text)) => text.push_str(cell.symbol()),
                _ => changes.push(Change::Text(cell.symbol().to_owned())),
            }
        }
        position = Some((column + cell.width(), row));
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
        crate::Color::BrightWhite => AnsiColor::White.into(),
        crate::Color::BrightCyan => AnsiColor::Aqua.into(),
        crate::Color::Indexed(index) => ColorAttribute::PaletteIndex(index),
        crate::Color::Rgb(r, g, b) => {
            ColorAttribute::TrueColorWithDefaultFallback(SrgbaTuple::from((r, g, b)))
        }
        // The other named colors are their palette entries, as `AnsiColor` is.
        named => named
            .ansi_index()
            .map_or(ColorAttribute::Default, ColorAttribute::PaletteIndex),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AttributedStyle, CellBuffer, Node, RichText, Session, Theme};

    fn frame(text: &str) -> RenderedFrame {
        let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
        session.submit(Node::label(1, text)).unwrap();
        session.draw().unwrap()
    }

    fn ansi(frame: &RenderedFrame, resync: bool) -> Vec<u8> {
        let size = frame.size();
        let mut bytes = Vec::new();
        draw_ansi(
            &mut bytes,
            Rect::new(0, 0, size.columns, size.rows),
            changed_cells(None, frame, size, false),
            resync,
        )
        .unwrap();
        bytes
    }

    fn wide_frame(text: &str) -> RenderedFrame {
        let mut session = Session::headless(Size::new(24, 1), Theme::default()).unwrap();
        session.submit(Node::label(1, text)).unwrap();
        session.draw().unwrap()
    }

    #[test]
    fn resynchronising_leaves_ascii_and_ordinary_clusters_byte_identical() {
        for text in ["plain ASCII text", "中文 café naïve", "한국어 ﾊﾝｶｸ"] {
            let frame = wide_frame(text);
            assert_eq!(ansi(&frame, true), ansi(&frame, false), "{text}");
        }
    }

    #[test]
    fn uncertain_clusters_are_erased_written_and_followed_by_an_absolute_column() {
        let frame = wide_frame("a\u{2764}\u{fe0f}b\u{1f1ef}\u{1f1f5}c\u{b1}d");
        let plain = String::from_utf8(ansi(&frame, false)).unwrap();
        let resynced = String::from_utf8(ansi(&frame, true)).unwrap();
        assert!(!plain.contains("X\u{2764}"));
        // ❤️ covers columns 1-2, the flag 4-5 and ± column 7 (1-based CHA targets 4, 7 and 9).
        assert!(
            resynced.contains("a\x1b[2X\u{2764}\u{fe0f}\x1b[4Gb"),
            "{resynced:?}"
        );
        assert!(
            resynced.contains("b\x1b[2X\u{1f1ef}\u{1f1f5}\x1b[7Gc"),
            "{resynced:?}"
        );
        assert!(resynced.contains("c\x1b[1X\u{b1}\x1b[9Gd"), "{resynced:?}");
        // At most 12 extra bytes per uncertain cluster.
        assert!(resynced.len() - plain.len() <= 3 * 12);
        assert_eq!(
            resynced
                .replace("\x1b[2X", "")
                .replace("\x1b[1X", "")
                .replace("\x1b[4G", "")
                .replace("\x1b[7G", "")
                .replace("\x1b[9G", ""),
            plain
        );
    }

    #[test]
    fn replacing_wide_glyphs_repaints_the_released_cells() {
        let wide = frame("界a");
        let narrow = frame("ba");
        let changes = |before, after| {
            changed_cells(Some(before), after, Size::new(4, 1), false)
                .map(|(column, _, cell, _)| (column, cell.symbol().to_owned()))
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
            .map(|(column, row, cell, _)| (column, row, cell.symbol()))
            .collect();
        assert_eq!(updates, [(0, 0, "a"), (1, 0, " ")]);
    }

    #[test]
    fn attribute_only_changes_repaint_the_glyph_without_changing_legacy_cells() {
        let size = Size::new(4, 1);
        let area = Rect::new(0, 0, 4, 1);
        let mut session = Session::headless(size, Theme::default()).unwrap();
        let mut submit = |italic| {
            let mut buffer = CellBuffer::new(size).unwrap();
            buffer.paint_attributed(
                &RichText::plain("界"),
                area,
                area,
                AttributedStyle {
                    attributes: TextAttributes::NONE.with_italic(italic),
                    ..AttributedStyle::default()
                },
            );
            session.submit(Node::cell_buffer(1, buffer)).unwrap();
            session.draw().unwrap()
        };
        let plain = submit(false);
        let italic = submit(true);
        assert_eq!(italic.snapshot_bytes(), plain.snapshot_bytes());
        assert!(italic.text_attributes(1, 0).unwrap().italic);

        for (previous, next, expected_italic) in [(&plain, &italic, true), (&italic, &plain, false)]
        {
            let updates: Vec<_> = changed_cells(Some(previous), next, size, false).collect();
            assert_eq!(updates.len(), 1);
            assert_eq!(updates[0].2.symbol(), "界");
            assert_eq!(updates[0].3.italic, expected_italic);
            let mut bytes = Vec::new();
            draw_ansi(&mut bytes, area, updates.into_iter(), false).unwrap();
            let commands = String::from_utf8(bytes).unwrap();
            assert!(commands.contains("\x1b[0m"));
            assert_eq!(commands.contains("\x1b[3m"), expected_italic);
        }
    }
}
