//! A live clock and streaming metrics: big-digit text for the time and the
//! current load, a chart whose X axis follows the newest sample, and a
//! rolling sparkline. Each tick appends one point instead of resubmitting
//! the scene, so only the changed cells reach the terminal.
//!
//! Run with `cargo run -p termite-tui --example live`. Escape or `q` exits.
//! `--svg` prints a deterministic frame as SVG. `--pushes N` stops after N
//! ticks and reports each drawn tick on standard error; `--frozen` keeps
//! the clock and the load headline still, which the PTY check uses to
//! isolate the chart.

use std::time::Duration;
use termite::{
    BigText, BigTextFont, BindingScope, ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind,
    ChartLegend, ChartLegendLimit, ChartLegendPosition, ChartLive, ChartPresentation,
    ChartTimeLabels, ClockFormat, Color, Error, Event, KeyBinding, KeySymbol, MarkerMode,
    Modifiers, Node, RichText, Session, Shortcut, Size, Sparkline, SparklineSample, TextAlign,
    TextStyle, Theme,
};

const CSS: &str = "
    #live { background: #0a1020; padding: 0 1; }
    #title { height: 1; color: #e6eefb; bold: true; }
    #headline { layout: horizontal; height: 5; margin-top: 1; }
    #headline > * { width: 1fr; }
    #clock { glyph-color: #67e8c0; }
    #load { glyph-color: #ffc978; }
    #chart { border: round #32476b; color: #32476b; padding: 0 1; height: 12; margin-top: 1; }
    #spark { height: 2; color: #81b8ff; }
    #hint { height: 1; color: #8298b8; }
";

const CLOCK: u64 = 10;
const LOAD: u64 = 11;
const CHART: u64 = 20;
const SPARK: u64 = 30;
const QUIT: u64 = 1;

/// Seconds between ticks; the chart shows the last 30 seconds.
const STEP: f64 = 0.25;
const SPAN: f64 = 30.0;

fn style(color: Color) -> TextStyle {
    TextStyle {
        foreground: Some(color),
        ..TextStyle::default()
    }
}

/// A smooth, repeatable load curve between 10 and 90.
fn load(tick: u64) -> f64 {
    let t = tick as f64 * STEP;
    50.0 + 25.0 * (t / 3.0).sin() + 12.0 * (t / 1.3).sin().powi(3) + 3.0 * (t * 2.1).cos()
}

fn memory(tick: u64) -> f64 {
    let t = tick as f64 * STEP;
    30.0 + 8.0 * (t / 7.0).sin() + (t / 40.0).min(10.0)
}

fn chart() -> ChartPresentation {
    let y = ChartAxis::new(0.0, 100.0)
        .with_ticks(["0", "50", "100"].map(RichText::plain))
        .with_alignment(ChartAlignment::End)
        .with_style(style(Color::Rgb(130, 152, 184)));
    let x = ChartAxis::new(0.0, SPAN)
        .with_alignment(ChartAlignment::Center)
        .with_style(style(Color::Rgb(130, 152, 184)));
    ChartPresentation::new(10, x, y)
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
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Area, [])
                .with_name(RichText::plain("memory"))
                .with_marker(MarkerMode::Braille)
                .with_style(style(Color::Rgb(129, 184, 255))),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, [])
                .with_name(RichText::plain("cpu"))
                .with_marker(MarkerMode::Braille)
                .with_style(style(Color::Rgb(103, 232, 192))),
        )
}

fn view(clock: &str) -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Live metrics").identified("title"),
            Node::row(
                3,
                vec![
                    Node::big_text(CLOCK, BigText::new(clock)).identified("clock"),
                    Node::big_text(
                        LOAD,
                        BigText::new("0%")
                            .with_font(BigTextFont::Half)
                            .with_align(TextAlign::End),
                    )
                    .identified("load"),
                ],
            )
            .identified("headline"),
            Node::chart_presentation(CHART, chart())
                .identified("chart")
                .with_border_title(RichText::plain("Load, last 30 s")),
            Node::sparkline(
                SPARK,
                Sparkline {
                    columns: 58,
                    rows: 2,
                    bounds: Some((0, 100)),
                    ..Sparkline::default()
                },
            )
            .identified("spark"),
            Node::label(4, "Escape or q exits").identified("hint"),
        ],
    )
    .identified("live")
}

/// Append one tick to every series. The payload is one point per series.
/// A frozen headline keeps every change inside the chart and sparkline.
fn push(session: &mut Session, tick: u64, headline: bool) -> Result<(), Error> {
    let x = tick as f64 * STEP;
    let (cpu, mem) = (load(tick), memory(tick));
    session.append_chart_points(CHART, "memory", &[(x, mem)])?;
    session.append_chart_points(CHART, "cpu", &[(x, cpu)])?;
    session.append_sparkline_samples(SPARK, &[SparklineSample::from(cpu.round() as i64)], None)?;
    if headline {
        session.set_big_text(LOAD, format!("{cpu:.0}%"))?;
    }
    Ok(())
}

fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().collect();
    let svg = arguments.iter().any(|argument| argument == "--svg");
    let frozen = svg || arguments.iter().any(|argument| argument == "--frozen");
    let pushes = arguments
        .iter()
        .position(|argument| argument == "--pushes")
        .and_then(|index| arguments.get(index + 1))
        .and_then(|count| count.parse::<u64>().ok());
    let mut session = if svg {
        Session::headless(Size::new(62, 23), Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    let format = ClockFormat::parse("%H:%M:%S").expect("valid clock format");
    let clock = if frozen {
        "10:22:07".to_owned()
    } else {
        format.format(&session.wall_time()?)
    };
    session.set_stylesheet(CSS)?;
    session.submit(view(&clock))?;
    session.bind_key(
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
    let mut tick = 0;
    if svg {
        // Thirty-five seconds of history: the axis has started to slide.
        while tick < 140 {
            push(&mut session, tick, true)?;
            tick += 1;
        }
        println!("{}", session.draw()?.snapshot_svg());
        return session.close();
    }
    loop {
        let frame = session.draw()?;
        if pushes.is_some() {
            if tick == 0 {
                let chart = frame
                    .geometry()
                    .iter()
                    .find(|entry| entry.key == CHART)
                    .map(|entry| entry.bounds);
                let spark = frame
                    .geometry()
                    .iter()
                    .find(|entry| entry.key == SPARK)
                    .map(|entry| entry.bounds);
                eprintln!("regions chart={chart:?} spark={spark:?}");
            }
            eprintln!("drawn {tick}");
        }
        if pushes.is_some_and(|count| tick >= count) {
            break;
        }
        let event = session
            .poll_interaction(Duration::from_secs_f64(STEP))?
            .map(|event| event.outcome);
        if let Some(Event::Quit | Event::Action(QUIT)) = event {
            break;
        }
        push(&mut session, tick, !frozen)?;
        tick += 1;
        if !frozen {
            let time = format.format(&session.wall_time()?);
            session.set_big_text(CLOCK, time)?;
        }
    }
    session.close()
}
