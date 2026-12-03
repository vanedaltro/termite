use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Color, Error, Event, FocusEvent, InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, Node,
    PointerButton, PointerKind, Rect, ScreenKind, Session, Size, Theme, ViewError, document,
};

fn session() -> Session {
    Session::headless(Size::new(24, 8), Theme::default()).unwrap()
}

/// A focusable row with an action, a focusable column holding a button, a
/// disabled focusable row and a plain row.
fn cards() -> Node {
    Node::column(
        1,
        vec![
            Node::row(10, vec![Node::label(11, "Alpha")])
                .with_activation(77)
                .identified("alpha"),
            Node::column(20, vec![Node::label(21, "Beta"), Node::button(22, "Go", 5)])
                .focusable(true)
                .identified("beta"),
            Node::row(30, vec![Node::label(31, "Gamma")])
                .focusable(true)
                .disabled()
                .identified("gamma"),
            Node::row(40, vec![Node::label(41, "Plain")]),
        ],
    )
}

fn key(session: &mut Session, symbol: KeySymbol, modifiers: Modifiers) -> Event {
    session
        .inject_interaction(InteractionInput::Key {
            key: symbol,
            phase: KeyPhase::Press,
            modifiers,
        })
        .unwrap();
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .outcome
}

fn press(session: &mut Session, symbol: KeySymbol) -> Event {
    key(session, symbol, Modifiers::default())
}

fn back_tab(session: &mut Session) -> Event {
    key(
        session,
        KeySymbol::Tab,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    )
}

fn click(session: &mut Session, column: u16, row: u16) {
    for pointer in [
        PointerKind::Down(PointerButton::Left),
        PointerKind::Up(PointerButton::Left),
    ] {
        session
            .inject_interaction(InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers: Modifiers::default(),
            })
            .unwrap();
        session.poll_interaction(Duration::ZERO).unwrap();
    }
}

fn mouse_session() -> Session {
    let mut session = session();
    session
        .set_headless_input_modes(termite::InputModes {
            mouse: true,
            ..termite::InputModes::default()
        })
        .unwrap();
    session
}

fn focus_events(session: &mut Session) -> Vec<FocusEvent> {
    std::iter::from_fn(|| session.poll_focus_events().unwrap())
        .flatten()
        .collect()
}

#[test]
fn containers_join_the_tab_order_in_tree_order() {
    let mut session = session();
    session.submit(cards()).unwrap();
    // The first focusable component in tree order takes focus on submit.
    assert_eq!(session.focused_key(), Some(10));
    let mut order = Vec::new();
    for _ in 0..4 {
        press(&mut session, KeySymbol::Tab);
        order.push(session.focused_key().unwrap());
    }
    // The disabled row and the plain row are skipped; the button keeps its own stop.
    assert_eq!(order, [20, 22, 10, 20]);
    back_tab(&mut session);
    assert_eq!(session.focused_key(), Some(10));
    back_tab(&mut session);
    assert_eq!(session.focused_key(), Some(22));
}

#[test]
fn focus_accepts_enabled_containers_only() {
    let mut session = session();
    session.submit(cards()).unwrap();
    session.focus(20).unwrap();
    assert_eq!(session.focused_key(), Some(20));
    assert!(matches!(session.focus(30), Err(Error::InvalidFocus(30))));
    assert!(matches!(session.focus(40), Err(Error::InvalidFocus(40))));
    assert!(matches!(session.focus(11), Err(Error::InvalidFocus(11))));
}

#[test]
fn hidden_containers_leave_the_focus_order() {
    let mut session = session();
    session.set_stylesheet("#beta { display: none; }").unwrap();
    session.submit(cards()).unwrap();
    assert!(matches!(session.focus(20), Err(Error::InvalidFocus(20))));
    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(10));
}

#[test]
fn other_node_kinds_reject_container_focus() {
    let mut session = session();
    for node in [
        Node::label(2, "Text").focusable(true),
        Node::label(2, "Text").with_activation(1),
        Node::button(2, "Go", 1).focusable(true),
    ] {
        assert!(matches!(
            session.submit(Node::column(1, vec![node])),
            Err(Error::InvalidView(ViewError::UnsupportedProperty(2)))
        ));
    }
    // Opting out is accepted on any node.
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "Text").focusable(false)],
        ))
        .unwrap();
}

