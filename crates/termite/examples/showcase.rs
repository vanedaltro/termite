use std::{num::NonZeroU16, time::Duration};
use termite::{
    BindingScope, Chart, ChartAxis, ChartCursor, ChartDataset, ChartDatasetKind, ChartInteraction,
    ChartPoint, ChartPresentation, ChartRange, ChartSeries, ChartView, Choice, ChoiceItem,
    ChoiceKind, Color, DocumentTabMode, DrawingCommand, DrawingShape, DrawingStep, EditMode,
    Editor, EditorSyntax, Error, Event, FieldCompletion, FieldInputType, FieldRestriction,
    GradientStop, InputModes, InteractionInput, KeyBinding, KeyPhase, KeySymbol, LoadingCover,
    MarkerBatch, MarkerMode, MarkerShape, Modifiers, Node, Notification, Point, PointerKind,
    ProgressBar, RichText, Rule, RuleStroke, SelectAppearance, SelectPresentation, SeriesKind,
    Session, Shortcut, Size, Split, SplitLength, SplitPane, Style, TextStyle, Theme, Widget,
};
// The markets scene: candlesticks, box plots and a donut (ABI 1.135).
use termite::{BoxStats, Candle, ChartBox, PieChart, PieSlice};

const APPEND: u64 = 1;
const QUIT: u64 = 2;
const STARTING_NOTES: usize = 5;
const NOTES: [&str; 7] = [
    "[fg=#67e8c0][bold]09:41  /  LINK ACQUIRED[/][/]\nDeep-space receiver locked on to beacon 07. The array is capturing background spectra.",
    "[fg=#81b8ff][bold]09:43  /  CALIBRATION[/][/]\nGain adjusted to match the quiet band. A second reference sweep will run after the next handoff.",
    "[fg=#ffc978][bold]09:46  /  WEATHER ADVISORY[/][/]\nA narrow band of interference crossed the western stations. The northern pair stayed online and retained a clean baseline.",
    "[fg=#b7a4ff][bold]09:52  /  HANDOFF[/][/]\nThe polar relay has the next observation window. Keep the earlier reference sweep for comparison.",
    "[fg=#67e8c0][bold]09:58  /  ARCHIVED[/][/]\nSix traces and the calibration record are ready for review.",
    "[fg=#81b8ff][bold]10:02  /  REFERENCE SWEEP[/][/]\nThe second sweep confirms the northern pair's baseline.",
    "[fg=#67e8c0][bold]10:06  /  WINDOW CLOSED[/][/]\nThe next scan begins after the polar relay clears the horizon.",
];

