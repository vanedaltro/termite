use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Choice, ChoiceItem, ChoiceKind, Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node,
    RadioMode, Session, Size, Theme, ViewError, Widget, WidgetOutcome, document,
};

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn radio(extra: Value) -> Value {
    let mut node = json!({"kind":"choice","key":1,"control":"radio",
        "items":[{"key":11,"label":"One"},{"key":12,"label":"Two","disabled":true},{"key":13,"label":"Three"}]});
    node.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    json!({"op":"submit","root":{"kind":"column","key":100,"children":[
        node,
        {"kind":"label","key":9,"text":"Below"},
    ]}})
}

fn invalid_widget(result: Result<Value, document::DocumentError>) -> bool {
    matches!(
        result,
        Err(document::DocumentError::Runtime(Error::InvalidView(
            ViewError::InvalidWidget(1)
        )))
    )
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

fn items(labels: &[(&str, bool)]) -> Vec<ChoiceItem> {
    labels
        .iter()
        .enumerate()
        .map(|(index, (label, disabled))| ChoiceItem {
            key: index as u64 + 1,
            label: (*label).into(),
            disabled: *disabled,
            separator: false,
        })
        .collect()
}

#[test]
fn rejected_radio_configurations_keep_the_mounted_set() {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    execute(
        &mut session,
        radio(json!({"radio_mode":"set","rows":3,"selected":[13]})),
    )
    .unwrap();
    let mounted = execute(&mut session, json!({"op":"widget_state","key":1})).unwrap();
    assert_eq!(mounted["selected"], json!([13]));
    assert_eq!(mounted["radio_mode"], "set");

    // Radio modes apply only to radio controls.
    for control in ["checkbox", "options", "select", "multi_select"] {
        let mut request = radio(json!({"radio_mode":"set"}));
        request["root"]["children"][0]["control"] = json!(control);
        request["root"]["children"][0]["items"] = json!([{"key":11,"label":"One"}]);
        assert!(invalid_widget(execute(&mut session, request)), "{control}");
    }
    // The explicit default is still a radio-only option.
    let mut default_checkbox = radio(json!({"radio_mode":"commit_on_move"}));
    default_checkbox["root"]["children"][0]["control"] = json!("checkbox");
    default_checkbox["root"]["children"][0]["items"] = json!([{"key":11,"label":"One"}]);
    assert!(invalid_widget(execute(&mut session, default_checkbox)));
    // A standalone radio has exactly one item.
    assert!(invalid_widget(execute(
        &mut session,
        radio(json!({"radio_mode":"standalone"}))
    )));
    let mut empty = radio(json!({"radio_mode":"standalone"}));
    empty["root"]["children"][0]["items"] = json!([]);
    assert!(invalid_widget(execute(&mut session, empty)));
    // Selected keys must name items.
    assert!(invalid_widget(execute(
        &mut session,
        radio(json!({"radio_mode":"set","selected":[11,99]}))
    )));
    let mut unknown = radio(json!({"radio_mode":"standalone","selected":[99]}));
    unknown["root"]["children"][0]["items"] = json!([{"key":11,"label":"One"}]);
    assert!(invalid_widget(execute(&mut session, unknown)));
    // The legacy radio contract is unchanged: no empty or disabled selection.
    assert!(invalid_widget(execute(
        &mut session,
        radio(json!({"selected":[]}))
    )));
    assert!(invalid_widget(execute(
        &mut session,
        radio(json!({"selected":[12]}))
    )));
    // Unknown mode names fail to parse.
    assert!(execute(&mut session, radio(json!({"radio_mode":"group"}))).is_err());

    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":1})).unwrap(),
        mounted
    );
}

#[test]
fn opt_in_modes_accept_empty_and_disabled_initial_values() {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    execute(
        &mut session,
        radio(json!({"radio_mode":"set","selected":[]})),
    )
    .unwrap();
    let state = execute(&mut session, json!({"op":"widget_state","key":1})).unwrap();
    assert_eq!(state["selected"], json!([]));
    assert_eq!(state["cursor"], 11);

    let mut solo = radio(json!({"radio_mode":"standalone","selected":[11]}));
    solo["root"]["children"][0]["items"] = json!([{"key":11,"label":"Off","disabled":true}]);
    execute(&mut session, solo).unwrap();
    let state = execute(&mut session, json!({"op":"widget_state","key":1})).unwrap();
    assert_eq!(state["selected"], json!([11]));
    assert_eq!(state["cursor"], Value::Null);
    // A disabled standalone radio is not a focus stop.
    execute(&mut session, json!({"op":"focus","key":1})).unwrap_err();
}

#[test]
fn invalid_value_updates_leave_state_intact() {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    execute(
        &mut session,
        radio(json!({"radio_mode":"set","selected":[13]})),
    )
    .unwrap();
    let before = execute(&mut session, json!({"op":"widget_state","key":1})).unwrap();
    let update =
        |key: u64, item: u64| json!({"op":"set_radio_value","key":key,"item":item,"value":true});
    // An item that is not in the set.
    assert!(invalid_widget(execute(&mut session, update(1, 99))));
    // A component that is not a choice.
    assert!(matches!(
        execute(&mut session, update(9, 11)),
        Err(document::DocumentError::Runtime(Error::InvalidView(
            ViewError::UnsupportedProperty(9)
        )))
    ));
    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":1})).unwrap(),
        before
    );
    assert_eq!(session.poll_widget().unwrap(), None);

    // A legacy radio has no typed value update.
    execute(&mut session, radio(json!({}))).unwrap();
    let legacy = execute(&mut session, json!({"op":"widget_state","key":1})).unwrap();
    assert!(invalid_widget(execute(&mut session, update(1, 13))));
    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":1})).unwrap(),
        legacy
    );
    assert_eq!(session.poll_widget().unwrap(), None);
}

