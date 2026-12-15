// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;

use termite::{
    Chrome, CommandEntry, Error, Event, FocusEvent, FooterGroup, FooterOptions, FooterPalette,
    FooterPresentation, HeaderAction, HeaderOptions, Input, InteractionInput, KeyPhase, KeySymbol,
    Modifiers, NavigationEvent, Node, Overlay, OverlayKind, PointerKind, Rect, ScreenKind,
    ScreenTitles, Session, Shortcut, Size, Style, Theme, ViewError,
};

fn setup() -> Session {
    let mut session = Session::headless(Size::new(32, 10), Theme::default()).unwrap();
    session.name_screen("workspace").unwrap();
    session
        .submit(Node::row(
            1,
            vec![Node::button(2, "Editor", 1), Node::button(3, "Commands", 2)],
        ))
        .unwrap();
    session.focus(2).unwrap();
    session
}

fn modal() -> Node {
    Node::column(
        1,
        vec![
            Node::button(4, "Confirm", 3),
            Node::button(5, "Disabled", 4).disabled(),
            Node::button(6, "Cancel", 5),
        ],
    )
}

fn nav(session: &mut Session) -> Vec<NavigationEvent> {
    std::iter::from_fn(|| session.poll_navigation().unwrap()).collect()
}

#[test]
fn invalid_palette_key_label_leaves_the_mounted_view_intact() {
    let mut session = setup();
    session.submit(Node::label(9, "Keep")).unwrap();
    let footer = Node::chrome(9, Chrome::Footer).with_footer_palette(FooterPalette {
        shortcut: Shortcut {
            key: KeySymbol::Character('p'),
            modifiers: Modifiers::default(),
        },
        label: None,
        key_display: Some("two\nlines".into()),
    });
    assert!(matches!(
        session.submit(footer),
        Err(Error::InvalidView(ViewError::InvalidWidget(9)))
    ));
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), "K");
}

#[test]
fn overlapping_footer_groups_leave_the_mounted_view_intact() {
    let mut session = setup();
    session.submit(Node::label(9, "Keep")).unwrap();
    let footer = Node::footer_with_groups(
        9,
        FooterOptions::default(),
        FooterPresentation::default(),
        vec![
            FooterGroup {
                label: "Page".into(),
                actions: vec![31, 32],
                compact: true,
            },
            FooterGroup {
                label: "Files".into(),
                actions: vec![32, 33],
                compact: false,
            },
        ],
    );
    assert!(matches!(
        session.submit(footer),
        Err(Error::InvalidView(ViewError::InvalidWidget(9)))
    ));
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), "K");
}

#[test]
fn invalid_header_action_preserves_the_visible_header() {
    let mut session = setup();
    let mut command = HeaderAction {
        label: "Open".into(),
        action: 81,
    };
    session
        .submit(Node::header_with_action(
            9,
            HeaderOptions::default(),
            command.clone(),
        ))
        .unwrap();

    command.label = "Two\nlines".into();
    assert!(matches!(
        session.submit(Node::header_with_action(
            9,
            HeaderOptions::default(),
            command
        )),
        Err(Error::InvalidView(ViewError::InvalidWidget(9)))
    ));
    assert_eq!(
        session.draw().unwrap().text_target(0, 0),
        Some((9, &termite::TextTarget::Action(81)))
    );
}

#[test]
fn invalid_screen_push_preserves_active_title_overrides() {
    let mut session = setup();
    let titles = ScreenTitles {
        title: Some("Workspace".into()),
        subtitle: Some(String::new()),
    };
    session.set_screen_titles(titles.clone()).unwrap();
    let invalid = Node::column(1, vec![Node::label(1, "duplicate")]);
    assert!(matches!(
        session.push_screen_with_titles(
            "broken",
            ScreenKind::Screen,
            invalid,
            ScreenTitles::default()
        ),
        Err(Error::InvalidView(ViewError::DuplicateKey(1)))
    ));
    assert_eq!(session.screen_titles().unwrap(), &titles);
    assert_eq!(session.screen_stack().unwrap(), ["workspace"]);
    assert_eq!(session.focused_key(), Some(2));
}

