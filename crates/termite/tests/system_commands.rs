use std::time::Duration;

use termite::InteractionInput;
use termite::{
    BindingScope, CommandEntry, CommandInvocation, CommandMatchMode, Error, Event, KeyBinding,
    KeySymbol, Modifiers, Node, RenderedFrame, SYSTEM_COMMAND_PROVIDER, ScreenKind, Session,
    Shortcut, Size, SystemCommands, Theme,
};

fn session(columns: u16, rows: u16) -> Session {
    let mut session = Session::headless(Size::new(columns, rows), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::button(3, "Edit", 3), Node::label(4, "Plain")],
        ))
        .unwrap();
    session
}

fn ctrl(character: char) -> Shortcut {
    Shortcut {
        key: KeySymbol::Character(character),
        modifiers: Modifiers::CONTROL,
    }
}

fn bind_quit(session: &mut Session) {
    session
        .bind_key(
            BindingScope::Screen,
            KeyBinding {
                shortcut: ctrl('q'),
                action: 90,
                label: "Quit".into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )
        .unwrap();
}

fn ids(session: &Session) -> Vec<String> {
    session
        .command_matches()
        .unwrap()
        .into_iter()
        .map(|item| format!("{}:{}", item.provider, item.entry.id))
        .collect()
}

fn row(frame: &RenderedFrame, row: u16) -> String {
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol().to_owned())
        .collect()
}

#[test]
fn the_system_provider_name_is_reserved_only_while_enabled() {
    let mut session = session(40, 4);
    session
        .set_command_providers(vec![SYSTEM_COMMAND_PROVIDER.into()])
        .unwrap();
    assert!(matches!(
        session.set_system_commands(SystemCommands::new().with_provider()),
        Err(Error::InvalidCommand)
    ));
    assert_eq!(session.system_commands().unwrap(), SystemCommands::new());
    // A disabled provider leaves an application provider of that name alone.
    let query = session.begin_command_query("").unwrap();
    assert_eq!(query.providers, ["system"]);
    let entry = CommandEntry {
        id: "keys".into(),
        label: "Keys".into(),
        description: String::new(),
        available: true,
        action: 12,
    };
    assert!(
        session
            .publish_commands(query.ticket, "system", vec![entry])
            .unwrap()
    );
    assert_eq!(
        session.invoke_command("system", "keys").unwrap(),
        Some(Event::Action(12))
    );

    session.set_command_providers(vec!["app".into()]).unwrap();
    session
        .set_system_commands(SystemCommands::new().with_provider())
        .unwrap();
    assert!(matches!(
        session.set_command_providers(vec!["app".into(), "system".into()]),
        Err(Error::InvalidCommand)
    ));
    let query = session.begin_command_query("").unwrap();
    assert_eq!(query.providers, ["app"]);
    assert!(matches!(
        session.publish_commands(query.ticket, "system", Vec::new()),
        Err(Error::InvalidCommand)
    ));
}

#[test]
fn configuring_system_commands_cancels_the_active_query() {
    let mut session = session(40, 4);
    session
        .set_system_commands(SystemCommands::new().with_provider())
        .unwrap();
    session.begin_command_query("quit").unwrap();
    assert_eq!(ids(&session), ["system:quit"]);
    session
        .set_system_commands(SystemCommands::new().with_quit_action(90))
        .unwrap();
    assert!(session.command_matches().unwrap().is_empty());
    assert!(!session.cancel_command_query().unwrap());
    assert_eq!(session.run_command("system", "quit").unwrap(), None);
}

#[test]
fn fuzzy_queries_rank_system_entries_with_application_matches() {
    let mut session = session(40, 4);
    session.set_command_providers(vec!["app".into()]).unwrap();
    session
        .set_system_commands(SystemCommands::new().with_provider())
        .unwrap();
    let query = session
        .begin_command_query_with("sc", CommandMatchMode::Fuzzy)
        .unwrap();
    let entry = |id: &str, label: &str| CommandEntry {
        id: id.into(),
        label: label.into(),
        description: String::new(),
        available: true,
        action: 7,
    };
    assert!(
        session
            .publish_commands(
                query.ticket,
                "app",
                vec![entry("disconnect", "Disconnect"), entry("scroll", "Scroll")],
            )
            .unwrap()
    );
    // Equal scores keep application matches before system entries.
    assert_eq!(
        ids(&session),
        ["app:scroll", "system:screenshot", "app:disconnect"]
    );
    let matches = session.command_matches().unwrap();
    assert_eq!(matches[1].offsets.as_deref(), Some(&[0, 1][..]));
    // A terms query leaves offsets out and keeps system entries last.
    session.begin_command_query("s").unwrap();
    assert!(
        session
            .command_matches()
            .unwrap()
            .iter()
            .all(|item| item.offsets.is_none())
    );
}

