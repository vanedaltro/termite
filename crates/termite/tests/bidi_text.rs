//! Bidirectional text (text package C): visual order after wrapping, the
//! `direction` property, caret rules in fields and editors, selection, and
//! the session `bidi` setting.

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    BidiMode, CaretMovement, CellBuffer, Color, EditMode, Editor, InteractionInput, KeyPhase,
    KeySymbol, Modifiers, Node, PointerButton, PointerKind, Rect, RichText, Session, Size, Table,
    TableColumn, TableOptions, TableRow, Theme, Widget,
    bidi::{Bidi, Direction, needs_bidi},
    document,
};

const HEBREW: &str = "גרסה 2.5 שוחררה ב-2026";
const HEBREW_VISUAL: &str = "2026-ב הררחוש 2.5 הסרג";

fn session(columns: u16, rows: u16, mode: BidiMode) -> Session {
    let mut session = Session::headless(Size::new(columns, rows), Theme::default()).unwrap();
    session.set_bidi(mode).unwrap();
    session
}

/// The symbols of a row, without the continuation cells of wide glyphs.
fn row(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    let mut text = String::new();
    let mut column = 0;
    while let Some(cell) = frame.cell(column, row) {
        text.push_str(&cell.symbol);
        column += cell.width.max(1);
    }
    text
}

/// Columns painted with the caret and selection background.
fn highlighted(session: &mut Session, row: u16) -> Vec<u16> {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .filter(|&column| frame.cell(column, row).unwrap().style.background == Color::Indexed(4))
        .collect()
}

fn send(session: &mut Session, input: InteractionInput) {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    session.draw().unwrap();
}

fn press(session: &mut Session, key: KeySymbol, shift: bool) {
    send(
        session,
        InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers {
                shift,
                ..Modifiers::default()
            },
        },
    );
}

fn pointer(session: &mut Session, column: u16, row: u16, pointer: PointerKind) {
    send(
        session,
        InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers: Modifiers::default(),
        },
    );
}

fn click(session: &mut Session, column: u16, row: u16) {
    pointer(session, column, row, PointerKind::Down(PointerButton::Left));
    pointer(session, column, row, PointerKind::Up(PointerButton::Left));
}

fn mount(session: &mut Session, editor: Editor, rows: u16, css: &str) {
    session
        .submit(Node::column(
            0,
            vec![Node::widget(1, Widget::editor(editor, rows)).identified("f")],
        ))
        .unwrap();
    session.set_stylesheet(css).unwrap();
    session.focus(1).unwrap();
    session.draw().unwrap();
}

fn field(session: &mut Session, value: &str, css: &str) {
    mount(session, Editor::new(EditMode::Field, value), 1, css);
}

fn cursor(session: &Session) -> usize {
    session.widget_value(1).unwrap().cursor()
}

#[test]
fn hebrew_label_reads_right_to_left_against_the_right_edge() {
    let mut session = session(30, 1, BidiMode::On);
    session.submit(Node::label(1, HEBREW)).unwrap();
    assert_eq!(row(&mut session, 0), format!("{HEBREW_VISUAL:>30}"));
    // Off, the default, keeps logical order and the left edge.
    let mut off = Session::headless(Size::new(30, 1), Theme::default()).unwrap();
    assert_eq!(off.bidi_state().unwrap().mode, BidiMode::Off);
    assert!(!off.bidi_state().unwrap().reorders);
    off.submit(Node::label(1, HEBREW)).unwrap();
    assert_eq!(row(&mut off, 0), format!("{HEBREW:<30}"));
    // Turning it off again restores logical order.
    session.set_bidi(BidiMode::Off).unwrap();
    assert_eq!(row(&mut session, 0), format!("{HEBREW:<30}"));
}

