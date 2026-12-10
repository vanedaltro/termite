use termite::{Error, Invalidation, Node, Property, Session, Size, Theme, Update, ViewError};

fn text(value: &str) -> Update {
    Update {
        key: 3,
        property: Property::Text(value.into()),
    }
}

#[test]
fn explicit_refresh_reuses_or_rebuilds_geometry_and_rejects_failed_composition() {
    use serde_json::json;
    use termite::{ReactiveEdit, ReactiveEffect, ReactiveRule};

    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(Node::label(1, "ready")).unwrap();
    let initial = session.draw().unwrap();
    session.refresh_component(1, ReactiveEffect::Paint).unwrap();
    let painted = session.draw().unwrap();
    assert!(std::ptr::eq(initial.geometry(), painted.geometry()));
    assert!(!std::ptr::eq(initial.cells(), painted.cells()));

    session
        .define_reactive("ready", json!(false), ReactiveRule::Boolean)
        .unwrap();
    session
        .watch_reactive_with_effect(1, "ready", 8, ReactiveEffect::Layout)
        .unwrap();
    session
        .set_reactive(&[ReactiveEdit {
            name: "ready".into(),
            value: json!(true),
        }])
        .unwrap();
    let laid_out = session.draw().unwrap();
    assert!(!std::ptr::eq(painted.geometry(), laid_out.geometry()));

    session
        .refresh_component(1, ReactiveEffect::Recompose)
        .unwrap();
    let invalid = Node::row(1, vec![Node::label(1, "invalid")]);
    assert!(session.submit(invalid).is_err());
    assert_eq!(
        session.pending_recomposition().unwrap(),
        [session.component(1).unwrap().id]
    );
    session.submit(Node::label(1, "updated")).unwrap();
    assert!(session.pending_recomposition().unwrap().is_empty());
}
#[test]
fn reactive_text_reuses_arrangement_and_invalid_batch_is_atomic() {
    let mut session = Session::headless(Size::new(8, 2), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::scroll(
                    2,
                    Size::new(8, 4),
                    0,
                    0,
                    Node::label(3, "old").with_class("message"),
                ),
                Node::button(4, "Go", 1),
            ],
        ))
        .unwrap();
    let original = session.draw().unwrap();
    let id = session.component(3).unwrap().id;

    let updates = [
        text("new"),
        Update {
            key: 3,
            property: Property::Scroll { x: 0, y: 2 },
        },
    ];
    assert!(matches!(
        session.update(&updates),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(3)))
    ));
    assert_eq!(session.draw().unwrap(), original);
    assert_eq!(
        session.update(&[text("old")]).unwrap().invalidation,
        Invalidation::None
    );

    let change = session.update(&[text("new"), text("next")]).unwrap();
    assert_eq!(change.keys, [3]);
    assert_eq!(change.invalidation, Invalidation::Paint);
    let repainted = session.draw().unwrap();
    assert!(std::ptr::eq(original.geometry(), repainted.geometry()));
    assert_eq!(repainted.cell(0, 0).unwrap().symbol, "n");
    assert_eq!(session.component(3).unwrap().id, id);
    assert_eq!(session.focused_key(), Some(4));
    assert_eq!(session.query("scroll > .message").unwrap(), [3]);

    let change = session
        .update(&[Update {
            key: 2,
            property: Property::Scroll { x: 0, y: 1 },
        }])
        .unwrap();
    assert_eq!(change.invalidation, Invalidation::Layout);
    let rearranged = session.draw().unwrap();
    assert!(!std::ptr::eq(repainted.geometry(), rearranged.geometry()));
    assert_eq!(rearranged.cell(0, 0).unwrap().symbol, " ");
}

#[test]
fn model_batches_validate_derive_and_notify_before_paint() {
    use serde_json::{Value, json};
    use termite::{
        Color, ReactiveEdit, ReactiveError, ReactiveExpression, ReactiveRule, ReactiveTerm, Style,
    };

    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session.submit(Node::label(3, "ready")).unwrap();
    let original = session.draw().unwrap();
    session
        .define_reactive(
            "count",
            json!(1),
            ReactiveRule::Integer {
                min: Some(0),
                max: None,
            },
        )
        .unwrap();
    session
        .derive_reactive(
            "total",
            ReactiveExpression::Sum {
                terms: vec![
                    ReactiveTerm::Name("count".into()),
                    ReactiveTerm::Value(json!(1)),
                ],
            },
        )
        .unwrap();
    session
        .derive_reactive(
            "label",
            ReactiveExpression::Concat {
                terms: vec![
                    ReactiveTerm::Value(json!("Total: ")),
                    ReactiveTerm::Name("total".into()),
                ],
            },
        )
        .unwrap();
    for (name, action) in [("total", 40), ("label", 41)] {
        session.watch_reactive(3, name, action).unwrap();
    }

    let count = |number: i64| ReactiveEdit {
        name: "count".into(),
        value: json!(number),
    };
    assert!(matches!(
        session.set_reactive(&[count(3), count(-1)]),
        Err(Error::InvalidReactive(ReactiveError::Validation(_)))
    ));
    assert!(matches!(
        session.set_reactive(&[count(i64::MAX)]),
        Err(Error::InvalidReactive(ReactiveError::Expression(_)))
    ));
    assert_eq!(session.reactive_value("count").unwrap(), &json!(1));
    assert!(session.poll_reactive().unwrap().is_none());

    assert_eq!(
        session.set_reactive(&[count(2), count(3)]).unwrap(),
        ["count", "total", "label"]
    );
    assert_eq!(
        session.set_reactive(&[count(4)]).unwrap(),
        ["count", "total", "label"]
    );
    let mut actions = Vec::new();
    let mut last_label = Value::Null;
    while let Some(change) = session.poll_reactive().unwrap() {
        actions.push(change.action);
        if change.name == "label" {
            last_label = change.value;
        }
    }
    assert_eq!(actions, [40, 41, 40, 41]);
    assert_eq!(last_label, json!("Total: 5"));
    session
        .update(&[
            text(last_label.as_str().unwrap()),
            Update {
                key: 3,
                property: Property::Style(Some(Style {
                    foreground: Color::Cyan,
                    ..Style::default()
                })),
            },
        ])
        .unwrap();
    let frame = session.draw().unwrap();
    assert!(std::ptr::eq(original.geometry(), frame.geometry()));
    assert_eq!(frame.cell(7, 0).unwrap().symbol, "5");
    assert_eq!(frame.cell(7, 0).unwrap().style.foreground, Color::Cyan);

    session.set_reactive(&[count(5)]).unwrap();
    session.submit(Node::button(3, "Replacement", 2)).unwrap();
    assert!(session.poll_reactive().unwrap().is_none());
}
