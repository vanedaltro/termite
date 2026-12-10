//! An SLO board: chart threshold lines and bands, a logarithmic latency axis,
//! time-of-day ticks and a second Y axis for request rates.
//!
//! Run with `cargo run -p termite-tui --example chart_axes`. The data comes
//! from fixed formulas, so every run shows the same frame. Escape or `q`
//! exits; `--svg` prints the frame as SVG.

use std::time::Duration;
use termite::{
    BindingScope, ChartAlignment, ChartAnnotation, ChartAxis, ChartAxisSide, ChartDataset,
    ChartDatasetKind, ChartLegend, ChartLegendLimit, ChartLegendPosition, ChartLineStyle,
    ChartNumberFormat, ChartPresentation, ChartScale, ChartTickFormat, ChartTicks, Color, Error,
    Event, KeyBinding, KeySymbol, MarkerMode, Modifiers, Node, RichText, Session, Shortcut, Size,
    TextStyle, Theme,
};

const CSS: &str = "
    #board { background: #0a1020; padding: 0 1; layout: horizontal; }
    .chart {
        width: 1fr; margin: 0 1; border: round #32476b; border-title-color: #e6eefb;
        border-title-style: bold; color: #8298b8; padding: 0 1;
        chart-threshold-color: #ff6b6b; chart-band-color: #5a4a1a;
        chart-annotation-color: #ffd166; chart-annotation-style: bold;
    }
";

const QUIT: u64 = 1;
const DAY: f64 = 86_400.0;
const SAMPLES: usize = 97;

fn color(rgb: u32) -> TextStyle {
    TextStyle {
        foreground: Some(Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)),
        ..TextStyle::default()
    }
}

fn samples(value: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
    (0..SAMPLES)
        .map(|index| {
            let time = index as f64 * DAY / (SAMPLES - 1) as f64;
            (time, value(time / DAY))
        })
        .collect()
}

fn time_axis() -> ChartAxis {
    ChartAxis::new(0.0, DAY)
        .with_value_ticks(ChartTicks::new(ChartTickFormat::new(
            ChartNumberFormat::TimeOfDay,
        )))
        .with_alignment(ChartAlignment::Center)
}

fn legend() -> ChartLegend {
    ChartLegend::new(ChartLegendPosition::TopLeft)
        .with_width(ChartLegendLimit::Uncapped)
        .with_height(ChartLegendLimit::Uncapped)
}

/// p50 and p99 latency on a log axis with a 300 ms objective.
fn latency() -> Node {
    let p99 = samples(|t| {
        120.0 + 90.0 * (t * 18.0).sin().abs() + 2400.0 * (-((t - 0.62) * 40.0).powi(2)).exp()
    });
    let p50 = samples(|t| 18.0 + 8.0 * (t * 11.0).cos());
    let chart = ChartPresentation::new(
        22,
        time_axis(),
        ChartAxis::new(1.0, 10_000.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(
                ChartTicks::new(ChartTickFormat::new(ChartNumberFormat::Si).with_suffix(" ms"))
                    .with_minor(true),
            )
            .with_alignment(ChartAlignment::End),
    )
    .with_legend(legend())
    .with_annotation(ChartAnnotation::horizontal_band(200.0, 300.0))
    .with_annotation(
        ChartAnnotation::horizontal_line(300.0)
            .with_label(RichText::plain("SLO p99 300 ms"))
            .with_line(ChartLineStyle::Dashed),
    )
    .with_annotation(
        ChartAnnotation::vertical_line(0.62 * DAY)
            .with_label(RichText::plain("deploy"))
            .with_label_position(ChartAlignment::Start)
            .with_line(ChartLineStyle::Dotted),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, p99)
            .with_name(RichText::plain("p99"))
            .with_marker(MarkerMode::Braille)
            .with_style(color(0xff9f43)),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, p50)
            .with_name(RichText::plain("p50"))
            .with_marker(MarkerMode::Braille)
            .with_style(color(0x67e8c0)),
    );
    Node::chart_presentation(2, chart)
        .with_class("chart")
        .with_border_title(RichText::plain("Latency"))
}

/// Availability against a 99.9% objective, with requests per second on a
/// logarithmic right-hand axis.
fn availability() -> Node {
    let available = samples(|t| {
        let dip = 0.006 * (-((t - 0.62) * 30.0).powi(2)).exp();
        (0.99985 - 0.00005 * (t * 9.0).sin() - dip).min(1.0)
    });
    let requests = samples(|t| 40.0 + 1800.0 * (std::f64::consts::PI * t).sin().powi(2));
    let chart = ChartPresentation::new(
        22,
        time_axis(),
        ChartAxis::new(0.99, 1.0)
            .with_value_ticks(ChartTicks::new(
                ChartTickFormat::new(ChartNumberFormat::Percent).with_decimals(1),
            ))
            .with_alignment(ChartAlignment::End),
    )
    .with_y2(
        ChartAxis::new(10.0, 10_000.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(ChartTicks::new(
                ChartTickFormat::new(ChartNumberFormat::Si).with_suffix("/s"),
            ))
            .with_title(RichText::plain("requests")),
    )
    .with_legend(
        ChartLegend::new(ChartLegendPosition::BottomLeft)
            .with_width(ChartLegendLimit::Uncapped)
            .with_height(ChartLegendLimit::Uncapped),
    )
    .with_annotation(ChartAnnotation::horizontal_band(0.995, 0.999))
    .with_annotation(
        ChartAnnotation::horizontal_line(0.999)
            .with_label(RichText::plain("SLO 99.9%"))
            .with_line(ChartLineStyle::Dashed),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, requests)
            .with_name(RichText::plain("requests"))
            .with_marker(MarkerMode::Braille)
            .with_style(color(0x7aa2f7))
            .with_axis(ChartAxisSide::Right),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, available)
            .with_name(RichText::plain("available"))
            .with_marker(MarkerMode::Braille)
            .with_style(color(0x67e8c0)),
    );
    Node::chart_presentation(3, chart)
        .with_class("chart")
        .with_border_title(RichText::plain("Availability"))
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(120, 24), Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    session.set_stylesheet(CSS)?;
    session.submit(Node::row(1, vec![latency(), availability()]).with_id("board"))?;
    for key in [KeySymbol::Escape, KeySymbol::Character('q')] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key,
                    modifiers: Modifiers::default(),
                },
                action: QUIT,
                label: "Exit".into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    loop {
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        if let Some(Event::Quit | Event::Action(QUIT)) = session
            .poll_interaction(Duration::from_millis(50))?
            .map(|event| event.outcome)
        {
            break;
        }
    }
    session.close()
}
