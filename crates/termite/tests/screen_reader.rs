//! The terminal screen-reader mode: options, the linear transcript, forced
//! reduced motion, the review bindings and announcement sinks. The live
//! terminal output is checked in a pseudo-terminal by
//! `tests/verify_screen_reader.py`.

use std::{cell::RefCell, rc::Rc, time::Duration};

use serde_json::{Value, json};
use termite::accessibility::{
    AccessibilityOptions, AnnouncementSink, REVIEW_FOCUS_ACTION, REVIEW_FOCUS_BINDING,
    REVIEW_SCREEN_ACTION, Review, TranscriptKind, TranscriptLine,
};
use termite::{
    BindingScope, InteractionInput, KeyBinding, KeyPhase, KeySymbol, Keymap, Modifiers,
    Notification, NotificationSeverity, RichText, ScreenKind, Session, SessionOptions, Shortcut,
    Size, Theme, Viewport,
};

fn execute(session: &mut Session, request: Value) -> Value {
    termite::document::execute(session, &request.to_string())
        .unwrap_or_else(|error| panic!("{request}: {error}"))
}

/// A headless session opened with the screen-reader mode.
fn reader(columns: u16, rows: u16) -> Session {
    termite::document::open(
        &json!({"version": 1, "options": {
            "backend": "memory",
            "viewport": {"kind": "headless", "columns": columns, "rows": rows},
            "accessibility": {"screen_reader": true}}})
        .to_string(),
    )
    .unwrap()
}

fn settings() -> Value {
    json!({"kind": "column", "key": 1, "children": [
        {"kind": "choice", "key": 3, "control": "select", "prompt": "Theme",
         "items": [{"key": 1, "label": "dark"}, {"key": 2, "label": "light"}], "selected": [1]},
        {"kind": "button", "key": 4, "text": "Save", "action": 1}]})
}

fn submit(session: &mut Session, root: Value) {
    execute(session, json!({"op": "submit", "root": root}));
}

/// The transcript lines since the previous call.
fn lines(session: &mut Session) -> Vec<String> {
    execute(session, json!({"op": "screen_reader_transcript"}))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["text"].as_str().unwrap().to_owned())
        .collect()
}

fn key(session: &mut Session, key: KeySymbol, modifiers: Modifiers) {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        })
        .unwrap();
    while session.poll_interaction(Duration::ZERO).unwrap().is_some() {}
}

fn press(session: &mut Session, symbol: KeySymbol) {
    key(session, symbol, Modifiers::default());
}

fn control_alt() -> Modifiers {
    Modifiers {
        control: true,
        alt: true,
        ..Modifiers::default()
    }
}

