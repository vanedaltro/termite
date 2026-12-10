//! Drive the wizard headless with scripted input and compare the screen
//! with the snapshots in `tests/snapshots`.
//!
//! A missing snapshot is written on the first local run; review and commit
//! it. `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` accepts changed ones. With
//! `CI` set, a missing or different snapshot fails.

use std::time::Duration;

use form_wizard::{App, Flow, Focus};
use termite::immediate::ImmediateTerminal;
use termite::{
    InteractionInput, KeyPhase, KeySymbol, Modifiers, PointerButton, PointerKind, Size, Theme,
    assert_snapshot,
};

fn start() -> (ImmediateTerminal, App) {
    let mut terminal = ImmediateTerminal::headless(Size::new(64, 16), Theme::default()).unwrap();
    let mut app = App::new();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    (terminal, app)
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

/// Queue inputs as the terminal would report them, run every queued event
/// through the app as the event loop does, then draw. Returns the last flow.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn send(
    terminal: &mut ImmediateTerminal,
    app: &mut App,
    inputs: impl IntoIterator<Item = InteractionInput>,
) -> Flow {
    for input in inputs {
        terminal.inject(input).unwrap();
    }
    let mut flow = Flow::Continue;
    while let Some(event) = terminal.next_event(Duration::ZERO).unwrap() {
        flow = app.update(Some(event));
    }
    terminal.draw(|frame| app.draw(frame)).unwrap();
    flow
}

fn keys(symbols: impl IntoIterator<Item = KeySymbol>) -> Vec<InteractionInput> {
    symbols.into_iter().map(key).collect()
}

fn typed(text: &str) -> Vec<InteractionInput> {
    keys(text.chars().map(KeySymbol::Character))
}

fn fill_account(terminal: &mut ImmediateTerminal, app: &mut App) {
    send(terminal, app, typed("Ada Lovelace"));
    send(terminal, app, keys([KeySymbol::Tab]));
    send(terminal, app, typed("ada@example.com"));
    send(terminal, app, keys([KeySymbol::Enter]));
}

#[test]
fn the_first_step_starts_focused_on_the_name() {
    let (mut terminal, mut app) = start();
    send(&mut terminal, &mut app, typed("Ada"));
    assert_eq!(app.focus, Focus::Field(0));
    assert_snapshot!(terminal, "form_wizard_account");
}

#[test]
fn next_validates_and_focuses_the_first_error() {
    let (mut terminal, mut app) = start();
    send(&mut terminal, &mut app, keys([KeySymbol::Tab]));
    send(&mut terminal, &mut app, typed("ada@example"));
    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    assert_eq!(app.step, 0, "an invalid step does not advance");
    assert_eq!(app.focus, Focus::Field(0));
    assert_snapshot!(terminal, "form_wizard_errors");
    // Typing in a field clears its error.
    send(&mut terminal, &mut app, typed("A"));
    assert_eq!(app.steps[0].fields[0].error, None);
    assert!(app.steps[0].fields[1].error.is_some());
}

#[test]
fn rules_can_depend_on_other_fields() {
    let (mut terminal, mut app) = start();
    fill_account(&mut terminal, &mut app);
    assert_eq!(app.step, 1);
    // Free plan, five seats: rejected.
    send(&mut terminal, &mut app, keys([KeySymbol::Tab]));
    send(&mut terminal, &mut app, typed("5"));
    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    assert_eq!(app.step, 1);
    assert_eq!(app.focus, Focus::Field(1));
    assert_snapshot!(terminal, "form_wizard_plan_error");
    // Switch to Team with Shift+Tab and Right, then continue.
    // Modifiers is non-exhaustive from termite-tui 0.6, so set the field
    // instead of writing a struct literal.
    let mut modifiers = Modifiers::default();
    modifiers.shift = true;
    let shift_tab = InteractionInput::Key {
        key: KeySymbol::Tab,
        phase: KeyPhase::Press,
        modifiers,
    };
    send(
        &mut terminal,
        &mut app,
        [shift_tab, key(KeySymbol::Right), key(KeySymbol::Enter)],
    );
    assert_eq!(app.value("plan"), "Team");
    assert_eq!(app.step, 2);
    // A paid plan needs a company name.
    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    assert_eq!(app.step, 2);
    assert!(app.steps[2].fields[0].error.is_some());
}

#[test]
fn back_keeps_what_was_typed_and_the_summary_submits() {
    let (mut terminal, mut app) = start();
    fill_account(&mut terminal, &mut app);
    send(&mut terminal, &mut app, keys([KeySymbol::Tab]));
    send(&mut terminal, &mut app, typed("1"));
    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    assert_eq!(app.step, 2);
    send(&mut terminal, &mut app, keys([KeySymbol::Escape]));
    assert_eq!(app.step, 1);
    assert_eq!(app.value("seats"), "1", "going back keeps values");
    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    // Details: the Free plan needs no company; tick the newsletter box.
    send(
        &mut terminal,
        &mut app,
        keys([KeySymbol::Tab, KeySymbol::Character(' ')]),
    );
    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    assert_eq!(app.step, 3);
    assert_eq!(app.focus, Focus::Next);
    assert_snapshot!(terminal, "form_wizard_summary");

    send(&mut terminal, &mut app, keys([KeySymbol::Enter]));
    assert!(app.submitted);
    assert_snapshot!(terminal, "form_wizard_done");
    let flow = send(&mut terminal, &mut app, keys([KeySymbol::Character('x')]));
    assert_eq!(flow, Flow::Quit);
}

#[test]
fn the_buttons_take_clicks() {
    let (mut terminal, mut app) = start();
    fill_account(&mut terminal, &mut app);
    // Find the Back button on screen: snapshot rows are wrapped in `|`.
    let text = terminal.current_frame().unwrap().snapshot_text();
    let rows: Vec<&str> = text.lines().skip(2).collect();
    let row = rows
        .iter()
        .position(|line| line.contains("[ Back ]"))
        .expect("a Back button");
    let byte = rows[row].find("[ Back ]").unwrap();
    let column = (rows[row][..byte].chars().count() - 1) as u16;
    let click = InteractionInput::Pointer {
        column: column + 1,
        row: row as u16,
        pointer: PointerKind::Down(PointerButton::Left),
        modifiers: Modifiers::default(),
    };
    send(&mut terminal, &mut app, [click]);
    assert_eq!(app.step, 0);
}

#[test]
fn control_c_quits_from_any_step() {
    let (mut terminal, mut app) = start();
    // Modifiers is non-exhaustive from termite-tui 0.6, so set the field
    // instead of writing a struct literal.
    let mut modifiers = Modifiers::default();
    modifiers.control = true;
    let control_c = InteractionInput::Key {
        key: KeySymbol::Character('c'),
        phase: KeyPhase::Press,
        modifiers,
    };
    assert_eq!(send(&mut terminal, &mut app, [control_c]), Flow::Quit);
}
