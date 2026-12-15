use termite::InteractionInput;
use termite::{Error, Node, ScreenKind, ScrollAnchor, Session, Size, Theme, ViewError, document};

fn feed(rows: u16) -> Node {
    feed_at(rows, 0)
}

/// A scroll node's authored offset applies on every submit, as before anchoring.
fn feed_at(rows: u16, y: u16) -> Node {
    Node::scroll(
        1,
        Size::new(8, rows),
        0,
        y,
        Node::column(
            2,
            (0..rows)
                .map(|row| Node::label(10 + u64::from(row), format!("R{row:02}")))
                .collect(),
        ),
    )
}

#[test]
fn anchoring_rejects_unknown_and_non_scrolling_components_without_moving() {
    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    session.submit(feed(10)).unwrap();
    assert!(matches!(
        session.anchor_scroll(99, true),
        Err(Error::InvalidView(ViewError::UnknownComponent(99)))
    ));
    assert!(matches!(
        session.anchor_scroll(10, true),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(10)))
    ));
    assert!(matches!(
        session.scroll_anchor(99),
        Err(Error::InvalidView(ViewError::UnknownComponent(99)))
    ));
    assert_eq!(session.scroll_anchor(10).unwrap(), None);
    assert_eq!(session.scroll_anchor(1).unwrap(), None);
    for request in [
        r#"{"op":"anchor_scroll","key":1,"anchor":"yes"}"#,
        r#"{"op":"anchor_scroll","key":1,"follow":true}"#,
        r#"{"op":"anchor_scroll","anchor":true}"#,
        r#"{"op":"anchor_scroll","key":10}"#,
    ] {
        assert!(
            document::execute(&mut session, request).is_err(),
            "{request}"
        );
    }
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
    assert_eq!(session.scroll_anchor(1).unwrap(), None);
    // Clearing an anchor that was never set is accepted and changes nothing.
    session.anchor_scroll(1, false).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
}

#[test]
fn native_anchor_follows_growth_until_released_and_resumes_at_the_end() {
    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    session.submit(feed(6)).unwrap();
    session.anchor_scroll(1, true).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 2);
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session.submit(feed(9)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 5);
    assert_eq!(session.draw().unwrap().cell(2, 3).unwrap().symbol(), "8");

    session.scroll_to(1, 0, 4).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Released)
    );
    session.submit(feed_at(12, 4)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 4);
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Released)
    );

    // A scroll that stays at the end keeps following.
    session.scroll_to(1, 0, u16::MAX).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session
        .scroll_by(1, None, Some(5), Default::default())
        .unwrap();
    session.submit(feed(13)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 9);

    // Resizing the viewport keeps a following region at its new end.
    session
        .inject_interaction(InteractionInput::Resize {
            columns: 8,
            rows: 6,
        })
        .unwrap();
    session
        .poll_interaction(std::time::Duration::ZERO)
        .map(outcome)
        .unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 7);
    session
        .inject_interaction(InteractionInput::Resize {
            columns: 8,
            rows: 3,
        })
        .unwrap();
    session
        .poll_interaction(std::time::Duration::ZERO)
        .map(outcome)
        .unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 10);
}

#[test]
fn anchors_follow_locked_axes_and_belong_to_their_screen() {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session
        .set_stylesheet("#feed { overflow-y: hidden; }")
        .unwrap();
    let column = |rows: u64| {
        Node::column(
            1,
            (0..rows)
                .map(|row| Node::label(10 + row, format!("L{row}")))
                .collect(),
        )
        .with_id("feed")
    };
    session.submit(column(5)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().max_y, 2);
    // Ordinary scrolling respects the lock, but the anchor tracks the geometric end.
    session.scroll_to(1, 0, 2).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
    session.anchor_scroll(1, true).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 2);
    session.submit(column(7)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 4);

    // A pushed screen's region with the same key is a different component.
    session
        .push_screen("other", ScreenKind::Screen, column(6))
        .unwrap();
    assert_eq!(session.scroll_anchor(1).unwrap(), None);
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
    session.pop_screen(None).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session.submit(column(9)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 6);
}

