//! Stylesheet parts for the built-in Rust and JSON lexical highlighting.

use serde_json::json;
use termite::{Color, RenderedFrame, Session, Size, Theme, document};

const JSON: &str = r#"{"a": "b", "n": 1, "t": true}"#;
const RUST: &str = "let s = \"q\"; // c\nlet n = 42;";

fn execute(session: &mut Session, request: serde_json::Value) -> serde_json::Value {
    document::execute(session, &request.to_string()).unwrap()
}

fn submit(session: &mut Session, key: u64, syntax: &str, value: &str) {
    execute(
        session,
        json!({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
            {"kind": "editor", "id": "ed", "key": key, "mode": "document", "rows": 2,
             "value": value, "options": {"syntax": syntax}},
            {"kind": "button", "id": "other", "key": 9, "text": "Other", "action": 1}
        ]}}),
    );
}

fn mount(syntax: &str, value: &str) -> Session {
    let mut session = Session::headless(Size::new(30, 4), Theme::default()).unwrap();
    submit(&mut session, 2, syntax, value);
    session
}

fn foreground(frame: &RenderedFrame, x: u16, y: u16) -> Color {
    frame.cell(x, y).unwrap().style().foreground
}

fn row(frame: &RenderedFrame, y: u16) -> String {
    (0..frame.size().columns)
        .map(|x| frame.cell(x, y).unwrap().symbol().to_string())
        .collect()
}

fn pointer(session: &mut Session, column: u16, row: u16) {
    execute(
        session,
        json!({"op": "inject_interaction",
               "input": {"kind": "pointer", "column": column, "row": row, "pointer": "move"}}),
    );
    execute(session, json!({"op": "poll_interaction", "timeout_ms": 0}));
}

// JSON columns: `{` 0, key "a" 1..=3, `:` 4, string "b" 6..=8, `,` 9,
// number 16, keyword `true` 24..=27, `}` 28.
#[test]
fn json_defaults_are_unchanged_and_keys_share_the_string_color() {
    let mut session = mount("json", JSON);
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0).trim_end(), JSON);
    assert_eq!(foreground(&frame, 1, 0), Color::Indexed(2));
    assert_eq!(foreground(&frame, 6, 0), Color::Indexed(2));
    assert_eq!(foreground(&frame, 16, 0), Color::Indexed(3));
    assert_eq!(foreground(&frame, 24, 0), Color::Indexed(5));
    // Punctuation stays unstyled by default.
    let plain = foreground(&frame, 5, 0);
    assert_eq!(foreground(&frame, 0, 0), plain);
    assert_eq!(foreground(&frame, 4, 0), plain);
    // Declarations elsewhere leave the editor exactly as before.
    for css in [
        "#other { syntax-key-color: #ff0000; syntax-string-color: #00ff00; }",
        "#ed { tree-guide-color: #ff0000; markdown-code-color: #00ff00; }",
        "#ed { syntax-keyword-color: initial; }",
    ] {
        session.set_stylesheet(css).unwrap();
        assert_eq!(session.draw().unwrap(), frame, "{css}");
    }
}

#[test]
fn each_json_token_kind_takes_its_part_and_keys_differ_from_values() {
    let mut session = mount("json", JSON);
    let plain = session.draw().unwrap();
    session
        .set_stylesheet(
            "#ed { syntax-key-color: #ff0000; syntax-string-color: #00ff00; \
             syntax-number-color: #0000ff; syntax-keyword-color: #ffff00; \
             syntax-punctuation-color: #ff00ff; syntax-key-style: bold; }",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), row(&plain, 0));
    for x in 1..=3 {
        assert_eq!(foreground(&frame, x, 0), Color::Rgb(255, 0, 0));
        assert!(frame.cell(x, 0).unwrap().style().bold);
    }
    for x in 6..=8 {
        assert_eq!(foreground(&frame, x, 0), Color::Rgb(0, 255, 0));
        assert!(!frame.cell(x, 0).unwrap().style().bold);
    }
    assert_eq!(foreground(&frame, 16, 0), Color::Rgb(0, 0, 255));
    assert_eq!(foreground(&frame, 24, 0), Color::Rgb(255, 255, 0));
    for x in [0, 4, 9, 28] {
        assert_eq!(foreground(&frame, x, 0), Color::Rgb(255, 0, 255), "{x}");
    }
    // Whitespace belongs to no token.
    assert_eq!(foreground(&frame, 5, 0), foreground(&plain, 5, 0));
}

#[test]
fn a_part_overrides_only_the_fields_it_names() {
    let mut session = mount("json", JSON);
    session
        .set_stylesheet("#ed { syntax-string-background: #000080; syntax-key-style: italic; }")
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(foreground(&frame, 6, 0), Color::Indexed(2));
    assert_eq!(
        frame.cell(6, 0).unwrap().style().background,
        Color::Rgb(0, 0, 128)
    );
    assert_eq!(foreground(&frame, 1, 0), Color::Indexed(2));
    assert!(frame.text_attributes(1, 0).unwrap().italic);
    assert!(!frame.text_attributes(6, 0).unwrap().italic);
}