#[test]
fn modal_is_drawn_over_workspace_and_contains_focus_and_targets() {
    let mut session = setup();
    for (id, kind, x, text) in [
        (1, OverlayKind::Tooltip, 0, "tooltip"),
        (2, OverlayKind::Popover, 9, "popover"),
        (3, OverlayKind::Notification, 22, "notice"),
    ] {
        session
            .show_overlay(Overlay {
                id,
                kind,
                bounds: Rect::new(x, 5, 8, 1),
                text: text.into(),
                style: Style::default(),
                owner: Some(2),
            })
            .unwrap();
    }
    let workspace_generation = session.component(1).unwrap().id.generation;
    session.capture_pointer(Some(2)).unwrap();
    session
        .push_screen(
            "confirm",
            ScreenKind::Modal {
                bounds: Rect::new(4, 1, 20, 3),
            },
            modal(),
        )
        .unwrap();

    assert_eq!(session.screen_stack().unwrap(), ["workspace", "confirm"]);
    assert_ne!(
        session.component(1).unwrap().id.generation,
        workspace_generation
    );
    assert_eq!(
        nav(&mut session),
        [
            NavigationEvent::Suspended {
                screen: "workspace".into()
            },
            NavigationEvent::Resumed {
                screen: "confirm".into()
            },
        ]
    );
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol(), "E");
    assert_eq!(frame.cell(0, 5).unwrap().symbol(), "t");
    assert_eq!(frame.cell(4, 1).unwrap().symbol(), "C");
    assert_eq!(frame.hit_test(1, 0), None);

    assert_eq!(session.focused_key(), Some(4));
    session.inject(Input::Tab).unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    assert_eq!(session.focused_key(), Some(6));
    let pointer = |column, row| InteractionInput::Pointer {
        column,
        row,
        pointer: PointerKind::Move,
        modifiers: Modifiers::default(),
    };
    session.inject_interaction(pointer(1, 0)).unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .unwrap()
            .unwrap()
            .target,
        None
    );
    session.pop_screen(Some("confirmed".into())).unwrap();
    assert_eq!(session.focused_key(), Some(2));
    assert_eq!(
        session.component(1).unwrap().id.generation,
        workspace_generation
    );
    assert_eq!(
        nav(&mut session),
        [
            NavigationEvent::Suspended {
                screen: "confirm".into()
            },
            NavigationEvent::ModalResult {
                screen: "confirm".into(),
                result: Some("confirmed".into())
            },
            NavigationEvent::Resumed {
                screen: "workspace".into()
            },
        ]
    );
    assert_eq!(session.overlays().unwrap().count(), 3);
    session.inject_interaction(pointer(20, 0)).unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .unwrap()
            .unwrap()
            .target,
        Some(3)
    );
}

