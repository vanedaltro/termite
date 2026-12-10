// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;

use termite::{
    Chrome, Error, Event, Input, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Rect,
    ScreenKind, Session, Size, Theme, ViewError,
};

fn screen() -> Node {
    Node::column(
        1,
        vec![
            Node::row(
                10,
                vec![Node::button(11, "Edit", 1), Node::button(12, "Peer", 2)],
            )
            .maximizable(true),
            Node::button(13, "Outside", 3).identified("outside"),
            Node::label(14, "Label"),
            Node::scroll(16, Size::new(8, 4), 0, 0, Node::button(17, "Inner", 4)),
            Node::button(18, "Locked", 5).maximizable(false),
            Node::chrome(15, Chrome::Footer),
        ],
    )
}

fn session() -> Session {
    let mut session = Session::headless(Size::new(24, 8), Theme::default()).unwrap();
    session.submit(screen()).unwrap();
    session
}

#[test]
fn ineligible_and_unknown_requests_are_rejected_without_changing_state() {
    let mut session = session();
    session.maximize(11).unwrap();

    assert!(matches!(session.maximize(14), Err(Error::InvalidScreen)));
    assert!(matches!(
        session.maximize_container(14),
        Err(Error::InvalidScreen)
    ));
    assert!(matches!(session.maximize(18), Err(Error::InvalidScreen)));
    // Scroll containers and plain rows need an explicit opt-in.
    assert!(matches!(session.maximize(16), Err(Error::InvalidScreen)));
    assert!(matches!(session.maximize(1), Err(Error::InvalidScreen)));
    assert!(matches!(
        session.maximize(99),
        Err(Error::InvalidView(ViewError::UnknownComponent(99)))
    ));
    assert_eq!(session.maximized().unwrap(), Some(11));
}

#[test]
fn container_requests_fall_back_to_the_component_without_an_eligible_ancestor() {
    let mut session = session();
    assert_eq!(session.maximize_container(13).unwrap(), 13);
    assert_eq!(session.maximize_container(17).unwrap(), 17);
    assert_eq!(session.maximize_container(12).unwrap(), 10);
    assert_eq!(session.maximize(12).unwrap(), 12);
}

#[test]
fn hidden_components_leave_hits_and_focus_until_restore() {
    let mut session = session();
    session.focus(13).unwrap();
    session.maximize(10).unwrap();
    assert_eq!(session.focused_key(), Some(11));
    assert!(matches!(session.focus(13), Err(Error::InvalidFocus(13))));
    assert!(matches!(session.focus(17), Err(Error::InvalidFocus(17))));
    session.focus(12).unwrap();

    let frame = session.draw().unwrap();
    let keys: Vec<_> = frame.geometry().iter().map(|entry| entry.key).collect();
    assert_eq!(keys, [15, 10, 11, 12]);
    assert_eq!(frame.hit_test(0, 1), Some(11));
    assert_eq!(frame.hit_test(0, 7), Some(15));

    assert_eq!(session.restore_maximized().unwrap(), Some(10));
    assert_eq!(session.focused_key(), Some(12));
    session.focus(13).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.hit_test(0, 1), Some(13));
}

#[test]
fn a_modal_cannot_maximize_the_suspended_screen() {
    let mut session = session();
    session.maximize(11).unwrap();
    session
        .push_screen(
            "dialog",
            ScreenKind::Modal {
                bounds: Rect::new(2, 1, 10, 3),
            },
            Node::button(20, "OK", 9),
        )
        .unwrap();
    assert_eq!(session.maximized().unwrap(), None);
    assert!(matches!(
        session.maximize(12),
        Err(Error::InvalidView(ViewError::UnknownComponent(12)))
    ));
    session.pop_screen(None).unwrap();
    assert_eq!(session.maximized().unwrap(), Some(11));
}

