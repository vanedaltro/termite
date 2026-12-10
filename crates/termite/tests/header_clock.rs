use std::{num::NonZeroU16, time::Duration};

use termite::{
    ClockFormat, ClockFormatError, Error, HeaderAction, HeaderClock, HeaderOptions, Node,
    RenderedFrame, Session, Size, Theme, ViewError, WallTime, document,
};

fn row(frame: &RenderedFrame, row: u16) -> String {
    let columns = usize::from(frame.size().columns);
    frame.cells()[usize::from(row) * columns..][..columns]
        .iter()
        .map(|cell| cell.symbol.as_str())
        .collect()
}

fn header(clock: Option<HeaderClock>) -> Node {
    Node::header_with_action(
        1,
        HeaderOptions::default(),
        HeaderAction {
            label: "+".into(),
            action: 7,
        },
    )
    .with_header_clock(clock)
}

#[test]
fn an_absent_clock_keeps_the_legacy_header_snapshot() {
    let mut legacy = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    legacy
        .submit(Node::header_with_action(
            1,
            HeaderOptions::default(),
            HeaderAction {
                label: "+".into(),
                action: 7,
            },
        ))
        .unwrap();
    let mut configured = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    configured.submit(header(None)).unwrap();
    assert_eq!(legacy.draw().unwrap(), configured.draw().unwrap());
    assert_eq!(configured.header_clock(1).unwrap(), None);
}

#[test]
fn blank_and_visible_slots_share_title_bounds_and_render_controlled_time() {
    let mut session = Session::headless(Size::new(24, 1), Theme::default()).unwrap();
    session.set_title("A long application title").unwrap();
    session
        .set_wall_time(WallTime::parse("2024-12-31T23:59:59+00:00").unwrap())
        .unwrap();
    session
        .submit(header(Some(
            HeaderClock::new(ClockFormat::parse("%H:%M").unwrap())
                .with_width(NonZeroU16::new(7).unwrap()),
        )))
        .unwrap();
    let visible = row(&session.draw().unwrap(), 0);
    assert_eq!(visible, "+ A long applica… 23:59 ");
    session.advance_clock(Duration::from_secs(1)).unwrap();
    assert_eq!(row(&session.draw().unwrap(), 0), "+ A long applica… 00:00 ");
    assert!(
        session
            .set_header_clock(
                1,
                HeaderClock::blank().with_width(NonZeroU16::new(7).unwrap())
            )
            .unwrap()
    );
    let blank = row(&session.draw().unwrap(), 0);
    assert_eq!(blank, "+ A long applica…       ");
    assert_eq!(blank[..blank.len() - 7], visible[..visible.len() - 7]);
}

#[test]
fn runtime_clock_changes_reject_wrong_targets() {
    let mut session = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    session
        .submit(Node::column(
            9,
            vec![header(Some(HeaderClock::default())), Node::label(2, "x")],
        ))
        .unwrap();
    assert!(matches!(
        session.set_header_clock(2, HeaderClock::default()),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(2)))
    ));
    assert!(matches!(
        session.header_clock(42),
        Err(Error::InvalidView(ViewError::UnknownComponent(42)))
    ));
    assert!(!session.set_header_clock(1, HeaderClock::default()).unwrap());
}

