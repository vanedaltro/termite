//! The browser frame and input protocol for an owner-thread Termite session.
//!
//! [`BrowserHost`] (feature `browser`) serves the protocol and its page over a
//! local HTTP socket. [`BrowserPage`] (feature `web`) answers the same packets
//! in-process, for hosts without a socket such as a WebAssembly module that a
//! web page calls directly.

#[cfg(feature = "browser")]
mod host;

use std::{io, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(feature = "browser")]
pub use host::BrowserHost;

use crate::{
    Backend, Blink, Color, Cursor, Error, Frame, InputModes, InteractionInput, RoutedInput,
    Session, TextAttributes, Underline,
};

const MAX_COLUMNS: u16 = 240;
const MAX_ROWS: u16 = 120;
/// The largest packet, in bytes, that a browser client may send.
pub(crate) const MAX_MESSAGE: usize = 131_072;

/// Why a browser session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserExit {
    ClientDisconnected,
    ConnectionExpired,
    ProtocolError,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    version: u16,
    message: Message,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Message {
    Connect {
        input: InputModes,
        columns: u16,
        rows: u16,
    },
    Input {
        input: InteractionInput,
        #[serde(default)]
        outside_viewport: bool,
    },
    Refresh,
    Disconnect,
}

/// The answer to one client packet, before a transport encodes it.
pub(crate) enum Reply {
    /// A frame response to send with status 200.
    Frame(Vec<u8>),
    /// A refused packet; the session continues.
    Rejected(u16, &'static str),
    /// The connected client said goodbye.
    Disconnected,
    /// A connected client spoke an unsupported protocol version.
    ProtocolError,
}

const UNSUPPORTED_VERSION: &str = "unsupported browser protocol version";

/// Protocol state for one browser client of one session.
pub(crate) struct Connection {
    client: ClientState,
    supported: InputModes,
}

impl Connection {
    /// Prepare `session` for a browser client: it must paint into memory.
    pub(crate) fn new(session: &mut Session) -> io::Result<Self> {
        let capabilities = session.transport_capabilities().map_err(io::Error::other)?;
        if capabilities.backend != Backend::Memory {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "browser needs an in-memory session",
            ));
        }
        // Clipboard exports reach the page only from a gesture-triggered dispatch.
        session.browser_effects = Some(Default::default());
        // Images that do not force cells show as an image layer over the cells.
        session.browser_images = true;
        Ok(Self {
            client: ClientState::default(),
            supported: capabilities.input,
        })
    }

    pub(crate) const fn connected(&self) -> bool {
        self.client.connected
    }

    /// Answer one packet. `elapsed` is asked for once the packet is accepted and
    /// returns the time since the previous accepted packet.
    pub(crate) fn handle(
        &mut self,
        session: &mut Session,
        body: &[u8],
        elapsed: impl FnOnce() -> Duration,
        dispatch: &mut impl FnMut(&mut Session, &RoutedInput) -> Result<(), Error>,
    ) -> io::Result<Reply> {
        let Ok(packet) = serde_json::from_slice::<Packet>(body) else {
            return Ok(Reply::Rejected(400, "invalid browser message"));
        };
        let client = &mut self.client;
        if packet.version != 1 {
            return Ok(if client.connected {
                Reply::ProtocolError
            } else {
                Reply::Rejected(400, UNSUPPORTED_VERSION)
            });
        }
        if matches!(packet.message, Message::Disconnect) && client.connected {
            return Ok(Reply::Disconnected);
        }
        let permitted = match &packet.message {
            Message::Connect { columns, rows, .. } => {
                !client.connected && valid_size(*columns, *rows)
            }
            Message::Input {
                input,
                outside_viewport: true,
            } => {
                client.connected
                    && matches!(
                        input,
                        InteractionInput::Pointer {
                            pointer: crate::PointerKind::Move
                                | crate::PointerKind::Drag(_)
                                | crate::PointerKind::Up(_),
                            ..
                        }
                    )
            }
            Message::Input {
                input: InteractionInput::Resize { columns, rows },
                ..
            } => client.connected && valid_size(*columns, *rows),
            _ => client.connected,
        };
        if !permitted {
            return Ok(Reply::Rejected(409, "invalid session state or viewport"));
        }
        let elapsed = elapsed();
        if client.connected {
            session.advance_clock(elapsed).map_err(io::Error::other)?;
        }
        let result =
            apply(session, packet.message, self.supported, dispatch).map_err(io::Error::other)?;
        client.connected = true;
        client.sequence = client
            .sequence
            .checked_add(1)
            .ok_or_else(|| io::Error::other("browser sequence exhausted"))?;
        client.frame_response(session, result).map(Reply::Frame)
    }
}

/// What [`BrowserPage::handle`] answers to one packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageResponse {
    /// A frame response, the JSON body the HTTP host sends with status 200.
    Frame(String),
    /// A refused packet with the HTTP status and message the host would send.
    /// The session continues.
    Rejected { status: u16, message: &'static str },
    /// The session ended; later packets get the same answer.
    Closed(BrowserExit),
}

