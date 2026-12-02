use std::time::Duration;
use termite::{
    BindingScope, Chart, ChartPoint, ChartRange, ChartSeries, Color, DrawingCommand, DrawingShape,
    DrawingStep, Error, Event, InputModes, KeyBinding, KeySymbol, MarkerBatch, MarkerMode,
    MarkerShape, Modifiers, Node, Point, RichText, SeriesKind, Session, Shortcut, Size, TextStyle,
    Theme,
};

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
            markup(2, title).identified("masthead"),
            body.identified("body"),
            Node::label(3, footer).identified("footer"),
        ],
    )
    .identified("showcase")
}

fn field_notes(count: usize) -> Node {
    let cards = NOTES
        .iter()
        .take(count)
        .enumerate()
        .map(|(index, source)| {
            markup(20 + index as u64, source).class(if index % 2 == 0 {
                "event"
            } else {
                "event-alt"
            })
        })
        .collect();
    let stream = Node::column(11, cards)
        .identified("stream")
        .class("panel")
        .with_border_title(RichText::plain(" Observation log "));
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]FIELD NOTES  /  NORTH STATION[/]",
        Node::column(10, vec![stream]),
        "Wheel  Scroll log                     a  Append sample                     Esc  Exit",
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
        .identified(id)
        .class("panel")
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
    .identified("latency")
    .class("panel")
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
            .class("metric"),
            markup(
                13,
                "[fg=#adc4e5]THROUGHPUT[/]\n[fg=#81b8ff][bold]4.2 kHz[/][/]",
            )
            .class("metric"),
            markup(
                14,
                "[fg=#adc4e5]ACTIVE RECEIVERS[/]\n[fg=#ffc978][bold]06 / 06[/][/]",
            )
            .class("metric"),
        ],
    )
    .identified("metrics");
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
    .identified("plots");
    shell(
        "[fg=#67e8c0][bold]ARRAY 07[/][/]   [fg=#adc4e5]SIGNAL MONITOR  /  LAST 60 SECONDS[/]",
        Node::column(10, vec![metrics, plots]),
        "Simulated telemetry   ·   Braille chart and drawing batch             Esc  Exit",
    )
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

fn main() -> Result<(), Error> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let plot = args.iter().any(|arg| arg == "signals");
    let svg = args.iter().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(94, 24), Theme::default())?
    } else {
        Session::live_with_input(
            Theme::default(),
            InputModes {
                mouse: !plot,
                ..InputModes::default()
            },
        )?
    };
    session.set_stylesheet(CSS)?;
    let mut notes = STARTING_NOTES;
    session.submit(if plot {
        signal_monitor()
    } else {
        field_notes(notes)
    })?;
    bind(&mut session, KeySymbol::Escape, QUIT, "Exit")?;
    if !plot {
        bind(
            &mut session,
            KeySymbol::Character('a'),
            APPEND,
            "Append sample",
        )?;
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
            Some(Event::Action(APPEND)) if !plot && notes < NOTES.len() => {
                notes += 1;
                session.submit(field_notes(notes))?;
            }
            _ => {}
        }
    }
    session.close()
}
