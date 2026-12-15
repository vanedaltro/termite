use std::time::Duration;

use termite::{
    BindingScope, Error, Event, InteractionInput, KeyBinding, KeyPhase, KeySymbol, LoadingCover,
    Modifiers, Node, Overlay, OverlayKind, PointerButton, PointerKind, Rect, RichText, Session,
    Shortcut, Size, Style, Theme, ViewError,
};

fn screen() -> Node {
    Node::column(
        1,
        vec![
            Node::scroll(
                2,
                Size::new(20, 6),
                0,
                0,
                Node::column(
                    3,
                    vec![Node::button(4, "Inside", 1), Node::button(5, "Second", 2)],
                ),
            ),
            Node::button(9, "Outside", 3),
        ],
    )
}

fn session() -> Session {
    let mut session = Session::headless(Size::new(20, 8), Theme::default()).unwrap();
    session.set_stylesheet("scroll { height: 3; }").unwrap();
    session.submit(screen()).unwrap();
    session.focus(4).unwrap();
    session
}

fn dispatch(session: &mut Session, input: InteractionInput) -> termite::RoutedInput {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap()
}

fn press(column: u16, row: u16, pointer: PointerKind) -> InteractionInput {
    InteractionInput::Pointer {
        column,
        row,
        pointer,
        modifiers: Modifiers::default(),
    }
}

fn row_text(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol().to_owned())
        .collect()
}

#[test]
fn unknown_owners_and_interactive_covers_are_rejected_without_changing_state() {
    let mut session = session();
    assert!(matches!(
        session.set_loading(99, Some(LoadingCover::Indicator)),
        Err(Error::InvalidView(ViewError::UnknownComponent(99)))
    ));
    assert!(matches!(
        session.loading(99),
        Err(Error::InvalidView(ViewError::UnknownComponent(99)))
    ));
    for (cover, rejected) in [
        (
            Node::button(100, "Cancel", 7),
            ViewError::InvalidWidget(100),
        ),
        (
            Node::column(100, vec![Node::label(101, "a"), Node::label(101, "b")]),
            ViewError::DuplicateKey(101),
        ),
        (
            Node::scroll(100, Size::new(4, 4), 0, 0, Node::label(101, "a")),
            ViewError::InvalidWidget(100),
        ),
        (
            Node::column(
                100,
                vec![Node::label(101, "a").with_loading(LoadingCover::Indicator)],
            ),
            ViewError::InvalidWidget(101),
        ),
        (
            Node::label(100, "a").with_text_selection(true),
            ViewError::InvalidWidget(100),
        ),
    ] {
        let result = session.set_loading(2, Some(LoadingCover::Custom(Box::new(cover))));
        assert!(
            matches!(&result, Err(Error::InvalidView(error)) if *error == rejected),
            "{result:?}"
        );
        assert!(!session.loading(2).unwrap());
        assert_eq!(session.focused_key(), Some(4));
    }
    assert!(row_text(&mut session, 0).starts_with("Inside"));
}

#[test]
fn an_invalid_initial_cover_rejects_the_submitted_scene() {
    let mut session = session();
    let invalid = Node::column(
        1,
        vec![
            Node::label(2, "Replacement").with_loading(LoadingCover::Custom(Box::new(
                Node::button(100, "Retry", 7),
            ))),
        ],
    );
    assert!(matches!(
        session.submit(invalid),
        Err(Error::InvalidView(ViewError::InvalidWidget(100)))
    ));
    assert!(row_text(&mut session, 0).starts_with("Inside"));
    assert!(!session.loading(2).unwrap());
}

#[test]
fn covered_descendants_leave_focus_capture_and_pointer_routing() {
    let mut session = session();
    session.capture_pointer(Some(4)).unwrap();
    assert!(
        session
            .set_loading(2, Some(LoadingCover::Indicator))
            .unwrap()
    );
    assert_eq!(session.focused_key(), Some(9));
    assert!(matches!(session.focus(5), Err(Error::InvalidFocus(5))));
    assert!(matches!(session.focus(2), Err(Error::InvalidFocus(2))));
    // Capture by a covered button was released, so pointer input hits the cover.
    let routed = dispatch(&mut session, press(0, 0, PointerKind::Move));
    assert_eq!(routed.target, None);
    let routed = dispatch(
        &mut session,
        press(1, 3, PointerKind::Down(PointerButton::Left)),
    );
    assert_eq!(routed.target, Some(9));
    // Tab traversal skips the covered subtree.
    let tab = InteractionInput::Key {
        key: KeySymbol::Tab,
        modifiers: Modifiers::default(),
        phase: KeyPhase::Press,
    };
    dispatch(&mut session, tab.clone());
    assert_eq!(session.focused_key(), Some(9));
    // Clearing does not move focus back, and traversal reaches the subtree again.
    assert!(session.set_loading(2, None).unwrap());
    assert_eq!(session.focused_key(), Some(9));
    dispatch(&mut session, tab);
    assert_eq!(session.focused_key(), Some(4));
}

