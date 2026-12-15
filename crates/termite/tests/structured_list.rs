use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Color, Error, InteractionInput, KeyPhase, KeySymbol, ListItem, Modifiers, Node, PointerButton,
    PointerKind, Session, Size, StructuredList, Theme, ViewError, WidgetOutcome, document,
};

fn input(session: &mut Session, input: InteractionInput) {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn press(session: &mut Session, key: KeySymbol) {
    input(
        session,
        InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        },
    );
}

fn pointer(session: &mut Session, column: u16, row: u16, pointer: PointerKind) {
    input(
        session,
        InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers: Modifiers::default(),
        },
    );
}

fn click(session: &mut Session, column: u16, row: u16) {
    pointer(session, column, row, PointerKind::Down(PointerButton::Left));
    pointer(session, column, row, PointerKind::Up(PointerButton::Left));
}

fn row(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn outcomes(session: &mut Session) -> Vec<(u64, WidgetOutcome)> {
    std::iter::from_fn(|| session.poll_widget().unwrap())
        .map(|event| (event.key, event.outcome))
        .collect()
}

fn list_scene(items: Value, extra: Value) -> Value {
    let mut list = json!({"kind":"choice","key":10,"control":"list","rows":3,"items":items});
    list.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    json!({"op":"submit","root":{"kind":"column","key":100,"children":[
        list,
        {"kind":"button","key":9,"text":"Below","action":90},
    ]}})
}

fn structured_items() -> Value {
    json!([
        {"key":1,"children":[{"kind":"label","key":11,"text":"One"}]},
        {"key":2,"label":"Two"},
    ])
}

#[test]
fn rejected_structured_list_configurations_keep_the_open_mount() {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    execute(&mut session, list_scene(structured_items(), json!({}))).unwrap();
    press(&mut session, KeySymbol::Down);
    let open = execute(&mut session, json!({"op":"widget_state","key":10})).unwrap();
    assert_eq!(open["cursor"], 2);
    assert_eq!(open["structured"], true);

    let invalid = |result: Result<Value, document::DocumentError>| {
        matches!(
            result,
            Err(document::DocumentError::Runtime(Error::InvalidView(
                ViewError::InvalidWidget(10)
            )))
        )
    };
    let rejected = [
        // Plain-control options do not apply to structured lists.
        list_scene(structured_items(), json!({"button_first":true})),
        list_scene(structured_items(), json!({"search":true})),
        list_scene(structured_items(), json!({"radio_mode":"set"})),
        // Structured items take their styling from their children.
        list_scene(
            json!([
                {"key":1,"children":[{"kind":"label","key":11,"text":"One"}]},
                {"key":2,"label":"Two","styled_label":"Two"},
            ]),
            json!({}),
        ),
        // An item has a label or children, never both or neither.
        list_scene(
            json!([{"key":1,"label":"One","children":[{"kind":"label","key":11,"text":"One"}]}]),
            json!({}),
        ),
        list_scene(
            json!([{"key":1},{"key":2,"children":[{"kind":"label","key":21,"text":"Two"}]}]),
            json!({}),
        ),
        // Items own at least one child.
        list_scene(json!([{"key":1,"children":[]}]), json!({})),
        // A selection names one enabled item.
        list_scene(structured_items(), json!({"selected":[1,2]})),
        list_scene(structured_items(), json!({"selected":[7]})),
        list_scene(
            json!([{"key":1,"disabled":true,"children":[{"kind":"label","key":11,"text":"One"}]}]),
            json!({"selected":[1]}),
        ),
    ];
    for request in rejected {
        assert!(invalid(execute(&mut session, request.clone())), "{request}");
    }
    // Item keys are node keys and share the view's uniqueness rule.
    assert!(matches!(
        execute(
            &mut session,
            list_scene(
                json!([{"key":1,"children":[{"kind":"label","key":1,"text":"One"}]}]),
                json!({}),
            ),
        ),
        Err(document::DocumentError::Runtime(Error::InvalidView(
            ViewError::DuplicateKey(1)
        )))
    ));
    assert!(matches!(
        execute(
            &mut session,
            list_scene(
                json!([{"key":9,"children":[{"kind":"label","key":11,"text":"One"}]}]),
                json!({}),
            ),
        ),
        Err(document::DocumentError::Runtime(Error::InvalidView(
            ViewError::DuplicateKey(9)
        )))
    ));
    // The errors that predate structured items keep their syntax class: an
    // unknown item field, children on a non-list control, and a plain item
    // without a label.
    let syntax = [
        list_scene(json!([{"key":1,"label":"One","rows":2}]), json!({})),
        list_scene(structured_items(), json!({"control":"options"})),
        list_scene(structured_items(), json!({"control":"select"})),
        list_scene(json!([{"key":1}]), json!({})),
        // Children on another control stay a syntax error ahead of option checks.
        list_scene(
            structured_items(),
            json!({"control":"options","search":true}),
        ),
    ];
    for request in syntax {
        assert!(
            matches!(
                execute(&mut session, request.clone()),
                Err(document::DocumentError::Syntax(_))
            ),
            "{request}"
        );
    }
    // A plain item with a null label keeps serde's type error message.
    match execute(
        &mut session,
        list_scene(json!([{"key":1,"label":null}]), json!({})),
    ) {
        Err(document::DocumentError::Syntax(error)) => assert!(
            error
                .to_string()
                .starts_with("invalid type: null, expected a string"),
            "{error}"
        ),
        other => panic!("{other:?}"),
    }

    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":10})).unwrap(),
        open
    );
    assert_eq!(row(&mut session, 1), "Two");
}

