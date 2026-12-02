use std::time::Duration;

use termite::{
    Color, EditMode, Editor, InputTemplate, Node, Session, Size, TextStyle, Theme, Widget,
};

const LINE: TextStyle = TextStyle {
    foreground: None,
    background: Some(Color::Indexed(236)),
    bold: None,
};
const BRACKET: TextStyle = TextStyle {
    foreground: None,
    background: Some(Color::Indexed(3)),
    bold: Some(true),
};

fn decorated(mode: EditMode, value: &str) -> Editor {
    let mut editor = Editor::new(mode, value);
    editor
        .set_cursor_decorations(Some(LINE), Some(BRACKET))
        .unwrap();
    editor
}

/// Mount an editor with its caret at `cursor` by retaining the state of a
/// first submission moved there with Left and Right presses.
fn session(editor: Editor, cursor: usize, size: Size) -> Session {
    let mut session = Session::headless(size, Theme::default()).unwrap();
    let mut placed = editor.clone();
    for _ in 0..placed.value().chars().count() {
        placed.handle_input(&termite::InteractionInput::Key {
            key: termite::KeySymbol::Left,
            phase: termite::KeyPhase::Press,
            modifiers: termite::Modifiers::default(),
        });
    }
    for _ in 0..cursor {
        placed.handle_input(&termite::InteractionInput::Key {
            key: termite::KeySymbol::Right,
            phase: termite::KeyPhase::Press,
            modifiers: termite::Modifiers::default(),
        });
    }
    assert_eq!(placed.cursor(), cursor);
    session
        .submit(Node::widget(1, Widget::editor(placed, 2)))
        .unwrap();
    session.focus(1).unwrap();
    session
}

fn background(session: &mut Session, column: u16, row: u16) -> Color {
    session
        .draw()
        .unwrap()
        .cell(column, row)
        .unwrap()
        .style
        .background
}

#[test]
fn scene_rejects_decorations_on_masked_or_template_fields_and_bad_colors() {
    let mut session = Session::headless(Size::new(20, 2), Theme::default()).unwrap();
    termite::document::execute(
        &mut session,
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"cursor_line":{"background":492}}}}"#,
    )
    .unwrap();
    for invalid in [
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"mask":"*","cursor_line":{"background":492}}}}"#,
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","options":{"template":"99","matching_bracket":{"background":259}}}}"#,
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"cursor_line":{"background":3}}}}"#,
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"caret_blink":"yes"}}}"#,
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"cursor_line":{"underline":true}}}}"#,
    ] {
        assert!(
            termite::document::execute(&mut session, invalid).is_err(),
            "{invalid}"
        );
    }
    // A rejected submission leaves the mounted editor in place.
    assert_eq!(session.widget_value(1).unwrap().cursor_line, Some(LINE));
    // A blinking caret alone is allowed on a masked field.
    termite::document::execute(
        &mut session,
        r#"{"op":"submit","root":{"key":1,"kind":"editor","mode":"field","value":"x","options":{"mask":"*","caret_blink":true}}}"#,
    )
    .unwrap();
    assert!(session.widget_value(1).unwrap().caret_blink);
}

#[test]
fn rust_api_rejects_decorations_without_a_plain_editor_and_keeps_previous_styles() {
    let mut masked = Editor::new(EditMode::Field, "secret");
    masked.mask = Some('*');
    assert!(masked.set_cursor_decorations(Some(LINE), None).is_err());
    assert_eq!(masked.cursor_line, None);
    assert!(masked.set_cursor_decorations(None, None).is_ok());

    let mut template = Editor::new(EditMode::Field, "");
    template
        .set_template(InputTemplate::parse("99").unwrap())
        .unwrap();
    assert!(
        template
            .set_cursor_decorations(None, Some(BRACKET))
            .is_err()
    );

    let mut plain = decorated(EditMode::Document, "(x)");
    assert!(plain.set_cursor_decorations(None, None).is_ok());
    assert_eq!((plain.cursor_line, plain.matching_bracket), (None, None));

    // A mask applied after the styles suppresses them when painting.
    let mut late = decorated(EditMode::Field, "(x)");
    late.mask = Some('*');
    let mut session = session(late, 0, Size::new(8, 1));
    assert_eq!(background(&mut session, 2, 0), Color::Default);
    assert_eq!(background(&mut session, 5, 0), Color::Default);
}