#[test]
fn named_screen_return_uses_fallback_when_saved_focus_is_removed() {
    let mut session = setup();
    let editor = session.component(2).unwrap().id;
    let ancestor = session.component(1).unwrap().id;
    let commands = session.component(3).unwrap().id;
    session.poll_focus_events().unwrap().unwrap();
    session
        .push_screen(
            "secondary",
            ScreenKind::Screen,
            Node::button(1, "Secondary", 10),
        )
        .unwrap();
    let secondary = session.component(1).unwrap().id;
    assert_eq!(
        session.poll_focus_events().unwrap().unwrap(),
        [
            FocusEvent::Blur { component: editor },
            FocusEvent::DescendantBlur {
                component: ancestor,
                descendant: editor
            },
            FocusEvent::Focus {
                component: secondary
            },
        ]
    );
    session
        .replace_screen(
            "workspace",
            Node::row(1, vec![Node::button(3, "Commands", 2)]),
        )
        .unwrap();
    assert_eq!(session.poll_focus_events().unwrap(), None);
    session.pop_screen(None).unwrap();
    assert_eq!(
        session.poll_focus_events().unwrap().unwrap(),
        [
            FocusEvent::Blur {
                component: secondary
            },
            FocusEvent::Focus {
                component: commands
            },
            FocusEvent::DescendantFocus {
                component: ancestor,
                descendant: commands
            },
        ]
    );
    assert_eq!(session.focused_key(), Some(3));
    assert_eq!(session.active_screen().unwrap(), "workspace");

    session
        .push_screen(
            "confirm",
            ScreenKind::Modal {
                bounds: Rect::new(4, 1, 20, 3),
            },
            modal(),
        )
        .unwrap();
    nav(&mut session);
    session
        .inject_interaction(InteractionInput::Key {
            key: KeySymbol::Escape,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .unwrap()
            .unwrap()
            .outcome,
        Event::Updated
    );
    assert!(nav(&mut session).contains(&NavigationEvent::ModalResult {
        screen: "confirm".into(),
        result: None
    }));
    assert_eq!(session.focused_key(), Some(3));
}

#[test]
fn removing_a_parked_mode_releases_its_owners_without_changing_active_focus() {
    let mut session = setup();
    session.poll_focus_events().unwrap().unwrap();
    let active = session.component(2).unwrap().id;
    let invalid_root = Node::row(1, vec![Node::label(1, "duplicate key")]);
    assert!(session.add_screen_mode("jobs", invalid_root).is_err());
    session
        .add_screen_mode("jobs", Node::button(2, "Run", 3))
        .unwrap();
    assert!(session.poll_focus_events().unwrap().is_none());
    assert_eq!(session.component(2).unwrap().id, active);

    session.switch_screen_mode("jobs").unwrap();
    assert_ne!(session.component(2).unwrap().id, active);
    assert!(matches!(
        session.remove_screen_mode("jobs"),
        Err(Error::InvalidScreen)
    ));
    session
        .schedule_timer(2, Duration::from_millis(10), None, 14)
        .unwrap();
    session.switch_screen_mode("default").unwrap();
    session.remove_screen_mode("jobs").unwrap();

    assert_eq!(session.screen_modes().unwrap(), ["default"]);
    assert_eq!(session.active_screen().unwrap(), "workspace");
    assert_eq!(session.focused_key(), Some(2));
    session.advance_clock(Duration::from_millis(10)).unwrap();
    assert!(session.poll_runtime().unwrap().is_none());
    assert!(matches!(
        session.switch_screen_mode("jobs"),
        Err(Error::InvalidScreen)
    ));
}

fn entry(id: &str, label: &str, description: &str, available: bool, action: u64) -> CommandEntry {
    CommandEntry {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        available,
        action,
    }
}

#[test]
fn providers_filter_in_registration_order_and_only_current_available_matches_act() {
    let mut session = setup();
    session
        .set_command_providers(vec!["workspace".into(), "tools".into()])
        .unwrap();
    let stale = session.begin_command_query("open").unwrap();
    let active = session.begin_command_query("OPEN report").unwrap();
    assert!(
        !session
            .publish_commands(stale.ticket, "workspace", vec![])
            .unwrap()
    );
    assert!(
        session
            .publish_commands(
                active.ticket,
                "tools",
                vec![entry("report", "Report", "Open generated report", true, 41),]
            )
            .unwrap()
    );
    assert!(
        session
            .publish_commands(
                active.ticket,
                "workspace",
                vec![
                    entry("disabled", "Open report", "Permission required", false, 40),
                    entry("miss", "Close report", "", true, 42),
                ]
            )
            .unwrap()
    );
    let rows = session.command_matches().unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row.entry.id.as_str())
            .collect::<Vec<_>>(),
        ["disabled", "report"]
    );
    assert_eq!(
        session.invoke_command("workspace", "disabled").unwrap(),
        None
    );
    assert_eq!(
        session.invoke_command("tools", "report").unwrap(),
        Some(Event::Action(41))
    );
    assert_eq!(session.invoke_command("tools", "report").unwrap(), None);
    let cancelled = session.begin_command_query("open").unwrap();
    assert!(session.cancel_command_query().unwrap());
    assert!(
        !session
            .publish_commands(cancelled.ticket, "workspace", vec![])
            .unwrap()
    );
}
