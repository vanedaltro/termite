use std::time::Duration;

use termite::{
    InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Session, Size, Theme, Tree,
    TreeChildren, TreeEntry, Widget, WidgetOutcome,
};

fn entry(key: u64, label: &str, children: TreeChildren) -> TreeEntry {
    TreeEntry {
        key,
        label: label.into(),
        children,
    }
}

fn view() -> Node {
    Node::widget(
        1,
        Widget::tree(Tree::new(
            vec![
                entry(10, "project", TreeChildren::Directory("project".into())),
                entry(20, "missing", TreeChildren::Directory("missing".into())),
            ],
            5,
        )),
    )
}

fn press(session: &mut Session, key: KeySymbol) -> WidgetOutcome {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    session.poll_widget().unwrap().unwrap().outcome
}

fn request(session: &mut Session, key: KeySymbol, expected_item: u64, expected_path: &str) -> u64 {
    let WidgetOutcome::DirectoryRequested { item, path, ticket } = press(session, key) else {
        panic!("missing directory request")
    };
    assert_eq!((item, path.as_str()), (expected_item, expected_path));
    ticket
}

#[test]
fn directory_tree_retains_keyed_state_and_renders_provider_failures() {
    let mut session = Session::headless(Size::new(40, 5), Theme::default()).unwrap();
    session.submit(view()).unwrap();
    let first = request(&mut session, KeySymbol::Right, 10, "project");
    session.submit(view()).unwrap();
    assert!(
        session
            .finish_directory(1, first, Ok(vec![entry(11, "README", TreeChildren::Leaf)]))
            .unwrap()
    );
    assert_eq!(
        press(&mut session, KeySymbol::Right),
        WidgetOutcome::Cursor { item: Some(11) }
    );
    assert_eq!(
        press(&mut session, KeySymbol::Enter),
        WidgetOutcome::Activated { item: 11 }
    );
    assert_eq!(
        press(&mut session, KeySymbol::Down),
        WidgetOutcome::Cursor { item: Some(20) }
    );

    let second = request(&mut session, KeySymbol::Enter, 20, "missing");
    assert!(second > first);
    assert!(
        session
            .finish_directory(1, second, Err("access denied".into()))
            .unwrap()
    );
    assert!(!session.finish_directory(1, second, Ok(vec![])).unwrap());
    let frame = session.draw().unwrap();
    let row: String = (0..40)
        .map(|column| frame.cell(column, 2).unwrap().symbol.as_str())
        .collect();
    assert!(row.contains("missing (error: access denied)"));

    press(&mut session, KeySymbol::Left);
    let retry = request(&mut session, KeySymbol::Right, 20, "missing");
    session.submit(Node::label(1, "replacement")).unwrap();
    session.submit(view()).unwrap();
    let current = request(&mut session, KeySymbol::Right, 10, "project");
    assert!(current > retry);
    assert!(!session.finish_directory(1, retry, Ok(vec![])).unwrap());
    assert!(session.finish_directory(1, current, Ok(vec![])).unwrap());
}

fn press_with(session: &mut Session, key: KeySymbol, modifiers: Modifiers) -> Vec<WidgetOutcome> {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    std::iter::from_fn(|| session.poll_widget().unwrap())
        .map(|event| event.outcome)
        .collect()
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    super_key: false,
    hyper: false,
    meta: false,
};

#[test]
fn shift_space_requests_each_sibling_directory_with_its_own_ticket() {
    let mut session = Session::headless(Size::new(40, 5), Theme::default()).unwrap();
    session.submit(view()).unwrap();
    let outcomes = press_with(&mut session, KeySymbol::Character(' '), SHIFT);
    let tickets: Vec<u64> = outcomes
        .iter()
        .map(|outcome| match outcome {
            WidgetOutcome::DirectoryRequested { ticket, .. } => *ticket,
            other => panic!("unexpected outcome {other:?}"),
        })
        .collect();
    assert_eq!(tickets.len(), 2);
    assert_ne!(tickets[0], tickets[1]);

    // A result that duplicates a key loaded by another sibling is rejected
    // and leaves that request pending for a valid retry.
    assert!(
        session
            .finish_directory(1, tickets[1], Ok(vec![entry(30, "a", TreeChildren::Leaf)]))
            .unwrap()
    );
    assert!(
        session
            .finish_directory(1, tickets[0], Ok(vec![entry(30, "b", TreeChildren::Leaf)]))
            .is_err()
    );
    assert!(
        session
            .finish_directory(1, tickets[0], Ok(vec![entry(31, "b", TreeChildren::Leaf)]))
            .unwrap()
    );
    let Some(Widget::Tree(tree)) = session.widget(1) else {
        panic!("tree")
    };
    assert_eq!(tree.cursor(), Some(10));
    assert_eq!(tree.expanded().collect::<Vec<_>>(), vec![10, 20]);

    // Other modifier combinations stay unhandled by the tree.
    let control_shift = Modifiers {
        control: true,
        ..SHIFT
    };
    assert!(press_with(&mut session, KeySymbol::Character(' '), control_shift).is_empty());
    assert_eq!(
        press_with(&mut session, KeySymbol::Character(' '), SHIFT),
        vec![
            WidgetOutcome::TreeExpanded {
                item: 10,
                expanded: false
            },
            WidgetOutcome::TreeExpanded {
                item: 20,
                expanded: false
            },
        ]
    );
}

#[test]
fn shift_space_on_an_empty_tree_is_unhandled() {
    let mut session = Session::headless(Size::new(20, 3), Theme::default()).unwrap();
    session
        .submit(Node::widget(1, Widget::tree(Tree::new(vec![], 3))))
        .unwrap();
    assert!(press_with(&mut session, KeySymbol::Character(' '), SHIFT).is_empty());
}
