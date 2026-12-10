// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;

use termite::{
    BindingScope, Chrome, EditMode, Editor, Input, InteractionInput, KeyBinding, KeyPhase,
    KeySymbol, Modifiers, Node, Pane, PaneMode, Session, Shortcut, Size, Theme, Widget,
    WidgetOutcome,
};

fn press(session: &mut Session, key: KeySymbol) {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
}

fn pane(label: &str, node: Node) -> Pane {
    Pane {
        label: label.into(),
        node,
    }
}

#[test]
fn collapse_recovers_visible_focus_and_reopening_preserves_the_editor() {
    let mut session = Session::headless(Size::new(30, 12), Theme::default()).unwrap();
    let disclosure = Node::panes(
        3,
        PaneMode::Collapsible,
        vec![pane(
            "Details",
            Node::widget(4, Widget::editor(Editor::new(EditMode::Field, ""), 1)),
        )],
        Some(4),
    );
    let view = Node::panes(
        1,
        PaneMode::Tabs,
        vec![
            pane("General", Node::column(2, vec![disclosure])),
            pane("Other", Node::button(5, "Action", 1)),
        ],
        Some(2),
    );
    session.submit(view.clone()).unwrap();
    session.focus(4).unwrap();
    press(&mut session, KeySymbol::Character('x'));
    session.poll_widget().unwrap();

    assert!(session.set_active_pane(3, None).unwrap());
    assert_eq!(session.focused_key(), Some(1));
    assert!(session.focus(4).is_err());
    assert!(
        !session
            .draw()
            .unwrap()
            .geometry()
            .iter()
            .any(|node| node.key == 4)
    );
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::PaneChanged { pane: None }
    );

    press(&mut session, KeySymbol::Right);
    assert_eq!(session.active_pane(1).unwrap(), Some(5));
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::PaneChanged { pane: Some(5) }
    );
    session.submit(view).unwrap();
    assert_eq!(session.active_pane(1).unwrap(), Some(5));
    assert_eq!(session.active_pane(3).unwrap(), None);
    press(&mut session, KeySymbol::Left);
    session.set_active_pane(3, Some(4)).unwrap();
    session.focus(4).unwrap();
    assert_eq!(session.widget_value(4).unwrap().value(), "x");
}

#[test]
fn header_and_footer_follow_title_and_focused_binding() {
    let mut session = Session::headless(Size::new(25, 7), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::chrome(2, Chrome::Header),
                Node::chrome(3, Chrome::Placeholder("Empty".into())),
                Node::button(4, "Next", 1),
                Node::button(5, "Back", 2),
                Node::chrome(6, Chrome::Footer),
            ],
        ))
        .unwrap();
    let chord = Shortcut {
        key: KeySymbol::Character('k'),
        modifiers: Modifiers::default(),
    };
    for (key, label) in [(4, "Forward"), (5, "Return")] {
        session
            .bind_key(
                BindingScope::Component(key),
                KeyBinding {
                    shortcut: chord.clone(),
                    action: key,
                    label: label.into(),
                    priority: 0,
                    repeat: false,
                    id: None,
                },
            )
            .unwrap();
    }
    session.set_title("New title").unwrap();
    let actual = |session: &mut Session, y| {
        let frame = session.draw().unwrap();
        (0..frame.size().columns)
            .map(|x| frame.cell(x, y).unwrap().symbol.as_str())
            .collect::<String>()
    };
    assert!(actual(&mut session, 0).starts_with("New title"));
    assert!(actual(&mut session, 1).starts_with("Empty"));
    assert!(actual(&mut session, 4).starts_with("k Forward"));
    session.inject(Input::Tab).unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    assert!(actual(&mut session, 4).starts_with("k Return"));
}