#[test]
fn rust_builders_measure_items_and_route_keys_pointers_and_wheel() {
    let mut session = Session::headless(Size::new(12, 5), Theme::default()).unwrap();
    let list = StructuredList::new(
        vec![
            ListItem::new(1, vec![Node::label(11, "Head"), Node::label(12, "Body")]),
            ListItem::new(2, vec![Node::label(21, "Off")]).disabled(),
            ListItem::new(
                3,
                vec![Node::label(31, "Three"), Node::button(32, "Go", 77)],
            ),
            ListItem::label(4, "Four\nhidden"),
        ],
        4,
    );
    session
        .submit(Node::column(
            100,
            vec![Node::structured_list(10, list), Node::label(9, "Below")],
        ))
        .unwrap();
    assert_eq!(row(&mut session, 0), "Head");
    assert_eq!(row(&mut session, 1), "Body");
    assert_eq!(row(&mut session, 2), "Off");
    assert_eq!(row(&mut session, 3), "Three");
    assert_eq!(row(&mut session, 4), "Below");
    let frame = session.draw().unwrap();
    assert_eq!(session.focused_key(), Some(10));
    // The focused cursor item paints its highlight under every row it owns.
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Indexed(4)
    );
    assert_eq!(
        frame.cell(8, 1).unwrap().style().background,
        Color::Indexed(4)
    );
    assert_ne!(
        frame.cell(0, 3).unwrap().style().background,
        Color::Indexed(4)
    );
    assert_eq!(
        frame.cell(0, 2).unwrap().style().foreground,
        Color::Indexed(8)
    );

    // Down skips the disabled item and reveals the two-row item.
    press(&mut session, KeySymbol::Down);
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Cursor { item: Some(3) })]
    );
    assert_eq!(row(&mut session, 0), "Body");
    assert_eq!(row(&mut session, 3), "Go");
    assert_eq!(session.structured_list(10).unwrap().scroll(), 1);
    press(&mut session, KeySymbol::Enter);
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Activated { item: 3 })]
    );

    // The descendant button handles its own click without activating the item.
    click(&mut session, 0, 3);
    assert!(outcomes(&mut session).is_empty());
    assert_eq!(session.focused_key(), Some(32));
    // The cursor highlight is painted only while the list itself is focused.
    let frame = session.draw().unwrap();
    assert_ne!(
        frame.cell(0, 2).unwrap().style().background,
        Color::Indexed(4)
    );
    // The wheel over a descendant button still pans the list.
    pointer(&mut session, 0, 3, PointerKind::Wheel { x: 0, y: 1 });
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Scrolled { x: 0, y: 2 })]
    );
    pointer(&mut session, 1, 2, PointerKind::Wheel { x: 0, y: -1 });
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Scrolled { x: 0, y: 1 })]
    );
    // Disabled rows ignore clicks.
    click(&mut session, 0, 1);
    assert!(outcomes(&mut session).is_empty());
    // A click on a plain child activates the enclosing item and focuses the list.
    click(&mut session, 1, 0);
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Activated { item: 1 })]
    );
    assert_eq!(session.focused_key(), Some(10));
    assert_eq!(session.structured_list(10).unwrap().selected(), Some(1));

    // The wheel pans by measured rows and stops at the tail.
    pointer(&mut session, 0, 2, PointerKind::Wheel { x: 0, y: 9 });
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Scrolled { x: 0, y: 2 })]
    );
    assert_eq!(row(&mut session, 0), "Off");
    assert_eq!(row(&mut session, 3), "Four");
    assert_eq!(session.structured_list(10).unwrap().cursor(), Some(1));
    // Keyboard movement resumes cursor reveal.
    press(&mut session, KeySymbol::End);
    press(&mut session, KeySymbol::Home);
    assert_eq!(
        outcomes(&mut session),
        [
            (10, WidgetOutcome::Cursor { item: Some(4) }),
            (10, WidgetOutcome::Cursor { item: Some(1) }),
        ]
    );
    assert_eq!(row(&mut session, 0), "Head");
}

