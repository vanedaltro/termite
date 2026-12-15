use std::{io, time::Duration};

use termite::{
    AttributedRichText, Error, Event, InteractionInput, Modifiers, Node, Notification,
    NotificationClick, NotificationSeverity, PointerButton, PointerKind, Rect, RichText,
    ScreenKind, Session, Size, TextSpan, TextTarget, Theme,
};

fn buttons() -> Node {
    Node::column(
        1,
        (0..10)
            .map(|index| {
                Node::button(
                    10 + index,
                    format!("Button {index} {}", ".".repeat(30)),
                    100 + index,
                )
            })
            .collect(),
    )
}

fn session(columns: u16, rows: u16) -> Session {
    let mut session = Session::headless(Size::new(columns, rows), Theme::default()).unwrap();
    session.submit(buttons()).unwrap();
    session
}

fn pointer(
    session: &mut Session,
    column: u16,
    row: u16,
    pointer: PointerKind,
) -> (Option<u64>, Event) {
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
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    (routed.target, routed.outcome)
}

fn row_text(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol().to_owned())
        .collect()
}

#[test]
fn rejected_notifications_leave_the_stack_unchanged() {
    let mut session = session(40, 10);
    let first = session
        .notify(Notification::new(RichText::plain("kept")))
        .unwrap();
    assert!(matches!(
        session.notify(Notification::new(RichText::plain("zero")).with_timeout(Duration::ZERO)),
        Err(Error::InvalidTask)
    ));
    assert!(matches!(
        session.notify(Notification::new(RichText::plain("orphan")).with_owner(99)),
        Err(Error::InvalidTask)
    ));
    let listed = session.notifications().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, first);
    assert!(!session.dismiss_notification(first + 10).unwrap());
    session.close().unwrap();
    assert!(matches!(
        session.notify(Notification::new(RichText::plain("closed"))),
        Err(Error::Closed)
    ));
    assert!(matches!(session.clear_notifications(), Err(Error::Closed)));
}

#[test]
fn worker_threads_queue_notifications_for_owner_thread_delivery() {
    let mut session = session(40, 10);
    session
        .submit(Node::column(1, vec![Node::label(5, "Owner")]))
        .unwrap();
    let local = session
        .notify(Notification::new(RichText::plain("local")))
        .unwrap();
    let sender = session.notification_sender().unwrap();
    let (queued, owned, rejected) = std::thread::spawn(move || {
        let queued = sender
            .send(
                Notification::new(RichText::plain("from worker"))
                    .with_title("Worker")
                    .with_severity(NotificationSeverity::Error),
            )
            .unwrap();
        let owned = sender
            .send(Notification::new(RichText::plain("owned")).with_owner(5))
            .unwrap();
        let rejected = sender
            .send(Notification::new(RichText::plain("zero")).with_timeout(Duration::ZERO))
            .unwrap_err()
            .kind();
        (queued, owned, rejected)
    })
    .join()
    .unwrap();
    assert_eq!(rejected, io::ErrorKind::InvalidInput);
    assert!(local < queued && queued < owned);
    // The owner is gone before delivery, so its notification is dropped.
    session
        .submit(Node::column(1, vec![Node::label(6, "Other")]))
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap(),
        Event::Idle
    );
    let ids: Vec<_> = session
        .notifications()
        .unwrap()
        .iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(ids, [local, queued]);
    assert!(row_text(&mut session, 7).contains("Worker"));

    let sender = session.notification_sender().unwrap();
    session.close().unwrap();
    assert_eq!(
        sender
            .send(Notification::new(RichText::plain("late")))
            .unwrap_err()
            .kind(),
        io::ErrorKind::BrokenPipe
    );
}

#[test]
fn closing_a_modal_releases_notifications_owned_by_its_components() {
    let mut session = session(40, 10);
    session
        .push_screen(
            "modal",
            ScreenKind::Modal {
                bounds: Rect::new(2, 2, 10, 2),
            },
            Node::label(90, "Modal"),
        )
        .unwrap();
    session
        .notify(Notification::new(RichText::plain("modal")).with_owner(90))
        .unwrap();
    let app = session
        .notify(Notification::new(RichText::plain("app")))
        .unwrap();
    assert_eq!(session.notifications().unwrap().len(), 2);
    session.pop_screen(None).unwrap();
    let ids: Vec<_> = session
        .notifications()
        .unwrap()
        .iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(ids, [app]);
}

