use std::time::Duration;

use serde_json::json;
use termite::{
    BindingScope, ComponentId, Error, Event, InteractionInput, KeyBinding, KeyPhase, KeySymbol,
    Modifiers, Node, PointerButton, PointerKind, Rect, ScreenKind, Session, Shortcut, Size,
    TextSelection, TextSelectionPoint, Theme, document,
};

fn session() -> Session {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::column(
                    10,
                    vec![
                        Node::label(2, "hello world").with_text_selection(true),
                        Node::label(3, "second line").with_text_selection(true),
                    ],
                ),
                Node::label(4, "below").with_text_selection(true),
            ],
        ))
        .unwrap();
    session
}

fn pointer(session: &mut Session, column: u16, row: u16, pointer: PointerKind) -> Event {
    assert!(
        session
            .inject_interaction(InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers: Modifiers::default(),
            })
            .unwrap()
    );
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .outcome
}

fn clicks(session: &mut Session, column: u16, row: u16, count: usize) {
    for _ in 0..count {
        pointer(session, column, row, PointerKind::Down(PointerButton::Left));
        pointer(session, column, row, PointerKind::Up(PointerButton::Left));
    }
}

fn ctrl_c(session: &mut Session) -> Event {
    assert!(
        session
            .inject_interaction(InteractionInput::Key {
                key: KeySymbol::Character('c'),
                phase: KeyPhase::Press,
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            })
            .unwrap()
    );
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .outcome
}

fn selected_text(session: &mut Session) -> Option<String> {
    session
        .text_selection()
        .unwrap()
        .map(|selection| selection.text)
}

#[test]
fn rust_api_selects_by_click_count_and_copies_on_ctrl_c() {
    let mut session = session();
    assert!(!session.screen_selection().unwrap());
    session.set_screen_selection(true).unwrap();
    assert!(session.screen_selection().unwrap());

    clicks(&mut session, 3, 1, 2);
    assert_eq!(
        session.text_selection().unwrap(),
        Some(TextSelection {
            start: TextSelectionPoint {
                component: ComponentId {
                    key: 3,
                    generation: 4,
                },
                offset: 0,
            },
            end: TextSelectionPoint {
                component: ComponentId {
                    key: 3,
                    generation: 4,
                },
                offset: 11,
            },
            text: "second line".into(),
        })
    );
    clicks(&mut session, 3, 1, 1);
    assert_eq!(
        selected_text(&mut session).as_deref(),
        Some("hello world\nsecond line")
    );
    assert!(matches!(ctrl_c(&mut session), Event::Updated));
    assert_eq!(
        session.clipboard().unwrap(),
        Some("hello world\nsecond line")
    );
}

#[test]
fn triple_click_on_a_root_label_selects_only_that_label() {
    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    session
        .submit(Node::label(1, "only root").with_text_selection(true))
        .unwrap();
    session.set_screen_selection(true).unwrap();
    clicks(&mut session, 1, 0, 3);
    assert_eq!(selected_text(&mut session).as_deref(), Some("only root"));
}

#[test]
fn an_application_ctrl_c_binding_takes_precedence_over_copy() {
    let mut session = session();
    session.set_screen_selection(true).unwrap();
    session
        .bind_key(
            BindingScope::Global,
            KeyBinding::new(
                Shortcut {
                    key: KeySymbol::Character('c'),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
                9,
                "Mine",
            ),
        )
        .unwrap();
    clicks(&mut session, 1, 0, 2);
    assert_eq!(selected_text(&mut session).as_deref(), Some("hello world"));
    assert!(matches!(ctrl_c(&mut session), Event::Action(9)));
    assert_eq!(session.clipboard().unwrap(), None);
}

#[test]
fn chains_are_interrupted_by_drags_and_expired_intervals() {
    let mut session = session();
    session.set_screen_selection(true).unwrap();
    session
        .set_click_interval(Duration::from_millis(100))
        .unwrap();
    clicks(&mut session, 1, 0, 1);
    session.advance_clock(Duration::from_millis(101)).unwrap();
    clicks(&mut session, 1, 0, 1);
    assert_eq!(selected_text(&mut session), None);

    // A drag that returns to the press cell ends its chain without a click.
    session.advance_clock(Duration::from_millis(200)).unwrap();
    pointer(&mut session, 1, 0, PointerKind::Down(PointerButton::Left));
    pointer(&mut session, 4, 0, PointerKind::Drag(PointerButton::Left));
    pointer(&mut session, 1, 0, PointerKind::Drag(PointerButton::Left));
    pointer(&mut session, 1, 0, PointerKind::Up(PointerButton::Left));
    clicks(&mut session, 1, 0, 1);
    assert_eq!(selected_text(&mut session), None);
}

#[test]
fn a_modal_screen_selects_its_own_text_and_restores_the_covered_one() {
    let mut session = session();
    session.set_screen_selection(true).unwrap();
    clicks(&mut session, 1, 2, 2);
    assert_eq!(selected_text(&mut session).as_deref(), Some("below"));
    session
        .push_screen(
            "dialog",
            ScreenKind::Modal {
                bounds: Rect::new(0, 0, 16, 4),
            },
            Node::column(
                20,
                vec![
                    Node::label(21, "modal one").with_text_selection(true),
                    Node::label(22, "modal two").with_text_selection(true),
                ],
            ),
        )
        .unwrap();
    assert_eq!(selected_text(&mut session), None);
    assert!(matches!(ctrl_c(&mut session), Event::Quit));
    session.advance_clock(Duration::from_secs(1)).unwrap();
    clicks(&mut session, 1, 0, 3);
    assert_eq!(
        selected_text(&mut session).as_deref(),
        Some("modal one\nmodal two")
    );
    session.pop_screen(None).unwrap();
    assert_eq!(selected_text(&mut session).as_deref(), Some("below"));
}

#[test]
fn closed_sessions_and_malformed_requests_are_rejected() {
    let mut session = session();
    let request = |session: &mut Session, value: serde_json::Value| {
        document::execute(session, &value.to_string())
    };
    assert_eq!(
        request(
            &mut session,
            json!({"op": "set_screen_selection", "enabled": true})
        )
        .unwrap(),
        json!({"screen_selection": true})
    );
    assert_eq!(
        request(&mut session, json!({"op": "screen_selection"})).unwrap(),
        json!(true)
    );
    assert!(request(&mut session, json!({"op": "set_screen_selection"})).is_err());
    assert!(
        request(
            &mut session,
            json!({"op": "set_screen_selection", "enabled": "yes"})
        )
        .is_err()
    );
    session.close().unwrap();
    assert!(matches!(
        session.set_screen_selection(true),
        Err(Error::Closed)
    ));
    assert!(matches!(session.screen_selection(), Err(Error::Closed)));
}
