use std::time::Duration;

use termite::{
    BindingScope, Error, Event, InputModes, InteractionInput, KeyBinding, KeyPhase, KeySymbol,
    Modifiers, Node, PointerBoundary, PointerButton, PointerKind, RoutedInput, Session, Shortcut,
    Size, Theme,
};

fn view() -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "editor"),
            Node::row(
                3,
                vec![
                    Node::button(4, "disabled", 4).disabled(),
                    Node::button(5, "commands", 5),
                ],
            ),
        ],
    )
}

fn setup() -> Session {
    let mut session = Session::headless(Size::new(32, 10), Theme::default()).unwrap();
    session.submit(view()).unwrap();
    session.set_text_recipient(2, true).unwrap();
    session.focus(2).unwrap();
    session
}

fn dispatch(session: &mut Session, input: InteractionInput) -> RoutedInput {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap()
}

fn pointer(pointer: PointerKind) -> InteractionInput {
    InteractionInput::Pointer {
        column: 1,
        row: 0,
        pointer,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn pointer_capture_and_paste_have_independent_targets() {
    let mut session = setup();
    session.capture_pointer(Some(5)).unwrap();

    for report in [
        pointer(PointerKind::Drag(PointerButton::Left)),
        pointer(PointerKind::Wheel { x: 1, y: 0 }),
        pointer(PointerKind::Wheel { x: 0, y: -1 }),
    ] {
        let event = dispatch(&mut session, report.clone());
        assert_eq!(event.input, report);
        assert_eq!(event.target, Some(5));
        assert_eq!(event.outcome, Event::Targeted(5));
    }

    let paste = InteractionInput::Paste {
        text: "alpha\nβ\tend".into(),
    };
    let received = dispatch(&mut session, paste.clone());
    assert_eq!(received.target, Some(2));
    assert_eq!(received.input, paste);
    assert!(session.poll_interaction(Duration::ZERO).unwrap().is_none());

    session.capture_pointer(None).unwrap();
    assert_eq!(
        dispatch(&mut session, pointer(PointerKind::Move)).target,
        Some(2)
    );

    session.capture_pointer(Some(5)).unwrap();
    session.submit(Node::label(2, "editor")).unwrap();
    assert_eq!(
        dispatch(&mut session, pointer(PointerKind::Move)).target,
        Some(2)
    );
}

#[test]
fn pointer_boundaries_follow_hit_regions_and_mount_generations() {
    let mut session = setup();
    let editor = session.component(2).unwrap().id;
    let commands = session.component(5).unwrap().id;
    let move_to = |session: &mut Session, column, row| {
        assert!(
            session
                .inject_interaction(InteractionInput::Pointer {
                    column,
                    row,
                    pointer: PointerKind::Move,
                    modifiers: Modifiers::default(),
                })
                .unwrap()
        );
        session
            .poll_interaction_with_pointer_boundaries(Duration::ZERO)
            .unwrap()
            .unwrap()
    };
    let (input, events) = move_to(&mut session, 1, 0);
    assert_eq!(input.target, Some(2));
    assert_eq!(events, [PointerBoundary::Enter { component: editor }]);
    assert!(move_to(&mut session, 2, 0).1.is_empty());

    session.capture_pointer(Some(2)).unwrap();
    let (input, events) = move_to(&mut session, 20, 1);
    assert_eq!(input.target, Some(2));
    assert!(events.is_empty());
    session.capture_pointer(None).unwrap();
    let (input, events) = move_to(&mut session, 20, 1);
    assert_eq!(input.target, Some(5));
    assert_eq!(
        events,
        [
            PointerBoundary::Leave { component: editor },
            PointerBoundary::Enter {
                component: commands
            },
        ]
    );
    assert_eq!(
        move_to(&mut session, 32, 0).1,
        [PointerBoundary::Leave {
            component: commands
        }]
    );

    assert_eq!(
        move_to(&mut session, 1, 0).1,
        [PointerBoundary::Enter { component: editor }]
    );
    session.submit(Node::button(2, "replace", 6)).unwrap();
    let replacement = session.component(2).unwrap().id;
    assert_ne!(replacement, editor);
    assert_eq!(
        move_to(&mut session, 1, 0).1,
        [PointerBoundary::Enter {
            component: replacement
        }]
    );
}

#[test]
fn priority_hints_and_key_phases_match_dispatch() {
    let mut session = setup();
    let shortcut = Shortcut {
        key: KeySymbol::Character('k'),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    };
    let binding = |action, priority, label: &str, repeat| KeyBinding {
        shortcut: shortcut.clone(),
        action,
        priority,
        label: label.into(),
        repeat,
    };
    session
        .bind_key(BindingScope::Component(2), binding(10, 1, "Editor", true))
        .unwrap();
    session
        .bind_key(BindingScope::Screen, binding(20, 2, "Commands", false))
        .unwrap();

    let key_event = |phase| InteractionInput::Key {
        key: shortcut.key.clone(),
        modifiers: shortcut.modifiers,
        phase,
    };
    assert_eq!(
        session.key_hints().unwrap(),
        [binding(20, 2, "Commands", false)]
    );
    assert_eq!(
        dispatch(&mut session, key_event(KeyPhase::Press)).outcome,
        Event::Action(20)
    );
    assert_eq!(
        dispatch(&mut session, key_event(KeyPhase::Repeat)).outcome,
        Event::Updated
    );
    assert_eq!(
        dispatch(&mut session, key_event(KeyPhase::Release)).outcome,
        Event::Updated
    );
    session
        .bind_key(BindingScope::Component(2), binding(10, 2, "Editor", true))
        .unwrap();
    assert_eq!(
        dispatch(&mut session, key_event(KeyPhase::Repeat)).outcome,
        Event::Action(10)
    );
    assert!(matches!(session.focus(4), Err(Error::InvalidFocus(4))));

    for (input, expected) in [(termite::Input::Tab, 5), (termite::Input::BackTab, 2)] {
        session.inject(input).unwrap();
        session.poll_interaction(Duration::ZERO).unwrap();
        assert_eq!(session.focused_key(), Some(expected));
    }
}

#[test]
fn limited_transport_ignores_only_optional_reports() {
    let mut session = setup();
    session
        .set_headless_input_modes(InputModes::default())
        .unwrap();
    assert_eq!(session.input_modes().unwrap(), InputModes::default());
    assert!(
        !session
            .inject_interaction(pointer(PointerKind::Move))
            .unwrap()
    );
    assert!(
        !session
            .inject_interaction(InteractionInput::Paste {
                text: "ignored".into()
            })
            .unwrap()
    );
    assert!(
        !session
            .inject_interaction(InteractionInput::Key {
                key: KeySymbol::Tab,
                phase: KeyPhase::Release,
                modifiers: Modifiers::default(),
            })
            .unwrap()
    );
    let tab = termite::Input::Tab.into();
    dispatch(&mut session, tab);
    assert_eq!(session.focused_key(), Some(5));
}
