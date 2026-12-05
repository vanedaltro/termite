use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    ChartAxis, ChartCrosshair, ChartCursor, ChartDataset, ChartDatasetKind, ChartDrag,
    ChartInteraction, ChartPresentation, ChartView, ChartZoom, Color, Error, InputModes,
    InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, PointerButton, PointerKind, RichText,
    Session, Size, Theme, ViewError, WidgetOutcome, document,
};

fn session(columns: u16, rows: u16) -> Session {
    Session::headless_with_input(Size::new(columns, rows), Theme::default(), InputModes::ALL)
        .unwrap()
}

fn screen(session: &mut Session) -> Vec<String> {
    let frame = session.draw().unwrap();
    let size = frame.size();
    (0..size.rows)
        .map(|row| {
            (0..size.columns)
                .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
                .collect()
        })
        .collect()
}

#[track_caller]
fn assert_screen(session: &mut Session, expected: &[&str]) {
    let actual = screen(session);
    if actual != expected {
        let shown: Vec<String> = actual.iter().map(|row| format!("    \"{row}\",")).collect();
        panic!("screen differs, actual:\n{}", shown.join("\n"));
    }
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

fn key_with(session: &mut Session, key: KeySymbol, modifiers: Modifiers) {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
}

fn press(session: &mut Session, key: KeySymbol) {
    key_with(session, key, Modifiers::default());
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

fn wheel(session: &mut Session, column: u16, row: u16, y: i8) -> Option<u64> {
    pointer(session, column, row, PointerKind::Wheel { x: 0, y })
}

fn drag(session: &mut Session, from: (u16, u16), to: (u16, u16)) {
    let left = PointerButton::Left;
    pointer(session, from.0, from.1, PointerKind::Down(left));
    pointer(session, to.0, to.1, PointerKind::Drag(left));
    pointer(session, to.0, to.1, PointerKind::Up(left));
}

fn events(session: &mut Session) -> Vec<WidgetOutcome> {
    let mut events = Vec::new();
    while let Some(event) = session.poll_widget().unwrap() {
        events.push(event.outcome);
    }
    events
}

fn cursor(series: usize, index: usize, x: f64, y: f64) -> Option<ChartCursor> {
    Some(ChartCursor {
        series,
        index,
        x,
        y,
    })
}

fn view(session: &Session) -> ChartView {
    session.chart_state(1).unwrap().view
}

/// Two datasets on a 0..8 by 0..4 range without ticks or legend, so the
/// plot fills the widget. At 17 columns one X unit is two columns and at
/// five rows one Y unit is one row.
fn chart() -> ChartPresentation {
    ChartPresentation::new(5, ChartAxis::new(0.0, 8.0), ChartAxis::new(0.0, 4.0))
        .without_legend()
        .with_dataset(
            ChartDataset::new(
                ChartDatasetKind::Line,
                [(0.0, 0.0), (2.0, 2.0), (4.0, 4.0), (6.0, 2.0), (8.0, 0.0)],
            )
            .with_name(RichText::plain("a")),
        )
        .with_dataset(
            ChartDataset::new(
                ChartDatasetKind::Scatter,
                [(1.0, 3.0), (5.0, 1.0), (7.0, 3.0)],
            )
            .with_name(RichText::plain("b")),
        )
}

/// The same data with ticks, so zooming regenerates the tick labels.
fn ticked() -> ChartPresentation {
    let mut chart = chart();
    chart.rows = 7;
    chart.x = chart
        .x
        .with_ticks([RichText::plain("0"), RichText::plain("8")]);
    chart.y = chart
        .y
        .with_ticks([RichText::plain("0"), RichText::plain("4")]);
    chart
}

fn mount(session: &mut Session, interaction: ChartInteraction) {
    session
        .submit(Node::interactive_chart(1, chart(), interaction))
        .unwrap();
    session.draw().unwrap();
}

/// The chart beside a button, so the pointer can leave it.
fn mount_with_button(session: &mut Session, interaction: ChartInteraction) {
    session
        .submit(Node::column(
            9,
            vec![
                Node::interactive_chart(1, chart(), interaction),
                Node::button(2, "Other", 7),
            ],
        ))
        .unwrap();
    session.draw().unwrap();
}

const PLAIN: [&str; 5] = [
    "       ··        ",
    "  ●  ··  ··   ●  ",
    "   ··      ··    ",
    " ··       ●  ··  ",
    "·              ··",
];

/// Hovering X 4: the guide, the cursor point and a tooltip with the
/// nearest value of each dataset.
const HOVERED: [&str; 5] = [
    "       ·◆┌──────┐",
    "  ●  ·· ┊│x 4   │",
    "   ··   ┊│›· a 4│",
    " ··     ┊│ ● b 1│",
    "·       ┊└──────┘",
];

#[test]
fn interaction_keeps_the_presentation_cells_until_a_cursor_is_drawn() {
    for (columns, rows, presentation) in [
        (17, 5, chart()),
        (24, 7, ticked()),
        (3, 3, chart()),
        (1, 1, ticked()),
    ] {
        let mut plain = session(columns, rows);
        plain
            .submit(Node::chart_presentation(1, presentation.clone()))
            .unwrap();
        let mut interactive = session(columns, rows);
        interactive
            .submit(Node::interactive_chart(
                1,
                presentation,
                ChartInteraction::default(),
            ))
            .unwrap();
        // Focus alone draws nothing until the user picks a point.
        interactive.focus(1).unwrap();
        assert_eq!(screen(&mut interactive), screen(&mut plain));
    }
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default());
    assert_screen(&mut session, &PLAIN);
    assert_eq!(
        session.chart_state(1).unwrap(),
        termite::ChartInteractionState {
            view: ChartView::new(0.0, 8.0, 0.0, 4.0),
            home: ChartView::new(0.0, 8.0, 0.0, 4.0),
            zoomed: false,
            cursor: None,
            dragging: false,
        }
    );
}

#[test]
fn hovering_snaps_to_the_nearest_point_and_draws_a_crosshair_and_tooltip() {
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default());
    // Column 9 is X 4.5: the line's peak at X 4 is nearer than b at X 5.
    assert_eq!(pointer(&mut session, 9, 3, PointerKind::Move), Some(1));
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartCursor {
            cursor: cursor(0, 2, 4.0, 4.0)
        }]
    );
    assert_screen(&mut session, &HOVERED);
    // Moving within the same snapped point reports nothing new.
    pointer(&mut session, 8, 0, PointerKind::Move);
    assert_eq!(events(&mut session), []);
    // Column 11 is X 5.5, as near to a at X 6 as to b at X 5: the
    // earlier dataset wins the tie.
    pointer(&mut session, 11, 0, PointerKind::Move);
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartCursor {
            cursor: cursor(0, 3, 6.0, 2.0)
        }]
    );
    // Column 10 is X 5 exactly, so b is selected.
    pointer(&mut session, 10, 0, PointerKind::Move);
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartCursor {
            cursor: cursor(1, 1, 5.0, 1.0)
        }]
    );
    // Without room on the right the tooltip sits left of the guide. Line
    // a ties between X 4 and X 6 and reports the earlier point.
    assert_screen(
        &mut session,
        &[
            " ┌──────┐ ┊      ",
            " │x 5   │··   ●  ",
            " │ · a 4│ ┊··    ",
            " │›● b 1│ ◆  ··  ",
            "·└──────┘ ┊    ··",
        ],
    );
    assert_eq!(
        session.chart_state(1).unwrap().cursor,
        cursor(1, 1, 5.0, 1.0)
    );
}

