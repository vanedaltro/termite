// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;

use termite::{Error, Event, Frame, Input, Node, Session, Size, Theme};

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

fn print_frame(frame: Frame) {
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
            Input::Tab,
            Input::Enter,
            Input::Resize(Size::new(12, 3)),
            Input::BackTab,
            Input::Enter,
            Input::BackTab,
            Input::Escape,
        ] {
            session.inject(input)?;
            let event = session.poll(Duration::ZERO)?;
            print_event(event);
            if !update(&mut session, &mut count, event)? {
                break;
            }
            print_frame(session.draw()?);
        }
    } else {
        loop {
            let event = session.poll(Duration::from_millis(250))?;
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
