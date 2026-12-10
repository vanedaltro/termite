use std::time::Duration;

use serde_json::json;
use termite::{
    AttributedRichText, AttributedTextSpan, ComponentId, Error, InteractionInput, Modifiers, Node,
    PointerButton, PointerKind, Property, RichText, Session, Size, TextSelection,
    TextSelectionPoint, TextSpan, TextStyle, Theme, Update, ViewError, document,
};

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn pointer(session: &mut Session, column: u16, row: u16, pointer: PointerKind) {
    assert!(
        session
            .inject_interaction(InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers: Modifiers::default(),
            })
            .unwrap()
    );
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
}

fn drag(session: &mut Session, from: (u16, u16), to: (u16, u16)) {
    pointer(
        session,
        from.0,
        from.1,
        PointerKind::Down(PointerButton::Left),
    );
    pointer(session, to.0, to.1, PointerKind::Drag(PointerButton::Left));
    pointer(session, to.0, to.1, PointerKind::Up(PointerButton::Left));
}

fn point(key: u64, generation: u64, offset: usize) -> TextSelectionPoint {
    TextSelectionPoint {
        component: ComponentId { key, generation },
        offset,
    }
}

#[test]
fn rust_builders_select_and_copy_across_label_and_rich_text() {
    let mut session = session(12, 4);
    let styled = AttributedRichText::from(RichText::new(vec![
        TextSpan::plain("Alpha").styled(TextStyle {
            bold: Some(true),
            ..TextStyle::default()
        }),
        TextSpan::plain(" beta gamma"),
    ]))
    .with_wrap_trim(true);
    session
        .submit(Node::column(
            1,
            vec![
                Node::attributed_text(2, styled).with_text_selection(true),
                Node::label(3, "Delta epsilon").with_text_selection(true),
                Node::label(4, "opted out").with_text_selection(false),
            ],
        ))
        .unwrap();
    drag(&mut session, (2, 0), (4, 2));
    let expected = TextSelection {
        start: point(2, 2, 2),
        end: point(3, 3, 4),
        text: "pha beta gamma\nDelt".into(),
    };
    assert_eq!(session.text_selection().unwrap(), Some(expected.clone()));
    assert_eq!(
        session.copy_text_selection().unwrap().as_deref(),
        Some("pha beta gamma\nDelt")
    );
    assert_eq!(session.clipboard().unwrap(), Some("pha beta gamma\nDelt"));

    // A node that opted out is neither an endpoint nor part of the text.
    drag(&mut session, (0, 3), (3, 3));
    assert_eq!(session.text_selection().unwrap(), None);
    assert_eq!(session.clipboard().unwrap(), Some("pha beta gamma\nDelt"));
    assert_eq!(session.copy_text_selection().unwrap(), None);
    assert!(!session.clear_text_selection().unwrap());
}

#[test]
fn text_selection_on_other_nodes_is_rejected() {
    let mut session = session(8, 2);
    for node in [
        Node::button(1, "Go", 9).with_text_selection(true),
        Node::column(1, vec![Node::label(2, "a")]).with_text_selection(true),
    ] {
        assert!(matches!(
            session.submit(node),
            Err(Error::InvalidView(ViewError::UnsupportedProperty(1)))
        ));
    }
    let error = document::execute(
        &mut session,
        &json!({"op":"submit","root":{"kind":"editor","key":5,"mode":"field","selectable":true}})
            .to_string(),
    )
    .unwrap_err();
    assert!(root_cause(&error).contains("component 5"), "{error:?}");
    // Disabling the option is accepted on any node.
    session
        .submit(Node::button(1, "Go", 9).with_text_selection(false))
        .unwrap();
}

#[test]
fn copied_text_keeps_tabs_and_clamps_after_shorter_text() {
    let mut session = session(16, 2);
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "a\tb").with_text_selection(true),
                Node::label(3, "tail text").with_text_selection(true),
            ],
        ))
        .unwrap();
    // The tab spans cells 1 through 7 and maps back to one source grapheme.
    drag(&mut session, (4, 0), (6, 1));
    let selection = session.text_selection().unwrap().unwrap();
    assert_eq!(selection.start, point(2, 2, 1));
    assert_eq!(selection.text, "\tb\ntail t");

    session
        .update(&[Update {
            key: 3,
            property: Property::Text("ta".into()),
        }])
        .unwrap();
    let selection = session.text_selection().unwrap().unwrap();
    assert_eq!(selection.end, point(3, 3, 2));
    assert_eq!(selection.text, "\tb\nta");
}

#[test]
fn losing_terminal_focus_ends_the_drag_and_unmounting_clears_it() {
    let mut session = session(12, 2);
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "first").with_text_selection(true),
                Node::label(3, "second").with_text_selection(true),
            ],
        ))
        .unwrap();
    pointer(&mut session, 0, 0, PointerKind::Down(PointerButton::Left));
    pointer(&mut session, 3, 0, PointerKind::Drag(PointerButton::Left));
    session
        .inject_interaction(InteractionInput::TerminalFocus { focused: false })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    pointer(&mut session, 3, 1, PointerKind::Drag(PointerButton::Left));
    assert_eq!(
        session
            .text_selection()
            .unwrap()
            .map(|selection| selection.text),
        Some("fir".into())
    );

    session
        .submit(Node::column(
            1,
            vec![Node::label(3, "second").with_text_selection(true)],
        ))
        .unwrap();
    assert_eq!(session.text_selection().unwrap(), None);
}

#[test]
fn wide_graphemes_and_hard_breaks_use_source_offsets() {
    let mut session = session(8, 2);
    session
        .submit(
            Node::attributed_text(
                1,
                AttributedRichText::new(vec![AttributedTextSpan::from(TextSpan::plain("x界y\nz"))]),
            )
            .with_text_selection(true),
        )
        .unwrap();
    // The right half of the wide grapheme starts the selection at the grapheme.
    drag(&mut session, (2, 0), (1, 1));
    let selection = session.text_selection().unwrap().unwrap();
    assert_eq!((selection.start.offset, selection.end.offset), (1, 5));
    assert_eq!(selection.text, "界y\nz");
}

/// The innermost error of a chain: the specific message that `Display`
/// leaves to `source()`.
fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}
