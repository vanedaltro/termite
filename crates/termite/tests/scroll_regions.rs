use termite::{InteractionInput, Node, Session, Size, Theme};

#[test]
fn programmatic_reveal_adjusts_nested_regions_from_inner_to_outer() {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session
        .submit(Node::scroll(
            1,
            Size::new(8, 8),
            0,
            0,
            Node::column(
                2,
                vec![
                    Node::button(3, "First", 1),
                    Node::label(4, "A"),
                    Node::label(5, "B"),
                    Node::label(6, "C"),
                    Node::scroll(
                        7,
                        Size::new(8, 4),
                        0,
                        0,
                        Node::column(
                            8,
                            vec![
                                Node::label(9, "One"),
                                Node::label(10, "Two"),
                                Node::label(11, "Three"),
                                Node::button(12, "Target", 2),
                            ],
                        ),
                    ),
                ],
            ),
        ))
        .unwrap();
    assert!(
        !session
            .draw()
            .unwrap()
            .geometry()
            .iter()
            .any(|node| node.key == 12)
    );
    assert!(session.reveal_component(12).unwrap());
    assert_eq!(session.scroll_state(7).unwrap().y, 3);
    assert_eq!(session.scroll_state(1).unwrap().y, 2);
    assert_eq!(session.draw().unwrap().cell(0, 2).unwrap().symbol(), "T");
    assert!(!session.reveal_component(12).unwrap());
}

#[test]
fn automatic_scrollbars_share_gutters_without_consuming_the_last_content_cell() {
    use termite::{ScrollbarAxis, ScrollbarVisibility, Scrollbars};

    let auto = ScrollbarAxis {
        visibility: ScrollbarVisibility::Auto,
        thickness: 2,
    };
    let mut session = Session::headless(Size::new(8, 6), Theme::default()).unwrap();
    session
        .submit(Node::scroll_with_scrollbars(
            1,
            Size::new(8, 8),
            0,
            0,
            Node::label(2, "Content"),
            Scrollbars {
                horizontal: auto,
                vertical: auto,
                ..Scrollbars::default()
            },
        ))
        .unwrap();
    let state = session.scroll_state(1).unwrap();
    assert_eq!(
        (state.columns, state.rows, state.max_x, state.max_y),
        (6, 4, 2, 4)
    );

    session
        .inject_interaction(InteractionInput::Resize {
            columns: 1,
            rows: 1,
        })
        .unwrap();
    session
        .poll_interaction(std::time::Duration::ZERO)
        .map(outcome)
        .unwrap();
    let state = session.scroll_state(1).unwrap();
    assert_eq!((state.columns, state.rows), (1, 1));
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), "C");
}

#[test]
fn replacing_the_scroll_region_releases_its_drag_capture() {
    use termite::{
        InteractionInput, Modifiers, PointerButton, PointerKind, ScrollbarAxis,
        ScrollbarVisibility, Scrollbars,
    };

    let mut session = Session::headless(Size::new(8, 5), Theme::default()).unwrap();
    session
        .submit(Node::scroll_with_scrollbars(
            1,
            Size::new(8, 8),
            0,
            0,
            Node::label(2, "Content"),
            Scrollbars {
                vertical: ScrollbarAxis {
                    visibility: ScrollbarVisibility::Always,
                    thickness: 1,
                },
                ..Scrollbars::default()
            },
        ))
        .unwrap();
    let dispatch = |session: &mut Session, column, row, pointer| {
        session
            .inject_interaction(InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers: Modifiers::default(),
            })
            .unwrap();
        session
            .poll_interaction(std::time::Duration::ZERO)
            .unwrap()
            .unwrap()
            .target
    };
    assert_eq!(
        dispatch(&mut session, 7, 0, PointerKind::Down(PointerButton::Left)),
        Some(1)
    );
    assert_eq!(
        dispatch(&mut session, 20, 20, PointerKind::Drag(PointerButton::Left)),
        Some(1)
    );
    assert_eq!(session.scroll_state(1).unwrap().y, 3);
    session.submit(Node::label(1, "Replacement")).unwrap();
    assert_eq!(
        dispatch(&mut session, 20, 20, PointerKind::Drag(PointerButton::Left)),
        None
    );
}

fn motion_scene(session: &mut Session) {
    session
        .submit(Node::scroll(
            1,
            Size::new(8, 20),
            0,
            0,
            Node::column(
                2,
                (0..20)
                    .map(|row| Node::label(10 + row, format!("R{row:02}")))
                    .collect(),
            ),
        ))
        .unwrap();
}

