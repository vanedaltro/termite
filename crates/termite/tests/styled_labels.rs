use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    AttributedRichText, Choice, ChoiceItem, ChoiceKind, Error, Event, InteractionInput, Modifiers,
    Node, Pane, PaneMode, PointerButton, PointerKind, Session, Size, TextTarget, Theme, Tree,
    TreeEntry, ViewError, Widget, WidgetOutcome, document,
};

fn markup(source: &str) -> AttributedRichText {
    AttributedRichText::from_markup(source).unwrap()
}

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn rejected(result: Result<Value, document::DocumentError>, key: u64) -> bool {
    matches!(
        result,
        Err(document::DocumentError::Runtime(Error::InvalidView(
            ViewError::InvalidWidget(found)
        ))) if found == key
    )
}

fn click(session: &mut Session, column: u16, row: u16) -> Event {
    for pointer in [
        PointerKind::Down(PointerButton::Left),
        PointerKind::Up(PointerButton::Left),
    ] {
        session
            .inject_interaction(InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers: Modifiers::default(),
            })
            .unwrap();
    }
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .outcome
}

fn scene(choice: Value, tree: Value, pane: Value, button: Value) -> Value {
    json!({"op":"submit","root":{"kind":"column","key":1,"children":[
        {"kind":"choice","key":2,"control":"multi_select","rows":2,
         "items":[{"key":11,"label":"One","styled_label":choice},{"key":12,"label":"Two"}]},
        {"kind":"tree","key":3,"entries":[{"key":21,"label":"Root","styled_label":tree}]},
        {"kind":"panes","key":4,"mode":"tabs","items":[
            {"label":"A","styled_label":pane,"node":{"kind":"label","key":31,"text":"a"}},
            {"label":"B","node":{"kind":"label","key":32,"text":"b"}}]},
        {"kind":"button","key":5,"text":"Go","action":7,"styled_label":button},
    ]}})
}

#[test]
fn rejected_styled_labels_keep_retained_state() {
    let mut session = Session::headless(Size::new(20, 8), Theme::default()).unwrap();
    let valid = json!({"markup":"[italic]ok[/]"});
    execute(
        &mut session,
        scene(valid.clone(), valid.clone(), valid.clone(), valid.clone()),
    )
    .unwrap();
    execute(&mut session, json!({"op":"set_pane","key":4,"pane":32})).unwrap();
    click(&mut session, 1, 0);
    let choice = execute(&mut session, json!({"op":"widget_state","key":2})).unwrap();
    assert_eq!(choice["selected"], json!([11]));

    // Labels with control characters or an empty link target are rejected for every owner.
    for invalid in [json!("a\u{7}b"), json!([{"text":"x","target":{"link":""}}])] {
        let fields = [
            (
                scene(invalid.clone(), valid.clone(), valid.clone(), valid.clone()),
                2,
            ),
            (
                scene(valid.clone(), invalid.clone(), valid.clone(), valid.clone()),
                3,
            ),
            (
                scene(valid.clone(), valid.clone(), invalid.clone(), valid.clone()),
                4,
            ),
            (
                scene(valid.clone(), valid.clone(), valid.clone(), invalid.clone()),
                5,
            ),
        ];
        for (request, key) in fields {
            assert!(rejected(execute(&mut session, request), key));
        }
    }
    // Unbalanced markup fails before any node is replaced.
    assert!(matches!(
        execute(
            &mut session,
            scene(
                valid.clone(),
                valid.clone(),
                valid.clone(),
                json!({"markup":"[italic]x"})
            ),
        ),
        Err(document::DocumentError::Markup(_))
    ));
    // A styled prompt only applies to a select and keeps one line.
    let select = |prompt: Value, control: &str| {
        json!({"op":"submit","root":{"kind":"choice","key":9,"control":control,
            "styled_prompt":prompt,"items":[{"key":1,"label":"One"}]}})
    };
    assert!(rejected(
        execute(&mut session, select(valid.clone(), "options")),
        9
    ));
    assert!(rejected(
        execute(&mut session, select(json!({"markup":"a\nb"}), "select")),
        9
    ));
    // A switcher has no header to label.
    assert!(rejected(
        execute(
            &mut session,
            json!({"op":"submit","root":{"kind":"panes","key":8,"mode":"switcher","items":[
                {"label":"A","styled_label":valid,"node":{"kind":"label","key":81,"text":"a"}}]}})
        ),
        8
    ));

    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":2})).unwrap(),
        choice
    );
    assert_eq!(
        execute(&mut session, json!({"op":"active_pane","key":4})).unwrap(),
        json!({"pane":32})
    );
}

#[test]
fn rust_builders_reject_unknown_label_keys() {
    let mut session = Session::headless(Size::new(20, 6), Theme::default()).unwrap();
    let item = ChoiceItem {
        key: 1,
        label: "One".into(),
        disabled: false,
    };
    let choice = Choice::new(ChoiceKind::Options, vec![item], 2);
    let unknown = Node::widget(2, Widget::Choice(choice.with_styled_label(9, markup("x"))));
    assert!(matches!(
        session.submit(unknown),
        Err(Error::InvalidView(ViewError::InvalidWidget(2)))
    ));
    let entry = TreeEntry {
        key: 1,
        label: "Root".into(),
        children: Default::default(),
    };
    let tree = Tree::new(vec![entry], 1).with_styled_label(9, markup("x"));
    assert!(matches!(
        session.submit(Node::widget(3, Widget::tree(tree))),
        Err(Error::InvalidView(ViewError::InvalidWidget(3)))
    ));
    let pane = Pane {
        label: "A".into(),
        node: Node::label(5, "a"),
    };
    let tabs =
        Node::panes(4, PaneMode::Tabs, vec![pane], None).with_pane_styled_label(9, markup("x"));
    assert!(matches!(
        session.submit(tabs),
        Err(Error::InvalidView(ViewError::InvalidWidget(4)))
    ));
}

#[test]
fn rust_button_label_reports_inline_and_enclosing_actions() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    let view = |enabled: bool| {
        let button = Node::button(2, "[b]plain[/b]", 7)
            .with_styled_label(markup("[action=42][italic]界[/][/] OK"));
        Node::column(1, vec![if enabled { button } else { button.disabled() }])
    };
    session.submit(view(true)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol, "界");
    assert_eq!(frame.cell(3, 0).unwrap().symbol, "O");
    assert_eq!(click(&mut session, 1, 0), Event::Action(7));
    let event = session.poll_widget().unwrap().unwrap();
    assert_eq!(
        event.outcome,
        WidgetOutcome::TextActivated {
            target: TextTarget::Action(42)
        }
    );
    assert!(session.poll_widget().unwrap().is_none());

    session.submit(view(false)).unwrap();
    assert_eq!(click(&mut session, 1, 0), Event::Targeted(2));
    assert!(session.poll_widget().unwrap().is_none());
}