#[test]
fn the_open_option_turns_the_mode_on_and_forces_reduced_motion() {
    let mut session = reader(40, 6);
    assert_eq!(
        execute(&mut session, json!({"op": "screen_reader"})),
        json!({"enabled": true})
    );
    assert_eq!(
        execute(&mut session, json!({"op": "reduced_motion"})),
        json!({"enabled": true})
    );
    // The application cannot turn reduced motion off while the mode is on;
    // its request applies when the mode ends.
    execute(
        &mut session,
        json!({"op": "reduced_motion", "enabled": false}),
    );
    assert!(session.reduced_motion().unwrap());
    execute(
        &mut session,
        json!({"op": "screen_reader", "enabled": false}),
    );
    assert!(!session.reduced_motion().unwrap());
    assert!(
        termite::document::execute(&mut session, r#"{"op":"screen_reader_transcript"}"#).is_err()
    );

    // A session without the option keeps everything off.
    let mut plain = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    assert!(!plain.screen_reader().unwrap());
    assert!(!plain.reduced_motion().unwrap());
    plain.set_reduced_motion(true).unwrap();
    plain.set_screen_reader(true).unwrap();
    plain.set_screen_reader(false).unwrap();
    // The request made before the mode is restored.
    assert!(plain.reduced_motion().unwrap());

    // Unknown accessibility options are rejected.
    assert!(
        termite::document::open(
            r#"{"version":1,"options":{"backend":"memory","viewport":{"kind":"headless","columns":4,"rows":2},"accessibility":{"reader":true}}}"#
        )
        .is_err()
    );
}

#[test]
fn rust_options_open_the_mode_and_reduced_motion() {
    let session = Session::open(
        SessionOptions {
            backend: termite::Backend::Memory,
            viewport: Viewport::Headless {
                columns: 20,
                rows: 4,
            },
            accessibility: AccessibilityOptions::new().with_reduced_motion(true),
            ..SessionOptions::default()
        },
        Theme::default(),
    )
    .unwrap();
    assert!(session.reduced_motion().unwrap());
    assert!(!session.screen_reader().unwrap());
    // Without `environment`, the options never read the environment.
    assert!(!AccessibilityOptions::default().environment);
    assert_eq!(
        SessionOptions::default().accessibility,
        AccessibilityOptions::default()
    );
}

#[test]
fn a_focus_move_writes_exactly_one_line() {
    let mut session = reader(40, 6);
    execute(
        &mut session,
        json!({"op": "set_title", "title": "Settings"}),
    );
    submit(&mut session, settings());
    assert_eq!(
        lines(&mut session),
        [
            "Screen: Settings",
            "combobox Theme, dark, collapsed",
            "button Save",
            "Focus: combobox Theme, dark, collapsed, 1 of 2 controls",
        ]
    );
    assert!(lines(&mut session).is_empty());
    press(&mut session, KeySymbol::Tab);
    assert_eq!(lines(&mut session), ["button Save, 2 of 2 controls"]);
    // The mode keeps no events consumer of its own in the session.
    assert!(!session.accessibility_retained());
}

#[test]
fn changes_of_the_focused_item_write_only_what_changed() {
    let mut session = reader(40, 8);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "choice", "key": 2, "control": "checkbox", "items": [{"key": 1, "label": "Bold"}]},
            {"kind": "choice", "key": 3, "control": "select", "prompt": "Theme",
             "items": [{"key": 1, "label": "dark"}, {"key": 2, "label": "light"}], "selected": [1]},
            {"kind": "label", "key": 5, "text": "Idle"}]}),
    );
    lines(&mut session);
    press(&mut session, KeySymbol::Character(' '));
    assert_eq!(lines(&mut session), ["checked"]);
    // A change of an unfocused, silent node writes nothing.
    execute(
        &mut session,
        json!({"op": "update", "changes": [{"key": 5, "property": "text", "value": "Busy"}]}),
    );
    assert!(lines(&mut session).is_empty());
    press(&mut session, KeySymbol::Tab);
    assert_eq!(
        lines(&mut session),
        ["combobox Theme, dark, collapsed, 2 of 2 controls"]
    );
    // Opening the menu moves focus to its options; committing returns it.
    press(&mut session, KeySymbol::Enter);
    assert_eq!(lines(&mut session), ["option dark, selected, 1 of 2"]);
    press(&mut session, KeySymbol::Down);
    assert_eq!(lines(&mut session), ["option light, 2 of 2"]);
    press(&mut session, KeySymbol::Enter);
    assert_eq!(
        lines(&mut session),
        ["combobox Theme, light, collapsed, 2 of 2 controls"]
    );
}

#[test]
fn a_value_change_of_the_focused_item_names_it() {
    let mut session = reader(40, 4);
    let volume = |value: &str| {
        json!({"kind": "button", "key": 2, "text": "Volume", "action": 1,
               "accessible": {"role": "slider", "value_text": value}})
    };
    submit(&mut session, volume("5"));
    assert_eq!(
        lines(&mut session).last().unwrap(),
        "Focus: slider Volume, 5, 1 of 1 controls"
    );
    submit(&mut session, volume("6"));
    assert_eq!(lines(&mut session), ["Volume: 6"]);
    submit(&mut session, volume(""));
    assert_eq!(lines(&mut session), ["Volume: blank"]);
}

#[test]
fn typed_characters_are_not_echoed() {
    let mut session = reader(40, 4);
    submit(
        &mut session,
        json!({"kind": "editor", "key": 3, "mode": "field", "options": {"placeholder": "Name"}}),
    );
    lines(&mut session);
    press(&mut session, KeySymbol::Character('a'));
    press(&mut session, KeySymbol::Character('b'));
    assert!(lines(&mut session).is_empty());
}

#[test]
fn announcements_follow_the_key_lines_and_alerts_lead() {
    let mut session = reader(60, 10);
    submit(&mut session, settings());
    lines(&mut session);
    execute(&mut session, json!({"op": "announce", "text": "Saved"}));
    press(&mut session, KeySymbol::Tab);
    execute(
        &mut session,
        json!({"op": "announce", "text": "Disk full", "politeness": "assertive"}),
    );
    assert_eq!(
        lines(&mut session),
        ["Alert: Disk full", "button Save, 2 of 2 controls", "Saved"]
    );
    session
        .notify(
            Notification::new(RichText::plain("Lost connection"))
                .with_severity(NotificationSeverity::Error),
        )
        .unwrap();
    session
        .notify(Notification::new(RichText::plain("Synced")).with_title("Sync"))
        .unwrap();
    assert_eq!(
        lines(&mut session),
        ["Alert: Error: Lost connection", "Information: Sync. Synced"]
    );
}

