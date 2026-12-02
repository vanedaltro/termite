use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Choice, ChoiceItem, ChoiceKind, EditEvent, EditMode, Editor, Event, InputModes,
    InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, PointerButton, PointerKind, Session,
    Size, Theme, Widget, WidgetOutcome, document,
};

fn session() -> Session {
    Session::headless_with_input(
        Size {
            columns: 24,
            rows: 8,
        },
        Theme::default(),
        InputModes {
            mouse: true,
            paste: true,
            ..InputModes::default()
        },
    )
    .unwrap()
}

fn press(session: &mut Session, key: KeySymbol) {
    assert!(
        session
            .inject_interaction(InteractionInput::Key {
                key,
                phase: KeyPhase::Press,
                modifiers: Modifiers::default(),
            })
            .unwrap()
    );
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn item(key: u64, disabled: bool) -> ChoiceItem {
    ChoiceItem {
        key,
        label: format!("Option {key}"),
        disabled,
        separator: false,
    }
}

fn view(items: Vec<ChoiceItem>) -> Node {
    Node::column(
        1,
        vec![
            Node::widget(2, Widget::editor(Editor::new(EditMode::Field, ""), 1)),
            Node::widget(
                3,
                Widget::Choice(Choice::new(ChoiceKind::MultiSelect, items, 3)),
            ),
            Node::button(4, "Next", 44),
        ],
    )
}

#[test]
fn mounted_inputs_route_and_preserve_state_across_keyed_submission() {
    let mut session = session();
    session
        .submit(view(vec![item(11, false), item(12, true), item(13, false)]))
        .unwrap();
    assert_eq!(session.focused_key(), Some(2));

    session
        .inject_interaction(InteractionInput::Paste {
            text: "alpha".into(),
        })
        .unwrap();
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert_eq!(routed.target, Some(2));
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Edit {
            event: EditEvent::Changed
        }
    );

    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(3));
    press(&mut session, KeySymbol::Down);
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Cursor { item: Some(13) }
    );
    press(&mut session, KeySymbol::Enter);
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Chosen {
            item: 13,
            selected: vec![13]
        }
    );

    session
        .submit(view(vec![item(13, false), item(11, false)]))
        .unwrap();
    assert_eq!(session.widget_value(2).unwrap().value(), "alpha");
    let Some(Widget::Choice(choice)) = session.widget(3) else {
        panic!("choice missing")
    };
    assert_eq!(choice.selected().collect::<Vec<_>>(), [13]);
    assert_eq!(choice.cursor(), Some(13));

    session
        .inject_interaction(InteractionInput::Pointer {
            column: 1,
            row: 2,
            pointer: PointerKind::Down(PointerButton::Left),
            modifiers: Modifiers::default(),
        })
        .unwrap();
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert_eq!(routed.outcome, Event::Targeted(3));
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Chosen {
            item: 11,
            selected: vec![13, 11]
        }
    );
}

fn run(session: &mut Session, request: Value) -> Value {
    document::execute(session, &request.to_string()).unwrap()
}

#[test]
fn dashboard_commands_expose_validation_suggestions_and_state() {
    let mut session = session();
    run(
        &mut session,
        json!({"op":"submit","root":{
            "key":1,"kind":"editor","mode":"field","options":{
                "mask":"*","validation":"digits","suggestions":["123"]
            }
        }}),
    );
    run(
        &mut session,
        json!({"op":"inject_interaction","input":{"kind":"paste","text":"x"}}),
    );
    run(
        &mut session,
        json!({"op":"poll_interaction","timeout_ms":0}),
    );
    assert_eq!(
        run(&mut session, json!({"op":"poll_widget"})),
        json!({"key":1,"generation":1,"outcome":{"kind":"edit","event":"changed"}})
    );
    press(&mut session, KeySymbol::Enter);
    assert_eq!(
        run(&mut session, json!({"op":"poll_widget"}))["outcome"]["event"],
        json!({"validation_error":"enter digits only"})
    );

    run(
        &mut session,
        json!({"op":"inject_interaction","input":{"kind":"key","key":{"character":"a"},"phase":"press","modifiers":{"control":true}}}),
    );
    run(
        &mut session,
        json!({"op":"poll_interaction","timeout_ms":0}),
    );
    press(&mut session, KeySymbol::Backspace);
    assert_eq!(
        run(
            &mut session,
            json!({"op":"apply_editor_suggestion","key":1,"index":0})
        ),
        json!("changed")
    );
    assert_eq!(
        run(&mut session, json!({"op":"widget_state","key":1}))["value"],
        "123"
    );
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol, "*");
}
