use std::time::Duration;

use termite::{
    BindingAvailability, BindingRegistration, BindingScope, Error, Event, InteractionInput,
    KeyBinding, KeyPhase, KeySymbol, Keymap, Modifiers, Node, RichText, Session, Shortcut, Size,
    Theme,
};

fn view(with_editor: bool) -> Node {
    let mut children = vec![Node::button(3, "Other", 3)];
    if with_editor {
        children.insert(0, Node::button(2, "Edit", 2));
    }
    Node::column(1, children)
}

fn setup() -> Session {
    let mut session = Session::headless(Size::new(32, 10), Theme::default()).unwrap();
    session.submit(view(true)).unwrap();
    session.focus(2).unwrap();
    session
}

fn shortcut(character: char) -> Shortcut {
    Shortcut {
        key: KeySymbol::Character(character),
        modifiers: Modifiers::default(),
    }
}

fn binding(character: char, action: u64, label: &str) -> KeyBinding {
    KeyBinding::new(shortcut(character), action, label)
}

fn press(session: &mut Session, character: char) -> Event {
    assert!(
        session
            .inject_interaction(InteractionInput::Key {
                key: KeySymbol::Character(character),
                modifiers: Modifiers::default(),
                phase: KeyPhase::Press,
            })
            .unwrap()
    );
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .unwrap()
        .outcome
}

#[test]
fn invalid_presentation_and_unknown_owners_are_rejected() {
    let mut session = setup();
    for registration in [
        BindingRegistration::new(binding('a', 1, "A")).display("  "),
        BindingRegistration::new(binding('a', 1, "A")).display("a\nb"),
        BindingRegistration::new(binding('a', 1, "A")).tooltip("tip\u{7}"),
        BindingRegistration::new(binding('a', 1, "A")).description(RichText::plain("x\ty")),
    ] {
        assert!(matches!(
            session.register_binding(BindingScope::Global, registration),
            Err(Error::InvalidCommand)
        ));
    }
    assert!(
        session
            .register_binding(
                BindingScope::Component(99),
                BindingRegistration::new(binding('a', 1, "A")),
            )
            .is_err()
    );
    for heading in ["", "   ", "Edit\nor"] {
        assert!(matches!(
            session.set_binding_heading(BindingScope::Global, Some(heading.into())),
            Err(Error::InvalidCommand)
        ));
    }
    assert!(matches!(
        session.set_binding_availability(
            BindingScope::Global,
            &shortcut('z'),
            BindingAvailability::Hidden,
        ),
        Err(Error::InvalidCommand)
    ));
    assert!(session.binding_table().unwrap().is_empty());
}

#[test]
fn availability_updates_keep_presentation_order_and_fall_through() {
    let mut session = setup();
    session
        .register_binding(
            BindingScope::Component(2),
            BindingRegistration::new(binding('k', 10, "Keep"))
                .display("K")
                .tooltip("tip"),
        )
        .unwrap();
    session
        .bind_key(BindingScope::Global, binding('g', 20, "Go"))
        .unwrap();
    session
        .bind_key(BindingScope::Global, binding('k', 30, "App keep"))
        .unwrap();
    assert_eq!(press(&mut session, 'k'), Event::Action(10));

    session
        .set_binding_availability(
            BindingScope::Component(2),
            &shortcut('k'),
            BindingAvailability::Listed,
        )
        .unwrap();
    assert_eq!(press(&mut session, 'k'), Event::Action(30));
    let table = session.binding_table().unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table[0].rows[0].keys, ["K"]);
    assert_eq!(table[0].rows[0].tooltip.as_deref(), Some("tip"));
    assert!(!table[0].rows[0].available);
    assert_eq!(session.key_hints().unwrap()[0].action, 10);

    session
        .set_binding_availability(
            BindingScope::Component(2),
            &shortcut('k'),
            BindingAvailability::Hidden,
        )
        .unwrap();
    assert_eq!(press(&mut session, 'k'), Event::Action(30));
    let hints: Vec<_> = session
        .key_hints()
        .unwrap()
        .into_iter()
        .map(|binding| binding.action)
        .collect();
    assert_eq!(hints, [30, 20]);

    session
        .set_binding_availability(
            BindingScope::Component(2),
            &shortcut('k'),
            BindingAvailability::Enabled,
        )
        .unwrap();
    let table = session.binding_table().unwrap();
    assert_eq!(table[0].rows[0].action, 10);
    assert_eq!(table[0].rows[0].keys, ["K"]);
    assert!(table[0].rows[0].available);
    assert_eq!(press(&mut session, 'k'), Event::Action(10));
}

