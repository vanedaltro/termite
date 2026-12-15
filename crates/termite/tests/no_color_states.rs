//! Colour is never the only cue: in every built-in widget, focus, selection
//! and checked state stay visible without colour (design section 5.4 of
//! the accessibility change). Each case renders a widget in two states with
//! a colour palette and again with the no-colour preference; whenever the
//! colour frames tell the states apart, the no-colour frames must too,
//! through glyphs, reverse, bold, underline or a marker.

use serde_json::{Value, json};
use termite::{
    ColorPolicy, Key, NoColorPreference, RenderedFrame, Session, Size, Style, TextAttributes,
    Theme, document,
};

type Region = Vec<(String, Style, Option<TextAttributes>)>;

fn request(session: &mut Session, request: &Value) {
    document::execute(session, &request.to_string())
        .unwrap_or_else(|error| panic!("{request}: {error}"));
}

fn region(frame: &RenderedFrame, key: Key) -> Region {
    let bounds = frame
        .geometry()
        .iter()
        .find(|entry| entry.key == key)
        .unwrap_or_else(|| panic!("key {key} is not displayed"))
        .clip;
    let mut cells = Vec::new();
    for row in bounds.y..bounds.bottom() {
        for column in bounds.x..bounds.right() {
            let (column, row) = (column as u16, row as u16);
            let cell = frame.cell(column, row).unwrap();
            cells.push((
                cell.symbol().to_owned(),
                cell.style(),
                frame.text_attributes(column, row),
            ));
        }
    }
    cells
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    /// The built-in dark palette in true colour.
    Colour,
    /// The same palette with the no-colour preference.
    NoColour,
}

fn render(root: &Value, key: Key, steps: &[Value], mode: Mode) -> Region {
    let mut session = Session::headless(Size::new(30, 8), Theme::default()).unwrap();
    session.switch_theme("dark").unwrap();
    if let Mode::NoColour = mode {
        session
            .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
            .unwrap();
    }
    request(&mut session, &json!({"op": "submit", "root": root}));
    session.draw().unwrap();
    for step in steps {
        request(&mut session, step);
        session.draw().unwrap();
    }
    region(&session.draw().unwrap(), key)
}

fn focus(key: Key) -> Value {
    json!({"op": "focus", "key": key})
}

fn press(key: &str) -> Value {
    json!({"op": "inject_interaction", "input": {"kind": "key", "key": key, "phase": "press"}})
}

fn poll() -> Value {
    json!({"op": "poll_interaction", "timeout_ms": 0})
}

/// A widget next to a "sink" button that takes focus away from it.
fn with_sink(widget: Value) -> Value {
    json!({"kind": "column", "key": 1, "children": [
        widget,
        {"kind": "button", "key": 99, "text": "Elsewhere", "action": 9}]})
}

struct Case {
    name: &'static str,
    root: Value,
    key: Key,
    first: Vec<Value>,
    second: Vec<Value>,
}

/// Whether the colour frames tell the two states apart.
fn shown_in_colour(case: &Case) -> bool {
    render(&case.root, case.key, &case.first, Mode::Colour)
        != render(&case.root, case.key, &case.second, Mode::Colour)
}

/// Whether the no-colour frames tell the two states apart.
fn shown_without_colour(case: &Case) -> bool {
    let plain = (
        render(&case.root, case.key, &case.first, Mode::NoColour),
        render(&case.root, case.key, &case.second, Mode::NoColour),
    );
    plain.0 != plain.1
}

/// Every case, as (name, shown in colour, shown without colour).
fn outcomes(cases: &[Case]) -> Vec<(&'static str, bool, bool)> {
    cases
        .iter()
        .map(|case| (case.name, shown_in_colour(case), shown_without_colour(case)))
        .collect()
}

fn assert_visible_without_colour(case: &Case) {
    assert!(
        shown_in_colour(case),
        "{}: the states differ at all",
        case.name
    );
    let plain = (
        render(&case.root, case.key, &case.first, Mode::NoColour),
        render(&case.root, case.key, &case.second, Mode::NoColour),
    );
    for (symbol, style, _) in plain.0.iter().chain(&plain.1) {
        assert!(
            style.foreground == termite::Color::Default
                && style.background == termite::Color::Default,
            "{}: no-colour cell {symbol:?} keeps a colour: {style:?}",
            case.name
        );
    }
    assert_ne!(
        plain.0, plain.1,
        "{}: the states are told apart only by colour",
        case.name
    );
}