const CSS: &str = "
    #showcase { background: #0a1020; padding: 1 2; }
    #masthead { background: #172641; padding: 0 2; height: 3; content-align: left middle; }
    #body { height: 1fr; margin-top: 1; }
    #footer { height: 1; margin-top: 1; color: #8298b8; }
    .panel { border: round #32476b; border-title-color: #adc4e5; background: #101b30; padding: 0 2; }
    #metrics { layout: horizontal; height: 3; }
    .metric { background: #192944; padding: 0 1; margin-right: 1; }
    #plots { layout: horizontal; height: 1fr; margin-top: 1; }
    #latency { margin-right: 1; }
    #stream { layout: stream; height: 1fr; overflow-y: auto; scrollbar-color: #81b8ff; scrollbar-background: #182840; }
    #stream > rich_text { text-wrap: wrap; padding: 1 2 0 2; margin-bottom: 1; }
    .event { background: #14233d; }
    .event-alt { background: #1a2b48; }
    #columns { layout: horizontal; height: 1fr; }
    #receiver { width: 40; height: 1fr; margin-right: 1; }
    #right { width: 1fr; }
    #uplink { height: 9; }
    #archive { height: 1fr; margin-top: 1; }
    .caption { color: #8298b8; }
    #spacer { height: 1fr; }
    #clock { color: #67e8c0; }
    #source { width: 1fr; margin-right: 1; padding: 0 1; }
    #settings { width: 32; }
    .field { background: #1a2b48; color: #e6eefb; margin-bottom: 1; }
    #hint { text-wrap: wrap; }
    #uplink > rule { margin: 0; color: #32476b; }
    #settings > rule { color: #32476b; }
    #files { height: 1fr; }
    #cover { background: #101b30; padding-top: 1; }
    #cover > * { width: 1fr; text-align: center; }
    #cover > label { color: #8298b8; }
    tooltip { background: #24406a; color: #e6eefb; }
    Split { splitter-divider-color: #32476b; splitter-divider-hover-color: #81b8ff; splitter-divider-active-color: #67e8c0; }
    .selected { background: #1a2b48; }
    #explorer { width: 1fr; margin-right: 1; }
    #readout { width: 34; }
    Chart { chart-crosshair-color: #81b8ff; chart-tooltip-background: #172641; chart-tooltip-color: #e6eefb; chart-cursor-color: #ffc978; }
    #markets { layout: horizontal; height: 1fr; }
    #candles { width: 1fr; margin-right: 1; }
    #spread { width: 26; margin-right: 1; }
    #share { width: 30; }
    Chart { candle-rising-color: #67e8c0; candle-falling-color: #ff8f8f; candle-volume-color: #4a6a9e;
            box-plot-color: #81b8ff; box-median-color: #ffc978; box-outlier-color: #ff8f8f;
            pie-center-color: #e6eefb; pie-legend-color: #adc4e5; pie-other-color: #5d7194; }
";

fn markup(key: u64, content: &str) -> Node {
    Node::rich_text(
        key,
        RichText::from_markup(content).expect("valid showcase markup"),
    )
}

fn shell(title: &str, body: Node, footer: &str) -> Node {
    Node::column(
        1,
        vec![
            markup(2, title).with_id("masthead"),
            body.with_id("body"),
            Node::label(3, footer).with_id("footer"),
        ],
    )
    .with_id("showcase")
}

fn field_notes(count: usize) -> Node {
    let cards = NOTES
        .iter()
        .take(count)
        .enumerate()
        .map(|(index, source)| {
            markup(20 + index as u64, source).with_class(if index % 2 == 0 {
                "event"
            } else {
                "event-alt"
            })
        })
        .collect();
    let stream = Node::column(11, cards)
        .with_id("stream")
        .with_class("panel")
        .with_border_title(RichText::plain(" Observation log "));
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]FIELD NOTES  /  NORTH STATION[/]",
        Node::column(10, vec![stream]),
        "Wheel  Scroll log                     a  Append sample                     Esc  Exit",
    )
}

const ARRAY_STATIONS: [(&str, &str, &str); 6] = [
    ("NORTH", "#67e8c0", "locked  −71 dB"),
    ("POLAR", "#81b8ff", "handoff −69 dB"),
    ("WEST A", "#ffc978", "noisy   −54 dB"),
    ("WEST B", "#ffc978", "noisy   −56 dB"),
    ("SOUTH", "#67e8c0", "locked  −70 dB"),
    ("RELAY", "#8298b8", "standby     —"),
];

/// A station list beside a log and a console, in resizable split panes.
fn workspace() -> Node {
    let stations = ARRAY_STATIONS
        .iter()
        .enumerate()
        .map(|(index, (name, color, status))| {
            let row = markup(
                81 + index as u64,
                &format!("[fg={color}][bold]{name:<7}[/][/] [fg=#adc4e5]{status}[/]"),
            );
            if index == 0 {
                row.with_class("selected")
            } else {
                row
            }
        })
        .collect();
    let stations = Node::column(80, stations)
        .with_id("stations")
        .with_class("panel")
        .with_border_title(RichText::plain(" Stations "));
    let log = Node::column(
        90,
        NOTES
            .iter()
            .take(3)
            .enumerate()
            .map(|(index, source)| markup(91 + index as u64, source))
            .collect(),
    )
    .with_id("stream")
    .with_class("panel")
    .with_border_title(RichText::plain(" Observation log "));
    let console = markup(
        95,
        "[fg=#8298b8]›[/] [fg=#e6eefb]calibrate --polar[/]\n[fg=#67e8c0]✓[/] [fg=#adc4e5]reference sweep queued for 10:12[/]\n[fg=#8298b8]›[/] [fg=#e6eefb]capture --window 60s[/]\n[fg=#ffc978]…[/] [fg=#adc4e5]waiting for the polar relay[/]",
    )
    .with_class("panel")
    .with_border_title(RichText::plain(" Console "));
    let right = Split::vertical(vec![
        SplitPane::new(log).with_min(SplitLength::Cells(5)),
        SplitPane::new(console)
            .with_size(SplitLength::Cells(6))
            .with_min(SplitLength::Cells(3))
            .collapsible(true),
    ]);
    let split = Split::horizontal(vec![
        SplitPane::new(stations)
            .with_size(SplitLength::Cells(30))
            .with_min(SplitLength::Cells(20))
            .with_max(SplitLength::Fraction(0.5))
            .collapsible(true),
        SplitPane::new(Node::split(79, right).with_id("right-panes")),
    ])
    .with_step(2);
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]WORKSPACE  /  SPLIT PANES[/]",
        Node::split(78, split),
        "Drag  Resize     ←→  Move divider     Enter  Collapse stations     Esc  Exit",
    )
}

fn trace(key: u64, title: &str, color: Color, phase: f64, id: &str) -> Node {
    let mut dots = Vec::new();
    let mut previous: Option<i32> = None;
    for x in 0..78 {
        let t = f64::from(x);
        let y =
            (15.0 + (t / 7.0 + phase).sin() * 9.0 + (t / 2.8 + phase).cos() * 3.0).round() as i32;
        let start = previous.unwrap_or(y);
        for row in start.min(y)..=start.max(y) {
            dots.push(Point { x, y: row });
        }
        previous = Some(y);
    }
    let commands = vec![
        DrawingStep::Markers(MarkerBatch {
            mode: MarkerMode::Braille,
            shapes: vec![MarkerShape {
                geometry: DrawingShape::Points { points: dots },
                style: TextStyle {
                    foreground: Some(color),
                    ..TextStyle::default()
                },
            }],
        }),
        DrawingStep::Command(DrawingCommand {
            shape: DrawingShape::Text {
                at: Point { x: 0, y: 8 },
                text: "−60 s            −30 s           now".into(),
            },
            marker: '•',
            style: TextStyle {
                foreground: Some(Color::Rgb(130, 152, 184)),
                ..TextStyle::default()
            },
        }),
    ];
    Node::drawing_with_steps(key, Size::new(39, 9), commands)
        .with_id(id)
        .with_class("panel")
        .with_border_title(RichText::plain(title))
}

fn latency_chart() -> Node {
    let series = [("Relay A", 0.0), ("Relay B", 1.7)]
        .into_iter()
        .map(|(name, phase)| ChartSeries {
            name: name.into(),
            kind: SeriesKind::Line,
            marker: None,
            points: (0..=80)
                .map(|x| {
                    let t = (x as f64) / 8.0 + phase;
                    let y = 48.0 + 2.0 * x as f64 / 3.0 + t.sin() * 19.0 + (t * 2.7).cos() * 9.0;
                    ChartPoint {
                        x,
                        y: y.round() as i64,
                    }
                })
                .collect(),
        })
        .collect();
    Node::chart_with_markers(
        16,
        Chart {
            x: ChartRange { min: 0, max: 80 },
            y: ChartRange { min: 0, max: 140 },
            rows: 11,
            legend: true,
            x_label: Some("Past 60 seconds".into()),
            y_label: None,
            series,
        },
        vec![Some(MarkerMode::Braille); 2],
    )
    .with_id("latency")
    .with_class("panel")
    .with_border_title(RichText::plain(" Round-trip latency "))
}

fn signal_monitor() -> Node {
    let metrics = Node::row(
        11,
        vec![
            markup(
                12,
                "[fg=#adc4e5]P95 LATENCY[/]\n[fg=#67e8c0][bold]12.8 ms[/][/]",
            )
            .with_class("metric"),
            markup(
                13,
                "[fg=#adc4e5]THROUGHPUT[/]\n[fg=#81b8ff][bold]4.2 kHz[/][/]",
            )
            .with_class("metric"),
            markup(
                14,
                "[fg=#adc4e5]ACTIVE RECEIVERS[/]\n[fg=#ffc978][bold]06 / 06[/][/]",
            )
            .with_class("metric"),
        ],
    )
    .with_id("metrics");
    let plots = Node::row(
        15,
        vec![
            latency_chart(),
            trace(
                17,
                " Receiver throughput ",
                Color::Rgb(151, 168, 255),
                3.5,
                "throughput",
            ),
        ],
    )
    .with_id("plots");
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]SIGNAL MONITOR  /  LAST 60 SECONDS[/]",
        Node::column(10, vec![metrics, plots]),
        "Simulated telemetry   ·   Braille chart and drawing batch             Esc  Exit",
    )
}

const STATIONS: [&str; 6] = [
    "North station",
    "Polar relay",
    "Western pair",
    "Southern dish",
    "Equatorial array",
    "Orbital mirror",
];
const STATION: u64 = 33;
const ARCHIVE: u64 = 40;
/// The cell over the uplink status line that the SVG export hovers.
const HOVER: (u16, u16) = (50, 12);

fn controls() -> Node {
    let items = STATIONS
        .iter()
        .enumerate()
        .map(|(index, label)| ChoiceItem::new(index as u64 + 1, *label))
        .collect();
    let station = Choice::new(ChoiceKind::Select, items, 7)
        .with_presentation(SelectPresentation::Floating)
        .with_appearance(SelectAppearance::Bordered)
        .with_search(true)
        .initially_selected([1]);
    let receiver = Node::column(
        31,
        vec![
            Node::label(32, "Station  ·  type to search").with_class("caption"),
            Node::widget(STATION, Widget::Choice(station)).with_id("station"),
            Node::label(35, "").with_id("spacer"),
            markup(
                34,
                "[fg=#8298b8]Gain[/]      [fg=#e6eefb]+12 dB[/]\n[fg=#8298b8]Band[/]      [fg=#e6eefb]1.42 GHz[/]\n[fg=#8298b8]Window[/]    [fg=#e6eefb]09:40 to 10:50[/]",
            ),
        ],
    )
    .with_id("receiver")
    .with_class("panel")
    .with_border_title(RichText::plain(" Receiver "));
    let bar = ProgressBar::new(68.0, Some(100.0))
        .with_gradient(GradientStop::even(&[
            Color::Rgb(103, 232, 192),
            Color::Rgb(129, 184, 255),
            Color::Rgb(183, 164, 255),
        ]))
        .with_slots(true, true, false);
    let uplink = Node::column(
        50,
        vec![
            Node::formatted_digits(52, "10:42:07").with_id("clock"),
            Node::rule(53, Rule::horizontal(RuleStroke::Dashed)),
            Node::label(54, "Uplink to polar relay").with_class("caption"),
            Node::progress_bar(55, bar),
            markup(56, "[fg=#8298b8]68 of 100 frames  ·  1.8 MB/s[/]")
                .with_tooltip(RichText::plain("Checksummed before each send")),
        ],
    )
    .with_id("uplink")
    .with_class("panel")
    .with_border_title(RichText::plain(" Station time (UTC) "));
    let files = Node::column(
        ARCHIVE,
        vec![
            markup(
                41,
                "[fg=#adc4e5]beacon-07-0941.spec[/]   [fg=#8298b8]2.4 MB[/]",
            ),
            markup(
                42,
                "[fg=#adc4e5]beacon-07-0943.spec[/]   [fg=#8298b8]2.1 MB[/]",
            ),
        ],
    )
    .with_id("files");
    let archive = Node::column(39, vec![files])
        .with_id("archive")
        .with_class("panel")
        .with_border_title(RichText::plain(" Spectra archive "));
    let columns = Node::row(
        30,
        vec![
            receiver,
            Node::column(37, vec![uplink, archive]).with_id("right"),
        ],
    )
    .with_id("columns");
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]CONTROL DECK  /  UPLINK[/]",
        Node::column(10, vec![columns]),
        "Esc  Exit     Enter  Open station list",
    )
}

/// Give menus, toasts and tooltips the Array 07 palette.
fn deck_colors(session: &mut Session) -> Result<(), Error> {
    let text = Style {
        foreground: Color::Rgb(230, 238, 251),
        background: Color::Rgb(26, 43, 72),
        bold: false,
    };
    session.set_theme(Theme {
        text,
        button: text,
        focused_button: Style {
            foreground: Color::Rgb(103, 232, 192),
            background: Color::Rgb(36, 64, 106),
            bold: true,
        },
        disabled_button: Style {
            foreground: Color::Rgb(130, 152, 184),
            ..text
        },
    })?;
    session.set_color_token("panel", Color::Rgb(26, 43, 72))?;
    session.set_color_token("foreground", Color::Rgb(230, 238, 251))?;
    session.set_color_token("success", Color::Rgb(103, 232, 192))
}

fn interact(session: &mut Session, input: InteractionInput) -> Result<(), Error> {
    session.inject_interaction(input)?;
    session.poll_interaction(Duration::ZERO)?;
    Ok(())
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn start_controls(session: &mut Session, svg: bool) -> Result<(), Error> {
    let cover = Node::column(
        45,
        vec![
            Node::loading_indicator(46),
            Node::label(47, "Fetching spectra"),
        ],
    )
    .with_id("cover");
    session.set_loading(ARCHIVE, Some(LoadingCover::Custom(Box::new(cover))))?;
    session.notify(
        Notification::new(RichText::plain("Beacon 07 spectra queued"))
            .with_title("Uplink started")
            .with_timeout(Duration::from_secs(8)),
    )?;
    session.focus(STATION)?;
    if svg {
        // Replay a fixed hover and search on the session clock so the export
        // is the same on every run.
        session.draw()?;
        interact(
            session,
            InteractionInput::Pointer {
                column: HOVER.0,
                row: HOVER.1,
                pointer: PointerKind::Move,
                modifiers: Modifiers::default(),
            },
        )?;
        session.advance_clock(Duration::from_millis(500))?;
        interact(session, key(KeySymbol::Enter))?;
        interact(session, key(KeySymbol::Character('s')))?;
    }
    Ok(())
}

const SOURCE: &str = "type Sweep = Vec<f64>;

fn level(runs: &[Sweep], gain: i32) -> Sweep {
    runs.iter()
        .map(|run| {
            let sum: f64 = run.iter().sum();
            let mean = sum / run.len() as f64;
            10.0 * mean.log10() + gain as f64
        })
        .collect()
}

fn main() {
    println!(\"{:?}\", level(&[vec![0.9]], 12));
}";
/// The caret sits on the opening bracket of the `.map(` call.
const SOURCE_CARET: &str = ".map(";
const SOURCE_EDITOR: u64 = 61;
const COMMAND: u64 = 64;
const GAIN: u64 = 66;
const COMMANDS: [&str; 4] = [
    "calibrate --polar",
    "capture --window 60s",
    "archive --compress",
    "sweep --reference",
];

fn editor_scene() -> Node {
    let mut source = Editor::new(EditMode::Document, SOURCE);
    source.line_numbers = true;
    source.syntax = Some(EditorSyntax::Rust);
    // Wrapped layout keeps the line-number gutter a fixed width.
    source.soft_wrap = true;
    // Tab moves focus instead of indenting, so it can leave the document.
    source
        .set_document_tabs(NonZeroU16::new(4).expect("nonzero"), DocumentTabMode::Focus)
        .expect("a document accepts tab options");
    source
        .set_cursor_decorations(
            Some(TextStyle {
                background: Some(Color::Rgb(26, 43, 72)),
                ..TextStyle::default()
            }),
            Some(TextStyle {
                foreground: Some(Color::Rgb(16, 27, 48)),
                background: Some(Color::Rgb(255, 201, 120)),
                bold: Some(true),
            }),
        )
        .expect("a plain document accepts cursor decorations");
    let caret = SOURCE.find(SOURCE_CARET).expect("caret anchor") + SOURCE_CARET.len() - 1;
    for _ in SOURCE[caret..].chars() {
        source.handle_input(&key(KeySymbol::Left));
    }
    let mut command = Editor::new(EditMode::Field, "cal");
    command
        .set_completion(Some(FieldCompletion::new(1)))
        .expect("a plain field accepts completion");
    let mut gain = Editor::new(EditMode::Field, "12");
    gain.set_restriction(Some(
        FieldRestriction::new().input_type(FieldInputType::Integer),
    ))
    .expect("a plain field accepts a restriction");
    let code = Node::widget(SOURCE_EDITOR, Widget::editor(source, 14))
        .with_id("source")
        .with_class("panel")
        .with_border_title(RichText::plain(" calibrate.rs "));
    let settings = Node::column(
        62,
        vec![
            Node::label(63, "Command  ·  Right accepts").with_class("caption"),
            Node::widget(COMMAND, Widget::editor(command, 1)).with_class("field"),
            Node::label(65, "Gain dB  ·  integers only").with_class("caption"),
            Node::widget(GAIN, Widget::editor(gain, 1)).with_class("field"),
            markup(
                67,
                "[fg=#8298b8]Letters and decimal points are rejected as you type.[/]",
            )
            .with_id("hint"),
            Node::rule(68, Rule::horizontal(RuleStroke::Dashed)),
            markup(
                69,
                "[fg=#8298b8]Syntax[/]    [fg=#e6eefb]Rust, built-in[/]\n[fg=#8298b8]Wrap[/]      [fg=#e6eefb]Soft[/]\n[fg=#8298b8]Marks[/]     [fg=#e6eefb]Line,[/] [fg=#ffc978]bracket[/]",
            ),
        ],
    )
    .with_id("settings")
    .with_class("panel")
    .with_border_title(RichText::plain(" Run settings "));
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]CALIBRATION  /  SOURCE[/]",
        Node::row(60, vec![code, settings]).with_id("columns"),
        "Tab  Next field     Right  Accept completion     Ctrl+Z  Undo     Esc  Exit",
    )
}

/// Answer the command field's completion requests from a fixed list.
fn complete_command(session: &mut Session) -> Result<(), Error> {
    if let Some(request) = session.begin_field_completion(COMMAND)? {
        let suggestion = COMMANDS
            .iter()
            .find(|command| !request.value.is_empty() && command.starts_with(&request.value))
            .map(|command| (*command).to_owned());
        session.finish_field_completion(COMMAND, request.ticket, suggestion)?;
    }
    Ok(())
}

fn start_editor(session: &mut Session) -> Result<(), Error> {
    session.focus(COMMAND)?;
    complete_command(session)
}

fn bind(session: &mut Session, key: KeySymbol, action: u64, label: &str) -> Result<(), Error> {
    session.bind_key(
        BindingScope::Global,
        KeyBinding {
            shortcut: Shortcut {
                key,
                modifiers: Modifiers::default(),
            },
            action,
            label: label.into(),
            priority: 0,
            repeat: false,
            id: None,
        },
    )
}

const EXPLORER: u64 = 101;
const EXPLORER_SERIES: [&str; 3] = ["p50", "p99", "alert"];

type Samples = Vec<(f64, f64)>;

/// Two seconds per sample over two minutes, with a burst near 70 s.
fn latency_samples() -> (Samples, Samples, Samples) {
    let (mut p50, mut p99, mut alerts) = (Vec::new(), Vec::new(), Vec::new());
    for step in 0..=60 {
        let t = f64::from(step) * 2.0;
        let median = 8.0 + 2.0 * (t / 9.0).sin() + 0.5 * (t / 3.0).cos();
        let burst = if (64.0..=78.0).contains(&t) {
            10.0 - (t - 71.0).abs()
        } else {
            0.0
        };
        let tail = median + 6.0 + 4.0 * (t / 5.0).sin().powi(2) + burst;
        p50.push((t, (median * 10.0).round() / 10.0));
        p99.push((t, (tail * 10.0).round() / 10.0));
        if tail > 25.0 {
            alerts.push((t, (tail * 10.0).round() / 10.0));
        }
    }
    (p50, p99, alerts)
}

fn explorer_chart() -> ChartPresentation {
    let (p50, p99, alerts) = latency_samples();
    let style = |color| TextStyle {
        foreground: Some(color),
        ..TextStyle::default()
    };
    ChartPresentation::new(
        16,
        ChartAxis::new(0.0, 120.0)
            .with_ticks(["0", "30", "60", "90", "120"].map(RichText::plain))
            .with_style(style(Color::Rgb(130, 152, 184))),
        ChartAxis::new(0.0, 32.0)
            .with_ticks(["0", "16", "32"].map(RichText::plain))
            .with_style(style(Color::Rgb(130, 152, 184))),
    )
    .without_legend()
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, p50)
            .with_name(RichText::plain(EXPLORER_SERIES[0]))
            .with_marker(MarkerMode::Braille)
            .with_style(style(Color::Rgb(103, 232, 192))),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, p99)
            .with_name(RichText::plain(EXPLORER_SERIES[1]))
            .with_marker(MarkerMode::Braille)
            .with_style(style(Color::Rgb(129, 184, 255))),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Scatter, alerts)
            .with_name(RichText::plain(EXPLORER_SERIES[2]))
            .with_marker(MarkerMode::Custom('▲'))
            .with_style(style(Color::Rgb(255, 120, 120))),
    )
}

