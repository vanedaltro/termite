use std::{num::NonZeroUsize, time::Duration};

use serde_json::json;
use termite::{
    EditEvent, EditMode, Editor, FieldCompletion, FieldInputType, FieldPattern, FieldRestriction,
    InputTemplate, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Session, Size, Theme,
    TransportEffect, Widget, WidgetOutcome, document,
};

fn press(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn control(character: char) -> InteractionInput {
    InteractionInput::Key {
        key: KeySymbol::Character(character),
        phase: KeyPhase::Press,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }
}

fn limit(graphemes: usize) -> NonZeroUsize {
    NonZeroUsize::new(graphemes).unwrap()
}

fn restricted(value: &str, restriction: FieldRestriction) -> Editor {
    let mut editor = Editor::new(EditMode::Field, value);
    editor.set_restriction(Some(restriction)).unwrap();
    editor
}

fn session(editor: Editor) -> Session {
    let mut session = Session::headless(Size::new(16, 2), Theme::default()).unwrap();
    session
        .submit(Node::widget(1, Widget::editor(editor, 1)))
        .unwrap();
    session.focus(1).unwrap();
    session
}

fn route(session: &mut Session, input: InteractionInput) {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn edit_events(session: &mut Session) -> Vec<EditEvent> {
    std::iter::from_fn(|| session.poll_widget().unwrap())
        .filter_map(|event| match event.outcome {
            WidgetOutcome::Edit { event } => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn type_restrictions_match_the_pinned_textual_patterns() {
    let integer = FieldRestriction::new().input_type(FieldInputType::Integer);
    for (value, allowed) in [
        ("", true),
        ("-", true),
        ("+1_000", true),
        ("1_", true),
        ("1__", false),
        ("1.5", false),
        ("a", false),
        ("١٢", true),
        (" 1", false),
        ("--1", false),
    ] {
        assert_eq!(integer.allows(value), allowed, "integer {value:?}");
    }
    let number = FieldRestriction::new().input_type(FieldInputType::Number);
    for (value, allowed) in [
        ("-1.5e3", true),
        ("1e", true),
        ("1e-", true),
        (".5", true),
        ("1.", true),
        ("1e5e", false),
        ("e", false),
        ("1..2", false),
        ("1.2.3", false),
        ("-1.2e34", true),
        ("1E+5", true),
        (".e5", false),
        ("+", true),
    ] {
        assert_eq!(number.allows(value), allowed, "number {value:?}");
    }
    let text = FieldRestriction::new();
    assert!(text.allows("anything at all"));
}

#[test]
fn length_counts_graphemes_and_pattern_matches_the_whole_value() {
    let short = FieldRestriction::new().max_length(limit(1));
    assert!(short.allows("e\u{301}"));
    assert!(short.allows("界"));
    assert!(!short.allows("ab"));
    let mut editor = restricted("e", short);
    assert_eq!(editor.insert("\u{301}"), EditEvent::Changed);
    assert_eq!(editor.value(), "e\u{301}");
    assert_eq!(editor.insert("x"), EditEvent::Restricted);

    let letters =
        FieldRestriction::new().pattern(FieldPattern::new("[a-c]*").expect("valid pattern"));
    assert!(letters.allows("abc"));
    assert!(!letters.allows("abcx"));
    assert!(!letters.allows("xabc"));
}

#[test]
fn rejected_configurations_leave_the_editor_unchanged() {
    let restriction = FieldRestriction::new().max_length(limit(2));
    let mut document_editor = Editor::new(EditMode::Document, "a");
    assert!(
        document_editor
            .set_restriction(Some(restriction.clone()))
            .is_err()
    );
    assert_eq!(document_editor.restriction(), None);

    let mut templated = Editor::new(EditMode::Field, "12");
    templated
        .set_template(InputTemplate::parse("99-99").unwrap())
        .unwrap();
    assert!(
        templated
            .set_restriction(Some(restriction.clone()))
            .is_err()
    );
    assert_eq!(templated.restriction(), None);

    let mut field = restricted("12", restriction.clone());
    assert!(
        field
            .set_template(InputTemplate::parse("99-99").unwrap())
            .is_err()
    );
    assert_eq!(field.value(), "12");
    assert_eq!(field.restriction(), Some(&restriction));
    field.set_restriction(None).unwrap();
    assert_eq!(field.restriction(), None);
}

#[test]
fn rejected_scene_options_keep_the_previous_field() {
    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    let submit = |session: &mut Session, mode: &str, options| {
        document::execute(
            session,
            &json!({
                "op": "submit",
                "root": {"kind": "editor", "mode": mode, "key": 1, "value": "ab", "options": options}
            })
            .to_string(),
        )
    };
    submit(
        &mut session,
        "field",
        json!({"restrict": {"max_length": 3, "bell": true}}),
    )
    .unwrap();
    for (mode, options) in [
        ("document", json!({"restrict": {"max_length": 4}})),
        (
            "field",
            json!({"template": "99", "restrict": {"type": "integer"}}),
        ),
        ("field", json!({"restrict": {"max_length": 0}})),
        ("field", json!({"restrict": {"max_length": -1}})),
        ("field", json!({"restrict": {"type": "word"}})),
        ("field", json!({"restrict": {"pattern": "("}})),
        ("field", json!({"restrict": {"length": 3}})),
        ("field", json!({"restrict": {"bell": "yes"}})),
    ] {
        assert!(submit(&mut session, mode, options).is_err());
    }
    assert_eq!(
        session.widget_value(1).unwrap().restriction(),
        Some(&FieldRestriction::new().max_length(limit(3)).bell(true))
    );
}

#[test]
fn a_rejected_edit_keeps_value_caret_selection_and_history() {
    let mut editor = restricted(
        "",
        FieldRestriction::new()
            .input_type(FieldInputType::Integer)
            .max_length(limit(4)),
    );
    assert_eq!(editor.insert("12"), EditEvent::Changed);
    assert_eq!(editor.insert("3"), EditEvent::Changed);
    assert_eq!(editor.undo(), EditEvent::Changed);
    assert_eq!(editor.value(), "12");
    assert_eq!(
        editor.handle_input(&press(KeySymbol::Left)),
        EditEvent::Selection
    );
    assert_eq!(
        editor.handle_input(&InteractionInput::Paste { text: "x".into() }),
        EditEvent::Restricted
    );
    assert_eq!(editor.insert("999"), EditEvent::Restricted);
    assert_eq!((editor.value(), editor.cursor()), ("12", 1));
    // The rejected edits neither cleared the redo entry nor added an undo entry.
    assert_eq!(editor.redo(), EditEvent::Changed);
    assert_eq!(editor.value(), "123");
    assert_eq!(editor.undo(), EditEvent::Changed);
    assert_eq!(editor.undo(), EditEvent::Changed);
    assert_eq!(editor.value(), "");
    assert_eq!(editor.undo(), EditEvent::Ignored);

    assert_eq!(editor.insert("12"), EditEvent::Changed);
    assert_eq!(editor.handle_input(&control('a')), EditEvent::Selection);
    assert_eq!(editor.insert("1.5"), EditEvent::Restricted);
    assert_eq!(editor.selection(), 0..2);
}

#[test]
fn deletions_are_restricted_and_read_only_takes_precedence() {
    let pattern = FieldRestriction::new().pattern(FieldPattern::new("[a-c]+").unwrap());
    let mut editor = restricted("a", pattern.clone());
    assert_eq!(
        editor.handle_input(&press(KeySymbol::Backspace)),
        EditEvent::Restricted
    );
    assert_eq!(editor.handle_input(&control('a')), EditEvent::Selection);
    assert_eq!(editor.handle_input(&control('x')), EditEvent::Restricted);
    assert_eq!(editor.value(), "a");

    editor.read_only = true;
    assert_eq!(editor.insert("x"), EditEvent::ReadOnly);
}

#[test]
fn programmatic_values_are_kept_until_an_edit_is_checked() {
    let mut editor = restricted("abcd", FieldRestriction::new().max_length(limit(3)));
    assert_eq!(editor.value(), "abcd");
    assert_eq!(editor.insert("e"), EditEvent::Restricted);
    assert_eq!(
        editor.handle_input(&press(KeySymbol::Backspace)),
        EditEvent::Changed
    );
    assert_eq!(editor.value(), "abc");
}

#[test]
fn restricted_cuts_and_clipboard_pastes_keep_the_session_state() {
    let mut session = session(restricted(
        "ab",
        FieldRestriction::new().pattern(FieldPattern::new("[a-c]+").unwrap()),
    ));
    session.set_clipboard(Some("zz".into())).unwrap();
    route(&mut session, control('a'));
    route(&mut session, control('x'));
    route(&mut session, press(KeySymbol::End));
    route(&mut session, control('v'));
    assert_eq!(
        edit_events(&mut session),
        [
            EditEvent::Selection,
            EditEvent::Restricted,
            EditEvent::Selection,
            EditEvent::Restricted
        ]
    );
    assert_eq!(session.clipboard().unwrap(), Some("zz"));
    assert_eq!(session.widget_value(1).unwrap().value(), "ab");
}

#[test]
fn accepting_a_completion_is_restricted() {
    let mut editor = restricted("ab", FieldRestriction::new().max_length(limit(3)));
    editor
        .set_completion(Some(FieldCompletion::new(7)))
        .unwrap();
    let mut session = session(editor);
    let request = session.begin_field_completion(1).unwrap().unwrap();
    assert!(
        session
            .finish_field_completion(1, request.ticket, Some("about".into()))
            .unwrap()
    );
    session.draw().unwrap();
    route(&mut session, press(KeySymbol::Right));
    assert_eq!(edit_events(&mut session), [EditEvent::Restricted]);
    assert_eq!(session.widget_value(1).unwrap().value(), "ab");
}

#[test]
fn a_headless_bell_request_reports_the_restriction_without_failing() {
    let mut session = session(restricted(
        "",
        FieldRestriction::new().max_length(limit(1)).bell(true),
    ));
    route(&mut session, press(KeySymbol::Character('a')));
    route(&mut session, press(KeySymbol::Character('b')));
    assert_eq!(
        edit_events(&mut session),
        [EditEvent::Changed, EditEvent::Restricted]
    );
    assert!(!session.bell().unwrap().emitted());
    assert!(matches!(
        session.bell().unwrap(),
        TransportEffect::Unavailable(_)
    ));
}

#[test]
fn suggestions_are_restricted_through_the_session() {
    let mut editor = restricted("x", FieldRestriction::new().max_length(limit(3)));
    editor.set_suggestions(vec!["xyzw".into(), "xyz".into()]);
    let mut session = session(editor);
    assert_eq!(
        session.apply_editor_suggestion(1, 0).unwrap(),
        EditEvent::Restricted
    );
    assert_eq!(
        session.apply_editor_suggestion(1, 0).unwrap(),
        EditEvent::Restricted
    );
    assert_eq!(
        session.apply_editor_suggestion(1, 1).unwrap(),
        EditEvent::Changed
    );
    assert_eq!(session.widget_value(1).unwrap().value(), "xyz");
}