#[test]
fn live_regions_are_announced_after_coalescing() {
    let mut session = reader(30, 4);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "button", "key": 2, "text": "Go", "action": 1},
            {"kind": "label", "key": 3, "text": "0", "accessible": {"live": "polite"}}]}),
    );
    lines(&mut session);
    for step in 1..=3 {
        execute(
            &mut session,
            json!({"op": "update", "changes": [{"key": 3, "property": "text", "value": step.to_string()}]}),
        );
        session.draw().unwrap();
    }
    assert!(lines(&mut session).is_empty());
    execute(&mut session, json!({"op": "advance_clock", "millis": 600}));
    assert_eq!(lines(&mut session), ["3"]);
    // The live announcement joins the history once.
    assert_eq!(session.announcements().len(), 1);
}

#[test]
fn review_keys_reread_focus_screen_and_announcements() {
    let mut session = reader(60, 10);
    execute(
        &mut session,
        json!({"op": "set_title", "title": "Settings"}),
    );
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "choice", "key": 2, "control": "checkbox", "items": [{"key": 1, "label": "Reduce motion"}],
             "accessible": {"description": "Turns off animation"}},
            {"kind": "button", "key": 4, "text": "Save", "action": 1}]}),
    );
    session
        .notify(Notification::new(RichText::plain("Saved")).with_title("Settings"))
        .unwrap();
    session
        .notify(
            Notification::new(RichText::plain("Disk full"))
                .with_severity(NotificationSeverity::Error),
        )
        .unwrap();
    lines(&mut session);

    key(&mut session, KeySymbol::Character('r'), control_alt());
    assert_eq!(
        lines(&mut session),
        ["checkbox Reduce motion, not checked, 1 of 2 controls. Turns off animation"]
    );
    key(&mut session, KeySymbol::Character('s'), control_alt());
    assert_eq!(
        lines(&mut session),
        [
            "Screen: Settings",
            "checkbox Reduce motion, not checked",
            "button Save",
            "Focus: checkbox Reduce motion, not checked, 1 of 2 controls",
        ]
    );
    key(&mut session, KeySymbol::Character('n'), control_alt());
    assert_eq!(
        lines(&mut session),
        ["Information: Settings. Saved", "Alert: Error: Disk full"]
    );
    // The review keys are listed in the help panel's binding table.
    let table = session.binding_table().unwrap();
    let rows: Vec<String> = table
        .iter()
        .flat_map(|section| &section.rows)
        .map(|row| {
            format!(
                "{} {}",
                row.keys.join("/"),
                row.description.as_text().spans[0].text
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            "Ctrl+Alt+r Reread focus",
            "Ctrl+Alt+s Read screen",
            "Ctrl+Alt+n Replay announcements"
        ]
    );
    // Turning the mode off removes them.
    session.set_screen_reader(false).unwrap();
    assert!(session.binding_table().unwrap().is_empty());
}

#[test]
fn review_bindings_can_be_rebound() {
    let mut session = reader(40, 6);
    submit(&mut session, settings());
    lines(&mut session);
    // A keymap moves the reread binding to F2.
    session
        .update_keymap(Keymap::new().with_entry(
            REVIEW_FOCUS_BINDING,
            [Shortcut {
                key: KeySymbol::Function(2),
                modifiers: Modifiers::default(),
            }],
        ))
        .unwrap();
    key(&mut session, KeySymbol::Character('r'), control_alt());
    assert!(lines(&mut session).is_empty());
    press(&mut session, KeySymbol::Function(2));
    assert_eq!(
        lines(&mut session),
        ["combobox Theme, dark, collapsed, 1 of 2 controls"]
    );
    // Any scope can bind another chord to a review action.
    session
        .bind_key(
            BindingScope::Component(4),
            KeyBinding::new(
                Shortcut {
                    key: KeySymbol::Character('?'),
                    modifiers: Modifiers::default(),
                },
                REVIEW_SCREEN_ACTION,
                "Where am I",
            ),
        )
        .unwrap();
    press(&mut session, KeySymbol::Tab);
    lines(&mut session);
    press(&mut session, KeySymbol::Character('?'));
    assert_eq!(lines(&mut session)[0], "Screen: Termite");
    // An application binding on the default chord replaces the review key
    // and reaches the application as its own action.
    session
        .bind_key(
            BindingScope::Global,
            KeyBinding::new(
                Shortcut {
                    key: KeySymbol::Character('s'),
                    modifiers: control_alt(),
                },
                7,
                "Save",
            ),
        )
        .unwrap();
    session
        .inject_interaction(InteractionInput::Key {
            key: KeySymbol::Character('s'),
            phase: KeyPhase::Press,
            modifiers: control_alt(),
        })
        .unwrap();
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert_eq!(routed.outcome, termite::Event::Action(7));
    assert!(lines(&mut session).is_empty());
    // Outside the mode the review actions are ordinary actions.
    let mut plain = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    assert!(plain.review(Review::Focus).is_err());
    let _ = REVIEW_FOCUS_ACTION;
}

