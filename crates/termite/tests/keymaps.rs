use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    BindingScope, Error, Event, InteractionInput, KeyBinding, KeyPhase, KeySymbol, Keymap,
    Modifiers, Node, Session, Shortcut, Size, Theme, document,
};

fn chord(key: char) -> Shortcut {
    Shortcut {
        key: KeySymbol::Character(key),
        modifiers: Modifiers::default(),
    }
}

fn function(number: u8) -> Shortcut {
    Shortcut {
        key: KeySymbol::Function(number),
        modifiers: Modifiers::default(),
    }
}

fn view() -> Node {
    Node::column(
        1,
        vec![Node::button(2, "Read", 2), Node::button(3, "Write", 3)],
    )
}

fn setup() -> Session {
    let mut session = Session::headless(Size::new(32, 6), Theme::default()).unwrap();
    session.submit(view()).unwrap();
    session.focus(2).unwrap();
    session
}

fn press(session: &mut Session, shortcut: &Shortcut) -> Event {
    assert!(
        session
            .inject_interaction(InteractionInput::Key {
                key: shortcut.key.clone(),
                modifiers: shortcut.modifiers,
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

fn hint_chords(session: &Session) -> Vec<(Shortcut, u64)> {
    session
        .key_hints()
        .unwrap()
        .into_iter()
        .map(|binding| (binding.shortcut, binding.action))
        .collect()
}

#[test]
fn builders_match_the_document_shape() {
    let binding = KeyBinding::new(function(1), 31, "Ring")
        .with_priority(2)
        .with_repeat(true)
        .with_id("ring");
    assert_eq!(
        serde_json::to_value(&binding).unwrap(),
        json!({
            "shortcut": {"key": {"function": 1}, "modifiers": serde_json::to_value(Modifiers::default()).unwrap()},
            "action": 31, "label": "Ring", "priority": 2, "repeat": true, "id": "ring"
        })
    );
    // Bindings without an identifier keep the previous reply shape.
    let plain = serde_json::to_value(KeyBinding::new(chord('q'), 32, "Quit")).unwrap();
    assert!(plain.get("id").is_none());

    let keymap = Keymap::new()
        .with_entry("ring", [function(2)])
        .with_entry("edit", [chord('e'), chord('E')]);
    assert_eq!(keymap.len(), 2);
    assert_eq!(keymap.get("ring"), Some(&[function(2)][..]));
    assert_eq!(
        keymap.iter().map(|(id, _)| id).collect::<Vec<_>>(),
        ["edit", "ring"]
    );
}

#[test]
fn rejected_keymaps_keep_the_previous_keymap() {
    let mut session = setup();
    session
        .bind_key(
            BindingScope::Global,
            KeyBinding::new(function(1), 31, "Ring").with_id("ring"),
        )
        .unwrap();
    let applied = Keymap::new().with_entry("ring", [function(2)]);
    session.set_keymap(applied.clone()).unwrap();

    for rejected in [
        Keymap::new().with_entry("ring", []),
        Keymap::new().with_entry("ring", [function(3), function(3)]),
        Keymap::new().with_entry(" ", [function(3)]),
        Keymap::new()
            .with_entry("ring", [function(3)])
            .with_entry("", [function(4)]),
    ] {
        assert!(matches!(
            session.set_keymap(rejected.clone()),
            Err(Error::InvalidKeymap)
        ));
        assert!(matches!(
            session.update_keymap(rejected),
            Err(Error::InvalidKeymap)
        ));
        assert_eq!(session.keymap().unwrap(), applied);
        assert_eq!(press(&mut session, &function(2)), Event::Action(31));
        assert_eq!(press(&mut session, &function(3)), Event::Updated);
    }

    assert!(matches!(
        session.bind_key(
            BindingScope::Global,
            KeyBinding::new(function(5), 35, "Blank").with_id("")
        ),
        Err(Error::InvalidKeymap)
    ));
    assert_eq!(press(&mut session, &function(5)), Event::Updated);

    let error = document::execute(
        &mut session,
        &json!({"op": "set_keymap", "keymap": {"ring": []}}).to_string(),
    )
    .unwrap_err();
    assert_eq!(
        root_cause(&error),
        "invalid binding identifier or keymap entry"
    );
    assert!(
        document::execute(
            &mut session,
            &json!({"op": "set_keymap", "keymap": {"ring": [{"key": {"function": 2}, "extra": 1}]}})
                .to_string(),
        )
        .is_err()
    );
    assert_eq!(session.keymap().unwrap(), applied);

    session.close().unwrap();
    assert!(matches!(session.keymap(), Err(Error::Closed)));
    assert!(matches!(
        session.set_keymap(Keymap::new()),
        Err(Error::Closed)
    ));
}

#[test]
fn remapped_chords_follow_scope_precedence() {
    let mut session = setup();
    session
        .bind_key(
            BindingScope::Global,
            KeyBinding::new(chord('q'), 32, "Quit"),
        )
        .unwrap();
    session
        .bind_key(
            BindingScope::Component(2),
            KeyBinding::new(chord('k'), 33, "Edit").with_id("edit"),
        )
        .unwrap();
    // A different owner's chord is not shadowed: the nearer scope wins while
    // focused, and the global binding returns when focus leaves.
    let shadowed = session
        .set_keymap(Keymap::new().with_entry("edit", [chord('q')]))
        .unwrap();
    assert!(shadowed.is_empty());
    assert_eq!(press(&mut session, &chord('q')), Event::Action(33));
    assert_eq!(hint_chords(&session), [(chord('q'), 33)]);
    session.focus(3).unwrap();
    assert_eq!(press(&mut session, &chord('q')), Event::Action(32));
    assert_eq!(hint_chords(&session), [(chord('q'), 32)]);
}

#[test]
fn same_owner_remaps_shadow_declared_chords_and_keep_registration_order() {
    let mut session = setup();
    for binding in [
        KeyBinding::new(chord('a'), 1, "One").with_id("one"),
        KeyBinding::new(chord('b'), 2, "Two").with_id("two"),
        KeyBinding::new(chord('c'), 3, "Three"),
    ] {
        session.bind_key(BindingScope::Screen, binding).unwrap();
    }
    let shadowed = session
        .set_keymap(
            Keymap::new()
                .with_entry("one", [chord('c')])
                .with_entry("two", [chord('c'), chord('d')]),
        )
        .unwrap();
    assert_eq!(
        shadowed,
        [KeyBinding::new(chord('c'), 3, "Three")],
        "the unidentified binding loses its chord"
    );
    // Both remapped bindings reach `c`; the earlier registration wins.
    assert_eq!(press(&mut session, &chord('c')), Event::Action(1));
    assert_eq!(press(&mut session, &chord('d')), Event::Action(2));
    for released in ['a', 'b'] {
        assert_eq!(press(&mut session, &chord(released)), Event::Updated);
    }
    assert_eq!(hint_chords(&session), [(chord('c'), 1), (chord('d'), 2)]);

    // Moving the remap away gives the declared chord back.
    let shadowed = session
        .update_keymap(
            Keymap::new()
                .with_entry("one", [chord('a')])
                .with_entry("two", [chord('b')]),
        )
        .unwrap();
    assert!(shadowed.is_empty());
    assert_eq!(press(&mut session, &chord('c')), Event::Action(3));
    assert_eq!(
        hint_chords(&session),
        [(chord('a'), 1), (chord('b'), 2), (chord('c'), 3)]
    );
}

#[test]
fn keymap_outlives_component_bindings_and_applies_on_rebind() {
    let mut session = setup();
    session
        .set_keymap(Keymap::new().with_entry("edit", [function(2)]))
        .unwrap();
    let edit = KeyBinding::new(function(1), 33, "Edit").with_id("edit");
    session
        .bind_key(BindingScope::Component(2), edit.clone())
        .unwrap();
    assert_eq!(press(&mut session, &function(2)), Event::Action(33));

    session
        .submit(Node::column(1, vec![Node::button(3, "Write", 3)]))
        .unwrap();
    assert!(session.key_hints().unwrap().is_empty());
    assert_eq!(press(&mut session, &function(2)), Event::Updated);

    session.submit(view()).unwrap();
    session.focus(2).unwrap();
    assert_eq!(press(&mut session, &function(2)), Event::Updated);
    session.bind_key(BindingScope::Component(2), edit).unwrap();
    assert_eq!(press(&mut session, &function(1)), Event::Updated);
    assert_eq!(press(&mut session, &function(2)), Event::Action(33));

    let reply: Value =
        document::execute(&mut session, &json!({"op": "keymap"}).to_string()).unwrap();
    assert_eq!(reply["edit"][0]["key"], json!({"function": 2}));
}

/// The innermost error of a chain: the specific message that `Display`
/// leaves to `source()`.
fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}