/// The interactive latency chart beside a readout of its cursor and view.
fn explorer(cursor: Option<ChartCursor>, view: ChartView, zoomed: bool) -> Node {
    let chart = Node::interactive_chart(EXPLORER, explorer_chart(), ChartInteraction::default())
        .with_id("explorer")
        .with_class("panel")
        .with_border_title(RichText::plain(" p50 / p99 latency, ms "));
    let point = cursor.map_or_else(
        || "[fg=#8298b8]Hover or use the arrows[/]".to_owned(),
        |cursor| {
            format!(
                "[fg=#e6eefb]{} at {:.0} s[/]\n[fg=#ffc978][bold]{:.1} ms[/][/]",
                EXPLORER_SERIES[cursor.series], cursor.x, cursor.y
            )
        },
    );
    let range = format!(
        "[fg=#e6eefb]{:.0} s to {:.0} s[/]{}",
        view.x_min,
        view.x_max,
        if zoomed {
            "  [fg=#67e8c0]zoomed[/]"
        } else {
            ""
        }
    );
    let readout = Node::column(
        102,
        vec![
            Node::label(103, "Cursor").with_class("caption"),
            markup(104, &point),
            Node::label(105, "").with_id("spacer-a"),
            Node::label(106, "Visible window").with_class("caption"),
            markup(107, &range),
            Node::label(108, ""),
            markup(
                109,
                "[fg=#8298b8]Wheel[/]  [fg=#e6eefb]zoom at the pointer[/]\n[fg=#8298b8]Drag[/]   [fg=#e6eefb]pan the window[/]\n[fg=#8298b8]+ / -[/]  [fg=#e6eefb]zoom at the cursor[/]\n[fg=#8298b8]h / l[/]  [fg=#e6eefb]pan left or right[/]\n[fg=#8298b8]0[/]      [fg=#e6eefb]reset the view[/]",
            ),
        ],
    )
    .with_id("readout")
    .with_class("panel")
    .with_border_title(RichText::plain(" Readout "));
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]RECEIVER LATENCY  /  EXPLORE[/]",
        Node::row(100, vec![chart, readout]).with_id("columns"),
        "Left/Right  Points     Up/Down  Series     +/-  Zoom     0  Reset     Esc  Exit",
    )
}