#[test]
fn rich_text_wraps_logically_then_reorders_each_line() {
    let mut session = session(10, 2, BidiMode::On);
    session
        .submit(Node::rich_text(1, RichText::plain("אחת שתיים שלוש")).identified("t"))
        .unwrap();
    session.set_stylesheet("#t { text-wrap: wrap; }").unwrap();
    // The first line holds the first two words (logical wrapping), shown
    // right to left; each line is aligned to the right edge.
    assert_eq!(row(&mut session, 0), " םייתש תחא");
    assert_eq!(row(&mut session, 1), "      שולש");
    // A clipped right-to-left line keeps its logical start, on the right,
    // with the ellipsis on the left.
    let mut narrow = self::session(6, 1, BidiMode::On);
    narrow
        .submit(Node::label(1, "שלום עולם").identified("e"))
        .unwrap();
    narrow
        .set_stylesheet("#e { text-overflow: ellipsis; }")
        .unwrap();
    assert_eq!(row(&mut narrow, 0), "… םולש");
    narrow
        .set_stylesheet("#e { text-overflow: clip; }")
        .unwrap();
    assert_eq!(row(&mut narrow, 0), "ע םולש");
    // Brackets mirror inside right-to-left runs.
    session.submit(Node::label(1, "(שלום) [א]")).unwrap();
    assert_eq!(row(&mut session, 0), "[א] (םולש)");
}

#[test]
fn explicit_direction_aligns_and_inherits() {
    let mut session = session(12, 2, BidiMode::On);
    session
        .submit(
            Node::column(0, vec![Node::label(1, "abc!"), Node::label(2, "שלום")]).identified("box"),
        )
        .unwrap();
    // The column's direction reaches its labels: the neutral `!` takes the
    // right-to-left paragraph direction.
    session.set_stylesheet("#box { direction: rtl; }").unwrap();
    assert_eq!(row(&mut session, 0), "        !abc");
    assert_eq!(row(&mut session, 1), "        םולש");
    // `ltr` keeps a Hebrew line left aligned while still reordering it.
    session.set_stylesheet("#box { direction: ltr; }").unwrap();
    assert_eq!(row(&mut session, 0), "abc!        ");
    assert_eq!(row(&mut session, 1), "םולש        ");
    // Without reordering, an explicit `rtl` still aligns to the right edge.
    session.set_bidi(BidiMode::Off).unwrap();
    session.set_stylesheet("#box { direction: rtl; }").unwrap();
    assert_eq!(row(&mut session, 1), "        שלום");
    assert!(session.set_stylesheet("#box { direction: up; }").is_err());
}

#[test]
fn left_to_right_corpus_lines_paint_identical_frames() {
    let manifest: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/text-corpus/manifest.json"
    ))
    .unwrap();
    let mut checked = 0;
    for entry in manifest["entries"].as_array().unwrap() {
        let text = entry["text"].as_str().unwrap();
        if needs_bidi(text) {
            continue;
        }
        let frames: Vec<_> = [BidiMode::Off, BidiMode::On]
            .into_iter()
            .map(|mode| {
                let mut session = session(48, 4, mode);
                session
                    .submit(Node::column(
                        0,
                        vec![
                            Node::label(1, text),
                            Node::rich_text(2, RichText::plain(text)),
                            Node::widget(3, Widget::editor(Editor::new(EditMode::Field, text), 1)),
                        ],
                    ))
                    .unwrap();
                session.focus(3).unwrap();
                session.draw().unwrap().cells().to_vec()
            })
            .collect();
        assert_eq!(frames[0], frames[1], "{}", entry["id"]);
        checked += 1;
    }
    // The corpus has 41 lines; 7 hold right-to-left text.
    assert_eq!(checked, 34);
}