#[test]
fn both_guides_cross_at_the_cursor_point() {
    let mut session = session(17, 5);
    mount(
        &mut session,
        ChartInteraction::default()
            .with_crosshair(ChartCrosshair::Both)
            .with_tooltip(false),
    );
    pointer(&mut session, 2, 4, PointerKind::Move);
    assert_screen(
        &mut session,
        &[
            "  ┊    ··        ",
            "┈┈◆┈┈··┈┈··┈┈┈●┈┈",
            "  ┊··      ··    ",
            " ··       ●  ··  ",
            "· ┊            ··",
        ],
    );
    let mut session = self::session(17, 5);
    mount(
        &mut session,
        ChartInteraction::default()
            .with_crosshair(ChartCrosshair::None)
            .with_tooltip(false),
    );
    // Without guides or a tooltip, hovering tracks no cursor.
    pointer(&mut session, 2, 4, PointerKind::Move);
    assert_eq!(events(&mut session), []);
    assert_screen(&mut session, &PLAIN);
}

#[test]
fn the_crosshair_shows_only_while_hovered_or_focused() {
    let mut session = session(17, 6);
    mount_with_button(&mut session, ChartInteraction::default());
    session.focus(2).unwrap();
    pointer(&mut session, 9, 3, PointerKind::Move);
    assert_eq!(screen(&mut session)[0], HOVERED[0]);
    // Leaving the chart hides the crosshair but keeps the cursor.
    assert_eq!(pointer(&mut session, 1, 5, PointerKind::Move), Some(2));
    assert_eq!(screen(&mut session)[0], PLAIN[0]);
    assert_eq!(
        session.chart_state(1).unwrap().cursor,
        cursor(0, 2, 4.0, 4.0)
    );
    // Focusing the chart shows the kept cursor again.
    session.focus(1).unwrap();
    assert_eq!(screen(&mut session)[0], HOVERED[0]);
}

