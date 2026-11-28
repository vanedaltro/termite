use termite::{Node, Session, Size, Theme};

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
    assert_eq!(session.draw().unwrap().cell(0, 2).unwrap().symbol, "T");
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
        .inject(termite::Input::Resize(Size::new(1, 1)))
        .unwrap();
    session.poll(std::time::Duration::ZERO).unwrap();
    let state = session.scroll_state(1).unwrap();
    assert_eq!((state.columns, state.rows), (1, 1));
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol, "C");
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
