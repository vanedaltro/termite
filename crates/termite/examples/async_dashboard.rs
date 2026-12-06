//! An async dashboard on Tokio that measures real HTTP requests.
//!
//! The example starts a tiny HTTP/1.1 JSON server on `127.0.0.1` (an
//! ephemeral port, [`tokio::net::TcpListener`]) that answers for three
//! services, each with its own varying latency. Three Tokio tasks fetch from
//! it over TCP with a minimal hand-written HTTP client
//! ([`tokio::net::TcpStream`]), time each round trip and post the result
//! back to the UI loop through a cloneable [`Waker`]. The loop awaits
//! [`AsyncSession::next_event`], appends each sample to a live chart and
//! updates the status line, so the UI stays responsive while requests are in
//! flight.
//!
//! Run with `cargo run -p termite-tui --features tokio --example async_dashboard`.
//! Escape or `q` exits. `--headless N` runs without a terminal, stops after
//! N samples and prints the final frame as text. `--url http://host[:port]/path`
//! skips the local server and makes the three tasks fetch that URL instead
//! (plain HTTP only: there is no TLS, so `https://` URLs are refused).

use std::io;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use termite::{
    AsyncSession, BindingScope, ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind,
    ChartLegend, ChartLegendLimit, ChartLegendPosition, ChartLive, ChartPresentation,
    ChartTimeLabels, Color, Error, Event, KeyBinding, KeySymbol, MarkerMode, Modifiers, Node,
    Property, RichText, Session, SessionEvent, Shortcut, Size, TextStyle, Theme, Update, Waker,
};
use tokio::net::{TcpListener, TcpStream};

const CSS: &str = "
    #dashboard { background: #0a1020; padding: 0 1; }
    #title { height: 1; color: #e6eefb; bold: true; }
    #chart { border: round #32476b; color: #32476b; padding: 0 1; height: 14; margin-top: 1; }
    #status { height: 1; color: #81b8ff; margin-top: 1; }
    #hint { height: 1; color: #8298b8; }
";

const CHART: u64 = 20;
const STATUS: u64 = 30;
const QUIT: u64 = 1;

/// The window of history the chart shows, in seconds.
const SPAN: f64 = 20.0;

/// A backend of the local server: its name, how often it is polled, its
/// typical latency in milliseconds and a chart color.
struct Service {
    name: &'static str,
    period: Duration,
    latency: u64,
    color: Color,
}

const SERVICES: [Service; 3] = [
    Service {
        name: "api",
        period: Duration::from_millis(250),
        latency: 40,
        color: Color::Rgb(103, 232, 192),
    },
    Service {
        name: "search",
        period: Duration::from_millis(400),
        latency: 90,
        color: Color::Rgb(255, 201, 120),
    },
    Service {
        name: "billing",
        period: Duration::from_millis(600),
        latency: 140,
        color: Color::Rgb(129, 184, 255),
    },
];

fn style(color: Color) -> TextStyle {
    TextStyle {
        foreground: Some(color),
        ..TextStyle::default()
    }
}

/// A repeatable, jittery latency the server adds to request `tick` of a service.
fn latency(service: &Service, tick: u64) -> u64 {
    let t = tick as f64;
    let wave = (t / 5.0).sin() * 0.35 + (t * 1.7).sin().powi(3) * 0.25;
    (service.latency as f64 * (1.0 + wave)).max(5.0) as u64
}

fn chart() -> ChartPresentation {
    let y = ChartAxis::new(0.0, 250.0)
        .with_ticks(["0", "125", "250 ms"].map(RichText::plain))
        .with_alignment(ChartAlignment::End)
        .with_style(style(Color::Rgb(130, 152, 184)));
    let x = ChartAxis::new(0.0, SPAN)
        .with_alignment(ChartAlignment::Center)
        .with_style(style(Color::Rgb(130, 152, 184)));
    let mut chart = ChartPresentation::new(12, x, y)
        .with_live(
            ChartLive::default()
                .with_capacity(400)
                .following()
                .with_time_labels(ChartTimeLabels::Elapsed, 4),
        )
        .with_legend(
            ChartLegend::new(ChartLegendPosition::TopLeft)
                .with_width(ChartLegendLimit::Uncapped)
                .with_height(ChartLegendLimit::Uncapped),
        );
    for service in &SERVICES {
        chart = chart.with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, [])
                .with_name(RichText::plain(service.name))
                .with_marker(MarkerMode::Braille)
                .with_style(style(service.color)),
        );
    }
    chart
}