#[test]
fn the_keyboard_steps_through_x_values_and_cycles_datasets() {
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default());
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Right);
    press(&mut session, KeySymbol::Right);
    press(&mut session, KeySymbol::Down);
    press(&mut session, KeySymbol::Right);
    press(&mut session, KeySymbol::Up);
    press(&mut session, KeySymbol::Left);
    assert_eq!(
        events(&mut session)
            .into_iter()
            .map(|event| match event {
                WidgetOutcome::ChartCursor { cursor } => cursor.unwrap(),
                other => panic!("unexpected {other:?}"),
            })
            .map(|cursor| (cursor.series, cursor.index))
            .collect::<Vec<_>>(),
        [(0, 0), (0, 1), (1, 0), (1, 1), (0, 2), (0, 1)]
    );
    assert_screen(
        &mut session,
        &[
            "    ┊ ┌──────┐   ",
            "  ● ┊·│x 2   │●  ",
            "   ·◆ │›· a 2│   ",
            " ·· ┊ │ ● b 3│·  ",
            "·   ┊ └──────┘ ··",
        ],
    );
    // Escape clears the cursor, and a second Escape is left to the app.
    press(&mut session, KeySymbol::Escape);
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartCursor { cursor: None }]
    );
    assert_screen(&mut session, &PLAIN);
    // Stepping past the last X keeps the cursor in place.
    press(&mut session, KeySymbol::Left);
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartCursor {
            cursor: cursor(0, 4, 8.0, 0.0)
        }]
    );
    press(&mut session, KeySymbol::Right);
    assert_eq!(events(&mut session), []);
}

#[test]
fn the_wheel_zooms_around_the_pointer_within_the_limits() {
    let mut session = session(24, 7);
    session
        .submit(Node::interactive_chart(
            1,
            ticked(),
            ChartInteraction::default(),
        ))
        .unwrap();
    assert_screen(
        &mut session,
        &[
            "4│          ···         ",
            " │   ●   ···   ··   ●   ",
            " │    ···        ···    ",
            " │  ··         ●    ··  ",
            "0│··                  ··",
            " └──────────────────────",
            "  0                    8",
        ],
    );
    // Wheel up over plot column 5 zooms in and keeps its X under the pointer.
    let column = 2 + 5;
    let anchor = 5.0 / 21.0 * 8.0;
    assert_eq!(wheel(&mut session, column, 2, -1), Some(1));
    let zoomed = view(&session);
    assert!((zoomed.x_min - anchor / 4.0).abs() < 1e-9, "{zoomed:?}");
    // The zoomed X axis shows regenerated values; Y keeps its labels.
    assert_screen(
        &mut session,
        &[
            "4│           ···        ",
            " │  ●    ····   ····    ",
            " │    ···           ····",
            " │  ··            ●     ",
            "0│··                    ",
            " └──────────────────────",
            "  0.48              6.48",
        ],
    );
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartView {
            view: zoomed,
            zoomed: true
        }]
    );
    assert_eq!((zoomed.y_min, zoomed.y_max), (0.0, 4.0));
    assert!((zoomed.x_max - zoomed.x_min - 6.0).abs() < 1e-9);
    // The default limit stops at a 64th of the authored span.
    for _ in 0..40 {
        wheel(&mut session, column, 2, -1);
    }
    let deepest = view(&session);
    assert!(
        (deepest.x_max - deepest.x_min - 8.0 / 64.0).abs() < 1e-9,
        "{deepest:?}"
    );
    // Zooming out returns exactly to the authored range.
    for _ in 0..40 {
        wheel(&mut session, column, 2, 1);
    }
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 0.0, 4.0));
    assert!(!session.chart_state(1).unwrap().zoomed);
}

