//! A chat client, in immediate mode.
//!
//! Rooms are listed on the left, the selected room's messages fill the
//! middle and a one-line composer sits at the bottom. The client talks a
//! tiny line protocol over TCP; [`echo_server`] runs a local server on the
//! loopback interface that answers every message, so the starter needs no
//! network. Replace [`TcpTransport`] and the protocol functions to talk to
//! a real service.
//!
//! Networking never blocks the UI: a reader thread receives lines and
//! posts each one to the event loop with the terminal's
//! [`Waker`](termite::Waker), so [`App::update`] sees it as an
//! [`ImmediateEvent::Posted`] event between key presses.
//!
//! The structure is the one every cookbook starter uses:
//!
//! - [`App`] holds all state. [`App::update`] applies one event and
//!   [`App::draw`] paints the whole screen; neither touches the terminal.
//! - [`run`] is the event loop the binary uses.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use termite::immediate::{CellStyle, Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout};
use termite::text::{active_profile, str_width};
use termite::{
    Color, Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, PostedMessage, Rect, Waker,
};

const ACCENT: Color = Color::Rgb(129, 184, 255);
const MUTED: Color = Color::Rgb(130, 152, 184);
const SELF: Color = Color::Rgb(103, 232, 192);
const OTHER: Color = Color::Rgb(255, 201, 120);
const SIDEBAR: Color = Color::Rgb(32, 44, 66);

/// The posted-message tag of a line received from the server.
pub const RECEIVED: u64 = 1;
/// The posted-message tag sent when the server closes the connection.
pub const DISCONNECTED: u64 = 2;

/// What the loop does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

// ─── Protocol ──────────────────────────────────────────────────────────────
//
// One message per line, fields separated by tabs:
//
//   client → server   ROOM \t TEXT
//   server → client   ROOM \t AUTHOR \t TEXT

/// Encode an outgoing message. Tabs and line breaks in the text become
/// spaces so they cannot break the framing.
pub fn encode(room: &str, text: &str) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!("{}\t{}\n", clean(room), clean(text))
}

/// Decode an incoming line into `(room, author, text)`.
pub fn decode(line: &str) -> Option<(String, String, String)> {
    let mut fields = line.trim_end_matches(['\r', '\n']).splitn(3, '\t');
    let room = fields.next()?.to_owned();
    let author = fields.next()?.to_owned();
    let text = fields.next()?.to_owned();
    Some((room, author, text))
}

/// Sends messages to the chat service.
pub trait Transport {
    fn send(&mut self, room: &str, text: &str) -> io::Result<()>;
}

/// The TCP side of the protocol. Received lines arrive as posted messages
/// tagged [`RECEIVED`]; [`DISCONNECTED`] follows the last one.
pub struct TcpTransport {
    stream: TcpStream,
}

impl TcpTransport {
    /// Connect and start the reader thread, which posts to `waker`.
    pub fn connect(address: SocketAddr, waker: Waker) -> io::Result<Self> {
        let stream = TcpStream::connect(address)?;
        let reader = BufReader::new(stream.try_clone()?);
        std::thread::spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if waker.post_text(RECEIVED, line).is_err() {
                    return; // The app has closed.
                }
            }
            let _ = waker.post(DISCONNECTED, None);
        });
        Ok(Self { stream })
    }
}

impl Transport for TcpTransport {
    fn send(&mut self, room: &str, text: &str) -> io::Result<()> {
        self.stream.write_all(encode(room, text).as_bytes())
    }
}

/// Start a chat server on the loopback interface that greets each client
/// and has a bot named `echo` answer every message. Returns its address.
pub fn echo_server() -> io::Result<SocketAddr> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = listener.local_addr()?;
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            std::thread::spawn(move || serve(stream));
        }
    });
    Ok(address)
}

fn serve(stream: TcpStream) -> io::Result<()> {
    let mut writer = stream.try_clone()?;
    writer.write_all(b"general\techo\tWelcome! I repeat everything you say.\n")?;
    for line in BufReader::new(stream).lines() {
        let line = line?;
        let Some((room, text)) = line.split_once('\t') else {
            continue;
        };
        let reply = format!("{room}\techo\t{text}\n");
        writer.write_all(reply.as_bytes())?;
    }
    Ok(())
}

// ─── State ─────────────────────────────────────────────────────────────────

/// One chat message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub author: String,
    pub text: String,
}

/// A room and its history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub name: String,
    pub messages: Vec<Message>,
    pub unread: usize,
}

impl Room {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            messages: Vec::new(),
            unread: 0,
        }
    }
}

/// The whole state of the client.
pub struct App {
    transport: Box<dyn Transport>,
    pub nick: String,
    pub rooms: Vec<Room>,
    pub current: usize,
    /// The text being composed.
    pub draft: String,
    /// How many wrapped lines the history is scrolled up from the bottom.
    pub scroll: usize,
    pub connected: bool,
    pub status: String,
}

impl App {
    pub fn new(transport: Box<dyn Transport>, nick: &str) -> Self {
        Self {
            transport,
            nick: nick.to_owned(),
            rooms: vec![Room::new("general"), Room::new("random")],
            current: 0,
            draft: String::new(),
            scroll: 0,
            connected: true,
            status: String::new(),
        }
    }

