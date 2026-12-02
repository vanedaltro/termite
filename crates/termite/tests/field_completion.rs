use std::time::Duration;

use serde_json::json;
use termite::{
    EditEvent, EditMode, Editor, FieldCompletion, FieldCompletionTicket, InputTemplate,
    InteractionInput, KeyPhase, KeySymbol, MAX_COMPLETION_CACHE, Modifiers, Node, Session, Size,
    Theme, Widget, document,
};

fn press(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn field(value: &str, completion: FieldCompletion) -> Node {
    let mut editor = Editor::new(EditMode::Field, value);
    editor.set_completion(Some(completion)).unwrap();
    Node::widget(1, Widget::editor(editor, 1))
}

fn session(root: Node) -> Session {
    let mut session = Session::headless(Size::new(16, 2), Theme::default()).unwrap();
    session.submit(root).unwrap();
    session.focus(1).unwrap();
    session
}

fn route(session: &mut Session, input: InteractionInput) {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn type_text(session: &mut Session, text: &str) {
    for character in text.chars() {
        route(session, press(KeySymbol::Character(character)));
    }
}

#[test]
fn rejected_configurations_leave_the_editor_unchanged() {
    let mut document_editor = Editor::new(EditMode::Document, "a");
    assert!(
        document_editor
            .set_completion(Some(FieldCompletion::new(1)))
            .is_err()
    );
    assert_eq!(document_editor.completion(), None);

    let mut templated = Editor::new(EditMode::Field, "12");
    templated
        .set_template(InputTemplate::parse("99-99").unwrap())
        .unwrap();
    assert!(
        templated
            .set_completion(Some(FieldCompletion::new(1)))
            .is_err()
    );

    let mut field = Editor::new(EditMode::Field, "a");
    assert!(
        field
            .set_completion(Some(
                FieldCompletion::new(1).cache(MAX_COMPLETION_CACHE + 1)
            ))
            .is_err()
    );
    assert_eq!(field.completion(), None);
    let bounded = FieldCompletion::new(1).cache(MAX_COMPLETION_CACHE);
    field.set_completion(Some(bounded)).unwrap();
    assert_eq!(field.completion(), Some(bounded));
    assert!(
        field
            .set_template(InputTemplate::parse("99").unwrap())
            .is_err()
    );
    assert_eq!(field.value(), "a");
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
        json!({"completion": {"provider": 3}}),
    )
    .unwrap();
    for (mode, options) in [
        ("document", json!({"completion": {"provider": 4}})),
        (
            "field",
            json!({"template": "99", "completion": {"provider": 4}}),
        ),
        (
            "field",
            json!({"completion": {"provider": 4, "cache": 257}}),
        ),
        ("field", json!({"completion": {"provider": 4, "extra": 1}})),
        ("field", json!({"completion": {"case_sensitive": false}})),
    ] {
        assert!(submit(&mut session, mode, options).is_err());
    }
    let state = session.widget_value(1).unwrap().completion_state().unwrap();
    assert_eq!(
        (state.provider, state.revision, state.pending),
        (3, 1, true)
    );
}

#[test]
fn completion_requests_require_a_provider() {
    let mut session = session(Node::widget(
        1,
        Widget::editor(Editor::new(EditMode::Field, "a"), 1),
    ));
    assert!(session.begin_field_completion(1).is_err());
    let ticket = FieldCompletionTicket {
        generation: 1,
        provider: 1,
        revision: 1,
    };
    assert!(
        !session
            .finish_field_completion(1, ticket, Some("ab".into()))
            .unwrap()
    );
}

#[test]
fn oversized_results_are_errors_and_keep_the_request_pending() {
    let mut session = session(field("a", FieldCompletion::new(5)));
    let request = session.begin_field_completion(1).unwrap().unwrap();
    let huge = format!("a{}", "b".repeat(1 << 20));
    assert!(
        session
            .finish_field_completion(1, request.ticket, Some(huge))
            .is_err()
    );
    assert_eq!(
        session.begin_field_completion(1).unwrap(),
        Some(request.clone())
    );
    // Line breaks are normalized like pasted field text before matching.
    assert!(
        session
            .finish_field_completion(1, request.ticket, Some("a\r\nb".into()))
            .unwrap()
    );
    let state = session.widget_value(1).unwrap().completion_state().unwrap();
    assert_eq!(state.completion.as_deref(), Some("a b"));
    assert_eq!(state.suffix.as_deref(), Some(" b"));
}

#[test]
fn rapid_edits_accept_only_the_current_revision_and_one_undo_restores_the_value() {
    let mut session = session(field("", FieldCompletion::new(5).cache(8)));
    assert_eq!(session.begin_field_completion(1).unwrap(), None);
    type_text(&mut session, "a");
    let first = session.begin_field_completion(1).unwrap().unwrap();
    type_text(&mut session, "b");
    let second = session.begin_field_completion(1).unwrap().unwrap();
    assert_eq!(second.value, "ab");
    assert_eq!(second.ticket.revision, first.ticket.revision + 1);
    assert!(
        session
            .finish_field_completion(1, second.ticket, Some("about".into()))
            .unwrap()
    );
    assert!(
        !session
            .finish_field_completion(1, first.ticket, Some("apple".into()))
            .unwrap()
    );
    let editor = session.widget_value(1).unwrap();
    assert_eq!(editor.value(), "ab");
    assert_eq!(
        editor.completion_state().unwrap().suffix.as_deref(),
        Some("out")
    );

    // Right at a collapsed caret before the end only moves the caret.
    route(&mut session, press(KeySymbol::Left));
    route(&mut session, press(KeySymbol::Right));
    assert_eq!(session.widget_value(1).unwrap().value(), "ab");
    route(&mut session, press(KeySymbol::Right));
    assert_eq!(session.widget_value(1).unwrap().value(), "about");
    route(
        &mut session,
        InteractionInput::Key {
            key: KeySymbol::Character('z'),
            phase: KeyPhase::Press,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        },
    );
    let editor = session.widget_value(1).unwrap();
    assert_eq!((editor.value(), editor.selection()), ("ab", 2..2));
    let state = editor.completion_state().unwrap();
    assert!(state.cached && !state.pending);
    assert_eq!(state.completion.as_deref(), Some("about"));
}

#[test]
fn read_only_fields_and_selections_do_not_accept() {
    let mut editor = Editor::new(EditMode::Field, "ab");
    editor
        .set_completion(Some(FieldCompletion::new(2)))
        .unwrap();
    editor.read_only = true;
    let mut session = session(Node::widget(1, Widget::editor(editor, 1)));
    let request = session.begin_field_completion(1).unwrap().unwrap();
    assert!(
        session
            .finish_field_completion(1, request.ticket, Some("abc".into()))
            .unwrap()
    );
    route(&mut session, press(KeySymbol::Right));
    assert_eq!(session.widget_value(1).unwrap().value(), "ab");
}

#[test]
fn case_folded_matching_uses_full_unicode_folding_and_folded_cache_keys() {
    let completion = FieldCompletion::new(3).case_sensitive(false).cache(4);
    let mut session = session(field("STRASSE", completion));
    let request = session.begin_field_completion(1).unwrap().unwrap();
    assert!(
        session
            .finish_field_completion(1, request.ticket, Some("Straße Nord".into()))
            .unwrap()
    );
    let state = session.widget_value(1).unwrap().completion_state().unwrap();
    assert_eq!(state.suffix.as_deref(), Some(" Nord"));

    // A cached value differing only by case reuses the canonical result.
    let mut editor = Editor::new(EditMode::Field, "x");
    editor.set_completion(Some(completion)).unwrap();
    let mut session = self::session(Node::widget(1, Widget::editor(editor, 1)));
    let request = session.begin_field_completion(1).unwrap().unwrap();
    session
        .finish_field_completion(1, request.ticket, Some("Xylophone".into()))
        .unwrap();
    route(&mut session, press(KeySymbol::Backspace));
    type_text(&mut session, "X");
    let state = session.widget_value(1).unwrap().completion_state().unwrap();
    assert!(state.cached);
    assert_eq!(state.suffix.as_deref(), Some("ylophone"));
    assert_eq!(session.begin_field_completion(1).unwrap(), None);
    route(&mut session, press(KeySymbol::Right));
    assert_eq!(session.widget_value(1).unwrap().value(), "Xylophone");
}

#[test]
fn the_cache_evicts_its_least_recent_value() {
    let mut session = session(field("a", FieldCompletion::new(4).cache(1)));
    let answer = |session: &mut Session, completion: &str| {
        let request = session.begin_field_completion(1).unwrap().unwrap();
        assert!(
            session
                .finish_field_completion(1, request.ticket, Some(completion.into()))
                .unwrap()
        );
    };
    answer(&mut session, "ab");
    type_text(&mut session, "c");
    answer(&mut session, "acdc");
    route(&mut session, press(KeySymbol::Backspace));
    // "a" was evicted by "ac", so the host is asked again.
    assert!(session.begin_field_completion(1).unwrap().is_some());
}

#[test]
fn removing_the_provider_clears_the_preview_and_requests() {
    let mut session = session(field("a", FieldCompletion::new(4)));
    let request = session.begin_field_completion(1).unwrap().unwrap();
    session
        .finish_field_completion(1, request.ticket, Some("ab".into()))
        .unwrap();
    session
        .submit(Node::widget(
            1,
            Widget::editor(Editor::new(EditMode::Field, "ignored"), 1),
        ))
        .unwrap();
    let editor = session.widget_value(1).unwrap();
    assert_eq!(editor.completion_state(), None);
    assert!(session.begin_field_completion(1).is_err());
    route(&mut session, press(KeySymbol::Right));
    assert_eq!(session.widget_value(1).unwrap().value(), "a");
    assert_eq!(
        Editor::new(EditMode::Field, "a").handle_input(&press(KeySymbol::Right)),
        EditEvent::Selection
    );
}

#[test]
fn a_re_added_provider_rejects_tickets_issued_before_its_removal() {
    let mut session = session(field("a", FieldCompletion::new(7)));
    let old = session.begin_field_completion(1).unwrap().unwrap();
    type_text(&mut session, "b");
    // Resubmit without the provider, then restore the same provider.
    session
        .submit(Node::widget(
            1,
            Widget::editor(Editor::new(EditMode::Field, "ignored"), 1),
        ))
        .unwrap();
    session
        .submit(field("ignored", FieldCompletion::new(7)))
        .unwrap();
    let current = session.begin_field_completion(1).unwrap().unwrap();
    assert_eq!(current.value, "ab");
    assert!(current.ticket.revision > old.ticket.revision + 1);
    assert!(
        !session
            .finish_field_completion(1, old.ticket, Some("abacus".into()))
            .unwrap()
    );
    let state = session.widget_value(1).unwrap().completion_state().unwrap();
    assert!(state.pending);
    assert_eq!(state.suffix, None);
    assert!(
        session
            .finish_field_completion(1, current.ticket, Some("abc".into()))
            .unwrap()
    );

    // The Rust API keeps the same monotonic revision across removal.
    let mut editor = Editor::new(EditMode::Field, "a");
    editor
        .set_completion(Some(FieldCompletion::new(7)))
        .unwrap();
    let first = editor.completion_state().unwrap().revision;
    editor.set_completion(None).unwrap();
    editor
        .set_completion(Some(FieldCompletion::new(7)))
        .unwrap();
    assert!(editor.completion_state().unwrap().revision > first);
}
