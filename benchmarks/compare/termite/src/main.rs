//! The Termite (Rust) versions of the benchmark apps: `compare-termite dashboard|log|counter`.
//!
//! Each app follows the workload in docs/benchmarks.md: it draws once at
//! start, then draws again after every key the runner sends. `q` exits.

use std::{collections::BTreeMap, time::Duration};

use termite::{
    BindingScope, Error, Event, KeyBinding, KeySymbol, LogView, Modifiers, Node, Property,
    RichText, Session, Shortcut, Sparkline, SparklineSample, Table, TableColumn, TableOptions,
    TableRow, Theme, Update, Widget,
};

const TABLE_ROWS: usize = 200;
const SPARK_SAMPLES: usize = 60;
const LOG_LINES: usize = 10_000;

const QUIT: u64 = 1;
const NEXT: u64 = 2;
const DOWN: u64 = 3;
const ADD: u64 = 4;

const CSS: &str = "
    #labels { layout: horizontal; height: 1; }
    #labels > * { width: 1fr; }
    #hosts { border: round #32476b; height: 22; }
    #load { border: round #32476b; height: 6; color: green; }
    #hosts > * { color: white; }
";

fn bind(session: &mut Session) -> Result<(), Error> {
    for (key, action) in [('q', QUIT), ('n', NEXT), ('j', DOWN), ('+', ADD)] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Character(key),
                    modifiers: Modifiers::default(),
                },
                action,
                label: String::new(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    Ok(())
}

/// Draw, then wait for the next bound key. `None` means quit.
fn next_action(session: &mut Session) -> Result<Option<u64>, Error> {
    session.draw()?;
    loop {
        if let Some(routed) = session.poll_interaction(Duration::from_secs(3600))? {
            match routed.outcome {
                Event::Quit | Event::Action(QUIT) => return Ok(None),
                Event::Action(action) => return Ok(Some(action)),
                _ => {}
            }
        }
    }
}

struct Dashboard {
    step: u64,
    values: Vec<u64>,
    samples: Vec<u64>,
}

impl Dashboard {
    fn new() -> Self {
        Self {
            step: 0,
            values: (0..TABLE_ROWS as u64).map(|row| row * 7 % 100).collect(),
            samples: Vec::new(),
        }
    }

    fn advance(&mut self) {
        self.step += 1;
        let value = self.step * 37 % 100;
        self.values[self.step as usize % TABLE_ROWS] = value;
        self.samples.push(value);
        if self.samples.len() > SPARK_SAMPLES {
            self.samples.remove(0);
        }
    }

    fn view(&self, columns: u16) -> Node {
        let last = self.samples.last().copied().unwrap_or(0);
        let max = self.samples.iter().copied().max().unwrap_or(0);
        let table_columns = [("ID", 6), ("Host", 10), ("Value", 6)]
            .into_iter()
            .enumerate()
            .map(|(key, (header, width))| TableColumn {
                key: key as u64,
                header: header.into(),
                width,
                footer: None,
            })
            .collect();
        let rows = self
            .values
            .iter()
            .enumerate()
            .map(|(row, value)| TableRow {
                key: row as u64,
                cells: BTreeMap::from([
                    (0, format!("{row:04}")),
                    (1, format!("host-{}", row % 13)),
                    (2, value.to_string()),
                ]),
            })
            .collect();
        let table = Table::new(
            table_columns,
            rows,
            TableOptions {
                height: 20,
                ..TableOptions::default()
            },
        );
        Node::column(
            1,
            vec![
                Node::row(
                    2,
                    vec![
                        Node::label(3, format!("Steps: {}", self.step)),
                        Node::label(4, format!("Last: {last}")),
                        Node::label(5, format!("Max: {max}")),
                    ],
                )
                .identified("labels"),
                Node::widget(6, Widget::table(table))
                    .identified("hosts")
                    .with_border_title(RichText::plain("Hosts")),
                Node::sparkline(
                    7,
                    Sparkline {
                        samples: self
                            .samples
                            .iter()
                            .map(|&value| SparklineSample::from(value as i64))
                            .collect(),
                        columns: columns.saturating_sub(2),
                        rows: 4,
                        bounds: Some((0, 100)),
                        ..Sparkline::default()
                    },
                )
                .identified("load")
                .with_border_title(RichText::plain("Load")),
                Node::label(8, "n: next step  q: quit"),
            ],
        )
    }
}

fn log_line(index: usize) -> String {
    format!(
        "{index:05} INFO worker-{} handled request /api/items/{} in {} ms",
        index % 8,
        index % 500,
        index % 97
    )
}

fn main() -> Result<(), Error> {
    let app = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "dashboard".to_owned());
    let mut session = Session::live(Theme::default())?;
    bind(&mut session)?;
    match app.as_str() {
        "dashboard" => {
            session.set_stylesheet(CSS)?;
            let mut dashboard = Dashboard::new();
            let columns = session.draw()?.size().columns;
            session.submit(dashboard.view(columns))?;
            while let Some(action) = next_action(&mut session)? {
                if action == NEXT {
                    dashboard.advance();
                    session.submit(dashboard.view(columns))?;
                }
            }
        }
        "log" => {
            let mut log = LogView::new(LOG_LINES, false);
            for index in 0..LOG_LINES {
                log.append_plain(log_line(index));
            }
            let rows = session.draw()?.size().rows;
            session.submit(Node::widget(1, Widget::log(log, rows)))?;
            let mut top = 0;
            session.scroll_log(1, 0, top)?;
            while let Some(action) = next_action(&mut session)? {
                if action == DOWN {
                    top = (top + 1).min(LOG_LINES - 1);
                    session.scroll_log(1, 0, top)?;
                }
            }
        }
        "counter" => {
            let mut count = 0i64;
            session.submit(Node::column(
                1,
                vec![
                    Node::label(2, format!("Count: {count}")),
                    Node::label(3, "+: add  q: quit"),
                ],
            ))?;
            while let Some(action) = next_action(&mut session)? {
                if action == ADD {
                    count += 1;
                    session.update(&[Update {
                        key: 2,
                        property: Property::Text(format!("Count: {count}")),
                    }])?;
                }
            }
        }
        other => {
            session.close()?;
            eprintln!("unknown app {other}");
            std::process::exit(2);
        }
    }
    session.close()
}