#[test]
fn dragging_pans_with_capture_and_reports_the_view_on_release() {
    let mut session = session(17, 6);
    mount_with_button(&mut session, ChartInteraction::default().with_max_zoom(4.0));
    session
        .set_chart_view(1, Some(ChartView::new(2.0, 6.0, 0.0, 4.0)))
        .unwrap();
    assert_eq!(events(&mut session), []);
    let left = PointerButton::Left;
    assert_eq!(
        pointer(&mut session, 8, 2, PointerKind::Down(left)),
        Some(1)
    );
    events(&mut session);
    // Moving four columns right shows one X unit earlier; the drag keeps
    // routing to the chart even over the button.
    assert_eq!(
        pointer(&mut session, 12, 5, PointerKind::Drag(left)),
        Some(1)
    );
    assert_eq!(view(&session), ChartView::new(1.0, 5.0, 0.0, 4.0));
    assert!(session.chart_state(1).unwrap().dragging);
    assert_eq!(events(&mut session), []);
    // Panning stops at the authored edge without shrinking the view.
    assert_eq!(
        pointer(&mut session, 16, 5, PointerKind::Drag(left)),
        Some(1)
    );
    assert_eq!(view(&session), ChartView::new(0.0, 4.0, 0.0, 4.0));
    assert_eq!(pointer(&mut session, 16, 5, PointerKind::Up(left)), Some(1));
    assert_eq!(
        events(&mut session),
        [WidgetOutcome::ChartView {
            view: ChartView::new(0.0, 4.0, 0.0, 4.0),
            zoomed: true
        }]
    );
    assert!(!session.chart_state(1).unwrap().dragging);
    // After the release the pointer reaches the button again.
    assert_eq!(pointer(&mut session, 1, 5, PointerKind::Move), Some(2));
}