#[test]
fn hiding_or_removing_the_maximized_component_restores_the_layout() {
    let mut session = session();
    session
        .set_stylesheet("#outside { display: none; }")
        .unwrap();
    assert!(matches!(session.maximize(13), Err(Error::InvalidScreen)));

    session.set_stylesheet("").unwrap();
    session.maximize(13).unwrap();
    session
        .set_stylesheet("#outside { display: none; }")
        .unwrap();
    session.draw().unwrap();
    assert_eq!(session.maximized().unwrap(), None);

    session.set_stylesheet("").unwrap();
    session.maximize(17).unwrap();
    session
        .submit(Node::column(1, vec![Node::button(11, "Edit", 1)]))
        .unwrap();
    assert_eq!(session.maximized().unwrap(), None);
    assert_eq!(session.focused_key(), Some(11));
}

#[test]
fn closed_sessions_reject_maximize_requests() {
    let mut session = session();
    session.close().unwrap();
    assert!(matches!(session.maximize(11), Err(Error::Closed)));
    assert!(matches!(session.restore_maximized(), Err(Error::Closed)));
    assert!(matches!(session.maximized(), Err(Error::Closed)));
    assert!(matches!(
        session.set_escape_to_restore(false),
        Err(Error::Closed)
    ));
    assert!(matches!(session.escape_to_restore(), Err(Error::Closed)));
}

fn escape(phase: KeyPhase) -> InteractionInput {
    InteractionInput::Key {
        key: KeySymbol::Escape,
        phase,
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

#[test]
fn only_an_escape_press_or_repeat_restores_the_layout() {
    let mut session = session();
    session.maximize(11).unwrap();
    route(&mut session, escape(KeyPhase::Release));
    assert_eq!(session.maximized().unwrap(), Some(11));
    assert!(matches!(
        route(&mut session, escape(KeyPhase::Repeat)),
        Event::Updated
    ));
    assert_eq!(session.maximized().unwrap(), None);

    // The legacy Escape input restores instead of quitting while maximized.
    session.maximize(11).unwrap();
    session.inject(Input::Escape).unwrap();
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert!(matches!(routed.outcome, Event::Updated));
    assert_eq!(session.maximized().unwrap(), None);
    session.inject(Input::Escape).unwrap();
    let routed = session.poll_interaction(Duration::ZERO).unwrap().unwrap();
    assert!(matches!(routed.outcome, Event::Quit));
}

#[test]
fn each_mode_remembers_its_escape_choice() {
    let mut session = session();
    session.set_escape_to_restore(false).unwrap();
    session
        .add_screen_mode(
            "other",
            Node::column(30, vec![Node::button(31, "Other", 7)]),
        )
        .unwrap();
    session.switch_screen_mode("other").unwrap();
    assert!(session.escape_to_restore().unwrap());
    session.maximize(31).unwrap();
    route(&mut session, escape(KeyPhase::Press));
    assert_eq!(session.maximized().unwrap(), None);

    session.switch_screen_mode("default").unwrap();
    assert!(!session.escape_to_restore().unwrap());
    session.maximize(11).unwrap();
    route(&mut session, escape(KeyPhase::Press));
    assert_eq!(session.maximized().unwrap(), Some(11));
}

#[test]
fn maximized_view_selectors_follow_the_active_screen() {
    let mut session = session();
    assert!(session.query(":maximized-view").unwrap().is_empty());
    session.maximize(10).unwrap();
    assert_eq!(session.query("Footer:maximized-view").unwrap(), vec![15]);
    assert_eq!(session.query("#outside:maximized-view").unwrap(), vec![13]);
    session
        .push_screen(
            "dialog",
            ScreenKind::Modal {
                bounds: Rect::new(2, 1, 10, 3),
            },
            Node::button(20, "OK", 9),
        )
        .unwrap();
    assert!(session.query(":maximized-view").unwrap().is_empty());
    session.pop_screen(None).unwrap();
    session.restore_maximized().unwrap();
    assert!(session.query(":maximized-view").unwrap().is_empty());
}
