use termite::{
    Color, EditEvent, EditMode, Editor, FieldPattern, FieldValidator, InputTemplate,
    InteractionInput, KeyPhase, KeySymbol, Modifiers, NumberBound, Session, Size, TextStyle, Theme,
    Validation,
};

fn press(key: KeySymbol, modifiers: Modifiers) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers,
    }
}

#[test]
fn undo_and_redo_restore_multiline_text_selection_and_unicode_boundaries() {
    let mut editor = Editor::new(EditMode::Document, "e\u{301}界\n  next");
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let plain = Modifiers::default();

    editor.handle_input(&press(KeySymbol::Up, plain));
    editor.handle_input(&press(KeySymbol::Left, shift));
    assert_eq!(&editor.value()[editor.selection()], "界");
    let selected = editor.selection();

    let paste = InteractionInput::Paste {
        text: "β\nγ".into(),
    };
    assert_eq!(editor.handle_input(&paste), EditEvent::Changed);
    assert_eq!(editor.value(), "e\u{301}β\nγ\n  next");
    let after = editor.cursor();
    assert_eq!(
        editor.handle_input(&press(KeySymbol::Character('z'), control)),
        EditEvent::Changed
    );
    assert_eq!(editor.value(), "e\u{301}界\n  next");
    assert_eq!(editor.selection(), selected);
    assert_eq!(
        editor.handle_input(&press(KeySymbol::Character('y'), control)),
        EditEvent::Changed
    );
    assert_eq!(editor.value(), "e\u{301}β\nγ\n  next");
    assert_eq!(editor.cursor(), after);

    editor.read_only = true;
    assert_eq!(editor.handle_input(&paste), EditEvent::ReadOnly);
    assert_eq!(editor.value(), "e\u{301}β\nγ\n  next");
}

#[test]
fn masked_field_reports_validation_and_only_exposes_mask_in_display() {
    let mut field = Editor::new(EditMode::Field, "");
    field.validation = Validation::Digits;
    field.mask = Some('*');
    field.placeholder = "PIN".into();
    let style = TextStyle {
        background: Some(Color::Cyan),
        ..TextStyle::default()
    };
    let plain = Modifiers::default();

    assert_eq!(field.display(style, 0, 0, 1).spans[0].text, "PIN");
    assert_eq!(field.insert("1x2"), EditEvent::Changed);
    let enter = press(KeySymbol::Enter, plain);
    assert_eq!(
        field.handle_input(&enter),
        EditEvent::ValidationError("enter digits only")
    );
    field.handle_input(&press(
        KeySymbol::Character('a'),
        Modifiers {
            control: true,
            ..plain
        },
    ));
    let display = field.display(style, 0, 0, 1);
    assert_eq!(
        display
            .spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>(),
        "***"
    );
    assert!(display.spans.iter().all(|span| span.style == style));
    assert_eq!(field.insert("123"), EditEvent::Changed);
    assert_eq!(
        field.handle_input(&enter),
        EditEvent::Submitted("123".into())
    );
}

#[test]
fn invalid_validator_configuration_leaves_the_previous_rules_in_place() {
    let mut field = Editor::new(EditMode::Field, "NaN");
    let min = NumberBound::try_from(-0.5).unwrap();
    let max = NumberBound::try_from(1.25).unwrap();
    assert!(NumberBound::try_from(f64::INFINITY).is_err());
    field
        .set_validators(
            vec![FieldValidator::Number {
                min: Some(min),
                max: Some(max),
            }],
            false,
        )
        .unwrap();
    assert_eq!(field.validation_failures().next().unwrap().code, "number");
    assert!(
        field
            .set_validators(
                vec![FieldValidator::Number {
                    min: Some(max),
                    max: Some(min)
                }],
                true
            )
            .is_err()
    );
    assert_eq!(field.validation_failures().next().unwrap().code, "number");
    assert!(
        FieldValidator::Number {
            min: Some(min),
            max: Some(max)
        }
        .check("1.25e0")
        .is_ok()
    );

    let mut document = Editor::new(EditMode::Document, "");
    assert!(
        document
            .set_validators(vec![FieldValidator::Required], false)
            .is_err()
    );
}

#[test]
fn template_supports_literal_escapes_and_preserves_value_after_rejected_edits() {
    assert!(InputTemplate::parse(r"\A-").is_err());
    assert!(InputTemplate::parse("99;界").is_err());
    let mut field = Editor::new(EditMode::Field, "a5f1+z");
    let template = InputTemplate::parse(r"\A:>ADHB#<A;_").unwrap();
    field.set_template(template).unwrap();
    assert_eq!(field.value(), "A:A5F1+z");
    assert!(field.validation_failures().next().is_none());
    let value = field.value().to_owned();
    assert_eq!(
        field.insert("x"),
        EditEvent::ValidationError("input exceeds the template")
    );
    assert_eq!(field.value(), value);
    assert!(
        field
            .set_template(InputTemplate::parse("99").unwrap())
            .is_err()
    );
    assert_eq!(field.value(), value);
    assert_eq!(field.undo(), EditEvent::Ignored);
}

#[test]
fn invalid_pattern_rejects_recomposition_and_keeps_the_previous_validators() {
    assert!(FieldPattern::new("[").is_err());
    assert!(FieldPattern::new("a)|(?:.*").is_err());
    let mut session = Session::headless(Size::new(20, 2), Theme::default()).unwrap();
    termite::document::execute(&mut session, r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"validators":[{"kind":"regex","pattern":"y"}]}}}"#).unwrap();
    let before = session.validate_field(1).unwrap();
    assert_eq!(before[0].code, "regex");
    let invalid = r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","options":{"validators":[{"kind":"regex","pattern":"["}]}}}"#;
    assert!(termite::document::execute(&mut session, invalid).is_err());
    assert_eq!(session.validate_field(1).unwrap(), before);
    assert_eq!(session.widget_value(1).unwrap().value(), "x");
}