#[test]
fn corpus_bidi_expectations() {
    let expected: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/text-corpus/bidi-expected.json"
    ))
    .unwrap();
    let manifest: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/text-corpus/manifest.json"
    ))
    .unwrap();
    let entries = expected["entries"].as_array().unwrap();
    // Every corpus line with right-to-left text has an expectation.
    let rtl: Vec<_> = manifest["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| needs_bidi(entry["text"].as_str().unwrap()))
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    let ids: Vec<_> = entries
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, rtl);
    for entry in entries {
        let id = entry["id"].as_str().unwrap();
        let text = manifest["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|candidate| candidate["id"] == id)
            .unwrap()["text"]
            .as_str()
            .unwrap();
        assert_eq!(entry["text"].as_str().unwrap(), text, "{id}");
        let visual = entry["visual"].as_str().unwrap();
        let width = entry["width"].as_u64().unwrap() as u16;
        let columns = width + 4;
        // A label: visual order against the right edge of a right-to-left paragraph.
        let mut session = session(columns, 2, BidiMode::On);
        session
            .submit(Node::column(
                0,
                vec![
                    Node::label(1, text),
                    Node::widget(2, Widget::editor(Editor::new(EditMode::Field, text), 1)),
                ],
            ))
            .unwrap();
        let shown = match entry["direction"].as_str().unwrap() {
            // Padded by cells: combining marks take none.
            "rtl" => format!("{}{visual}", " ".repeat(usize::from(columns - width))),
            _ => format!("{visual}{}", " ".repeat(usize::from(columns - width))),
        };
        assert_eq!(row(&mut session, 0), shown, "{id} label");
        // An unfocused field shows the same row.
        assert_eq!(row(&mut session, 1), shown, "{id} field");
        // The alloc-only renderer paints the same cells.
        let mut buffer = CellBuffer::new(Size::new(columns, 1)).unwrap();
        let area = Rect::new(0, 0, columns, 1);
        buffer.paint_with_bidi(
            &RichText::plain(text),
            area,
            area,
            Theme::default().text,
            Bidi::new(true, Direction::Auto),
        );
        let painted: String = (0..columns)
            .filter_map(|column| buffer.cell(column, 0))
            .filter(|cell| cell.width > 0)
            .map(|cell| cell.symbol.as_str())
            .collect();
        assert_eq!(painted, shown, "{id} alloc");
    }
}

#[test]
fn caret_moves_visually_in_a_right_to_left_field() {
    let mut session = session(20, 1, BidiMode::On);
    field(&mut session, "שלום", "#f { direction: rtl; }");
    // The row ends at the right edge; the end-of-row caret cell sits on its left.
    assert_eq!(row(&mut session, 0), format!("{:>20}", "םולש"));
    assert_eq!(highlighted(&mut session, 0), [15]);
    press(&mut session, KeySymbol::Home, false);
    assert_eq!(
        (cursor(&session), highlighted(&mut session, 0)),
        (0, vec![19])
    );
    // Left: one cluster further in logical order, one cell to the left.
    press(&mut session, KeySymbol::Left, false);
    assert_eq!(
        (cursor(&session), highlighted(&mut session, 0)),
        (2, vec![18])
    );
    press(&mut session, KeySymbol::Left, false);
    press(&mut session, KeySymbol::Left, false);
    assert_eq!(
        (cursor(&session), highlighted(&mut session, 0)),
        (6, vec![16])
    );
    press(&mut session, KeySymbol::Left, false);
    assert_eq!(
        (cursor(&session), highlighted(&mut session, 0)),
        (8, vec![15])
    );
    // At the left edge Left stays at the end; Right walks back.
    press(&mut session, KeySymbol::Left, false);
    assert_eq!(cursor(&session), 8);
    press(&mut session, KeySymbol::Right, false);
    assert_eq!(
        (cursor(&session), highlighted(&mut session, 0)),
        (6, vec![16])
    );
    // Backspace and Delete stay logical.
    press(&mut session, KeySymbol::Backspace, false);
    assert_eq!(session.widget_value(1).unwrap().value(), "שלם");
    press(&mut session, KeySymbol::Delete, false);
    assert_eq!(session.widget_value(1).unwrap().value(), "של");
    // End and Home go to the logical ends of the line.
    press(&mut session, KeySymbol::End, false);
    assert_eq!(cursor(&session), 4);
    press(&mut session, KeySymbol::Home, false);
    assert_eq!(cursor(&session), 0);
}

#[test]
fn mixed_line_walks_cells_left_to_right() {
    let mut session = session(20, 1, BidiMode::On);
    field(&mut session, "abc שלום", "");
    assert_eq!(row(&mut session, 0), format!("{:<20}", "abc םולש"));
    press(&mut session, KeySymbol::Home, false);
    let mut visited = Vec::new();
    for _ in 0..9 {
        press(&mut session, KeySymbol::Right, false);
        visited.push((cursor(&session), highlighted(&mut session, 0)[0]));
    }
    assert_eq!(
        visited,
        [
            (1, 1),
            (2, 2),
            (3, 3),
            (10, 4),
            (8, 5),
            (6, 6),
            (4, 7),
            (12, 8),
            (12, 8)
        ]
    );
}

