use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Color, Easing, Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Pane, PaneMode,
    RenderedFrame, Session, Size, TabStrip, TabTrack, Theme, ViewError, document,
};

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

fn panes() -> Vec<Pane> {
    ["Alpha", "Beta", "Gamma"]
        .into_iter()
        .zip(11..)
        .map(|(label, key)| Pane {
            label: label.into(),
            node: Node::label(key, label.to_lowercase()),
        })
        .collect()
}

fn row(frame: &RenderedFrame, row: u16) -> String {
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol())
        .collect()
}

fn invalid_widget(result: Result<Value, document::DocumentError>) -> bool {
    matches!(
        result,
        Err(document::DocumentError::Runtime(Error::InvalidView(
            ViewError::InvalidWidget(1)
        )))
    )
}

#[test]
fn rust_track_reserves_a_row_and_animates_on_the_session_clock() {
    let mut session = Session::headless(Size::new(14, 4), Theme::default()).unwrap();
    let track = TabTrack::default()
        .with_duration_ms(100)
        .with_easing(Easing::Linear);
    session
        .submit(Node::tabs_with_strip(1, panes(), None, TabStrip::default()).with_tab_track(track))
        .unwrap();
    let frame = session.draw().unwrap();
    // " Alpha  Beta  Gamma " is 20 columns; the first tab needs no scroll.
    assert_eq!(row(&frame, 0), " Alpha  Beta  ");
    assert_eq!(row(&frame, 1), "╸━━━━━╺━━━━━━━");
    assert_eq!(
        frame.cell(1, 1).unwrap().style().foreground,
        Color::BrightCyan
    );
    assert_eq!(row(&frame, 2), "alpha         ");

    press(&mut session, KeySymbol::Right);
    assert_eq!(session.active_pane(1).unwrap(), Some(12));
    // Beta's title occupies [7, 13), centered at 10, so the strip scrolls by 3.
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), "pha  Beta  Gam");
    session.advance_clock(Duration::from_millis(50)).unwrap();
    // Halfway from [1, 6) to [8, 12): [4.5, 9) rounds to [5, 9), shifted by 3.
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 1), "━╸━━━━╺━━━━━━━");
    session.advance_clock(Duration::from_millis(50)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 1), "━━━━╸━━━━╺━━━━");
    assert_eq!(row(&frame, 2), "beta          ");
}

#[test]
fn programmatic_selection_and_zero_duration_move_immediately() {
    let mut session = Session::headless(Size::new(20, 3), Theme::default()).unwrap();
    session
        .submit(
            Node::tabs_with_strip(1, panes(), None, TabStrip::default())
                .with_tab_track(TabTrack::default().with_duration_ms(0)),
        )
        .unwrap();
    session.draw().unwrap();
    assert!(session.set_active_pane(1, Some(13)).unwrap());
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 1), "━━━━━━━━━━━━━╸━━━━━╺");
    assert_eq!(
        frame.cell(18, 1).unwrap().style().foreground,
        Color::BrightCyan
    );
}

#[test]
fn tracks_are_rejected_outside_tabs_and_beyond_the_duration_limit() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    for mode in [PaneMode::Switcher, PaneMode::Collapsible] {
        let items = if mode == PaneMode::Collapsible {
            panes().into_iter().take(1).collect()
        } else {
            panes()
        };
        let node = Node::panes(1, mode, items, None).with_tab_track(TabTrack::default());
        assert!(matches!(
            session.submit(node),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
    let node = Node::tabs_with_strip(1, panes(), None, TabStrip::default())
        .with_tab_track(TabTrack::default().with_duration_ms(60_001));
    assert!(matches!(
        session.submit(node),
        Err(Error::InvalidView(ViewError::InvalidWidget(1)))
    ));

    let submit = |strip: Value, mode: &str| {
        json!({"op":"submit","root":{"kind":"panes","key":1,"mode":mode,"tab_strip":strip,
            "items":[{"label":"A","node":{"kind":"label","key":11,"text":"a"}}]}})
        .to_string()
    };
    assert!(invalid_widget(document::execute(
        &mut session,
        &submit(json!({"track":{}}), "switcher")
    )));
    assert!(invalid_widget(document::execute(
        &mut session,
        &submit(json!({"track":{"duration_ms":60_001}}), "tabs")
    )));
    for strip in [
        json!({"track":{"speed":2}}),
        json!({"track":{"easing":"bounce"}}),
        json!({"track":{"duration_ms":-1}}),
        json!({"track":true}),
    ] {
        assert!(
            document::execute(&mut session, &submit(strip.clone(), "tabs")).is_err(),
            "{strip}"
        );
    }
    document::execute(
        &mut session,
        &submit(
            json!({"track":{"duration_ms":60_000,"easing":"ease_out"}}),
            "tabs",
        ),
    )
    .unwrap();
}

#[test]
fn strips_without_a_track_keep_their_single_row() {
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    session
        .submit(Node::tabs_with_strip(
            1,
            panes(),
            Some(13),
            TabStrip::default(),
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), " Alpha  Be");
    assert_eq!(row(&frame, 1), "gamma     ");
}