#[test]
fn application_bindings_stay_available_while_everything_is_covered() {
    let mut session = session();
    let shortcut = Shortcut {
        key: KeySymbol::Escape,
        modifiers: Modifiers::default(),
    };
    session
        .bind_key(
            BindingScope::Screen,
            KeyBinding {
                shortcut: shortcut.clone(),
                action: 40,
                priority: 1,
                label: "Cancel".into(),
                repeat: false,
                id: None,
            },
        )
        .unwrap();
    assert!(
        session
            .set_loading(1, Some(LoadingCover::Indicator))
            .unwrap()
    );
    assert_eq!(session.focused_key(), None);
    let routed = dispatch(
        &mut session,
        InteractionInput::Key {
            key: shortcut.key,
            modifiers: shortcut.modifiers,
            phase: KeyPhase::Press,
        },
    );
    assert_eq!(routed.outcome, Event::Action(40));
}

#[test]
fn covers_belong_to_the_mounted_generation() {
    let mut session = session();
    assert!(
        session
            .set_loading(2, Some(LoadingCover::Indicator))
            .unwrap()
    );
    assert!(
        !session
            .set_loading(2, Some(LoadingCover::Indicator))
            .unwrap()
    );
    // Removing the owner drops its cover; remounting the key starts clear.
    session
        .submit(Node::column(1, vec![Node::button(9, "Outside", 3)]))
        .unwrap();
    session.submit(screen()).unwrap();
    assert!(!session.loading(2).unwrap());
    assert!(row_text(&mut session, 0).starts_with("Inside"));
    // A node's initial state applies to each new generation only.
    let initial = || {
        Node::column(
            1,
            vec![
                Node::label(2, "Fresh")
                    .with_loading(LoadingCover::Custom(Box::new(Node::label(100, "Wait")))),
                Node::button(9, "Outside", 3),
            ],
        )
    };
    session.submit(initial()).unwrap();
    assert!(session.loading(2).unwrap());
    assert!(row_text(&mut session, 0).starts_with("Wait"));
    assert!(session.set_loading(2, None).unwrap());
    session.submit(initial()).unwrap();
    assert!(!session.loading(2).unwrap());
    assert!(row_text(&mut session, 0).starts_with("Fresh"));
}

#[test]
fn custom_covers_lay_out_wide_glyphs_within_the_owner_rectangle() {
    let mut session = Session::headless(Size::new(8, 2), Theme::default()).unwrap();
    session.set_stylesheet("#owner { width: 5; }").unwrap();
    session
        .submit(Node::row(
            1,
            vec![
                Node::label(2, "abcdefgh").with_id("owner"),
                Node::label(3, "xyz"),
            ],
        ))
        .unwrap();
    session
        .set_loading(
            2,
            Some(LoadingCover::Custom(Box::new(Node::label(100, "表格表")))),
        )
        .unwrap();
    let frame = session.draw().unwrap();
    let symbols: Vec<_> = (0..8)
        .map(|column| frame.cell(column, 0).unwrap().symbol().to_owned())
        .collect();
    assert_eq!(symbols[..5], ["表", "", "格", "", " "]);
    assert_eq!(symbols[5], "x");
}

#[test]
fn popovers_of_covered_components_consume_pointer_input() {
    let mut session = session();
    session
        .show_overlay(Overlay {
            id: 1,
            kind: OverlayKind::Popover,
            bounds: Rect::new(10, 4, 6, 1),
            text: "menu".into(),
            style: Style::default(),
            owner: Some(4),
        })
        .unwrap();
    let routed = dispatch(
        &mut session,
        press(11, 4, PointerKind::Down(PointerButton::Left)),
    );
    assert_eq!(routed.target, Some(4));
    dispatch(
        &mut session,
        press(11, 4, PointerKind::Up(PointerButton::Left)),
    );
    assert!(
        session
            .set_loading(2, Some(LoadingCover::Indicator))
            .unwrap()
    );
    for pointer in [
        PointerKind::Move,
        PointerKind::Down(PointerButton::Left),
        PointerKind::Up(PointerButton::Left),
    ] {
        let routed = dispatch(&mut session, press(11, 4, pointer));
        assert_eq!(routed.target, None, "{pointer:?}");
        assert_ne!(routed.outcome, Event::Action(1), "{pointer:?}");
    }
    // The popover reaches its owner again once the cover clears.
    assert!(session.set_loading(2, None).unwrap());
    let routed = dispatch(
        &mut session,
        press(11, 4, PointerKind::Down(PointerButton::Left)),
    );
    assert_eq!(routed.target, Some(4));
}

