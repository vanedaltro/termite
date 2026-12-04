//! Tutorial step 3: add tasks from a text field.
//!
//! Run with `cargo run -p termite-tui --example tutorial_3`. Type a task and
//! press Enter to add it, Tab to a task and press Enter to tick it off, and
//! Escape to exit. `--svg` prints a fixed frame.

use std::time::Duration;
use termite::{
    EditEvent, EditMode, Editor, Error, Event, InputModes, InteractionInput, KeyPhase, KeySymbol,
    Modifiers, Node, Session, Size, Theme, Widget, WidgetOutcome,
};

/// Task `i` uses `TASK + i` as both its node key and its action.
const TASK: u64 = 100;
/// The first key of the input field; every added task moves it on by one.
const FIELD: u64 = 10_000;

struct Task {
    title: String,
    done: bool,
}

// ANCHOR: app
struct App {
    tasks: Vec<Task>,
    /// The input field's current key. A new key mounts a new, empty field.
    field: u64,
}
// ANCHOR_END: app

impl App {
    fn new() -> Self {
        let tasks = ["Buy milk", "Write the release notes", "Water the plants"];
        Self {
            tasks: tasks
                .into_iter()
                .map(|title| Task {
                    title: title.into(),
                    done: false,
                })
                .collect(),
            field: FIELD,
        }
    }
}

// ANCHOR: view
fn view(app: &App) -> Node {
    let done = app.tasks.iter().filter(|task| task.done).count();
    let mut children = vec![
        Node::label(2, "Termite to-do"),
        Node::label(3, format!("{done} of {} done", app.tasks.len())),
    ];
    for (index, task) in app.tasks.iter().enumerate() {
        let id = TASK + index as u64;
        let mark = if task.done { "[x]" } else { "[ ]" };
        children.push(Node::button(id, format!("{mark} {}", task.title), id));
    }
    // A one-row field. Enter reports its text as `EditEvent::Submitted`.
    let mut field = Editor::new(EditMode::Field, "");
    field.placeholder = "What needs doing?".into();
    children.push(Node::label(4, ""));
    children.push(Node::widget(app.field, Widget::editor(field, 1)));
    Node::column(1, children)
}
// ANCHOR_END: view

// ANCHOR: step
/// Handle one input. Returns false once the user asks to exit.
fn step(session: &mut Session, app: &mut App, timeout: Duration) -> Result<bool, Error> {
    let (mut changed, mut added) = (false, false);
    // `poll_interaction` routes keys to the focused field as well as to buttons.
    match session
        .poll_interaction(timeout)?
        .map(|routed| routed.outcome)
    {
        Some(Event::Quit) => return Ok(false),
        Some(Event::Action(action)) if action >= TASK => {
            if let Some(task) = app.tasks.get_mut((action - TASK) as usize) {
                task.done = !task.done;
                changed = true;
            }
        }
        _ => {}
    }
    // Widgets report edits, submissions and choices separately.
    while let Some(event) = session.poll_widget()? {
        if let WidgetOutcome::Edit {
            event: EditEvent::Submitted(title),
        } = event.outcome
            && !title.trim().is_empty()
        {
            app.tasks.push(Task {
                title: title.trim().into(),
                done: false,
            });
            // A mounted field keeps its text across submissions. Changing its
            // key replaces it with a new, empty one.
            app.field += 1;
            (changed, added) = (true, true);
        }
    }
    if changed {
        session.submit(view(app))?;
        if added {
            session.focus(app.field)?;
        }
    }
    Ok(true)
}
// ANCHOR_END: step

fn press(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(48, 8), Theme::default())?
    } else {
        // Paste support lets the field accept pasted text.
        Session::live_with_input(
            Theme::default(),
            InputModes {
                paste: true,
                ..InputModes::default()
            },
        )?
    };
    let mut app = App::new();
    session.submit(view(&app))?;
    session.focus(app.field)?;
    if svg {
        // ANCHOR: replay
        // Paste a title, press Enter, then start typing the next one.
        for input in [
            InteractionInput::Paste {
                text: "Book the dentist".into(),
            },
            press(KeySymbol::Enter),
            InteractionInput::Paste {
                text: "Call Sam".into(),
            },
        ] {
            session.inject_interaction(input)?;
            step(&mut session, &mut app, Duration::ZERO)?;
        }
        // ANCHOR_END: replay
        println!("{}", session.draw()?.snapshot_svg());
        return session.close();
    }
    loop {
        session.draw()?;
        if !step(&mut session, &mut app, Duration::from_millis(50))? {
            break;
        }
    }
    session.close()
}
