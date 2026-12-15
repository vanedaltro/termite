//! Ratatui widgets drawn through Termite match Ratatui's own test backend.

use ratatui_core::{
    backend::TestBackend,
    buffer::Buffer as RatatuiBuffer,
    layout::{Constraint, Layout, Rect as RatatuiRect},
    style::{Color as RatatuiColor, Modifier, Style},
    terminal::{Frame as RatatuiFrame, Terminal},
    text::Line,
};
use ratatui_widgets::{
    block::Block,
    borders::BorderType,
    gauge::Gauge,
    list::{List, ListState},
    paragraph::Paragraph,
    sparkline::Sparkline,
};
use termite::{
    Color, Rect, Size, Theme,
    immediate::{Constraint as TermiteConstraint, ImmediateTerminal, Layout as TermiteLayout},
};
use termite_ratatui_compat::{RatatuiWidget, StatefulRatatuiWidget, TermiteBackend, color};

fn ui(frame: &mut RatatuiFrame<'_>, state: &mut ListState) {
    let [top, middle, bottom] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Fill(1),
    ])
    .areas(frame.area());
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title("Ratatui 界")
        .border_style(Style::new().fg(RatatuiColor::Cyan));
    frame.render_widget(
        Paragraph::new(Line::from("through Termite")).block(block),
        top,
    );
    frame.render_widget(
        Gauge::default()
            .ratio(0.42)
            .gauge_style(Style::new().fg(RatatuiColor::Rgb(103, 232, 192)))
            .label("42%"),
        middle,
    );
    let [list, spark] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Fill(1)]).areas(bottom);
    frame.render_stateful_widget(
        List::new(["alpha", "beta", "gamma"])
            .highlight_symbol("> ")
            .highlight_style(Style::new().add_modifier(Modifier::BOLD | Modifier::REVERSED)),
        list,
        state,
    );
    frame.render_widget(Sparkline::default().data([1, 4, 2, 8, 5, 7]), spark);
}

/// Compare every cell of a Ratatui buffer with a Termite frame.
fn assert_matches(expected: &RatatuiBuffer, frame: &termite::RenderedFrame) {
    let area = expected.area;
    for y in 0..area.height {
        let mut x = 0;
        while x < area.width {
            let cell = &expected[(x, y)];
            let actual = frame.cell(x, y).unwrap();
            assert_eq!(actual.symbol(), cell.symbol(), "symbol at ({x}, {y})");
            assert_eq!(
                actual.style().foreground,
                color(cell.fg),
                "fg at ({x}, {y})"
            );
            assert_eq!(
                actual.style().background,
                color(cell.bg),
                "bg at ({x}, {y})"
            );
            assert_eq!(
                actual.style().bold,
                cell.modifier.contains(Modifier::BOLD),
                "bold at ({x}, {y})"
            );
            let attributes = frame.text_attributes(x, y).unwrap();
            assert_eq!(
                attributes.reverse,
                cell.modifier.contains(Modifier::REVERSED)
            );
            x += actual.width().max(1);
        }
    }
}

#[test]
fn a_ratatui_terminal_draws_through_the_termite_backend() {
    let mut reference = Terminal::new(TestBackend::new(30, 10)).unwrap();
    let mut state = ListState::default().with_selected(Some(1));
    reference.draw(|frame| ui(frame, &mut state)).unwrap();

    let immediate = ImmediateTerminal::headless(Size::new(30, 10), Theme::default()).unwrap();
    let mut terminal = Terminal::new(TermiteBackend::new(immediate).unwrap()).unwrap();
    let mut state = ListState::default().with_selected(Some(1));
    terminal.draw(|frame| ui(frame, &mut state)).unwrap();
    let frame = terminal
        .backend_mut()
        .terminal_mut()
        .current_frame()
        .unwrap();
    assert_matches(reference.backend().buffer(), &frame);
    let text = frame.snapshot_text();
    assert!(text.contains("╭Ratatui 界"), "{text}");
    // Independent of the conversion under test: Cyan is palette entry 6 and
    // the selected row (`> beta`, row 7) is bold and reversed.
    assert_eq!(
        frame.cell(0, 0).unwrap().style().foreground,
        Color::Indexed(6)
    );
    assert!(frame.text_attributes(2, 7).unwrap().reverse, "{text}");
    assert!(frame.cell(2, 7).unwrap().style().bold, "{text}");
    assert!(text.contains("> beta"), "{text}");

    // A second draw sends only Ratatui's diff; the backend keeps the rest.
    state.select(Some(2));
    reference.draw(|frame| ui(frame, &mut state)).unwrap();
    terminal.draw(|frame| ui(frame, &mut state)).unwrap();
    let frame = terminal
        .backend_mut()
        .terminal_mut()
        .current_frame()
        .unwrap();
    assert_matches(reference.backend().buffer(), &frame);
    assert!(frame.snapshot_text().contains("> gamma"));
}

#[test]
fn ratatui_widgets_render_into_a_termite_frame() {
    let mut terminal = ImmediateTerminal::headless(Size::new(24, 6), Theme::default()).unwrap();
    let mut state = ListState::default().with_selected(Some(0));
    let frame = terminal
        .draw(|frame| {
            let [top, bottom] =
                TermiteLayout::vertical([TermiteConstraint::Length(3), TermiteConstraint::Fill(1)])
                    .areas(frame.area());
            frame.render_widget("Termite text", Rect::new(1, 1, 20, 1));
            // A bordered Ratatui block drawn over part of the Termite text.
            let block = Block::bordered().title("R");
            frame.render_widget(RatatuiWidget(block), Rect::new(14, 0, 10, 3));
            frame.render_stateful_widget(
                StatefulRatatuiWidget(
                    List::new(["one", "two"])
                        .highlight_symbol("* ")
                        .highlight_style(Style::new().fg(RatatuiColor::Yellow)),
                ),
                bottom,
                &mut state,
            );
            let _ = top;
        })
        .unwrap();
    let text = frame.snapshot_text();
    assert!(
        text.contains("|              ┌R───────┐|\n| Termite text │        │|"),
        "{text}"
    );
    assert!(text.contains("|* one                   |"), "{text}");
    assert_eq!(
        frame.cell(2, 3).unwrap().style().foreground,
        Color::Indexed(3)
    );
    // A widget area partly outside the frame is clipped, not a panic.
    let mut terminal = ImmediateTerminal::headless(Size::new(4, 1), Theme::default()).unwrap();
    terminal
        .draw(|frame| {
            frame.render_widget(
                RatatuiWidget(Line::from("clipped")),
                Rect::new(-2, 0, 10, 1),
            );
        })
        .unwrap();
    let rect = RatatuiRect::new(0, 0, 1, 1);
    assert_eq!(termite_ratatui_compat::rect(rect), Rect::new(0, 0, 1, 1));
}
