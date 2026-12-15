use std::time::Duration;

use termite::{
    Error, InputModes, InteractionInput, KeyPhase, KeySymbol, Layer, Modifiers, Node,
    PointerButton, PointerKind, RenderedFrame, Session, Size, Split, SplitLength, SplitOrientation,
    SplitPane, Theme, ViewError, WidgetOutcome,
};

fn session(columns: u16, rows: u16) -> Session {
    Session::open(
        termite::SessionOptions::headless(Size::new(columns, rows)).with_input(InputModes::ALL),
        Theme::default(),
    )
    .unwrap()
}

fn row_text(frame: &RenderedFrame, row: u16) -> String {
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol().to_owned())
        .collect()
}

fn bounds(frame: &RenderedFrame, key: u64) -> (i32, i32, u16, u16) {
    let geometry = frame
        .geometry()
        .iter()
        .find(|geometry| geometry.key == key)
        .unwrap_or_else(|| panic!("component {key} is painted"));
    (
        geometry.bounds.x,
        geometry.bounds.y,
        geometry.bounds.width,
        geometry.bounds.height,
    )
}

fn painted(frame: &RenderedFrame, key: u64) -> bool {
    frame.geometry().iter().any(|geometry| geometry.key == key)
}

fn pointer(session: &mut Session, column: u16, row: u16, pointer: PointerKind) -> Option<u64> {
    session
        .inject_interaction(InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .target
}

fn press(session: &mut Session, key: KeySymbol) {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
}

fn resize(session: &mut Session, columns: u16, rows: u16) {
    session
        .inject_interaction(InteractionInput::Resize { columns, rows })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
}

fn drag(session: &mut Session, from: (u16, u16), to: (u16, u16)) {
    let left = PointerButton::Left;
    pointer(session, from.0, from.1, PointerKind::Down(left));
    pointer(session, to.0, to.1, PointerKind::Drag(left));
    pointer(session, to.0, to.1, PointerKind::Up(left));
}

fn resized(session: &mut Session) -> Vec<(Vec<u16>, Vec<bool>)> {
    let mut events = Vec::new();
    while let Some(event) = session.poll_widget().unwrap() {
        if let WidgetOutcome::SplitResized { sizes, collapsed } = event.outcome {
            events.push((sizes, collapsed));
        }
    }
    events
}

fn label(key: u64, text: &str) -> SplitPane {
    SplitPane::new(Node::label(key, text))
}

/// A 30-column horizontal split: a 9-cell left pane, a divider, and the rest.
fn sidebar() -> Node {
    Node::split(
        1,
        Split::horizontal(vec![
            label(2, "Left").with_size(SplitLength::Cells(9)),
            label(3, "Right"),
        ]),
    )
}

#[test]
fn panes_share_space_between_one_cell_dividers() {
    let mut session = session(32, 3);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                label(2, "A").with_size(SplitLength::Cells(6)),
                label(3, "B").with_size(SplitLength::Fraction(0.5)),
                label(4, "C"),
            ]),
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    // 32 columns less two dividers leaves 30: 6 cells, half (15), and the rest (9).
    assert_eq!(bounds(&frame, 2), (0, 0, 6, 3));
    assert_eq!(bounds(&frame, 3), (7, 0, 15, 3));
    assert_eq!(bounds(&frame, 4), (23, 0, 9, 3));
    assert_eq!(row_text(&frame, 0), "A     │B              │C        ");
    // The grip marks the middle of each divider.
    assert_eq!(frame.cell(6, 1).unwrap().symbol(), "┃");
    assert_eq!(frame.cell(22, 2).unwrap().symbol(), "│");
    // Dividers belong to the split for hit testing.
    assert_eq!(frame.hit_test(6, 0), Some(1));
    assert_eq!(frame.hit_test(7, 0), Some(3));
    let state = session.split_state(1).unwrap();
    assert_eq!(state.sizes, [6, 15, 9]);
    assert_eq!(state.dividers, [6, 22]);
    assert_eq!(state.orientation, SplitOrientation::Horizontal);
}