#[test]
fn keys_zoom_pan_and_reset_the_view() {
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default());
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Character('+'));
    assert_eq!(view(&session), ChartView::new(1.0, 7.0, 0.0, 4.0));
    key_with(&mut session, KeySymbol::Character('+'), shift());
    assert_eq!(view(&session), ChartView::new(1.75, 6.25, 0.0, 4.0));
    press(&mut session, KeySymbol::Character('l'));
    assert_eq!(view(&session), ChartView::new(2.875, 7.375, 0.0, 4.0));
    key_with(&mut session, KeySymbol::Left, shift());
    key_with(&mut session, KeySymbol::Left, shift());
    assert_eq!(view(&session), ChartView::new(0.625, 5.125, 0.0, 4.0));
    press(&mut session, KeySymbol::Character('h'));
    assert_eq!(view(&session), ChartView::new(0.0, 4.5, 0.0, 4.0));
    // Y does not pan when only X zooms.
    press(&mut session, KeySymbol::Character('k'));
    press(&mut session, KeySymbol::Character('-'));
    assert_eq!(view(&session), ChartView::new(0.0, 6.0, 0.0, 4.0));
    press(&mut session, KeySymbol::Character('0'));
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 0.0, 4.0));
    let views: Vec<_> = events(&mut session)
        .into_iter()
        .map(|event| match event {
            WidgetOutcome::ChartView { view, zoomed } => (view.x_min, view.x_max, zoomed),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(
        views,
        [
            (1.0, 7.0, true),
            (1.75, 6.25, true),
            (2.875, 7.375, true),
            (1.75, 6.25, true),
            (0.625, 5.125, true),
            (0.0, 4.5, true),
            (0.0, 6.0, true),
            (0.0, 8.0, false),
        ]
    );
    // Home resets too, and nothing is reported when already at home.
    press(&mut session, KeySymbol::Character('+'));
    press(&mut session, KeySymbol::Home);
    press(&mut session, KeySymbol::Home);
    assert_eq!(events(&mut session).len(), 2);
    // Modified keys are left to the application.
    key_with(
        &mut session,
        KeySymbol::Character('+'),
        Modifiers {
            control: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(events(&mut session), []);
}

#[test]
fn stepping_the_cursor_past_the_view_pans_to_reveal_it() {
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default());
    session.focus(1).unwrap();
    session
        .set_chart_view(1, Some(ChartView::new(0.0, 3.0, 0.0, 4.0)))
        .unwrap();
    press(&mut session, KeySymbol::Right);
    press(&mut session, KeySymbol::Right);
    press(&mut session, KeySymbol::Right);
    assert_eq!(
        session.chart_state(1).unwrap().cursor,
        cursor(0, 2, 4.0, 4.0)
    );
    assert_eq!(view(&session), ChartView::new(1.0, 4.0, 0.0, 4.0));
    let outcomes = events(&mut session);
    assert_eq!(
        outcomes.last(),
        Some(&WidgetOutcome::ChartView {
            view: ChartView::new(1.0, 4.0, 0.0, 4.0),
            zoomed: true
        })
    );
}

#[test]
fn a_selection_drag_paints_a_band_and_zooms_to_it() {
    let mut session = session(17, 5);
    mount(
        &mut session,
        ChartInteraction::default().with_drag(ChartDrag::Select),
    );
    let left = PointerButton::Left;
    pointer(&mut session, 4, 1, PointerKind::Down(left));
    pointer(&mut session, 8, 3, PointerKind::Drag(left));
    let frame = session.draw().unwrap();
    let reversed: Vec<u16> = (0..17)
        .filter(|&column| frame.text_attributes(column, 0).unwrap().reverse)
        .collect();
    assert_eq!(reversed, [4, 5, 6, 7, 8]);
    assert!(session.chart_state(1).unwrap().dragging);
    pointer(&mut session, 8, 3, PointerKind::Up(left));
    assert_eq!(view(&session), ChartView::new(2.0, 4.0, 0.0, 4.0));
    let frame = session.draw().unwrap();
    assert!((0..17).all(|column| !frame.text_attributes(column, 0).unwrap().reverse));
    let outcomes = events(&mut session);
    assert_eq!(
        outcomes.last(),
        Some(&WidgetOutcome::ChartView {
            view: ChartView::new(2.0, 4.0, 0.0, 4.0),
            zoomed: true
        })
    );
    // A click without movement selects a point and keeps the view.
    pointer(&mut session, 8, 3, PointerKind::Down(left));
    pointer(&mut session, 8, 3, PointerKind::Up(left));
    assert_eq!(view(&session), ChartView::new(2.0, 4.0, 0.0, 4.0));
}

#[test]
fn y_zoom_and_pan_follow_rows() {
    let mut session = session(17, 5);
    mount(
        &mut session,
        ChartInteraction::default().with_zoom(ChartZoom::Y),
    );
    // Wheel up on the top row zooms Y around 4 and leaves X alone.
    wheel(&mut session, 8, 0, -1);
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 1.0, 4.0));
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Character('j'));
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 0.25, 3.25));
    key_with(&mut session, KeySymbol::Up, shift());
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 1.0, 4.0));
    // X keys do not pan, and dragging down one row shows higher values.
    press(&mut session, KeySymbol::Character('l'));
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 1.0, 4.0));
    drag(&mut session, (8, 2), (8, 1));
    assert_eq!(view(&session), ChartView::new(0.0, 8.0, 0.25, 3.25));
}

