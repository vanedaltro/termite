use serde_json::json;
use termite::{Color, LogView, display_value};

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