#[test]
fn enter_and_space_activate_the_focused_container() {
    let mut session = session();
    session.submit(cards()).unwrap();
    assert_eq!(press(&mut session, KeySymbol::Enter), Event::Action(77));
    assert_eq!(
        press(&mut session, KeySymbol::Character(' ')),
        Event::Action(77)
    );
    // Without an action the container reports its own key.
    session.focus(20).unwrap();
    assert_eq!(press(&mut session, KeySymbol::Enter), Event::Targeted(20));
    assert_eq!(
        press(&mut session, KeySymbol::Character(' ')),
        Event::Targeted(20)
    );
    // Modified keys and other keys do not activate.
    assert_eq!(
        key(
            &mut session,
            KeySymbol::Enter,
            Modifiers {
                control: true,
                ..Modifiers::default()
            }
        ),
        Event::Updated
    );
    assert_eq!(
        press(&mut session, KeySymbol::Character('x')),
        Event::Updated
    );
    // A focused descendant button keeps its own activation.
    session.focus(22).unwrap();
    assert_eq!(press(&mut session, KeySymbol::Enter), Event::Action(5));
}

#[test]
fn global_bindings_take_precedence_over_activation() {
    let mut session = session();
    session.submit(cards()).unwrap();
    session
        .bind_key(
            termite::BindingScope::Global,
            termite::KeyBinding {
                shortcut: termite::Shortcut {
                    key: KeySymbol::Enter,
                    modifiers: Modifiers::default(),
                },
                action: 9,
                label: "Launch".into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )
        .unwrap();
    assert_eq!(press(&mut session, KeySymbol::Enter), Event::Action(9));
    assert_eq!(
        press(&mut session, KeySymbol::Character(' ')),
        Event::Action(77)
    );
}

#[test]
fn a_press_inside_focuses_the_container_unless_a_descendant_can_focus() {
    let mut session = mouse_session();
    session.submit(cards()).unwrap();
    session.draw().unwrap();
    // Row 1 is "Beta", a label inside column 20.
    click(&mut session, 1, 1);
    assert_eq!(session.focused_key(), Some(20));
    // Row 2 is the button, which keeps its own focus.
    click(&mut session, 1, 2);
    assert_eq!(session.focused_key(), Some(22));
    // The disabled row and the plain row do not take focus.
    click(&mut session, 1, 3);
    click(&mut session, 1, 4);
    assert_eq!(session.focused_key(), Some(22));
    click(&mut session, 1, 0);
    assert_eq!(session.focused_key(), Some(10));
}

#[test]
fn focus_and_blur_notifications_name_the_container() {
    let mut session = session();
    session.submit(cards()).unwrap();
    let generation = |session: &Session, key| session.component(key).unwrap().id;
    focus_events(&mut session);
    session.focus(20).unwrap();
    let (alpha, beta, root) = (
        generation(&session, 10),
        generation(&session, 20),
        generation(&session, 1),
    );
    assert_eq!(
        focus_events(&mut session),
        [
            FocusEvent::Blur { component: alpha },
            FocusEvent::DescendantBlur {
                component: root,
                descendant: alpha,
            },
            FocusEvent::Focus { component: beta },
            FocusEvent::DescendantFocus {
                component: root,
                descendant: beta,
            },
        ]
    );
}

#[test]
fn focus_and_focus_within_styles_apply() {
    let mut session = session();
    session
        .set_stylesheet(
            "#alpha:focus { background: #ff0000; }
             #beta:focus-within { background: #0000ff; }
             #gamma:disabled { background: #00ff00; }
             Column:can-focus { background: #ffff00; }",
        )
        .unwrap();
    session.submit(cards()).unwrap();
    let background = |session: &mut Session, row| {
        session
            .draw()
            .unwrap()
            .cell(10, row)
            .unwrap()
            .style
            .background
    };
    assert_eq!(background(&mut session, 0), Color::Rgb(255, 0, 0));
    assert_eq!(background(&mut session, 1), Color::Rgb(255, 255, 0));
    assert_eq!(background(&mut session, 3), Color::Rgb(0, 255, 0));
    // The disabled row cannot focus, so `:can-focus` does not match it.
    assert_eq!(session.query("Row:can-focus").unwrap(), [10]);
    assert_eq!(session.query(":disabled").unwrap(), [30]);
    session.focus(22).unwrap();
    assert_ne!(background(&mut session, 0), Color::Rgb(255, 0, 0));
    assert_eq!(background(&mut session, 1), Color::Rgb(0, 0, 255));
    assert_eq!(session.query(":focus-within").unwrap(), [1, 20, 22]);
}

fn scrolling_cards() -> Node {
    let rows = (0..8)
        .map(|index| {
            let key = 100 + index * 10;
            Node::row(key, vec![Node::label(key + 1, format!("Card {index}"))]).focusable(true)
        })
        .collect();
    Node::scroll(1, Size::new(20, 8), 0, 0, Node::column(2, rows))
}

#[test]
fn focusing_a_container_scrolls_it_into_view() {
    let mut session = Session::headless(Size::new(20, 3), Theme::default()).unwrap();
    session.submit(scrolling_cards()).unwrap();
    session.draw().unwrap();
    assert_eq!(session.focused_key(), Some(100));
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
    for _ in 0..5 {
        press(&mut session, KeySymbol::Tab);
    }
    assert_eq!(session.focused_key(), Some(150));
    let frame = session.draw().unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 3);
    assert_eq!(frame.cell(0, 2).unwrap().symbol, "C");
    // Shift+Tab back to the first card scrolls back up.
    for _ in 0..5 {
        back_tab(&mut session);
    }
    session.draw().unwrap();
    assert_eq!(session.scroll_state(1).unwrap().y, 0);
}

#[test]
fn modal_screens_scope_container_focus() {
    let mut session = session();
    session.submit(cards()).unwrap();
    session
        .push_screen(
            "confirm",
            ScreenKind::Modal {
                bounds: Rect::new(2, 2, 16, 3),
            },
            Node::column(
                50,
                vec![
                    Node::row(60, vec![Node::label(61, "Yes")]).with_activation(1),
                    Node::row(70, vec![Node::label(71, "No")]).with_activation(2),
                ],
            ),
        )
        .unwrap();
    assert_eq!(session.focused_key(), Some(60));
    let mut order = Vec::new();
    for _ in 0..3 {
        press(&mut session, KeySymbol::Tab);
        order.push(session.focused_key().unwrap());
    }
    assert_eq!(order, [70, 60, 70]);
    assert!(session.focus(20).is_err());
    assert_eq!(press(&mut session, KeySymbol::Enter), Event::Action(2));
    session.pop_screen(None).unwrap();
    // The covered screen restores its remembered focus.
    assert_eq!(session.focused_key(), Some(10));
}

#[test]
fn focusable_containers_are_not_maximized_by_default() {
    let mut session = session();
    session.submit(cards()).unwrap();
    session.focus(20).unwrap();
    assert!(session.maximize(20).is_err());
    // An explicit opt-in still allows it.
    session
        .submit(Node::column(
            1,
            vec![
                Node::row(10, vec![Node::label(11, "Alpha")])
                    .focusable(true)
                    .maximizable(true),
            ],
        ))
        .unwrap();
    assert_eq!(session.maximize(10).unwrap(), 10);
}

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

#[test]
fn scene_nodes_opt_in_with_a_flag_or_options() {
    let mut session = session();
    execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"column","key":1,"children":[
            {"kind":"row","key":10,"focusable":{"action":77},"children":[{"kind":"label","key":11,"text":"Alpha"}]},
            {"kind":"column","key":20,"focusable":true,"children":[{"kind":"label","key":21,"text":"Beta"}]},
            {"kind":"row","key":30,"focusable":{"disabled":true},"children":[]},
            {"kind":"row","key":40,"focusable":false,"children":[]}
        ]}}),
    )
    .unwrap();
    assert_eq!(session.focused_key(), Some(10));
    assert_eq!(press(&mut session, KeySymbol::Enter), Event::Action(77));
    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(20));
    press(&mut session, KeySymbol::Tab);
    assert_eq!(session.focused_key(), Some(10));
    assert_eq!(press_space_on(&mut session, 20), Event::Targeted(20));

    let rejected = |result: Result<Value, document::DocumentError>| {
        matches!(
            result,
            Err(document::DocumentError::Runtime(Error::InvalidView(
                ViewError::UnsupportedProperty(2)
            )))
        )
    };
    assert!(rejected(execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"column","key":1,"children":[
            {"kind":"label","key":2,"text":"x","focusable":true}
        ]}}),
    )));
    assert!(rejected(execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"column","key":1,"children":[
            {"kind":"button","key":2,"text":"x","action":3,"focusable":{"action":4}}
        ]}}),
    )));
    // Unknown option fields and wrong types are syntax errors.
    for focusable in [json!({"activate": 1}), json!("yes"), json!({"action": -1})] {
        assert!(
            execute(
                &mut session,
                json!({"op":"submit","root":{"kind":"row","key":1,"focusable":focusable,"children":[]}}),
            )
            .is_err()
        );
    }
    // The rejected submissions left the open view mounted.
    assert_eq!(session.focused_key(), Some(20));
}

fn press_space_on(session: &mut Session, key: Key) -> Event {
    session.focus(key).unwrap();
    press(session, KeySymbol::Character(' '))
}