#[test]
fn programmatic_views_clamp_reset_and_reject_bad_input() {
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default().with_max_zoom(4.0));
    assert!(
        session
            .set_chart_view(1, Some(ChartView::new(-4.0, 1.0, 1.0, 3.0)))
            .unwrap()
    );
    assert_eq!(view(&session), ChartView::new(0.0, 5.0, 1.0, 3.0));
    // The zoom limit widens a range that is too narrow.
    session
        .set_chart_view(1, Some(ChartView::new(7.0, 7.5, 0.0, 4.0)))
        .unwrap();
    assert_eq!(view(&session), ChartView::new(6.0, 8.0, 0.0, 4.0));
    assert!(session.set_chart_view(1, None).unwrap());
    assert!(!session.set_chart_view(1, None).unwrap());
    assert_eq!(events(&mut session), []);
    for bad in [
        ChartView::new(f64::NAN, 1.0, 0.0, 1.0),
        ChartView::new(2.0, 1.0, 0.0, 1.0),
        ChartView::new(0.0, f64::INFINITY, 0.0, 1.0),
    ] {
        assert!(matches!(
            session.set_chart_view(1, Some(bad)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
    session
        .submit(Node::chart_presentation(1, chart()))
        .unwrap();
    assert!(matches!(
        session.set_chart_view(1, None),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(1)))
    ));
    assert!(session.chart_state(1).is_err());
}

#[test]
fn keyed_resubmission_keeps_the_users_view_and_cursor() {
    let mut session = session(17, 5);
    mount(&mut session, ChartInteraction::default());
    pointer(&mut session, 9, 3, PointerKind::Move);
    session
        .set_chart_view(1, Some(ChartView::new(2.0, 6.0, 0.0, 4.0)))
        .unwrap();
    mount(&mut session, ChartInteraction::default());
    let state = session.chart_state(1).unwrap();
    assert_eq!(state.view, ChartView::new(2.0, 6.0, 0.0, 4.0));
    assert_eq!(state.cursor, cursor(0, 2, 4.0, 4.0));
    // A new range clamps the kept view; a missing point drops the cursor.
    let mut shorter = chart();
    shorter.x = ChartAxis::new(0.0, 5.0);
    shorter.datasets[0].points.truncate(2);
    session
        .submit(Node::interactive_chart(
            1,
            shorter.clone(),
            ChartInteraction::default(),
        ))
        .unwrap();
    let state = session.chart_state(1).unwrap();
    assert_eq!(state.view, ChartView::new(1.0, 5.0, 0.0, 4.0));
    assert_eq!(state.cursor, None);
    // An unzoomed chart follows its new authored range.
    session.set_chart_view(1, None).unwrap();
    let mut longer = shorter;
    longer.x = ChartAxis::new(0.0, 12.0);
    session
        .submit(Node::interactive_chart(
            1,
            longer,
            ChartInteraction::default(),
        ))
        .unwrap();
    assert_eq!(view(&session), ChartView::new(0.0, 12.0, 0.0, 4.0));
}

#[test]
fn edge_cases_render_without_panicking() {
    // No datasets: hovering selects nothing.
    let mut session = session(10, 4);
    let empty = ChartPresentation::new(4, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
        .without_legend();
    session
        .submit(Node::interactive_chart(
            1,
            empty,
            ChartInteraction::default(),
        ))
        .unwrap();
    pointer(&mut session, 3, 1, PointerKind::Move);
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Right);
    assert_eq!(events(&mut session), []);
    assert_eq!(screen(&mut session), ["          "; 4]);
    // One point with negative values, in a one-cell chart.
    let single = ChartPresentation::new(1, ChartAxis::new(-10.0, -2.0), ChartAxis::new(-5.0, -1.0))
        .without_legend()
        .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, [(-6.0, -3.0)]));
    let mut tiny = self::session(1, 1);
    tiny.submit(Node::interactive_chart(
        1,
        single.clone(),
        ChartInteraction::default(),
    ))
    .unwrap();
    pointer(&mut tiny, 0, 0, PointerKind::Move);
    wheel(&mut tiny, 0, 0, -1);
    assert_eq!(
        tiny.chart_state(1).unwrap().cursor,
        cursor(0, 0, -6.0, -3.0)
    );
    assert_eq!(screen(&mut tiny), ["◆"]);
    // A narrow chart keeps the guide and omits a tooltip that cannot fit.
    let mut narrow = self::session(6, 3);
    let mut three = single;
    three.rows = 3;
    narrow
        .submit(Node::interactive_chart(
            1,
            three,
            ChartInteraction::default(),
        ))
        .unwrap();
    pointer(&mut narrow, 2, 1, PointerKind::Move);
    assert_screen(&mut narrow, &["   ┊  ", "   ◆  ", "   ┊  "]);
    // Extreme ranges zoom and pan without overflowing.
    let huge = ChartPresentation::new(
        5,
        ChartAxis::new(-f64::MAX, f64::MAX),
        ChartAxis::new(-1e300, 1e300),
    )
    .without_legend()
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Line,
        [(-f64::MAX, -1e300), (0.0, 1e300), (f64::MAX, 0.0)],
    ));
    let mut wide = self::session(17, 5);
    wide.submit(Node::interactive_chart(
        1,
        huge,
        ChartInteraction::default(),
    ))
    .unwrap();
    wheel(&mut wide, 4, 2, -1);
    wide.focus(1).unwrap();
    press(&mut wide, KeySymbol::Character('l'));
    press(&mut wide, KeySymbol::Right);
    let state = wide.chart_state(1).unwrap();
    let v = state.view;
    assert!(
        [v.x_min, v.x_max, v.y_min, v.y_max]
            .iter()
            .all(|value| value.is_finite())
            && v.x_min < v.x_max
            && v.y_min < v.y_max,
        "{state:?}"
    );
    assert!(state.zoomed);
    screen(&mut wide);
}

