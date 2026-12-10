// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;

use termite::{
    Color, ColorDepth, Dock, DrawText, Edge, Error, Event, Grid, GridItem, Input, Layer, Node,
    RuntimeEvent, Session, Size, Style, Theme, Track, WorkResult,
};

const STYLES: &str = "
    #dashboard > label { color: var(--accent); bold: true; }
    button:focus { color: var(--accent) !important; }
    .activity label { color: cyan; }
";
const START_SIZE: Size = Size::new(32, 7);
const INTERVAL: Duration = Duration::from_secs(1);

struct Dashboard {
    ticks: u64,
    brighter: bool,
    note: String,
}

impl Dashboard {
    fn view(&self) -> Node {
        let activity = Node::scroll(
            7,
            Size::new(24, 5),
            0,
            0,
            Node::column(
                8,
                vec![
                    Node::label(9, format!("Ticks: {}", self.ticks)),
                    Node::label(10, self.note.clone()),
                    Node::label(11, "Activity ready"),
                ],
            ),
        )
        .class("activity");
        let grid = Node::grid(
            4,
            Grid {
                columns: vec![Track::Fraction(2), Track::Fraction(1)],
                rows: vec![Track::Cells(1), Track::Fraction(1)],
                column_gap: 1,
                row_gap: 0,
                children: vec![
                    item(0, 0, Node::label(5, "Termite")),
                    item(1, 0, Node::button(12, "Theme", 1)),
                    item(0, 1, activity),
                ],
            },
        )
        .identified("dashboard");
        Node::dock(
            1,
            vec![Dock {
                edge: Edge::Bottom,
                length: 1,
                node: Node::label(2, "Esc to close"),
            }],
            Node::layers(
                3,
                grid,
                vec![Layer {
                    x: 20,
                    y: 2,
                    size: Size::new(8, 1),
                    node: Node::canvas(
                        6,
                        vec![DrawText {
                            x: 0,
                            y: 0,
                            text: "▰▰▱".into(),
                            style: Style {
                                foreground: Color::Cyan,
                                ..Style::default()
                            },
                        }],
                    ),
                }],
            ),
        )
    }

    fn apply(&mut self, session: &mut Session, event: Event) -> Result<bool, Error> {
        if event == Event::Quit {
            return Ok(false);
        }
        if event == Event::Action(1) {
            self.brighter = !self.brighter;
            let accent = if self.brighter {
                Color::Rgb(255, 165, 0)
            } else {
                Color::Rgb(66, 209, 174)
            };
            session.set_color_token("accent", accent)?;
        }
        let mut changed = false;
        while let Some(event) = session.poll_runtime()? {
            match event {
                RuntimeEvent::Timer { action: 2, .. } => {
                    self.ticks = self.ticks.saturating_add(1);
                    changed = true;
                }
                RuntimeEvent::Worker {
                    result: WorkResult::Completed(value),
                    ..
                } => {
                    self.note = format!("Worker: {value}");
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            session.submit(self.view())?;
        }
        if changed || event != Event::Idle {
            session.draw()?;
        }
        Ok(true)
    }
}

fn item(column: u16, row: u16, node: Node) -> GridItem {
    GridItem {
        column,
        row,
        column_span: 1,
        row_span: 1,
        node,
    }
}

fn main() -> Result<(), Error> {
    let headless = std::env::args().any(|value| value == "--headless");
    let mut session = if headless {
        Session::headless(START_SIZE, Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    let mut dashboard = Dashboard {
        ticks: 0,
        brighter: false,
        note: "Waiting for worker".into(),
    };
    session.set_color_token("accent", Color::Rgb(66, 209, 174))?;
    session.set_stylesheet(STYLES)?;
    session.submit(dashboard.view())?;
    session.schedule_timer(7, INTERVAL, Some(INTERVAL), 2)?;
    session.draw()?;
    if headless {
        session.set_color_depth(ColorDepth::Indexed)?;
        session.advance_clock(INTERVAL)?;
        session.inject(Input::Resize(Size::new(28, 6)))?;
        let event = session.poll(Duration::ZERO)?;
        dashboard.apply(&mut session, event)?;
        session.inject(Input::Enter)?;
        let event = session.poll(Duration::ZERO)?;
        dashboard.apply(&mut session, event)?;
        let frame = session.draw()?;
        for row in frame.cells().chunks(usize::from(frame.size().columns)) {
            println!(
                "{}",
                row.iter()
                    .map(|cell| cell.symbol.as_str())
                    .collect::<String>()
            );
        }
    } else {
        session.spawn_worker(7, Some(1), |_| Ok(42))?;
        loop {
            let event = session.poll(Duration::from_millis(50))?;
            if !dashboard.apply(&mut session, event)? {
                break;
            }
        }
    }
    session.close()
}
