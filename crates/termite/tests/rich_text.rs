// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use termite::{
    Color, MarkdownDocument, Node, RichText, Session, Size, TextAlign, TextOverflow, TextSpan,
    TextStyle, TextTarget, Theme,
};

#[test]
fn rich_text_preserves_clusters_across_style_boundaries_and_wraps_full_glyphs() {
    let text = RichText::new(vec![
        TextSpan::plain("e").styled(TextStyle {
            foreground: Some(Color::Cyan),
            ..TextStyle::default()
        }),
        TextSpan::plain("\u{301}界!"),
    ]);
    let glyphs = text.layout(2, 3);
    let rows: Vec<_> = glyphs
        .iter()
        .map(|glyph| (glyph.row, glyph.column, glyph.width, glyph.text.as_str()))
        .collect();
    assert_eq!(
        rows,
        [(0, 0, 1, "e\u{301}"), (1, 0, 2, "界"), (2, 0, 1, "!")]
    );
    assert_eq!(glyphs[0].style.foreground, Some(Color::Cyan));
}

#[test]
fn rich_text_aligns_scrolls_and_ellipsizes_at_cell_boundaries() {
    let mut text = RichText::plain("界abc\nHi");
    text.overflow = TextOverflow::Ellipsis;
    let clipped = text.layout(3, 1);
    assert_eq!(
        clipped
            .iter()
            .map(|glyph| glyph.text.as_str())
            .collect::<String>(),
        "界…"
    );
    text.overflow = TextOverflow::Clip;
    text.scroll_x = 1;
    assert_eq!(
        text.layout(3, 1)
            .iter()
            .map(|glyph| glyph.text.as_str())
            .collect::<String>(),
        "ab"
    );
    text.scroll_x = 0;
    text.scroll_y = 1;
    text.align = TextAlign::End;
    assert_eq!(text.layout(5, 1)[0].column, 3);
}

#[test]
fn markdown_heading_uses_wrapped_row_and_visible_link_keeps_target() {
    let source = "# Start\n\na paragraph wraps\n\n## Details\n\n[read](https://example.com)\n\n| A | B |\n| --- | --- |\n| 1 | 2 |";
    let mut markdown = MarkdownDocument::parse(source);
    assert_eq!(markdown.headings()[1].title, "Details");
    assert!(markdown.reveal_heading(1, 10));
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    session
        .submit(Node::rich_text(7, markdown.into_text()))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol, "D");
    assert_eq!(frame.cell(0, 1).unwrap().symbol, "r");
    assert_eq!(
        frame.text_target(0, 1),
        Some((7, &TextTarget::Link("https://example.com".into())))
    );
    assert_eq!(frame.cell(2, 2).unwrap().symbol, "│");
}

#[test]
fn text_wrap_reserves_rows_in_a_column() {
    let mut session = Session::headless(Size::new(2, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::rich_text(2, RichText::plain("a界b")),
                Node::label(3, "ok"),
            ],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol, "a");
    assert_eq!(frame.cell(0, 1).unwrap().symbol, "界");
    assert_eq!(frame.cell(0, 2).unwrap().symbol, "b");
    assert_eq!(frame.cell(0, 3).unwrap().symbol, "o");
}

#[test]
fn document_replies_include_markdown_headings_and_clipped_link_targets() {
    use serde_json::json;
    use termite::document::execute;

    let mut session = Session::headless(Size::new(8, 2), Theme::default()).unwrap();
    let headings = execute(
        &mut session,
        r##"{"op":"markdown_headings","source":"# Intro\n\n## More"}"##,
    )
    .unwrap();
    assert_eq!(
        headings,
        json!([{"level":1,"title":"Intro"},{"level":2,"title":"More"}])
    );
    execute(&mut session, r#"{"op":"submit","root":{"key":7,"kind":"rich_text","spans":[{"text":"界","target":{"link":"about:blank"}}]}}"#).unwrap();
    for column in [0, 1] {
        let request = json!({"op": "text_at", "column": column, "row": 0}).to_string();
        let target = execute(&mut session, &request).unwrap();
        assert_eq!(target, json!({"key":7,"target":{"link":"about:blank"}}));
    }
    assert!(
        execute(&mut session, r#"{"op":"text_at","column":2,"row":0}"#)
            .unwrap()
            .is_null()
    );
}

#[test]
fn escaped_markup_is_literal_and_trusted_links_activate_through_focus() {
    use std::time::Duration;
    use termite::{Event, Input, WidgetOutcome, escape_markup};

    let escaped = escape_markup(r"[bold]name\[x]");
    let text =
        RichText::from_markup(&format!("[bold]{escaped}[/] [link=about:blank]Read[/]")).unwrap();

    assert_eq!(text.spans[0].text, r"[bold]name\[x]");
    assert_eq!(text.spans[0].style.bold, Some(true));
    assert_eq!(text.spans[0].target, None);
    assert!(RichText::from_markup("abc[bold]unclosed").is_err());

    let mut session = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    session.submit(Node::rich_text(7, text)).unwrap();
    assert_eq!(session.focused_key(), Some(7));
    session.inject(Input::Enter).unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .unwrap()
            .unwrap()
            .outcome,
        Event::Updated
    );
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::TextActivated {
            target: TextTarget::Link("about:blank".into())
        }
    );
    assert!(session.poll_widget().unwrap().is_none());
}