fn view(source: &str) -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Service latency (HTTP over TCP, Tokio tasks)").identified("title"),
            Node::chart_presentation(CHART, chart())
                .identified("chart")
                .with_border_title(RichText::plain("Response time, last 20 s")),
            Node::label(STATUS, "Waiting for the first responses").identified("status"),
            Node::label(3, format!("{source}  ·  Escape or q exits")).identified("hint"),
        ],
    )
    .identified("dashboard")
}

// ─── The local HTTP server ───────────────────────────────────────────────────

/// The largest request head the server reads and the largest response the
/// client accepts, so a misbehaving peer cannot exhaust memory.
const MAX_HEAD: usize = 8 * 1024;
const MAX_RESPONSE: usize = 1024 * 1024;

/// How long one request may take before the client gives up.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Bind the JSON server to an ephemeral port on 127.0.0.1 and serve it on
/// the Tokio runtime; returns its address.
async fn start_server() -> io::Result<SocketAddr> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    tokio::spawn(async move {
                        // A client that disconnects early is not an error here.
                        let _ = answer(stream).await;
                    });
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    });
    Ok(address)
}

/// Answer one request: `GET /service/<name>?request=<n>` waits out the
/// service's latency for request `n` and returns it as JSON.
async fn answer(stream: TcpStream) -> io::Result<()> {
    let mut request = Vec::new();
    while find(&request, b"\r\n\r\n").is_none() {
        if request.len() > MAX_HEAD || read_some(&stream, &mut request).await? == 0 {
            return Ok(());
        }
    }
    let head = String::from_utf8_lossy(&request);
    let target = head
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("GET "))
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let service = path
        .strip_prefix("/service/")
        .and_then(|name| SERVICES.iter().find(|service| service.name == name));
    let (status, body) = match service {
        Some(service) => {
            let tick = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("request="))
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or_default();
            let latency = latency(service, tick);
            tokio::time::sleep(Duration::from_millis(latency)).await;
            let body = serde_json::json!({
                "service": service.name, "request": tick, "server_latency_ms": latency,
            });
            ("200 OK", body.to_string())
        }
        None => ("404 Not Found", r#"{"error":"unknown service"}"#.to_owned()),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    write_all(&stream, response.as_bytes()).await
}

// ─── A minimal HTTP/1.1 client ───────────────────────────────────────────────

/// Where a task sends its requests.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    host: String,
    port: u16,
    path: String,
}

/// Parse `http://host[:port][/path]`. There is no TLS, so `https://` is refused.
fn parse_url(url: &str) -> Result<Target, String> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        if url.starts_with("https://") {
            "https:// is not supported: the example speaks plain HTTP/1.1 (no TLS)".to_owned()
        } else {
            format!("{url:?} is not an http:// URL")
        }
    })?;
    let (authority, path) = match rest.find(['/', '?']) {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    let path = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(':') => {
            let port = port
                .parse::<u16>()
                .map_err(|_| format!("invalid port {port:?} in {url:?}"))?;
            (host, port)
        }
        _ => (authority, 80),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || host.contains('@') {
        return Err(format!("{url:?} has no usable host"));
    }
    Ok(Target {
        host: host.to_owned(),
        port,
        path,
    })
}

/// A parsed response: the status code and the decoded body.
#[derive(Debug, PartialEq, Eq)]
struct Response {
    status: u16,
    body: Vec<u8>,
}

