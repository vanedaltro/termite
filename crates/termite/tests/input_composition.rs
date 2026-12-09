//! Committed text and input-method composition (text package D.1, D.2, D.5,
//! E.2, E.4 and E.7).

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    BindingScope, ComposePhase, EditEvent, EditMode, Editor, InputTemplate, InteractionInput,
    KeyBinding, KeyPhase, KeySymbol, Modifiers, Node, Session, Shortcut, Size, TextWidth, Theme,
    Underline, Widget, WidgetOutcome, document, text::AmbiguousWidth,
};

fn press(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn compose(phase: ComposePhase, text: &str, caret: Option<usize>) -> InteractionInput {
    InteractionInput::Compose {
        phase,
        text: text.into(),
        caret,
    }
}

fn session_with(editor: Editor, size: Size) -> Session {
    let mut session = Session::headless(size, Theme::default()).unwrap();
    session
        .submit(Node::column(
            0,
            vec![
                Node::widget(1, Widget::editor(editor, 1)),
                Node::widget(2, Widget::editor(Editor::new(EditMode::Field, ""), 1)),
            ],
        ))
        .unwrap();
    session.focus(1).unwrap();
    session.draw().unwrap();
    session
}

/// Route one input and return the widget events it produced.
fn send(session: &mut Session, input: InteractionInput) -> Vec<WidgetOutcome> {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    let mut events = Vec::new();
    while let Some(event) = session.poll_widget().unwrap() {
        events.push(event.outcome);
    }
    events
}

fn row(session: &mut Session, row: u16, columns: u16) -> String {
    let frame = session.draw().unwrap();
    (0..columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.clone())
        .collect()
}

fn underlined(session: &mut Session, row: u16, columns: u16) -> Vec<u16> {
    let frame = session.draw().unwrap();
    (0..columns)
        .filter(|&column| {
            frame.text_attributes(column, row).unwrap().underline == Underline::Single
        })
        .collect()
}

fn value(session: &Session) -> String {
    session.widget_value(1).unwrap().value().to_owned()
}

#[test]
fn preedit_paints_at_the_caret_without_touching_the_value() {
    let mut session = session_with(Editor::new(EditMode::Field, "ab"), Size::new(12, 2));
    assert!(send(&mut session, press(KeySymbol::Left)).len() == 1);
    // Japanese: kana typed into the preedit, then converted to kanji.
    assert!(send(&mut session, compose(ComposePhase::Start, "", None)).is_empty());
    assert!(send(&mut session, compose(ComposePhase::Update, "か", None)).is_empty());
    assert!(send(&mut session, compose(ComposePhase::Update, "かん", None)).is_empty());
    // Wide clusters leave an empty continuation symbol.
    assert_eq!(row(&mut session, 0, 12), "aかんb      ");
    assert_eq!(underlined(&mut session, 0, 12), [1, 2, 3, 4]);
    assert_eq!(value(&session), "ab");
    let editor = session.widget_value(1).unwrap();
    assert_eq!(editor.cursor(), 1);
    assert_eq!(editor.preedit().unwrap().text, "かん");
    // The caret inside the preedit sits on its second cluster.
    assert!(send(&mut session, compose(ComposePhase::Update, "漢字", Some(3))).is_empty());
    let frame = session.draw().unwrap();
    let caret = frame.cell(3, 0).unwrap().style.background;
    assert_ne!(caret, frame.cell(1, 0).unwrap().style.background);
    assert_eq!(underlined(&mut session, 0, 12), [1, 2, 3, 4]);
    // Commit: one edit, one changed event, one undo step.
    let events = send(&mut session, compose(ComposePhase::Commit, "漢字", None));
    assert_eq!(
        events,
        [WidgetOutcome::Edit {
            event: EditEvent::Changed
        }]
    );
    assert_eq!(value(&session), "a漢字b");
    assert!(session.widget_value(1).unwrap().preedit().is_none());
    assert!(underlined(&mut session, 0, 12).is_empty());
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    send(
        &mut session,
        InteractionInput::Key {
            key: KeySymbol::Character('z'),
            phase: KeyPhase::Press,
            modifiers: control,
        },
    );
    assert_eq!(value(&session), "ab");
}

#[test]
fn korean_and_chinese_sequences_commit_only_the_final_text() {
    let mut editor = Editor::new(EditMode::Document, "");
    // Korean jamo composing into syllables.
    for step in ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"] {
        assert_eq!(
            editor.compose(ComposePhase::Update, step, None),
            EditEvent::Selection
        );
        assert_eq!(editor.value(), "");
    }
    assert_eq!(
        editor.compose(ComposePhase::Commit, "한글", None),
        EditEvent::Changed
    );
    // Chinese pinyin: the latin preedit is replaced by the chosen characters.
    for step in ["n", "ni", "nih", "niha", "nihao"] {
        editor.compose(ComposePhase::Update, step, None);
    }
    assert_eq!(editor.value(), "한글");
    assert_eq!(
        editor.compose(ComposePhase::Commit, "你好", None),
        EditEvent::Changed
    );
    assert_eq!(editor.value(), "한글你好");
    // Two commits are two undo steps; no preedit step is in the history.
    editor.undo();
    assert_eq!(editor.value(), "한글");
    editor.undo();
    assert_eq!(editor.value(), "");
    assert_eq!(editor.undo(), EditEvent::Ignored);
}

