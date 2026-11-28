use std::num::NonZeroU16;

use serde_json::json;
use termite::{
    Color, Error, LogView, Node, Session, Size, TextSpan, TextStyle, Theme, Widget, display_value,
};

fn rows(log: &LogView) -> [String; 2] {
    let mut output = [String::new(), String::new()];
    for glyph in log.display(2).layout(30, 2) {
        output[usize::from(glyph.row)].push_str(&glyph.text);
    }
    output
}

#[test]
fn eviction_preserves_the_remaining_visible_history_while_tail_following_is_paused() {
    let mut log = LogView::new(4, true);
    for entry in ["one", "two", "three", "four"] {
        log.append_plain(entry);
    }
    assert_eq!(rows(&log), ["three", "four"]);
    log.scroll_to(0, 1, 2);
    log.append_plain("five");
    assert_eq!(log.len(), 4);
    assert_eq!(rows(&log), ["two", "three"]);
    log.scroll_to(0, usize::MAX, 2);
    log.append_plain("six");
    assert_eq!(rows(&log), ["five", "six"]);
    log.scroll_to(1, usize::MAX, 2);
    assert_eq!(rows(&log), ["ive", "ix"]);
}

#[test]
fn structured_values_show_escaped_keys_and_do_not_color_string_values() {
    let text = display_value(&json!({"a\"b": [": value", 2]}));
    assert!(
        text.spans
            .iter()
            .any(|span| span.text.contains("a\\\"b") && span.style.foreground == Some(Color::Cyan))
    );
    assert!(
        text.spans
            .iter()
            .any(|span| span.text.contains(": value") && span.style.foreground.is_none())
    );
}

#[test]
fn a_log_window_preserves_styles_after_large_multiline_entries() {
    let mut log = LogView::new(3, true);
    log.append_plain("old\n".repeat(70_000));
    log.append(vec![
        TextSpan::plain("left\r"),
        TextSpan::plain("\nright").styled(TextStyle {
            foreground: Some(Color::Cyan),
            ..TextStyle::default()
        }),
    ]);
    assert_eq!(rows(&log), ["left", "right"]);
    assert!(log.offset(2).1 > usize::from(u16::MAX));
    let window = log.display(1);
    let glyphs = window.layout(30, 1);
    assert_eq!(
        glyphs
            .iter()
            .map(|glyph| glyph.text.as_str())
            .collect::<String>(),
        "right"
    );
    assert!(
        glyphs
            .iter()
            .all(|glyph| glyph.style.foreground == Some(Color::Cyan))
    );

    log.scroll_to(4, 0, 2);
    assert!(!log.following());
    log.clear();
    assert!(log.is_empty());
    assert!(log.following());
    assert_eq!(log.offset(2), (0, 0));
}

#[test]
fn wrapped_entries_keep_visual_rows_beyond_the_terminal_coordinate_range() {
    let mut log = LogView::new(1, true);
    log.append_wrapped(
        vec![TextSpan::plain(format!("{}tail\n", "x".repeat(70_000)))],
        NonZeroU16::new(1).unwrap(),
    );
    assert_eq!(log.len(), 1);
    assert_eq!(log.offset(2), (0, 70_003));
    assert_eq!(rows(&log), ["l", ""]);
}

#[test]
fn line_retention_handles_crlf_across_spans_and_keeps_empty_rows() {
    let mut log = LogView::new(2, true).with_max_lines(Some(2));
    log.append(vec![
        TextSpan::plain("oversized\r"),
        TextSpan::plain("\n界\n").styled(TextStyle {
            foreground: Some(Color::Cyan),
            ..TextStyle::default()
        }),
    ]);
    assert_eq!(rows(&log), ["界", ""]);
    assert_eq!(log.len(), 1);
    assert_eq!(
        log.display(2).layout(30, 2)[0].style.foreground,
        Some(Color::Cyan)
    );
    log.append_plain("next");
    assert_eq!(rows(&log), ["", "next"]);
    assert_eq!(log.len(), 2);
    log.append_plain("last");
    assert_eq!(rows(&log), ["next", "last"]);
}

#[test]
fn malformed_markup_leaves_log_history_intact() {
    let mut session = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    let log = LogView::new(1, true).with_text_format(true, None);
    session
        .submit(Node::widget(6, Widget::log(log, 2)))
        .unwrap();
    session.write_log(6, "[bold]kept[/]", false, None).unwrap();
    assert!(matches!(
        session.write_log(6, "bad [bold]", false, None),
        Err(Error::InvalidMarkup(error)) if error.offset == 10
    ));
    let frame = session.draw().unwrap();
    let first = frame.cell(0, 0).unwrap();
    assert_eq!(first.symbol, "k");
    assert!(first.style.bold);
}

#[test]
fn an_invalid_highlight_rule_leaves_the_existing_rules_and_history_mounted() {
    use termite::document::{DocumentError, execute};

    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"log","key":6,"rows":2,"highlight_rules":[{"pattern":"OK","style":{"foreground":2}}]}}"#,
    )
    .unwrap();
    session.write_log(6, "OK", false, None).unwrap();
    assert!(matches!(
        execute(
            &mut session,
            r#"{"op":"submit","root":{"kind":"log","key":6,"limit":0,"highlight_rules":[{"pattern":"(","style":{}}]}}"#,
        ),
        Err(DocumentError::InvalidLogHighlight(_))
    ));
    session.write_log(6, "OK again", false, None).unwrap();
    let frame = session.draw().unwrap();
    for row in [0, 1] {
        let cell = frame.cell(0, row).unwrap();
        assert_eq!(cell.symbol, "O");
        assert_eq!(cell.style.foreground, Color::Cyan);
    }
}

#[test]
fn log_snapshots_preserve_frames_and_invalid_nodes_leave_history_intact() {
    let mut source = Session::headless(Size::new(8, 2), Theme::default()).unwrap();
    source.submit(Node::label(1, "界 source")).unwrap();
    let snapshot = source.draw().unwrap();

    let mut session = Session::headless(Size::new(8, 2), Theme::default()).unwrap();
    session
        .submit(Node::widget(6, Widget::log(LogView::new(1, true), 2)))
        .unwrap();
    session.append_log_frame(6, &snapshot).unwrap();
    assert_eq!(session.draw().unwrap().cells(), snapshot.cells());

    let invalid = Node::column(1, vec![Node::label(1, "duplicate")]);
    assert!(matches!(
        session.append_log_node(6, invalid, None, NonZeroU16::new(2).unwrap()),
        Err(Error::InvalidView(termite::ViewError::DuplicateKey(1)))
    ));
    assert_eq!(session.draw().unwrap().cells(), snapshot.cells());
}
