//! Example renderer for a board application that provides an allocator.
#![no_std]

extern crate alloc;

use termite_render::{
    BigText, BigTextFont, CellBuffer, ClockFormat, Color, Progress, Rect, RichText, Size, Style,
    TextAlign, TextAttributeOverrides, TextSpan, TextStyle, WallTime,
    bidi::{Bidi, TextDirection},
    sparkline,
};

pub fn render_status(completed: u64, samples: &[i64]) -> Option<CellBuffer> {
    let mut frame = CellBuffer::new(Size::new(24, 2))?;
    let screen = Rect::new(0, 0, 24, 2);
    let text = Style {
        foreground: Color::White,
        ..Style::default()
    };
    let progress = Progress {
        label: "Sensors".into(),
        total: Some(10),
        position: completed,
        columns: 8,
        ..Progress::default()
    };
    frame.paint(&progress.display(), Rect::new(0, 0, 24, 1), screen, text);
    frame.paint(
        &sparkline(samples, 24, None),
        Rect::new(0, 1, 24, 1),
        screen,
        text,
    );
    Some(frame)
}

/// Render a clock from a wall time the board supplies, such as an RTC reading.
pub fn render_clock(unix_seconds: i64, offset_seconds: i32) -> Option<CellBuffer> {
    let time = WallTime::new(unix_seconds, offset_seconds).ok()?;
    let format = ClockFormat::parse("%H:%M:%S").ok()?;
    let mut frame = CellBuffer::new(Size::new(10, 1))?;
    let screen = Rect::new(0, 0, 10, 1);
    let mut text = RichText::new(alloc::vec![TextSpan::plain(format.format(&time))]);
    text.align = TextAlign::Center;
    frame.paint(&text, screen, screen, Style::default());
    Some(frame)
}

/// Render a status line that may hold right-to-left text, such as a Hebrew
/// or Arabic sensor name: each line in visual order, aligned to the right
/// edge when its first strong character is right to left.
pub fn render_bidi_label(label: &str, columns: u16) -> Option<CellBuffer> {
    let mut frame = CellBuffer::new(Size::new(columns, 1))?;
    let screen = Rect::new(0, 0, columns, 1);
    let bidi = Bidi::new(true, TextDirection::Auto);
    frame.paint_with_bidi(
        &RichText::plain(label),
        screen,
        screen,
        Style::default(),
        bidi,
    );
    Some(frame)
}

/// Render a big-digit clock in the half-block font, four rows tall. A
/// display narrower than the large form shows the same time as plain text.
pub fn render_big_clock(
    unix_seconds: i64,
    offset_seconds: i32,
    columns: u16,
) -> Option<CellBuffer> {
    let time = WallTime::new(unix_seconds, offset_seconds).ok()?;
    let format = ClockFormat::parse("%H:%M").ok()?;
    let clock = BigText::new(format.format(&time))
        .with_font(BigTextFont::Half)
        .with_align(TextAlign::Center);
    let size = Size::new(columns, clock.rows());
    let mut frame = CellBuffer::new(size)?;
    let screen = Rect::new(0, 0, size.columns, size.rows);
    let ink = TextStyle {
        foreground: Some(Color::Rgb(103, 232, 192)),
        ..TextStyle::default()
    };
    let text = clock.display(
        size.columns,
        size.rows,
        ink,
        TextAttributeOverrides::default(),
    );
    frame.paint_attributed_text(&text, screen, screen, Style::default().into());
    Some(frame)
}
