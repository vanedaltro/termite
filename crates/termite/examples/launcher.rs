//! A tool launcher for the Array 07 observatory: a Braille emblem, recently
//! used tools with large indices, recommended tools and an item grid of
//! instruments in a scrolling body.
//!
//! Run with `cargo run -p termite-tui --example launcher`. The arrow keys or
//! Tab select a card, a click selects one, Enter or 1 to 3 launches, the wheel
//! scrolls, and Escape or `q` exits. `--svg` prints the first frame as SVG.

use std::time::Duration;
use termite::{
    AttributedRichText, BindingScope, ChromeTextStyle, Color, DrawingShape, DrawingStep, Error,
    Event, FooterGroup, FooterHintStyles, FooterOptions, FooterPresentation, FooterRunStyle,
    InputModes, InteractionInput, ItemGrid, KeyBinding, KeySymbol, MarkerBatch, MarkerMode,
    MarkerShape, Modifiers, Node, Notification, Point, PointerKind, RichText, Session, Shortcut,
    Size, TextStyle, Theme,
};

const CSS: &str = "
    #launcher { background: #0a1020; }
    #masthead { height: 9; background: #101b30; padding: 1 2; margin: 1 2 0 2; }
    #emblem { width: 34; margin-right: 3; }
    #about { width: 1fr; }
    #about > * { height: 1; }
    #name { height: 1; }
    #tagline { color: #67e8c0; }
    #credit { color: #adc4e5; }
    #policy { color: #e6eefb; margin-top: 1; }
    #links { color: #adc4e5; margin-top: 1; }
    #body {
        height: 1fr; overflow-y: auto; padding: 1 1 0 2;
        scrollbar-color: #5b4f99; scrollbar-background: #14233d; scrollbar-size-vertical: 1;
    }
    #recent { height: 5; margin-right: 1; }
    .recent { width: 36; height: 5; padding: 0 1; margin-right: 2; border: blank; }
    .recent.selected { border: solid #b7a4ff; }
    .index { width: 3; height: 3; margin-right: 2; color: #67e8c0; }
    .recent-text { width: 1fr; }
    .recent-text > * { height: 1; text-overflow: ellipsis; }
    .heading { height: 1; margin: 1 0 1 1; color: #ffc978; }
    #recommended { height: 8; margin-right: 1; }
    .wide { width: 1fr; height: 8; border: solid #32476b; padding: 0 2; }
    .wide.selected { border: solid #b7a4ff; }
    .card-title { height: 1; }
    .title { width: 1fr; color: #e6eefb; }
    .tag { width: auto; background: #24406a; color: #b7a4ff; padding: 0 1; }
    .subtitle { height: 1; color: #81b8ff; }
    .text { color: #adc4e5; text-wrap: wrap; height: auto; }
    #instruments { grid-gutter: 1 3; margin-right: 1; padding: 0 1; }
    .tool { height: 7; border: blank; padding: 0 1; }
    .tool.selected { border: solid #b7a4ff; }
    #footer { height: 1; background: #0a1020; margin: 0 1; }
";

/// Recently used tools: title, maintainer and a one-line description.
const RECENT: [(&str, &str, &str); 3] = [
    (
        "Spectra Reducer",
        "Calibration team",
        "Turns raw sweeps into calibrated spectra ready for the archive.",
    ),
    (
        "Beacon Scheduler",
        "Operations",
        "Plans beacon passes around relay handoffs and weather holds.",
    ),
    (
        "Drift Inspector",
        "Baseline group",
        "Compares baselines between station pairs over a window.",
    ),
];

/// Wide recommendation cards. Descriptions use markup for emphasis.
const RECOMMENDED: [(&str, &str, &str, &str); 2] = [
    (
        "Polar Relay Uplink",
        "Relay operations",
        "uplink",
        "Streams checksummed frames from the polar relay to the north archive. Start a session with [bold][fg=#e6eefb]relay-uplink --window 60s[/][/] and keep [fg=#67e8c0][bold]12 dB[/][/] of headroom on the quiet band.",
    ),
    (
        "Spectra Reducer",
        "Calibration team",
        "reduce",
        "Reduces raw sweeps to calibrated spectra in one pass, with reference sweeps applied automatically. New stations receive [fg=#67e8c0][bold]40 hours[/][/] of reduction time each window.",
    ),
];

/// The instrument grid: title, maintainer, tag and description.
const INSTRUMENTS: [(&str, &str, &str, &str); 9] = [
    (
        "Beacon Scheduler",
        "Operations",
        "plan",
        "Plans beacon passes around relay handoffs and weather holds.",
    ),
    (
        "Drift Inspector",
        "Baseline group",
        "inspect",
        "Compares station baselines over any window and flags drift.",
    ),
    (
        "Gain Tuner",
        "Receiver lab",
        "tune",
        "Sweeps receiver gain against the quiet band and keeps the best.",
    ),
    (
        "Horizon Planner",
        "Operations",
        "plan",
        "Shows which relays clear the horizon in the next six hours.",
    ),
    (
        "Archive Browser",
        "Archive team",
        "archive",
        "Searches stored spectra by station, band and window.",
    ),
    (
        "Noise Mapper",
        "Receiver lab",
        "inspect",
        "Maps interference across the western stations by hour.",
    ),
    (
        "Frame Verifier",
        "Archive team",
        "archive",
        "Checks frame checksums before an archive export.",
    ),
    (
        "Mirror Aligner",
        "Optics",
        "tune",
        "Guides the orbital mirror back onto its reference star.",
    ),
    (
        "Weather Watch",
        "Operations",
        "plan",
        "Collects advisories for every station in one feed.",
    ),
];

const QUIT: u64 = 1;
const LAUNCH: u64 = 2;
const QUICK: u64 = 10;
const NEXT: u64 = 3;
const PREVIOUS: u64 = 4;
const RECENT_KEY: u64 = 100;
const WIDE_KEY: u64 = 200;
const TOOL_KEY: u64 = 300;

fn styled(source: &str) -> AttributedRichText {
    AttributedRichText::from_markup(source).expect("valid launcher markup")
}

fn text(key: u64, source: &str) -> Node {
    Node::attributed_text(key, styled(source))
}

/// Where one Braille dot of the emblem falls: on the ring, on the lit or
/// shaded side of the planet, or nowhere.
#[derive(PartialEq)]
enum Dot {
    Ring,
    Lit,
    Shade,
    Empty,
}

/// A ringed planet. `dx` and `dy` are dot offsets from the emblem center.
fn dot(dx: f64, dy: f64) -> Dot {
    // The ring is an ellipse tilted by a sixth of a radian.
    let (sin, cos) = (-0.16_f64).sin_cos();
    let (rx, ry) = (dx * cos + dy * sin, -dx * sin + dy * cos);
    let ring = (rx / 25.0).powi(2) + (ry / 5.5).powi(2);
    let planet = dx * dx + dy * dy;
    let on_ring = (0.72..1.0).contains(&ring);
    // The far half of the ring passes behind the planet.
    if on_ring && (planet > 72.0 || ry > 0.0) {
        Dot::Ring
    } else if planet <= 72.0 {
        // Light comes from the upper left.
        if (dx + 3.0).powi(2) + (dy + 3.0).powi(2) < 64.0 {
            Dot::Lit
        } else {
            Dot::Shade
        }
    } else {
        Dot::Empty
    }
}

/// A ringed planet in Braille dots over a faint dotted field.
fn emblem() -> Node {
    let (width, height) = (34_u16, 7_u16);
    let (cx, cy) = (f64::from(width), f64::from(height) * 2.0);
    let (mut field, mut ring, mut lit, mut shade) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in 0..i32::from(height) * 4 {
        for x in 0..i32::from(width) * 2 {
            let at = |x: i32, y: i32| dot(f64::from(x) - cx + 0.5, f64::from(y) - cy + 0.5);
            let point = Point { x, y };
            match at(x, y) {
                Dot::Ring => ring.push(point),
                Dot::Lit => lit.push(point),
                Dot::Shade => shade.push(point),
                Dot::Empty => {
                    // Field dots stay out of any cell the figure touches, since
                    // a Braille cell has a single color.
                    let (cell_x, cell_y) = (x - x % 2, y - y % 4);
                    let clear = (0..2)
                        .all(|ox| (0..4).all(|oy| at(cell_x + ox, cell_y + oy) == Dot::Empty));
                    if clear && x % 2 == 0 && y % 4 == 1 {
                        field.push(point);
                    }
                }
            }
        }
    }
    let shape = |points: Vec<Point>, color: Color| MarkerShape {
        geometry: DrawingShape::Points { points },
        style: TextStyle {
            foreground: Some(color),
            ..TextStyle::default()
        },
    };
    Node::drawing_with_steps(
        2,
        Size::new(width, height),
        vec![DrawingStep::Markers(MarkerBatch {
            mode: MarkerMode::Braille,
            shapes: vec![
                shape(field, Color::Rgb(50, 71, 107)),
                shape(shade, Color::Rgb(91, 79, 153)),
                shape(lit, Color::Rgb(183, 164, 255)),
                shape(ring, Color::Rgb(103, 232, 192)),
            ],
        })],
    )
    .identified("emblem")
}

fn masthead() -> Node {
    Node::row(
        1,
        vec![
            emblem(),
            Node::column(
                3,
                vec![
                    text(
                        4,
                        "[fg=#67e8c0]◆[/] [bold][fg=#e6eefb]Array 07 Workbench[/][/]  [bg=#24406a][fg=#b7a4ff] v0.7.2 [/][/]",
                    )
                    .identified("name"),
                    Node::label(5, "Every pipeline for the north station in one place")
                        .identified("tagline"),
                    Node::label(6, "Maintained by the observatory operations team, North Station")
                        .identified("credit"),
                    text(
                        7,
                        "Report a station outage to the [underline][fg=#81b8ff]duty operator[/][/] before launching a tool.",
                    )
                    .identified("policy"),
                    text(
                        8,
                        "Docs: [underline][fg=#81b8ff]Handbook[/][/]   Issues: [underline][fg=#81b8ff]Tracker[/][/]",
                    )
                    .identified("links"),
                ],
            )
            .identified("about"),
        ],
    )
    .identified("masthead")
}

/// Every card's key in selection order: recent, recommended, instruments.
fn card_keys() -> Vec<u64> {
    let keys = |base: u64, count: usize| (0..count as u64).map(move |index| base + index * 10);
    keys(RECENT_KEY, RECENT.len())
        .chain(keys(WIDE_KEY, RECOMMENDED.len()))
        .chain(keys(TOOL_KEY, INSTRUMENTS.len()))
        .collect()
}

/// The card that owns `key`: card keys are multiples of ten and their parts
/// use the nine keys after them.
fn card_of(key: u64) -> Option<u64> {
    let card = key - key % 10;
    card_keys().contains(&card).then_some(card)
}

/// Add the `selected` class to the selected card.
fn mark(node: Node, key: u64, selected: u64) -> Node {
    if key == selected {
        node.class("selected")
    } else {
        node
    }
}

fn recent(selected: u64) -> Node {
    let cards = RECENT
        .iter()
        .enumerate()
        .map(|(index, (title, team, description))| {
            let key = RECENT_KEY + index as u64 * 10;
            let card = Node::row(
                key,
                vec![
                    Node::formatted_digits(key + 1, (index + 1).to_string()).class("index"),
                    Node::column(
                        key + 2,
                        vec![
                            text(key + 3, &format!("[fg=#e6eefb]{title}[/]")),
                            text(key + 4, &format!("[italic][fg=#81b8ff]{team}[/][/]")),
                            Node::label(key + 5, *description),
                        ],
                    )
                    .class("recent-text"),
                ],
            )
            .class("recent");
            mark(card, key, selected)
        })
        .collect();
    Node::row(20, cards).identified("recent")
}

/// A card title with its tag at the right, an italic subtitle and wrapped text.
fn card(key: u64, (title, team, tag, description): (&str, &str, &str, &str)) -> Vec<Node> {
    vec![
        Node::row(
            key + 1,
            vec![
                Node::label(key + 2, title).class("title"),
                Node::label(key + 3, tag).class("tag"),
            ],
        )
        .class("card-title"),
        text(key + 4, &format!("[italic]{team}[/]")).class("subtitle"),
        text(key + 5, &format!("[fg=#adc4e5]{description}[/]")).class("text"),
    ]
}

fn recommended(selected: u64) -> Node {
    let cards = RECOMMENDED
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let key = WIDE_KEY + index as u64 * 10;
            mark(
                Node::column(key, card(key, *entry)).class("wide"),
                key,
                selected,
            )
        })
        .collect();
    Node::row(21, cards).identified("recommended")
}

fn instruments(selected: u64) -> Node {
    let cards = INSTRUMENTS
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let key = TOOL_KEY + index as u64 * 10;
            mark(
                Node::column(key, card(key, *entry)).class("tool"),
                key,
                selected,
            )
        })
        .collect();
    Node::column(22, cards)
        .with_item_grid(ItemGrid::new(30))
        .identified("instruments")
}

fn footer() -> Node {
    let key_style = FooterRunStyle::new(ChromeTextStyle::new(TextStyle {
        foreground: Some(Color::Rgb(230, 238, 251)),
        bold: Some(true),
        ..TextStyle::default()
    }));
    let description = FooterRunStyle::new(ChromeTextStyle::new(TextStyle {
        foreground: Some(Color::Rgb(130, 152, 184)),
        ..TextStyle::default()
    }))
    .with_padding(1, 2);
    Node::footer_with_groups(
        9,
        FooterOptions::default(),
        FooterPresentation {
            deduplicate_actions: true,
            ..FooterPresentation::default()
        },
        vec![
            FooterGroup {
                label: "Select".into(),
                actions: vec![PREVIOUS, NEXT],
                compact: true,
            },
            FooterGroup {
                label: "Quick launch".into(),
                actions: vec![QUICK, QUICK + 1, QUICK + 2],
                compact: true,
            },
        ],
    )
    .with_footer_hint_styles(FooterHintStyles {
        key: key_style,
        description,
    })
    .identified("footer")
}

fn view(selected: u64) -> Node {
    let body = Node::column(
        11,
        vec![
            recent(selected),
            text(12, "[underline]Recommended[/]").class("heading"),
            recommended(selected),
            text(13, "[underline]Instruments[/]").class("heading"),
            instruments(selected),
        ],
    )
    .identified("body");
    Node::column(10, vec![masthead(), body, footer()]).identified("launcher")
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

/// The title of the card with `key`.
fn title(key: u64) -> Option<&'static str> {
    let index = |base: u64| usize::try_from((key - base) / 10).ok();
    match key {
        RECENT_KEY..WIDE_KEY => RECENT.get(index(RECENT_KEY)?).map(|card| card.0),
        WIDE_KEY..TOOL_KEY => RECOMMENDED.get(index(WIDE_KEY)?).map(|card| card.0),
        _ => INSTRUMENTS.get(index(TOOL_KEY)?).map(|card| card.0),
    }
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(120, 40), Theme::default())?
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
    let cards = card_keys();
    let mut selected = 0;
    session.submit(view(cards[selected]))?;
    bind(&mut session, KeySymbol::Left, PREVIOUS, "Select")?;
    bind(&mut session, KeySymbol::Right, NEXT, "Select")?;
    bind(&mut session, KeySymbol::Tab, NEXT, "Next")?;
    bind(&mut session, KeySymbol::Enter, LAUNCH, "Launch")?;
    for (index, digit) in ['1', '2', '3'].into_iter().enumerate() {
        bind(
            &mut session,
            KeySymbol::Character(digit),
            QUICK + index as u64,
            "Quick launch",
        )?;
    }
    bind(&mut session, KeySymbol::Escape, QUIT, "Quit")?;
    bind(&mut session, KeySymbol::Character('q'), QUIT, "Quit")?;
    loop {
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        let Some(routed) = session.poll_interaction(Duration::from_millis(50))? else {
            continue;
        };
        let previous = selected;
        let mut launch = None;
        match routed.outcome {
            Event::Quit | Event::Action(QUIT) => break,
            Event::Action(NEXT) => selected = (selected + 1) % cards.len(),
            Event::Action(PREVIOUS) => selected = (selected + cards.len() - 1) % cards.len(),
            Event::Action(LAUNCH) => launch = title(cards[selected]),
            Event::Action(action @ QUICK..=12) => {
                launch = RECENT.get((action - QUICK) as usize).map(|card| card.0);
            }
            // A click on any part of a card selects it.
            Event::Targeted(key)
                if matches!(
                    routed.input,
                    InteractionInput::Pointer {
                        pointer: PointerKind::Down(_),
                        ..
                    }
                ) =>
            {
                if let Some(card) = card_of(key) {
                    selected = cards
                        .iter()
                        .position(|&each| each == card)
                        .unwrap_or(selected);
                }
            }
            _ => {}
        }
        if selected != previous {
            session.submit(view(cards[selected]))?;
            session.reveal_component(cards[selected])?;
        }
        if let Some(title) = launch {
            session.notify(
                Notification::new(RichText::plain(format!("{title} is starting")))
                    .with_title("Launch"),
            )?;
        }
    }
    session.close()
}