#[test]
fn invocations_report_their_session_operations() {
    let mut session = session(40, 4);
    session
        .set_system_commands(SystemCommands::new().with_provider())
        .unwrap();
    session.begin_command_query("keys").unwrap();
    assert_eq!(
        session.run_command("system", "keys").unwrap(),
        Some(CommandInvocation::HelpPanel(true))
    );
    assert!(session.help_panel().unwrap());
    session.begin_command_query("keys").unwrap();
    assert_eq!(
        session.invoke_command("system", "keys").unwrap(),
        Some(Event::Updated)
    );
    assert!(!session.help_panel().unwrap());
    session.begin_command_query("quit").unwrap();
    assert_eq!(
        session.invoke_command("system", "quit").unwrap(),
        Some(Event::Quit)
    );
    session.begin_command_query("theme").unwrap();
    let Some(CommandInvocation::ThemeQuery(query)) =
        session.run_command("system", "theme").unwrap()
    else {
        panic!("Theme starts a theme query");
    };
    assert!(query.providers.is_empty() && query.text.is_empty());
    assert_eq!(ids(&session), ["system:theme:dark", "system:theme:light"]);
    // Ordinary system entries are not offered while choosing a theme.
    assert_eq!(session.run_command("system", "quit").unwrap(), None);
    assert_eq!(
        session.run_command("system", "theme:missing").unwrap(),
        None
    );
    assert_eq!(
        session.run_command("system", "theme:dark").unwrap(),
        Some(CommandInvocation::Theme("dark".into()))
    );
    assert_eq!(session.theme_state().unwrap().name.as_deref(), Some("dark"));
    session.begin_command_query("screenshot").unwrap();
    let Some(CommandInvocation::Screenshot(svg)) =
        session.run_command("system", "screenshot").unwrap()
    else {
        panic!("Screenshot captures the frame");
    };
    assert!(
        svg.starts_with("<svg") && svg.contains(">E</text>"),
        "{svg}"
    );
}

#[test]
fn maximize_is_offered_only_for_an_eligible_focused_component() {
    let mut session = session(40, 4);
    session
        .set_system_commands(SystemCommands::new().with_provider())
        .unwrap();
    session.draw().unwrap();
    session.begin_command_query("").unwrap();
    assert_eq!(
        ids(&session),
        [
            "system:keys",
            "system:maximize",
            "system:quit",
            "system:screenshot",
            "system:theme"
        ]
    );
    // The entry is a snapshot; a screen change before invocation refuses it.
    session.begin_command_query("max").unwrap();
    session
        .submit(Node::column(1, vec![Node::label(4, "Plain")]))
        .unwrap();
    assert_eq!(session.focused_key(), None);
    assert_eq!(session.run_command("system", "maximize").unwrap(), None);
    assert_eq!(session.maximized().unwrap(), None);
    session.begin_command_query("").unwrap();
    assert_eq!(
        ids(&session),
        [
            "system:keys",
            "system:quit",
            "system:screenshot",
            "system:theme"
        ]
    );
}

#[test]
fn the_interrupt_hint_needs_a_winning_quit_binding() {
    let mut session = session(40, 6);
    session
        .set_system_commands(SystemCommands::new().with_quit_action(90))
        .unwrap();
    session
        .inject_interaction(InteractionInput::key_with(
            KeySymbol::Character('c'),
            Modifiers::CONTROL,
        ))
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap(),
        Event::Quit
    );
    bind_quit(&mut session);
    // The legacy poll path shows the same hint.
    session
        .inject_interaction(InteractionInput::key_with(
            KeySymbol::Character('c'),
            Modifiers::CONTROL,
        ))
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap(),
        Event::Updated
    );
    let notifications = session.notifications().unwrap();
    assert_eq!(notifications.len(), 1);
    assert_eq!(
        notifications[0].title.as_deref(),
        Some("Do you want to quit?")
    );
    let frame = session.draw().unwrap();
    assert!((0..6).any(|line| row(&frame, line).contains("Press Ctrl+q to")));
    assert!(frame.cell(28, 3).unwrap().style().bold);
    // Escape still quits, and the provider stays disabled.
    session
        .inject_interaction(InteractionInput::key(KeySymbol::Escape))
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap(),
        Event::Quit
    );
    session.begin_command_query("").unwrap();
    assert!(session.command_matches().unwrap().is_empty());
}

#[test]
fn the_help_panel_takes_a_third_of_the_width_within_bounds() {
    for (columns, width) in [(20, 20), (60, 30), (120, 39), (240, 60)] {
        let mut session = session(columns, 3);
        bind_quit(&mut session);
        session.set_help_panel(true).unwrap();
        let frame = session.draw().unwrap();
        let edge = columns - width;
        assert_eq!(
            frame.cell(edge, 2).unwrap().symbol(),
            "\u{258f}",
            "{columns}"
        );
        assert!(row(&frame, 0)[..].contains("Ctrl+q Quit"), "{columns}");
        // The panel does not take input from the components it covers.
        assert_eq!(frame.hit_test(edge + 2, 0), Some(3), "{columns}");
    }
}

#[test]
fn screen_changes_keep_the_panel_per_screen_and_end_theme_choice() {
    let mut session = session(40, 4);
    session
        .set_system_commands(SystemCommands::new().with_provider())
        .unwrap();
    session.set_help_panel(true).unwrap();
    session.begin_command_query("theme").unwrap();
    session.run_command("system", "theme").unwrap();
    session
        .push_screen("top", ScreenKind::Screen, Node::button(50, "Top", 50))
        .unwrap();
    assert!(!session.help_panel().unwrap());
    assert!(session.command_matches().unwrap().is_empty());
    let query = session.begin_command_query("").unwrap();
    assert!(query.providers.is_empty());
    assert_eq!(ids(&session)[0], "system:keys");
    session.pop_screen(None).unwrap();
    assert!(session.help_panel().unwrap());
}

#[test]
fn closed_sessions_reject_system_command_requests() {
    let mut session = session(40, 4);
    session.close().unwrap();
    assert!(matches!(
        session.set_system_commands(SystemCommands::new()),
        Err(Error::Closed)
    ));
    assert!(matches!(session.system_commands(), Err(Error::Closed)));
    assert!(matches!(session.set_help_panel(true), Err(Error::Closed)));
    assert!(matches!(session.help_panel(), Err(Error::Closed)));
    assert!(matches!(
        session.run_command("system", "quit"),
        Err(Error::Closed)
    ));
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
