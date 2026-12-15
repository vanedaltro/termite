//! Tutorial step 2: keep state and handle button presses.
//!
//! Run with `cargo run -p termite-tui --example tutorial_2`. Tab moves between
//! tasks, Enter ticks one off, and Escape exits. `--svg` prints a fixed frame.

use std::time::Duration;
use termite::{Error, Event, InteractionInput, KeySymbol, Node, Session, Size, Theme};

// ANCHOR: state
/// Task `i` uses `TASK + i` as both its node key and its action.
const TASK: u64 = 100;

struct Task {
    title: String,
    done: bool,
}

fn tasks() -> Vec<Task> {
    ["Buy milk", "Write the release notes", "Water the plants"]
        .into_iter()
        .map(|title| Task {
            title: title.into(),
            done: false,
        })
        .collect()
}
// ANCHOR_END: state

// ANCHOR: view
fn view(tasks: &[Task]) -> Node {
    let done = tasks.iter().filter(|task| task.done).count();
    let mut children = vec![
        Node::label(2, "Termite to-do"),
        Node::label(3, format!("{done} of {} done", tasks.len())),
    ];
    for (index, task) in tasks.iter().enumerate() {
        let id = TASK + index as u64;
        let mark = if task.done { "[x]" } else { "[ ]" };
        // A button reports its action when it is pressed.
        children.push(Node::button(id, format!("{mark} {}", task.title), id));
    }
    Node::column(1, children)
}
// ANCHOR_END: view

// ANCHOR: update
/// Apply one event. Returns false once the user asks to exit.
fn update(session: &mut Session, tasks: &mut [Task], event: Event) -> Result<bool, Error> {
    match event {
        Event::Quit => return Ok(false),
        Event::Action(action) if action >= TASK => {
            if let Some(task) = tasks.get_mut((action - TASK) as usize) {
                task.done = !task.done;
            }
            // Submit the whole view again. Nodes that keep their key keep their focus.
            session.submit(view(tasks))?;
        }
        _ => {}
    }
    Ok(true)
}
// ANCHOR_END: update

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(48, 6), Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    let mut tasks = tasks();
    session.submit(view(&tasks))?;
    if svg {
        // ANCHOR: replay
        // The first button starts with focus. Enter, Tab, Tab, Enter ticks off
        // the first and third tasks.
        let keys = [
            KeySymbol::Enter,
            KeySymbol::Tab,
            KeySymbol::Tab,
            KeySymbol::Enter,
        ];
        for key in keys {
            session.inject_interaction(InteractionInput::key(key))?;
            // Each routed input reports what it did as its `outcome`.
            if let Some(routed) = session.poll_interaction(Duration::ZERO)? {
                update(&mut session, &mut tasks, routed.outcome)?;
            }
        }
        // ANCHOR_END: replay
        println!("{}", session.draw()?.snapshot_svg());
        return session.close();
    }
    // ANCHOR: loop
    loop {
        session.draw()?;
        if let Some(routed) = session.poll_interaction(Duration::from_millis(250))?
            && !update(&mut session, &mut tasks, routed.outcome)?
        {
            break;
        }
    }
    // ANCHOR_END: loop
    session.close()
}