#[test]
fn a_cover_clears_hover_and_the_tooltip_of_a_covered_component() {
    let mut session = session();
    session
        .set_stylesheet("scroll { height: 3; } #inside:hover { text-style: bold; }")
        .unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::scroll(
                    2,
                    Size::new(20, 6),
                    0,
                    0,
                    Node::column(
                        3,
                        vec![
                            Node::button(4, "Inside", 1)
                                .with_id("inside")
                                .with_tooltip(RichText::plain("Hint")),
                            Node::button(5, "Second", 2),
                        ],
                    ),
                ),
                Node::button(9, "Outside", 3),
            ],
        ))
        .unwrap();
    dispatch(&mut session, press(1, 0, PointerKind::Move));
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert!(session.tooltip().unwrap().unwrap().visible);
    let frame = session.draw().unwrap();
    assert!(frame.cell(1, 0).unwrap().style().bold);
    assert!(
        session
            .set_loading(2, Some(LoadingCover::Indicator))
            .unwrap()
    );
    assert_eq!(session.tooltip().unwrap(), None);
    // Without another pointer move, clearing the cover shows no stale hover.
    assert!(session.set_loading(2, None).unwrap());
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(session.tooltip().unwrap(), None);
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(1, 0).unwrap().symbol(), "n");
    assert!(!frame.cell(1, 0).unwrap().style().bold);
}

/// A bordered inner scroll region inside a three-row outer scroll region.
fn nested_scrolls(session: &mut Session) {
    session
        .set_stylesheet("#outer { height: 3; } #inner { height: 4; border: solid; }")
        .unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::scroll(
                    2,
                    Size::new(16, 8),
                    0,
                    0,
                    Node::column(
                        3,
                        vec![
                            Node::label(4, "top"),
                            Node::scroll(
                                20,
                                Size::new(12, 6),
                                0,
                                0,
                                Node::column(
                                    21,
                                    vec![Node::button(22, "a", 1), Node::button(23, "b", 2)],
                                ),
                            )
                            .with_id("inner"),
                            Node::label(5, "tail"),
                            Node::label(6, "end"),
                        ],
                    ),
                )
                .with_id("outer"),
                Node::button(9, "Outside", 3),
            ],
        ))
        .unwrap();
}

#[test]
fn covers_clip_and_center_within_scrolled_ancestors() {
    let mut session = Session::headless(Size::new(16, 5), Theme::default()).unwrap();
    session.set_reduced_motion(true).unwrap();
    nested_scrolls(&mut session);
    session
        .set_loading(20, Some(LoadingCover::Indicator))
        .unwrap();
    // The cover takes the inner region's box as clipped by the outer region,
    // border included, and centers its label in the visible part.
    for (y, rows) in [
        (
            0,
            ["top             ", "   Loading...   ", "                "],
        ),
        (
            2,
            ["                ", "   Loading...   ", "                "],
        ),
        (
            4,
            ["   Loading...   ", "tail            ", "end             "],
        ),
    ] {
        session.scroll_to(2, 0, y).unwrap();
        for (row, text) in rows.iter().enumerate() {
            assert_eq!(row_text(&mut session, row as u16), *text, "y={y}");
        }
        assert_eq!(row_text(&mut session, 3), "Outside         ");
    }
    // Input over the clipped cover reaches neither the covered buttons nor
    // the inner region, while the visible rows beside it stay reachable.
    session.scroll_to(2, 0, 2).unwrap();
    session.draw().unwrap();
    for row in 0..3 {
        let routed = dispatch(
            &mut session,
            press(3, row, PointerKind::Down(PointerButton::Left)),
        );
        assert_eq!(routed.target, None, "row {row}");
        dispatch(
            &mut session,
            press(3, row, PointerKind::Up(PointerButton::Left)),
        );
    }
    dispatch(&mut session, press(3, 1, PointerKind::Wheel { x: 0, y: 1 }));
    assert_eq!(session.scroll_state(20).unwrap().y, 0);
    assert_eq!(session.scroll_state(2).unwrap().y, 2);
    assert!(matches!(session.focus(22), Err(Error::InvalidFocus(22))));
    assert!(matches!(session.focus(20), Err(Error::InvalidFocus(20))));
    session.scroll_to(2, 0, 4).unwrap();
    session.draw().unwrap();
    let routed = dispatch(
        &mut session,
        press(0, 1, PointerKind::Down(PointerButton::Left)),
    );
    assert_ne!(routed.target, None);
    assert_ne!(routed.target, Some(20));
}
