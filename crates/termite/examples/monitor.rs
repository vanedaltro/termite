//! An archive database monitor: stat panels, a load strip, tabbed Braille
//! charts with time axes and legends, and a job table.
//!
//! Run with `cargo run -p termite-tui --example monitor`. The data is generated
//! from fixed formulas, so every run shows the same frame. Escape or `q`
//! exits; `--svg` prints the frame as SVG.

use std::{collections::BTreeMap, time::Duration};
use termite::{
    BindingScope, ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind, ChartLegend,
    ChartLegendLimit, ChartLegendPosition, ChartPresentation, Color, Error, Event, InputModes,
    KeyBinding, KeySymbol, MarkerMode, Modifiers, Node, Pane, PaneMode, RichText, Session,
    Shortcut, Size, Sparkline, SparklineSample, TabTrack, Table, TableColumn, TableOptions,
    TableRow, TextSpan, TextStyle, Theme, Widget,
};

const CSS: &str = "
    #monitor { background: #0a1020; padding: 0 1; }
    #topbar { height: 1; background: #101b30; }
    #topbar > * { width: 1fr; }
    #product { color: #e6eefb; bold: true; }
    #mode { color: #e6eefb; text-align: center; bold: true; }
    #help { color: #8298b8; text-align: right; }
    #stats { layout: horizontal; height: 9; margin-top: 1; align-horizontal: center; }
    .stat {
        border: round #32476b; border-title-color: #e6eefb; border-title-style: bold;
        border-title-align: center; padding: 0 1; margin: 0 1;
        width: auto; height: 9;
    }
    #load { height: 1; margin-top: 1; }
    #tabs { height: 29; margin-top: 1; color: #8298b8; }
    #summary { height: 1; text-align: center; color: #8298b8; }
    #charts { height: 26; }
    .chart-column { width: 1fr; }
    #left-charts { margin-right: 1; }
    .chart { border: round #32476b; color: #32476b; padding: 0 1; height: 13; }
    #jobs-panel {
        height: 9; border: round #32476b; border-title-align: center;
        border-title-color: #e6eefb; border-title-style: bold; padding: 0 1;
    }
    #jobs { color: #adc4e5; }
    .quiet { color: #8298b8; padding: 1 2; }
";

const MUTED: Color = Color::Rgb(130, 152, 184);
const TEXT: Color = Color::Rgb(230, 238, 251);
const GREEN: Color = Color::Rgb(103, 232, 192);
const BLUE: Color = Color::Rgb(129, 184, 255);
const AMBER: Color = Color::Rgb(255, 201, 120);
const VIOLET: Color = Color::Rgb(183, 164, 255);
const RED: Color = Color::Rgb(255, 128, 140);
const QUIT: u64 = 1;

/// Samples per chart; one every two seconds over the last two minutes.
const SAMPLES: usize = 64;

/// A repeatable pseudo-random sequence (a 64-bit linear congruential
/// generator), so the charts look noisy but never change between runs.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A series that idles low, then ramps up at `start` to a busy plateau.
fn ramp(seed: u64, idle: f64, busy: f64, start: usize, jitter: f64) -> Vec<(f64, f64)> {
    let mut noise = Noise(seed);
    (0..SAMPLES)
        .map(|index| {
            let t = index as f64;
            let rise = 1.0 / (1.0 + (-(t - start as f64) * 0.9).exp());
            let wobble = (t / 3.1).sin() * jitter * 0.6 + (noise.next() - 0.5) * jitter;
            (
                t,
                (idle + (busy - idle) * rise + wobble * (0.3 + rise)).max(0.0),
            )
        })
        .collect()
}

fn markup(key: u64, source: &str) -> Node {
    Node::rich_text(
        key,
        RichText::from_markup(source).expect("valid monitor markup"),
    )
}

/// A bordered panel of label and value pairs; each value may carry a color.
fn stat(key: u64, title: &str, rows: &[(&str, &str)]) -> Node {
    let width = rows.iter().map(|(label, _)| label.len()).max().unwrap_or(0) + 2;
    let lines: Vec<String> = rows
        .iter()
        .map(|(label, value)| format!("[fg=#8298b8]{label:width$}[/]{value}"))
        .collect();
    markup(key, &lines.join("\n"))
        .class("stat")
        .with_border_title(RichText::plain(format!(" {title} ")))
}

fn stats() -> Node {
    Node::row(
        10,
        vec![
            stat(
                11,
                "Host",
                &[
                    ("Version", "Strata 4.2.1"),
                    ("", "arm64 (archive)"),
                    ("Role", "Primary"),
                    ("Uptime", "9 days, 18:05:00"),
                    ("Replicas", "2"),
                    ("Tables", "open 2.46K"),
                    ("Runtime", "0:01:04  lag 0.01s"),
                ],
            ),
            stat(
                12,
                "System",
                &[
                    ("Uptime", "9 days, 17:33:10"),
                    ("CPU", "[fg=#ffc978]89.0%[/]  cores 10"),
                    ("Load", "11.97 10.08 7.01"),
                    ("Memory", "[fg=#67e8c0]39.79%[/]"),
                    ("", "12.73 GB / 32 GB"),
                    ("Swap", "192 KB / 1 GB"),
                    ("Disk", "IOPS R 3.33K  W 21.32K"),
                ],
            ),
            stat(
                13,
                "Spectra cache",
                &[
                    ("Read hit", "[fg=#67e8c0]96.58%[/]"),
                    ("Flush age", "N/A"),
                    ("Index hit", "[fg=#ff808c]4.85%[/]"),
                    ("Pools", "1"),
                    ("Pool size", "128 MB"),
                    ("Available", "224 KB"),
                    ("Dirty", "61.02 MB"),
                ],
            ),
            stat(
                14,
                "Archive log",
                &[
                    ("File", "beacon-07.000005"),
                    ("Position", "233551615"),
                    ("Size", "222.73 MB"),
                    ("Diff", "4.75 MB"),
                    ("Cache hit", "99.96%"),
                    ("Format", "ROW (FULL)"),
                    ("Checksum", "ON"),
                ],
            ),
            stat(
                15,
                "Rates/s",
                &[
                    ("Queries", "21.00K"),
                    ("Reads", "9.60K"),
                    ("Inserts", "4.20K"),
                    ("Updates", "5.44K"),
                    ("Deletes", "325"),
                    ("Commits", "718"),
                    ("Rollbacks", "2"),
                ],
            ),
        ],
    )
    .identified("stats")
}

/// The query load over the last few minutes as a two-row bar strip.
fn load_strip() -> Node {
    let mut noise = Noise(7);
    let samples = (0..200)
        .map(|index| {
            let t = index as f64;
            let jitter = noise.next() * 8.0;
            // The strip starts empty, before the monitor connected.
            let value = if index < 14 {
                0
            } else {
                (40.0 + (t / 9.0).sin() * 6.0 + jitter).round() as i64
            };
            SparklineSample {
                value: Some(value),
                style: TextStyle {
                    foreground: Some(if index > 120 && index < 128 {
                        Color::Rgb(151, 168, 255)
                    } else {
                        Color::Rgb(98, 124, 186)
                    }),
                    ..TextStyle::default()
                },
                ..SparklineSample::default()
            }
        })
        .collect();
    Node::sparkline(
        16,
        Sparkline {
            samples,
            columns: 200,
            rows: 1,
            bounds: Some((0, 50)),
            ..Sparkline::default()
        },
    )
    .identified("load")
}

fn colored(color: Color) -> TextStyle {
    TextStyle {
        foreground: Some(color),
        ..TextStyle::default()
    }
}

/// Time labels for the x axis: one every thirty seconds from 10:34:05.
fn time_axis() -> ChartAxis {
    let ticks = (0..5).map(|index| {
        let seconds = 5 + index * 30;
        format!("10:{:02}:{:02}", 34 + seconds / 60, seconds % 60)
    });
    ChartAxis::new(0.0, (SAMPLES - 1) as f64)
        .with_ticks(ticks.map(|tick| RichText::plain(tick)))
        .with_alignment(ChartAlignment::Center)
        .with_style(colored(MUTED))
}

/// Five evenly spaced value labels, padded to one width so that every chart
/// gets the same y gutter and the time labels line up across charts.
fn value_axis(max: f64, ticks: [&str; 5]) -> ChartAxis {
    ChartAxis::new(0.0, max)
        .with_ticks(ticks.map(|tick| RichText::plain(format!("{tick:>6}"))))
        .with_alignment(ChartAlignment::End)
        .with_style(colored(MUTED))
}

fn line(name: &str, color: Color, points: Vec<(f64, f64)>) -> ChartDataset {
    ChartDataset::new(ChartDatasetKind::Line, points)
        .with_name(RichText::plain(name))
        .with_style(colored(color))
        .with_marker(MarkerMode::Braille)
}

fn chart(key: u64, y: ChartAxis, datasets: Vec<ChartDataset>) -> Node {
    let mut chart = ChartPresentation::new(40, time_axis(), y).with_legend(
        ChartLegend::new(ChartLegendPosition::TopLeft)
            .with_width(ChartLegendLimit::Fraction(0.5))
            .with_height(ChartLegendLimit::Fraction(0.5)),
    );
    chart.datasets = datasets;
    Node::chart_presentation(key, chart).class("chart")
}

fn charts() -> Node {
    let cpu = chart(
        31,
        value_axis(100.0, ["0", "25", "50", "75", "100"]),
        vec![line("CPU %", BLUE, ramp(1, 18.0, 94.0, 26, 6.0))],
    );
    let memory = chart(
        32,
        value_axis(32.0, ["0", "8 GB", "16 GB", "24 GB", "32 GB"]),
        vec![
            line("Memory used", GREEN, ramp(2, 12.2, 12.8, 30, 0.2)),
            line(
                "Total",
                RED,
                (0..SAMPLES).map(|index| (index as f64, 31.6)).collect(),
            ),
        ],
    );
    let iops = chart(
        33,
        value_axis(28.0, ["0", "7K", "14K", "21K", "28K"]),
        vec![
            line("IOPS read", BLUE, ramp(3, 0.3, 3.5, 22, 1.2)),
            line("IOPS write", AMBER, ramp(4, 0.2, 21.0, 25, 3.5)),
        ],
    );
    let network = chart(
        34,
        value_axis(22.0, ["0", "5.5 MB", "11 MB", "16.5MB", "22 MB"]),
        vec![
            line("Net in", GREEN, ramp(5, 0.4, 19.5, 28, 2.4)),
            line("Net out", VIOLET, ramp(6, 0.2, 6.5, 30, 1.6)),
        ],
    );
    Node::row(
        30,
        vec![
            Node::column(35, vec![cpu, iops])
                .identified("left-charts")
                .class("chart-column"),
            Node::column(36, vec![memory, network]).class("chart-column"),
        ],
    )
    .identified("charts")
}

fn system_tab() -> Node {
    Node::column(
        20,
        vec![
            markup(
                21,
                "[fg=#8298b8]CPU %[/] [fg=#e6eefb][bold]89[/][/]   [fg=#8298b8]Memory used[/] [fg=#e6eefb][bold]12.73 GB[/][/]   [fg=#8298b8]IOPS read[/] [fg=#e6eefb][bold]3.33K[/][/]   [fg=#8298b8]IOPS write[/] [fg=#e6eefb][bold]21.32K[/][/]   [fg=#8298b8]Net in[/] [fg=#e6eefb][bold]20.84 MB[/][/]   [fg=#8298b8]Net out[/] [fg=#e6eefb][bold]6.12 MB[/][/]",
            )
            .identified("summary"),
            charts(),
        ],
    )
}

fn quiet(key: u64, text: &str) -> Node {
    Node::label(key, text).class("quiet")
}

/// Six running archive jobs. Ages and commands carry their own colors.
fn jobs() -> Node {
    let headers = [
        ("Job", 6),
        ("Station", 14),
        ("Operator", 10),
        ("Task", 9),
        ("State", 14),
        ("Phase", 10),
        ("Retries", 8),
        ("Age", 10),
        ("Command", 58),
    ];
    let columns = headers
        .iter()
        .enumerate()
        .map(|(index, (header, width))| TableColumn {
            key: index as u64,
            header: (*header).into(),
            width: *width,
            footer: None,
        })
        .collect();
    let jobs = [
        (
            "1581",
            "North station",
            "reduce",
            "Scan",
            "Waiting lock",
            "RUNNING",
            "2",
            "REDUCE spectra FROM beacon07 WHERE gain > 9",
        ),
        (
            "1577",
            "Polar relay",
            "reduce",
            "Scan",
            "Sorting",
            "RUNNING",
            "7",
            "MERGE sweeps FROM polar_relay WHERE window = 0941",
        ),
        (
            "1579",
            "Western pair",
            "ingest",
            "Write",
            "Sorting",
            "RUNNING",
            "2",
            "INSERT frames INTO archive WHERE station = 'west-2'",
        ),
        (
            "1580",
            "Southern dish",
            "ingest",
            "Write",
            "Waiting lock",
            "RUNNING",
            "2",
            "UPDATE baselines SET drift = 0.04 WHERE pair = 3",
        ),
        (
            "1582",
            "Equatorial",
            "reduce",
            "Scan",
            "Waiting lock",
            "RUNNING",
            "2",
            "REDUCE spectra FROM equatorial WHERE band = 4.8",
        ),
        (
            "1583",
            "Orbital mirror",
            "index",
            "Scan",
            "Sorting",
            "N/A",
            "0",
            "COUNT frames FROM mirror WHERE checksum = 'ok'",
        ),
    ];
    let keywords = [
        "REDUCE", "MERGE", "INSERT", "UPDATE", "COUNT", "FROM", "INTO", "WHERE", "AND", "SET",
    ];
    let mut styled = BTreeMap::new();
    let rows = jobs
        .iter()
        .enumerate()
        .map(|(index, job)| {
            let key = index as u64 + 1;
            let (id, station, operator, task, state, phase, retries, command) = *job;
            let age = format!("00:00:0{}", (index * 3) % 10);
            styled.insert(
                (key, 7),
                vec![TextSpan::plain(age.clone()).styled(colored(GREEN))],
            );
            let mut spans = Vec::new();
            for (word_index, word) in command.split(' ').enumerate() {
                if word_index > 0 {
                    spans.push(TextSpan::plain(" "));
                }
                let style = if keywords.contains(&word) {
                    TextStyle {
                        foreground: Some(BLUE),
                        bold: Some(true),
                        ..TextStyle::default()
                    }
                } else if word.starts_with('\'') || word.parse::<f64>().is_ok() {
                    colored(AMBER)
                } else {
                    colored(TEXT)
                };
                spans.push(TextSpan::plain(word).styled(style));
            }
            styled.insert((key, 8), spans);
            TableRow {
                key,
                cells: BTreeMap::from([
                    (0, id.into()),
                    (1, station.into()),
                    (2, operator.into()),
                    (3, task.into()),
                    (4, state.into()),
                    (5, phase.into()),
                    (6, retries.into()),
                    (7, age),
                    (8, command.into()),
                ]),
            }
        })
        .collect();
    let table = Table::new(
        columns,
        rows,
        TableOptions {
            height: 7,
            ..TableOptions::default()
        },
    )
    .with_styled_cells(styled)
    .with_cursor_visible(false);
    Node::column(
        40,
        vec![Node::widget(41, Widget::table(table)).identified("jobs")],
    )
    .identified("jobs-panel")
    .with_border_title(RichText::plain(" Jobs (6) "))
}

fn view() -> Node {
    let topbar = Node::row(
        2,
        vec![
            markup(3, "[fg=#67e8c0]◆[/] Strata Monitor [fg=#8298b8]v2.4.0[/]")
                .identified("product"),
            markup(4, "[fg=#ffc978]\\[R/W][/] archive-north:7407").identified("mode"),
            Node::label(5, "press ? for commands").identified("help"),
        ],
    )
    .identified("topbar");
    let pane = |label: &str, node: Node| Pane {
        label: label.into(),
        node,
    };
    let tabs = Node::panes(
        6,
        PaneMode::Tabs,
        vec![
            pane("System", system_tab()),
            pane("Ingest", quiet(50, "Ingest rates by station.")),
            pane("Cache", quiet(51, "Spectra cache pages and hit ratio.")),
            pane("Archive log", quiet(52, "Archive log position and size.")),
            pane("Locks", quiet(53, "Row locks held by running jobs.")),
            pane("Replicas", quiet(54, "Replica lag per relay.")),
            pane("Disk I/O", quiet(55, "Reads and writes per volume.")),
        ],
        Some(20),
    )
    .with_tab_track(TabTrack::default())
    .identified("tabs");
    Node::column(1, vec![topbar, stats(), load_strip(), tabs, jobs()]).identified("monitor")
}

fn bind(session: &mut Session, key: KeySymbol, label: &str) -> Result<(), Error> {
    session.bind_key(
        BindingScope::Global,
        KeyBinding {
            shortcut: Shortcut {
                key,
                modifiers: Modifiers::default(),
            },
            action: QUIT,
            label: label.into(),
            priority: 0,
            repeat: false,
            id: None,
        },
    )
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(150, 52), Theme::default())?
    } else {
        Session::live_with_input(
            Theme::default(),
            InputModes {
                mouse: true,
                ..InputModes::default()
            },
        )?
    };
    session.set_stylesheet(CSS)?;
    session.submit(view())?;
    bind(&mut session, KeySymbol::Escape, "Exit")?;
    bind(&mut session, KeySymbol::Character('q'), "Exit")?;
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
