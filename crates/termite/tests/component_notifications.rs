use serde_json::{Value, json};
use termite::{
    ComponentId, ComponentNotification, Error, MAX_COMPONENT_NOTIFICATIONS, Node, Session, Size,
    Theme, document,
};

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn drain(session: &mut Session) -> Vec<ComponentNotification> {
    std::iter::from_fn(|| session.poll_component_notification().unwrap()).collect()
}

fn id(key: u64, generation: u64) -> ComponentId {
    ComponentId { key, generation }
}

#[test]
fn rust_subscription_reports_show_resize_and_capture_in_order() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "Left"), Node::label(3, "Right")],
        ))
        .unwrap();
    // Nothing is reported without a subscription, even after frames and capture changes.
    session.draw().unwrap();
    session.capture_pointer(Some(2)).unwrap();
    assert_eq!(session.poll_component_notification().unwrap(), None);

    session.set_component_notifications(2, true).unwrap();
    session.set_component_notifications(3, true).unwrap();
    let left = session.component(2).unwrap().id;
    let right = session.component(3).unwrap().id;
    // The current capture owner is reported on the first poll after subscribing.
    session.capture_pointer(Some(3)).unwrap();
    let size = Size::new(20, 1);
    assert_eq!(
        drain(&mut session),
        vec![
            ComponentNotification::Capture { component: right },
            ComponentNotification::Show { component: left },
            ComponentNotification::Resize {
                component: left,
                size,
                virtual_size: size,
            },
            ComponentNotification::Show { component: right },
            ComponentNotification::Resize {
                component: right,
                size,
                virtual_size: size,
            },
        ]
    );
    session.capture_pointer(Some(2)).unwrap();
    assert_eq!(
        drain(&mut session),
        vec![
            ComponentNotification::Release { component: right },
            ComponentNotification::Capture { component: left },
        ]
    );
    // Capturing the same owner again is not a transition.
    session.capture_pointer(Some(2)).unwrap();
    assert!(drain(&mut session).is_empty());
}

#[test]
fn transitions_between_frames_coalesce_but_capture_reports_each_change() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "Left").identified("left")],
        ))
        .unwrap();
    session.set_component_notifications(2, true).unwrap();
    assert_eq!(drain(&mut session).len(), 2);
    // Hiding and showing again before any frame leaves no visible transition.
    session.set_stylesheet("#left { display: none; }").unwrap();
    session.set_stylesheet("").unwrap();
    assert!(drain(&mut session).is_empty());
    // Capture changes are recorded as they happen.
    session.capture_pointer(Some(2)).unwrap();
    session.capture_pointer(None).unwrap();
    let left = id(2, session.component(2).unwrap().id.generation);
    assert_eq!(
        drain(&mut session),
        vec![
            ComponentNotification::Capture { component: left },
            ComponentNotification::Release { component: left },
        ]
    );
}

#[test]
fn hiding_a_captured_component_releases_before_it_hides() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "Left").identified("left")],
        ))
        .unwrap();
    session.set_component_notifications(2, true).unwrap();
    drain(&mut session);
    session.capture_pointer(Some(2)).unwrap();
    drain(&mut session);
    session.set_stylesheet("#left { display: none; }").unwrap();
    let left = session.component(2).unwrap().id;
    assert_eq!(
        drain(&mut session),
        vec![
            ComponentNotification::Release { component: left },
            ComponentNotification::Hide { component: left },
        ]
    );
}

#[test]
fn rejected_subscriptions_and_malformed_requests() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session.submit(Node::label(1, "Only")).unwrap();
    assert!(matches!(
        session.set_component_notifications(9, true),
        Err(Error::InvalidTask)
    ));
    assert!(matches!(
        session.set_component_notifications(9, false),
        Err(Error::InvalidTask)
    ));
    assert!(matches!(
        execute(
            &mut session,
            json!({"op":"component_notifications","key":9,"enabled":true})
        ),
        Err(document::DocumentError::Runtime(Error::InvalidTask))
    ));
    for request in [
        json!({"op":"component_notifications","key":1}),
        json!({"op":"component_notifications","enabled":true}),
        json!({"op":"component_notifications","key":1,"enabled":"yes"}),
        json!({"op":"component_notifications","key":1,"enabled":true,"kinds":["show"]}),
        json!({"op":"poll_component_notification","timeout_ms":0}),
    ] {
        assert!(
            matches!(
                execute(&mut session, request.clone()),
                Err(document::DocumentError::Syntax(_))
            ),
            "{request}"
        );
    }
    // Rejections leave no subscription behind.
    assert_eq!(session.poll_component_notification().unwrap(), None);
    session.close().unwrap();
    assert!(matches!(
        session.poll_component_notification(),
        Err(Error::Closed)
    ));
    assert!(matches!(
        session.set_component_notifications(1, true),
        Err(Error::Closed)
    ));
}

#[test]
fn unmount_discards_queued_notifications_and_remounts_start_unsubscribed() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    let tree = |extra: bool| {
        let mut children = vec![Node::label(2, "Kept")];
        if extra {
            children.push(Node::label(3, "Gone"));
        }
        Node::column(1, children)
    };
    session.submit(tree(true)).unwrap();
    session.set_component_notifications(2, true).unwrap();
    session.set_component_notifications(3, true).unwrap();
    session.capture_pointer(Some(3)).unwrap();
    session.draw().unwrap();
    session.submit(tree(false)).unwrap();
    let kept = session.component(2).unwrap().id;
    assert!(
        drain(&mut session)
            .iter()
            .all(|notification| notification.component() == kept)
    );
    session.submit(tree(true)).unwrap();
    session.draw().unwrap();
    assert!(drain(&mut session).is_empty());
}

#[test]
fn the_queue_keeps_the_most_recent_notifications() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "Left"), Node::label(3, "Right")],
        ))
        .unwrap();
    session.set_component_notifications(2, true).unwrap();
    let left = session.component(2).unwrap().id;
    for _ in 0..MAX_COMPONENT_NOTIFICATIONS {
        session.capture_pointer(Some(2)).unwrap();
        session.capture_pointer(Some(3)).unwrap();
    }
    session.capture_pointer(None).unwrap();
    let notifications = drain(&mut session);
    // Show and resize are queued last, after the capture changes.
    assert_eq!(notifications.len(), MAX_COMPONENT_NOTIFICATIONS);
    assert_eq!(
        notifications[0],
        ComponentNotification::Capture { component: left }
    );
    assert_eq!(
        notifications[MAX_COMPONENT_NOTIFICATIONS - 2],
        ComponentNotification::Show { component: left }
    );
}

#[test]
fn notifications_serialize_with_kind_component_and_sizes() {
    let notification = ComponentNotification::Resize {
        component: id(4, 7),
        size: Size::new(15, 3),
        virtual_size: Size::new(30, 9),
    };
    assert_eq!(
        serde_json::to_value(notification).unwrap(),
        json!({"kind":"resize","component":{"key":4,"generation":7},
            "size":{"columns":15,"rows":3},"virtual_size":{"columns":30,"rows":9}})
    );
    assert_eq!(
        serde_json::to_value(ComponentNotification::Release {
            component: id(4, 7)
        })
        .unwrap(),
        json!({"kind":"release","component":{"key":4,"generation":7}})
    );
}