#[test]
fn component_headings_and_metadata_end_with_their_mount() {
    let mut session = setup();
    session
        .set_binding_heading(BindingScope::Component(2), Some("Editor".into()))
        .unwrap();
    session
        .register_binding(
            BindingScope::Component(2),
            BindingRegistration::new(binding('e', 10, "Edit")).display("E"),
        )
        .unwrap();
    session
        .register_binding(
            BindingScope::Global,
            BindingRegistration::new(binding('s', 11, "Save")).system(true),
        )
        .unwrap();
    let table = session.binding_table().unwrap();
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].heading.as_deref(), Some("Editor"));

    session.submit(view(false)).unwrap();
    session.submit(view(true)).unwrap();
    session.focus(2).unwrap();
    assert!(session.binding_table().unwrap().is_empty());
    session
        .bind_key(BindingScope::Component(2), binding('e', 10, "Edit"))
        .unwrap();
    let table = session.binding_table().unwrap();
    assert_eq!(table[0].heading, None);
    assert_eq!(table[0].rows[0].keys, ["e"]);
    assert_eq!(press(&mut session, 's'), Event::Action(11));
}

#[test]
fn screen_headings_and_metadata_end_with_their_screen() {
    let mut session = setup();
    let dialog = || Node::column(10, vec![Node::button(11, "Dialog", 11)]);
    session
        .push_screen("dialog", termite::ScreenKind::Screen, dialog())
        .unwrap();
    session
        .set_binding_heading(BindingScope::Screen, Some("Dialog".into()))
        .unwrap();
    session
        .register_binding(
            BindingScope::Screen,
            BindingRegistration::new(binding('d', 20, "Dismiss")).display("D"),
        )
        .unwrap();
    let table = session.binding_table().unwrap();
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].heading.as_deref(), Some("Dialog"));
    assert_eq!(table[0].rows[0].keys, ["D"]);
    assert_eq!(press(&mut session, 'd'), Event::Action(20));

    session.pop_screen(None).unwrap();
    assert!(session.binding_table().unwrap().is_empty());
    assert!(session.key_hints().unwrap().is_empty());

    session
        .push_screen("dialog", termite::ScreenKind::Screen, dialog())
        .unwrap();
    assert!(session.binding_table().unwrap().is_empty());
    session
        .bind_key(BindingScope::Screen, binding('d', 20, "Dismiss"))
        .unwrap();
    let table = session.binding_table().unwrap();
    assert_eq!(table[0].heading, None);
    assert_eq!(table[0].rows[0].keys, ["d"]);
}

#[test]
fn keymap_chords_reach_binding_tables_and_availability() {
    let mut session = setup();
    session
        .register_binding(
            BindingScope::Global,
            BindingRegistration::new(binding('s', 40, "Save").with_id("save")).tooltip("tip"),
        )
        .unwrap();
    session
        .set_keymap(Keymap::new().with_entry("save", [shortcut('w'), shortcut('x')]))
        .unwrap();
    let table = session.binding_table().unwrap();
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].rows.len(), 1);
    assert_eq!(table[0].rows[0].keys, vec!["w".to_owned(), "x".to_owned()]);
    assert_eq!(table[0].rows[0].tooltip.as_deref(), Some("tip"));
    assert_eq!(press(&mut session, 'x'), Event::Action(40));

    // Availability addresses the declared chord and follows the remapped ones.
    session
        .set_binding_availability(
            BindingScope::Global,
            &shortcut('s'),
            BindingAvailability::Listed,
        )
        .unwrap();
    let table = session.binding_table().unwrap();
    assert!(!table[0].rows[0].available);
    assert_eq!(session.key_hints().unwrap().len(), 2);
    assert_ne!(press(&mut session, 'w'), Event::Action(40));
    session
        .set_binding_availability(
            BindingScope::Global,
            &shortcut('s'),
            BindingAvailability::Hidden,
        )
        .unwrap();
    assert!(session.binding_table().unwrap().is_empty());
    assert!(session.key_hints().unwrap().is_empty());
}