#[test]
fn narrowing_reflows_item_heights_and_replacement_retains_keyed_state() {
    let mut session = Session::headless(Size::new(20, 6), Theme::default()).unwrap();
    let scene = |items: Value| json!({"op":"submit","root":{"kind":"choice","key":10,"control":"list","rows":6,"items":items}});
    let detail = json!({"kind":"rich_text","key":12,"spans":[{"text":"wrapping detail"}]});
    let toggle = json!({"kind":"choice","key":52,"control":"checkbox",
        "items":[{"key":1,"label":"Flag"}]});
    execute(
        &mut session,
        scene(json!([
            {"key":1,"children":[{"kind":"label","key":11,"text":"Title"},detail]},
            {"key":2,"label":"Two"},
            {"key":5,"children":[{"kind":"label","key":51,"text":"Five"},toggle]},
        ])),
    )
    .unwrap();
    let state = execute(&mut session, json!({"op":"widget_state","key":10})).unwrap();
    assert_eq!(state["items"], json!([[1, 0, 2], [2, 2, 1], [5, 3, 2]]));

    input(
        &mut session,
        InteractionInput::Resize {
            columns: 10,
            rows: 6,
        },
    );
    let state = execute(&mut session, json!({"op":"widget_state","key":10})).unwrap();
    assert_eq!(state["items"], json!([[1, 0, 3], [2, 3, 1], [5, 4, 2]]));
    assert_eq!(row(&mut session, 3), "Two");

    // A mounted descendant control keeps its own outcome.
    click(&mut session, 1, 5);
    let events = outcomes(&mut session);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, 52);
    click(&mut session, 0, 0);
    press(&mut session, KeySymbol::Down);
    outcomes(&mut session);

    // Reorder under stable keys and disable the selected item.
    execute(
        &mut session,
        scene(json!([
            {"key":5,"children":[{"kind":"label","key":51,"text":"Five"},toggle]},
            {"key":1,"disabled":true,"children":[{"kind":"label","key":11,"text":"Title"}]},
            {"key":2,"label":"Two"},
        ])),
    )
    .unwrap();
    let state = execute(&mut session, json!({"op":"widget_state","key":10})).unwrap();
    assert_eq!(state["cursor"], 2);
    assert_eq!(state["selected"], json!([]));
    assert_eq!(state["items"], json!([[5, 0, 2], [1, 2, 1], [2, 3, 1]]));
    let toggle = execute(&mut session, json!({"op":"widget_state","key":52})).unwrap();
    assert_eq!(toggle["selected"], json!([1]));
    assert_eq!(session.focused_key(), Some(10));
}

#[test]
fn disabled_items_disable_descendants_and_focus_reveals_descendants() {
    let mut session = Session::headless(Size::new(16, 6), Theme::default()).unwrap();
    let items = json!([
        {"key":1,"label":"One"},
        {"key":2,"disabled":true,"children":[
            {"kind":"label","key":21,"text":"Off"},
            {"kind":"button","key":22,"text":"Dead","action":5},
        ]},
        {"key":3,"label":null,"children":[
            {"kind":"label","key":31,"text":"Three"},
            {"kind":"button","key":32,"text":"Go","action":6},
        ]},
    ]);
    execute(&mut session, list_scene(items.clone(), json!({}))).unwrap();
    assert_eq!(row(&mut session, 2), "Dead");
    assert_eq!(session.focused_key(), Some(10));

    // A button inside a disabled item ignores clicks and keeps focus away.
    assert!(
        session
            .inject_interaction(InteractionInput::Pointer {
                column: 1,
                row: 2,
                pointer: PointerKind::Down(PointerButton::Left),
                modifiers: Modifiers::default(),
            })
            .unwrap()
    );
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert_eq!(routed.target, Some(10));
    pointer(&mut session, 1, 2, PointerKind::Up(PointerButton::Left));
    assert!(outcomes(&mut session).is_empty());
    assert_eq!(session.focused_key(), Some(10));

    // Tab skips the disabled button and reveals the focused descendant.
    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(32));
    assert_eq!(row(&mut session, 0), "Dead");
    assert_eq!(row(&mut session, 2), "Go");
    assert_eq!(session.structured_list(10).unwrap().scroll(), 2);
    assert_eq!(session.structured_list(10).unwrap().cursor(), Some(1));
    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(9));
    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(10));

    // A replacement keeps the retained selection over the one it names.
    press(&mut session, KeySymbol::Enter);
    assert_eq!(
        outcomes(&mut session),
        [(10, WidgetOutcome::Activated { item: 1 })]
    );
    execute(&mut session, list_scene(items, json!({"selected":[3]}))).unwrap();
    assert_eq!(session.structured_list(10).unwrap().selected(), Some(1));
}