/// Send `GET target` and read the whole response (the request asks the
/// server to close the connection when it is done).
async fn fetch(target: &Target) -> Result<Response, String> {
    let exchange = async {
        let stream = TcpStream::connect((target.host.as_str(), target.port))
            .await
            .map_err(|error| format!("connect: {error}"))?;
        let host = match (target.port, target.host.contains(':')) {
            (80, false) => target.host.clone(),
            (80, true) => format!("[{}]", target.host),
            (port, false) => format!("{}:{port}", target.host),
            (port, true) => format!("[{}]:{port}", target.host),
        };
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: termite-async-dashboard\r\n\
             Accept: application/json\r\nConnection: close\r\n\r\n",
            target.path
        );
        write_all(&stream, request.as_bytes())
            .await
            .map_err(|error| format!("send: {error}"))?;
        let mut bytes = Vec::new();
        loop {
            if bytes.len() > MAX_RESPONSE {
                return Err("the response is larger than 1 MiB".to_owned());
            }
            match read_some(&stream, &mut bytes).await {
                Ok(0) => break,
                Ok(_) => {}
                // Some servers reset instead of closing after a complete reply.
                Err(error)
                    if !bytes.is_empty() && error.kind() == io::ErrorKind::ConnectionReset =>
                {
                    break;
                }
                Err(error) => return Err(format!("receive: {error}")),
            }
        }
        parse_response(&bytes)
    };
    tokio::time::timeout(REQUEST_TIMEOUT, exchange)
        .await
        .map_err(|_| format!("no response within {} s", REQUEST_TIMEOUT.as_secs()))?
}

/// Split a complete HTTP/1.x response into its status and body, decoding a
/// chunked body and honoring `Content-Length`.
fn parse_response(bytes: &[u8]) -> Result<Response, String> {
    let end = find(bytes, b"\r\n\r\n").ok_or("the response has no complete header")?;
    let head = std::str::from_utf8(&bytes[..end]).map_err(|_| "the header is not UTF-8")?;
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let status = status_line
        .strip_prefix("HTTP/1.")
        .and_then(|rest| rest.get(2..5))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| format!("unexpected status line {status_line:?}"))?;
    let mut length = None;
    let mut chunked = false;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| "invalid Content-Length")?,
            );
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            chunked = value.to_ascii_lowercase().contains("chunked");
        }
    }
    let rest = &bytes[end + 4..];
    let body = if chunked {
        decode_chunked(rest)?
    } else if let Some(length) = length {
        rest.get(..length)
            .ok_or("the body is shorter than its Content-Length")?
            .to_vec()
    } else {
        rest.to_vec()
    };
    Ok(Response { status, body })
}

fn decode_chunked(mut rest: &[u8]) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    loop {
        let line_end = find(rest, b"\r\n").ok_or("a chunk size line is incomplete")?;
        let line = std::str::from_utf8(&rest[..line_end]).map_err(|_| "invalid chunk size")?;
        let size = usize::from_str_radix(line.split(';').next().unwrap_or_default().trim(), 16)
            .map_err(|_| format!("invalid chunk size {line:?}"))?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Ok(body);
        }
        let chunk = rest.get(..size).ok_or("a chunk is incomplete")?;
        body.extend_from_slice(chunk);
        rest = rest.get(size + 2..).ok_or("a chunk is incomplete")?;
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Read what is available into `buffer`; 0 means the peer closed.
async fn read_some(stream: &TcpStream, buffer: &mut Vec<u8>) -> io::Result<usize> {
    let mut chunk = [0; 4096];
    loop {
        stream.readable().await?;
        match stream.try_read(&mut chunk) {
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                return Ok(read);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error),
        }
    }
}

