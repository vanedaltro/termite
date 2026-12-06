//! An async dashboard on Tokio. Three tasks "fetch" latency samples from
//! simulated services: each waits on `tokio::time` for a varying network
//! delay, then posts a JSON payload back to the UI loop through a cloneable
//! [`Waker`]. The loop awaits [`AsyncSession::next_event`], appends each
//! sample to a live chart and updates the status line, so the UI stays
//! responsive while requests are in flight. No real network is used.
//!
//! Run with `cargo run -p termite-tui --features tokio --example async_dashboard`.
//! Escape or `q` exits. `--headless N` runs without a terminal, stops after
//! N samples and prints the final frame as text.

use std::time::{Duration, Instant};

use termite::{
    AsyncSession, BindingScope, ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind,
    ChartLegend, ChartLegendLimit, ChartLegendPosition, ChartLive, ChartPresentation,
    ChartTimeLabels, Color, Error, Event, KeyBinding, KeySymbol, MarkerMode, Modifiers, Node,
    Property, RichText, Session, SessionEvent, Shortcut, Size, TextStyle, Theme, Update, Waker,
};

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

/// A simulated backend: its name, how often it is polled, its typical
/// latency in milliseconds and a chart color.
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

/// A repeatable, jittery latency for request `tick` of a service.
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

fn view() -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Service latency (Tokio tasks)").identified("title"),
            Node::chart_presentation(CHART, chart())
                .identified("chart")
                .with_border_title(RichText::plain("Response time, last 20 s")),
            Node::label(STATUS, "Waiting for the first responses").identified("status"),
            Node::label(3, "Escape or q exits").identified("hint"),
        ],
    )
    .identified("dashboard")
}

/// Poll one service forever: wait for its next slot, "send" the request,
/// wait out the simulated network delay and post the response.
async fn poll_service(index: usize, waker: Waker) {
    let service = &SERVICES[index];
    let mut interval = tokio::time::interval(service.period);
    for tick in 0.. {
        interval.tick().await;
        let latency = latency(service, tick);
        tokio::time::sleep(Duration::from_millis(latency)).await;
        let payload = serde_json::json!({ "latency_ms": latency, "request": tick }).to_string();
        if waker.post(index as u64, Some(payload)).is_err() {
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
    latest: &mut [Option<u64>; 3],
) -> Result<(), Error> {
    let response: serde_json::Value =
        serde_json::from_str(payload).expect("the tasks post valid JSON");
    let latency = response["latency_ms"].as_u64().unwrap_or_default();
    latest[index] = Some(latency);
    session.append_chart_points(CHART, SERVICES[index].name, &[(elapsed, latency as f64)])?;
    let status = SERVICES
        .iter()
        .zip(latest.iter())
        .map(|(service, latency)| match latency {
            Some(latency) => format!("{} {latency} ms", service.name),
            None => format!("{} pending", service.name),
        })
        .collect::<Vec<_>>()
        .join("  ·  ");
    session.update(&[Update {
        key: STATUS,
        property: Property::Text(status),
    }])?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().collect();
    let headless = arguments
        .iter()
        .position(|argument| argument == "--headless")
        .map(|index| {
            arguments
                .get(index + 1)
                .and_then(|count| count.parse::<u64>().ok())
                .unwrap_or(30)
        });
    let session = match headless {
        Some(_) => Session::headless(Size::new(72, 20), Theme::default())?,
        None => Session::live(Theme::default())?,
    };
    let mut ui = AsyncSession::new(session);
    ui.set_stylesheet(CSS)?;
    ui.submit(view())?;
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
        .map(|index| ui.spawn(move |waker| poll_service(index, waker)))
        .collect();

    let started = Instant::now();
    let mut latest = [None; 3];
    let mut samples = 0;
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
        if headless.is_some_and(|count| samples >= count) {
            println!("{}", frame.snapshot_text());
            break;
        }
    }
    for fetcher in fetchers {
        fetcher.abort();
    }
    ui.into_inner().close()
}
