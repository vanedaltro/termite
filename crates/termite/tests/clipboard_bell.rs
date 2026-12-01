use termite::{
    EditMode, Editor, EffectUnavailable, Error, Node, Session, Size, Theme, TransportEffect,
    Widget, document,
};

fn session() -> Session {
    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::widget(2, Widget::editor(Editor::new(EditMode::Field, "ab"), 1)),
                Node::label(3, "Status"),
            ],
        ))
        .unwrap();
    session.focus(2).unwrap();
    session
}

#[test]
fn headless_copy_keeps_the_local_value_and_reports_the_reason() {
    let mut session = session();
    assert!(!session.clipboard_export().unwrap());
    let before = session.draw().unwrap();

    let effect = session.copy_to_clipboard("Grüße 界\n\u{7}").unwrap();
    assert_eq!(
        effect,
        TransportEffect::Unavailable(EffectUnavailable::Disabled)
    );
    assert!(!effect.emitted());
    assert_eq!(session.clipboard().unwrap(), Some("Grüße 界\n\u{7}"));

    session.set_clipboard_export(true).unwrap();
    assert!(session.clipboard_export().unwrap());
    assert_eq!(
        session.copy_to_clipboard("界").unwrap(),
        TransportEffect::Unavailable(EffectUnavailable::Headless)
    );
    assert_eq!(session.clipboard().unwrap(), Some("界"));
    assert_eq!(
        session.bell().unwrap(),
        TransportEffect::Unavailable(EffectUnavailable::Headless)
    );
    let capabilities = session.transport_capabilities().unwrap();
    assert!(!capabilities.clipboard_export && !capabilities.bell);

    // An empty copy clears the content without removing the value.
    session.copy_to_clipboard("").unwrap();
    assert_eq!(session.clipboard().unwrap(), Some(""));

    // Effects never alter the frame, focus or editor state.
    assert_eq!(session.draw().unwrap(), before);
    assert_eq!(session.focused_key(), Some(2));
    assert_eq!(session.widget_value(2).unwrap().value(), "ab");
    assert!(session.poll_widget().unwrap().is_none());
}

#[test]
fn closed_sessions_reject_effects() {
    let mut session = session();
    session.close().unwrap();
    assert!(matches!(session.copy_to_clipboard("x"), Err(Error::Closed)));
    assert!(matches!(session.bell(), Err(Error::Closed)));
    assert!(matches!(
        session.set_clipboard_export(true),
        Err(Error::Closed)
    ));
    assert!(matches!(session.clipboard_export(), Err(Error::Closed)));
}

#[test]
fn headless_sessions_cannot_suspend_into_a_transport() {
    let mut session = session();
    assert!(matches!(
        session.suspend_terminal(),
        Err(Error::UnsupportedOperation(_))
    ));
    assert_eq!(
        session.bell().unwrap(),
        TransportEffect::Unavailable(EffectUnavailable::Headless)
    );
}

#[test]
fn document_operations_report_effects_and_reject_malformed_requests() {
    let mut session = session();
    let execute = |session: &mut Session, request: &str| document::execute(session, request);
    assert_eq!(
        execute(
            &mut session,
            r#"{"op":"set_clipboard_export","enabled":true}"#
        )
        .unwrap(),
        serde_json::Value::Null
    );
    assert_eq!(
        execute(&mut session, r#"{"op":"clipboard_export"}"#).unwrap(),
        serde_json::json!({"enabled": true})
    );
    assert_eq!(
        execute(&mut session, r#"{"op":"copy_to_clipboard","text":"x"}"#).unwrap(),
        serde_json::json!({"effect": "unavailable", "reason": "headless"})
    );
    assert_eq!(
        execute(&mut session, r#"{"op":"bell"}"#).unwrap(),
        serde_json::json!({"effect": "unavailable", "reason": "headless"})
    );
    for malformed in [
        r#"{"op":"copy_to_clipboard"}"#,
        r#"{"op":"copy_to_clipboard","text":null}"#,
        r#"{"op":"copy_to_clipboard","text":"x","target":"primary"}"#,
        r#"{"op":"set_clipboard_export"}"#,
        r#"{"op":"set_clipboard_export","enabled":"yes"}"#,
    ] {
        assert!(execute(&mut session, malformed).is_err(), "{malformed}");
    }
    assert_eq!(session.clipboard().unwrap(), Some("x"));
}
