use std::{collections::BTreeMap, time::Duration};

use termite::{
    InputModes, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, PointerKind, Session, Size,
    Table, TableColumn, TableOptions, TablePosition, TableRow, TableSelection, TableSort, TextSpan,
    Theme, Widget, WidgetOutcome,
};

fn view(order: &[u64], selection: TableSelection) -> Node {
    let columns = ["ID", "Name", "Status"]
        .into_iter()
        .enumerate()
        .map(|(index, title)| TableColumn {
            key: index as u64,
            header: title.into(),
            width: 6,
            footer: Some(format!("f{index}")),
        })
        .collect();
    let rows = order
        .iter()
        .map(|&key| TableRow {
            key,
            cells: BTreeMap::from([
                (0, key.to_string()),
                (1, format!("n{key}")),
                (2, format!("s{key}")),
            ]),
        })
        .collect();
    let table = Table::new(
        columns,
        rows,
        TableOptions {
            height: 4,
            pinned_rows: 1,
            pinned_columns: 1,
            footer: true,
            selection,
            ..TableOptions::default()
        },
    );
    Node::widget(1, Widget::table(table))
}

fn key(session: &mut Session, key: KeySymbol) -> WidgetOutcome {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    session.poll_widget().unwrap().unwrap().outcome
}

fn row(frame: &termite::Frame, y: u16) -> String {
    (0..frame.size().columns)
        .map(|x| frame.cell(x, y).unwrap().symbol.as_str())
        .collect()
}

#[test]
fn table_retains_keys_and_keeps_pinned_bands_visible_when_scrolled() {
    let mut session = Session::headless_with_input(
        Size::new(15, 4),
        Theme::default(),
        InputModes {
            mouse: true,
            ..InputModes::default()
        },
    )
    .unwrap();
    session
        .submit(view(&[10, 11, 12, 13], TableSelection::Cell))
        .unwrap();
    key(&mut session, KeySymbol::Down);
    key(&mut session, KeySymbol::Down);
    key(&mut session, KeySymbol::End);
    assert_eq!(
        key(&mut session, KeySymbol::Enter),
        WidgetOutcome::TableSelected {
            position: TablePosition {
                row: Some(12),
                column: Some(2)
            },
            activated: true,
        }
    );
    let frame = session.draw().unwrap();
    assert!(row(&frame, 0).starts_with("ID     Status"));
    assert!(row(&frame, 1).starts_with("10     s10"));
    assert!(row(&frame, 2).starts_with("12     s12"));
    assert!(row(&frame, 3).starts_with("f0     f2"));

    session
        .submit(view(&[10, 13, 11, 12], TableSelection::Row))
        .unwrap();
    assert_eq!(
        key(&mut session, KeySymbol::Enter),
        WidgetOutcome::TableSelected {
            position: TablePosition {
                row: Some(12),
                column: None
            },
            activated: true,
        }
    );
    session
        .inject_interaction(InteractionInput::Pointer {
            column: 2,
            row: 2,
            pointer: PointerKind::Wheel { x: 0, y: 1 },
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Scrolled { x: 1, y: 2 }
    );
    let frame = session.draw().unwrap();
    assert!(row(&frame, 2).starts_with("12     s12"));

    session
        .submit(view(&[10, 13, 11, 12], TableSelection::Column))
        .unwrap();
    assert_eq!(
        key(&mut session, KeySymbol::Enter),
        WidgetOutcome::TableSelected {
            position: TablePosition {
                row: None,
                column: Some(2)
            },
            activated: true,
        }
    );
}

#[test]
fn styled_cells_with_unknown_keys_leave_the_existing_table_unchanged() {
    let mut session = Session::headless(Size::new(15, 4), Theme::default()).unwrap();
    session
        .submit(view(&[10, 11], TableSelection::Cell))
        .unwrap();
    let before = session.draw().unwrap().snapshot_bytes();
    let column = TableColumn {
        key: 1,
        header: "ID".into(),
        width: 4,
        footer: None,
    };
    let row = TableRow::new(10, [(1, "known".into())]);
    for position in [(11, 1), (10, 2)] {
        let table = Table::new(
            vec![column.clone()],
            vec![row.clone()],
            TableOptions::default(),
        )
        .with_styled_cells(BTreeMap::from([(
            position,
            vec![TextSpan::plain("invalid")],
        )]));
        assert!(
            session
                .submit(Node::widget(1, Widget::table(table)))
                .is_err()
        );
        assert_eq!(session.draw().unwrap().snapshot_bytes(), before);
    }
}

#[test]
fn invalid_sort_keys_preserve_order_and_a_valid_sort_reveals_the_retained_selection() {
    let mut session = Session::headless(Size::new(21, 4), Theme::default()).unwrap();
    session
        .submit(view(&[10, 11, 12, 13], TableSelection::Cell))
        .unwrap();
    let initial = session.draw().unwrap();
    let descending = TableSort {
        column: 0,
        descending: true,
        numeric: true,
    };
    let nonexistent = TableSort {
        column: 99,
        ..descending
    };
    assert!(session.sort_table(1, &[descending, nonexistent]).is_err());
    assert!(session.sort_table(1, &[descending, descending]).is_err());
    assert_eq!(
        session.draw().unwrap().snapshot_bytes(),
        initial.snapshot_bytes()
    );

    assert!(session.sort_table(1, &[descending]).unwrap());
    let frame = session.draw().unwrap();
    assert!(row(&frame, 1).starts_with("13"));
    assert!(row(&frame, 2).starts_with("10"));
    assert_eq!(
        key(&mut session, KeySymbol::Enter),
        WidgetOutcome::TableSelected {
            position: TablePosition {
                row: Some(10),
                column: Some(0)
            },
            activated: true,
        }
    );
}

#[test]
fn programmatic_move_rejects_invalid_table_coordinates_atomically() {
    let mut session = Session::headless(Size::new(15, 4), Theme::default()).unwrap();
    session
        .submit(view(&[10, 11, 12, 13], TableSelection::Cell))
        .unwrap();
    let initial = session.draw().unwrap().snapshot_bytes();
    for position in [
        TablePosition {
            row: Some(11),
            column: Some(99),
        },
        TablePosition {
            row: Some(99),
            column: Some(1),
        },
    ] {
        assert!(session.move_table_cursor(1, position, true).is_err());
        assert!(session.poll_widget().unwrap().is_none());
        assert_eq!(session.draw().unwrap().snapshot_bytes(), initial);
    }
}
