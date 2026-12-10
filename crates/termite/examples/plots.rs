//! A service report built from bar charts, a histogram and heatmaps:
//! grouped requests by region, a stacked error budget, a 100% traffic mix,
//! a latency histogram, an hourly load heatmap and a deploy calendar.
//!
//! Run with `cargo run -p termite-tui --example plots`. The data comes from
//! fixed formulas, so every run shows the same frame. Escape or `q` exits;
//! `--svg` prints the frame as SVG and `--no-color` paints the no-color
//! fallback: fill patterns for bar series and shade glyphs for heatmaps.

use std::time::Duration;
use termite::{
    BarChart, BarLayout, BarOrientation, BarSeries, BindingScope, Color, ColorPolicy, Error, Event,
    Heatmap, HeatmapCells, Histogram, HistogramBins, InputModes, KeyBinding, KeySymbol, Modifiers,
    NoColorPreference, Node, RichText, Session, Shortcut, Size, TextStyle, Theme,
};

const CSS: &str = "
    #report { background: #0a1020; padding: 0 1; }
    #title { height: 1; color: #e6eefb; bold: true; text-align: center; background: #101b30; }
    .band { layout: horizontal; }
    #upper { height: 12; margin-top: 1; }
    #middle { height: 12; }
    #lower { height: 11; }
    .panel {
        border: round #32476b; border-title-color: #e6eefb; border-title-style: bold;
        padding: 0 1; color: #8298b8;
        bar-axis-color: #4a5f86; bar-label-color: #c3d2ea; bar-legend-color: #c3d2ea;
        heatmap-label-color: #c3d2ea; heatmap-legend-color: #c3d2ea;
        heatmap-missing-background: #121a2c;
    }
";

const QUIT: u64 = 1;

fn style(red: u8, green: u8, blue: u8) -> TextStyle {
    TextStyle {
        foreground: Some(Color::Rgb(red, green, blue)),
        ..TextStyle::default()
    }
}

fn panel(title: &str, body: Node) -> Node {
    body.with_class("panel")
        .with_border_title(RichText::plain(title))
}

/// Requests per region for three services.
fn regions() -> Node {
    let chart = BarChart::new(10)
        .with_categories(["eu-west", "us-east", "us-west", "ap-south", "sa-east"])
        .with_series(
            BarSeries::new([42.0, 57.0, 31.0, 24.0, 12.5])
                .with_name("api")
                .with_style(style(0x67, 0xe8, 0xc0)),
        )
        .with_series(
            BarSeries::new([18.0, 26.0, 22.0, 9.5, 6.0])
                .with_name("web")
                .with_style(style(0x81, 0xb8, 0xff)),
        )
        .with_series(
            BarSeries::new([7.0, 12.0, 5.0, 14.0, 3.0])
                .with_name("jobs")
                .with_style(style(0xf5, 0xb8, 0x5c)),
        )
        .with_bar_gap(0)
        .with_group_gap(2);
    panel("Requests by region (k/min)", Node::bar_chart(11, chart))
}

/// Error budget burned (positive) and recovered (negative) per week.
fn budget() -> Node {
    let chart = BarChart::new(10)
        .with_categories(["w1", "w2", "w3", "w4", "w5", "w6", "w7", "w8"])
        .with_series(
            BarSeries::new([2.0, 3.5, 1.0, 4.25, 2.5, 0.75, 3.0, 1.5])
                .with_name("burned")
                .with_style(style(0xff, 0x6b, 0x6b)),
        )
        .with_series(
            BarSeries::new([1.0, 0.5, 2.0, 1.25, 0.5, 2.5, 1.0, 0.25])
                .with_name("incidents")
                .with_style(style(0xf5, 0xb8, 0x5c)),
        )
        .with_series(
            BarSeries::new([-1.5, -2.0, -0.5, -3.0, -1.0, -2.25, -1.75, -0.5])
                .with_name("recovered")
                .with_style(style(0x67, 0xe8, 0xc0)),
        )
        .with_layout(BarLayout::Stacked);
    panel("Error budget (h)", Node::bar_chart(21, chart))
}