#[test]
fn host_results_are_atomic_and_old_tickets_do_not_survive_an_editor_mode_change() {
    use termite::{FieldValidationResult, Node, Widget};

    let mut session = Session::headless(Size::new(20, 2), Theme::default()).unwrap();
    let field = || {
        let mut editor = Editor::new(EditMode::Field, "ready");
        editor
            .set_validators(
                vec![
                    FieldValidator::Host { id: 7 },
                    FieldValidator::Host { id: 9 },
                ],
                false,
            )
            .unwrap();
        Node::widget(1, Widget::editor(editor, 1))
    };
    session.submit(field()).unwrap();
    let original = session.begin_field_validation(1).unwrap().unwrap();
    let passed = |validator| FieldValidationResult {
        validator,
        error: None,
    };
    for results in [
        vec![passed(7)],
        vec![passed(7), passed(7)],
        vec![passed(7), passed(10)],
    ] {
        assert!(
            session
                .finish_field_validation(1, original.ticket, results)
                .is_err()
        );
        assert_eq!(
            session.begin_field_validation(1).unwrap(),
            Some(original.clone())
        );
    }
    session
        .submit(Node::widget(
            1,
            Widget::editor(Editor::new(EditMode::Document, "draft"), 1),
        ))
        .unwrap();
    session.submit(field()).unwrap();
    assert!(
        !session
            .finish_field_validation(1, original.ticket, vec![passed(7), passed(9)])
            .unwrap()
    );
    let current = session.begin_field_validation(1).unwrap().unwrap();
    assert_ne!(current.ticket, original.ticket);
    assert!(
        session
            .finish_field_validation(1, current.ticket, vec![passed(7), passed(9)])
            .unwrap()
    );
    assert!(session.validate_field(1).unwrap().is_empty());
}

#[test]
fn newline_inherits_indent_and_line_numbers_follow_the_scroll_offset() {
    let mut editor = Editor::new(EditMode::Document, "  first");
    editor.line_numbers = true;
    assert_eq!(
        editor.handle_input(&press(KeySymbol::Enter, Modifiers::default())),
        EditEvent::Changed
    );
    editor.insert("second");
    assert_eq!(editor.value(), "  first\n  second");
    let text = editor.display(TextStyle::default(), 0, 1, 1);
    let line: String = text
        .layout(30, 1)
        .into_iter()
        .map(|glyph| glyph.text)
        .collect();
    assert_eq!(line, "2 │   second");
}

#[test]
fn suggestions_obey_prefix_order_and_undo_restores_input() {
    let mut editor = Editor::new(EditMode::Field, "Ca");
    editor.set_suggestions(vec!["California".into(), "Canada".into(), "Oregon".into()]);
    assert_eq!(
        editor.suggestions().collect::<Vec<_>>(),
        ["California", "Canada"]
    );
    assert_eq!(editor.apply_suggestion(1), EditEvent::Changed);
    assert_eq!(editor.value(), "Canada");
    assert_eq!(editor.undo(), EditEvent::Changed);
    assert_eq!(editor.value(), "Ca");
}

#[test]
fn template_placeholders_fill_empty_slots_by_template_position() {
    let subdued = TextStyle {
        foreground: Some(Color::Indexed(8)),
        ..TextStyle::default()
    };
    let shown = |field: &Editor| -> Vec<(String, TextStyle)> {
        field
            .display(TextStyle::default(), 0, 0, 1)
            .spans
            .into_iter()
            .map(|span| (span.text, span.style))
            .collect()
    };
    let text =
        |field: &Editor| -> String { shown(field).into_iter().map(|(text, _)| text).collect() };

    let mut field = Editor::new(EditMode::Field, "12 4");
    field
        .set_template(InputTemplate::parse("99-99;_").unwrap())
        .unwrap();
    assert_eq!(field.value(), "12- 4");
    assert!(
        shown(&field)
            .iter()
            .all(|(_, style)| *style == TextStyle::default())
    );
    field.placeholder = "ab-cd".into();
    assert_eq!(text(&field), "12-c4");
    let styles: Vec<_> = shown(&field).into_iter().map(|(_, style)| style).collect();
    assert_eq!(styles[3], subdued);
    assert!(
        styles
            .iter()
            .enumerate()
            .all(|(index, style)| index == 3 || *style == TextStyle::default())
    );
    assert_eq!(field.value(), "12- 4");

    // Placeholder graphemes that cannot occupy a cell fall back to the blank marker.
    let mut field = Editor::new(EditMode::Field, "");
    field
        .set_template(InputTemplate::parse("999;_").unwrap())
        .unwrap();
    field.placeholder = "\tY\u{301}".into();
    assert_eq!(text(&field), "_Y\u{301}_");
    assert!(shown(&field).iter().all(|(_, style)| *style == subdued));

    // A placeholder that would join a separator into one grapheme is not shown.
    let template = InputTemplate::parse("X\u{1F1F8};_").unwrap();
    let mut field = Editor::new(EditMode::Field, "");
    field.set_template(template).unwrap();
    field.placeholder = "\u{1F1FA}".into();
    assert_eq!(text(&field), "_\u{1F1F8}");
}