fn focus_case(name: &'static str, widget: Value, key: Key) -> Case {
    Case {
        name,
        root: with_sink(widget),
        key,
        first: vec![focus(key)],
        second: vec![focus(99)],
    }
}

/// The focused widget before and after one key press moves its cursor or
/// selection.
fn press_char(character: &str) -> Value {
    json!({"op": "inject_interaction", "input": {"kind": "key",
           "key": {"character": character}, "phase": "press"}})
}

fn selection_case(name: &'static str, widget: Value, key: Key, keys: &[&str]) -> Case {
    let mut second = vec![focus(key)];
    for name in keys {
        second.push(press(name));
        second.push(poll());
    }
    Case {
        name,
        root: with_sink(widget),
        key,
        first: vec![focus(key)],
        second,
    }
}

fn items(labels: &[&str]) -> Value {
    Value::Array(
        labels
            .iter()
            .zip(1..)
            .map(|(label, key)| json!({"key": key, "label": label}))
            .collect(),
    )
}

#[test]
fn focus_stays_visible_without_colour() {
    let cases = [
        focus_case(
            "button",
            json!({"kind": "button", "key": 2, "text": "Save", "action": 1}),
            2,
        ),
        focus_case(
            "checkbox",
            json!({"kind": "choice", "key": 2, "control": "checkbox", "items": items(&["Check"])}),
            2,
        ),
        focus_case(
            "switch",
            json!({"kind": "choice", "key": 2, "control": "switch", "items": items(&["Toggle"])}),
            2,
        ),
        focus_case(
            "radio",
            json!({"kind": "choice", "key": 2, "control": "radio", "rows": 2, "items": items(&["A", "B"])}),
            2,
        ),
        focus_case(
            "options",
            json!({"kind": "choice", "key": 2, "control": "options", "rows": 2, "items": items(&["A", "B"])}),
            2,
        ),
        focus_case(
            "multi_select",
            json!({"kind": "choice", "key": 2, "control": "multi_select", "rows": 2, "items": items(&["A", "B"])}),
            2,
        ),
        focus_case(
            "list",
            json!({"kind": "choice", "key": 2, "control": "list", "rows": 2, "items": items(&["A", "B"])}),
            2,
        ),
        focus_case(
            "editor",
            json!({"kind": "editor", "key": 2, "mode": "field", "value": "edit me"}),
            2,
        ),
        focus_case(
            "tree",
            json!({"kind": "tree", "key": 2, "rows": 2, "entries": [
                {"key": 21, "label": "Branch", "children": {"branch": [{"key": 22, "label": "Leaf"}]}}]}),
            2,
        ),
        focus_case("table", table(), 2),
        focus_case("tabs", tabs(), 2),
        focus_case(
            "calendar",
            json!({"kind": "calendar", "key": 2, "date": {"year": 2024, "month": 2, "day": 14}}),
            2,
        ),
    ];
    for case in &cases {
        assert_visible_without_colour(case);
    }
}

#[test]
fn a_collapsed_select_paints_no_focus_cue_in_either_mode() {
    // A collapsed select shows only its preview, focused or not, so its focus
    // is not carried by colour either; applications style `select:focus`.
    // This records the gap: a built-in cue would make both checks true.
    let case = focus_case(
        "select",
        json!({"kind": "choice", "key": 2, "control": "select", "rows": 2, "items": items(&["A", "B"])}),
        2,
    );
    assert_eq!(outcomes(&[case]), [("select", false, false)]);
}

fn table() -> Value {
    json!({"kind": "table", "key": 2,
           "columns": [{"key": 1, "header": "A", "width": 4}, {"key": 2, "header": "B", "width": 4}],
           "rows": [{"key": 10, "cells": {"1": "A1", "2": "B1"}},
                    {"key": 20, "cells": {"1": "A2", "2": "B2"}},
                    {"key": 30, "cells": {"1": "A3", "2": "B3"}}],
           "options": {"height": 4}})
}