#[test]
fn rust_builders_configure_both_modes_in_either_order() {
    let set_items = || items(&[("Off", true), ("Two", false), ("Three", false)]);
    let before = Choice::new(ChoiceKind::Radio, set_items(), 3)
        .initially_selected([2, 1])
        .with_radio_mode(RadioMode::Set);
    let after = Choice::new(ChoiceKind::Radio, set_items(), 3)
        .with_radio_mode(RadioMode::Set)
        .initially_selected([2, 1]);
    assert_eq!(before, after);
    assert_eq!(after.selected().collect::<Vec<_>>(), vec![1]);
    assert_eq!(after.cursor(), Some(2));
    assert_eq!(after.radio_mode(), RadioMode::Set);
    // Without explicit keys, a new mode starts unchecked.
    let unchecked = Choice::new(ChoiceKind::Radio, set_items(), 3).with_radio_mode(RadioMode::Set);
    assert_eq!(unchecked.selected().count(), 0);
    assert_eq!(unchecked.cursor(), Some(2));
    // Returning to the legacy mode keeps the legacy default value.
    let legacy =
        Choice::new(ChoiceKind::Radio, set_items(), 3).with_radio_mode(RadioMode::CommitOnMove);
    assert_eq!(legacy, Choice::new(ChoiceKind::Radio, set_items(), 3));
    assert_eq!(legacy.selected().collect::<Vec<_>>(), vec![2]);

    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    let solo = Choice::new(ChoiceKind::Radio, items(&[("Solo", false)]), 1)
        .with_radio_mode(RadioMode::Standalone);
    session
        .submit(Node::column(
            100,
            vec![
                Node::widget(1, Widget::Choice(solo)),
                Node::widget(2, Widget::Choice(unchecked)),
            ],
        ))
        .unwrap();
    session.focus(1).unwrap();
    press(&mut session, KeySymbol::Character(' '));
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Chosen {
            item: 1,
            selected: vec![1]
        }
    );
    press(&mut session, KeySymbol::Right);
    assert_eq!(session.poll_widget().unwrap(), None);

    session.focus(2).unwrap();
    press(&mut session, KeySymbol::Down);
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Cursor { item: Some(3) }
    );
    assert!(session.set_radio_value(2, 1, true, None).unwrap());
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::Chosen {
            item: 1,
            selected: vec![1]
        }
    );
    // A stale generation never changes the mounted set.
    let generation = session.component(2).unwrap().id.generation;
    assert!(
        !session
            .set_radio_value(2, 3, true, Some(generation + 1))
            .unwrap()
    );
    assert!(
        session
            .set_radio_value(2, 3, true, Some(generation))
            .unwrap()
    );
    let Some(Widget::Choice(choice)) = session.widget(2) else {
        panic!("radio set is mounted");
    };
    assert_eq!(choice.selected().collect::<Vec<_>>(), vec![3]);
}

#[test]
fn widget_state_names_the_default_radio_mode_and_select_policy() {
    let mut session = Session::headless(Size::new(20, 6), Theme::default()).unwrap();
    let state =
        |session: &mut Session| execute(session, json!({"op":"widget_state","key":1})).unwrap();
    // The default radio mode has a descriptive name (ABI 1.149, D-15).
    execute(&mut session, radio(json!({}))).unwrap();
    assert_eq!(state(&mut session)["radio_mode"], "commit_on_move");
    execute(&mut session, radio(json!({"radio_mode":"commit_on_move"}))).unwrap();
    assert_eq!(state(&mut session)["radio_mode"], "commit_on_move");
    // The `legacy` alias was removed in 0.7 (API-22).
    assert!(matches!(
        execute(&mut session, radio(json!({"radio_mode":"legacy"}))),
        Err(document::DocumentError::Syntax(_))
    ));
    assert_eq!(RadioMode::default(), RadioMode::CommitOnMove);

    let select = |extra: Value| {
        let mut request = radio(extra);
        request["root"]["children"][0]["control"] = json!("select");
        request
    };
    for (policy, reported) in [
        (None, "sticky"),
        (Some("sticky"), "sticky"),
        (Some("clearable"), "clearable"),
        (Some("required"), "required"),
    ] {
        let extra = policy.map_or(json!({}), |policy| json!({ "value_policy": policy }));
        execute(&mut session, select(extra)).unwrap();
        let state = state(&mut session);
        assert_eq!(state["value_policy"], reported, "{policy:?}");
        assert!(state.get("radio_mode").is_none());
    }
    assert!(matches!(
        execute(&mut session, select(json!({"value_policy":"legacy"}))),
        Err(document::DocumentError::Syntax(_))
    ));
    assert_eq!(
        termite::SelectValuePolicy::default(),
        termite::SelectValuePolicy::Sticky
    );
    // Other controls report neither.
    let mut checkbox = radio(json!({}));
    checkbox["root"]["children"][0]["control"] = json!("checkbox");
    checkbox["root"]["children"][0]["items"] = json!([{"key":11,"label":"One"}]);
    execute(&mut session, checkbox).unwrap();
    let state = state(&mut session);
    assert!(state.get("radio_mode").is_none() && state.get("value_policy").is_none());
}