/// The browser protocol answered in-process instead of over HTTP.
///
/// A host passes each JSON packet the page painter sends to [`Self::handle`]
/// and returns the reply to the page. WebAssembly builds use it so the same
/// painter shows a session that runs inside the page. The session must be
/// headless; its wall time is whatever the host sets with
/// [`Session::set_wall_time`], advanced by the time between packets.
pub struct BrowserPage {
    session: Session,
    connection: Connection,
    last_packet: Option<Duration>,
    closed: Option<BrowserExit>,
}

impl BrowserPage {
    /// Wrap a headless session for an in-process browser client.
    pub fn new(mut session: Session) -> io::Result<Self> {
        let connection = Connection::new(&mut session)?;
        Ok(Self {
            session,
            connection,
            last_packet: None,
            closed: None,
        })
    }

    pub const fn session(&self) -> &Session {
        &self.session
    }

    pub const fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// Whether the client has connected and not yet left.
    pub const fn connected(&self) -> bool {
        self.connection.connected() && self.closed.is_none()
    }

    /// Answer one client packet.
    ///
    /// `now` is the host's monotonic time; the session clock advances by the
    /// time between accepted packets. Apply application actions in `dispatch`
    /// before the frame is produced, as with [`BrowserHost::serve`].
    pub fn handle(
        &mut self,
        packet: &[u8],
        now: Duration,
        mut dispatch: impl FnMut(&mut Session, &RoutedInput) -> Result<(), Error>,
    ) -> io::Result<PageResponse> {
        if let Some(exit) = self.closed {
            return Ok(PageResponse::Closed(exit));
        }
        if packet.len() > MAX_MESSAGE {
            return Ok(PageResponse::Rejected {
                status: 413,
                message: "request length is missing or exceeds the limit",
            });
        }
        let last = &mut self.last_packet;
        let reply = self.connection.handle(
            &mut self.session,
            packet,
            || {
                let elapsed = now.saturating_sub(last.unwrap_or(now));
                *last = Some(now);
                elapsed
            },
            &mut dispatch,
        )?;
        Ok(match reply {
            Reply::Frame(body) => {
                PageResponse::Frame(String::from_utf8(body).expect("frame responses are JSON text"))
            }
            Reply::Rejected(status, message) => PageResponse::Rejected { status, message },
            Reply::Disconnected => self.close_with(BrowserExit::ClientDisconnected),
            Reply::ProtocolError => self.close_with(BrowserExit::ProtocolError),
        })
    }

    fn close_with(&mut self, exit: BrowserExit) -> PageResponse {
        self.closed = Some(exit);
        PageResponse::Closed(exit)
    }

    /// Close the session.
    pub fn close(mut self) -> Result<(), Error> {
        self.session.close()
    }
}

#[derive(Default)]
struct ClientState {
    connected: bool,
    sequence: u64,
    last_view: Option<(Frame, Option<Cursor>)>,
    /// Image ids whose data the page already holds.
    sent_images: std::collections::HashSet<u64>,
}

#[derive(Serialize)]
struct BrowserCell<'a> {
    symbol: &'a str,
    width: u16,
    foreground: String,
    background: String,
    bold: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    attributes: Option<BrowserAttributes>,
}

#[derive(Serialize)]
struct BrowserAttributes {
    dim: bool,
    italic: bool,
    overline: bool,
    reverse: bool,
    hidden: bool,
    strike: bool,
    underline: &'static str,
    underline_color: Option<String>,
    blink: &'static str,
}

impl BrowserAttributes {
    fn from_cell(attr: TextAttributes) -> Option<Self> {
        if attr == TextAttributes::default() {
            return None;
        }
        Some(Self {
            dim: attr.dim,
            italic: attr.italic,
            overline: attr.overline,
            reverse: attr.reverse,
            hidden: attr.hidden,
            strike: attr.strike,
            underline: match attr.underline {
                Underline::None => "none",
                Underline::Single => "single",
                Underline::Double => "double",
            },
            underline_color: (attr.underline_color != Color::Default)
                .then(|| crate::authoring::css_color(attr.underline_color, true)),
            blink: match attr.blink {
                Blink::None => "none",
                Blink::Slow => "slow",
                Blink::Rapid => "rapid",
            },
        })
    }
}