#[test]
fn escape_blur_and_unmount_cancel_and_keys_wait_for_the_input_method() {
    let mut session = session_with(Editor::new(EditMode::Field, "x"), Size::new(10, 2));
    session
        .bind_key(
            BindingScope::Global,
            KeyBinding::new(
                Shortcut {
                    key: KeySymbol::Character('q'),
                    modifiers: Modifiers::default(),
                },
                7,
                "Quit",
            ),
        )
        .unwrap();
    send(&mut session, compose(ComposePhase::Update, "ni", None));
    // Keys while composing reach neither the editor, bindings nor focus.
    for key in [
        KeySymbol::Character('q'),
        KeySymbol::Tab,
        KeySymbol::Backspace,
        KeySymbol::Enter,
    ] {
        assert!(session.inject_interaction(press(key)).unwrap());
        let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
        assert_eq!(routed.outcome, termite::Event::Updated);
        assert!(session.poll_widget().unwrap().is_none());
    }
    assert_eq!(session.focused_key(), Some(1));
    assert_eq!(value(&session), "x");
    assert_eq!(row(&mut session, 0, 10), "xni       ");
    // Escape cancels the composition without leaving the editor.
    assert!(send(&mut session, press(KeySymbol::Escape)).is_empty());
    assert!(session.widget_value(1).unwrap().preedit().is_none());
    assert_eq!(row(&mut session, 0, 10), "x         ");
    // A focus change cancels it.
    send(&mut session, compose(ComposePhase::Update, "ni", None));
    session.focus(2).unwrap();
    assert!(session.widget_value(1).unwrap().preedit().is_none());
    assert_eq!(row(&mut session, 0, 10), "x         ");
    // A resubmitted tree keeps it; unmounting the editor drops it.
    session.focus(1).unwrap();
    send(&mut session, compose(ComposePhase::Update, "ni", None));
    session
        .submit(Node::column(
            0,
            vec![
                Node::widget(1, Widget::editor(Editor::new(EditMode::Field, ""), 1)),
                Node::widget(2, Widget::editor(Editor::new(EditMode::Field, ""), 1)),
            ],
        ))
        .unwrap();
    assert_eq!(
        session.widget_value(1).unwrap().preedit().unwrap().text,
        "ni"
    );
    session.submit(Node::label(1, "gone")).unwrap();
    assert!(session.widget_value(1).is_err());
    session
        .submit(Node::widget(
            1,
            Widget::editor(Editor::new(EditMode::Field, ""), 1),
        ))
        .unwrap();
    assert!(session.widget_value(1).unwrap().preedit().is_none());
}

#[test]
fn text_inputs_insert_committed_text_like_typing() {
    let mut session = session_with(Editor::new(EditMode::Field, ""), Size::new(12, 2));
    let events = send(
        &mut session,
        InteractionInput::Text {
            text: "👋🏽 é".into(),
        },
    );
    assert_eq!(
        events,
        [WidgetOutcome::Edit {
            event: EditEvent::Changed
        }]
    );
    assert_eq!(value(&session), "👋🏽 é");
    // A field folds newlines in committed text as in pastes.
    send(
        &mut session,
        InteractionInput::Text {
            text: "a\nb".into(),
        },
    );
    assert_eq!(value(&session), "👋🏽 éa b");
}

