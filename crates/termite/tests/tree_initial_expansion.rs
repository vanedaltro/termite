use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, ScreenKind, Session, Size,
    Theme, Tree, TreeChildren, TreeEntry, ViewError, Widget, WidgetOutcome, document,
};

fn entry(key: u64, label: &str, children: TreeChildren) -> TreeEntry {
    TreeEntry {
        key,
        label: label.into(),
        children,
    }
}

fn leaf(key: u64, label: &str) -> TreeEntry {
    entry(key, label, TreeChildren::Leaf)
}

fn directory(key: u64, path: &str) -> TreeEntry {
    entry(key, path, TreeChildren::Directory(path.into()))
}

fn branch(key: u64, label: &str, children: Vec<TreeEntry>) -> TreeEntry {
    entry(key, label, TreeChildren::Branch(children))
}

/// A static branch, a directory, a leaf and a collapsed branch holding a directory.
fn entries() -> Vec<TreeEntry> {
    vec![
        branch(10, "lib", vec![leaf(11, "lib.rs")]),
        directory(20, "src"),
        leaf(30, "README"),
        branch(40, "docs", vec![directory(41, "guides")]),
    ]
}

fn tree_view(entries: Vec<TreeEntry>, expanded: &[u64]) -> Node {
    Node::widget(
        1,
        Widget::tree(Tree::new(entries, 6).with_expanded(expanded.iter().copied())),
    )
}

fn session() -> Session {
    Session::headless(Size::new(30, 6), Theme::default()).unwrap()
}

fn outcomes(session: &mut Session) -> Vec<WidgetOutcome> {
    std::iter::from_fn(|| session.poll_widget().unwrap())
        .map(|event| event.outcome)
        .collect()
}

fn state(session: &Session) -> (Option<u64>, Vec<u64>) {
    let Some(Widget::Tree(tree)) = session.widget(1) else {
        panic!("tree is mounted")
    };
    (tree.cursor(), tree.expanded().collect())
}