#[test]
fn bracket_search_follows_textual_nesting_rules() {
    // A closing bracket that does not close the innermost opening one is skipped.
    let mut skipped = session(decorated(EditMode::Field, "{ ( ] ) }"), 0, Size::new(12, 1));
    assert_eq!(background(&mut skipped, 8, 0), Color::Indexed(3));
    assert_eq!(background(&mut skipped, 6, 0), Color::Indexed(236));
    assert_eq!(background(&mut skipped, 4, 0), Color::Indexed(236));

    // An interleaved pair leaves the opening bracket without a partner.
    let mut interleaved = session(decorated(EditMode::Field, "[(])"), 0, Size::new(8, 1));
    for column in 1..4 {
        assert_eq!(background(&mut interleaved, column, 0), Color::Indexed(236));
    }

    // A closing bracket searches backwards past nested pairs.
    let mut backwards = session(decorated(EditMode::Field, "(a[b]c)"), 6, Size::new(10, 1));
    assert_eq!(background(&mut backwards, 0, 0), Color::Indexed(3));
    assert_eq!(background(&mut backwards, 2, 0), Color::Indexed(236));
}

#[test]
fn caret_blink_toggles_on_the_session_clock_and_restarts_on_focus() {
    let mut editor = decorated(EditMode::Field, "ab");
    editor.caret_blink = true;
    let mut session = session(editor, 1, Size::new(6, 1));
    let caret = Color::Indexed(4);
    assert_eq!(background(&mut session, 1, 0), caret);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(background(&mut session, 1, 0), Color::Indexed(236));
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(background(&mut session, 1, 0), caret);
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(background(&mut session, 1, 0), Color::Indexed(236));
    // Focusing again restarts the blink visible, while an unfocused editor
    // paints no caret.
    let editor = session.widget_value(1).unwrap().clone();
    session
        .submit(Node::column(
            3,
            vec![
                Node::widget(1, Widget::editor(editor, 1)),
                Node::button(2, "Go", 7),
            ],
        ))
        .unwrap();
    session.focus(2).unwrap();
    session.advance_clock(Duration::from_millis(250)).unwrap();
    assert_eq!(background(&mut session, 1, 0), Color::Indexed(236));
    session.focus(1).unwrap();
    assert_eq!(background(&mut session, 1, 0), caret);
    session.set_reduced_motion(true).unwrap();
    session.advance_clock(Duration::from_millis(500)).unwrap();
    assert_eq!(background(&mut session, 1, 0), caret);
}

#[test]
fn decorations_change_no_symbols_or_hit_targets() {
    let value = "fn main {\n  a(b)\n}";
    let plain = Editor::new(EditMode::Document, value);
    let mut styled = decorated(EditMode::Document, value);
    styled.caret_blink = true;
    let size = Size::new(16, 4);
    let mut before = session(plain, 8, size);
    let mut after = session(styled, 8, size);
    after.advance_clock(Duration::from_millis(500)).unwrap();
    let (before, after) = (before.draw().unwrap(), after.draw().unwrap());
    for row in 0..4 {
        for column in 0..16 {
            let (old, new) = (
                before.cell(column, row).unwrap(),
                after.cell(column, row).unwrap(),
            );
            assert_eq!((&old.symbol, old.width), (&new.symbol, new.width));
            assert_eq!(
                before.hit_test(column, row),
                after.hit_test(column, row),
                "{column},{row}"
            );
        }
    }
}