#[test]
fn masked_fields_show_mask_characters_and_templates_fill_slots() {
    let mut masked = Editor::new(EditMode::Field, "1");
    masked.mask = Some('*');
    let mut session = session_with(masked, Size::new(8, 2));
    send(&mut session, compose(ComposePhase::Update, "ab", None));
    assert_eq!(row(&mut session, 0, 8), "***     ");
    assert_eq!(underlined(&mut session, 0, 8), [1, 2]);
    send(&mut session, compose(ComposePhase::Commit, "ab", None));
    assert_eq!(value(&session), "1ab");

    let mut field = Editor::new(EditMode::Field, "");
    field
        .set_template(InputTemplate::parse("99-99").unwrap())
        .unwrap();
    let mut session = session_with(field, Size::new(8, 2));
    let empty = session.widget_value(1).unwrap().value().to_owned();
    send(&mut session, compose(ComposePhase::Update, "12", None));
    assert_eq!(row(&mut session, 0, 8), "12-     ");
    assert_eq!(underlined(&mut session, 0, 8), [0, 1]);
    assert_eq!(session.widget_value(1).unwrap().value(), empty);
    // A commit that does not fit the slots is rejected like typed text.
    let events = send(&mut session, compose(ComposePhase::Commit, "ab", None));
    assert!(
        matches!(
            events.as_slice(),
            [WidgetOutcome::Edit {
                event: EditEvent::ValidationError(_)
            }]
        ),
        "{events:?}"
    );
    assert!(session.widget_value(1).unwrap().preedit().is_none());
    send(&mut session, compose(ComposePhase::Commit, "1234", None));
    assert_eq!(row(&mut session, 0, 8), "12-34   ");
    assert_ne!(session.widget_value(1).unwrap().value(), empty);
}

#[test]
fn read_only_editors_and_widgets_without_text_ignore_composition() {
    let mut editor = Editor::new(EditMode::Field, "x");
    editor.read_only = true;
    assert_eq!(
        editor.compose(ComposePhase::Update, "a", None),
        EditEvent::ReadOnly
    );
    assert!(editor.preedit().is_none());
    assert_eq!(
        editor.compose(ComposePhase::Commit, "a", None),
        EditEvent::ReadOnly
    );
    // A caret off a grapheme boundary snaps back to the cluster start.
    let mut editor = Editor::new(EditMode::Field, "");
    editor.compose(ComposePhase::Update, "e\u{301}x", Some(1));
    assert_eq!(editor.preedit().unwrap().caret, 0);
    editor.compose(ComposePhase::Update, "ab", Some(99));
    assert_eq!(editor.preedit().unwrap().caret, 2);
    // An empty commit only ends the composition.
    assert_eq!(
        editor.compose(ComposePhase::Commit, "", None),
        EditEvent::Selection
    );
    assert_eq!(editor.value(), "");

    let mut session = Session::headless(Size::new(8, 1), Theme::default()).unwrap();
    session.submit(Node::label(1, "plain")).unwrap();
    assert!(
        session
            .inject_interaction(compose(ComposePhase::Update, "a", None))
            .unwrap()
    );
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert_eq!(routed.target, None);
}

fn execute(session: &mut Session, request: Value) -> Value {
    document::execute(session, &request.to_string()).unwrap()
}

