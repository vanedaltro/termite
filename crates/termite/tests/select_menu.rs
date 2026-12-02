use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Choice, ChoiceItem, ChoiceKind, Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node,
    SelectAppearance, SelectPresentation, SelectValuePolicy, Session, Size, Theme, ViewError,
    Widget, WidgetOutcome, document,
};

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

fn items(labels: &[&str]) -> Vec<ChoiceItem> {
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| ChoiceItem {
            key: index as u64 + 1,
            label: (*label).into(),
            disabled: false,
            separator: false,
        })
        .collect()
}

fn row(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn select_scene(select: Value) -> Value {
    json!({"op":"submit","root":{"kind":"column","key":100,"children":[
        select,
        {"kind":"button","key":9,"text":"Below","action":90},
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

#[test]
fn rejected_select_configurations_keep_the_open_mount() {
    let mut session = Session::headless(Size::new(16, 8), Theme::default()).unwrap();
    let select = |extra: Value| {
        let mut node = json!({"kind":"choice","key":1,"control":"select",
            "items":[{"key":1,"label":"One"},{"key":2,"label":"Two"}]});
        node.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        select_scene(node)
    };
    execute(
        &mut session,
        select(json!({"presentation":"floating","value_policy":"required"})),
    )
    .unwrap();
    press(&mut session, KeySymbol::Enter);
    press(&mut session, KeySymbol::Down);
    let open = execute(&mut session, json!({"op":"widget_state","key":1})).unwrap();
    assert_eq!(open["expanded"], true);
    assert_eq!(open["cursor"], 2);

    // A required value cannot be cleared or left without an enabled option.
    assert!(invalid_widget(execute(
        &mut session,
        select(json!({"presentation":"floating","value_policy":"required","selected":[]})),
    )));
    let mut disabled = select(json!({"presentation":"floating","value_policy":"required"}));
    disabled["root"]["children"][0]["items"] = json!([{"key":3,"label":"Off","disabled":true}]);
    assert!(invalid_widget(execute(&mut session, disabled)));
    let mut empty = select(json!({"presentation":"floating","value_policy":"required"}));
    empty["root"]["children"][0]["items"] = json!([]);
    assert!(invalid_widget(execute(&mut session, empty)));
    // Select presentation and value options do not apply to other choice controls.
    for option in [
        json!({"presentation":"floating"}),
        json!({"appearance":"bordered"}),
        json!({"value_policy":"clearable"}),
        json!({"search":true}),
        json!({"prompt":"Pick"}),
    ] {
        let mut request = select(option);
        request["root"]["children"][0]["control"] = json!("options");
        assert!(invalid_widget(execute(&mut session, request)));
    }
    let mut multiline = select(json!({"prompt":"Pick\none"}));
    multiline["root"]["children"][0]["presentation"] = json!("floating");
    assert!(invalid_widget(execute(&mut session, multiline)));

    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":1})).unwrap(),
        open
    );
    assert_eq!(row(&mut session, 2), "    Two");
}

#[test]
fn rust_builders_compose_a_bordered_clearable_menu_in_every_frame_export() {
    let mut session = Session::headless(Size::new(14, 9), Theme::default()).unwrap();
    let choice = Choice::new(ChoiceKind::Select, items(&["Red", "Green"]), 12)
        .with_presentation(SelectPresentation::Floating)
        .with_appearance(SelectAppearance::Bordered)
        .with_value_policy(SelectValuePolicy::Clearable)
        .with_prompt("None")
        .initially_selected([2]);
    session
        .submit(Node::column(
            100,
            vec![
                Node::widget(1, Widget::Choice(choice)),
                Node::label(9, "Below"),
            ],
        ))
        .unwrap();
    assert_eq!(row(&mut session, 1), "│▾ Green     │");
    assert_eq!(row(&mut session, 3), "Below");

    press(&mut session, KeySymbol::Enter);
    let bounds = session.select_menu_bounds(1).unwrap().unwrap();
    assert_eq!(
        (bounds.x, bounds.y, bounds.width, bounds.height),
        (0, 3, 14, 5)
    );
    assert_eq!(row(&mut session, 4), "│    None    │");
    assert_eq!(row(&mut session, 6), "│    Green   │");
    let svg = session.draw().unwrap().snapshot_svg();
    // The export draws one text element per cell; row 4 holds the menu's clear row.
    let glyph = |column: u16, row: u16| {
        format!(
            "x=\"{}\" y=\"{}\" fill=\"#808080\" font-family=\"monospace\" font-size=\"14\" font-weight=\"normal\" textLength=\"8\" lengthAdjust=\"spacingAndGlyphs\">{}</text>",
            column * 8,
            row * 16 + 13,
            "None".chars().nth(usize::from(column - 5)).unwrap()
        )
    };
    assert!(
        (5..9).all(|column| svg.contains(&glyph(column, 4))),
        "{svg}"
    );

    press(&mut session, KeySymbol::Up);
    press(&mut session, KeySymbol::Up);
    press(&mut session, KeySymbol::Enter);
    let event = session.poll_widget().unwrap().unwrap();
    assert!(matches!(
        event.outcome,
        WidgetOutcome::Cursor { item: Some(2) }
    ));
    let event = session.poll_widget().unwrap().unwrap();
    assert!(matches!(
        event.outcome,
        WidgetOutcome::Cursor { item: Some(1) }
    ));
    let event = session.poll_widget().unwrap().unwrap();
    assert!(matches!(
        event.outcome,
        WidgetOutcome::Cursor { item: None }
    ));
    let event = session.poll_widget().unwrap().unwrap();
    assert_eq!(event.outcome, WidgetOutcome::SelectCleared {});
    assert_eq!(session.select_menu_bounds(1).unwrap(), None);
    assert_eq!(row(&mut session, 1), "│▾ None      │");
    assert_eq!(row(&mut session, 3), "Below");
}

#[test]
fn search_resets_on_the_session_clock_boundary() {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    let choice = Choice::new(ChoiceKind::Select, items(&["Ant", "Bee", "Bat"]), 4)
        .with_presentation(SelectPresentation::Floating)
        .with_search(true);
    session
        .submit(Node::widget(1, Widget::Choice(choice)))
        .unwrap();
    press(&mut session, KeySymbol::Enter);
    press(&mut session, KeySymbol::Character('b'));
    press(&mut session, KeySymbol::Character('a'));
    let state =
        |session: &mut Session| execute(session, json!({"op":"widget_state","key":1})).unwrap();
    assert_eq!(state(&mut session)["cursor"], 3);
    session
        .advance_clock(termite::SELECT_SEARCH_TIMEOUT - Duration::from_millis(1))
        .unwrap();
    assert_eq!(state(&mut session)["query"], "ba");
    session.advance_clock(Duration::from_millis(1)).unwrap();
    assert_eq!(state(&mut session)["query"], "");
    // A fresh query starts from the first character after the timeout.
    press(&mut session, KeySymbol::Character('n'));
    assert_eq!(state(&mut session)["cursor"], 1);
    assert_eq!(state(&mut session)["selected"], json!([]));
}
