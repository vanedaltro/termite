use std::time::Duration;

use termite::{
    Color, Error, GradientStop, Node, ProgressBar, ProgressBarSegment, RenderedFrame, Session,
    Size, TextStyle, Theme, ViewError, document, eta_text,
};

fn row(frame: &RenderedFrame, row: u16) -> String {
    let columns = usize::from(frame.size().columns);
    frame.cells()[usize::from(row) * columns..][..columns]
        .iter()
        .map(|cell| cell.symbol.as_str())
        .collect()
}

fn red_to_blue() -> Vec<GradientStop> {
    GradientStop::even(&[Color::Rgb(255, 0, 0), Color::Rgb(0, 0, 255)])
}

#[test]
fn rust_builders_render_the_gradient_track_and_status_slots() {
    let mut session = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    let green = ProgressBarSegment::new(TextStyle {
        foreground: Some(Color::Rgb(0, 255, 0)),
        ..TextStyle::default()
    });
    let mut track = ProgressBarSegment::new(TextStyle {
        foreground: Some(Color::Indexed(3)),
        ..TextStyle::default()
    });
    track.attributes.dim = Some(true);
    session
        .submit(Node::column(
            1,
            vec![
                Node::progress_bar(
                    2,
                    ProgressBar::new(4.5, Some(8.0))
                        .with_gradient(red_to_blue())
                        .with_segments(green, track),
                ),
                Node::progress_bar(
                    3,
                    ProgressBar::new(1.0, Some(4.0)).with_slots(false, true, false),
                ),
            ],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), "━━━━━╸━━━━  56% --:--:--");
    assert_eq!(row(&frame, 1), "  25%                   ");
    // Every filled cell samples the gradient instead of the green fill.
    let colors: Vec<_> = (0..6)
        .map(|column| frame.cell(column, 0).unwrap().style.foreground)
        .collect();
    assert_eq!(colors[0], Color::Rgb(85, 0, 170));
    assert_eq!(colors[5], Color::Rgb(226, 0, 28));
    assert!(colors.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(
        frame.cell(6, 0).unwrap().style.foreground,
        Color::Indexed(3)
    );
    assert!(frame.text_attributes(6, 0).unwrap().dim);
    assert!(!frame.text_attributes(0, 0).unwrap().dim);
}

#[test]
fn the_existing_progress_scene_is_unchanged() {
    let mut session = Session::headless(Size::new(24, 1), Theme::default()).unwrap();
    document::execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"progress","key":1,"label":"Load","position":1,"total":2,"columns":4}}"#,
    )
    .unwrap();
    assert_eq!(row(&session.draw().unwrap(), 0), "Load ██░░ 50%           ");
}

#[test]
fn totals_distinguish_unknown_zero_and_clamped_progress() {
    assert_eq!(ProgressBar::new(3.0, None).ratio(), None);
    assert_eq!(ProgressBar::new(3.0, None).percentage_text(), "--%");
    assert_eq!(ProgressBar::new(3.0, Some(0.0)).percentage_text(), "100%");
    assert_eq!(ProgressBar::new(9.0, Some(4.0)).percentage_text(), "100%");
    assert_eq!(ProgressBar::new(1.0, Some(8.0)).percentage_text(), "12%");
    assert_eq!(ProgressBar::new(0.0, Some(1.0)).eta(Duration::ZERO), None);
}

#[test]
fn eta_text_follows_the_upstream_status_format() {
    assert_eq!(eta_text(None), "--:--:--");
    assert_eq!(eta_text(Some(0)), "00:00:00");
    assert_eq!(eta_text(Some(3_723)), "01:02:03");
    assert_eq!(eta_text(Some(99 * 3_600 + 59 * 60 + 59)), "99:59:59");
    assert_eq!(eta_text(Some(100 * 3_600)), "100h");
    assert_eq!(eta_text(Some(999_999 * 3_600 + 3_599)), "999999h");
    assert_eq!(eta_text(Some(1_000_000 * 3_600)), "+999999h");
}

#[test]
fn eta_resets_on_total_change_regression_and_remount() {
    let mut session = Session::headless(Size::new(24, 1), Theme::default()).unwrap();
    let submit = |session: &mut Session, progress, total| {
        session
            .submit(Node::progress_bar(1, ProgressBar::new(progress, total)))
            .unwrap();
        row(&session.draw().unwrap(), 0)
    };
    submit(&mut session, 0.0, Some(100.0));
    session.advance_clock(Duration::from_secs(2)).unwrap();
    assert!(submit(&mut session, 20.0, Some(100.0)).ends_with("00:00:08"));
    // Moving backwards discards the samples, like the upstream estimator.
    session.advance_clock(Duration::from_secs(1)).unwrap();
    assert!(submit(&mut session, 10.0, Some(100.0)).ends_with("--:--:--"));
    session.advance_clock(Duration::from_secs(1)).unwrap();
    assert!(submit(&mut session, 20.0, Some(100.0)).ends_with("00:00:08"));
    // Resubmitting the same value is not a new sample.
    session.advance_clock(Duration::from_secs(4)).unwrap();
    assert!(submit(&mut session, 20.0, Some(100.0)).ends_with("00:00:04"));
    // Less than a second of samples cannot estimate a speed.
    submit(&mut session, 20.0, Some(50.0));
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert!(submit(&mut session, 30.0, Some(50.0)).ends_with("--:--:--"));
    session.submit(Node::label(1, "replaced")).unwrap();
    session.advance_clock(Duration::from_secs(2)).unwrap();
    assert!(submit(&mut session, 40.0, Some(50.0)).ends_with("--:--:--"));
}