#[test]
fn aligned_reveal_rejects_unknown_targets_and_invalid_motion_without_moving() {
    use termite::{Error, RevealAlignment, RevealPlacement, ScrollMotion, ScrollOptions};

    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    motion_scene(&mut session);
    let center = RevealAlignment::uniform(RevealPlacement::Center);
    assert!(matches!(
        session.reveal_component_with(99, center, ScrollOptions::default()),
        Err(Error::InvalidView(_))
    ));
    for speed in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let options = ScrollOptions::default().with_motion(ScrollMotion::speed(speed));
        assert!(matches!(
            session.reveal_component_with(20, center, options),
            Err(Error::InvalidMotion)
        ));
        assert!(matches!(
            session.scroll_to_with(1, None, Some(9), options),
            Err(Error::InvalidMotion)
        ));
        assert!(matches!(
            session.scroll_by(1, None, Some(9), options),
            Err(Error::InvalidMotion)
        ));
    }
    assert!(matches!(
        session.scroll_by(2, None, Some(1), ScrollOptions::default()),
        Err(Error::InvalidView(_))
    ));
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
    assert_eq!(session.poll_runtime().unwrap(), None);

    // Center and start alignment, with the nearest default preserved.
    assert!(
        session
            .reveal_component_with(20, center, ScrollOptions::default())
            .unwrap()
    );
    assert_eq!(session.scroll_state(1).unwrap().y, 9);
    let start = RevealAlignment::NEAREST.with_y(RevealPlacement::Start);
    assert!(
        session
            .reveal_component_with(20, start, ScrollOptions::default())
            .unwrap()
    );
    assert_eq!(session.scroll_state(1).unwrap().y, 10);
    session.scroll_to(1, 0, 0).unwrap();
    assert!(session.reveal_component(20).unwrap());
    assert_eq!(session.scroll_state(1).unwrap().y, 7);
}

#[test]
fn animated_scroll_samples_the_session_clock_and_completes_once() {
    use std::time::Duration;
    use termite::{Easing, RuntimeEvent, ScrollMotion, ScrollOptions};

    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    motion_scene(&mut session);
    let motion = ScrollMotion::duration(Duration::from_millis(400))
        .with_easing(Easing::Linear)
        .with_action(7);
    let animated = ScrollOptions::default().with_motion(motion);
    session.scroll_to_with(1, None, Some(16), animated).unwrap();
    session.advance_clock(Duration::from_millis(100)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 4);
    assert_eq!(session.draw().unwrap().cell(2, 0).unwrap().symbol(), "4");
    assert_eq!(session.poll_runtime().unwrap(), None);
    session.advance_clock(Duration::from_millis(300)).unwrap();
    // Completion is available without drawing.
    assert!(matches!(
        session.poll_runtime().unwrap(),
        Some(RuntimeEvent::ScrollComplete { owner, action: 7 }) if owner.key == 1
    ));
    assert_eq!(session.poll_runtime().unwrap(), None);
    assert_eq!(session.scroll_state(1).unwrap().y, 16);

    // An immediate scroll supersedes motion and discards its completion.
    session.scroll_by(1, None, Some(-16), animated).unwrap();
    session.advance_clock(Duration::from_millis(100)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 12);
    session.scroll_to(1, 0, 5).unwrap();
    session.advance_clock(Duration::from_millis(400)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 5);
    assert_eq!(session.poll_runtime().unwrap(), None);
}

#[test]
fn scroll_motion_pauses_on_an_inactive_screen_and_resumes_after_pop() {
    use std::time::Duration;
    use termite::{RuntimeEvent, ScreenKind, ScrollMotion, ScrollOptions};

    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    motion_scene(&mut session);
    let motion = ScrollMotion::duration(Duration::from_millis(400)).with_action(3);
    session
        .scroll_to_with(
            1,
            None,
            Some(8),
            ScrollOptions::default().with_motion(motion),
        )
        .unwrap();
    session.advance_clock(Duration::from_millis(100)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 2);
    session
        .push_screen("other", ScreenKind::Screen, Node::label(1, "Other"))
        .unwrap();
    session.advance_clock(Duration::from_millis(100)).unwrap();
    assert_eq!(session.poll_runtime().unwrap(), None);
    session.pop_screen(None).unwrap();
    session.advance_clock(Duration::from_millis(200)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 8);
    assert!(matches!(
        session.poll_runtime().unwrap(),
        Some(RuntimeEvent::ScrollComplete { action: 3, .. })
    ));
}

#[test]
fn scroll_motion_document_fields_reject_unknown_values() {
    use termite::document;

    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    motion_scene(&mut session);
    for request in [
        r#"{"op":"reveal_component","key":20,"align":{"y":"middle"}}"#,
        r#"{"op":"reveal_component","key":20,"align":{"z":"center"}}"#,
        r#"{"op":"scroll_to","key":1,"y":4,"motion":{"timing":{"millis":10},"delay_ms":5}}"#,
        r#"{"op":"scroll_by","key":1,"y":4,"motion":{"timing":{"speed":0}}}"#,
        r#"{"op":"scroll_by","key":1,"y":4,"motion":{"easing":"linear"}}"#,
    ] {
        assert!(
            document::execute(&mut session, request).is_err(),
            "{request}"
        );
    }
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
