use std::{num::NonZeroU16, time::Duration};

use serde_json::{Value, json};
use termite::{
    BindingScope, Color, EditEvent, EditMode, Editor, Event, FieldCompletion, FieldInputType,
    FieldRestriction, FieldSuggestionMenu, FieldSuggestionMenuState, InputModes, InputTemplate,
    InteractionInput, KeyBinding, KeyPhase, KeySymbol, Modifiers, Node, PointerButton, PointerKind,
    Session, Shortcut, Size, Theme, ValidationTrigger, Widget, WidgetOutcome, document,
};

const FRUIT: [&str; 6] = ["apple", "apricot", "avocado", "banana", "apex", "apple"];

fn press(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn pointer(column: u16, row: u16, pointer: PointerKind) -> InteractionInput {
    InteractionInput::Pointer {
        column,
        row,
        pointer,
        modifiers: Modifiers::default(),
    }
}

fn route(session: &mut Session, input: InteractionInput) -> Event {
    assert!(session.inject_interaction(input).unwrap());
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .outcome
}

fn type_text(session: &mut Session, text: &str) {
    for character in text.chars() {
        route(session, press(KeySymbol::Character(character)));
    }
}

fn menu_field(value: &str) -> Editor {
    let mut editor = Editor::new(EditMode::Field, value);
    editor.set_suggestions(FRUIT.iter().map(|name| (*name).to_owned()).collect());
    editor
        .set_suggestion_menu(Some(FieldSuggestionMenu::new()))
        .unwrap();
    editor
}

fn scene(editor: Editor) -> Node {
    Node::column(
        100,
        vec![
            Node::widget(1, Widget::editor(editor, 1)).with_id("field"),
            Node::label(2, "Below"),
            Node::button(3, "Next", 30),
        ],
    )
}

fn session(editor: Editor, size: Size) -> Session {
    let mut session = Session::headless(size, Theme::default()).unwrap();
    session.set_headless_input_modes(InputModes::ALL).unwrap();
    session.submit(scene(editor)).unwrap();
    session.focus(1).unwrap();
    session
}

fn row(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn menu(session: &mut Session) -> FieldSuggestionMenuState {
    session.field_suggestion_menu(1).unwrap().unwrap()
}

fn drain(session: &mut Session) -> Vec<WidgetOutcome> {
    std::iter::from_fn(|| session.poll_widget().unwrap())
        .map(|event| event.outcome)
        .collect()
}

#[test]
fn rejected_configurations_leave_the_editor_unchanged() {
    let mut document_editor = Editor::new(EditMode::Document, "a");
    assert!(
        document_editor
            .set_suggestion_menu(Some(FieldSuggestionMenu::new()))
            .is_err()
    );
    assert_eq!(document_editor.suggestion_menu(), None);

    let mut masked = Editor::new(EditMode::Field, "a");
    masked.mask = Some('*');
    assert!(
        masked
            .set_suggestion_menu(Some(FieldSuggestionMenu::new()))
            .is_err()
    );

    let mut templated = Editor::new(EditMode::Field, "12");
    templated
        .set_template(InputTemplate::parse("99-99").unwrap())
        .unwrap();
    assert!(
        templated
            .set_suggestion_menu(Some(FieldSuggestionMenu::new()))
            .is_err()
    );

    let mut field = menu_field("a");
    assert!(
        field
            .set_template(InputTemplate::parse("99").unwrap())
            .is_err()
    );
    let rows = FieldSuggestionMenu::new().rows(NonZeroU16::new(2).unwrap());
    field.set_suggestion_menu(Some(rows)).unwrap();
    assert_eq!(field.suggestion_menu(), Some(rows));
    field.set_suggestion_menu(None).unwrap();
    assert_eq!(field.suggestion_menu(), None);

    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    let submit = |session: &mut Session, options: Value| {
        document::execute(
            session,
            &json!({
                "op": "submit",
                "root": {"kind": "editor", "mode": "field", "key": 1, "value": "ab", "options": options}
            })
            .to_string(),
        )
    };
    submit(&mut session, json!({"suggestion_menu": {"rows": 3}})).unwrap();
    assert!(submit(&mut session, json!({"mask": "*", "suggestion_menu": true})).is_err());
    assert!(
        submit(
            &mut session,
            json!({"template": "99", "suggestion_menu": true})
        )
        .is_err()
    );
    assert!(submit(&mut session, json!({"suggestion_menu": {"rows": 0}})).is_err());
    assert!(submit(&mut session, json!({"suggestion_menu": {"height": 2}})).is_err());
    assert_eq!(
        session
            .widget_value(1)
            .unwrap()
            .suggestion_menu()
            .map(|menu| menu.rows.get()),
        Some(3)
    );
    submit(&mut session, json!({"suggestion_menu": false})).unwrap();
    assert_eq!(session.widget_value(1).unwrap().suggestion_menu(), None);
}

#[test]
fn typing_opens_a_filtered_menu_and_enter_accepts_like_typing() {
    let mut editor = menu_field("");
    editor
        .set_validation_triggers(vec![ValidationTrigger::Changed])
        .unwrap();
    let mut session = session(editor, Size::new(16, 6));
    // Focus alone keeps the menu closed.
    assert!(!menu(&mut session).open);
    assert_eq!(row(&mut session, 1), "Below");

    type_text(&mut session, "ap");
    drain(&mut session);
    let state = menu(&mut session);
    assert!(state.open);
    assert_eq!(state.highlighted, Some(0));
    assert_eq!(state.candidates, ["apple", "apricot", "apex"]);
    let bounds = session.select_menu_bounds(1).unwrap().unwrap();
    assert_eq!(
        (bounds.x, bounds.y, bounds.width, bounds.height),
        (0, 1, 16, 3)
    );
    assert_eq!(row(&mut session, 1), " apple");
    assert_eq!(row(&mut session, 2), " apricot");
    assert_eq!(row(&mut session, 3), " apex");
    let frame = session.draw().unwrap();
    let highlighted = frame.cell(1, 1).unwrap().style();
    assert_eq!(
        (highlighted.foreground, highlighted.bold),
        (Color::BrightCyan, true)
    );
    assert!(!frame.cell(1, 2).unwrap().style().bold);

    // Typing filters and resets the highlight.
    route(&mut session, press(KeySymbol::Down));
    assert_eq!(menu(&mut session).highlighted, Some(1));
    type_text(&mut session, "r");
    drain(&mut session);
    let state = menu(&mut session);
    assert_eq!(
        (state.candidates.as_slice(), state.highlighted),
        (&["apricot".to_owned()][..], Some(0))
    );
    route(&mut session, press(KeySymbol::Backspace));
    drain(&mut session);

    route(&mut session, press(KeySymbol::Down));
    route(&mut session, press(KeySymbol::Down));
    route(&mut session, press(KeySymbol::Down));
    assert_eq!(menu(&mut session).highlighted, Some(2));
    route(&mut session, press(KeySymbol::Up));
    assert_eq!(route(&mut session, press(KeySymbol::Enter)), Event::Updated);
    let editor = session.widget_value(1).unwrap();
    assert_eq!((editor.value(), editor.cursor()), ("apricot", 7));
    let outcomes = drain(&mut session);
    assert_eq!(
        outcomes[0],
        WidgetOutcome::Edit {
            event: EditEvent::Changed
        }
    );
    assert!(matches!(
        outcomes[1],
        WidgetOutcome::FieldValidation {
            trigger: ValidationTrigger::Changed,
            valid: true,
            ..
        }
    ));
    assert_eq!(outcomes.len(), 2);
    let state = menu(&mut session);
    assert!(!state.open);
    assert_eq!(state.highlighted, None);
    assert_eq!(row(&mut session, 1), "Below");
    // Enter on a closed menu submits the field as usual.
    route(&mut session, press(KeySymbol::Enter));
    assert_eq!(
        drain(&mut session)[0],
        WidgetOutcome::Edit {
            event: EditEvent::Submitted("apricot".into())
        }
    );
}

#[test]
fn escape_and_tab_win_over_shortcuts_only_while_open() {
    let mut session = session(menu_field(""), Size::new(16, 6));
    for (key, action) in [(KeySymbol::Escape, 70), (KeySymbol::Tab, 71)] {
        session
            .bind_key(
                BindingScope::Global,
                KeyBinding {
                    shortcut: Shortcut {
                        key,
                        modifiers: Modifiers::default(),
                    },
                    action,
                    label: "Bound".into(),
                    priority: 0,
                    repeat: false,
                    id: None,
                },
            )
            .unwrap();
    }
    type_text(&mut session, "av");
    assert!(menu(&mut session).open);
    assert_eq!(
        route(&mut session, press(KeySymbol::Escape)),
        Event::Updated
    );
    assert!(!menu(&mut session).open);
    assert_eq!(session.widget_value(1).unwrap().value(), "av");
    assert_eq!(
        route(&mut session, press(KeySymbol::Escape)),
        Event::Action(70)
    );

    // Down reopens a closed menu that has candidates; Tab accepts.
    route(&mut session, press(KeySymbol::Down));
    assert!(menu(&mut session).open);
    drain(&mut session);
    assert_eq!(route(&mut session, press(KeySymbol::Tab)), Event::Updated);
    assert_eq!(session.widget_value(1).unwrap().value(), "avocado");
    assert_eq!(
        drain(&mut session),
        [WidgetOutcome::Edit {
            event: EditEvent::Changed
        }]
    );
    assert_eq!(session.focused_key(), Some(1));
    // Nothing left to complete, so Down and Tab keep their usual meaning.
    assert!(menu(&mut session).candidates.is_empty());
    assert_eq!(
        route(&mut session, press(KeySymbol::Tab)),
        Event::Action(71)
    );

    // Clearing the field closes the menu; Down then lists every suggestion.
    session.focus(1).unwrap();
    for _ in 0..7 {
        route(&mut session, press(KeySymbol::Backspace));
    }
    assert!(!menu(&mut session).open);
    route(&mut session, press(KeySymbol::Down));
    let state = menu(&mut session);
    assert!(state.open);
    assert_eq!(
        state.candidates,
        ["apple", "apricot", "avocado", "banana", "apex"]
    );
}

#[test]
fn provider_results_lead_the_candidates_and_late_results_open_the_menu() {
    let mut editor = Editor::new(EditMode::Field, "");
    editor.set_suggestions(vec!["Station".into(), "Stream".into()]);
    editor
        .set_completion(Some(FieldCompletion {
            case_sensitive: false,
            ..FieldCompletion::new(5)
        }))
        .unwrap();
    editor
        .set_suggestion_menu(Some(FieldSuggestionMenu::new()))
        .unwrap();
    let mut session = session(editor, Size::new(16, 6));
    type_text(&mut session, "x");
    // No static suggestion matches yet and the provider is pending.
    assert!(!menu(&mut session).open);
    let request = session.begin_field_completion(1).unwrap().unwrap();
    assert!(
        session
            .finish_field_completion(1, request.ticket, Some("X-Trace".into()))
            .unwrap()
    );
    let state = menu(&mut session);
    assert!(state.open);
    assert_eq!(state.candidates, ["X-Trace"]);
    assert_eq!(row(&mut session, 0), "x-Trace");
    assert_eq!(row(&mut session, 1), " X-Trace");

    route(&mut session, press(KeySymbol::Backspace));
    type_text(&mut session, "St");
    let request = session.begin_field_completion(1).unwrap().unwrap();
    session
        .finish_field_completion(1, request.ticket, Some("Stream".into()))
        .unwrap();
    // The provider's result comes first and is not repeated.
    assert_eq!(menu(&mut session).candidates, ["Stream", "Station"]);
}

#[test]
fn pointer_rows_accept_scroll_and_clicks_elsewhere_close() {
    let rows = FieldSuggestionMenu::new().rows(NonZeroU16::new(2).unwrap());
    let mut editor = menu_field("");
    editor.set_suggestion_menu(Some(rows)).unwrap();
    let mut session = session(editor, Size::new(16, 6));
    type_text(&mut session, "ap");
    assert_eq!(menu(&mut session).candidates.len(), 3);
    assert_eq!(row(&mut session, 1), " apple");
    assert_eq!(row(&mut session, 2), " apricot");

    // The highlight scrolls the rows to stay visible.
    route(&mut session, press(KeySymbol::Down));
    route(&mut session, press(KeySymbol::Down));
    let state = menu(&mut session);
    assert_eq!((state.highlighted, state.scroll), (Some(2), 1));
    assert_eq!(row(&mut session, 2), " apex");
    route(
        &mut session,
        pointer(3, 1, PointerKind::Wheel { x: 0, y: -1 }),
    );
    assert_eq!(menu(&mut session).scroll, 0);

    // Rows show a pointer shape; the field keeps the text shape.
    route(&mut session, pointer(3, 2, PointerKind::Move));
    assert_eq!(session.pointer_shape().unwrap(), Some("pointer"));
    route(&mut session, pointer(3, 0, PointerKind::Move));
    assert_eq!(session.pointer_shape().unwrap(), Some("text"));

    // Clicking the field keeps the menu; clicking a row accepts it.
    route(
        &mut session,
        pointer(1, 0, PointerKind::Down(PointerButton::Left)),
    );
    route(
        &mut session,
        pointer(1, 0, PointerKind::Up(PointerButton::Left)),
    );
    assert_eq!(session.widget_value(1).unwrap().cursor(), 1);
    assert!(menu(&mut session).open);
    drain(&mut session);
    route(
        &mut session,
        pointer(5, 2, PointerKind::Down(PointerButton::Left)),
    );
    route(
        &mut session,
        pointer(5, 2, PointerKind::Up(PointerButton::Left)),
    );
    let editor = session.widget_value(1).unwrap();
    assert_eq!((editor.value(), editor.cursor()), ("apricot", 7));
    assert_eq!(
        drain(&mut session),
        [WidgetOutcome::Edit {
            event: EditEvent::Changed
        }]
    );
    assert!(!menu(&mut session).open);

    // A press anywhere else closes the menu without changing the value.
    route(&mut session, press(KeySymbol::Backspace));
    assert!(menu(&mut session).open);
    route(
        &mut session,
        pointer(12, 5, PointerKind::Down(PointerButton::Left)),
    );
    route(
        &mut session,
        pointer(12, 5, PointerKind::Up(PointerButton::Left)),
    );
    assert!(!menu(&mut session).open);
    assert_eq!(session.widget_value(1).unwrap().value(), "aprico");

    // Blur closes the menu.
    route(&mut session, press(KeySymbol::Down));
    assert!(menu(&mut session).open);
    session.focus(3).unwrap();
    assert!(!menu(&mut session).open);
    session.focus(1).unwrap();
    assert!(!menu(&mut session).open);
}

#[test]
fn the_menu_opens_above_a_field_near_the_bottom_edge() {
    let mut session = Session::headless(Size::new(12, 5), Theme::default()).unwrap();
    session
        .submit(Node::column(
            100,
            vec![
                Node::label(2, "Top"),
                Node::label(4, "Mid"),
                Node::label(5, "Low"),
                Node::widget(1, Widget::editor(menu_field(""), 1)),
            ],
        ))
        .unwrap();
    session.focus(1).unwrap();
    type_text(&mut session, "ap");
    let bounds = session.select_menu_bounds(1).unwrap().unwrap();
    assert_eq!((bounds.y, bounds.height), (0, 3));
    assert_eq!(row(&mut session, 0), " apple");
    assert_eq!(row(&mut session, 2), " apex");
    assert_eq!(row(&mut session, 3), "ap");
}

#[test]
fn restricted_candidates_report_and_keep_the_menu() {
    let mut editor = Editor::new(EditMode::Field, "");
    editor.set_suggestions(vec!["12".into(), "1x".into()]);
    editor
        .set_restriction(Some(FieldRestriction {
            input_type: FieldInputType::Integer,
            ..FieldRestriction::new()
        }))
        .unwrap();
    editor
        .set_suggestion_menu(Some(FieldSuggestionMenu::new()))
        .unwrap();
    let mut session = session(editor, Size::new(12, 5));
    type_text(&mut session, "1");
    drain(&mut session);
    route(&mut session, press(KeySymbol::Down));
    route(&mut session, press(KeySymbol::Enter));
    assert_eq!(session.widget_value(1).unwrap().value(), "1");
    assert_eq!(
        drain(&mut session),
        [WidgetOutcome::Edit {
            event: EditEvent::Restricted
        }]
    );
    let state = menu(&mut session);
    assert!(state.open);
    assert_eq!(state.highlighted, Some(1));
    route(
        &mut session,
        pointer(2, 2, PointerKind::Down(PointerButton::Left)),
    );
    assert_eq!(
        drain(&mut session),
        [WidgetOutcome::Edit {
            event: EditEvent::Restricted
        }]
    );
    route(
        &mut session,
        pointer(2, 1, PointerKind::Down(PointerButton::Left)),
    );
    assert_eq!(session.widget_value(1).unwrap().value(), "12");
}

#[test]
fn masked_and_read_only_fields_never_show_the_menu() {
    let mut session = session(menu_field(""), Size::new(12, 5));
    type_text(&mut session, "a");
    assert!(menu(&mut session).open);
    let mut masked = menu_field("a");
    masked.mask = Some('*');
    session.submit(scene(masked)).unwrap();
    session.focus(1).unwrap();
    type_text(&mut session, "p");
    route(&mut session, press(KeySymbol::Down));
    assert!(!menu(&mut session).open);
    assert_eq!(row(&mut session, 1), "Below");

    let mut read_only = menu_field("a");
    read_only.read_only = true;
    session.submit(scene(read_only)).unwrap();
    session.focus(1).unwrap();
    route(&mut session, press(KeySymbol::Down));
    assert!(!menu(&mut session).open);
}

#[test]
fn stylesheet_parts_paint_rows_and_the_highlight() {
    let mut session = session(menu_field(""), Size::new(12, 5));
    session
        .set_stylesheet(
            "#field { suggestion-menu-background: #102030; suggestion-menu-color: #a0b0c0; \
             suggestion-menu-highlight-background: #403060; suggestion-menu-highlight-style: not bold; }",
        )
        .unwrap();
    type_text(&mut session, "ap");
    let frame = session.draw().unwrap();
    let highlighted = frame.cell(0, 1).unwrap().style();
    assert_eq!(highlighted.background, Color::Rgb(64, 48, 96));
    assert_eq!(highlighted.foreground, Color::BrightCyan);
    assert!(!highlighted.bold);
    let plain = frame.cell(11, 2).unwrap().style();
    assert_eq!(
        (plain.foreground, plain.background),
        (Color::Rgb(160, 176, 192), Color::Rgb(16, 32, 48))
    );
}

#[test]
fn widget_state_reports_the_menu() {
    let mut session = session(menu_field(""), Size::new(12, 5));
    type_text(&mut session, "ap");
    let state = document::execute(
        &mut session,
        &json!({"op": "widget_state", "key": 1}).to_string(),
    )
    .unwrap();
    assert_eq!(
        state["suggestion_menu"],
        json!({
            "open": true, "highlighted": 0, "scroll": 0,
            "candidates": ["apple", "apricot", "apex"],
            "bounds": {"x": 0, "y": 1, "width": 12, "height": 3},
        })
    );
}
