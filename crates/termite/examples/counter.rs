use std::time::Duration;

use termite::{
    Error, Event, InteractionInput, KeySymbol, Modifiers, Node, RenderedFrame, Session, Size, Theme,
};

pub(crate) fn view(count: i64) -> Node {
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

pub(crate) fn update(session: &mut Session, count: &mut i64, event: Event) -> Result<bool, Error> {
    match event {
        Event::Action(1) => *count = count.saturating_sub(1),
        Event::Action(2) => *count = count.saturating_add(1),
        Event::Quit => return Ok(false),
        _ => return Ok(true),
    }
    session.submit(view(*count))?;
    Ok(true)
}

fn print_frame(frame: RenderedFrame) {
    for byte in frame.snapshot_bytes() {
        print!("{byte:02x}");
    }
    println!();
}

fn print_event(event: Event) {
    let (kind, action) = match event {
        Event::Idle => (0, 0),
        Event::Updated => (1, 0),
        Event::Resized(_) => (2, 0),
        Event::Action(action) => (3, action),
        Event::Quit => (4, 0),
        Event::Targeted(key) => (5, key),
        _ => (0, 0),
    };
    println!("event {kind} {action}");
}

/// Wait up to `timeout` for one input and return what it did, or
/// [`Event::Idle`] when nothing arrived.
fn poll(session: &mut Session, timeout: Duration) -> Result<Event, Error> {
    Ok(session
        .poll_interaction(timeout)?
        .map_or(Event::Idle, |routed| routed.outcome))
}

fn main() -> Result<(), Error> {
    let headless = std::env::args().any(|arg| arg == "--headless");
    let mut session = if headless {
        Session::headless(Size::new(16, 3), Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    let mut count = 0;
    session.submit(view(count))?;
    let initial = session.draw()?;
    if headless {
        print_frame(initial);
        for input in [
            InteractionInput::key(KeySymbol::Tab),
            InteractionInput::key(KeySymbol::Enter),
            InteractionInput::Resize {
                columns: 12,
                rows: 3,
            },
            InteractionInput::key_with(KeySymbol::Tab, Modifiers::SHIFT),
            InteractionInput::key(KeySymbol::Enter),
            InteractionInput::key_with(KeySymbol::Tab, Modifiers::SHIFT),
            InteractionInput::key(KeySymbol::Escape),
        ] {
            session.inject_interaction(input)?;
            let event = poll(&mut session, Duration::ZERO)?;
            print_event(event);
            if !update(&mut session, &mut count, event)? {
                break;
            }
            print_frame(session.draw()?);
        }
    } else {
        loop {
            let event = poll(&mut session, Duration::from_millis(250))?;
            if !update(&mut session, &mut count, event)? {
                break;
            }
            if event != Event::Idle {
                session.draw()?;
            }
        }
    }
    session.close()
}
