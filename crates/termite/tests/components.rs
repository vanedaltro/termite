use termite::{ComponentKind, Error, Lifecycle, Node, Session, Size, Theme, ViewError};

#[test]
fn strict_queries_report_missing_components_and_wrong_types() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "first"), Node::button(3, "next", 1)],
        ))
        .unwrap();
    assert!(matches!(
        session.query_one(".absent", Some(1), None),
        Err(Error::InvalidView(ViewError::QueryNoMatch))
    ));
    assert!(matches!(
        session.query_one("label, button", Some(1), Some(ComponentKind::Button)),
        Err(Error::InvalidView(ViewError::QueryKind {
            key: 2,
            expected: ComponentKind::Button,
            actual: ComponentKind::Label,
        }))
    ));
    assert!(matches!(
        session.query_components("*", Some(99), false),
        Err(Error::InvalidView(ViewError::UnknownComponent(99)))
    ));
    assert!(matches!(
        session.query("label, "),
        Err(Error::InvalidStyle(_))
    ));
}

#[test]
fn skipping_nanosecond_intervals_handles_the_full_virtual_clock_range() {
    use std::time::Duration;
    use termite::{RuntimeEvent, TimerMissedTicks, TimerOptions};

    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(Node::label(1, "owner")).unwrap();
    let options = TimerOptions {
        repeat: Some(Duration::from_nanos(1)),
        ..TimerOptions::default()
    };
    let repeating = session
        .schedule_timer_with_policy(1, options, TimerMissedTicks::Skip, 10)
        .unwrap();
    let finite = session
        .schedule_timer_with_policy(
            1,
            TimerOptions {
                ticks: Some(u64::MAX),
                ..options
            },
            TimerMissedTicks::Skip,
            20,
        )
        .unwrap();
    session.advance_clock(Duration::MAX).unwrap();
    assert!(
        matches!(session.poll_runtime().unwrap(), Some(RuntimeEvent::Timer { id, action: 10, .. }) if id == repeating)
    );
    assert_eq!(session.poll_runtime().unwrap(), None);
    assert!(!session.cancel_task(finite).unwrap());
}

#[test]
fn incompatible_component_reuse_creates_a_new_generation_in_lifecycle_order() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    let root = Node::column(
        1,
        vec![
            Node::row(2, vec![Node::label(3, "activity")]),
            Node::button(4, "theme", 1),
        ],
    );
    let mounts = session.submit_with_lifecycle(root).unwrap();
    assert_eq!(mounts.len(), 4);
    let before = session.components().to_vec();
    assert_eq!(before[2].parent, Some(2));

    let invalid = Node::row(1, vec![Node::row(1, Vec::new())]);
    assert!(session.submit_with_lifecycle(invalid).is_err());
    assert_eq!(session.components(), before);

    let replacement = Node::column(
        1,
        vec![Node::label(2, "empty"), Node::button(4, "theme", 1)],
    );
    let changes = session.submit_with_lifecycle(replacement).unwrap();
    let replacement = session.component(2).unwrap();
    assert_eq!(replacement.kind, ComponentKind::Label);
    assert_ne!(replacement.id, before[1].id);
    assert_eq!(
        changes,
        [
            Lifecycle::Unmounted(before[2]),
            Lifecycle::Unmounted(before[1]),
            Lifecycle::Mounted(replacement),
        ]
    );
    assert_eq!(session.component(4), Some(before[3]));
    assert_eq!(session.focused_key(), Some(4));
}

#[test]
fn virtual_timer_tracks_its_owner_generation() {
    use std::time::Duration;
    use termite::RuntimeEvent;

    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(Node::label(9, "owner")).unwrap();
    let first = session.component(9).unwrap().id;
    let rate = Duration::from_millis(10);
    let id = session.schedule_timer(9, rate, Some(rate), 42).unwrap();
    session.advance_clock(Duration::from_millis(9)).unwrap();
    assert_eq!(session.poll_runtime().unwrap(), None);
    session.advance_clock(Duration::from_millis(1)).unwrap();
    assert_eq!(
        session.poll_runtime().unwrap(),
        Some(RuntimeEvent::Timer {
            id,
            owner: first,
            action: 42,
        })
    );
    session.submit(Node::button(9, "replacement", 1)).unwrap();
    assert_ne!(session.component(9).unwrap().id, first);
    session.advance_clock(rate).unwrap();
    assert_eq!(session.poll_runtime().unwrap(), None);
}

#[test]
fn timer_validation_and_failed_reset_leave_pending_timers_intact() {
    use std::time::Duration;
    use termite::{Error, RuntimeEvent, TimerControl, TimerOptions};

    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(Node::label(9, "owner")).unwrap();
    for options in [
        TimerOptions {
            repeat: Some(Duration::ZERO),
            ..TimerOptions::default()
        },
        TimerOptions {
            ticks: Some(0),
            ..TimerOptions::default()
        },
        TimerOptions {
            ticks: Some(2),
            ..TimerOptions::default()
        },
    ] {
        assert!(matches!(
            session.schedule_timer_with_options(9, options, 42),
            Err(Error::InvalidTask)
        ));
    }

    let id = session
        .schedule_timer(9, Duration::from_secs(1), None, 42)
        .unwrap();
    assert_eq!(id, 1);
    session.advance_clock(Duration::MAX).unwrap();
    assert!(matches!(
        session.control_timer(id, TimerControl::Reset),
        Err(Error::InvalidTask)
    ));
    assert_eq!(
        session.poll_runtime().unwrap(),
        Some(RuntimeEvent::Timer {
            id,
            owner: session.component(9).unwrap().id,
            action: 42
        })
    );
    assert_eq!(session.poll_runtime().unwrap(), None);
}
