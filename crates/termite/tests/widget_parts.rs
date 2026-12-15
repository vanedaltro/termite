use termite::{
    Color, EditMode, Editor, Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node,
    Session, Size, Theme, Underline, Widget, document,
};

fn press(editor: &mut Editor, key: KeySymbol) {
    editor.handle_input(&InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    });
}

/// Mount a fresh unfocused editor below a button so no caret paints over it.
fn mount(session: &mut Session, editor: Editor) {
    // A new key each time keeps the mounted editor from retaining an older cursor.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(10);
    let key = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    session
        .submit(Node::column(
            1,
            vec![
                Node::button(2, "Go", 1),
                Node::widget(key, Widget::editor(editor, 3)).with_id("doc"),
            ],
        ))
        .unwrap();
    assert_eq!(session.focused_key(), Some(2));
}

fn background(session: &mut Session, column: u16, row: u16) -> Color {
    session
        .draw()
        .unwrap()
        .cell(column, row)
        .unwrap()
        .style()
        .background
}

#[test]
fn part_declarations_reject_translucent_automatic_and_unknown_values() {
    let mut session = Session::headless(Size::new(10, 4), Theme::default()).unwrap();
    mount(&mut session, Editor::new(EditMode::Document, "f(a)\nb"));
    session
        .set_stylesheet("#doc { cursor-line-background: #00ff00; }")
        .unwrap();
    let before = session.draw().unwrap();
    for css in [
        "#doc { cursor-line-background: #00ff00 50%; }",
        "#doc { caret-color: auto; }",
        "#doc { caret-color: auto 80%; }",
        "#doc { bracket-match-style: wobble; }",
        "#doc { gutter-colour: red; }",
        "#doc { indicator-selected-shade: red; }",
        "#doc { option-highlight-background: var(--accent) 40%; }",
        "#doc { placeholder-style: bold not; }",
    ] {
        assert!(
            matches!(session.set_stylesheet(css), Err(Error::InvalidStyle(_))),
            "{css}"
        );
        assert_eq!(session.draw().unwrap(), before, "{css}");
    }
    assert_eq!(background(&mut session, 9, 2), Color::Rgb(0, 255, 0));
}

#[test]
fn bracket_matching_pairs_nested_brackets_in_both_directions() {
    let blue = Color::Rgb(0, 0, 255);
    let mut session = Session::headless(Size::new(10, 4), Theme::default()).unwrap();
    session
        .set_stylesheet("#doc { bracket-match-color: #0000ff; bracket-match-style: underline; }")
        .unwrap();
    let mut editor = Editor::new(EditMode::Document, "{[()]}x");
    press(&mut editor, KeySymbol::Home);
    mount(&mut session, editor.clone());
    let frame = session.draw().unwrap();
    let painted: Vec<_> = (0..7)
        .filter(|&column| frame.cell(column, 1).unwrap().style().foreground == blue)
        .collect();
    assert_eq!(painted, [0, 5]);
    assert_eq!(
        frame.text_attributes(5, 1).unwrap().underline,
        Underline::Single
    );

    // A closing bracket searches backward past the nested pairs.
    press(&mut editor, KeySymbol::End);
    press(&mut editor, KeySymbol::Left);
    press(&mut editor, KeySymbol::Left);
    press(&mut editor, KeySymbol::Left);
    assert_eq!(editor.cursor(), 4);
    mount(&mut session, editor.clone());
    let frame = session.draw().unwrap();
    let painted: Vec<_> = (0..7)
        .filter(|&column| frame.cell(column, 1).unwrap().style().foreground == blue)
        .collect();
    assert_eq!(painted, [1, 4]);

    // Unmatched brackets and plain characters leave every cell unstyled.
    for (value, moves) in [("(()", 0), ("a)", 1), ("{[()]}x", 6)] {
        let mut editor = Editor::new(EditMode::Document, value);
        press(&mut editor, KeySymbol::Home);
        for _ in 0..moves {
            press(&mut editor, KeySymbol::Right);
        }
        mount(&mut session, editor);
        let frame = session.draw().unwrap();
        assert!(
            (0..10).all(|column| frame.cell(column, 1).unwrap().style().foreground != blue),
            "{value}"
        );
    }

    // Fields match brackets like documents, but a masked field never reveals them.
    let mut field = Editor::new(EditMode::Field, "(a)");
    press(&mut field, KeySymbol::Home);
    mount(&mut session, field.clone());
    let frame = session.draw().unwrap();
    let painted: Vec<_> = (0..3)
        .filter(|&column| frame.cell(column, 1).unwrap().style().foreground == blue)
        .collect();
    assert_eq!(painted, [0, 2]);
    field.mask = Some('*');
    mount(&mut session, field);
    let frame = session.draw().unwrap();
    assert!((0..3).all(|column| frame.cell(column, 1).unwrap().style().foreground != blue));
}