#[test]
fn protocol_inputs_round_trip_and_reject_unknown_shapes() {
    let mut session = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"editor","key":1,"mode":"field","value":"a"}}),
    );
    execute(&mut session, json!({"op":"focus","key":1}));
    for input in [
        json!({"kind":"compose","phase":"start"}),
        json!({"kind":"compose","phase":"update","text":"に","caret":3}),
    ] {
        assert_eq!(
            execute(
                &mut session,
                json!({"op":"inject_interaction","input":input})
            ),
            json!({"accepted":true})
        );
        let routed = execute(
            &mut session,
            json!({"op":"poll_interaction","timeout_ms":0}),
        );
        assert_eq!(routed["input"], input);
        assert_eq!(routed["target"], json!(1));
    }
    execute(
        &mut session,
        json!({"op":"inject_interaction","input":{"kind":"compose","phase":"commit","text":"二"}}),
    );
    execute(
        &mut session,
        json!({"op":"poll_interaction","timeout_ms":0}),
    );
    execute(
        &mut session,
        json!({"op":"inject_interaction","input":{"kind":"text","text":"🇧🇷"}}),
    );
    let routed = execute(
        &mut session,
        json!({"op":"poll_interaction","timeout_ms":0}),
    );
    assert_eq!(routed["input"], json!({"kind":"text","text":"🇧🇷"}));
    assert_eq!(
        execute(&mut session, json!({"op":"widget_state","key":1}))["value"],
        json!("a二🇧🇷")
    );
    for invalid in [
        json!({"kind":"compose","phase":"finish"}),
        json!({"kind":"compose","text":"a"}),
        json!({"kind":"compose","phase":"update","caret":-1}),
        json!({"kind":"text"}),
        json!({"kind":"text","text":"a","extra":1}),
    ] {
        assert!(
            document::execute(
                &mut session,
                &json!({"op":"inject_interaction","input":invalid}).to_string()
            )
            .is_err(),
            "{invalid}"
        );
    }
    let features = execute(&mut session, json!({"op":"feature_capabilities"}));
    for name in ["text_input", "input_composition"] {
        assert!(
            features["features"]
                .as_array()
                .unwrap()
                .contains(&json!(name))
        );
    }
    assert_eq!(
        execute(&mut session, json!({"op":"terminal_caret"})),
        json!({"mode":"off"})
    );
    execute(
        &mut session,
        json!({"op":"set_terminal_caret","mode":"follow"}),
    );
    assert_eq!(
        execute(&mut session, json!({"op":"terminal_caret"})),
        json!({"mode":"follow"})
    );
    assert!(
        document::execute(
            &mut session,
            &json!({"op":"set_terminal_caret","mode":"on"}).to_string()
        )
        .is_err()
    );
}

#[test]
fn soft_wrapped_documents_paint_the_preedit_on_the_caret_row() {
    let mut editor = Editor::new(EditMode::Document, "abcdef");
    editor.soft_wrap = true;
    let mut session = Session::headless(Size::new(5, 3), Theme::default()).unwrap();
    session
        .submit(Node::widget(1, Widget::editor(editor, 3)))
        .unwrap();
    session.focus(1).unwrap();
    session.draw().unwrap();
    send(&mut session, compose(ComposePhase::Update, "xy", None));
    assert_eq!(row(&mut session, 1, 5), "efxy ");
    assert_eq!(underlined(&mut session, 1, 5), [2, 3]);
    assert_eq!(value(&session), "abcdef");
}

/// A session whose width profile counts East Asian ambiguous characters
/// (circled digits here) as two cells.
fn ambiguous_wide(session: &mut Session) {
    session
        .set_text_width(TextWidth {
            ambiguous: AmbiguousWidth::Wide,
            ..TextWidth::default()
        })
        .unwrap();
}

fn caret(session: &mut Session) -> Option<(u16, u16, u16)> {
    let frame = session.draw().unwrap();
    frame
        .caret()
        .map(|caret| (caret.column, caret.row, caret.width))
}

#[test]
fn preedit_widths_follow_the_active_width_profile() {
    let mut session = session_with(Editor::new(EditMode::Field, "ab"), Size::new(12, 2));
    ambiguous_wide(&mut session);
    send(&mut session, press(KeySymbol::Left));
    // Circled digits are ambiguous: two cells each under `ambiguous: wide`.
    send(&mut session, compose(ComposePhase::Update, "①②", Some(3)));
    assert_eq!(row(&mut session, 0, 12), "a①②b      ");
    assert_eq!(underlined(&mut session, 0, 12), [1, 2, 3, 4]);
    // The caret sits on "②", the preedit caret's cluster, two cells wide.
    assert_eq!(caret(&mut session), Some((3, 0, 2)));
    send(&mut session, compose(ComposePhase::Update, "①②", None));
    assert_eq!(caret(&mut session), Some((5, 0, 1)));
    // The default profile measures the same preedit one cell per digit.
    session.set_text_width(TextWidth::default()).unwrap();
    assert_eq!(row(&mut session, 0, 12), "a①②b        ");
    assert_eq!(caret(&mut session), Some((3, 0, 1)));
    assert_eq!(value(&session), "ab");
}