/// Refresh the readout from the chart's state, keeping its view and cursor.
fn refresh_explorer(session: &mut Session) -> Result<(), Error> {
    let state = session.chart_state(EXPLORER)?;
    session.submit(explorer(state.cursor, state.view, state.zoomed))
}

/// The screenshot shows a zoomed window with the crosshair on the burst.
fn start_explorer(session: &mut Session, svg: bool) -> Result<(), Error> {
    session.draw()?;
    session.focus(EXPLORER)?;
    if svg {
        session.set_chart_view(EXPLORER, Some(ChartView::new(40.0, 100.0, 0.0, 32.0)))?;
        for _ in 0..4 {
            session.inject_interaction(InteractionInput::Key {
                key: KeySymbol::Right,
                phase: KeyPhase::Press,
                modifiers: Modifiers::default(),
            })?;
            session.poll_interaction(Duration::ZERO)?;
        }
        session.inject_interaction(InteractionInput::Key {
            key: KeySymbol::Down,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })?;
        session.poll_interaction(Duration::ZERO)?;
        for _ in 0..12 {
            session.inject_interaction(InteractionInput::Key {
                key: KeySymbol::Right,
                phase: KeyPhase::Press,
                modifiers: Modifiers::default(),
            })?;
            session.poll_interaction(Duration::ZERO)?;
        }
    }
    refresh_explorer(session)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Notes,
    Signals,
    Controls,
    Editor,
    Split,
    Explore,
    Markets,
}