#[test]
fn toasts_consume_hits_and_dismissal_cancels_a_pending_click() {
    let mut session = session(40, 10);
    session.focus(10).unwrap();
    let first = session
        .notify(
            Notification::new(AttributedRichText::from(RichText::new(vec![
                TextSpan::plain("Go "),
                TextSpan::plain("now").targeted(TextTarget::Action(7)),
            ])))
            .with_title("Act"),
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.notification_at(25, 8), Some(first));
    assert_eq!(frame.hit_test(25, 8), None);
    assert_eq!(frame.hit_test(5, 8), Some(18));
    assert_eq!(frame.notification_at(5, 8), None);

    // A press, then dismissal and a new toast in the same place: the release
    // completes no click on either toast or the button underneath.
    assert_eq!(
        pointer(&mut session, 26, 8, PointerKind::Down(PointerButton::Left)).0,
        None
    );
    session.clear_notifications().unwrap();
    let second = session
        .notify(Notification::new(RichText::plain("Again")))
        .unwrap();
    let (target, outcome) = pointer(&mut session, 26, 8, PointerKind::Up(PointerButton::Left));
    assert_eq!((target, outcome), (None, Event::Updated));
    assert_eq!(session.poll_notification().unwrap(), None);
    assert_eq!(session.notifications().unwrap()[0].id, second);

    // A press on the action released on plain toast text dismisses it without
    // dispatching the action, and focus stays on the first button.
    session.clear_notifications().unwrap();
    let third = session
        .notify(Notification::new(AttributedRichText::from(RichText::new(
            vec![
                TextSpan::plain("Go "),
                TextSpan::plain("now").targeted(TextTarget::Action(7)),
            ],
        ))))
        .unwrap();
    pointer(&mut session, 25, 8, PointerKind::Down(PointerButton::Left));
    let (_, outcome) = pointer(&mut session, 22, 8, PointerKind::Up(PointerButton::Left));
    assert_eq!(outcome, Event::Updated);
    assert_eq!(
        session.poll_notification().unwrap(),
        Some(NotificationClick {
            id: third,
            target: None
        })
    );
    assert_eq!(session.focused_key(), Some(10));
}

#[test]
fn pointer_capture_keeps_routing_to_its_owner_over_a_toast() {
    let mut session = session(40, 10);
    session
        .notify(Notification::new(RichText::plain("toast")))
        .unwrap();
    session.capture_pointer(Some(18)).unwrap();
    assert_eq!(
        pointer(&mut session, 25, 8, PointerKind::Down(PointerButton::Left)).0,
        Some(18)
    );
    assert_eq!(
        pointer(&mut session, 25, 8, PointerKind::Up(PointerButton::Left)).0,
        Some(18)
    );
    assert_eq!(session.poll_notification().unwrap(), None);
    assert_eq!(session.notifications().unwrap().len(), 1);
}

#[test]
fn toast_width_is_capped_and_narrow_viewports_paint_nothing() {
    let mut session = Session::headless(Size::new(200, 8), Theme::default()).unwrap();
    session.submit(Node::label(1, "")).unwrap();
    let id = session
        .notify(Notification::new(RichText::plain("wide")))
        .unwrap();
    let frame = session.draw().unwrap();
    // 60 columns ending one column before the right edge.
    assert_eq!(frame.notification_at(139, 6), Some(id));
    assert_eq!(frame.notification_at(138, 6), None);
    assert_eq!(frame.notification_at(198, 6), Some(id));
    assert_eq!(frame.notification_at(199, 6), None);

    let mut narrow = Session::headless(Size::new(9, 4), Theme::default()).unwrap();
    narrow.submit(Node::label(1, "narrow")).unwrap();
    narrow
        .notify(Notification::new(RichText::plain("hidden")))
        .unwrap();
    let frame = narrow.draw().unwrap();
    assert!((0..9).all(|column| frame.notification_at(column, 3).is_none()));
    assert_eq!(narrow.notifications().unwrap().len(), 1);
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