#[test]
fn invalid_interactive_charts_are_rejected() {
    let mut session = session(17, 5);
    for interaction in [
        ChartInteraction::default().with_max_zoom(0.5),
        ChartInteraction::default().with_max_zoom(f64::NAN),
        ChartInteraction::default().with_max_zoom(f64::INFINITY),
    ] {
        assert!(matches!(
            session.submit(Node::interactive_chart(1, chart(), interaction)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
    let mut nan = chart();
    nan.datasets[0].points.push((f64::NAN, 1.0));
    assert!(matches!(
        session.submit(Node::interactive_chart(1, nan, ChartInteraction::default())),
        Err(Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
    // A live chart's X axis follows its data, so it cannot also zoom and pan.
    let mut live = chart();
    live.live = Some(termite::ChartLive::default());
    assert!(matches!(
        session.submit(Node::interactive_chart(
            1,
            live,
            ChartInteraction::default()
        )),
        Err(Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
}

#[test]
fn stylesheet_parts_paint_the_crosshair_cursor_tooltip_and_selection() {
    let mut session = session(17, 5);
    session
        .set_stylesheet(
            "Chart { chart-crosshair-color: #00ff00; chart-cursor-color: #ff0000; \
             chart-tooltip-background: #0000ff; chart-selection-background: #ffff00; }",
        )
        .unwrap();
    mount(
        &mut session,
        ChartInteraction::default().with_drag(ChartDrag::Select),
    );
    pointer(&mut session, 9, 3, PointerKind::Move);
    let frame = session.draw().unwrap();
    let style = |column, row| frame.cell(column, row).unwrap().style;
    assert_eq!(frame.cell(8, 4).unwrap().symbol, "┊");
    assert_eq!(style(8, 4).foreground, Color::Rgb(0, 255, 0));
    assert_eq!(frame.cell(8, 0).unwrap().symbol, "◆");
    assert_eq!(style(8, 0).foreground, Color::Rgb(255, 0, 0));
    assert_eq!(style(10, 0).background, Color::Rgb(0, 0, 255));
    assert_eq!(style(13, 2).background, Color::Rgb(0, 0, 255));
    let left = PointerButton::Left;
    pointer(&mut session, 1, 1, PointerKind::Down(left));
    pointer(&mut session, 3, 1, PointerKind::Drag(left));
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(2, 4).unwrap().style.background,
        Color::Rgb(255, 255, 0)
    );
    assert_eq!(frame.cell(12, 4).unwrap().style.background, Color::Default);
}

fn scene(interactive: Value) -> Value {
    json!({"op": "submit", "root": {"kind": "chart", "key": 1, "interactive": interactive,
    "presentation": {
        "rows": 5, "legend": null,
        "x": {"min": 0, "max": 8}, "y": {"min": 0, "max": 4},
        "datasets": [
            {"name": "a", "kind": "line", "points": [
                {"x": 0, "y": 0}, {"x": 2, "y": 2}, {"x": 4, "y": 4}, {"x": 6, "y": 2}, {"x": 8, "y": 0}]},
            {"name": "b", "kind": "scatter", "points": [
                {"x": 1, "y": 3}, {"x": 5, "y": 1}, {"x": 7, "y": 3}]},
        ]}}})
}

fn run(session: &mut Session, request: Value) -> Result<Value, String> {
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

#[test]
fn the_scene_protocol_matches_the_rust_api() {
    let mut scene_session = session(17, 5);
    run(&mut scene_session, scene(json!(true))).unwrap();
    let mut rust = session(17, 5);
    mount(&mut rust, ChartInteraction::default());
    for session in [&mut scene_session, &mut rust] {
        pointer(session, 9, 3, PointerKind::Move);
    }
    assert_eq!(screen(&mut scene_session), screen(&mut rust));
    assert_eq!(
        run(&mut scene_session, json!({"op": "widget_state", "key": 1})).unwrap(),
        json!({"kind": "chart", "interactive": true, "zoomed": false, "dragging": false,
            "view": {"x_min": 0.0, "x_max": 8.0, "y_min": 0.0, "y_max": 4.0},
            "home": {"x_min": 0.0, "x_max": 8.0, "y_min": 0.0, "y_max": 4.0},
            "cursor": {"series": 0, "index": 2, "x": 4.0, "y": 4.0}})
    );
    assert_eq!(
        run(&mut scene_session, json!({"op": "poll_widget"})).unwrap(),
        json!({"key": 1, "generation": 1, "outcome": {"kind": "chart_cursor",
            "cursor": {"series": 0, "index": 2, "x": 4.0, "y": 4.0}}})
    );
    // Partial views keep the other bounds; null restores the authored range.
    assert_eq!(
        run(
            &mut scene_session,
            json!({"op": "set_chart_view", "key": 1, "view": {"x_min": 2, "x_max": 6}})
        )
        .unwrap(),
        json!({"changed": true, "view": {"x_min": 2.0, "x_max": 6.0, "y_min": 0.0, "y_max": 4.0}})
    );
    assert_eq!(
        run(
            &mut scene_session,
            json!({"op": "set_chart_view", "key": 1, "view": null})
        )
        .unwrap(),
        json!({"changed": true, "view": {"x_min": 0.0, "x_max": 8.0, "y_min": 0.0, "y_max": 4.0}})
    );
    // Options select the guides, zoom axes, drag and limit.
    let mut options = session(17, 5);
    run(
        &mut options,
        scene(json!({"crosshair": "both", "tooltip": false, "zoom": "both", "drag": "select", "max_zoom": 8})),
    )
    .unwrap();
    let mut rust = session(17, 5);
    mount(
        &mut rust,
        ChartInteraction::default()
            .with_crosshair(ChartCrosshair::Both)
            .with_tooltip(false)
            .with_zoom(ChartZoom::Both)
            .with_drag(ChartDrag::Select)
            .with_max_zoom(8.0),
    );
    for session in [&mut options, &mut rust] {
        pointer(session, 9, 3, PointerKind::Move);
        wheel(session, 9, 3, -1);
    }
    assert_eq!(screen(&mut options), screen(&mut rust));
    assert_eq!(
        options.chart_state(1).unwrap(),
        rust.chart_state(1).unwrap()
    );
    // `false` is the plain presentation.
    let mut off = session(17, 5);
    run(&mut off, scene(json!(false))).unwrap();
    let mut plain = session(17, 5);
    let mut request = scene(json!(false));
    request["root"]
        .as_object_mut()
        .unwrap()
        .remove("interactive");
    run(&mut plain, request).unwrap();
    let state = run(&mut off, json!({"op": "widget_state", "key": 1})).unwrap();
    assert_eq!(state.get("interactive"), None);
    assert_eq!(
        state,
        run(&mut plain, json!({"op": "widget_state", "key": 1})).unwrap()
    );
    assert_eq!(screen(&mut off), PLAIN);
}

#[test]
fn the_scene_protocol_rejects_invalid_interaction() {
    let mut session = session(17, 5);
    for interactive in [
        json!({"zoom": "z"}),
        json!({"unknown": true}),
        json!({"max_zoom": 0}),
        json!("yes"),
    ] {
        assert!(
            run(&mut session, scene(interactive.clone())).is_err(),
            "{interactive}"
        );
    }
    let legacy = json!({"op": "submit", "root": {"kind": "chart", "key": 1, "interactive": true,
        "chart": {"x": {"min": 0, "max": 1}, "y": {"min": 0, "max": 1}, "rows": 3, "series": []}}});
    assert!(run(&mut session, legacy).is_err());
    let mut live = scene(json!(true));
    live["root"]["presentation"]["live"] = json!({"follow": true});
    assert!(run(&mut session, live).is_err());
    run(&mut session, scene(json!(true))).unwrap();
    for request in [
        json!({"op": "set_chart_view", "key": 1, "view": {"x_min": 5, "x_max": 1}}),
        json!({"op": "set_chart_view", "key": 1, "view": {"x_min": 1, "other": 2}}),
        json!({"op": "set_chart_view", "key": 2, "view": null}),
    ] {
        assert!(run(&mut session, request.clone()).is_err(), "{request}");
    }
}

#[test]
fn monochrome_sessions_keep_the_crosshair_legible() {
    let mut session = session(17, 5);
    run(
        &mut session,
        json!({"op": "color_depth", "depth": "monochrome"}),
    )
    .unwrap();
    mount(&mut session, ChartInteraction::default());
    pointer(&mut session, 9, 3, PointerKind::Move);
    assert_screen(&mut session, &HOVERED);
}
