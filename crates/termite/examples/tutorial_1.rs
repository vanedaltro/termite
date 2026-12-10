//! Tutorial step 1: show a view.
//!
//! Run with `cargo run -p termite-tui --example tutorial_1`. Escape exits.
//! `--svg` prints the first frame instead of opening the terminal.

// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;
use termite::{Error, Event, Node, Session, Size, Theme};

// ANCHOR: view
/// Build the whole screen from the task titles. Every node has a key that is
/// unique in the tree; Termite uses keys to match nodes between submissions.
fn view(tasks: &[&str]) -> Node {
    let mut children = vec![Node::label(2, "Termite to-do")];
    for (index, title) in tasks.iter().enumerate() {
        children.push(Node::label(100 + index as u64, format!("[ ] {title}")));
    }
    Node::column(1, children)
}
// ANCHOR_END: view

// ANCHOR: main
fn main() -> Result<(), Error> {
    let tasks = ["Buy milk", "Write the release notes", "Water the plants"];
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        // A fixed-size, off-screen session: nothing touches the terminal.
        Session::headless(Size::new(48, 5), Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    session.submit(view(&tasks))?;
    loop {
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        // Escape and Ctrl+C arrive as `Event::Quit`.
        if session.poll(Duration::from_millis(250))? == Event::Quit {
            break;
        }
    }
    // Leave the terminal as it was.
    session.close()
}
// ANCHOR_END: main