#[test]
fn anchors_on_screens_sharing_a_key_stay_separate() {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session
        .set_stylesheet("#feed { overflow-y: auto; }")
        .unwrap();
    let column = |rows: u64| {
        Node::column(
            1,
            (0..rows)
                .map(|row| Node::label(10 + row, format!("L{row}")))
                .collect(),
        )
        .with_id("feed")
    };
    session.submit(column(5)).unwrap();
    session.anchor_scroll(1, true).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 2);

    // Anchoring the pushed screen's region leaves the base screen's anchor alone.
    session
        .push_screen("other", ScreenKind::Screen, column(6))
        .unwrap();
    session.anchor_scroll(1, true).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 3);
    session.scroll_to(1, 0, 0).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Released)
    );
    session.pop_screen(None).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    assert_eq!(session.scroll_state(1).unwrap().y, 2);

    // Clearing one screen's anchor keeps the other's.
    session
        .push_screen("other", ScreenKind::Screen, column(6))
        .unwrap();
    session.anchor_scroll(1, true).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session.anchor_scroll(1, false).unwrap();
    assert_eq!(session.scroll_anchor(1).unwrap(), None);
    session.pop_screen(None).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session.submit(column(8)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 5);
}

/// A timed scroll judges the end against the extent arranged with each sample.
#[test]
fn timed_scrolls_release_and_resume_the_anchor() {
    use std::time::Duration;
    use termite::{ScrollMotion, ScrollOptions};
    let mut session = Session::headless(Size::new(8, 4), Theme::default()).unwrap();
    session.submit(feed(6)).unwrap();
    session.anchor_scroll(1, true).unwrap();
    let timed =
        ScrollOptions::default().with_motion(ScrollMotion::duration(Duration::from_millis(100)));
    session.scroll_to_with(1, None, Some(0), timed).unwrap();
    session.advance_clock(Duration::from_millis(50)).unwrap();
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Released)
    );
    session.advance_clock(Duration::from_millis(100)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Released)
    );

    session.scroll_to_with(1, None, Some(2), timed).unwrap();
    session.advance_clock(Duration::from_millis(150)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 2);
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session.submit(feed(9)).unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 5);
}

fn stylesheet_feed(rows: u64, width: usize) -> Node {
    Node::column(
        1,
        (0..rows)
            .map(|row| Node::label(10 + row, format!("{row:0width$}")))
            .collect(),
    )
    .with_id("feed")
}

/// A timed sample that reaches the end keeps following when content grows
/// before the next paint, the same as when a paint runs in between.
#[test]
fn timed_scroll_to_the_end_follows_growth_without_a_paint_in_between() {
    use std::time::Duration;
    use termite::{ScrollMotion, ScrollOptions};
    for paint_between in [false, true] {
        let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
        session
            .set_stylesheet("#feed { overflow-y: auto; }")
            .unwrap();
        session.submit(stylesheet_feed(8, 2)).unwrap();
        session.anchor_scroll(1, true).unwrap();
        session.scroll_to(1, 0, 0).unwrap();
        let timed = ScrollOptions::default()
            .with_motion(ScrollMotion::duration(Duration::from_millis(200)));
        session.scroll_by(1, None, Some(100), timed).unwrap();
        session.advance_clock(Duration::from_millis(200)).unwrap();
        if paint_between {
            session.draw().unwrap();
        }
        session.submit(stylesheet_feed(9, 2)).unwrap();
        let state = session.scroll_state(1).unwrap();
        assert_eq!(
            (state.y, state.max_y),
            (5, 5),
            "paint between: {paint_between}"
        );
        assert_eq!(
            session.scroll_anchor(1).unwrap(),
            Some(ScrollAnchor::Following),
            "paint between: {paint_between}"
        );
    }
}

/// A timed scroll that moves only the horizontal offset keeps the vertical anchor.
#[test]
fn timed_horizontal_scroll_keeps_following() {
    use std::time::Duration;
    use termite::{ScrollMotion, ScrollOptions};
    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    session.set_stylesheet("#feed { overflow: auto; }").unwrap();
    session.submit(stylesheet_feed(6, 24)).unwrap();
    session.anchor_scroll(1, true).unwrap();
    let start = session.scroll_state(1).unwrap();
    let timed =
        ScrollOptions::default().with_motion(ScrollMotion::duration(Duration::from_millis(200)));
    session.scroll_to_with(1, Some(10), None, timed).unwrap();
    session.advance_clock(Duration::from_millis(100)).unwrap();
    session.submit(stylesheet_feed(8, 24)).unwrap();
    let state = session.scroll_state(1).unwrap();
    assert_eq!(state.x, 5);
    assert_eq!((state.y, state.max_y), (start.max_y + 2, start.max_y + 2));
    assert_eq!(
        session.scroll_anchor(1).unwrap(),
        Some(ScrollAnchor::Following)
    );
    session.advance_clock(Duration::from_millis(100)).unwrap();
    session.submit(stylesheet_feed(9, 24)).unwrap();
    let state = session.scroll_state(1).unwrap();
    assert_eq!(
        (state.x, state.y, state.max_y),
        (10, start.max_y + 3, start.max_y + 3)
    );
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
