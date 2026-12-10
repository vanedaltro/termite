//! Drive the chat client headless with scripted input and compare the
//! screen with the snapshots in `tests/snapshots`.
//!
//! Most tests use an in-process mock transport and post the server's
//! replies themselves, so they are deterministic. One test talks to the
//! real loopback echo server and waits for its replies through the event
//! loop, with a deadline instead of a fixed sleep.
//!
//! A missing snapshot is written on the first local run; review and commit
//! it. `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` accepts changed ones. With
//! `CI` set, a missing or different snapshot fails.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::time::{Duration, Instant};

use chat_client::{App, DISCONNECTED, Flow, RECEIVED, TcpTransport, Transport, echo_server};
use termite::immediate::ImmediateTerminal;
use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, Size, Theme, assert_snapshot};

/// Records what the app sends instead of using a network.
#[derive(Clone, Default)]
struct Mock {
    sent: Rc<RefCell<Vec<(String, String)>>>,
}

impl Transport for Mock {
    fn send(&mut self, room: &str, text: &str) -> io::Result<()> {
        self.sent.borrow_mut().push((room.into(), text.into()));
        Ok(())
    }
}

fn start() -> (ImmediateTerminal, App, Mock) {
    let terminal = ImmediateTerminal::headless(Size::new(64, 12), Theme::default()).unwrap();
    let mock = Mock::default();
    let app = App::new(Box::new(mock.clone()), "ada");
    (terminal, app, mock)
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn typed(text: &str) -> Vec<InteractionInput> {
    text.chars().map(|c| key(KeySymbol::Character(c))).collect()
}

/// Queue inputs as the terminal would report them, run every queued event
/// (keys and posted network lines) through the app as the event loop does,
/// then draw.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn send(
    terminal: &mut ImmediateTerminal,
    app: &mut App,
    inputs: impl IntoIterator<Item = InteractionInput>,
) {
    for input in inputs {
        terminal.inject(input).unwrap();
    }
    while let Some(event) = terminal.next_event(Duration::ZERO).unwrap() {
        assert_eq!(app.update(Some(event)), Flow::Continue);
    }
    terminal.draw(|frame| app.draw(frame)).unwrap();
}

/// Post a line as the reader thread does when the server sends one.
fn server_says(terminal: &mut ImmediateTerminal, line: &str) {
    terminal.post(RECEIVED, Some(line.to_owned())).unwrap();
}

#[test]
fn sending_shows_the_message_and_replies_arrive_as_posts() {
    let (mut terminal, mut app, mock) = start();
    server_says(
        &mut terminal,
        "general\techo\tWelcome! I repeat everything you say.",
    );
    let mut inputs = typed("Hello, is anyone there?");
    inputs.push(key(KeySymbol::Enter));
    send(&mut terminal, &mut app, inputs);
    assert_eq!(
        mock.sent.borrow().as_slice(),
        [("general".to_owned(), "Hello, is anyone there?".to_owned())]
    );
    assert!(app.draft.is_empty());
    server_says(&mut terminal, "general\techo\tHello, is anyone there?");
    // A long message wraps under its author.
    let mut inputs = typed("Long messages wrap onto the next lines and keep their indent.");
    inputs.push(key(KeySymbol::Enter));
    // A draft wider than the composer shows its end.
    inputs.extend(typed(
        "This draft is longer than the line it is typed into, so it scrolls",
    ));
    send(&mut terminal, &mut app, inputs);
    assert_snapshot!(terminal, "chat_client_conversation");
}

#[test]
fn messages_in_other_rooms_count_as_unread() {
    let (mut terminal, mut app, _mock) = start();
    server_says(&mut terminal, "random\tgrace\tAnyone up for lunch?");
    server_says(&mut terminal, "random\tgrace\tNoon at the usual place");
    server_says(&mut terminal, "ops\tbot\tdeploy finished");
    send(&mut terminal, &mut app, []);
    assert_eq!(app.rooms[1].unread, 2);
    assert_eq!(app.rooms[2].name, "ops", "unknown rooms are added");
    assert_snapshot!(terminal, "chat_client_unread");
    send(&mut terminal, &mut app, [key(KeySymbol::Tab)]);
    assert_eq!(app.current, 1);
    assert_eq!(app.rooms[1].unread, 0, "opening a room reads it");
    assert_snapshot!(terminal, "chat_client_random");
}

#[test]
fn slash_commands_join_rooms_and_rename() {
    let (mut terminal, mut app, mock) = start();
    let mut inputs = typed("/join #design");
    inputs.push(key(KeySymbol::Enter));
    inputs.extend(typed("/nick lovelace"));
    inputs.push(key(KeySymbol::Enter));
    send(&mut terminal, &mut app, inputs);
    assert_eq!(app.rooms[app.current].name, "design");
    assert_eq!(app.nick, "lovelace");
    assert!(mock.sent.borrow().is_empty(), "commands are not sent");
}

#[test]
fn a_closed_connection_keeps_the_draft() {
    let (mut terminal, mut app, mock) = start();
    terminal.post(DISCONNECTED, None).unwrap();
    let mut inputs = typed("still there?");
    inputs.push(key(KeySymbol::Enter));
    send(&mut terminal, &mut app, inputs);
    assert!(!app.connected);
    assert_eq!(app.draft, "still there?");
    assert!(mock.sent.borrow().is_empty());
    assert_snapshot!(terminal, "chat_client_offline");
}

/// Run events through the app until `done` holds, up to a generous
/// deadline. `next_event` returns as soon as the reader thread posts a
/// line, so this never waits longer than it must.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn wait_until(
    terminal: &mut ImmediateTerminal,
    app: &mut App,
    done: impl Fn(&App) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !done(app) {
        if Instant::now() >= deadline {
            return false;
        }
        if let Some(event) = terminal.next_event(Duration::from_millis(500)).unwrap() {
            app.update(Some(event));
        }
    }
    true
}

#[test]
fn talks_to_the_loopback_echo_server() {
    let mut terminal = ImmediateTerminal::headless(Size::new(64, 12), Theme::default()).unwrap();
    let address = echo_server().unwrap();
    assert!(address.ip().is_loopback());
    let transport = TcpTransport::connect(address, terminal.waker()).unwrap();
    let mut app = App::new(Box::new(transport), "ada");
    let messages = |app: &App, count: usize| app.rooms[0].messages.len() >= count;
    assert!(
        wait_until(&mut terminal, &mut app, |app| messages(app, 1)),
        "the server greets"
    );
    let mut inputs = typed("ping");
    inputs.push(key(KeySymbol::Enter));
    send(&mut terminal, &mut app, inputs);
    assert!(
        wait_until(&mut terminal, &mut app, |app| messages(app, 3)),
        "the bot answers"
    );
    let messages = &app.rooms[0].messages;
    assert_eq!(
        (messages[1].author.as_str(), messages[1].text.as_str()),
        ("ada", "ping")
    );
    assert_eq!(
        (messages[2].author.as_str(), messages[2].text.as_str()),
        ("echo", "ping")
    );
}