    fn room_index(&mut self, name: &str) -> usize {
        match self.rooms.iter().position(|room| room.name == name) {
            Some(index) => index,
            None => {
                self.rooms.push(Room::new(name));
                self.rooms.len() - 1
            }
        }
    }

    /// Add a message to a room, counting it as unread when the room is not
    /// the one on screen.
    pub fn receive(&mut self, room: &str, author: &str, text: &str) {
        let index = self.room_index(room);
        let room = &mut self.rooms[index];
        room.messages.push(Message {
            author: author.to_owned(),
            text: text.to_owned(),
        });
        if index != self.current {
            room.unread += 1;
        }
    }

    fn select(&mut self, index: usize) {
        self.current = index % self.rooms.len();
        self.rooms[self.current].unread = 0;
        self.scroll = 0;
    }

    /// Send the draft, or run it when it is a command.
    fn submit(&mut self) {
        let draft = std::mem::take(&mut self.draft);
        let text = draft.trim();
        if text.is_empty() {
            return;
        }
        if let Some(command) = text.strip_prefix('/') {
            let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
            let argument = argument.trim();
            match name {
                "join" if !argument.is_empty() => {
                    let index = self.room_index(argument.trim_start_matches('#'));
                    self.select(index);
                }
                "nick" if !argument.is_empty() => {
                    self.nick = argument.to_owned();
                    self.status = format!("you are now {argument}");
                }
                _ => self.status = "commands: /join ROOM, /nick NAME".into(),
            }
            return;
        }
        if !self.connected {
            self.status = "not connected".into();
            self.draft = draft;
            return;
        }
        let room = self.rooms[self.current].name.clone();
        match self.transport.send(&room, text) {
            Ok(()) => {
                let nick = self.nick.clone();
                self.receive(&room, &nick, text);
                self.scroll = 0;
            }
            Err(error) => {
                self.status = format!("send failed: {error}");
                self.draft = draft;
            }
        }
    }

    /// Apply one event: a key, a paste, or a line from the network.
    pub fn update(&mut self, event: Option<ImmediateEvent>) -> Flow {
        match event {
            Some(ImmediateEvent::Input(InteractionInput::Key {
                key,
                phase,
                modifiers,
            })) if phase != KeyPhase::Release => return self.key(key, modifiers),
            Some(ImmediateEvent::Input(InteractionInput::Paste { text })) => {
                self.draft.push_str(&text.replace(['\n', '\r'], " "));
            }
            Some(ImmediateEvent::Posted(PostedMessage { tag, payload })) => match tag {
                RECEIVED => {
                    if let Some((room, author, text)) = payload.as_deref().and_then(decode) {
                        self.receive(&room, &author, &text);
                    }
                }
                DISCONNECTED => {
                    self.connected = false;
                    self.status = "disconnected from the server".into();
                }
                _ => {}
            },
            _ => {}
        }
        Flow::Continue
    }

    fn key(&mut self, key: KeySymbol, modifiers: Modifiers) -> Flow {
        if modifiers.control {
            match key {
                KeySymbol::Character('c') => return Flow::Quit,
                KeySymbol::Character('n') => self.select(self.current + 1),
                KeySymbol::Character('p') => self.select(self.current + self.rooms.len() - 1),
                _ => {}
            }
            return Flow::Continue;
        }
        match key {
            KeySymbol::Enter => self.submit(),
            KeySymbol::Backspace => {
                self.draft.pop();
            }
            KeySymbol::Tab => self.select(self.current + 1),
            KeySymbol::PageUp => self.scroll += 5,
            KeySymbol::PageDown => self.scroll = self.scroll.saturating_sub(5),
            KeySymbol::Escape => return Flow::Quit,
            KeySymbol::Character(c) => {
                self.status.clear();
                self.draft.push(c);
            }
            _ => {}
        }
        Flow::Continue
    }

    // ─── Drawing ───────────────────────────────────────────────────────────

    /// Paint the whole screen.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let [sidebar, main] =
            Layout::horizontal([Constraint::Length(16), Constraint::Fill(1)]).areas(frame.area());
        self.draw_rooms(frame, sidebar);
        let [title, history, status, composer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(main);
        let buffer = frame.buffer_mut();
        let room = &self.rooms[self.current];
        let x = buffer.set_string(
            title.x + 1,
            title.y,
            &format!("#{}", room.name),
            CellStyle::new().fg(ACCENT).bold(),
        );
        let state = if self.connected {
            "connected"
        } else {
            "offline"
        };
        buffer.set_string(
            x + 2,
            title.y,
            &format!("{} messages · {state}", room.messages.len()),
            CellStyle::new().fg(MUTED),
        );
        self.draw_history(frame, history.inner(1, 0));
        let hint = if self.status.is_empty() {
            "Enter send · Tab room · Esc quit · /join /nick"
        } else {
            &self.status
        };
        frame
            .buffer_mut()
            .set_string(status.x + 1, status.y, hint, CellStyle::new().fg(MUTED));
        let buffer = frame.buffer_mut();
        let x = buffer.set_string(
            composer.x + 1,
            composer.y,
            "› ",
            CellStyle::new().fg(ACCENT).bold(),
        );
        // Show the end of a draft that is wider than the line.
        let room_for = usize::from(composer.width.saturating_sub(4));
        let shown = tail_fitting(&self.draft, room_for);
        let end = buffer.set_string(x, composer.y, shown, CellStyle::new());
        frame.set_cursor_position((end, composer.y));
    }

