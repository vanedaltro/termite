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

#[test]
fn template_group_commands_move_between_groups_and_clear_one_group() {
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let control_shift = Modifiers {
        shift: true,
        ..control
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let mut field = Editor::new(EditMode::Field, "12-34-56");
    field
        .set_template(InputTemplate::parse("99-99-99;_").unwrap())
        .unwrap();
    let mut cursors = Vec::new();
    for _ in 0..4 {
        assert_eq!(
            field.handle_input(&press(KeySymbol::Left, control)),
            EditEvent::Selection
        );
        cursors.push(field.cursor());
    }
    assert_eq!(cursors, [6, 3, 0, 0]);
    field.handle_input(&press(KeySymbol::Right, control_shift));
    field.handle_input(&press(KeySymbol::Right, control_shift));
    assert_eq!(field.selection(), 0..6);
    field.handle_input(&press(KeySymbol::Right, control));
    assert_eq!(field.selection(), 8..8);

    // Ctrl+W at a group start clears the previous group, keeping separators.
    field.handle_input(&press(KeySymbol::Left, control));
    assert_eq!(
        field.handle_input(&press(KeySymbol::Character('w'), control)),
        EditEvent::Changed
    );
    assert_eq!((field.value(), field.cursor()), ("12-  -56", 3));
    assert_eq!(field.undo(), EditEvent::Changed);
    assert_eq!((field.value(), field.selection()), ("12-34-56", 6..6));

    // Ctrl+Backspace and Alt+Backspace clear to the end of the group.
    for modifiers in [control, alt] {
        field.handle_input(&press(KeySymbol::Left, control));
        assert_eq!(field.cursor(), 3);
        assert_eq!(
            field.handle_input(&press(KeySymbol::Backspace, modifiers)),
            EditEvent::Changed
        );
        assert_eq!((field.value(), field.cursor()), ("12-  -56", 3));
        field.undo();
        field.handle_input(&press(KeySymbol::Right, control));
    }
    // Shortcuts outside the design stay unclaimed.
    let control_alt = Modifiers {
        alt: true,
        ..control
    };
    for (key, modifiers) in [
        (KeySymbol::Delete, control),
        (KeySymbol::Backspace, control_alt),
        (KeySymbol::Left, control_alt),
        (KeySymbol::Character('w'), control_shift),
    ] {
        assert_eq!(
            field.handle_input(&press(key, modifiers)),
            EditEvent::Ignored
        );
    }
    assert_eq!(field.value(), "12-34-56");

    field.read_only = true;
    assert_eq!(
        field.handle_input(&press(KeySymbol::Character('w'), control)),
        EditEvent::ReadOnly
    );
    assert_eq!(
        field.handle_input(&press(KeySymbol::Left, control)),
        EditEvent::Selection
    );

    // Fields without a template keep the modified keys unclaimed.
    let mut plain = Editor::new(EditMode::Field, "ab cd");
    for (key, modifiers) in [
        (KeySymbol::Left, control),
        (KeySymbol::Character('w'), control),
        (KeySymbol::Backspace, alt),
    ] {
        assert_eq!(
            plain.handle_input(&press(key, modifiers)),
            EditEvent::Ignored
        );
    }
    assert_eq!((plain.value(), plain.cursor()), ("ab cd", 5));
}

#[test]
fn template_group_commands_handle_edges_of_partial_and_wide_values() {
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    // A leading separator has no group before the first one.
    let mut field = Editor::new(EditMode::Field, "12");
    field
        .set_template(InputTemplate::parse("(99) 99;_").unwrap())
        .unwrap();
    assert_eq!((field.value(), field.cursor()), ("(12) ", 5));
    field.handle_input(&press(KeySymbol::Left, control));
    assert_eq!(field.cursor(), 1);
    field.handle_input(&press(KeySymbol::Left, control));
    assert_eq!(field.cursor(), 0);
    field.handle_input(&press(KeySymbol::Right, control));
    assert_eq!(field.cursor(), 1);
    field.handle_input(&press(KeySymbol::Character('w'), control));
    assert_eq!((field.value(), field.cursor()), ("(12) ", 1));
    // Clearing the only filled group empties the stored value.
    assert_eq!(
        field.handle_input(&press(KeySymbol::Backspace, control)),
        EditEvent::Changed
    );
    assert_eq!((field.value(), field.cursor()), ("", 0));
    assert_eq!(field.undo(), EditEvent::Changed);
    assert_eq!((field.value(), field.cursor()), ("(12) ", 1));

    // Wide graphemes map group boundaries to UTF-8 byte offsets.
    let mut wide = Editor::new(EditMode::Field, "界a-b界");
    wide.set_template(InputTemplate::parse("XX-XX;_").unwrap())
        .unwrap();
    wide.handle_input(&press(KeySymbol::Left, control));
    assert_eq!(wide.cursor(), "界a-".len());
    assert_eq!(
        wide.handle_input(&press(KeySymbol::Character('w'), control)),
        EditEvent::Changed
    );
    assert_eq!((wide.value(), wide.cursor()), ("  -b界", 0));
}
