//! The Ratatui versions of the benchmark apps: `compare-ratatui dashboard|log|counter`.
//!
//! Each app follows the workload in docs/benchmarks.md: it draws once at
//! start, then draws again after every key the runner sends. `q` exits.

use std::io;

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Row, Sparkline, Table},
};

const TABLE_ROWS: usize = 200;
const SPARK_SAMPLES: usize = 60;
const LOG_LINES: usize = 10_000;

/// The next key press, or `None` for `q`.
fn next_key() -> io::Result<Option<char>> {
    loop {
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let KeyCode::Char(character) = key.code
        {
            return Ok((character != 'q').then_some(character));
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

    fn draw(&self, frame: &mut Frame) {
        let [labels, table, spark, hint] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(22),
            Constraint::Length(6),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        let [steps, last, max] = Layout::horizontal([Constraint::Fill(1); 3]).areas(labels);
        let last_value = self.samples.last().copied().unwrap_or(0);
        let max_value = self.samples.iter().copied().max().unwrap_or(0);
        frame.render_widget(Paragraph::new(format!("Steps: {}", self.step)), steps);
        frame.render_widget(Paragraph::new(format!("Last: {last_value}")), last);
        frame.render_widget(Paragraph::new(format!("Max: {max_value}")), max);
        let rows = self.values.iter().enumerate().map(|(row, value)| {
            Row::new([
                format!("{row:04}"),
                format!("host-{}", row % 13),
                value.to_string(),
            ])
        });
        frame.render_widget(
            Table::new(
                rows,
                [
                    Constraint::Length(6),
                    Constraint::Length(10),
                    Constraint::Length(6),
                ],
            )
            .header(Row::new(["ID", "Host", "Value"]).style(Style::new().fg(Color::BrightCyan)))
            .block(Block::new().borders(Borders::ALL).title("Hosts")),
            table,
        );
        frame.render_widget(
            Sparkline::default()
                .data(&self.samples)
                .max(100)
                .style(Style::new().fg(Color::Green))
                .block(Block::new().borders(Borders::ALL).title("Load")),
            spark,
        );
        frame.render_widget(Paragraph::new("n: next step  q: quit"), hint);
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

fn run(terminal: &mut DefaultTerminal, app: &str) -> io::Result<()> {
    match app {
        "dashboard" => {
            let mut dashboard = Dashboard::new();
            loop {
                terminal.draw(|frame| dashboard.draw(frame))?;
                match next_key()? {
                    None => return Ok(()),
                    Some('n') => dashboard.advance(),
                    Some(_) => {}
                }
            }
        }
        "log" => {
            let lines: Vec<String> = (0..LOG_LINES).map(log_line).collect();
            let mut top = 0;
            loop {
                terminal.draw(|frame| {
                    let area = frame.area();
                    // Like any long Ratatui list, only the visible slice is built.
                    let visible: Vec<Line> = lines
                        .iter()
                        .skip(top)
                        .take(area.height as usize)
                        .map(|line| Line::raw(line.as_str()))
                        .collect();
                    frame.render_widget(Paragraph::new(visible), area);
                })?;
                match next_key()? {
                    None => return Ok(()),
                    Some('j') => top = (top + 1).min(LOG_LINES - 1),
                    Some(_) => {}
                }
            }
        }
        "counter" => {
            let mut count = 0i64;
            loop {
                terminal.draw(|frame| {
                    let [value, hint] =
                        Layout::vertical([Constraint::Length(1), Constraint::Length(1)])
                            .areas(frame.area());
                    frame.render_widget(Paragraph::new(format!("Count: {count}")), value);
                    frame.render_widget(Paragraph::new("+: add  q: quit"), hint);
                })?;
                match next_key()? {
                    None => return Ok(()),
                    Some('+') => count += 1,
                    Some(_) => {}
                }
            }
        }
        other => Err(io::Error::other(format!("unknown app {other}"))),
    }
}

fn main() -> io::Result<()> {
    let app = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "dashboard".to_owned());
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &app);
    ratatui::restore();
    result
}