    fn draw_rooms(&self, frame: &mut Frame<'_>, area: Rect) {
        let buffer = frame.buffer_mut();
        buffer.set_style(area, CellStyle::new().bg(SIDEBAR));
        buffer.set_string(
            area.x + 1,
            area.y,
            "Rooms",
            CellStyle::new().fg(MUTED).bold(),
        );
        for (index, room) in self.rooms.iter().enumerate() {
            let y = area.y + 2 + index as i32;
            if y >= area.bottom() {
                break;
            }
            let current = index == self.current;
            let style = if current {
                CellStyle::new().fg(ACCENT).bold()
            } else {
                CellStyle::new()
            };
            let marker = if current { "▌" } else { " " };
            let x = buffer.set_string(area.x, y, marker, CellStyle::new().fg(ACCENT));
            let x = buffer.set_string(x, y, &format!("#{}", room.name), style);
            if room.unread > 0 {
                buffer.set_string(
                    x + 1,
                    y,
                    &format!("({})", room.unread),
                    CellStyle::new().fg(OTHER).bold(),
                );
            }
        }
    }

    /// The history, wrapped to the width and anchored at the bottom.
    fn draw_history(&self, frame: &mut Frame<'_>, area: Rect) {
        let width = usize::from(area.width);
        let mut lines: Vec<(Option<&str>, String)> = Vec::new();
        for message in &self.rooms[self.current].messages {
            let prefix = format!("{}: ", message.author);
            let indent = str_width(&prefix, &active_profile());
            for (row, line) in wrap(&message.text, width.saturating_sub(indent).max(1))
                .into_iter()
                .enumerate()
            {
                let author = (row == 0).then_some(message.author.as_str());
                lines.push((author, line));
            }
        }
        let rows = usize::from(area.height);
        let scroll = self.scroll.min(lines.len().saturating_sub(rows));
        let end = lines.len() - scroll;
        let start = end.saturating_sub(rows);
        // Fewer lines than rows: start lower, so new messages appear at the
        // bottom like in every chat app.
        let top = area.y + (rows - (end - start)) as i32;
        let buffer = frame.buffer_mut();
        let mut author_width = 0;
        for (row, (author, text)) in lines[start..end].iter().enumerate() {
            let y = top + row as i32;
            let mut x = area.x;
            if let Some(author) = author {
                let color = if *author == self.nick { SELF } else { OTHER };
                x = buffer.set_string(x, y, author, CellStyle::new().fg(color).bold());
                x = buffer.set_string(x, y, ": ", CellStyle::new().fg(MUTED));
                author_width = x - area.x;
            } else {
                x += author_width;
            }
            buffer.set_string(x, y, text, CellStyle::new());
        }
    }
}

/// Split text into lines at most `width` columns wide, breaking between
/// words and inside words longer than a line.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let profile = active_profile();
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("never empty");
        let used = str_width(line, &profile);
        let needed = str_width(word, &profile) + usize::from(!line.is_empty());
        if used + needed <= width {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            continue;
        }
        if !line.is_empty() {
            lines.push(String::new());
        }
        for c in word.chars() {
            let line = lines.last_mut().expect("never empty");
            let mut buffer = [0; 4];
            if !line.is_empty()
                && str_width(line, &profile) + str_width(c.encode_utf8(&mut buffer), &profile)
                    > width
            {
                lines.push(String::new());
            }
            lines.last_mut().expect("never empty").push(c);
        }
    }
    lines
}

/// The longest end of `text` that fits in `width` columns.
fn tail_fitting(text: &str, width: usize) -> &str {
    let profile = active_profile();
    let mut start = 0;
    while str_width(&text[start..], &profile) > width {
        start += text[start..].chars().next().map_or(1, char::len_utf8);
    }
    &text[start..]
}

/// The event loop: draw, wait for an event, apply it.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
pub fn run(terminal: &mut ImmediateTerminal, app: &mut App) -> Result<(), Error> {
    loop {
        terminal.draw(|frame| app.draw(frame))?;
        let event = terminal.next_event(Duration::from_secs(1))?;
        if app.update(event) == Flow::Quit {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_protocol_round_trips_and_keeps_framing() {
        assert_eq!(encode("general", "a\tb\nc"), "general\ta b c\n");
        assert_eq!(
            decode("general\techo\thi\tthere\r\n"),
            Some(("general".into(), "echo".into(), "hi\tthere".into()))
        );
        assert_eq!(decode("garbage"), None);
    }

    #[test]
    fn wrapping_breaks_between_words_and_inside_long_ones() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), [""]);
    }
}
