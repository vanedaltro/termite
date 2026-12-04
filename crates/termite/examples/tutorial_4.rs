//! Tutorial step 4: style the to-do list with a stylesheet.
//!
//! Run with `cargo run -p termite-tui --example tutorial_4`. Type a task and
//! press Enter to add it, Tab to a task and press Enter to tick it off, and
//! Escape to exit. `--svg` prints a fixed frame.

use std::time::Duration;
#[cfg(test)]
use termite::Frame;
use termite::{
    EditEvent, EditMode, Editor, Error, Event, InputModes, InteractionInput, KeyPhase, KeySymbol,
    Modifiers, Node, RichText, Session, Size, Theme, Widget, WidgetOutcome,
};

// ANCHOR: css
pub(crate) const CSS: &str = "
    #app { background: #0a1020; padding: 1 2; }
    #title { height: 1; color: #67e8c0; bold: true; }
    #status { height: 1; color: #8298b8; margin-bottom: 1; }
    #tasks {
        height: 1fr; padding: 0 1;
        border: round #3d5680; border-title-color: #8298b8;
    }
    #tasks:focus-within { border: round #b7a4ff; border-title-color: #e6eefb; }
    .task { height: 1; background: #0a1020; color: #e6eefb; }
    .task:focus { background: #24406a; color: #67e8c0; }
    .done { color: #5d7090; }
    #form { height: 3; margin-top: 1; }
    #new {
        width: 1fr; height: 3; padding: 0 1; background: #0a1020; color: #e6eefb;
        border: round #3d5680; placeholder-color: #5d7090;
    }
    #new:focus { border: round #ffc978; }
    #clear {
        width: 16; height: 3; margin-left: 2; content-align: center middle;
        background: #0a1020; color: #b7a4ff; border: round #5b4f99;
    }
    #clear:focus { color: #ffc978; border: round #ffc978; }
";
// ANCHOR_END: css

const ROOT: u64 = 1;
const TITLE: u64 = 2;
const STATUS: u64 = 3;
const TASKS: u64 = 4;
const FORM: u64 = 5;
const CLEAR: u64 = 6;
/// Task `i` uses `TASK + i` as both its node key and its action.
const TASK: u64 = 100;
/// The first key of the input field; every added task moves it on by one.
const FIELD: u64 = 10_000;

struct Task {
    title: String,
    done: bool,
}

pub(crate) struct App {
    tasks: Vec<Task>,
    /// The input field's current key. A new key mounts a new, empty field.
    pub(crate) field: u64,
}

impl App {
    pub(crate) fn new() -> Self {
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
pub(crate) fn view(app: &App) -> Node {
    let done = app.tasks.iter().filter(|task| task.done).count();
    let tasks = app.tasks.iter().enumerate().map(|(index, task)| {
        let id = TASK + index as u64;
        let mark = if task.done { "[x]" } else { "[ ]" };
        let button = Node::button(id, format!("{mark} {}", task.title), id).class("task");
        if task.done {
            button.class("done")
        } else {
            button
        }
    });
    let mut field = Editor::new(EditMode::Field, "");
    field.placeholder = "What needs doing?".into();
    Node::column(
        ROOT,
        vec![
            Node::label(TITLE, "Termite to-do").identified("title"),
            Node::label(STATUS, format!("{done} of {} done", app.tasks.len())).identified("status"),
            Node::column(TASKS, tasks.collect())
                .identified("tasks")
                .with_border_title(RichText::plain(" Tasks ")),
            Node::row(
                FORM,
                vec![
                    Node::widget(app.field, Widget::editor(field, 1)).identified("new"),
                    Node::button(CLEAR, "Clear done", CLEAR).identified("clear"),
                ],
            )
            .identified("form"),
        ],
    )
    .identified("app")
}
// ANCHOR_END: view

/// Handle one input. Returns false once the user asks to exit.
fn step(session: &mut Session, app: &mut App, timeout: Duration) -> Result<bool, Error> {
    let outcome = session
        .poll_interaction(timeout)?
        .map(|routed| routed.outcome);
    update(session, app, outcome)
}

/// Apply one routed outcome and any submitted text. Returns false on exit.
pub(crate) fn update(
    session: &mut Session,
    app: &mut App,
    outcome: Option<Event>,
) -> Result<bool, Error> {
    let (mut changed, mut added) = (false, false);
    match outcome {
        Some(Event::Quit) => return Ok(false),
        Some(Event::Action(CLEAR)) => {
            app.tasks.retain(|task| !task.done);
            changed = true;
        }
        Some(Event::Action(action)) if action >= TASK => {
            if let Some(task) = app.tasks.get_mut((action - TASK) as usize) {
                task.done = !task.done;
                changed = true;
            }
        }
        _ => {}
    }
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
            app.field += 1;
            (changed, added) = (true, true);
        }
    }
    if changed {
        session.submit(view(app))?;
        // Keep typing into the new field, or land there when the focused task was cleared.
        if added || session.focused_key().is_none() {
            session.focus(app.field)?;
        }
    }
    Ok(true)
}

fn press(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn type_text(text: &str) -> InteractionInput {
    InteractionInput::Paste { text: text.into() }
}

/// Feed inputs to the app as if they were typed.
fn replay(
    session: &mut Session,
    app: &mut App,
    inputs: Vec<InteractionInput>,
) -> Result<(), Error> {
    for input in inputs {
        session.inject_interaction(input)?;
        step(session, app, Duration::ZERO)?;
    }
    Ok(())
}

/// The scripted session behind `--svg` and the tests.
fn script() -> Vec<InteractionInput> {
    vec![
        type_text("Book the dentist"),
        press(KeySymbol::Enter),
        press(KeySymbol::Tab),
        press(KeySymbol::Tab),
        press(KeySymbol::Enter),
        press(KeySymbol::Tab),
        press(KeySymbol::Tab),
        press(KeySymbol::Enter),
        press(KeySymbol::Tab),
        press(KeySymbol::Tab),
    ]
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(64, 18), Theme::default())?
    } else {
        Session::live_with_input(
            Theme::default(),
            InputModes {
                mouse: true,
                paste: true,
                ..InputModes::default()
            },
        )?
    };
    session.set_stylesheet(CSS)?;
    let mut app = App::new();
    session.submit(view(&app))?;
    session.focus(app.field)?;
    if svg {
        replay(&mut session, &mut app, script())?;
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

// ANCHOR: tests
#[cfg(test)]
mod tests {
    use super::*;

    /// The frame's characters, one line per terminal row.
    fn screen(frame: &Frame) -> String {
        let columns = usize::from(frame.size().columns);
        let rows = frame.cells().chunks(columns);
        rows.map(|row| {
            row.iter()
                .map(|cell| cell.symbol.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
    }

    fn start() -> Result<(Session, App), Error> {
        let mut session = Session::headless(Size::new(64, 18), Theme::default())?;
        session.set_stylesheet(CSS)?;
        let app = App::new();
        session.submit(view(&app))?;
        session.focus(app.field)?;
        Ok((session, app))
    }

    #[test]
    fn typing_a_task_and_pressing_enter_adds_it() -> Result<(), Error> {
        let (mut session, mut app) = start()?;
        replay(
            &mut session,
            &mut app,
            vec![type_text("Book the dentist"), press(KeySymbol::Enter)],
        )?;
        let text = screen(&session.draw()?);
        assert!(text.contains("[ ] Book the dentist"), "{text}");
        assert!(text.contains("0 of 4 done"), "{text}");
        session.close()
    }

    #[test]
    fn the_scripted_session_ticks_off_two_tasks() -> Result<(), Error> {
        let (mut session, mut app) = start()?;
        replay(&mut session, &mut app, script())?;
        let text = screen(&session.draw()?);
        assert!(text.contains("2 of 4 done"), "{text}");
        assert_eq!(session.focused_key(), Some(app.field));
        session.close()
    }
}
// ANCHOR_END: tests
