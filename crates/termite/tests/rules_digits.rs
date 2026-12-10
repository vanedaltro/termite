use std::time::Duration;

use serde_json::json;
use termite::{
    Chrome, ComponentKind, Error, InteractionInput, Lifecycle, Modifiers, Node, PointerButton,
    PointerKind, Rule, RuleOrientation, RuleStroke, Session, Size, Theme, ViewError, document,
};

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn line(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
        .collect()
}

fn execute(session: &mut Session, request: serde_json::Value) -> Result<serde_json::Value, String> {
    document::execute(session, &request.to_string()).map_err(|error| root_cause(&error))
}

fn pointer(session: &mut Session, column: u16, row: u16, pointer: PointerKind) {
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
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn drag(session: &mut Session, from: (u16, u16), to: (u16, u16)) {
    pointer(
        session,
        from.0,
        from.1,
        PointerKind::Down(PointerButton::Left),
    );
    pointer(session, to.0, to.1, PointerKind::Drag(PointerButton::Left));
    pointer(session, to.0, to.1, PointerKind::Up(PointerButton::Left));
}

#[test]
fn every_stroke_paints_its_glyph_in_both_orientations() {
    let strokes = [
        (RuleStroke::Ascii, '-', '|'),
        (RuleStroke::Dashed, '╍', '╏'),
        (RuleStroke::Double, '═', '║'),
        (RuleStroke::Heavy, '━', '┃'),
        (RuleStroke::Solid, '─', '│'),
        (RuleStroke::Thick, '█', '█'),
        (RuleStroke::Blank, ' ', ' '),
    ];
    for (stroke, horizontal, vertical) in strokes {
        let mut session = session(6, 3);
        session
            .submit(Node::rule(1, Rule::horizontal(stroke)))
            .unwrap();
        // The default margin leaves the first and last rows empty.
        assert_eq!(line(&mut session, 0), "      ");
        assert_eq!(line(&mut session, 1), horizontal.to_string().repeat(6));
        assert_eq!(line(&mut session, 2), "      ");
        session
            .submit(Node::rule(1, Rule::vertical(stroke)))
            .unwrap();
        for row in 0..3 {
            assert_eq!(line(&mut session, row), format!("  {vertical}   "));
        }
    }
}

#[test]
fn blank_aliases_and_defaults_parse_from_the_scene() {
    for alias in ["blank", "hidden", "none"] {
        let mut session = session(4, 3);
        execute(
            &mut session,
            json!({"op":"submit","root":{"kind":"rule","key":1,"stroke":alias}}),
        )
        .unwrap();
        assert_eq!(line(&mut session, 1), "    ");
    }
    let mut session = session(4, 3);
    execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"rule","key":1}}),
    )
    .unwrap();
    assert_eq!(line(&mut session, 1), "────");
    let error = execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"rule","key":1,"stroke":"wavy"}}),
    )
    .unwrap_err();
    assert!(error.contains("wavy"), "{error}");
    let error = execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"rule","key":1,"orientation":"diagonal"}}),
    )
    .unwrap_err();
    assert!(error.contains("diagonal"), "{error}");
    assert_eq!(line(&mut session, 1), "────");
}

#[test]
fn rule_updates_keep_identity_and_authored_margins_win() {
    let mut session = session(8, 4);
    let mounted = session
        .submit_with_lifecycle(Node::column(
            1,
            vec![Node::rule(2, Rule::vertical(RuleStroke::Dashed))],
        ))
        .unwrap();
    assert!(mounted.iter().any(|change| matches!(
        change,
        Lifecycle::Mounted(component) if component.kind == ComponentKind::Rule
    )));
    let changes = session
        .submit_with_lifecycle(Node::column(
            1,
            vec![Node::rule(2, Rule::horizontal(RuleStroke::Double))],
        ))
        .unwrap();
    assert!(changes.is_empty(), "{changes:?}");
    assert_eq!(line(&mut session, 1), "════════");

    execute(
        &mut session,
        json!({"op":"stylesheet","css":"rule { margin-top: 0; margin-left: 3; }"}),
    )
    .unwrap();
    // The top margin is authored; the bottom default remains.
    assert_eq!(line(&mut session, 0), "   ═════");
    assert_eq!(
        Rule::default(),
        Rule {
            orientation: RuleOrientation::Horizontal,
            stroke: RuleStroke::Solid
        }
    );
}

#[test]
fn selectable_rules_and_invalid_digits_are_rejected() {
    let mut session = session(8, 3);
    assert!(matches!(
        session.submit(Node::rule(1, Rule::default()).with_text_selection(true)),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(1)))
    ));
    for text in ["1\n2", "\t", "a\u{7}"] {
        assert!(matches!(
            session.submit(Node::formatted_digits(1, text)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
    for root in [
        json!({"kind":"digits","key":1}),
        json!({"kind":"digits","key":1,"value":3,"text":"3"}),
    ] {
        let error = execute(&mut session, json!({"op":"submit","root":root})).unwrap_err();
        assert!(error.contains("component 1"), "{error}");
    }
}

#[test]
fn keyed_digit_updates_validate_before_committing() {
    let mut session = session(16, 4);
    session
        .submit(Node::column(
            1,
            vec![Node::formatted_digits(2, "07"), Node::label(3, "x")],
        ))
        .unwrap();
    let before = line(&mut session, 0);
    assert_eq!(before, "┌─┐ ╶─┐         ");
    assert!(matches!(
        session.set_digits(2, "1\n"),
        Err(Error::InvalidView(ViewError::InvalidWidget(2)))
    ));
    assert!(matches!(
        session.set_digits(3, "1"),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(3)))
    ));
    assert!(matches!(
        session.set_digits(9, "1"),
        Err(Error::InvalidView(ViewError::UnknownComponent(9)))
    ));
    assert_eq!(line(&mut session, 0), before);
    assert!(!session.set_digits(2, "07").unwrap());
    assert!(session.set_digits(2, "-1").unwrap());
    assert_eq!(line(&mut session, 1), "───  │          ");
}

#[test]
fn integer_digits_switch_to_the_formatted_mode_on_update() {
    let mut session = session(12, 3);
    session
        .submit(Node::chrome(1, Chrome::Digits(12)).with_text_selection(true))
        .unwrap();
    let frame = session.draw().unwrap();
    assert!(frame.cell(1, 0).unwrap().style.bold);
    drag(&mut session, (0, 1), (11, 1));
    assert_eq!(session.text_selection().unwrap().unwrap().text, "12");
    assert!(session.set_digits(1, "12").unwrap());
    assert_eq!(session.text_selection().unwrap().unwrap().text, "12");
    // The selection highlight is bold, so clear it before checking the stroke weight.
    assert!(session.clear_text_selection().unwrap());
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(1, 0).unwrap().symbol, "╷");
    assert!(!frame.cell(1, 0).unwrap().style.bold);
}

#[test]
fn heavy_strokes_follow_the_resolved_bold_style() {
    let mut session = session(12, 3);
    session
        .submit(Node::formatted_digits(1, "8").with_id("n"))
        .unwrap();
    assert_eq!(line(&mut session, 1), "├─┤         ");
    execute(
        &mut session,
        json!({"op":"stylesheet","css":"#n { text-style: bold; content-align: center top; }"}),
    )
    .unwrap();
    assert_eq!(line(&mut session, 1), "    ┣━┫     ");
}

/// The innermost error of a chain: the specific message that `Display`
/// leaves to `source()`.
fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}