#[test]
fn vertical_and_nested_splits_arrange_rows_and_columns() {
    let mut session = session(21, 9);
    let inner = Node::split(5, Split::horizontal(vec![label(6, "x"), label(7, "y")]));
    session
        .submit(Node::split(
            1,
            Split::vertical(vec![
                label(2, "Top").with_size(SplitLength::Cells(2)),
                SplitPane::new(inner),
            ]),
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(bounds(&frame, 2), (0, 0, 21, 2));
    assert_eq!(
        row_text(&frame, 2),
        format!("{}━{}", "─".repeat(10), "─".repeat(10))
    );
    assert_eq!(bounds(&frame, 5), (0, 3, 21, 6));
    assert_eq!(bounds(&frame, 6), (0, 3, 10, 6));
    assert_eq!(bounds(&frame, 7), (11, 3, 10, 6));
    assert_eq!(frame.hit_test(10, 4), Some(5));
    assert_eq!(frame.hit_test(4, 2), Some(1));
}

#[test]
fn dragging_a_divider_captures_the_pointer_and_reports_sizes_on_release() {
    let mut session = session(30, 4);
    session.submit(sidebar()).unwrap();
    session.draw().unwrap();
    resized(&mut session);

    // Hovering the divider shows the resize pointer.
    pointer(&mut session, 9, 1, PointerKind::Move);
    assert_eq!(session.pointer_shape().unwrap(), Some("ew-resize"));
    assert_eq!(session.split_state(1).unwrap().hovered, Some(0));
    pointer(&mut session, 20, 1, PointerKind::Move);
    assert_eq!(session.split_state(1).unwrap().hovered, None);

    let left = PointerButton::Left;
    assert_eq!(
        pointer(&mut session, 9, 1, PointerKind::Down(left)),
        Some(1)
    );
    assert_eq!(session.split_state(1).unwrap().dragging, Some(0));
    // A move over the right pane stays with the split while it is captured.
    assert_eq!(
        pointer(&mut session, 15, 3, PointerKind::Drag(left)),
        Some(1)
    );
    assert_eq!(session.pointer_shape().unwrap(), Some("ew-resize"));
    let frame = session.draw().unwrap();
    assert_eq!(bounds(&frame, 2), (0, 0, 15, 4));
    assert_eq!(bounds(&frame, 3), (16, 0, 14, 4));
    assert!(resized(&mut session).is_empty(), "no event before release");

    assert_eq!(
        pointer(&mut session, 12, 3, PointerKind::Drag(left)),
        Some(1)
    );
    assert_eq!(pointer(&mut session, 12, 3, PointerKind::Up(left)), Some(1));
    assert_eq!(resized(&mut session), [(vec![12, 17], vec![false, false])]);
    let state = session.split_state(1).unwrap();
    assert_eq!((state.sizes, state.dragging), (vec![12, 17], None));
    // The press focused the split.
    assert_eq!(session.focused_key(), Some(1));
    // Released over the pane, the pointer is no longer captured.
    assert_eq!(pointer(&mut session, 20, 3, PointerKind::Move), Some(3));
}

#[test]
fn drags_respect_minimum_and_maximum_sizes() {
    let mut session = session(30, 2);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                label(2, "L")
                    .with_size(SplitLength::Cells(10))
                    .with_min(SplitLength::Cells(5))
                    .with_max(SplitLength::Fraction(0.5)),
                label(3, "R").with_min(SplitLength::Cells(8)),
            ]),
        ))
        .unwrap();
    session.draw().unwrap();
    drag(&mut session, (10, 0), (0, 0));
    assert_eq!(session.split_state(1).unwrap().sizes, [5, 24]);
    // Half of the 29 shared cells rounds to 15.
    drag(&mut session, (5, 0), (29, 0));
    assert_eq!(session.split_state(1).unwrap().sizes, [15, 14]);
    session
        .set_split_sizes(1, &[SplitLength::Cells(25), SplitLength::Cells(4)])
        .unwrap();
    assert_eq!(session.split_state(1).unwrap().sizes, [15, 14]);
}