fn main() -> Result<(), Error> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let scene = if args.iter().any(|arg| arg == "signals") {
        Scene::Signals
    } else if args.iter().any(|arg| arg == "controls") {
        Scene::Controls
    } else if args.iter().any(|arg| arg == "editor") {
        Scene::Editor
    } else if args.iter().any(|arg| arg == "split") {
        Scene::Split
    } else if args.iter().any(|arg| arg == "explore") {
        Scene::Explore
    } else if args.iter().any(|arg| arg == "markets") {
        Scene::Markets
    } else {
        Scene::Notes
    };
    let svg = args.iter().any(|arg| arg == "--svg");
    let mut session = if svg && scene == Scene::Explore {
        // The scene drives the chart with injected keys before the export.
        Session::open(
            termite::SessionOptions::headless(Size::new(94, 24)).with_input(InputModes::ALL),
            Theme::default(),
        )?
    } else if svg {
        Session::headless(Size::new(94, 24), Theme::default())?
    } else {
        Session::open(
            termite::SessionOptions::new().with_input(
                InputModes::NONE.with_mouse(!matches!(scene, Scene::Signals | Scene::Markets)),
            ),
            Theme::default(),
        )?
    };
    if matches!(scene, Scene::Controls | Scene::Editor) {
        deck_colors(&mut session)?;
    }
    session.set_stylesheet(CSS)?;
    let mut notes = STARTING_NOTES;
    session.submit(match scene {
        Scene::Notes => field_notes(notes),
        Scene::Signals => signal_monitor(),
        Scene::Controls => controls(),
        Scene::Editor => editor_scene(),
        Scene::Split => workspace(),
        Scene::Explore => explorer(None, ChartView::new(0.0, 120.0, 0.0, 32.0), false),
        Scene::Markets => markets(),
    })?;
    bind(&mut session, KeySymbol::Escape, QUIT, "Exit")?;
    match scene {
        Scene::Notes => bind(
            &mut session,
            KeySymbol::Character('a'),
            APPEND,
            "Append sample",
        )?,
        Scene::Controls => start_controls(&mut session, svg)?,
        Scene::Editor => start_editor(&mut session)?,
        Scene::Explore => start_explorer(&mut session, svg)?,
        Scene::Signals | Scene::Split | Scene::Markets => {}
    }
    loop {
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        match session
            .poll_interaction(Duration::from_millis(50))?
            .map(|event| event.outcome)
        {
            Some(Event::Quit | Event::Action(QUIT)) => break,
            Some(Event::Action(APPEND)) if scene == Scene::Notes && notes < NOTES.len() => {
                notes += 1;
                session.submit(field_notes(notes))?;
            }
            _ => {}
        }
        if scene == Scene::Editor {
            complete_command(&mut session)?;
        }
        if scene == Scene::Explore {
            let mut changed = false;
            while session.poll_widget()?.is_some() {
                changed = true;
            }
            if changed {
                refresh_explorer(&mut session)?;
            }
        }
    }
    session.close()
}