#[test]
fn logical_caret_movement_option() {
    let mut session = session(20, 1, BidiMode::On);
    let mut editor = Editor::new(EditMode::Field, "שלום");
    editor.caret_movement = CaretMovement::Logical;
    mount(&mut session, editor, 1, "");
    press(&mut session, KeySymbol::Left, false);
    // Logically back from the end: onto ם, drawn at cell 16.
    assert_eq!(
        (cursor(&session), highlighted(&mut session, 0)),
        (6, vec![16])
    );
    press(&mut session, KeySymbol::Home, false);
    press(&mut session, KeySymbol::Left, false);
    assert_eq!(cursor(&session), 0);
}

#[test]
fn pointer_hits_and_selection_paint_visual_cells_and_copy_logical_text() {
    let mut session = session(20, 1, BidiMode::On);
    field(&mut session, "שלום", "");
    // ש ל ו ם sit at cells 19, 18, 17, 16.
    click(&mut session, 17, 0);
    assert_eq!(cursor(&session), 4);
    click(&mut session, 3, 0);
    assert_eq!(cursor(&session), 8);
    press(&mut session, KeySymbol::Home, false);
    press(&mut session, KeySymbol::Left, true);
    press(&mut session, KeySymbol::Left, true);
    assert_eq!(session.widget_value(1).unwrap().selection(), 0..4);
    // The selection covers ש and ל on the right; the caret sits on ו.
    assert_eq!(highlighted(&mut session, 0), [17, 18, 19]);
    send(
        &mut session,
        InteractionInput::Key {
            key: KeySymbol::Character('c'),
            phase: KeyPhase::Press,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        },
    );
    assert_eq!(session.clipboard().unwrap(), Some("של"));
}

#[test]
fn a_selection_across_a_direction_boundary_paints_several_segments() {
    let mut editor = Editor::new(EditMode::Field, "ab שלום");
    for (key, shift) in [
        (KeySymbol::Home, false),
        (KeySymbol::Right, false),
        (KeySymbol::Right, true),
        (KeySymbol::Right, true),
        (KeySymbol::Right, true),
    ] {
        editor.handle_input(&InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers {
                shift,
                ..Modifiers::default()
            },
        });
    }
    // One logical range: b, the space and ש.
    assert_eq!(editor.selection(), 1..5);
    let mut session = session(12, 2, BidiMode::On);
    session
        .submit(Node::column(
            0,
            vec![
                Node::button(9, "x", 1),
                Node::widget(1, Widget::editor(editor, 1)),
            ],
        ))
        .unwrap();
    assert_eq!(session.focused_key(), Some(9));
    // "ab םולש": b and the space on the left, ש at the right end of the run.
    assert_eq!(row(&mut session, 1), format!("{:<12}", "ab םולש"));
    assert_eq!(highlighted(&mut session, 1), [1, 2, 6]);
}

#[test]
fn an_empty_right_to_left_field_puts_caret_and_placeholder_right() {
    for mode in [BidiMode::On, BidiMode::Off] {
        let mut session = session(20, 1, mode);
        let mut editor = Editor::new(EditMode::Field, "");
        editor.placeholder = "search".into();
        mount(&mut session, editor, 1, "#f { direction: rtl; }");
        assert_eq!(
            row(&mut session, 0),
            format!("{:>20}", "search"),
            "{mode:?}"
        );
        assert_eq!(highlighted(&mut session, 0), [13], "{mode:?}");
    }
    // Without the declared direction the placeholder stays on the left.
    let mut session = session(20, 1, BidiMode::On);
    let mut editor = Editor::new(EditMode::Field, "");
    editor.placeholder = "search".into();
    mount(&mut session, editor, 1, "");
    assert_eq!(row(&mut session, 0), format!("{:<20}", "search"));
}