impl ClientState {
    fn frame_response(&mut self, session: &mut Session, result: Value) -> io::Result<Vec<u8>> {
        let frame = session.draw().map_err(io::Error::other)?;
        let cursor = session.cursor().map_err(io::Error::other)?;
        let changed = self
            .last_view
            .as_ref()
            .is_none_or(|(old, old_cursor)| old != &frame || *old_cursor != cursor);
        let view = if changed {
            let columns = usize::from(frame.size().columns);
            let cells: Vec<_> = frame
                .cells()
                .iter()
                .enumerate()
                .map(|(index, cell)| BrowserCell {
                    symbol: &cell.symbol,
                    width: cell.width,
                    foreground: crate::authoring::css_color(cell.style.foreground, true),
                    background: crate::authoring::css_color(cell.style.background, false),
                    bold: cell.style.bold,
                    attributes: BrowserAttributes::from_cell(
                        frame
                            .text_attributes((index % columns) as u16, (index / columns) as u16)
                            .expect("frame bounds"),
                    ),
                })
                .collect();
            let (images, sources) = self.image_layer(session, &frame);
            let mut view = json!({ "columns": frame.size().columns, "rows": frame.size().rows, "cells": cells, "cursor": cursor });
            if let Some(caret) = frame.caret() {
                // Where the page places its input-method textarea (ABI 1.NEXT).
                view["caret"] =
                    json!({"column": caret.column, "row": caret.row, "width": caret.width});
            }
            if !images.is_empty() {
                view["images"] = Value::Array(images);
                view["image_sources"] = Value::Object(sources);
            }
            view
        } else {
            Value::Null
        };
        let pointer = session.pointer_shape_for(&frame);
        self.last_view = Some((frame, cursor));
        let clipboard = session
            .browser_effects
            .as_mut()
            .and_then(|effects| effects.clipboard.take());
        let mut payload = json!({
            "version": 1, "sequence": self.sequence, "input": session.input_modes().map_err(io::Error::other)?,
            "frame": view, "routed": result, "pointer": pointer,
        });
        if let Some(text) = clipboard {
            payload["clipboard"] = Value::String(text);
        }
        Ok(payload.to_string().into_bytes())
    }
}

impl ClientState {
    /// Unobstructed images that do not force cells, positioned in pixels, and
    /// the data of images the page has not received yet.
    fn image_layer(
        &mut self,
        session: &Session,
        frame: &Frame,
    ) -> (Vec<Value>, serde_json::Map<String, Value>) {
        let protocol = session.image_protocol();
        let mut sources = serde_json::Map::new();
        let images = frame
            .image_placements()
            .iter()
            .filter(|placement| {
                placement.view.protocol().resolve(protocol) != crate::ImageProtocol::Cells
                    && !placement.visible.empty()
                    && placement.unobstructed(frame)
            })
            .map(|placement| {
                let image = placement.view.image();
                let id = format!("{:016x}", image.id());
                if self.sent_images.insert(image.id()) {
                    sources.insert(id.clone(), Value::String(image.data_uri()));
                }
                let [x, y, width, height] = placement.pixel_rect((8, 16));
                let clip = placement.visible;
                json!({
                    "key": placement.key, "id": id, "alt": placement.view.alt(),
                    "clip": {"x": clip.x * 8, "y": clip.y * 16, "width": u32::from(clip.width) * 8, "height": u32::from(clip.height) * 16},
                    "rect": {"x": x, "y": y, "width": width, "height": height},
                })
            })
            .collect();
        (images, sources)
    }
}

fn apply(
    session: &mut Session,
    message: Message,
    supported: InputModes,
    dispatch: &mut impl FnMut(&mut Session, &RoutedInput) -> Result<(), Error>,
) -> Result<Value, Error> {
    let (input, outside_viewport) = match message {
        Message::Connect {
            input,
            columns,
            rows,
        } => {
            session.configure_input_modes(InputModes {
                mouse: input.mouse && supported.mouse,
                paste: input.paste && supported.paste,
                focus: input.focus && supported.focus,
                key_phases: input.key_phases && supported.key_phases,
            })?;
            (InteractionInput::Resize { columns, rows }, false)
        }
        Message::Input {
            input,
            outside_viewport,
        } => (input, outside_viewport),
        _ => return Ok(Value::Null),
    };
    // Chromium grants clipboard writes after a key press or pointer button activation.
    // The grant covers routing, where a screen selection copy runs, and the dispatch.
    let gesture = match &input {
        InteractionInput::Key { phase, .. } => *phase != crate::KeyPhase::Release,
        InteractionInput::Pointer { pointer, .. } => matches!(
            pointer,
            crate::PointerKind::Down(_) | crate::PointerKind::Up(_)
        ),
        _ => false,
    };
    if !session.queue_interaction(input, outside_viewport)? {
        return Ok(Value::Null);
    }
    if let Some(effects) = &mut session.browser_effects {
        effects.gesture = gesture;
    }
    let dispatched = session
        .poll_interaction(Duration::ZERO)
        .and_then(|routed| match routed {
            Some(routed) => dispatch(session, &routed).map(|()| Some(routed)),
            None => Ok(None),
        });
    if let Some(effects) = &mut session.browser_effects {
        effects.gesture = false;
    }
    let Some(routed) = dispatched? else {
        return Ok(Value::Null);
    };
    Ok(
        json!({"input": routed.input, "target": routed.target, "outcome": crate::document::event(routed.outcome)}),
    )
}

fn valid_size(columns: u16, rows: u16) -> bool {
    (1..=MAX_COLUMNS).contains(&columns) && (1..=MAX_ROWS).contains(&rows)
}