/// Traffic mix by client as a 100% horizontal stack.
fn mix() -> Node {
    let chart = BarChart::new(10)
        .with_categories(["mobile", "desktop", "partner", "batch"])
        .with_series(
            BarSeries::new([62.0, 35.0, 20.0, 5.0])
                .with_name("http/2")
                .with_style(style(0x81, 0xb8, 0xff)),
        )
        .with_series(
            BarSeries::new([30.0, 55.0, 45.0, 15.0])
                .with_name("http/3")
                .with_style(style(0xc0, 0x8b, 0xff)),
        )
        .with_series(
            BarSeries::new([8.0, 10.0, 35.0, 80.0])
                .with_name("grpc")
                .with_style(style(0x67, 0xe8, 0xc0)),
        )
        .with_layout(BarLayout::Percent)
        .with_orientation(BarOrientation::Horizontal);
    panel("Traffic mix (%)", Node::bar_chart(31, chart))
}

/// Request latencies from a fixed, skewed formula.
fn latency() -> Node {
    let samples = (0..600).map(|index| {
        let x = f64::from(index);
        let wave = (x * 0.37).sin() * 0.5 + (x * 0.11).cos() * 0.5;
        18.0 + 22.0 * (1.0 + wave).powf(2.2) + f64::from(index % 7)
    });
    let histogram = Histogram::new(10, samples)
        .with_bins(HistogramBins::Width(5.0))
        .with_range(15.0, 115.0)
        .with_name("p(latency) ms")
        .with_style(style(0x81, 0xb8, 0xff));
    panel("Latency histogram", Node::histogram(41, histogram))
}

/// Requests per hour for each weekday, two value rows per terminal row.
fn load() -> Node {
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let values: Vec<Vec<Option<f64>>> = (0..7)
        .map(|day| {
            (0..24)
                .map(|hour| {
                    let busy = (-((f64::from(hour) - 14.0) / 4.5).powi(2)).exp();
                    let weekend = if day >= 5 { 0.45 } else { 1.0 };
                    Some(
                        (busy * 900.0 * weekend
                            + 40.0
                            + f64::from((hour * 7 + day * 3) % 11) * 6.0)
                            .round(),
                    )
                })
                .collect()
        })
        .collect();
    let heatmap = Heatmap::new(values)
        .with_row_labels(days)
        .with_column_labels([
            "00", "", "", "", "", "", "06", "", "", "", "", "", "12", "", "", "", "", "", "18",
        ])
        .with_cell_width(2);
    panel("Load by hour", Node::heatmap(51, heatmap))
}

/// Deploys per day over twenty-six weeks, two weekdays per row, as a calendar.
fn deploys() -> Node {
    let days = (0..182).map(|day: u32| {
        let weekday = day % 7;
        if weekday >= 5 || day % 23 == 4 {
            Some(0.0)
        } else {
            Some(f64::from((day * 37 + day / 9) % 9))
        }
    });
    let heatmap = Heatmap::calendar(0, days).with_cells(HeatmapCells::HalfBlock);
    panel("Deploys per day", Node::heatmap(61, heatmap))
}

fn view() -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Service report — bars, histograms and heatmaps").with_id("title"),
            Node::row(3, vec![regions(), latency()])
                .with_id("upper")
                .with_class("band"),
            Node::row(4, vec![budget(), mix()])
                .with_id("middle")
                .with_class("band"),
            Node::row(5, vec![load(), deploys()])
                .with_id("lower")
                .with_class("band"),
        ],
    )
    .with_id("report")
}

fn bind(session: &mut Session, key: KeySymbol) -> Result<(), Error> {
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
    )
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let no_color = std::env::args().any(|arg| arg == "--no-color");
    let mut session = if svg {
        Session::headless(Size::new(120, 38), Theme::default())?
    } else {
        Session::open(
            termite::SessionOptions::new().with_input(InputModes::default()),
            Theme::default(),
        )?
    };
    if no_color {
        session.set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))?;
    }
    session.set_stylesheet(CSS)?;
    session.submit(view())?;
    bind(&mut session, KeySymbol::Escape)?;
    bind(&mut session, KeySymbol::Character('q'))?;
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