fn rows(session: &mut Session) -> Vec<String> {
    let frame = session.draw().unwrap();
    (0..6)
        .map(|row| {
            (0..30)
                .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn press(session: &mut Session, key: KeySymbol) -> Vec<WidgetOutcome> {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    outcomes(session)
}

fn requested(item: u64, path: &str, ticket: u64) -> WidgetOutcome {
    WidgetOutcome::DirectoryRequested {
        item,
        path: path.into(),
        ticket,
    }
}

#[test]
fn declared_branches_open_on_first_mount_and_request_directories_in_tree_order() {
    let mut session = session();
    session.submit(tree_view(entries(), &[41, 20, 10])).unwrap();
    // Static branches open silently; directories request their listing.
    assert_eq!(
        outcomes(&mut session),
        [requested(20, "src", 1), requested(41, "guides", 2)]
    );
    assert_eq!(state(&session), (Some(10), vec![10, 20, 41]));
    session.focus(1).unwrap();
    assert_eq!(
        rows(&mut session),
        [
            "▾ lib",
            "  · lib.rs",
            "▾ src (loading)",
            "· README",
            "▸ docs",
            ""
        ]
    );
    assert!(
        session
            .finish_directory(1, 1, Ok(vec![leaf(21, "main.rs")]))
            .unwrap()
    );
    // The hidden declared directory shows its result when its parent opens.
    assert!(
        session
            .finish_directory(1, 2, Ok(vec![leaf(42, "intro.md")]))
            .unwrap()
    );
    press(&mut session, KeySymbol::End);
    assert_eq!(
        press(&mut session, KeySymbol::Right),
        [WidgetOutcome::TreeExpanded {
            item: 40,
            expanded: true
        }]
    );
    assert_eq!(
        press(&mut session, KeySymbol::Down),
        [WidgetOutcome::Cursor { item: Some(41) }]
    );
    assert_eq!(
        rows(&mut session)[3..],
        ["· README", "▾ docs", "  ▾ guides"]
    );
    // User expansions continue the session's ticket sequence.
    session
        .submit(tree_view(vec![leaf(1, "top"), directory(2, "later")], &[]))
        .unwrap();
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Down);
    assert_eq!(
        press(&mut session, KeySymbol::Right),
        [requested(2, "later", 3)]
    );
}

#[test]
fn keyed_resubmission_keeps_user_expansion_and_opens_only_new_declared_entries() {
    let mut session = session();
    session.submit(tree_view(entries(), &[10, 20])).unwrap();
    assert_eq!(outcomes(&mut session), [requested(20, "src", 1)]);
    session.focus(1).unwrap();
    assert_eq!(
        press(&mut session, KeySymbol::Left),
        [WidgetOutcome::TreeExpanded {
            item: 10,
            expanded: false
        }]
    );

    // The same declaration does not reopen the collapsed branch or re-request.
    session.submit(tree_view(entries(), &[10, 20])).unwrap();
    assert!(outcomes(&mut session).is_empty());
    assert_eq!(state(&session), (Some(10), vec![20]));

    // A declared entry that is new, or was a leaf before, opens.
    let mut next = entries();
    next[2] = branch(30, "README", vec![leaf(31, "notes")]);
    next.push(directory(50, "fresh"));
    session
        .submit(tree_view(next.clone(), &[10, 20, 30, 50]))
        .unwrap();
    assert_eq!(outcomes(&mut session), [requested(50, "fresh", 2)]);
    assert_eq!(state(&session), (Some(10), vec![20, 30, 50]));

    // Removing the declaration keeps the current expansion.
    session.submit(tree_view(next, &[])).unwrap();
    assert!(outcomes(&mut session).is_empty());
    assert_eq!(state(&session), (Some(10), vec![20, 30, 50]));

    // A remount after removal is a first mount again.
    session.submit(Node::label(2, "gone")).unwrap();
    session.submit(tree_view(entries(), &[10, 20])).unwrap();
    assert_eq!(outcomes(&mut session), [requested(20, "src", 3)]);
    assert_eq!(state(&session), (Some(10), vec![10, 20]));
}

#[test]
fn invalid_declarations_reject_the_submission_and_keep_the_previous_mount() {
    let mut session = session();
    session.submit(tree_view(entries(), &[10])).unwrap();
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Down);
    let before = state(&session);
    assert_eq!(before, (Some(11), vec![10]));
    for keys in [&[99][..], &[30], &[11], &[10, 30]] {
        assert!(
            matches!(
                session.submit(tree_view(entries(), keys)),
                Err(Error::InvalidView(ViewError::InvalidWidget(1)))
            ),
            "{keys:?}"
        );
        assert_eq!(state(&session), before);
    }
    // A key that only a directory result supplies is not a configured branch.
    let mut session = self::session();
    session.submit(tree_view(entries(), &[20])).unwrap();
    assert_eq!(outcomes(&mut session), [requested(20, "src", 1)]);
    let listed = vec![branch(21, "nested", vec![leaf(22, "x")])];
    assert!(session.finish_directory(1, 1, Ok(listed)).unwrap());
    assert!(matches!(
        session.submit(tree_view(entries(), &[20, 21])),
        Err(Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
    assert!(outcomes(&mut session).is_empty());
}

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn scene(expanded: Value) -> Value {
    let mut tree = json!({
        "kind": "tree",
        "key": 1,
        "rows": 4,
        "entries": [
            {"key": 10, "label": "lib", "children": {"branch": [{"key": 11, "label": "lib.rs"}]}},
            {"key": 20, "label": "src", "children": {"directory": "src"}},
            {"key": 30, "label": "README"}
        ]
    });
    if !expanded.is_null() {
        tree["expanded"] = expanded;
    }
    json!({"op": "submit", "root": tree})
}

#[test]
fn scene_expanded_field_is_optional_and_validated() {
    let mut session = session();
    execute(&mut session, scene(Value::Null)).unwrap();
    assert!(outcomes(&mut session).is_empty());
    assert_eq!(state(&session), (Some(10), vec![]));

    let mut session = self::session();
    execute(&mut session, scene(json!([20, 10]))).unwrap();
    assert_eq!(outcomes(&mut session), [requested(20, "src", 1)]);
    assert_eq!(
        execute(&mut session, json!({"op": "widget_state", "key": 1})).unwrap(),
        json!({"kind": "tree", "cursor": 10, "expanded": [10, 20]})
    );
    for invalid in [json!([30]), json!([99])] {
        assert!(matches!(
            execute(&mut session, scene(invalid)),
            Err(document::DocumentError::Runtime(Error::InvalidView(
                ViewError::InvalidWidget(1)
            )))
        ));
    }
    assert!(matches!(
        execute(&mut session, scene(json!(10))),
        Err(document::DocumentError::Syntax(_))
    ));
    assert_eq!(state(&session), (Some(10), vec![10, 20]));
}

#[test]
fn suspended_screen_declarations_open_when_the_screen_resumes() {
    let mut session = session();
    session.submit(Node::label(2, "home")).unwrap();
    session
        .push_screen("modal", ScreenKind::Screen, Node::label(3, "on top"))
        .unwrap();
    session
        .replace_screen("root", tree_view(entries(), &[20]))
        .unwrap();
    assert!(outcomes(&mut session).is_empty());
    session.pop_screen(None).unwrap();
    let events: Vec<_> = std::iter::from_fn(|| session.poll_widget().unwrap()).collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].outcome, requested(20, "src", 1));
    assert_eq!(
        Some(events[0].generation),
        session
            .component(1)
            .map(|component| component.id.generation)
    );
    assert!(
        session
            .finish_directory(1, 1, Ok(vec![leaf(21, "main.rs")]))
            .unwrap()
    );
    assert_eq!(state(&session), (Some(10), vec![20]));
}
