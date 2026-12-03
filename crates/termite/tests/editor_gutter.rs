use serde_json::json;
use termite::{InteractionInput, PointerButton, PointerKind, Session, Size, Theme, document};

fn row(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[test]
fn unwrapped_line_numbers_share_one_right_aligned_gutter() {
    let mut session = Session::headless(Size::new(16, 12), Theme::default()).unwrap();
    let value = (1..=12)
        .map(|line| format!("L{line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let scene = json!({"op":"submit","root":{"kind":"editor","key":1,"mode":"document",
        "rows":12,"value":value,"options":{"line_numbers":true}}});
    document::execute(&mut session, &scene.to_string()).unwrap();

    // Every line uses the width of the last line's number, as with soft wrap.
    assert_eq!(row(&mut session, 0), " 1 │ L1");
    assert_eq!(row(&mut session, 8), " 9 │ L9");
    assert_eq!(row(&mut session, 9), "10 │ L10");

    // A click lands on the text column the gutter leaves, on short and long numbers.
    for (line, offset) in [
        (2u16, "L1\nL2\nL"),
        (10u16, "L1\nL2\nL3\nL4\nL5\nL6\nL7\nL8\nL9\nL10\nL"),
    ] {
        for pointer in [
            PointerKind::Down(PointerButton::Left),
            PointerKind::Up(PointerButton::Left),
        ] {
            assert!(
                session
                    .inject_interaction(InteractionInput::Pointer {
                        pointer,
                        column: 6,
                        row: line,
                        modifiers: Default::default(),
                    })
                    .unwrap()
            );
            session.poll_interaction(std::time::Duration::ZERO).unwrap();
        }
        let state = document::execute(
            &mut session,
            &json!({"op":"widget_state","key":1}).to_string(),
        )
        .unwrap();
        assert_eq!(state["cursor"], offset.len(), "row {line}: {state}");
    }
}