// ─── Markets: candlesticks, box plots and a donut ──────────────────────────

/// Twenty hourly candles of relay credit prices with traded volume.
fn credit_candles() -> Vec<Candle> {
    let mut close = 102.0f64;
    (0..20)
        .map(|hour| {
            let t = f64::from(hour);
            let open = close;
            close = 104.0 + (t / 3.1).sin() * 7.0 + (t * 1.7).cos() * 2.5;
            let high = open.max(close) + 1.0 + (t * 2.3).sin().abs() * 2.0;
            let low = open.min(close) - 1.0 - (t * 1.3).cos().abs() * 2.0;
            let volume = 6.0 + ((t * 0.9).sin() * 40.0).abs() + (close - open).abs() * 8.0;
            // Hour 13 opens and closes at the same price: a doji.
            let close_at = if hour == 13 { open } else { close };
            Candle::new(t, open, high, low, close_at).with_volume(volume)
        })
        .collect()
}

/// Deterministic latency samples for one station, in milliseconds.
fn latencies(seed: f64, center: f64, spread: f64) -> Vec<f64> {
    (0..40)
        .map(|index| {
            let t = f64::from(index) + seed;
            center + (t * 2.39).sin() * spread + (t * 0.71).cos() * spread * 0.4
        })
        .chain([center + spread * 3.2])
        .collect()
}