#[test]
fn malformed_document_updates_leave_the_previous_clock_and_wall_time() {
    let mut session = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    document::execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"header","key":1,"clock":{"format":"%H:%M"}}}"#,
    )
    .unwrap();
    document::execute(
        &mut session,
        r#"{"op":"set_wall_time","time":"2024-06-01T12:30:00+02:00"}"#,
    )
    .unwrap();
    for request in [
        r#"{"op":"set_header_clock","key":1,"clock":{"format":"%H:%Q"}}"#,
        r#"{"op":"set_header_clock","key":1,"clock":{"format":"%H%"}}"#,
        r#"{"op":"set_header_clock","key":1,"clock":{"format":"%H\n%M"}}"#,
        r#"{"op":"set_header_clock","key":1,"clock":{"width":0}}"#,
        r#"{"op":"set_header_clock","key":1,"clock":{"colour":"red"}}"#,
        r#"{"op":"set_wall_time","time":"2024-06-01T12:30:00Z"}"#,
        r#"{"op":"set_wall_time","time":"2023-02-29T00:00:00+00:00"}"#,
        r#"{"op":"set_wall_time","time":"2024-06-01T12:30:00+24:00"}"#,
    ] {
        assert!(
            document::execute(&mut session, request).is_err(),
            "{request}"
        );
    }
    assert!(
        document::execute(
            &mut session,
            r#"{"op":"submit","root":{"kind":"header","key":1,"clock":{"format":"%Q"}}}"#,
        )
        .is_err()
    );
    assert_eq!(
        session.header_clock(1).unwrap(),
        Some(HeaderClock::new(ClockFormat::parse("%H:%M").unwrap()))
    );
    assert_eq!(
        session.wall_time().unwrap().to_rfc3339(),
        "2024-06-01T12:30:00+02:00"
    );
    let frame = session.draw().unwrap();
    assert!(row(&frame, 0).ends_with("  12:30   "));
}

#[test]
fn replacing_the_wall_time_keeps_scheduler_time() {
    use termite::RuntimeEvent;

    let mut session = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    session.submit(Node::label(1, "owner")).unwrap();
    let ticket = session
        .schedule_timer(1, Duration::from_millis(1500), None, 3)
        .unwrap();
    session.advance_clock(Duration::from_secs(1)).unwrap();
    assert_eq!(
        session.wall_time().unwrap().to_rfc3339(),
        "1970-01-01T00:00:01+00:00"
    );
    session
        .set_wall_time(WallTime::parse("2000-01-01T00:00:00-08:00").unwrap())
        .unwrap();
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert!(matches!(
        session.poll_runtime().unwrap(),
        Some(RuntimeEvent::Timer { id, .. }) if id == ticket
    ));
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(
        session.wall_time().unwrap().to_rfc3339(),
        "2000-01-01T00:00:01-08:00"
    );
    assert_eq!(session.wall_time().unwrap().zone(), "UTC-08:00");
}

#[test]
fn clock_formats_report_their_rejections() {
    assert_eq!(
        ClockFormat::parse("%H %E"),
        Err(ClockFormatError::Unsupported {
            index: 3,
            directive: 'E'
        })
    );
    let clock = HeaderClock::default();
    assert_eq!(clock.width.get(), 10);
    assert_eq!(clock.format.source(), "%X");
    assert_eq!(
        clock.text(&WallTime::new(3661, 0).unwrap()).as_deref(),
        Some("01:01:01")
    );
    assert_eq!(HeaderClock::blank().text(&WallTime::EPOCH), None);
}

#[test]
fn alloc_only_callers_render_a_supplied_clock_value() {
    use termite::{CellBuffer, Rect, RichText, Style, TextAlign};

    let time = WallTime::new(86_399, 3600).unwrap();
    let format = ClockFormat::parse("%H:%M:%S").unwrap();
    let mut buffer = CellBuffer::new(Size::new(10, 1)).unwrap();
    let mut text = RichText::plain(format.format(&time));
    text.align = TextAlign::Center;
    let screen = Rect::new(0, 0, 10, 1);
    buffer.paint(&text, screen, screen, Style::default());
    let painted: String = (0..10)
        .map(|column| buffer.cell(column, 0).unwrap().symbol.clone())
        .collect();
    assert_eq!(painted, " 00:59:59 ");

    let mut session = Session::headless(Size::new(10, 1), Theme::default()).unwrap();
    session.set_title("").unwrap();
    session.set_wall_time(time).unwrap();
    session
        .submit(
            Node::header(1, HeaderOptions::default()).with_header_clock(HeaderClock::new(format)),
        )
        .unwrap();
    assert_eq!(row(&session.draw().unwrap(), 0), painted);
}