#[test]
fn the_focused_split_resizes_with_the_keyboard() {
    let mut session = session(40, 3);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                label(2, "A").with_size(SplitLength::Cells(10)),
                label(3, "B").with_size(SplitLength::Cells(10)),
                label(4, "C"),
            ])
            .with_step(3),
        ))
        .unwrap();
    session.draw().unwrap();
    // The split is the only focusable component, so it takes focus.
    assert_eq!(session.focused_key(), Some(1));
    press(&mut session, KeySymbol::Right);
    assert_eq!(session.split_state(1).unwrap().sizes, [13, 7, 18]);
    press(&mut session, KeySymbol::Left);
    press(&mut session, KeySymbol::Left);
    assert_eq!(session.split_state(1).unwrap().sizes, [7, 13, 18]);
    assert_eq!(
        resized(&mut session),
        [
            (vec![13, 7, 18], vec![false; 3]),
            (vec![10, 10, 18], vec![false; 3]),
            (vec![7, 13, 18], vec![false; 3]),
        ]
    );
    press(&mut session, KeySymbol::Home);
    assert_eq!(session.split_state(1).unwrap().sizes, [1, 19, 18]);
    // Down selects the next divider; End pushes it to the far side.
    press(&mut session, KeySymbol::Down);
    assert_eq!(session.split_state(1).unwrap().active, 1);
    press(&mut session, KeySymbol::End);
    assert_eq!(session.split_state(1).unwrap().sizes, [1, 36, 1]);
    // Enter without a collapsible neighbour changes nothing.
    press(&mut session, KeySymbol::Enter);
    assert_eq!(session.split_state(1).unwrap().collapsed, [false; 3]);
    // The active divider paints in the focused style.
    let frame = session.draw().unwrap();
    let divider = session.split_state(1).unwrap().dividers[1] as u16;
    assert!(frame.cell(divider, 0).unwrap().style().bold);
    assert!(!frame.cell(1, 0).unwrap().style().bold);
    // Modified keys are left to the application.
    session
        .inject_interaction(InteractionInput::Key {
            key: KeySymbol::Left,
            phase: KeyPhase::Press,
            modifiers: Modifiers::SHIFT,
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    assert_eq!(session.split_state(1).unwrap().sizes, [1, 36, 1]);
}

#[test]
fn collapsible_panes_toggle_by_double_click_key_and_operation() {
    let mut session = session(30, 3);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                SplitPane::new(Node::button(2, "Go", 7))
                    .with_size(SplitLength::Cells(9))
                    .collapsible(true),
                label(3, "Main"),
            ]),
        ))
        .unwrap();
    session.draw().unwrap();
    session.focus(2).unwrap();
    resized(&mut session);

    let left = PointerButton::Left;
    for _ in 0..2 {
        pointer(&mut session, 9, 1, PointerKind::Down(left));
        pointer(&mut session, 9, 1, PointerKind::Up(left));
    }
    let frame = session.draw().unwrap();
    assert!(!painted(&frame, 2));
    assert_eq!(bounds(&frame, 3), (1, 0, 29, 3));
    assert_eq!(frame.cell(0, 1).unwrap().symbol(), "▸");
    assert_eq!(resized(&mut session), [(vec![0, 29], vec![true, false])]);
    // Focus left the collapsed pane.
    assert_ne!(session.focused_key(), Some(2));
    assert!(session.focus(2).is_err());

    // Enter on the focused split expands the pane to its previous size.
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Enter);
    assert_eq!(session.split_state(1).unwrap().sizes, [9, 20]);
    assert_eq!(resized(&mut session), [(vec![9, 20], vec![false, false])]);

    assert!(session.set_split_collapsed(1, 2, true).unwrap());
    assert!(!session.set_split_collapsed(1, 2, true).unwrap());
    assert_eq!(session.split_state(1).unwrap().collapsed, [true, false]);
    // Dragging the collapsed pane open past its minimum expands it.
    drag(&mut session, (0, 1), (6, 1));
    assert_eq!(session.split_state(1).unwrap().sizes, [6, 23]);
    assert!(matches!(
        session.set_split_collapsed(1, 3, true),
        Err(Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
}

#[test]
fn terminal_resizes_scale_user_sizes_and_respect_minimums() {
    let mut session = session(41, 2);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                label(2, "L").with_size(SplitLength::Cells(10)),
                label(3, "R").with_min(SplitLength::Cells(20)),
            ]),
        ))
        .unwrap();
    session.draw().unwrap();
    // Without user sizes a cell length stays fixed.
    resize(&mut session, 61, 2);
    assert_eq!(session.split_state(1).unwrap().sizes, [10, 50]);
    resize(&mut session, 41, 2);
    drag(&mut session, (10, 0), (14, 0));
    assert_eq!(session.split_state(1).unwrap().sizes, [14, 26]);
    // Doubling the shared space doubles both panes.
    resize(&mut session, 81, 2);
    assert_eq!(session.split_state(1).unwrap().sizes, [28, 52]);
    // Shrinking scales to 11 and 19, then keeps the right pane at its minimum.
    resize(&mut session, 31, 2);
    assert_eq!(session.split_state(1).unwrap().sizes, [10, 20]);
    // Returning to the original width restores the dragged sizes exactly.
    resize(&mut session, 41, 2);
    assert_eq!(session.split_state(1).unwrap().sizes, [14, 26]);
}

