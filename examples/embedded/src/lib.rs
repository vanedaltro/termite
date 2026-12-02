//! Example renderer for a board application that provides an allocator.
#![no_std]

extern crate alloc;

use termite_render::{
    CellBuffer, ClockFormat, Color, Progress, Rect, RichText, Size, Style, TextAlign, TextSpan,
    WallTime, sparkline,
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
