use termite::{
    AttributedStyle, CellBuffer, Color, Node, Progress, Rect, RichText, Session, Size,
    TextAttributes, TextSpan, TextStyle, Theme, sparkline,
};

#[test]
fn hosted_and_alloc_renderers_share_styled_cells() {
    let size = Size::new(16, 4);
    let screen = Rect::new(0, 0, 16, 4);
    let theme = Theme::default();
    let text = RichText::new(vec![TextSpan::plain("A界\te\u{301}").styled(TextStyle {
        bold: Some(true),
        foreground: Some(Color::Cyan),
        ..TextStyle::default()
    })]);
    let progress = Progress {
        label: "Load".into(),
        total: Some(10),
        position: 4,
        columns: 7,
        ..Progress::default()
    }
    .display();
    let samples = sparkline(&[2, 1, 4, 3], 5, None);
    let mut buffer = CellBuffer::new(size).unwrap();
    for (row, text) in [&text, &progress, &samples].into_iter().enumerate() {
        buffer.paint(text, Rect::new(0, row as i32, 16, 1), screen, theme.text);
    }
    assert_eq!(buffer.cell(8, 0).unwrap().symbol, "e\u{301}");
    let pad = buffer.cell(7, 0).unwrap();
    assert_eq!(pad.symbol, " ");
    assert_eq!(pad.style.foreground, Color::Cyan);
    assert!(pad.style.bold);
    let mut session = Session::headless(size, theme).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::rich_text(2, text),
                Node::rich_text(3, progress),
                Node::rich_text(4, samples),
            ],
        ))
        .unwrap();
    assert_eq!(session.draw().unwrap().cells(), buffer.cells());
}

#[test]
fn region_clear_and_buffer_diffs_preserve_wide_cell_occupancy() {
    let screen = Rect::new(0, 0, 5, 1);
    let mut source = CellBuffer::new(Size::new(5, 1)).unwrap();
    let theme = Theme::default();
    source.paint(&RichText::plain("a界b"), screen, screen, theme.text);
    let mut target = source.clone();
    target.clear(Rect::new(2, 0, 2, 1));
    assert_eq!(target.cell(1, 0).unwrap().symbol, "界");
    assert_eq!(target.cell(2, 0).unwrap().width, 0);
    assert_eq!(target.cell(3, 0).unwrap().symbol, " ");
    assert_eq!(source.diff(&target).unwrap().count(), 1);
    target.clear(Rect::new(1, 0, 2, 1));
    assert_eq!(target.cell(2, 0).unwrap().width, 1);
    let mut composed = CellBuffer::new(Size::new(5, 1)).unwrap();
    composed.compose(&source, 1, 0, screen);
    assert_eq!(composed.cell(2, 0).unwrap().symbol, "界");
    assert_eq!(composed.cell(3, 0).unwrap().width, 0);
}

#[test]
fn custom_drawables_match_batched_foreign_drawing_and_keep_app_state() {
    let size = Size::new(5, 2);
    let screen = Rect::new(0, 0, 5, 2);
    let mut state = String::from("界");
    let custom = |state: &str| {
        Node::custom(1, size, |buffer| {
            buffer.paint_attributed(
                &RichText::plain(state),
                screen,
                screen,
                AttributedStyle {
                    style: termite::Style {
                        foreground: Color::Cyan,
                        ..termite::Style::default()
                    },
                    attributes: TextAttributes {
                        italic: true,
                        ..TextAttributes::default()
                    },
                },
            );
        })
        .unwrap()
    };
    let mut native = Session::headless(size, Theme::default()).unwrap();
    native.submit(custom(&state)).unwrap();
    let mut foreign = Session::headless(size, Theme::default()).unwrap();
    foreign
        .set_stylesheet("#custom { text-style: italic; }")
        .unwrap();
    let compare = |native: &mut Session, foreign: &mut Session, state: &str| {
        let command = serde_json::json!({
            "op": "submit", "root": { "kind": "drawing", "id":"custom", "key":1, "columns":5, "rows":2, "commands":[
                { "geometry":{"shape":"text", "at":{"x":0,"y":0},"text":state}, "style":{"foreground":2} }
            ]}
        });
        termite::document::execute(foreign, &command.to_string()).unwrap();
        let cursor = Some(termite::Cursor { column: 3, row: 1 });
        native.set_cursor(cursor).unwrap();
        foreign.set_cursor(cursor).unwrap();
        let native_frame = native.draw().unwrap();
        let foreign_frame = foreign.draw().unwrap();
        assert_eq!(
            native_frame.snapshot_bytes(),
            foreign_frame.snapshot_bytes()
        );
        assert_eq!(
            native_frame.snapshot_attributed_bytes(),
            foreign_frame.snapshot_attributed_bytes()
        );
        assert_eq!(native.cursor().unwrap(), foreign.cursor().unwrap());
    };
    compare(&mut native, &mut foreign, &state);
    state.push('!');
    assert!(
        native
            .submit_with_lifecycle(custom(&state))
            .unwrap()
            .is_empty()
    );
    compare(&mut native, &mut foreign, &state);
}
