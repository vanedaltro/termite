use std::time::{Duration, Instant};

use termite::{Cell, Color, Error, Event, Node, Session, Size, Style, Theme};
use termite::{InteractionInput, KeySymbol, Modifiers};

fn counter(count: i32) -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, format!("Count: {count}")),
            Node::row(
                3,
                vec![Node::button(4, "[-]", 1), Node::button(5, "[+]", 2)],
            ),
        ],
    )
}

fn step(session: &mut Session, input: InteractionInput) -> Event {
    session.inject_interaction(input).unwrap();
    session
        .poll_interaction(Duration::ZERO)
        .map(outcome)
        .unwrap()
}

fn verify_checkpoint(session: &mut Session, width: u16, count: i32, focus: u64) {
    assert_eq!(session.focused_key(), Some(focus));
    let frame = session.draw().unwrap();
    assert_eq!(frame.size(), Size::new(width, 3));
    let mut cells = vec![Cell::default(); usize::from(width) * 3];
    for (offset, text, focused) in [
        (0, format!("Count: {count}"), false),
        (width, "[-]".into(), focus == 4),
        (width + width / 2, "[+]".into(), focus == 5),
    ] {
        for (index, character) in text.chars().enumerate() {
            cells[usize::from(offset) + index] = Cell::new(
                character,
                Style::new()
                    .with_foreground(if focused {
                        Color::BrightCyan
                    } else {
                        Color::BrightWhite
                    })
                    .with_bold(focused),
                1,
            );
        }
    }
    assert_eq!(frame.cells(), cells);
}

#[test]
fn shared_counter_checkpoints() {
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session.submit(counter(0)).unwrap();
    verify_checkpoint(&mut session, 16, 0, 4);
    assert_eq!(
        step(&mut session, InteractionInput::key(KeySymbol::Tab)),
        Event::Updated
    );
    verify_checkpoint(&mut session, 16, 0, 5);
    assert_eq!(
        step(&mut session, InteractionInput::key(KeySymbol::Enter)),
        Event::Action(2)
    );
    session.submit(counter(1)).unwrap();
    verify_checkpoint(&mut session, 16, 1, 5);
    let resized = Size::new(12, 3);
    assert_eq!(
        step(
            &mut session,
            InteractionInput::Resize {
                columns: resized.columns,
                rows: resized.rows
            }
        ),
        Event::Resized(resized)
    );
    verify_checkpoint(&mut session, 12, 1, 5);
    assert_eq!(
        step(
            &mut session,
            InteractionInput::key_with(KeySymbol::Tab, Modifiers::SHIFT)
        ),
        Event::Updated
    );
    verify_checkpoint(&mut session, 12, 1, 4);
    assert_eq!(
        step(&mut session, InteractionInput::key(KeySymbol::Enter)),
        Event::Action(1)
    );
    session.submit(counter(0)).unwrap();
    verify_checkpoint(&mut session, 12, 0, 4);
    assert_eq!(
        step(
            &mut session,
            InteractionInput::key_with(KeySymbol::Tab, Modifiers::SHIFT)
        ),
        Event::Updated
    );
    verify_checkpoint(&mut session, 12, 0, 5);
    assert_eq!(
        step(&mut session, InteractionInput::key(KeySymbol::Escape)),
        Event::Quit
    );
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap(),
        Event::Idle
    );
    session.close().unwrap();
    session.close().unwrap();
    assert!(matches!(session.draw(), Err(Error::Closed)));
}

#[test]
fn rejected_view_preserves_frame_and_focus() {
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session.submit(counter(0)).unwrap();
    step(&mut session, InteractionInput::key(KeySymbol::Tab));
    let before = session.draw().unwrap();
    let invalid = Node::row(1, vec![Node::label(1, "duplicate")]);
    assert!(matches!(
        session.submit(invalid),
        Err(Error::InvalidView(_))
    ));
    assert_eq!(session.draw().unwrap(), before);
    assert_eq!(session.focused_key(), Some(5));
    session.submit(Node::button(4, "[-]", 1)).unwrap();
    assert_eq!(session.focused_key(), Some(4));
}

#[test]
fn wide_and_combining_graphemes_clip_cleanly() {
    let mut session = Session::headless(Size::new(3, 1), Theme::default()).unwrap();
    session.submit(Node::label(1, "e\u{301}界")).unwrap();
    let wide = session.draw().unwrap();
    assert_eq!(wide.cell(0, 0).unwrap().symbol(), "e\u{301}");
    assert_eq!(wide.cell(1, 0).unwrap().width(), 2);
    assert_eq!(wide.cell(2, 0).unwrap().width(), 0);
    step(
        &mut session,
        InteractionInput::Resize {
            columns: 2,
            rows: 1,
        },
    );
    assert_eq!(session.draw().unwrap().cell(1, 0), Some(&Cell::default()));
    step(
        &mut session,
        InteractionInput::Resize {
            columns: 3,
            rows: 1,
        },
    );
    session.submit(Node::label(1, "abc")).unwrap();
    assert_eq!(session.draw().unwrap().cell(2, 0).unwrap().symbol(), "c");
    step(
        &mut session,
        InteractionInput::Resize {
            columns: 0,
            rows: 1,
        },
    );
    assert!(session.draw().unwrap().cells().is_empty());
}

#[test]
fn idle_poll_waits_and_pending_input_is_processed() {
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    let wait = Duration::from_millis(10);
    let start = Instant::now();
    assert_eq!(
        session.poll_interaction(wait).map(outcome).unwrap(),
        Event::Idle
    );
    assert!(start.elapsed() >= wait);
    assert_eq!(
        step(
            &mut session,
            InteractionInput::key_with(KeySymbol::Character('c'), Modifiers::CONTROL)
        ),
        Event::Quit
    );
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
