use termite::{Error, Invalidation, Node, Property, Session, Size, Theme, Update, ViewError};

fn text(value: &str) -> Update {
    Update {
        key: 3,
        property: Property::Text(value.into()),
    }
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
                    Node::label(3, "old").class("message"),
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