fn tabs() -> Value {
    json!({"kind": "panes", "key": 2, "mode": "tabs", "items": [
        {"label": "One", "node": {"kind": "label", "key": 21, "text": "first"}},
        {"label": "Two", "node": {"kind": "label", "key": 22, "text": "second"}}]})
}

#[test]
fn selection_and_cursors_stay_visible_without_colour() {
    let cases = [
        selection_case(
            "options",
            json!({"kind": "choice", "key": 2, "control": "options", "rows": 3, "items": items(&["A", "B", "C"])}),
            2,
            &["down"],
        ),
        selection_case(
            "multi_select",
            json!({"kind": "choice", "key": 2, "control": "multi_select", "rows": 3, "items": items(&["A", "B", "C"])}),
            2,
            &["down"],
        ),
        selection_case(
            "list",
            json!({"kind": "choice", "key": 2, "control": "list", "rows": 3, "items": items(&["A", "B", "C"])}),
            2,
            &["down"],
        ),
        selection_case(
            "radio",
            json!({"kind": "choice", "key": 2, "control": "radio", "rows": 3, "items": items(&["A", "B", "C"])}),
            2,
            &["down"],
        ),
        selection_case(
            "tree",
            json!({"kind": "tree", "key": 2, "rows": 3, "entries": [
                {"key": 21, "label": "First", "children": {"branch": []}},
                {"key": 22, "label": "Second", "children": {"branch": []}}]}),
            2,
            &["down"],
        ),
        selection_case("table", table(), 2, &["down"]),
        selection_case("tabs", tabs(), 2, &["right"]),
        selection_case(
            "calendar",
            json!({"kind": "calendar", "key": 2, "date": {"year": 2024, "month": 2, "day": 14}}),
            2,
            &["right"],
        ),
    ];
    for case in &cases {
        assert_visible_without_colour(case);
    }
}

#[test]
fn checked_state_stays_visible_without_colour() {
    for (name, control) in [("checkbox", "checkbox"), ("switch", "switch")] {
        let widget =
            json!({"kind": "choice", "key": 2, "control": control, "items": items(&["Option"])});
        // Both states unfocused, so only the checked state differs.
        let toggle = vec![focus(2), press_char(" "), poll(), focus(99)];
        assert_visible_without_colour(&Case {
            name,
            root: with_sink(widget),
            key: 2,
            first: vec![focus(99)],
            second: toggle,
        });
    }
}

#[test]
fn validation_failures_are_not_carried_by_colour() {
    // Fields report failures through validation events and messages; the
    // field itself paints no colour-only error state.
    let root = with_sink(
        json!({"kind": "editor", "key": 2, "mode": "field", "value": "",
                                "options": {"validation": "required"}}),
    );
    let steps = |text: &str| {
        let mut steps = vec![focus(2)];
        for character in text.chars() {
            steps.push(press_char(&character.to_string()));
            steps.push(poll());
        }
        steps.push(focus(99));
        steps
    };
    let (valid, invalid) = (steps("ok"), steps(""));
    for mode in [Mode::Colour, Mode::NoColour] {
        let valid = render(&root, 2, &valid, mode);
        let invalid = render(&root, 2, &invalid, mode);
        let differs = |a: &Region, b: &Region| {
            a.iter().zip(b).any(|((sa, ..), (sb, ..))| sa != sb) || a.len() != b.len()
        };
        let colours_only = valid != invalid && !differs(&valid, &invalid);
        assert!(
            !colours_only,
            "{mode:?}: a validation state shown by colour alone"
        );
    }
    let mut session = Session::headless(Size::new(30, 4), Theme::default()).unwrap();
    request(&mut session, &json!({"op": "submit", "root": root}));
    for step in &invalid {
        request(&mut session, step);
    }
    let editor = session.widget_value(2).unwrap();
    assert_eq!(editor.value(), "");
    let messages: Vec<_> = editor
        .validation_failures()
        .map(|failure| failure.message)
        .collect();
    assert!(!messages.is_empty(), "failures carry messages");
    assert!(messages.iter().all(|message| !message.is_empty()));
}