#[test]
fn invalid_values_and_gradients_are_rejected() {
    let invalid = [
        ProgressBar::new(f64::NAN, Some(1.0)),
        ProgressBar::new(-1.0, Some(1.0)),
        ProgressBar::new(1.0, Some(f64::INFINITY)),
        ProgressBar::new(1.0, Some(-2.0)),
        ProgressBar::new(1.0, Some(2.0))
            .with_gradient(vec![GradientStop::new(0.0, Color::Rgb(1, 2, 3))]),
        ProgressBar::new(1.0, Some(2.0)).with_gradient(vec![
            GradientStop::new(0.1, Color::Rgb(1, 2, 3)),
            GradientStop::new(1.0, Color::Rgb(1, 2, 3)),
        ]),
        ProgressBar::new(1.0, Some(2.0)).with_gradient(vec![
            GradientStop::new(0.0, Color::Rgb(1, 2, 3)),
            GradientStop::new(0.8, Color::Rgb(1, 2, 3)),
            GradientStop::new(0.4, Color::Rgb(1, 2, 3)),
            GradientStop::new(1.0, Color::Rgb(1, 2, 3)),
        ]),
        ProgressBar::new(1.0, Some(2.0))
            .with_gradient(GradientStop::even(&[Color::Default, Color::Cyan])),
    ];
    let mut session = Session::headless(Size::new(24, 1), Theme::default()).unwrap();
    session
        .submit(Node::progress_bar(1, ProgressBar::new(1.0, Some(2.0))))
        .unwrap();
    for bar in invalid {
        assert!(
            matches!(
                session.submit(Node::progress_bar(1, bar.clone())),
                Err(Error::InvalidView(ViewError::InvalidWidget(1)))
            ),
            "{bar:?}"
        );
    }
    assert_eq!(row(&session.draw().unwrap(), 0), "━━━━━╺━━━━  50% --:--:--");
}

#[test]
fn malformed_progress_documents_keep_the_previous_scene() {
    let mut session = Session::headless(Size::new(24, 1), Theme::default()).unwrap();
    document::execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"progress_bar","key":1,"progress":1,"total":2}}"#,
    )
    .unwrap();
    for root in [
        r#"{"kind":"progress_bar","key":1,"progress":-1,"total":2}"#,
        r#"{"kind":"progress_bar","key":1,"progress":1,"total":-2}"#,
        r#"{"kind":"progress_bar","key":1,"progress":"1"}"#,
        r#"{"kind":"progress_bar","key":1,"gradient":[33488896]}"#,
        r#"{"kind":"progress_bar","key":1,"gradient":[33488896,{"position":1,"color":16777471}]}"#,
        r#"{"kind":"progress_bar","key":1,"gradient":[{"position":0,"color":33488896},{"position":0.5,"color":16777471}]}"#,
        r#"{"kind":"progress_bar","key":1,"gradient":[0,16777471]}"#,
        r#"{"kind":"progress_bar","key":1,"gradient":[3,16777471]}"#,
        r#"{"kind":"progress_bar","key":1,"bar":{"symbol":"="}}"#,
    ] {
        let request = format!(r#"{{"op":"submit","root":{root}}}"#);
        assert!(document::execute(&mut session, &request).is_err(), "{root}");
    }
    assert_eq!(row(&session.draw().unwrap(), 0), "━━━━━╺━━━━  50% --:--:--");
}

#[test]
fn narrow_widths_reserve_slots_before_the_track() {
    let mut session = Session::headless(Size::new(14, 1), Theme::default()).unwrap();
    session
        .submit(Node::progress_bar(1, ProgressBar::new(1.0, Some(2.0))))
        .unwrap();
    assert_eq!(row(&session.draw().unwrap(), 0), "  50% --:--:--");
    session
        .submit(Node::progress_bar(
            1,
            ProgressBar::new(1.0, Some(2.0)).with_slots(true, false, false),
        ))
        .unwrap();
    assert_eq!(row(&session.draw().unwrap(), 0), "━━━━━━━╺━━━━━━");
    session
        .submit(Node::progress_bar(
            1,
            ProgressBar::new(1.0, Some(1.0)).with_slots(false, false, false),
        ))
        .unwrap();
    assert_eq!(row(&session.draw().unwrap(), 0), "              ");
}
