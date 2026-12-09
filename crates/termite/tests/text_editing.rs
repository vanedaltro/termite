//! Cluster-aware editing (text package B and E.5): word movement and
//! deletion, the width profile in editor measurement, the corpus editing
//! checks, cluster counts in rules, type-ahead and fuzzy matching, and the
//! pilot's cluster typing.

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    EditEvent, EditMode, Editor, InputTemplate, InteractionInput, KeyPhase, KeySymbol, Modifiers,
    Node, PointerButton, PointerKind, ReactiveEdit, ReactiveRule, Session, Size, TextWidth, Theme,
    Widget, document, fuzzy_match,
    testing::Pilot,
    text::{self, AmbiguousWidth, WidthBase, WidthProfile},
};

const WIDE: WidthProfile = WidthProfile::new(WidthBase::Unicode, AmbiguousWidth::Wide);

fn key(key: KeySymbol, modifiers: Modifiers) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers,
    }
}

fn plain() -> Modifiers {
    Modifiers::default()
}

fn ctrl() -> Modifiers {
    Modifiers {
        control: true,
        ..Modifiers::default()
    }
}

fn alt() -> Modifiers {
    Modifiers {
        alt: true,
        ..Modifiers::default()
    }
}

fn shift(modifiers: Modifiers) -> Modifiers {
    Modifiers {
        shift: true,
        ..modifiers
    }
}

/// An editor with word movement on.
fn words(mode: EditMode, value: &str) -> Editor {
    let mut editor = Editor::new(mode, value);
    editor.word_movement = true;
    editor
}

/// An editor with word movement on and the caret at the start of the value.
fn at_start(mode: EditMode, value: &str) -> Editor {
    let mut editor = words(mode, value);
    editor.handle_input(&key(KeySymbol::Character('a'), ctrl()));
    editor.handle_input(&key(KeySymbol::Left, plain()));
    assert_eq!(editor.cursor(), 0);
    editor
}

/// Every caret position pressing `input` visits until the caret stops.
fn visits(editor: &mut Editor, input: &InteractionInput) -> Vec<usize> {
    let mut seen = Vec::new();
    loop {
        let before = editor.cursor();
        editor.handle_input(input);
        if editor.cursor() == before {
            return seen;
        }
        seen.push(editor.cursor());
    }
}

// ─── Corpus ─────────────────────────────────────────────────────────────────

struct Entry {
    id: String,
    text: String,
    /// (byte offset, cluster, default width, ambiguous-wide width)
    clusters: Vec<(usize, String, usize, usize)>,
}

fn corpus() -> Vec<Entry> {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/text-corpus"
    );
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{root}/manifest.json")).unwrap())
            .unwrap();
    manifest["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| Entry {
            id: entry["id"].as_str().unwrap().to_owned(),
            text: entry["text"].as_str().unwrap().to_owned(),
            clusters: entry["graphemes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|grapheme| {
                    let width = grapheme["width"].as_u64().unwrap() as usize;
                    (
                        grapheme["bytes"][0].as_u64().unwrap() as usize,
                        grapheme["text"].as_str().unwrap().to_owned(),
                        width,
                        grapheme["width_ambiguous_wide"]
                            .as_u64()
                            .map_or(width, |wide| wide as usize),
                    )
                })
                .collect(),
        })
        .collect()
}

/// Entries a document editor keeps verbatim (it normalizes CR to LF).
fn verbatim(entry: &Entry) -> bool {
    !entry.text.contains('\r')
}