#[test]
fn documents_align_each_line_by_its_own_direction() {
    let mut session = session(12, 3, BidiMode::On);
    let mut editor = Editor::new(EditMode::Document, "abc\nשלום עולם\nx");
    editor.handle_input(&InteractionInput::Key {
        key: KeySymbol::Up,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    });
    mount(&mut session, editor, 3, "");
    assert_eq!(row(&mut session, 0), format!("{:<12}", "abc"));
    assert_eq!(row(&mut session, 1), format!("{:>12}", "םלוע םולש"));
    assert_eq!(row(&mut session, 2), format!("{:<12}", "x"));
    // Soft wrap reorders each display row.
    let mut wrapped = self::session(8, 3, BidiMode::On);
    let mut editor = Editor::new(EditMode::Document, "שלום עולם");
    editor.soft_wrap = true;
    mount(&mut wrapped, editor, 3, "");
    assert_eq!(row(&mut wrapped, 0), format!("{:>8}", " םולש"));
    assert_eq!(row(&mut wrapped, 1), format!("{:>8}", "םלוע"));
    // The caret at the end sits in the end-of-row cell left of the last row.
    assert_eq!(highlighted(&mut wrapped, 1), [3]);
    click(&mut wrapped, 7, 0);
    assert_eq!(wrapped.widget_value(1).unwrap().cursor(), 0);
}

#[test]
fn table_cells_reorder_and_align_on_their_own() {
    let mut session = session(24, 4, BidiMode::On);
    let table = Table::new(
        vec![
            TableColumn {
                key: 1,
                header: "name".into(),
                width: 8,
                footer: None,
            },
            TableColumn {
                key: 2,
                header: "id".into(),
                width: 6,
                footer: None,
            },
        ],
        vec![TableRow::new(
            1,
            [(1, "שלום".to_owned()), (2, "abc".to_owned())],
        )],
        TableOptions::default(),
    );
    session
        .submit(Node::widget(1, Widget::table(table.clone())))
        .unwrap();
    let rows: Vec<_> = (0..4).map(|index| row(&mut session, index)).collect();
    assert!(
        rows.iter()
            .any(|row| row.contains("    םולש") && row.contains("abc   ")),
        "{rows:?}"
    );
    session.set_bidi(BidiMode::Off).unwrap();
    let rows: Vec<_> = (0..4).map(|index| row(&mut session, index)).collect();
    assert!(rows.iter().any(|row| row.contains("שלום    ")), "{rows:?}");
}

#[test]
fn screen_selection_highlights_visual_cells_and_copies_logical_text() {
    let mut session = session(12, 1, BidiMode::On);
    session
        .submit(Node::label(1, "abc שלום").with_text_selection(true))
        .unwrap();
    // "abc םולש" from the left; drag from ש (cell 7) to ל (cell 6) and on
    // past the right edge of the row: ש is the logical start of the run.
    assert_eq!(row(&mut session, 0), "abc םולש    ");
    pointer(&mut session, 1, 0, PointerKind::Down(PointerButton::Left));
    pointer(&mut session, 6, 0, PointerKind::Drag(PointerButton::Left));
    pointer(&mut session, 6, 0, PointerKind::Up(PointerButton::Left));
    let selection = session.text_selection().unwrap().unwrap();
    // From b to ל logically: "bc ש".
    assert_eq!(selection.text, "bc ש");
    // Painted: b, c, the space, and ש at the far right of the run.
    assert_eq!(highlighted(&mut session, 0), [1, 2, 3, 7]);
    assert_eq!(
        session.copy_text_selection().unwrap().as_deref(),
        Some("bc ש")
    );
}

#[test]
fn the_protocol_sets_and_reports_bidi() {
    let mut session = Session::headless(Size::new(20, 2), Theme::default()).unwrap();
    let mut execute =
        |request: Value| document::execute(&mut session, &request.to_string()).unwrap();
    assert_eq!(
        execute(json!({"op": "bidi"})),
        json!({"mode": "off", "reorders": false, "explicit_mode": false})
    );
    assert_eq!(
        execute(json!({"op": "set_bidi", "mode": "auto"})),
        json!({"mode": "auto", "reorders": true, "explicit_mode": false})
    );
    execute(
        json!({"op": "submit", "root": {"kind": "editor", "key": 1, "mode": "field",
        "value": "שלום", "rows": 1, "options": {"caret_movement": "logical"}}}),
    );
    assert_eq!(
        session.widget_value(1).unwrap().caret_movement,
        CaretMovement::Logical
    );
    assert!(document::feature_capabilities().contains(&"bidi_text"));
    assert!(document::execute(&mut session, r#"{"op":"set_bidi","mode":"sideways"}"#).is_err());
}
