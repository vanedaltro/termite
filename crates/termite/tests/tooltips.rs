use std::time::Duration;

use termite::{
    Error, InteractionInput, Modifiers, Node, PointerKind, Property, Rect, RichText, Session, Size,
    Theme, TooltipOptions, Update, document,
};

fn hover(session: &mut Session, column: u16, row: u16) {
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
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn row_text(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol().to_owned())
        .collect()
}

fn scene() -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Hinted")
                .with_id("hinted")
                .with_tooltip(RichText::plain("Hint")),
            Node::label(3, "Plain"),
        ],
    )
}

fn session() -> Session {
    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    session.submit(scene()).unwrap();
    session
}

#[test]
fn rejected_width_leaves_the_options_unchanged() {
    let mut session = session();
    let options = TooltipOptions::new()
        .with_delay(Duration::from_millis(40))
        .with_max_width(2);
    assert!(matches!(
        session.set_tooltip_options(options),
        Err(Error::InvalidSize)
    ));
    assert_eq!(
        session.tooltip_options().unwrap(),
        TooltipOptions::default()
    );
    assert_eq!(
        TooltipOptions::default(),
        TooltipOptions::new()
            .with_delay(Duration::from_millis(500))
            .with_max_width(40)
    );

    assert!(document::execute(&mut session, r#"{"op":"tooltip_options","max_width":0}"#).is_err());
    assert_eq!(
        document::execute(&mut session, r#"{"op":"tooltip_options"}"#).unwrap(),
        serde_json::json!({"delay_ms": 500, "max_width": 40})
    );
}

#[test]
fn zero_delay_reveals_on_the_next_frame_with_the_minimum_width() {
    let mut session = session();
    session
        .set_tooltip_options(
            TooltipOptions::new()
                .with_delay(Duration::ZERO)
                .with_max_width(3),
        )
        .unwrap();
    hover(&mut session, 0, 0);
    let state = session.tooltip().unwrap().unwrap();
    assert!(state.visible);
    // A three-cell cap leaves one content column, so each grapheme takes a row.
    // Four rows fit neither below nor above the pointer, so the surface is clamped.
    assert_eq!(state.bounds, Some(Rect::new(0, 0, 3, 4)));
    assert_eq!(row_text(&mut session, 0), " H ted      ");
    assert_eq!(row_text(&mut session, 1), " i in       ");
    assert_eq!(row_text(&mut session, 3), " t          ");
}

#[test]
fn rust_updates_replace_and_clear_content() {
    let mut session = session();
    hover(&mut session, 1, 0);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(row_text(&mut session, 1), "P Hint      ");
    session
        .update(&[Update {
            key: 2,
            property: Property::Tooltip(Some(RichText::plain("Next").into())),
        }])
        .unwrap();
    assert_eq!(row_text(&mut session, 1), "P Next      ");
    session
        .update(&[Update {
            key: 2,
            property: Property::Tooltip(None),
        }])
        .unwrap();
    assert_eq!(session.tooltip().unwrap(), None);
    assert_eq!(row_text(&mut session, 1), "Plain       ");
}

#[test]
fn remounting_the_owner_cancels_the_request() {
    let mut session = session();
    hover(&mut session, 1, 0);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert!(session.tooltip().unwrap().unwrap().visible);
    // The same key with a different component kind receives a new generation.
    session
        .submit(Node::column(
            1,
            vec![
                Node::button(2, "Hinted", 9).with_tooltip(RichText::plain("Hint")),
                Node::label(3, "Plain"),
            ],
        ))
        .unwrap();
    assert_eq!(session.tooltip().unwrap(), None);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(row_text(&mut session, 1), "Plain       ");
}

#[test]
fn hiding_the_hovered_owner_clears_the_tooltip() {
    let mut session = session();
    hover(&mut session, 1, 0);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert!(session.tooltip().unwrap().unwrap().visible);
    session
        .set_stylesheet("#hinted { display: none; }")
        .unwrap();
    session.draw().unwrap();
    assert_eq!(session.tooltip().unwrap(), None);
    assert_eq!(row_text(&mut session, 0), "Plain       ");
}

#[test]
fn only_lone_tooltip_selectors_style_the_surface() {
    let mut session = session();
    session
        .set_stylesheet(
            "Tooltip.note { color: cyan; } #hinted Tooltip { color: cyan; } \
             Tooltip:hover { color: cyan; } * { text-style: bold; }",
        )
        .unwrap();
    hover(&mut session, 1, 0);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    let frame = session.draw().unwrap();
    let cell = frame.cell(2, 1).unwrap();
    assert_eq!(cell.symbol(), "H");
    assert_eq!(cell.style().foreground, termite::Color::Indexed(0));
    assert_eq!(cell.style().background, termite::Color::BrightWhite);
    assert!(!cell.style().bold);
}

#[test]
fn hovering_without_mouse_reports_is_rejected_and_shows_nothing() {
    let mut session = session();
    session
        .set_headless_input_modes(termite::InputModes::default())
        .unwrap();
    assert!(
        !session
            .inject_interaction(InteractionInput::Pointer {
                column: 1,
                row: 0,
                pointer: PointerKind::Move,
                modifiers: Modifiers::default(),
            })
            .unwrap()
    );
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(session.tooltip().unwrap(), None);
}

#[test]
fn closed_sessions_reject_tooltip_calls() {
    let mut session = session();
    session.close().unwrap();
    assert!(matches!(session.tooltip(), Err(Error::Closed)));
    assert!(matches!(session.tooltip_options(), Err(Error::Closed)));
    assert!(matches!(
        session.set_tooltip_options(TooltipOptions::default()),
        Err(Error::Closed)
    ));
}