async fn write_all(stream: &TcpStream, mut bytes: &[u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        stream.writable().await?;
        match stream.try_write(bytes) {
            Ok(written) => bytes = &bytes[written..],
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

// ─── The dashboard ───────────────────────────────────────────────────────────

/// Where the tasks fetch from: the local server (one path per service) or
/// one external URL for all three.
#[derive(Clone, Debug)]
enum Source {
    Local(SocketAddr),
    External(Target),
}

impl Source {
    fn target(&self, index: usize, tick: u64) -> Target {
        match self {
            Self::Local(address) => Target {
                host: address.ip().to_string(),
                port: address.port(),
                path: format!("/service/{}?request={tick}", SERVICES[index].name),
            },
            Self::External(target) => target.clone(),
        }
    }

    fn describe(&self) -> String {
        match self {
            Self::Local(address) => format!("Local server http://{address}"),
            Self::External(target) => {
                format!(
                    "Fetching http://{}:{}{}",
                    target.host, target.port, target.path
                )
            }
        }
    }
}

/// Poll one service forever: wait for its next slot, send the request over
/// TCP, time the round trip and post the result.
async fn poll_service(index: usize, source: Source, waker: Waker) {
    let service = &SERVICES[index];
    let mut interval = tokio::time::interval(service.period);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    for tick in 0.. {
        interval.tick().await;
        let started = Instant::now();
        let payload = match fetch(&source.target(index, tick)).await {
            Ok(response) if response.status == 200 => serde_json::json!({
                "latency_ms": started.elapsed().as_millis() as u64,
                "request": tick,
                "bytes": response.body.len(),
            }),
            Ok(response) => serde_json::json!({
                "error": format!("HTTP {}", response.status), "request": tick,
            }),
            Err(error) => serde_json::json!({ "error": error, "request": tick }),
        };
        if waker.post(index as u64, Some(payload.to_string())).is_err() {
            // The session closed: stop fetching.
            return;
        }
    }
}

/// Apply one posted response to the chart and the status line.
fn apply(
    session: &mut Session,
    index: usize,
    payload: &str,
    elapsed: f64,
    latest: &mut [String; 3],
) -> Result<(), Error> {
    let response: serde_json::Value =
        serde_json::from_str(payload).expect("the tasks post valid JSON");
    let name = SERVICES[index].name;
    latest[index] = match response["latency_ms"].as_u64() {
        Some(latency) => {
            session.append_chart_points(CHART, name, &[(elapsed, latency as f64)])?;
            format!("{name} {latency} ms")
        }
        None => format!("{name} {}", response["error"].as_str().unwrap_or("error")),
    };
    session.update(&[Update {
        key: STATUS,
        property: Property::Text(latest.join("  ·  ")),
    }])?;
    Ok(())
}

/// Command-line options: `--headless N` and `--url http://...`.
struct Options {
    headless: Option<u64>,
    url: Option<Target>,
}

fn options(arguments: &[String]) -> Result<Options, String> {
    let value = |flag: &str| {
        arguments
            .iter()
            .position(|argument| argument == flag)
            .map(|index| arguments.get(index + 1).cloned().unwrap_or_default())
    };
    let headless = value("--headless").map(|count| count.parse::<u64>().unwrap_or(30));
    let url = value("--url").map(|url| parse_url(&url)).transpose()?;
    Ok(Options { headless, url })
}

/// Run the dashboard; in headless mode return the final frame as text.
async fn run(options: Options) -> Result<Option<String>, Error> {
    let source = match options.url {
        Some(target) => Source::External(target),
        None => Source::Local(start_server().await?),
    };
    let session = match options.headless {
        Some(_) => Session::headless(Size::new(72, 20), Theme::default())?,
        None => Session::live(Theme::default())?,
    };
    let mut ui = AsyncSession::new(session);
    ui.set_stylesheet(CSS)?;
    ui.submit(view(&source.describe()))?;
    ui.bind_key(
        BindingScope::Global,
        KeyBinding {
            shortcut: Shortcut {
                key: KeySymbol::Character('q'),
                modifiers: Modifiers::default(),
            },
            action: QUIT,
            label: "Exit".into(),
            priority: 0,
            repeat: false,
            id: None,
        },
    )?;
    let fetchers: Vec<_> = (0..SERVICES.len())
        .map(|index| {
            let source = source.clone();
            ui.spawn(move |waker| poll_service(index, source, waker))
        })
        .collect();

    let started = Instant::now();
    let mut latest = SERVICES.map(|service| format!("{} pending", service.name));
    let mut samples = 0;
    let mut output = None;
    ui.draw()?;
    loop {
        match ui.next_event().await? {
            SessionEvent::Input(routed)
                if matches!(routed.outcome, Event::Quit | Event::Action(QUIT)) =>
            {
                break;
            }
            SessionEvent::Posted(message) => {
                let elapsed = started.elapsed().as_secs_f64();
                let payload = message.payload.unwrap_or_default();
                apply(
                    &mut ui,
                    message.tag as usize,
                    &payload,
                    elapsed,
                    &mut latest,
                )?;
                samples += 1;
            }
            _ => {}
        }
        let frame = ui.draw()?;
        if options.headless.is_some_and(|count| samples >= count) {
            output = Some(frame.snapshot_text());
            break;
        }
    }
    for fetcher in fetchers {
        fetcher.abort();
    }
    ui.into_inner().close()?;
    Ok(output)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().collect();
    let options = match options(&arguments) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("async_dashboard: {message}");
            std::process::exit(2);
        }
    };
    if let Some(frame) = run(options).await? {
        println!("{frame}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_client_fetches_json_from_the_server_over_loopback() {
        let address = start_server().await.unwrap();
        let source = Source::Local(address);
        let target = source.target(1, 7);
        assert_eq!(target.path, "/service/search?request=7");
        let started = Instant::now();
        let response = fetch(&target).await.unwrap();
        let expected = latency(&SERVICES[1], 7);
        assert!(started.elapsed() >= Duration::from_millis(expected));
        assert_eq!(response.status, 200);
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "service": "search", "request": 7, "server_latency_ms": expected,
            })
        );
        // The server answers concurrent requests on separate tasks.
        let requests: Vec<_> = (0..8)
            .map(|_| {
                let target = source.target(2, 0);
                tokio::spawn(async move { fetch(&target).await })
            })
            .collect();
        for request in requests {
            assert_eq!(request.await.unwrap().unwrap().status, 200);
        }

        let missing = Target {
            path: "/service/nope".into(),
            ..target
        };
        assert_eq!(fetch(&missing).await.unwrap().status, 404);
    }

    #[tokio::test]
    async fn the_headless_dashboard_charts_real_responses() {
        let frame = run(Options {
            headless: Some(6),
            url: None,
        })
        .await
        .unwrap()
        .unwrap();
        assert!(frame.contains("HTTP over TCP"), "{frame}");
        assert!(frame.contains("Local server http://127.0.0.1:"), "{frame}");
        assert!(frame.contains("api ") && frame.contains(" ms"), "{frame}");
    }

    #[tokio::test]
    async fn an_external_url_that_refuses_connections_is_reported() {
        // Bind and drop a listener to find a port nothing listens on.
        let port = TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let url = format!("http://127.0.0.1:{port}/health");
        let frame = run(Options {
            headless: Some(3),
            url: Some(parse_url(&url).unwrap()),
        })
        .await
        .unwrap()
        .unwrap();
        assert!(frame.contains(&format!("Fetching {url}")), "{frame}");
        assert!(frame.contains("connect: "), "{frame}");
    }

    #[test]
    fn urls_are_plain_http_only() {
        assert_eq!(
            parse_url("http://example.com").unwrap(),
            Target {
                host: "example.com".into(),
                port: 80,
                path: "/".into()
            }
        );
        assert_eq!(
            parse_url("http://127.0.0.1:8080/api/health?x=1").unwrap(),
            Target {
                host: "127.0.0.1".into(),
                port: 8080,
                path: "/api/health?x=1".into()
            }
        );
        assert_eq!(parse_url("http://[::1]:9000/").unwrap().host, "::1");
        assert_eq!(parse_url("http://host?q").unwrap().path, "/?q");
        assert!(
            parse_url("https://example.com")
                .unwrap_err()
                .contains("no TLS")
        );
        assert!(parse_url("ftp://example.com").is_err());
        assert!(parse_url("http://host:http/").is_err());
        assert!(parse_url("http:///path").is_err());
    }

    #[test]
    fn responses_decode_content_length_and_chunked_bodies() {
        let plain = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}trailing";
        assert_eq!(
            parse_response(plain).unwrap(),
            Response {
                status: 200,
                body: b"{}".to_vec()
            }
        );
        let chunked = b"HTTP/1.1 503 Busy\r\ntransfer-encoding: chunked\r\n\r\n\
                        4\r\n{\"a\"\r\n3;ext=1\r\n:1}\r\n0\r\n\r\n";
        assert_eq!(
            parse_response(chunked).unwrap(),
            Response {
                status: 503,
                body: br#"{"a":1}"#.to_vec()
            }
        );
        let until_close = b"HTTP/1.0 200 OK\r\n\r\nbody";
        assert_eq!(parse_response(until_close).unwrap().body, b"body");
        assert!(parse_response(b"HTTP/1.1 200 OK\r\n").is_err());
        assert!(parse_response(b"SSH-2.0\r\n\r\n").is_err());
        assert!(parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort").is_err());
    }
}
