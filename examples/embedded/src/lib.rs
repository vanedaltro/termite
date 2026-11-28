//! Example renderer for a board application that provides an allocator.
#![no_std]

use termite_render::{CellBuffer, Color, Progress, Rect, Size, Style, sparkline};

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
