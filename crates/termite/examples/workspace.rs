use std::time::Duration;

use termite::{
    BindingScope, Chrome, CommandEntry, Error, Event, FooterPalette, HeaderAction, HeaderOptions,
    InputModes, InteractionInput, KeyBinding, KeyPhase, KeySymbol, Modifiers, NavigationEvent,
    Node, Overlay, OverlayKind, PointerButton, PointerKind, Property, Rect, RoutedInput,
    ScreenKind, Session, Shortcut, Style, Theme, Update,
};

const EDITOR: u64 = 2;
const COMMANDS: u64 = 3;
const STATUS: u64 = 7;
const SEARCH: u64 = 101;
const OPEN_PALETTE: u64 = 10;
const OPEN_SECONDARY: u64 = 11;
const SHOW_HELP: u64 = 12;
const TOGGLE_CAPTURE: u64 = 13;
const DEMO_ACTION: u64 = 14;
const FIRST_MATCH: u64 = 200;

struct Workspace {
    text: String,
    query: String,
    captured: bool,
    trace: bool,
}

fn workspace_view() -> Node {
    Node::column(
        1,
        vec![
            Node::header_with_action(
                9,
                HeaderOptions::default(),
                HeaderAction {
                    label: "⌘".into(),
                    action: OPEN_PALETTE,
                },
            ),
            Node::label(EDITOR, "Editor: "),
            Node::row(
                6,
                vec![
                    Node::button(COMMANDS, "Commands", OPEN_PALETTE),
                    Node::button(4, "Secondary", OPEN_SECONDARY),
                    Node::button(5, "Help", SHOW_HELP),
                ],
            ),
            Node::label(STATUS, "Ctrl+K commands   Ctrl+G capture   Ctrl+H help"),
            Node::chrome(8, Chrome::Footer).with_footer_palette(FooterPalette {
                shortcut: Shortcut {
                    key: KeySymbol::Character('k'),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
                label: None,
                key_display: None,
            }),
        ],
    )
}

fn command_entries() -> Vec<CommandEntry> {
    [
        (
            "secondary",
            "Open secondary",
            "Open a named screen",
            true,
            OPEN_SECONDARY,
        ),
        (
            "help",
            "Show help",
            "Display the keyboard shortcuts",
            true,
            SHOW_HELP,
        ),
        (
            "notify",
            "Show notification",
            "Display the selected command result",
            true,
            DEMO_ACTION,
        ),
        (
            "unavailable",
            "Unavailable sample",
            "A disabled command",
            false,
            DEMO_ACTION,
        ),
    ]
    .into_iter()
    .map(|(id, label, description, available, action)| CommandEntry {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        available,
        action,
    })
    .collect()
}

fn initial_bindings(session: &mut Session) -> Result<(), Error> {
    for (key, action, label) in [
        ('k', OPEN_PALETTE, "Command palette"),
        ('d', OPEN_SECONDARY, "Secondary screen"),
        ('h', SHOW_HELP, "Help"),
        ('g', TOGGLE_CAPTURE, "Toggle pointer capture"),
    ] {
        session.bind_key(
            BindingScope::Screen,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Character(key),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    Ok(())
}

fn label(session: &mut Session, key: u64, text: String) -> Result<(), Error> {
    session.update(&[Update {
        key,
        property: Property::Text(text),
    }])?;
    Ok(())
}

fn surface(
    session: &mut Session,
    id: u64,
    kind: OverlayKind,
    bounds: Rect,
    text: String,
) -> Result<(), Error> {
    session.show_overlay(Overlay {
        id,
        kind,
        bounds,
        text,
        style: Style::default(),
        owner: None,
    })
}

impl Workspace {
    fn open_palette(&mut self, session: &mut Session) -> Result<(), Error> {
        self.captured = false;
        self.query.clear();
        session.push_screen(
            "commands",
            ScreenKind::Modal {
                bounds: Rect::new(2, 1, 40, 8),
            },
            Node::column(100, vec![Node::label(SEARCH, "Search: ")]),
        )?;
        self.refresh_matches(session)?;
        session.set_text_recipient(SEARCH, true)?;
        session.focus(SEARCH)
    }

    fn refresh_matches(&self, session: &mut Session) -> Result<(), Error> {
        let query = session.begin_command_query(self.query.clone())?;
        session.publish_commands(query.ticket, "workspace", command_entries())?;
        let mut rows = vec![
            Node::label(SEARCH, format!("Search: {}", self.query)),
            Node::label(102, "Type to filter. Tab to select. Esc to cancel."),
        ];
        for (index, row) in session.command_matches()?.into_iter().enumerate() {
            let action = FIRST_MATCH + index as u64;
            let button = Node::button(action, row.entry.label, action);
            rows.push(if row.entry.available {
                button
            } else {
                button.disabled()
            });
        }
        session.submit(Node::column(100, rows))
    }

    fn action(&mut self, session: &mut Session, action: u64) -> Result<(), Error> {
        if action >= FIRST_MATCH && session.active_screen()? == "commands" {
            let index = (action - FIRST_MATCH) as usize;
            if let Some(row) = session.command_matches()?.get(index)
                && let Some(Event::Action(action)) =
                    session.invoke_command(&row.provider, &row.entry.id)?
            {
                session.pop_screen(Some(row.entry.label.clone()))?;
                return self.action(session, action);
            }
            return Ok(());
        }
        match action {
            OPEN_PALETTE => self.open_palette(session),
            OPEN_SECONDARY => {
                self.captured = false;
                session.push_screen(
                    "secondary",
                    ScreenKind::Screen,
                    Node::column(
                        40,
                        vec![
                            Node::label(41, "Secondary screen"),
                            Node::label(42, "Escape returns to the workspace"),
                        ],
                    ),
                )
            }
            SHOW_HELP => {
                let help = session
                    .key_hints()?
                    .iter()
                    .map(|binding| format!("{}  {}", binding.shortcut, binding.label))
                    .collect::<Vec<_>>()
                    .join("\n");
                surface(
                    session,
                    1,
                    OverlayKind::Popover,
                    Rect::new(0, 5, 45, 4),
                    help,
                )
            }
            TOGGLE_CAPTURE => {
                self.captured = !self.captured;
                session.capture_pointer(self.captured.then_some(COMMANDS))?;
                label(
                    session,
                    STATUS,
                    format!("Pointer capture: {}", self.captured),
                )
            }
            DEMO_ACTION => surface(
                session,
                2,
                OverlayKind::Notification,
                Rect::new(0, 4, 40, 1),
                "Selected command".into(),
            ),
            _ => Ok(()),
        }
    }

    fn update(&mut self, session: &mut Session, event: RoutedInput) -> Result<bool, Error> {
        if self.trace {
            eprintln!("{event:?}");
        }
        match event.outcome {
            Event::Quit if session.active_screen()? != "workspace" => {
                session.pop_screen(None)?;
                return Ok(true);
            }
            Event::Quit => return Ok(false),
            Event::Action(action) => {
                self.action(session, action)?;
                return Ok(true);
            }
            _ => {}
        }
        match (&event.input, event.target) {
            (
                InteractionInput::Key {
                    key,
                    phase: KeyPhase::Press | KeyPhase::Repeat,
                    modifiers,
                },
                Some(target),
            ) if !modifiers.control && !modifiers.alt && !modifiers.super_key => {
                self.edit(session, target, Some(key), None)?;
            }
            (InteractionInput::Paste { text }, Some(target)) => {
                self.edit(session, target, None, Some(text))?;
            }
            (
                InteractionInput::Pointer {
                    pointer: PointerKind::Down(PointerButton::Left),
                    ..
                },
                Some(COMMANDS),
            ) if !self.captured => self.open_palette(session)?,
            (
                InteractionInput::Pointer {
                    pointer: PointerKind::Move,
                    ..
                },
                Some(COMMANDS),
            ) if !self.captured && session.active_screen()? == "workspace" => {
                surface(
                    session,
                    3,
                    OverlayKind::Tooltip,
                    Rect::new(0, 4, 30, 1),
                    "Open commands".into(),
                )?;
            }
            (InteractionInput::TerminalFocus { focused: false }, _) => {
                self.captured = false;
            }
            _ => {}
        }
        Ok(true)
    }

    fn edit(
        &mut self,
        session: &mut Session,
        target: u64,
        key: Option<&KeySymbol>,
        paste: Option<&str>,
    ) -> Result<(), Error> {
        let target_text = match target {
            EDITOR => &mut self.text,
            SEARCH => &mut self.query,
            _ => return Ok(()),
        };
        if let Some(paste) = paste {
            target_text.push_str(paste);
        } else {
            match key {
                Some(KeySymbol::Character(value)) => target_text.push(*value),
                Some(KeySymbol::Backspace) => {
                    target_text.pop();
                }
                _ => return Ok(()),
            }
        }
        if target == SEARCH {
            self.refresh_matches(session)
        } else {
            label(
                session,
                EDITOR,
                format!("Editor: {}", self.text.replace('\n', " ")),
            )
        }
    }
}

fn main() -> Result<(), Error> {
    let trace = std::env::args().any(|argument| argument == "--trace-input");
    let mut session = Session::live_with_input(Theme::default(), InputModes::ALL)?;
    let mut workspace = Workspace {
        text: String::new(),
        query: String::new(),
        captured: false,
        trace,
    };
    if trace {
        eprintln!("modes: {:?}", session.input_modes()?);
    }
    session.name_screen("workspace")?;
    session.set_title("Termite Workspace")?;
    session.submit(workspace_view())?;
    session.set_text_recipient(EDITOR, true)?;
    session.focus(EDITOR)?;
    initial_bindings(&mut session)?;
    session.set_command_providers(vec!["workspace".into()])?;
    session.draw()?;
    loop {
        let Some(event) = session.poll_interaction(Duration::from_millis(250))? else {
            continue;
        };
        if !workspace.update(&mut session, event)? {
            break;
        }
        while let Some(event) = session.poll_navigation()? {
            if trace {
                eprintln!("{event:?}");
            }
            if let NavigationEvent::ModalResult {
                result: Some(result),
                ..
            } = event
                && session.active_screen()? == "workspace"
            {
                label(&mut session, STATUS, format!("Invoked: {result}"))?;
            }
        }
        session.draw()?;
    }
    session.close()
}
