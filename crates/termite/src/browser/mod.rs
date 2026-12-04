//! Optional browser transport for an owner-thread Termite session.

use std::{
    fmt::Write,
    io,
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::{
    Backend, Blink, Color, Cursor, Error, Frame, InputModes, InteractionInput, RoutedInput,
    Session, TextAttributes, Underline,
};

const MAX_COLUMNS: u16 = 240;
const MAX_ROWS: u16 = 120;
const MAX_MESSAGE: usize = 131_072;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(120);
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(15);

pub struct BrowserHost {
    server: Server,
    origin: String,
    authority: String,
    token: String,
}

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

impl BrowserHost {
    /// Listen on a local ephemeral port and create a single-use session URL.
    pub fn bind() -> io::Result<Self> {
        let server = Server::http((Ipv4Addr::LOCALHOST, 0)).map_err(io::Error::other)?;
        let SocketAddr::V4(addr) = server.server_addr().to_ip().expect("IPv4 listener") else {
            unreachable!("IPv4 listener");
        };
        let authority = addr.to_string();
        let mut random = [0_u8; 24];
        getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
        let mut token = String::with_capacity(random.len() * 2);
        for byte in random {
            write!(token, "{byte:02x}").expect("String write");
        }
        Ok(Self {
            server,
            origin: format!("http://{authority}"),
            authority,
            token,
        })
    }

    pub fn url(&self) -> String {
        format!("{}/#{}", self.origin, self.token)
    }

    /// Run the browser transport on the session's owner thread.
    /// Apply application actions in `dispatch` before the frame is published.
    pub fn serve(
        self,
        mut session: Session,
        mut dispatch: impl FnMut(&mut Session, &RoutedInput) -> Result<(), Error>,
    ) -> io::Result<BrowserExit> {
        let served = self.run(&mut session, &mut dispatch);
        let closed = session.close().map_err(io::Error::other);
        served.and_then(|exit| closed.map(|()| exit))
    }

    fn run(
        &self,
        session: &mut Session,
        dispatch: &mut impl FnMut(&mut Session, &RoutedInput) -> Result<(), Error>,
    ) -> io::Result<BrowserExit> {
        let capabilities = session.transport_capabilities().map_err(io::Error::other)?;
        if capabilities.backend != Backend::Memory {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "browser needs an in-memory session",
            ));
        }
        // Clipboard exports reach the page only from a gesture-triggered dispatch.
        session.browser_effects = Some(Default::default());
        // Clocks show the host's local time; the heartbeat repaints them.
        session.use_host_wall_time();
        // Images that do not force cells show as an image layer over the cells.
        session.browser_images = true;
        let mut client = ClientState::default();
        let mut last_activity = Instant::now();
        loop {
            let timeout = if client.connected {
                DISCONNECT_TIMEOUT
            } else {
                CONNECT_TIMEOUT
            };
            let remaining = timeout.saturating_sub(last_activity.elapsed());
            if remaining.is_zero() {
                return Ok(BrowserExit::ConnectionExpired);
            }
            let Some(mut request) = self.server.recv_timeout(remaining)? else {
                return Ok(BrowserExit::ConnectionExpired);
            };
            if header(&request, "Host") != Some(self.authority.as_str()) {
                let _ = send_error(request, 403, "unrecognized host");
                continue;
            }
            if request.method() == &Method::Get {
                let _ = serve_asset(request);
                continue;
            }
            if request.method() != &Method::Post || request.url() != "/session" {
                let _ = send_error(request, 404, "unknown endpoint");
                continue;
            }
            if header(&request, "Origin") != Some(self.origin.as_str())
                || header(&request, "X-Termite-Token") != Some(self.token.as_str())
            {
                let _ = send_error(request, 403, "browser session authorization failed");
                continue;
            }
            let packet = match read_packet(&mut request) {
                Ok(packet) => packet,
                Err((code, message)) => {
                    let _ = send_error(request, code, message);
                    continue;
                }
            };
            if packet.version != 1 {
                let _ = send_error(request, 400, "unsupported browser protocol version");
                if client.connected {
                    return Ok(BrowserExit::ProtocolError);
                }
                continue;
            }
            if matches!(packet.message, Message::Disconnect) && client.connected {
                let _ = send(request, 200, "application/json", b"null".to_vec());
                return Ok(BrowserExit::ClientDisconnected);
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
                let _ = send_error(request, 409, "invalid session state or viewport");
                continue;
            }
            let elapsed = last_activity.elapsed();
            last_activity = Instant::now();
            if client.connected {
                session.advance_clock(elapsed).map_err(io::Error::other)?;
            }
            let result = apply(session, packet.message, capabilities.input, dispatch)
                .map_err(io::Error::other)?;
            client.connected = true;
            client.sequence = client
                .sequence
                .checked_add(1)
                .ok_or_else(|| io::Error::other("browser sequence exhausted"))?;
            let payload = client.frame_response(session, result)?;
            if send(request, 200, "application/json", payload).is_err() {
                return Ok(BrowserExit::ClientDisconnected);
            }
        }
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

fn read_packet(request: &mut Request) -> Result<Packet, (u16, &'static str)> {
    let length = request
        .body_length()
        .filter(|size| *size <= MAX_MESSAGE)
        .ok_or((413, "request length is missing or exceeds the limit"))?;
    let mut buffer = vec![0_u8; length];
    request
        .as_reader()
        .read_exact(&mut buffer)
        .map_err(|_| (400, "incomplete request"))?;
    serde_json::from_slice(&buffer).map_err(|_| (400, "invalid browser message"))
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut matching = request
        .headers()
        .iter()
        .filter(|field| field.field.equiv(name));
    let value = matching.next()?.value.as_str();
    matching.next().is_none().then_some(value)
}

fn serve_asset(request: Request) -> io::Result<()> {
    let (content_type, text) = match request.url() {
        "/" => ("text/html; charset=utf-8", include_str!("index.html")),
        "/app.js" => ("text/javascript; charset=utf-8", include_str!("app.js")),
        "/style.css" => ("text/css; charset=utf-8", include_str!("style.css")),
        _ => return send_error(request, 404, "unknown asset"),
    };
    send(request, 200, content_type, text.as_bytes().to_vec())
}

fn send_error(request: Request, code: u16, message: &'static str) -> io::Result<()> {
    send(
        request,
        code,
        "text/plain; charset=utf-8",
        message.as_bytes().to_vec(),
    )
}

fn send(request: Request, code: u16, content_type: &'static str, data: Vec<u8>) -> io::Result<()> {
    let response = Response::from_data(data).with_status_code(code);
    let headers = [
        ("Content-Type", content_type),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        (
            "Content-Security-Policy",
            "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-ancestors 'none'",
        ),
    ];
    let mut response = response;
    for (name, value) in headers {
        response.add_header(Header::from_bytes(name, value).expect("static response header"));
    }
    request.respond(response)
}
