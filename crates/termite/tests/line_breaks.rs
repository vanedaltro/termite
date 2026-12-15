//! Opt-in UAX #14 line breaking (`text-wrap: unicode`, text package A.11):
//! the corpus lines with CJK text, U+200B ZERO WIDTH SPACE and U+2060 WORD
//! JOINER, scripts that need a dictionary, and the stylesheet value.

use serde_json::{Value, json};
use termite::{
    Node, RichText, Session, Size, TextAlign, TextFlow, TextOverflow, Theme, document,
    text::{self, LineBreaks},
};

fn corpus_line(id: &str) -> String {
    let manifest: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/text-corpus/manifest.json"
    ))
    .unwrap();
    manifest["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .unwrap_or_else(|| panic!("no corpus entry {id}"))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn flow(line_breaks: LineBreaks) -> TextFlow {
    TextFlow::new()
        .with_align(TextAlign::Start)
        .with_overflow(TextOverflow::Wrap)
        .with_word_wrap(true)
        .with_line_breaks(line_breaks)
}

/// The rows a text wraps into at `width`, as drawn symbols.
fn rows(text: &str, width: u16, line_breaks: LineBreaks) -> Vec<String> {
    let text = RichText::plain(text);
    let mut rows = vec![String::new(); 40];
    for glyph in text.layout_with_flow(width, 40, flow(line_breaks)) {
        rows[usize::from(glyph.row)].push_str(&glyph.text);
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

#[test]
fn chinese_breaks_between_ideographs_but_never_before_closing_punctuation() {
    let line = corpus_line("chinese-fullwidth-punct");
    assert_eq!(line, "中文测试，你好！");
    // Word wrap without spaces splits wherever the width ends, so a
    // fullwidth comma can start a line.
    assert_eq!(rows(&line, 8, LineBreaks::Spaces), ["中文测试", "，你好！"]);
    // UAX #14 keeps the comma and the exclamation mark with the ideograph
    // before them (LB13 and the CL/EX classes).
    assert_eq!(
        rows(&line, 8, LineBreaks::Unicode),
        ["中文测", "试，你", "好！"]
    );
}

#[test]
fn chinese_with_latin_breaks_between_ideographs_and_at_spaces() {
    let line = corpus_line("chinese-mixed-ascii");
    assert_eq!(line, "混合 ASCII 与中文 2026");
    // "与中文" is one word for space-only wrapping, so it moves down whole.
    assert_eq!(
        rows(&line, 13, LineBreaks::Spaces),
        ["混合 ASCII", "与中文 2026"]
    );
    // UAX #14 fills the row with the ideographs that fit; the Latin word
    // and the number stay whole.
    assert_eq!(
        rows(&line, 13, LineBreaks::Unicode),
        ["混合 ASCII 与", "中文 2026"]
    );
    assert_eq!(
        rows(&line, 4, LineBreaks::Unicode),
        ["混合", "ASCI", "I 与", "中文", "2026"]
    );
}

#[test]
fn japanese_keeps_the_prolonged_sound_mark_with_its_kana() {
    let line = corpus_line("japanese-kana-kanji");
    assert_eq!(line, "ひらがなとカタカナと漢字ー");
    // Twelve wide clusters fill 24 columns and leave the mark alone.
    assert_eq!(
        rows(&line, 24, LineBreaks::Spaces),
        ["ひらがなとカタカナと漢字", "ー"]
    );
    // U+30FC is a non-starter: it never begins a line.
    assert_eq!(
        rows(&line, 24, LineBreaks::Unicode),
        ["ひらがなとカタカナと漢", "字ー"]
    );
}

#[test]
fn zero_width_space_is_a_break_and_word_joiner_is_not() {
    let line = corpus_line("soft-hyphen-and-wj");
    assert_eq!(line, "co\u{ad}op\u{2060}era\u{200b}te");
    // The three default-ignorable characters are not drawn.
    assert_eq!(rows(&line, 20, LineBreaks::Unicode), ["cooperate"]);
    // Without UAX #14 the word is split by width alone.
    assert_eq!(rows(&line, 7, LineBreaks::Spaces), ["coopera", "te"]);
    // After U+200B (and after U+00AD); never at U+2060 between "op" and
    // "era".
    assert_eq!(rows(&line, 7, LineBreaks::Unicode), ["coopera", "te"]);
    assert_eq!(rows(&line, 6, LineBreaks::Unicode), ["co", "opera", "te"]);
    assert_eq!(rows(&line, 5, LineBreaks::Unicode), ["co", "opera", "te"]);
    assert_eq!(rows(&line, 6, LineBreaks::Spaces), ["cooper", "ate"]);
    // A segment wider than the row is still split between clusters.
    assert_eq!(rows(&line, 4, LineBreaks::Unicode), ["co", "oper", "ate"]);

    let opportunities: Vec<_> = text::line_break_opportunities(&line).collect();
    // After the soft hyphen (byte 4) and after the zero width space (byte
    // 15); none at the word joiner.
    assert_eq!(opportunities, [4, 15]);
}

#[test]
fn scripts_without_spaces_need_a_dictionary() {
    // UAX #14 resolves Thai (class SA) to alphabetic without a dictionary,
    // so a Thai word wraps exactly as with space-only wrapping.
    for id in ["thai-greeting", "thai-sara-am"] {
        let line = corpus_line(id);
        for width in 1..=12 {
            assert_eq!(
                rows(&line, width, LineBreaks::Unicode),
                rows(&line, width, LineBreaks::Spaces),
                "{id} width {width}"
            );
        }
        assert!(
            text::line_break_opportunities(&line).next().is_none(),
            "{id}"
        );
    }
    // A word boundary marked with U+200B is a break.
    let marked = "สวัสดี\u{200b}ครับ";
    assert_eq!(rows(marked, 5, LineBreaks::Spaces), ["สวัสดีค", "รับ"]);
    assert_eq!(rows(marked, 5, LineBreaks::Unicode), ["สวัสดี", "ครับ"]);
}

#[test]
fn latin_prose_wraps_as_before() {
    for id in [
        "latin-decomposed",
        "latin-precomposed",
        "vietnamese-nfc",
        "vietnamese-nfd",
        "emoji-in-text",
    ] {
        let line = corpus_line(id);
        for width in 1..=24 {
            assert_eq!(
                rows(&line, width, LineBreaks::Unicode),
                rows(&line, width, LineBreaks::Spaces),
                "{id} width {width}"
            );
        }
    }
    // UAX #14 allows a break between Hangul syllables too (CSS
    // `word-break: normal`), not only at spaces.
    let korean = corpus_line("korean-syllables");
    assert_eq!(
        rows(&korean, 5, LineBreaks::Spaces),
        ["한국", "어", "키보", "드"]
    );
    assert_eq!(
        rows(&korean, 5, LineBreaks::Unicode),
        ["한국", "어 키", "보드"]
    );
    // A space before closing punctuation is not a break under UAX #14.
    assert_eq!(rows("Bonjour !", 8, LineBreaks::Spaces), ["Bonjour", "!"]);
    assert_eq!(rows("Bonjour !", 8, LineBreaks::Unicode), ["Bonjour", "!"]);
    assert_eq!(rows("ab cd !", 6, LineBreaks::Unicode), ["ab", "cd !"]);
    assert_eq!(rows("ab cd !", 6, LineBreaks::Spaces), ["ab cd", "!"]);
}

fn row(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    let mut text = String::new();
    let mut column = 0;
    while let Some(cell) = frame.cell(column, row) {
        text.push_str(cell.symbol());
        column += cell.width().max(1);
    }
    text.trim_end().to_owned()
}

#[test]
fn the_stylesheet_value_turns_it_on_per_node() {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session
        .submit(Node::label(1, "中文测试，你好！").with_id("t"))
        .unwrap();
    session.set_stylesheet("#t { text-wrap: wrap; }").unwrap();
    let before: Vec<_> = (0..3).map(|line| row(&mut session, line)).collect();
    assert_eq!(before, ["中文测试", "，你好！", ""]);
    session
        .set_stylesheet("#t { text-wrap: unicode; }")
        .unwrap();
    let after: Vec<_> = (0..3).map(|line| row(&mut session, line)).collect();
    assert_eq!(after, ["中文测", "试，你", "好！"]);
    // The cascade decides as for any value: the later rule wins.
    session
        .set_stylesheet("#t { text-wrap: unicode; } #t { text-wrap: wrap; }")
        .unwrap();
    assert_eq!(row(&mut session, 1), "，你好！");
    session
        .set_stylesheet("label { text-wrap: wrap; } #t { text-wrap: unicode; }")
        .unwrap();
    assert_eq!(row(&mut session, 1), "试，你");
    // An unknown value is rejected.
    assert!(session.set_stylesheet("#t { text-wrap: uax14; }").is_err());
}

#[test]
fn rich_text_markdown_and_buttons_take_the_value() {
    let mut session = Session::headless(Size::new(8, 9), Theme::default()).unwrap();
    let scene = json!({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
        {"kind": "rich_text", "key": 2, "id": "rich", "spans": [{"text": "中文测试，你好！"}]},
        {"kind": "markdown", "key": 3, "id": "md", "source": "中文测试，你好！"},
        {"kind": "button", "key": 4, "id": "button", "text": "中文测试，你好！", "action": 1},
    ]}});
    document::execute(&mut session, &scene.to_string()).unwrap();
    let rows = |session: &mut Session| (0..9).map(|line| row(session, line)).collect::<Vec<_>>();
    session
        .set_stylesheet("#rich, #md, #button { text-wrap: wrap; height: auto; }")
        .unwrap();
    let spaces = rows(&mut session);
    assert_eq!(
        spaces
            .iter()
            .filter(|line| line.contains("，你好！"))
            .count(),
        3,
        "{spaces:#?}"
    );
    session
        .set_stylesheet("#rich, #md, #button { text-wrap: unicode; height: auto; }")
        .unwrap();
    let unicode = rows(&mut session);
    assert_eq!(
        unicode
            .iter()
            .filter(|line| line.contains("试，你"))
            .count(),
        3,
        "{unicode:#?}"
    );
    assert!(
        !unicode.iter().any(|line| line.contains("，你好！")),
        "{unicode:#?}"
    );
}

#[test]
fn the_feature_name_is_advertised() {
    assert!(document::feature_capabilities().contains(&"unicode_line_breaks"));
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    let reply = document::execute(&mut session, r#"{"op":"feature_capabilities"}"#).unwrap();
    assert!(
        reply["features"]
            .as_array()
            .unwrap()
            .contains(&json!("unicode_line_breaks"))
    );
}