#[test]
fn a_long_preedit_scrolls_to_keep_its_caret_visible() {
    let mut session = session_with(Editor::new(EditMode::Field, "abcd"), Size::new(6, 2));
    ambiguous_wide(&mut session);
    // Eight cells of preedit after four cells of text in a six-column field.
    send(&mut session, compose(ComposePhase::Update, "①②③④", None));
    assert_eq!(caret(&mut session), Some((5, 0, 1)));
    // The cut half of "②" shows as a blank cell.
    assert_eq!(row(&mut session, 0, 6), " ③④ ");
    // Moving the preedit caret back to "②" scrolls left to show it.
    send(&mut session, compose(ComposePhase::Update, "①②③④", Some(3)));
    let (column, _, width) = caret(&mut session).expect("the caret stays visible");
    assert_eq!(width, 2);
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(column, 0).unwrap().symbol, "②");
    // Cancelling scrolls back to the committed text.
    send(&mut session, compose(ComposePhase::Cancel, "", None));
    assert_eq!(row(&mut session, 0, 6), "abcd  ");
}

#[test]
fn soft_wrapped_preedits_wrap_by_their_profile_widths() {
    let mut editor = Editor::new(EditMode::Document, "a");
    editor.soft_wrap = true;
    let mut session = Session::headless(Size::new(5, 3), Theme::default()).unwrap();
    session
        .submit(Node::widget(1, Widget::editor(editor, 3)))
        .unwrap();
    session.focus(1).unwrap();
    ambiguous_wide(&mut session);
    session.draw().unwrap();
    // Rows hold four cells (one is kept for the caret): "a①" then "②③".
    send(&mut session, compose(ComposePhase::Update, "①②③", None));
    assert_eq!(row(&mut session, 0, 5), "a①  ");
    assert_eq!(row(&mut session, 1, 5), "②③ ");
    assert_eq!(underlined(&mut session, 0, 5), [1, 2]);
    assert_eq!(underlined(&mut session, 1, 5), [0, 1, 2, 3]);
    assert_eq!(caret(&mut session), Some((4, 1, 1)));
    // A preedit caret on the wrapped row's first cluster.
    send(&mut session, compose(ComposePhase::Update, "①②③", Some(3)));
    assert_eq!(caret(&mut session), Some((0, 1, 2)));
    assert_eq!(value(&session), "a");
}

#[test]
fn widget_state_and_frame_state_report_the_preedit_and_the_caret() {
    let mut session = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"column","key":3,"children":[
            {"kind":"button","key":2,"text":"Go","action":7},
            {"kind":"editor","key":1,"mode":"field","value":"ab"}]}}),
    );
    assert_eq!(
        execute(&mut session, json!({"op":"frame_state"})),
        json!({"columns": 10, "rows": 2, "cursor": null, "caret": null})
    );
    execute(&mut session, json!({"op":"focus","key":1}));
    let state = execute(&mut session, json!({"op":"widget_state","key":1}));
    assert!(state.get("preedit").is_none(), "{state}");
    assert_eq!(
        execute(&mut session, json!({"op":"frame_state"}))["caret"],
        json!({"column": 2, "row": 1, "width": 1})
    );
    for input in [
        json!({"kind":"compose","phase":"start"}),
        json!({"kind":"compose","phase":"update","text":"かん","caret":3}),
    ] {
        execute(
            &mut session,
            json!({"op":"inject_interaction","input":input}),
        );
        execute(
            &mut session,
            json!({"op":"poll_interaction","timeout_ms":0}),
        );
    }
    let state = execute(&mut session, json!({"op":"widget_state","key":1}));
    assert_eq!(state["preedit"], json!({"text": "かん", "caret": 3}));
    assert_eq!(state["value"], json!("ab"));
    assert_eq!(
        execute(&mut session, json!({"op":"frame_state"}))["caret"],
        json!({"column": 4, "row": 1, "width": 2})
    );
    execute(
        &mut session,
        json!({"op":"inject_interaction","input":{"kind":"compose","phase":"commit","text":"漢"}}),
    );
    execute(
        &mut session,
        json!({"op":"poll_interaction","timeout_ms":0}),
    );
    let state = execute(&mut session, json!({"op":"widget_state","key":1}));
    assert!(state.get("preedit").is_none(), "{state}");
    assert_eq!(state["value"], json!("ab漢"));
    // An application cursor is reported beside the caret.
    session
        .set_cursor(Some(termite::Cursor { column: 1, row: 1 }))
        .unwrap();
    assert_eq!(
        execute(&mut session, json!({"op":"frame_state"})),
        json!({"columns": 10, "rows": 2, "cursor": {"column": 1, "row": 1},
               "caret": {"column": 4, "row": 1, "width": 1}})
    );
}