#[test]
fn the_first_outline_waits_for_content() {
    // Application layers measure the screen (`inspect` paints a frame)
    // before they set the title and mount their widgets.
    let mut session = reader(40, 8);
    execute(&mut session, json!({"op": "inspect"}));
    assert!(lines(&mut session).is_empty());
    execute(&mut session, json!({"op": "set_title", "title": "Main"}));
    submit(&mut session, settings());
    assert_eq!(
        lines(&mut session),
        [
            "Screen: Main",
            "combobox Theme, dark, collapsed",
            "button Save",
            "Focus: combobox Theme, dark, collapsed, 1 of 2 controls",
        ]
    );
}

#[test]
fn screen_changes_write_the_outline() {
    let mut session = reader(40, 8);
    execute(&mut session, json!({"op": "set_title", "title": "Main"}));
    submit(&mut session, settings());
    lines(&mut session);
    session
        .push_screen(
            "confirm",
            ScreenKind::Modal {
                bounds: termite::Rect::new(2, 1, 30, 4),
            },
            termite::Node::button(9, "Discard", 3),
        )
        .unwrap();
    let pushed = lines(&mut session);
    assert_eq!(
        pushed.last().unwrap(),
        "Focus: button Discard, 1 of 1 controls"
    );
    assert!(
        pushed.iter().any(|line| line == "button Discard"),
        "{pushed:?}"
    );
    session.pop_screen(None).unwrap();
    assert_eq!(
        lines(&mut session),
        [
            "Screen: Main",
            "combobox Theme, dark, collapsed",
            "button Save",
            "Focus: combobox Theme, dark, collapsed, 1 of 2 controls",
        ]
    );
}

struct Recorder(Rc<RefCell<Vec<TranscriptLine>>>);

impl AnnouncementSink for Recorder {
    fn write_line(&mut self, line: &TranscriptLine) -> std::io::Result<()> {
        self.0.borrow_mut().push(line.clone());
        Ok(())
    }
}

#[test]
fn an_announcement_sink_receives_the_lines_with_their_kinds() {
    let mut session = reader(40, 6);
    let recorded = Rc::new(RefCell::new(Vec::new()));
    session
        .set_announcement_sink(Some(Box::new(Recorder(recorded.clone()))))
        .unwrap();
    submit(&mut session, settings());
    session.draw().unwrap();
    session
        .announce("Stop", termite::accessibility::Politeness::Assertive)
        .unwrap();
    session.review(Review::Focus).unwrap();
    session.draw().unwrap();
    let kinds: Vec<_> = recorded.borrow().iter().map(|line| line.kind).collect();
    assert_eq!(
        kinds,
        [
            TranscriptKind::Screen,
            TranscriptKind::Outline,
            TranscriptKind::Outline,
            TranscriptKind::Focus,
            TranscriptKind::Alert,
            TranscriptKind::Review,
        ]
    );
    assert_eq!(recorded.borrow()[4].text, "Alert: Stop");
    // A session outside the mode has no transcript to send.
    let mut plain = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    assert!(plain.set_announcement_sink(None).is_err());
}

#[test]
fn transcript_lines_carry_no_decoration_or_controls() {
    let mut session = reader(40, 6);
    submit(
        &mut session,
        json!({"kind": "button", "key": 2, "text": "Save", "action": 1,
               "accessible": {"name": "┤ Save\u{1b}[5m ├ ⣿"}}),
    );
    assert_eq!(
        lines(&mut session),
        [
            "Screen: Termite",
            "button Save [5m",
            "Focus: button Save [5m, 1 of 1 controls"
        ]
    );
}