/// Entries a field shows on one row with their manifest widths: no control
/// characters (tabs and controls are one U+FFFD cell in a field) and no
/// line separators.
fn single_line(entry: &Entry) -> bool {
    !entry
        .text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

#[test]
fn right_visits_exactly_the_manifest_cluster_boundaries() {
    let mut checked = 0;
    for entry in corpus().iter().filter(|entry| verbatim(entry)) {
        let mut editor = at_start(EditMode::Document, &entry.text);
        let expected: Vec<usize> = entry
            .clusters
            .iter()
            .map(|(offset, cluster, ..)| offset + cluster.len())
            .collect();
        assert_eq!(
            visits(&mut editor, &key(KeySymbol::Right, plain())),
            expected,
            "{}",
            entry.id
        );
        // Left walks the same boundaries back.
        let mut back: Vec<usize> = entry
            .clusters
            .iter()
            .map(|(offset, ..)| *offset)
            .rev()
            .collect();
        back.dedup();
        assert_eq!(
            visits(&mut editor, &key(KeySymbol::Left, plain())),
            back,
            "{}",
            entry.id
        );
        checked += 1;
    }
    assert!(checked >= 40, "{checked}");
}

#[test]
fn backspace_removes_one_cluster_per_press() {
    for entry in corpus().iter().filter(|entry| verbatim(entry)) {
        let mut editor = Editor::new(EditMode::Document, entry.text.clone());
        assert_eq!(editor.cursor(), entry.text.len(), "{}", entry.id);
        for (offset, ..) in entry.clusters.iter().rev() {
            assert_eq!(
                editor.handle_input(&key(KeySymbol::Backspace, plain())),
                EditEvent::Changed,
                "{}",
                entry.id
            );
            assert_eq!(editor.value(), &entry.text[..*offset], "{}", entry.id);
        }
        // Delete from the start removes one cluster per press too.
        let mut editor = at_start(EditMode::Document, &entry.text);
        for (offset, cluster, ..) in &entry.clusters {
            editor.handle_input(&key(KeySymbol::Delete, plain()));
            assert_eq!(
                editor.value(),
                &entry.text[offset + cluster.len()..],
                "{}",
                entry.id
            );
        }
    }
}

fn execute(session: &mut Session, request: Value) -> Value {
    document::execute(session, &request.to_string()).unwrap()
}

fn click(session: &mut Session, column: u16, row: u16) {
    for pointer in [
        PointerKind::Down(PointerButton::Left),
        PointerKind::Up(PointerButton::Left),
    ] {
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
        session.poll_interaction(Duration::ZERO).unwrap();
    }
}

/// Click every column of each corpus line in a field and check the caret
/// lands on the boundary before the cluster under the click, with
/// `cursor_grapheme` and `cursor_column` describing the same place.
fn column_hits(wide: bool) {
    let columns = 64;
    let mut session = Session::headless(Size::new(columns, 2), Theme::default()).unwrap();
    if wide {
        session
            .set_text_width(TextWidth {
                ambiguous: AmbiguousWidth::Wide,
                ..TextWidth::default()
            })
            .unwrap();
    }
    let mut checked = 0;
    for (key, entry) in corpus()
        .iter()
        .filter(|entry| single_line(entry))
        .enumerate()
    {
        // A fresh key per line: a resubmitted field keeps its value.
        let key = key + 1;
        execute(
            &mut session,
            json!({"op": "submit", "root": {"kind": "editor", "key": key, "mode": "field",
                "value": entry.text, "rows": 1}}),
        );
        session.draw().unwrap();
        // (offset, index, start column, cells)
        let mut cells = Vec::new();
        let mut column = 0;
        for (index, (offset, _, narrow, ambiguous)) in entry.clusters.iter().enumerate() {
            let width = if wide { *ambiguous } else { *narrow };
            cells.push((*offset, index, column, width));
            column += width;
        }
        let total = column;
        assert!(total < usize::from(columns), "{}", entry.id);
        for hit in 0..=total + 1 {
            click(&mut session, hit as u16, 0);
            let state = execute(&mut session, json!({"op": "widget_state", "key": key}));
            assert_eq!(state["value"], json!(entry.text));
            let (offset, index, start) = cells
                .iter()
                .find(|(_, _, start, width)| start + width > hit)
                .map_or(
                    (entry.text.len(), entry.clusters.len(), total),
                    |&(offset, index, start, _)| (offset, index, start),
                );
            assert_eq!(state["cursor"], json!(offset), "{} column {hit}", entry.id);
            assert_eq!(
                state["cursor_grapheme"],
                json!(index),
                "{} column {hit}",
                entry.id
            );
            assert_eq!(
                state["cursor_column"],
                json!(start),
                "{} column {hit}",
                entry.id
            );
        }
        checked += 1;
    }
    assert!(checked >= 35, "{checked}");
}

#[test]
fn each_column_hit_lands_on_a_cluster_boundary() {
    column_hits(false);
}

#[test]
fn column_hits_follow_the_ambiguous_wide_profile() {
    column_hits(true);
}

#[test]
fn up_and_down_keep_the_preferred_column_across_wide_and_combining_lines() {
    let value = "中文测试\ne\u{301}e\u{301}e\u{301}e\u{301}e\u{301}\nabcdefgh\n±±±±";
    let lines: Vec<usize> = std::iter::once(0)
        .chain(value.match_indices('\n').map(|(index, _)| index + 1))
        .collect();
    let mut editor = at_start(EditMode::Document, value);
    editor.handle_input(&key(KeySymbol::Right, plain()));
    editor.handle_input(&key(KeySymbol::Right, plain()));
    assert_eq!(editor.cursor(), 6);
    assert_eq!(editor.cursor_column(), 4);
    let down = key(KeySymbol::Down, plain());
    let up = key(KeySymbol::Up, plain());
    editor.handle_input(&down);
    // Four one-cell clusters of three bytes each.
    assert_eq!(editor.cursor(), lines[1] + 12);
    assert_eq!(editor.cursor_grapheme(), 9);
    editor.handle_input(&down);
    assert_eq!(editor.cursor(), lines[2] + 4);
    editor.handle_input(&down);
    // `±` is one cell by default: four of them reach column 4.
    assert_eq!(editor.cursor(), value.len());
    editor.handle_input(&up);
    editor.handle_input(&up);
    editor.handle_input(&up);
    assert_eq!(editor.cursor(), 6);

    // With ambiguous characters wide, `±` is two cells: column 4 is after two.
    text::with_profile(WIDE, || {
        let mut editor = at_start(EditMode::Document, value);
        editor.handle_input(&key(KeySymbol::Right, plain()));
        editor.handle_input(&key(KeySymbol::Right, plain()));
        for _ in 0..3 {
            editor.handle_input(&down);
        }
        assert_eq!(editor.cursor(), lines[3] + 2 * '±'.len_utf8());
        assert_eq!(editor.cursor_column(), 4);
        for _ in 0..3 {
            editor.handle_input(&up);
        }
        assert_eq!(editor.cursor(), 6);
    });
}

#[test]
fn caret_and_scroll_follow_the_active_width_profile() {
    // A field narrower than its ambiguous-wide value scrolls to the caret.
    let value = "±±±±±±";
    let mut session = Session::headless(Size::new(8, 1), Theme::default()).unwrap();
    session
        .set_text_width(TextWidth {
            ambiguous: AmbiguousWidth::Wide,
            ..TextWidth::default()
        })
        .unwrap();
    session
        .submit(Node::widget(
            1,
            Widget::editor(Editor::new(EditMode::Field, value), 1),
        ))
        .unwrap();
    session.focus(1).unwrap();
    assert!(
        session
            .inject_interaction(key(KeySymbol::End, plain()))
            .unwrap()
    );
    session.poll_interaction(Duration::ZERO).unwrap();
    let state = execute(&mut session, json!({"op": "widget_state", "key": 1}));
    assert_eq!(state["cursor_column"], json!(12));
    // Twelve cells and the caret cell in eight columns: scrolled by five.
    assert_eq!(state["scroll"], json!([5, 0]));
    let frame = session.draw().unwrap();
    let row: String = (0..8)
        .map(|column| frame.cell(column, 0).unwrap().symbol.clone())
        .collect();
    // The cut first half of a wide glyph shows as a blank cell.
    assert_eq!(row, " ±±± ", "{row:?}");
}

#[test]
fn soft_wrap_rows_follow_the_active_width_profile() {
    let rows = |wide: bool| {
        let mut session = Session::headless(Size::new(6, 4), Theme::default()).unwrap();
        if wide {
            session
                .set_text_width(TextWidth {
                    ambiguous: AmbiguousWidth::Wide,
                    ..TextWidth::default()
                })
                .unwrap();
        }
        let mut editor = Editor::new(EditMode::Document, "±±±±±");
        editor.soft_wrap = true;
        session
            .submit(Node::widget(1, Widget::editor(editor, 4)))
            .unwrap();
        let frame = session.draw().unwrap();
        (0..4)
            .map(|row| {
                (0..6)
                    .map(|column| frame.cell(column, row).unwrap().symbol.clone())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
    };
    // Five cells and the caret cell fit one six-column row by default.
    assert_eq!(rows(false), ["±±±±±", "", "", ""]);
    // Two-cell glyphs wrap two to a row (five text columns).
    assert_eq!(rows(true), ["±±", "±±", "±", ""]);
}

// ─── Word movement and deletion ─────────────────────────────────────────────

#[test]
fn control_and_alt_arrows_move_by_word_on_latin_lines() {
    // Decomposed accents: the words are "café" and "naïve".
    let value = "cafe\u{301} nai\u{308}ve";
    for modifiers in [ctrl(), alt()] {
        let mut editor = at_start(EditMode::Field, value);
        assert_eq!(
            visits(&mut editor, &key(KeySymbol::Right, modifiers)),
            [6, 14]
        );
        assert_eq!(
            visits(&mut editor, &key(KeySymbol::Left, modifiers)),
            [7, 0]
        );
    }
    // Punctuation and spaces are skipped; the cursor inside a word moves to
    // its ends.
    let mut editor = at_start(EditMode::Field, "say: hello, world!");
    assert_eq!(
        visits(&mut editor, &key(KeySymbol::Right, ctrl())),
        [3, 10, 17, 18]
    );
    assert_eq!(
        visits(&mut editor, &key(KeySymbol::Left, ctrl())),
        [12, 5, 0]
    );
    // The readline forms macOS terminals send for Option+arrows.
    let mut editor = at_start(EditMode::Field, value);
    editor.handle_input(&key(KeySymbol::Character('f'), alt()));
    assert_eq!(editor.cursor(), 6);
    editor.handle_input(&key(KeySymbol::Character('f'), alt()));
    editor.handle_input(&key(KeySymbol::Character('b'), alt()));
    assert_eq!(editor.cursor(), 7);
}

#[test]
fn word_keys_stay_unclaimed_unless_the_editor_opts_in() {
    let mut editor = Editor::new(EditMode::Field, "ab cd");
    for (symbol, modifiers) in [
        (KeySymbol::Left, ctrl()),
        (KeySymbol::Right, alt()),
        (KeySymbol::Backspace, alt()),
        (KeySymbol::Delete, ctrl()),
        (KeySymbol::Character('b'), alt()),
    ] {
        assert_eq!(
            editor.handle_input(&key(symbol, modifiers)),
            EditEvent::Ignored
        );
    }
    assert_eq!((editor.value(), editor.cursor()), ("ab cd", 5));

    // The scene protocol turns it on with `options.word_movement`.
    let mut session = Session::headless(Size::new(16, 2), Theme::default()).unwrap();
    execute(
        &mut session,
        json!({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
            {"kind": "editor", "key": 2, "mode": "field", "value": "ab cd",
                "options": {"word_movement": true}},
            {"kind": "editor", "key": 3, "mode": "field", "value": "ab cd"}]}}),
    );
    for target in [2, 3] {
        session.focus(target).unwrap();
        assert!(
            session
                .inject_interaction(key(KeySymbol::Left, ctrl()))
                .unwrap()
        );
        session.poll_interaction(Duration::ZERO).unwrap();
    }
    let cursor = |session: &mut Session, target: u64| {
        execute(session, json!({"op": "widget_state", "key": target}))["cursor"].clone()
    };
    assert_eq!(cursor(&mut session, 2), json!(3));
    assert_eq!(cursor(&mut session, 3), json!(5));
}

#[test]
fn the_specified_word_scenarios_hold() {
    // Word movement over mixed text: after `café`, `naïve` and `中`.
    let value = "café naïve 中文";
    let mut editor = at_start(EditMode::Field, value);
    let mut stops = Vec::new();
    for _ in 0..3 {
        editor.handle_input(&key(KeySymbol::Right, ctrl()));
        stops.push(&value[..editor.cursor()]);
    }
    assert_eq!(stops, ["café", "café naïve", "café naïve 中"]);
    // Word deletion keeps clusters: `done`, then the space and `👍🏽`.
    let mut editor = words(EditMode::Field, "ok 👍🏽 done");
    editor.handle_input(&key(KeySymbol::Backspace, ctrl()));
    assert_eq!(editor.value(), "ok 👍🏽 ");
    editor.handle_input(&key(KeySymbol::Backspace, ctrl()));
    assert_eq!(editor.value(), "ok ");
    // Punctuation, format characters and spaces are skipped.
    let mut editor = words(EditMode::Field, "a\u{200b} — «b»");
    editor.handle_input(&key(KeySymbol::Left, ctrl()));
    assert_eq!(&editor.value()[editor.cursor()..], "b»");
    editor.handle_input(&key(KeySymbol::Left, ctrl()));
    assert_eq!(editor.cursor(), 0);
}

#[test]
fn shift_extends_the_selection_by_word() {
    let mut editor = words(EditMode::Field, "hello wide world");
    editor.handle_input(&key(KeySymbol::Left, shift(ctrl())));
    assert_eq!(&editor.value()[editor.selection()], "world");
    editor.handle_input(&key(KeySymbol::Left, shift(alt())));
    assert_eq!(&editor.value()[editor.selection()], "wide world");
    assert_eq!(editor.selection_graphemes(), 6..16);
    // Without Shift the selection collapses at the moved caret.
    editor.handle_input(&key(KeySymbol::Right, ctrl()));
    assert!(editor.selection().is_empty());
    assert_eq!(editor.cursor(), 10);
}

#[test]
fn word_movement_steps_through_cjk_and_thai_by_cluster() {
    // UAX #29 does not join ideographs or Thai letters into words without a
    // dictionary, so word movement steps one cluster at a time there and
    // keeps Latin words and numbers whole.
    let value = "混合 ASCII 与中文 2026";
    let mut editor = at_start(EditMode::Field, value);
    let ends: Vec<usize> = [
        "混",
        "混合",
        "混合 ASCII",
        "混合 ASCII 与",
        "混合 ASCII 与中",
    ]
    .iter()
    .map(|prefix| prefix.len())
    .chain(["混合 ASCII 与中文".len(), value.len()])
    .collect();
    assert_eq!(visits(&mut editor, &key(KeySymbol::Right, ctrl())), ends);

    let thai = corpus()
        .into_iter()
        .find(|entry| entry.id == "thai-greeting")
        .unwrap();
    let mut editor = at_start(EditMode::Field, &thai.text);
    let boundaries: Vec<usize> = thai
        .clusters
        .iter()
        .map(|(offset, cluster, ..)| offset + cluster.len())
        .collect();
    assert_eq!(
        visits(&mut editor, &key(KeySymbol::Right, ctrl())),
        boundaries
    );
    // Every stop is a cluster boundary, never inside a cluster.
    let mut back = boundaries.clone();
    back.pop();
    back.reverse();
    back.push(0);
    assert_eq!(visits(&mut editor, &key(KeySymbol::Left, ctrl())), back);
}

#[test]
fn word_movement_crosses_line_breaks_in_documents() {
    let value = "one two\n  three\n\nfour";
    let mut editor = at_start(EditMode::Document, value);
    assert_eq!(
        visits(&mut editor, &key(KeySymbol::Right, ctrl())),
        [3, 7, 15, value.len()]
    );
    assert_eq!(
        visits(&mut editor, &key(KeySymbol::Left, ctrl())),
        [17, 10, 8, 4, 0]
    );
}

#[test]
fn control_backspace_and_delete_remove_words_as_one_undo_step() {
    let mut editor = words(EditMode::Field, "cafe\u{301} naïve test");
    assert_eq!(
        editor.handle_input(&key(KeySymbol::Backspace, ctrl())),
        EditEvent::Changed
    );
    assert_eq!(editor.value(), "cafe\u{301} naïve ");
    // Option+Backspace arrives as Alt+Backspace.
    editor.handle_input(&key(KeySymbol::Backspace, alt()));
    assert_eq!(editor.value(), "cafe\u{301} ");
    editor.handle_input(&key(KeySymbol::Character('z'), ctrl()));
    assert_eq!(editor.value(), "cafe\u{301} naïve ");

    let mut editor = at_start(EditMode::Field, "café naïve test");
    editor.handle_input(&key(KeySymbol::Delete, ctrl()));
    assert_eq!(editor.value(), " naïve test");
    editor.handle_input(&key(KeySymbol::Character('d'), alt()));
    assert_eq!(editor.value(), " test");
    editor.handle_input(&key(KeySymbol::Delete, alt()));
    assert_eq!(editor.value(), "");
    assert_eq!(
        editor.handle_input(&key(KeySymbol::Delete, ctrl())),
        EditEvent::Ignored
    );

    // A selection is deleted as it is.
    let mut editor = words(EditMode::Field, "one two three");
    editor.handle_input(&key(KeySymbol::Left, shift(plain())));
    editor.handle_input(&key(KeySymbol::Left, shift(plain())));
    editor.handle_input(&key(KeySymbol::Backspace, ctrl()));
    assert_eq!(editor.value(), "one two thr");

    let mut editor = words(EditMode::Field, "read only");
    editor.read_only = true;
    assert_eq!(
        editor.handle_input(&key(KeySymbol::Backspace, ctrl())),
        EditEvent::ReadOnly
    );
    assert_eq!(
        editor.handle_input(&key(KeySymbol::Left, ctrl())),
        EditEvent::Selection
    );
    assert_eq!(editor.cursor(), 5);
}

#[test]
fn masked_fields_move_and_delete_to_the_ends_without_revealing_words() {
    let mut editor = words(EditMode::Field, "two words");
    editor.mask = Some('*');
    editor.handle_input(&key(KeySymbol::Left, ctrl()));
    assert_eq!(editor.cursor(), 0);
    editor.handle_input(&key(KeySymbol::Right, alt()));
    assert_eq!(editor.cursor(), 9);
    editor.handle_input(&key(KeySymbol::Backspace, ctrl()));
    assert_eq!(editor.value(), "");
}

#[test]
fn templates_keep_their_group_rules() {
    let template = InputTemplate::parse("999-999").unwrap();
    let mut editor = words(EditMode::Field, "");
    editor.set_template(template).unwrap();
    editor.insert("123456");
    assert_eq!(editor.value(), "123-456");
    editor.handle_input(&key(KeySymbol::Left, ctrl()));
    assert_eq!(editor.cursor(), 4);
    // Alt+Left is not a group key and templates take no word keys.
    assert_eq!(
        editor.handle_input(&key(KeySymbol::Left, alt())),
        EditEvent::Ignored
    );
    assert_eq!(editor.cursor(), 4);
}

// ─── Cluster counts ─────────────────────────────────────────────────────────

#[test]
fn the_reactive_text_rule_counts_clusters() {
    let mut session = Session::headless(Size::new(8, 1), Theme::default()).unwrap();
    session
        .define_reactive(
            "name",
            json!("ab"),
            ReactiveRule::Text {
                min_length: Some(2),
                max_length: Some(3),
            },
        )
        .unwrap();
    let set = |session: &mut Session, value: &str| {
        session.set_reactive(&[ReactiveEdit {
            name: "name".into(),
            value: json!(value),
        }])
    };
    // Three clusters of eight code points: within the limit.
    assert!(set(&mut session, "e\u{301}👍🏽🇯🇵").is_ok());
    // One cluster of two code points: too short.
    assert!(set(&mut session, "e\u{301}").is_err());
    assert!(set(&mut session, "abcd").is_err());
    // The specified scenario: a family emoji is one cluster.
    session
        .define_reactive(
            "emoji",
            json!(""),
            ReactiveRule::Text {
                min_length: None,
                max_length: Some(1),
            },
        )
        .unwrap();
    assert!(
        session
            .set_reactive(&[ReactiveEdit {
                name: "emoji".into(),
                value: json!("👨\u{200d}👩\u{200d}👧\u{200d}👦"),
            }])
            .is_ok()
    );
}

#[test]
fn type_ahead_ranks_matches_by_clusters_before_them() {
    let mut session = Session::headless(Size::new(16, 8), Theme::default()).unwrap();
    execute(
        &mut session,
        json!({"op": "submit", "root": {"kind": "choice", "key": 1, "control": "select",
            "search": true, "rows": 4, "items": [
                {"key": 1, "label": "abcx"},
                {"key": 2, "label": "e\u{301}e\u{301}x"}]}}),
    );
    session.focus(1).unwrap();
    for input in [
        key(KeySymbol::Enter, plain()),
        key(KeySymbol::Character('x'), plain()),
    ] {
        assert!(session.inject_interaction(input).unwrap());
        session.poll_interaction(Duration::ZERO).unwrap();
    }
    // Two clusters (four code points) precede the match in the second label
    // and three in the first.
    let state = execute(&mut session, json!({"op": "widget_state", "key": 1}));
    assert_eq!(state["cursor"], json!(2), "{state}");
}

#[test]
fn fuzzy_matching_compares_whole_clusters() {
    // A base letter does not match the same letter with a combining accent,
    // and a combining mark never matches on its own.
    assert!(fuzzy_match("e", "e\u{301}").is_none());
    assert!(fuzzy_match("\u{301}", "cafe\u{301}").is_none());
    // The offsets cover every character of a matched cluster.
    let (_, offsets) = fuzzy_match("fe\u{301}", "cafe\u{301}").unwrap();
    assert_eq!(offsets, [2, 3, 4]);
    let (_, offsets) = fuzzy_match("o👍🏽", "go 👍🏽 now").unwrap();
    assert_eq!(offsets, [1, 3, 4]);
    // Text without multi-character clusters matches as before.
    let (_, offsets) = fuzzy_match("gf", "go forward").unwrap();
    assert_eq!(offsets, [0, 3]);
}

#[test]
fn stylesheet_diagnostics_count_cluster_columns() {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "termite-cluster-columns-{}-{}.css",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(path.clone());
    let plain_source = "/* ee */ label { color: bad; }";
    let accented = "/* e\u{301}e\u{301} */ label { color: bad; }";
    let mut columns = Vec::new();
    for source in [plain_source, accented] {
        std::fs::write(&path, source).unwrap();
        let mut session = Session::headless(Size::new(6, 2), Theme::default()).unwrap();
        session.submit(Node::label(5, "abc")).unwrap();
        session.watch_stylesheet(&path).unwrap();
        let diagnostic = session.poll_diagnostic().unwrap().unwrap();
        assert_eq!(diagnostic.line, Some(1));
        columns.push(diagnostic.column.unwrap());
    }
    // Each accented `e` is one cluster, so both columns agree.
    assert_eq!(columns[0], columns[1]);
    assert!(columns[0] > 9, "{columns:?}");
}

// ─── Pilot ──────────────────────────────────────────────────────────────────

#[test]
fn the_pilot_types_multi_scalar_clusters_as_one_text_input() {
    let mut pilot = Pilot::new(24, 2).unwrap();
    pilot
        .submit(Node::widget(
            1,
            Widget::editor(Editor::new(EditMode::Field, ""), 1),
        ))
        .unwrap();
    pilot.focus(1).unwrap();
    let typed = "a👍🏽e\u{301}🇯🇵b";
    let routed = pilot.type_text(typed).unwrap();
    let inputs: Vec<_> = routed.iter().map(|routed| routed.input.clone()).collect();
    assert_eq!(
        inputs,
        [
            key(KeySymbol::Character('a'), plain()),
            InteractionInput::Text {
                text: "👍🏽".into()
            },
            InteractionInput::Text {
                text: "e\u{301}".into()
            },
            InteractionInput::Text {
                text: "🇯🇵".into()
            },
            key(KeySymbol::Character('b'), plain()),
        ]
    );
    let state = execute(pilot.session_mut(), json!({"op": "widget_state", "key": 1}));
    assert_eq!(state["value"], json!(typed));
    assert_eq!(state["cursor_grapheme"], json!(5));
}