#[test]
fn cursor_line_fills_tabbed_rows_and_follows_tokens() {
    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    session
        .set_color_token("line", Color::Rgb(0, 128, 0))
        .unwrap();
    session
        .set_stylesheet(
            "#doc { cursor-line-background: var(--line); gutter-color: #ff0000; gutter-background: #000080; }",
        )
        .unwrap();
    let mut editor = Editor::new(EditMode::Document, "a\tb\nc");
    editor.line_numbers = true;
    press(&mut editor, KeySymbol::Up);
    mount(&mut session, editor);
    let frame = session.draw().unwrap();
    assert_eq!(
        (0..12)
            .map(|column| frame.cell(column, 1).unwrap().symbol())
            .collect::<String>(),
        "1 │ a   b   "
    );
    // The gutter keeps its own background over the cursor line; the tab
    // padding and the cells past the text take the cursor-line fill.
    assert_eq!(
        frame.cell(0, 1).unwrap().style().foreground,
        Color::Rgb(255, 0, 0)
    );
    assert_eq!(
        frame.cell(0, 1).unwrap().style().background,
        Color::Rgb(0, 0, 128)
    );
    for column in [4, 5, 8, 11] {
        assert_eq!(
            frame.cell(column, 1).unwrap().style().background,
            Color::Rgb(0, 128, 0),
            "{column}"
        );
    }
    assert_eq!(frame.cell(4, 2).unwrap().style().background, Color::Default);

    session
        .set_color_token("line", Color::Rgb(0, 0, 255))
        .unwrap();
    assert_eq!(background(&mut session, 11, 1), Color::Rgb(0, 0, 255));

    // A field takes the cursor line too, but a masked one does not.
    let mut field = Editor::new(EditMode::Field, "abc");
    mount(&mut session, field.clone());
    assert_eq!(background(&mut session, 11, 1), Color::Rgb(0, 0, 255));
    field.mask = Some('*');
    mount(&mut session, field);
    assert_eq!(background(&mut session, 11, 1), Color::Default);
}

#[test]
fn toggle_parts_style_indicators_without_moving_the_label() {
    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    let submit = r#"{"op":"submit","root":{"kind":"column","key":1,"children":[{"kind":"choice","key":2,"id":"check","control":"checkbox","button_first":false,"items":[{"key":11,"label":"Opt"}],"selected":[11]},{"kind":"choice","key":3,"id":"switch","control":"switch","items":[{"key":12,"label":"Dark"}]}]}}"#;
    document::execute(&mut session, submit).unwrap();
    let plain = session.draw().unwrap();
    session
        .set_stylesheet(
            "#check, #switch { indicator-color: #ff0000; indicator-selected-color: #00ff00; }",
        )
        .unwrap();
    let styled = session.draw().unwrap();
    for row in 0..2 {
        for column in 0..12 {
            assert_eq!(
                plain.cell(column, row).unwrap().symbol(),
                styled.cell(column, row).unwrap().symbol()
            );
        }
    }
    // "Opt [x]" places the selected indicator after the label.
    assert_eq!(styled.cell(0, 0).unwrap().symbol(), "O");
    assert_eq!(
        styled.cell(4, 0).unwrap().style().foreground,
        Color::Rgb(0, 255, 0)
    );
    assert_ne!(
        styled.cell(2, 0).unwrap().style().foreground,
        Color::Rgb(0, 255, 0)
    );
    // "off Dark" keeps the unselected indicator color first.
    assert_eq!(styled.cell(0, 1).unwrap().symbol(), "o");
    assert_eq!(
        styled.cell(0, 1).unwrap().style().foreground,
        Color::Rgb(255, 0, 0)
    );
    assert_ne!(
        styled.cell(4, 1).unwrap().style().foreground,
        Color::Rgb(255, 0, 0)
    );

    // Removing every part declaration restores the plain frame.
    session.set_stylesheet("").unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}
