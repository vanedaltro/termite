//! Committed text and input-method composition (text package D.1, D.2, E.2).

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    BindingScope, ComposePhase, EditEvent, EditMode, Editor, InputTemplate, InteractionInput,
    KeyBinding, KeyPhase, KeySymbol, Modifiers, Node, Session, Shortcut, Size, Theme, Underline,
    Widget, WidgetOutcome, document,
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
