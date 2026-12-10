use std::time::Duration;

use termite::{
    Error, Lifecycle, MountMode, Node, Property, RenderedFrame, ScreenKind, Session, Size, Theme,
    Update, ViewError, document,
};

fn row_text(frame: &RenderedFrame, row: u16) -> String {
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn mounted_keys(changes: &[Lifecycle]) -> Vec<u64> {
    changes
        .iter()
        .map(|change| match change {
            Lifecycle::Mounted(node) => node.id.key,
            Lifecycle::Unmounted(node) => panic!("unexpected unmount of {}", node.id.key),
        })
        .collect()
}

fn session() -> Session {
    Session::headless(Size::new(12, 6), Theme::default()).unwrap()
}

fn scene() -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Top"),
            Node::button(3, "Lazy", 7).deferred(),
            Node::column(5, vec![Node::label(6, "one"), Node::label(7, "two")])
                .staged(Duration::from_millis(30)),
        ],
    )
}

#[test]
fn misplaced_marks_and_zero_intervals_are_rejected() {
    let mut session = session();
    let unsupported = |result: Result<(), Error>, key| {
        assert!(
            matches!(result, Err(Error::InvalidView(ViewError::UnsupportedProperty(found))) if found == key),
            "{result:?}"
        );
    };
    unsupported(session.submit(Node::label(1, "root").deferred()), 1);
    unsupported(
        session.submit(Node::scroll(
            1,
            Size::new(4, 1),
            0,
            0,
            Node::label(2, "inner").deferred(),
        )),
        2,
    );
    unsupported(
        session.submit(Node::column(
            1,
            vec![Node::label(2, "leaf").staged(Duration::from_millis(5))],
        )),
        2,
    );
    unsupported(
        session.submit(Node::column(1, vec![]).staged(Duration::ZERO)),
        1,
    );
    // A pending subtree still takes part in key validation.
    assert!(matches!(
        session.submit(Node::column(
            1,
            vec![
                Node::label(2, "a"),
                Node::column(3, vec![Node::label(2, "b")]).deferred(),
            ],
        )),
        Err(Error::InvalidView(ViewError::DuplicateKey(2)))
    ));
    assert!(session.components().is_empty());

    let interval_without_stage = r#"{"op":"submit","root":{"kind":"column","key":1,
        "stage_interval_ms":5,"children":[]}}"#;
    assert!(document::execute(&mut session, interval_without_stage).is_err());
    let zero_stage = r#"{"op":"submit","root":{"kind":"column","key":1,"mount":"staged",
        "stage_interval_ms":0,"children":[]}}"#;
    assert!(document::execute(&mut session, zero_stage).is_err());
    assert!(session.components().is_empty());
}

#[test]
fn pending_nodes_are_ignored_by_focus_updates_and_tasks() {
    let mut session = session();
    let mounted = session.submit_with_lifecycle(scene()).unwrap();
    assert_eq!(mounted_keys(&mounted), [1, 2, 5]);
    assert_eq!(session.pending_mounts().unwrap(), [3, 6, 7]);
    assert!(session.component(3).is_none());
    assert!(matches!(session.focus(3), Err(Error::InvalidFocus(3))));
    assert!(matches!(
        session.update(&[Update {
            key: 6,
            property: Property::Text("x".into()),
        }]),
        Err(Error::InvalidView(ViewError::UnknownComponent(6)))
    ));
    assert!(matches!(
        session.schedule_timer(3, Duration::from_millis(1), None, 1),
        Err(Error::InvalidTask)
    ));
    assert!(session.capture_pointer(Some(3)).is_err());
    assert_eq!(
        session.query("#missing, button").unwrap(),
        Vec::<u64>::new()
    );
    // A clock step alone does not mount a deferred node or start a stage.
    session.advance_clock(Duration::from_secs(1)).unwrap();
    assert_eq!(session.pending_mounts().unwrap(), [3, 6, 7]);

    let first = session.draw().unwrap();
    assert_eq!(row_text(&first, 1), "");
    assert_eq!(
        mounted_keys(&session.poll_deferred_mounts().unwrap()),
        [3, 6]
    );
    session.focus(3).unwrap();
    let second = session.draw().unwrap();
    assert_eq!(row_text(&second, 1), "Lazy");
    assert_eq!(row_text(&second, 2), "one");
}