#[test]
fn keyed_resubmission_keeps_user_sizes_until_the_panes_change() {
    let mut session = session(30, 2);
    session.submit(sidebar()).unwrap();
    session.draw().unwrap();
    drag(&mut session, (9, 0), (14, 0));
    assert_eq!(session.split_state(1).unwrap().sizes, [14, 15]);
    session.submit(sidebar()).unwrap();
    assert_eq!(session.split_state(1).unwrap().sizes, [14, 15]);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                label(2, "Left").with_size(SplitLength::Cells(9)),
                label(4, "Other"),
            ]),
        ))
        .unwrap();
    assert_eq!(session.split_state(1).unwrap().sizes, [9, 20]);
}

#[test]
fn programmatic_sizes_resolve_fractions_and_reject_bad_lengths() {
    let mut session = session(31, 2);
    session.submit(sidebar()).unwrap();
    session.draw().unwrap();
    resized(&mut session);
    assert!(
        session
            .set_split_sizes(1, &[SplitLength::Fraction(0.2), SplitLength::Fraction(0.8)])
            .unwrap()
    );
    assert_eq!(session.split_state(1).unwrap().sizes, [6, 24]);
    assert_eq!(resized(&mut session), [(vec![6, 24], vec![false, false])]);
    assert!(
        !session
            .set_split_sizes(1, &[SplitLength::Cells(6), SplitLength::Cells(24)])
            .unwrap()
    );
    for sizes in [
        vec![SplitLength::Cells(6)],
        vec![SplitLength::Fraction(1.5), SplitLength::Cells(1)],
        vec![SplitLength::Fraction(f32::NAN), SplitLength::Cells(1)],
    ] {
        assert!(matches!(
            session.set_split_sizes(1, &sizes),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
    assert!(matches!(
        session.set_split_sizes(2, &[]),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(2)))
    ));
}

#[test]
fn invalid_splits_are_rejected() {
    let mut session = session(20, 2);
    for split in [
        Split::horizontal(Vec::new()),
        Split::horizontal(vec![label(2, "a").collapsed(true), label(3, "b")]),
        Split::horizontal(vec![
            label(2, "a").with_size(SplitLength::Fraction(2.0)),
            label(3, "b"),
        ]),
        Split::horizontal(vec![
            label(2, "a")
                .with_min(SplitLength::Cells(9))
                .with_max(SplitLength::Cells(3)),
            label(3, "b"),
        ]),
        Split::horizontal(vec![label(2, "a"), label(3, "b")]).with_step(0),
    ] {
        assert!(matches!(
            session.submit(Node::split(1, split)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
}

#[test]
fn dividers_clip_and_hit_test_inside_scroll_regions_and_under_overlays() {
    let mut session = session(20, 4);
    let split = Node::split(
        2,
        Split::horizontal(vec![
            label(3, "L").with_size(SplitLength::Cells(9)),
            label(4, "R"),
        ]),
    );
    // A 30-column split scrolled 5 columns left inside a 20-column viewport.
    session
        .submit(Node::layers(
            9,
            Node::scroll(1, Size::new(30, 4), 0, 0, split),
            vec![Layer {
                x: 0,
                y: 3,
                size: Size::new(20, 1),
                node: Node::label(8, "overlay"),
            }],
        ))
        .unwrap();
    session.scroll_to(1, 5, 0).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row_text(&frame, 0), "    │R              ");
    assert_eq!(frame.cell(4, 0).unwrap().symbol(), "│");
    assert_eq!(frame.hit_test(4, 0), Some(2));
    // The overlay covers the divider on the last row.
    assert_eq!(frame.hit_test(4, 3), Some(8));
    pointer(&mut session, 4, 3, PointerKind::Move);
    assert_eq!(session.split_state(2).unwrap().hovered, None);
    drag(&mut session, (4, 1), (8, 1));
    assert_eq!(session.split_state(2).unwrap().sizes, [13, 16]);
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(8, 0).unwrap().symbol(), "│");
    // Scrolled out of view, the divider takes no input.
    session.scroll_to(1, 20, 0).unwrap();
    let frame = session.draw().unwrap();
    assert!(frame.cell(0, 0).unwrap().symbol() != "│");
}

#[test]
fn maximizing_a_pane_hides_the_dividers_until_restore() {
    let mut session = session(30, 3);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                SplitPane::new(Node::button(2, "Left", 1)).with_size(SplitLength::Cells(9)),
                SplitPane::new(Node::button(3, "Right", 2)),
            ]),
        ))
        .unwrap();
    session.draw().unwrap();
    assert!(
        session.maximize(1).is_err(),
        "splits are not maximizable by default"
    );
    session.maximize(3).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(bounds(&frame, 3), (0, 0, 30, 3));
    assert!(!painted(&frame, 1));
    pointer(&mut session, 9, 1, PointerKind::Move);
    assert_eq!(session.split_state(1).unwrap().hovered, None);
    session.restore_maximized().unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(9, 0).unwrap().symbol(), "│");
    drag(&mut session, (9, 1), (12, 1));
    assert_eq!(session.split_state(1).unwrap().sizes, [12, 17]);
}