// Rust columns: `let` 0..=2, string "q" 8..=10, `;` 11, comment 13..=16;
// second line: number 42 at 8..=9, `;` 10.
#[test]
fn each_rust_token_kind_takes_its_part() {
    let mut session = mount("rust", RUST);
    let plain = session.draw().unwrap();
    assert_eq!(foreground(&plain, 0, 0), Color::Indexed(5));
    assert_eq!(foreground(&plain, 8, 0), Color::Indexed(2));
    assert_eq!(foreground(&plain, 13, 0), Color::Indexed(8));
    assert_eq!(foreground(&plain, 8, 1), Color::Indexed(3));
    session
        .set_stylesheet(
            "#ed { syntax-keyword-color: #ff0000; syntax-string-color: #00ff00; \
             syntax-comment-color: #0000ff; syntax-number-color: #ffff00; \
             syntax-punctuation-color: #ff00ff; syntax-key-color: #00ffff; \
             syntax-comment-style: italic; }",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), row(&plain, 0));
    assert_eq!(foreground(&frame, 0, 0), Color::Rgb(255, 0, 0));
    // A Rust string before `:` is never a key.
    assert_eq!(foreground(&frame, 8, 0), Color::Rgb(0, 255, 0));
    assert_eq!(foreground(&frame, 11, 0), Color::Rgb(255, 0, 255));
    for x in 13..=16 {
        assert_eq!(foreground(&frame, x, 0), Color::Rgb(0, 0, 255));
        assert!(frame.text_attributes(x, 0).unwrap().italic);
    }
    assert_eq!(foreground(&frame, 8, 1), Color::Rgb(255, 255, 0));
    assert_eq!(foreground(&frame, 9, 1), Color::Rgb(255, 255, 0));
    assert_eq!(foreground(&frame, 10, 1), Color::Rgb(255, 0, 255));
    // `s` is a plain identifier and `=` is not punctuation.
    assert_eq!(foreground(&frame, 4, 0), foreground(&plain, 4, 0));
    assert_eq!(foreground(&frame, 6, 0), foreground(&plain, 6, 0));
}

#[test]
fn stylesheet_reload_repaints_and_clearing_restores_the_defaults() {
    let mut session = mount("json", JSON);
    let plain = session.draw().unwrap();
    session
        .set_stylesheet("#ed { syntax-key-color: #ff0000; syntax-number-color: #0000ff; }")
        .unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 1, 0),
        Color::Rgb(255, 0, 0)
    );
    session
        .set_stylesheet("#ed { syntax-key-color: #00ff00; }")
        .unwrap();
    let reloaded = session.draw().unwrap();
    assert_eq!(foreground(&reloaded, 1, 0), Color::Rgb(0, 255, 0));
    assert_eq!(foreground(&reloaded, 16, 0), Color::Indexed(3));
    session.set_stylesheet("").unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}

#[test]
fn switching_syntax_keeps_the_declared_parts() {
    let mut session = mount("json", JSON);
    session
        .set_stylesheet("#ed { syntax-keyword-color: #ff0000; }")
        .unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 24, 0),
        Color::Rgb(255, 0, 0)
    );
    submit(&mut session, 3, "rust", RUST);
    assert_eq!(
        foreground(&session.draw().unwrap(), 0, 0),
        Color::Rgb(255, 0, 0)
    );
}

#[test]
fn focus_and_hover_states_follow_selector_precedence() {
    let mut session = mount("json", JSON);
    session
        .set_stylesheet(
            "#ed { syntax-key-color: #ff0000; } \
             #ed:focus { syntax-key-color: #00ff00; } \
             #ed:hover { syntax-key-color: #0000ff; }",
        )
        .unwrap();
    session.focus(9).unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 1, 0),
        Color::Rgb(255, 0, 0)
    );
    session.focus(2).unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 1, 0),
        Color::Rgb(0, 255, 0)
    );
    // The later `:hover` rule wins over `:focus` at equal specificity.
    pointer(&mut session, 12, 0);
    assert_eq!(
        foreground(&session.draw().unwrap(), 1, 0),
        Color::Rgb(0, 0, 255)
    );
    session
        .set_stylesheet(
            "#ed { syntax-key-color: #ffff00 !important; } \
             #ed:hover { syntax-key-color: #0000ff; }",
        )
        .unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 1, 0),
        Color::Rgb(255, 255, 0)
    );
}

#[test]
fn selection_and_caret_paint_over_token_parts() {
    let mut session = mount("json", JSON);
    session
        .set_stylesheet("#ed { syntax-key-color: #ff0000; selection-color: #00ff00; }")
        .unwrap();
    session.focus(2).unwrap();
    // Home then Shift+Right selects the opening brace and the key's quote.
    for (key, shift) in [("home", false), ("right", true), ("right", true)] {
        execute(
            &mut session,
            json!({"op": "inject_interaction", "input": {"kind": "key", "key": key,
                   "phase": "press", "modifiers": {"shift": shift}}}),
        );
        execute(
            &mut session,
            json!({"op": "poll_interaction", "timeout_ms": 0}),
        );
    }
    let frame = session.draw().unwrap();
    assert_eq!(foreground(&frame, 1, 0), Color::Rgb(0, 255, 0));
    assert_eq!(foreground(&frame, 3, 0), Color::Rgb(255, 0, 0));
}