#[test]
fn stages_mount_one_child_per_step_and_survive_resubmission() {
    let mut session = session();
    session.submit(scene()).unwrap();
    session.draw().unwrap();
    assert_eq!(
        mounted_keys(&session.poll_deferred_mounts().unwrap()),
        [3, 6]
    );

    // Resubmitting keeps mounted children and the stage's timing.
    session.advance_clock(Duration::from_millis(20)).unwrap();
    assert!(session.submit_with_lifecycle(scene()).unwrap().is_empty());
    assert_eq!(session.pending_mounts().unwrap(), [7]);
    session.advance_clock(Duration::from_millis(9)).unwrap();
    assert_eq!(session.pending_mounts().unwrap(), [7]);
    session.advance_clock(Duration::from_millis(1)).unwrap();
    assert_eq!(mounted_keys(&session.poll_deferred_mounts().unwrap()), [7]);
    assert_eq!(row_text(&session.draw().unwrap(), 3), "two");

    // A large step still mounts only one child.
    let many = Node::column(
        1,
        (10..14)
            .map(|key| Node::label(key, format!("n{key}")))
            .collect(),
    )
    .with_mount(MountMode::Staged {
        interval: Duration::from_millis(5),
    });
    session.submit(many).unwrap();
    session.draw().unwrap();
    assert_eq!(session.pending_mounts().unwrap(), [11, 12, 13]);
    session.advance_clock(Duration::from_secs(5)).unwrap();
    assert_eq!(session.pending_mounts().unwrap(), [12, 13]);
    let changes = session.poll_deferred_mounts().unwrap();
    assert_eq!(mounted_keys(&changes), [10, 11]);
}

#[test]
fn removed_parents_drop_their_pending_children() {
    let mut session = session();
    session.submit(scene()).unwrap();
    session
        .submit(Node::column(1, vec![Node::label(2, "Top")]))
        .unwrap();
    assert!(session.pending_mounts().unwrap().is_empty());
    session.draw().unwrap();
    session.advance_clock(Duration::from_secs(1)).unwrap();
    assert!(session.poll_deferred_mounts().unwrap().is_empty());
    assert_eq!(session.components().len(), 2);
}

#[test]
fn each_screen_keeps_its_own_pending_nodes() {
    let mut session = session();
    session
        .submit(Node::column(1, vec![Node::label(2, "Base")]))
        .unwrap();
    session.draw().unwrap();
    session
        .push_screen(
            "detail",
            ScreenKind::Screen,
            Node::column(
                10,
                vec![Node::label(11, "Head"), Node::label(12, "Later").deferred()],
            ),
        )
        .unwrap();
    assert_eq!(session.pending_mounts().unwrap(), [12]);
    // A screen suspended before it paints keeps its node pending.
    session
        .push_screen("over", ScreenKind::Screen, Node::label(20, "Over"))
        .unwrap();
    assert!(session.pending_mounts().unwrap().is_empty());
    session.draw().unwrap();
    assert!(session.poll_deferred_mounts().unwrap().is_empty());
    session.pop_screen(None).unwrap();
    assert_eq!(session.pending_mounts().unwrap(), [12]);
    let frame = session.draw().unwrap();
    assert_eq!(row_text(&frame, 1), "");
    assert_eq!(mounted_keys(&session.poll_deferred_mounts().unwrap()), [12]);
    assert_eq!(row_text(&session.draw().unwrap(), 1), "Later");
}