#[test]
fn stylesheet_parts_paint_idle_hover_and_active_dividers() {
    let mut session = session(30, 3);
    session
        .set_stylesheet(
            "Split { splitter-divider-color: #00ff00; splitter-divider-hover-color: #0000ff; \
             splitter-divider-active-background: #ff0000; }",
        )
        .unwrap();
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![
                SplitPane::new(Node::button(2, "Go", 1)).with_size(SplitLength::Cells(9)),
                label(3, "Main"),
            ]),
        ))
        .unwrap();
    session.draw().unwrap();
    session.focus(2).unwrap();
    let foreground = |session: &mut Session| session.draw().unwrap().cell(9, 0).unwrap().style();
    let idle = foreground(&mut session);
    assert_eq!(idle.foreground, termite::Color::Rgb(0, 255, 0));
    pointer(&mut session, 9, 2, PointerKind::Move);
    let hover = foreground(&mut session);
    assert_eq!(hover.foreground, termite::Color::Rgb(0, 0, 255));
    pointer(&mut session, 9, 2, PointerKind::Down(PointerButton::Left));
    let active = foreground(&mut session);
    assert_eq!(active.background, termite::Color::Rgb(255, 0, 0));
    assert_eq!(active.foreground, termite::Color::Rgb(0, 0, 255));
}

#[test]
fn keyboard_focus_can_be_disabled() {
    let mut session = session(30, 3);
    session
        .submit(Node::split(
            1,
            Split::horizontal(vec![label(2, "a"), label(3, "b")]).with_keyboard(false),
        ))
        .unwrap();
    session.draw().unwrap();
    assert_eq!(session.focused_key(), None);
    assert!(session.focus(1).is_err());
    // The pointer still resizes it.
    drag(&mut session, (15, 0), (10, 0));
    assert_eq!(session.split_state(1).unwrap().sizes, [10, 19]);
}
