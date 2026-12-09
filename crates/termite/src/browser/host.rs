//! The browser protocol served to Chromium over a local HTTP socket.

use std::{
    fmt::Write,
    io,
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

use tiny_http::{Header, Method, Request, Response, Server};

use super::{BrowserExit, Connection, MAX_MESSAGE, Reply, UNSUPPORTED_VERSION};
use crate::{Error, RoutedInput, Session};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(120);
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// A local HTTP server that shows one session in a browser tab.
///
/// It listens on an ephemeral loopback port and serves one session URL with a random access token.
pub struct BrowserHost {
    server: Server,
    origin: String,
    authority: String,
    token: String,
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

    /// The session URL, with its access token, to open in a browser.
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
        let mut connection = Connection::new(session)?;
        // Clocks show the host's local time; the heartbeat repaints them.
        session.use_host_wall_time();
        let mut last_activity = Instant::now();
        loop {
            let timeout = if connection.connected() {
                DISCONNECT_TIMEOUT
            } else {
                CONNECT_TIMEOUT
            };
            let remaining = timeout.saturating_sub(last_activity.elapsed());
            if remaining.is_zero() {
                return Ok(BrowserExit::ConnectionExpired);
            }
            // A running inspector gets answers between browser requests.
            let wait = if session.devtools_serving() {
                session.service_devtools().map_err(io::Error::other)?;
                remaining.min(crate::devtools::SERVICE_INTERVAL)
            } else {
                remaining
            };
            let Some(mut request) = self.server.recv_timeout(wait)? else {
                if wait < remaining {
                    continue;
                }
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
            let body = match read_body(&mut request) {
                Ok(body) => body,
                Err((code, message)) => {
                    let _ = send_error(request, code, message);
                    continue;
                }
            };
            let reply = connection.handle(
                session,
                &body,
                || {
                    let elapsed = last_activity.elapsed();
                    last_activity = Instant::now();
                    elapsed
                },
                dispatch,
            )?;
            match reply {
                Reply::Frame(payload) => {
                    if send(request, 200, "application/json", payload).is_err() {
                        return Ok(BrowserExit::ClientDisconnected);
                    }
                }
                Reply::Rejected(code, message) => {
                    let _ = send_error(request, code, message);
                }
                Reply::Disconnected => {
                    let _ = send(request, 200, "application/json", b"null".to_vec());
                    return Ok(BrowserExit::ClientDisconnected);
                }
                Reply::ProtocolError => {
                    let _ = send_error(request, 400, UNSUPPORTED_VERSION);
                    return Ok(BrowserExit::ProtocolError);
                }
            }
        }
    }
}

fn read_body(request: &mut Request) -> Result<Vec<u8>, (u16, &'static str)> {
    let length = request
        .body_length()
        .filter(|size| *size <= MAX_MESSAGE)
        .ok_or((413, "request length is missing or exceeds the limit"))?;
    let mut buffer = vec![0_u8; length];
    request
        .as_reader()
        .read_exact(&mut buffer)
        .map_err(|_| (400, "incomplete request"))?;
    Ok(buffer)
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
