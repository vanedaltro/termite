//! The browser inspector's local HTTP server.
//!
//! The server thread never touches the session. It serves the static
//! inspector page and forwards each authorized API request to the session's
//! owner thread, which answers it while it polls or draws.

use std::{
    fmt::Write,
    io::{self, Read},
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread::JoinHandle,
    time::Duration,
};

use tiny_http::{Header, Method, Request, Response};

const MAX_REQUEST: usize = 1_048_576;
const POLL: Duration = Duration::from_millis(100);
/// How long a request waits for the session to answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
const QUEUE: usize = 16;

static RUNNING: AtomicUsize = AtomicUsize::new(0);

pub(super) fn running() -> usize {
    RUNNING.load(Ordering::SeqCst)
}

/// An API request waiting for the session's answer.
pub(crate) struct Call {
    body: String,
    reply: SyncSender<String>,
}

impl Call {
    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn respond(self, reply: serde_json::Value) {
        // The browser may have given up; the answer is then dropped.
        let _ = self.reply.send(reply.to_string());
    }
}

pub(crate) struct Server {
    url: String,
    stop: Arc<AtomicBool>,
    server: Arc<tiny_http::Server>,
    thread: Option<JoinHandle<()>>,
    calls: Receiver<Call>,
}

impl Server {
    /// Listen on an ephemeral 127.0.0.1 port behind a random token.
    pub(crate) fn start() -> io::Result<Self> {
        let server = tiny_http::Server::http((Ipv4Addr::LOCALHOST, 0)).map_err(io::Error::other)?;
        let SocketAddr::V4(address) = server
            .server_addr()
            .to_ip()
            .ok_or_else(|| io::Error::other("IPv4 listener"))?
        else {
            return Err(io::Error::other("IPv4 listener"));
        };
        let mut random = [0_u8; 24];
        getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
        let mut token = String::with_capacity(random.len() * 2);
        for byte in random {
            write!(token, "{byte:02x}").expect("String write");
        }
        let authority = address.to_string();
        let origin = format!("http://{authority}");
        let url = format!("{origin}/#{token}");
        let server = Arc::new(server);
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, calls) = mpsc::sync_channel(QUEUE);
        let access = Access {
            authority,
            origin,
            token,
        };
        RUNNING.fetch_add(1, Ordering::SeqCst);
        let thread = std::thread::Builder::new()
            .name("termite-devtools".into())
            .spawn({
                let server = Arc::clone(&server);
                let stop = Arc::clone(&stop);
                move || {
                    serve(&server, &stop, &access, &sender);
                    RUNNING.fetch_sub(1, Ordering::SeqCst);
                }
            });
        let thread = match thread {
            Ok(thread) => thread,
            Err(error) => {
                RUNNING.fetch_sub(1, Ordering::SeqCst);
                return Err(error);
            }
        };
        Ok(Self {
            url,
            stop,
            server,
            thread: Some(thread),
            calls,
        })
    }

    pub(crate) fn url(&self) -> String {
        self.url.clone()
    }

    pub(crate) fn next_call(&self) -> Option<Call> {
        match self.calls.try_recv() {
            Ok(call) => Some(call),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => None,
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.server.unblock();
        // Answer waiting requests so the thread does not wait for them.
        while let Ok(call) = self.calls.try_recv() {
            call.respond(serde_json::json!({ "error": "devtools stopped" }));
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Access {
    authority: String,
    origin: String,
    token: String,
}

fn serve(server: &tiny_http::Server, stop: &AtomicBool, access: &Access, calls: &SyncSender<Call>) {
    while !stop.load(Ordering::SeqCst) {
        let request = match server.recv_timeout(POLL) {
            Ok(Some(request)) => request,
            Ok(None) => continue,
            Err(_) => break,
        };
        let _ = handle(request, stop, access, calls);
    }
}

fn handle(
    mut request: Request,
    stop: &AtomicBool,
    access: &Access,
    calls: &SyncSender<Call>,
) -> io::Result<()> {
    if header(&request, "Host") != Some(access.authority.as_str()) {
        return send_error(request, 403, "unrecognized host");
    }
    if request.method() == &Method::Get {
        let (content_type, text) = match request.url() {
            "/" => ("text/html; charset=utf-8", include_str!("index.html")),
            "/devtools.js" => (
                "text/javascript; charset=utf-8",
                include_str!("devtools.js"),
            ),
            "/devtools.css" => ("text/css; charset=utf-8", include_str!("devtools.css")),
            _ => return send_error(request, 404, "unknown asset"),
        };
        return send(request, 200, content_type, text.as_bytes().to_vec());
    }
    if request.method() != &Method::Post || request.url() != "/api" {
        return send_error(request, 404, "unknown endpoint");
    }
    if header(&request, "Origin") != Some(access.origin.as_str())
        || !same_token(header(&request, "X-Termite-Token"), &access.token)
    {
        return send_error(request, 403, "devtools authorization failed");
    }
    let Some(length) = request.body_length().filter(|size| *size <= MAX_REQUEST) else {
        return send_error(
            request,
            413,
            "request length is missing or exceeds the limit",
        );
    };
    let mut body = String::with_capacity(length);
    if request
        .as_reader()
        .take(length as u64)
        .read_to_string(&mut body)
        .is_err()
        || body.len() != length
    {
        return send_error(request, 400, "incomplete request");
    }
    let (reply, answer) = mpsc::sync_channel(1);
    if calls.try_send(Call { body, reply }).is_err() {
        return send_error(request, 503, "the session is busy");
    }
    // Wait in short steps so stopping the inspector ends the wait.
    let mut waited = Duration::ZERO;
    loop {
        match answer.recv_timeout(POLL) {
            Ok(text) => return send(request, 200, "application/json", text.into_bytes()),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return send_error(request, 503, "the session closed");
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                waited += POLL;
                if waited >= ANSWER_TIMEOUT || stop.load(Ordering::SeqCst) {
                    return send_error(request, 503, "the session did not answer");
                }
            }
        }
    }
}

fn same_token(offered: Option<&str>, token: &str) -> bool {
    let Some(offered) = offered else {
        return false;
    };
    offered.len() == token.len()
        && offered
            .bytes()
            .zip(token.bytes())
            .fold(0_u8, |difference, (left, right)| {
                difference | (left ^ right)
            })
            == 0
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut matching = request
        .headers()
        .iter()
        .filter(|field| field.field.equiv(name));
    let value = matching.next()?.value.as_str();
    matching.next().is_none().then_some(value)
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
    let mut response = Response::from_data(data).with_status_code(code);
    let headers = [
        ("Content-Type", content_type),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        (
            "Content-Security-Policy",
            "default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
        ),
    ];
    for (name, value) in headers {
        response.add_header(Header::from_bytes(name, value).expect("static response header"));
    }
    request.respond(response)
}
