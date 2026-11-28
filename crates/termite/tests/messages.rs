use serde_json::json;
use termite::{BindingScope, Error, Message, MessageControl, Node, Session, Size, Theme};

#[test]
fn stale_acknowledgement_and_reused_keys_cannot_dispatch_handlers() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::row(2, vec![Node::button(3, "Target", 3)])],
        ))
        .unwrap();
    for (owner, action) in [(1, 10), (2, 20), (3, 30)] {
        session.bind_message(owner, "select", action).unwrap();
    }
    session
        .bind_named_action(BindingScope::Global, "commit", 50)
        .unwrap();
    let message = Message {
        name: "select".into(),
        payload: json!({"key": 3, "tag": "界"}),
        bubbles: true,
        default_action: Some("commit".into()),
    };
    let first = session
        .begin_message(None, message.clone())
        .unwrap()
        .unwrap();
    assert_eq!((first.sequence, first.action), (1, 30));
    let second = session
        .advance_message(first.ticket, first.sequence, MessageControl::default())
        .unwrap()
        .unwrap();
    assert_eq!((second.sequence, second.action), (2, 20));
    assert!(matches!(
        session.advance_message(first.ticket, first.sequence, MessageControl::default()),
        Err(Error::InvalidCommand)
    ));
    let third = session
        .advance_message(second.ticket, second.sequence, MessageControl::default())
        .unwrap()
        .unwrap();
    assert_eq!((third.sequence, third.action), (3, 10));

    let nested = session.begin_message(None, message).unwrap().unwrap();
    assert_ne!(nested.ticket, first.ticket);
    session
        .submit(Node::column(1, vec![Node::label(3, "Replacement")]))
        .unwrap();
    for stale in [third, nested] {
        assert!(
            session
                .advance_message(stale.ticket, stale.sequence, MessageControl::default())
                .unwrap()
                .is_none()
        );
    }
}
