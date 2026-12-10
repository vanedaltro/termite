use termite::{Error, ItemGrid, Node, RenderedFrame, Session, Size, Theme, ViewError, document};

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn bounds(frame: &RenderedFrame, key: u64) -> [i32; 4] {
    let geometry = frame
        .geometry()
        .iter()
        .find(|geometry| geometry.key == key)
        .unwrap_or_else(|| panic!("{key} is not painted"));
    let rect = geometry.bounds;
    [
        rect.x,
        rect.y,
        i32::from(rect.width),
        i32::from(rect.height),
    ]
}

fn labels(count: u64) -> Vec<Node> {
    (0..count)
        .map(|index| Node::label(11 + index, format!("I{index}")).identified(format!("i{index}")))
        .collect()
}

fn unsupported(result: Result<(), Error>, key: u64) {
    assert!(
        matches!(result, Err(Error::InvalidView(ViewError::UnsupportedProperty(found))) if found == key),
        "{result:?}"
    );
}

#[test]
fn item_grids_need_a_sequence_and_a_positive_minimum() {
    let mut session = session(20, 4);
    unsupported(session.submit(Node::label(1, "solo").item_grid(4)), 1);
    unsupported(
        session.submit(Node::column(
            1,
            vec![Node::scroll(2, Size::new(4, 1), 0, 0, Node::label(3, "inner")).item_grid(4)],
        )),
        2,
    );
    unsupported(session.submit(Node::row(1, labels(2)).item_grid(0)), 1);

    let rejected = [
        r#"{"op":"submit","root":{"kind":"label","key":1,"text":"x","item_grid":{"min_column_width":4}}}"#,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[],"item_grid":{"min_column_width":0}}}"#,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[],"item_grid":{}}}"#,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[],"item_grid":{"min_column_width":4,"max_column_width":8}}}"#,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[],"item_grid":{"min_column_width":-1}}}"#,
    ];
    for request in rejected {
        assert!(
            document::execute(&mut session, request).is_err(),
            "{request}"
        );
    }
    // An empty item grid has one column and no rows.
    session
        .submit(Node::column(
            1,
            vec![
                Node::column(2, Vec::new()).item_grid(4),
                Node::label(3, "After"),
            ],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert!(frame.geometry().iter().all(|geometry| geometry.key != 2));
    assert_eq!(bounds(&frame, 3), [0, 0, 20, 1]);
}

#[test]
fn rows_and_columns_derive_the_same_grid() {
    for horizontal in [false, true] {
        let mut session = session(25, 6);
        let grid = if horizontal {
            Node::row(10, labels(5))
        } else {
            Node::column(10, labels(5))
        };
        session
            .submit(Node::column(
                1,
                vec![grid.with_item_grid(ItemGrid::new(10))],
            ))
            .unwrap();
        let frame = session.draw().unwrap();
        let placed: Vec<_> = (11..16).map(|key| bounds(&frame, key)).collect();
        assert_eq!(
            placed,
            [
                [0, 0, 12, 1],
                [12, 0, 13, 1],
                [0, 1, 12, 1],
                [12, 1, 13, 1],
                [0, 2, 12, 1]
            ],
            "horizontal: {horizontal}"
        );
        assert_eq!(bounds(&frame, 10), [0, 0, 25, 3]);
    }
}

#[test]
fn stretching_overrides_authored_heights_within_the_row() {
    for (stretch, short) in [(true, 3), (false, 1)] {
        let mut session = session(30, 8);
        session
            .set_stylesheet("#i0 { height: 1; } #i1 { height: 3; }")
            .unwrap();
        session
            .submit(Node::column(
                1,
                vec![
                    Node::column(10, labels(4))
                        .with_item_grid(ItemGrid::new(10).stretch_height(stretch)),
                ],
            ))
            .unwrap();
        let frame = session.draw().unwrap();
        assert_eq!(bounds(&frame, 11), [0, 0, 10, short], "stretch: {stretch}");
        assert_eq!(bounds(&frame, 12), [10, 0, 10, 3]);
        // Children without an authored height take one row unless stretched.
        assert_eq!(bounds(&frame, 13), [20, 0, 10, short]);
        assert_eq!(bounds(&frame, 14), [0, 3, 10, 1]);
    }
}

#[test]
fn a_scrolling_item_grid_counts_columns_inside_its_scrollbar() {
    let mut session = session(20, 6);
    session
        .set_stylesheet("#g { height: 2; overflow-y: auto; }")
        .unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::column(10, labels(5)).identified("g").item_grid(10)],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    // Two columns of 10 do not fit beside the vertical scrollbar, so the
    // single column scrolls through all five items.
    assert_eq!(bounds(&frame, 11), [0, 0, 19, 1]);
    assert_eq!(bounds(&frame, 12), [0, 1, 19, 1]);
    assert!(frame.geometry().iter().all(|geometry| geometry.key != 13));
}

#[test]
fn each_layer_derives_columns_from_its_own_children() {
    let mut session = session(30, 6);
    session
        .set_stylesheet("#g { layers: base top; } .top { layer: top; }")
        .unwrap();
    let mut children = labels(3);
    children.push(Node::label(20, "T0").class("top"));
    session
        .submit(Node::column(
            1,
            vec![Node::column(10, children).identified("g").item_grid(10)],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(bounds(&frame, 11), [0, 0, 10, 1]);
    assert_eq!(bounds(&frame, 13), [20, 0, 10, 1]);
    // The single child of the upper layer takes the whole width.
    assert_eq!(bounds(&frame, 20), [0, 0, 30, 1]);
}
