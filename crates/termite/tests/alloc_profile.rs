use termite::{
    CellBuffer, Color, Node, Progress, Rect, RichText, Session, Size, TextSpan, TextStyle, Theme,
    sparkline,
};

#[test]
fn hosted_and_alloc_renderers_share_styled_cells() {
    let size = Size::new(16, 4);
    let screen = Rect::new(0, 0, 16, 4);
    let theme = Theme::default();
    let text = RichText::new(vec![TextSpan::plain("A界 e\u{301}").styled(TextStyle {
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