fn markets() -> Node {
    let candles = ChartPresentation::new(
        14,
        ChartAxis::new(-0.5, 19.5).with_ticks([
            RichText::plain("06:00"),
            RichText::plain("16:00"),
            RichText::plain("now"),
        ]),
        ChartAxis::new(90.0, 116.0).with_ticks([
            RichText::plain("90"),
            RichText::plain("103"),
            RichText::plain("116"),
        ]),
    )
    .without_legend()
    .with_dataset(ChartDataset::candlestick(credit_candles()));
    let spread = ChartPresentation::new(
        14,
        ChartAxis::new(-0.5, 3.5),
        ChartAxis::new(0.0, 40.0).with_ticks([RichText::plain("0"), RichText::plain("40")]),
    )
    .without_legend()
    .with_dataset(ChartDataset::box_plot([
        ChartBox::from_samples(0.0, latencies(0.0, 12.0, 3.0)).with_label("N"),
        ChartBox::from_samples(1.0, latencies(5.0, 18.0, 4.5)).with_label("P"),
        ChartBox::from_samples(2.0, latencies(9.0, 9.0, 2.0)).with_label("W"),
        ChartBox::new(
            3.0,
            BoxStats::new(14.0, 20.0, 24.0, 27.0, 33.0).with_outliers([38.0]),
        )
        .with_label("S"),
    ]));
    let share = PieChart::new(
        14,
        [
            PieSlice::new("Telemetry", 46.0),
            PieSlice::new("Imaging", 31.0),
            PieSlice::new("Control", 15.0),
            PieSlice::new("Voice", 2.0),
            PieSlice::new("Beacon", 1.5),
        ],
    )
    .with_hole(0.55)
    .with_center_label("96 GB")
    .with_other(0.05, "Other")
    .with_legend(termite::PieLegendPosition::Bottom);
    let panels = Node::row(
        80,
        vec![
            Node::chart_presentation(81, candles)
                .with_id("candles")
                .with_class("panel")
                .with_border_title(RichText::plain(" Relay credits  /  OHLC ")),
            Node::chart_presentation(82, spread)
                .with_id("spread")
                .with_class("panel")
                .with_border_title(RichText::plain(" Latency ms ")),
            Node::pie_chart(83, share)
                .with_id("share")
                .with_class("panel")
                .with_border_title(RichText::plain(" Downlink share ")),
        ],
    )
    .with_id("markets");
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]RELAY MARKET  /  LAST 20 HOURS[/]",
        panels,
        "Candlesticks with volume   ·   Tukey box plots   ·   Donut with merged slices   Esc  Exit",
    )
}
