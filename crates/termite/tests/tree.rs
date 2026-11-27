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
