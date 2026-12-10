//! A monitoring dashboard, in immediate mode.
//!
//! Gauges show the current resource use, sparklines the recent request
//! rate and network traffic, a chart the latency of the selected service
//! and a table every service with its health. Data comes from a
//! [`Source`]; the starter ships [`Simulated`], a deterministic generator,
//! so the screen is the same on every machine and in tests. Implement
//! [`Source`] to plot real numbers.
//!
//! The structure is the one every cookbook starter uses:
//!
//! - [`App`] holds all state. [`App::update`] applies one event and
//!   [`App::draw`] paints the whole screen; neither touches the terminal.
//! - [`run`] is the event loop the binary uses. It takes a sample once a
//!   second and redraws.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use termite::immediate::{
    Block, BorderType, CellStyle, Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout,
};
use termite::{
    ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind, ChartPresentation, Color, Error,
    InteractionInput, KeyPhase, KeySymbol, LineGauge, LineGaugeSegment, MarkerMode, Rect, RichText,
    Sparkline, SparklineSample, TextAttributeOverrides, TextStyle,
};

/// How often the loop takes a sample.
pub const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
/// How many samples the history keeps (two minutes at one per second).
pub const HISTORY: usize = 120;

const BORDER: Color = Color::Rgb(50, 71, 107);
const TITLE: Color = Color::Rgb(230, 238, 251);
const MUTED: Color = Color::Rgb(130, 152, 184);
const GREEN: Color = Color::Rgb(103, 232, 192);
const AMBER: Color = Color::Rgb(255, 201, 120);
const RED: Color = Color::Rgb(240, 113, 120);
const BLUE: Color = Color::Rgb(129, 184, 255);

/// What the loop does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

/// One service's numbers in a sample.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceSample {
    pub name: &'static str,
    /// Requests per second.
    pub rate: u64,
    /// Median and 99th percentile latency in milliseconds.
    pub p50: f64,
    pub p99: f64,
    /// Failed requests per second.
    pub errors: u64,
}

impl ServiceSample {
    /// Healthy below 1% errors and 400 ms p99, failing above 5% errors.
    pub fn health(&self) -> Health {
        let error_rate = self.errors as f64 / self.rate.max(1) as f64;
        if error_rate > 0.05 {
            Health::Failing
        } else if error_rate > 0.01 || self.p99 > 400.0 {
            Health::Degraded
        } else {
            Health::Healthy
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    Healthy,
    Degraded,
    Failing,
}

impl Health {
    fn mark(self) -> (&'static str, Color) {
        match self {
            Health::Healthy => ("● ok", GREEN),
            Health::Degraded => ("▲ slow", AMBER),
            Health::Failing => ("✖ down", RED),
        }
    }
}

/// Everything measured at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Percentages.
    pub cpu: u64,
    pub memory: u64,
    pub disk: u64,
    /// Kilobytes per second received and sent.
    pub received: u64,
    pub sent: u64,
    pub services: Vec<ServiceSample>,
}

/// Where the numbers come from.
pub trait Source {
    /// Take the sample for step `tick` (0, 1, 2, ...).
    fn sample(&mut self, tick: u64) -> Sample;
}

/// A deterministic simulation: the same tick always gives the same sample.
#[derive(Debug, Clone, Copy, Default)]
pub struct Simulated;

pub const SERVICES: [&str; 5] = ["gateway", "orders", "payments", "search", "email"];

/// A pseudo-random number in `0..range` that depends only on its inputs
/// (a SplitMix64 step).
fn hash(tick: u64, stream: u64, range: u64) -> u64 {
    let mut z = tick
        .wrapping_add(stream.wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) % range.max(1)
}

/// A smooth daily-traffic-like curve in `0..=100` with some jitter.
fn curve(tick: u64, stream: u64) -> u64 {
    let phase = (tick + stream * 11) % 60;
    let triangle = if phase < 30 { phase } else { 60 - phase };
    (30 + triangle * 2 + hash(tick, stream, 10)).min(100)
}

impl Source for Simulated {
    fn sample(&mut self, tick: u64) -> Sample {
        let services = SERVICES
            .iter()
            .enumerate()
            .map(|(index, &name)| {
                let stream = index as u64 + 10;
                let rate = 50 + curve(tick, stream) * 4;
                let p50 = 20.0 + hash(tick, stream + 100, 30) as f64;
                // Payments has a bad minute every few minutes.
                let incident = name == "payments" && (tick / 20) % 3 == 1;
                let p99 = p50 * 3.0
                    + if incident {
                        450.0
                    } else {
                        hash(tick, stream + 200, 80) as f64
                    };
                let errors = if incident {
                    rate / 12
                } else {
                    hash(tick, stream + 300, 2)
                };
                ServiceSample {
                    name,
                    rate,
                    p50,
                    p99,
                    errors,
                }
            })
            .collect();
        Sample {
            cpu: curve(tick, 1),
            memory: 40 + curve(tick / 4, 2) / 3,
            disk: 62 + tick / 30 % 5,
            received: 200 + curve(tick, 3) * 9,
            sent: 80 + curve(tick, 4) * 3,
            services,
        }
    }
}

/// How the service table is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Rate,
    Latency,
    Health,
}

impl SortBy {
    fn next(self) -> Self {
        match self {
            SortBy::Name => SortBy::Rate,
            SortBy::Rate => SortBy::Latency,
            SortBy::Latency => SortBy::Health,
            SortBy::Health => SortBy::Name,
        }
    }

    fn label(self) -> &'static str {
        match self {
            SortBy::Name => "name",
            SortBy::Rate => "rate",
            SortBy::Latency => "p99",
            SortBy::Health => "health",
        }
    }
}

/// The whole state of the dashboard.
pub struct App {
    source: Box<dyn Source>,
    pub tick: u64,
    pub paused: bool,
    pub history: VecDeque<Sample>,
    /// The selected service, by name, so it survives re-sorting.
    pub selected: &'static str,
    pub sort: SortBy,
}

impl App {
    /// A dashboard reading from `source`, with one sample taken.
    pub fn new(source: Box<dyn Source>) -> Self {
        let mut app = Self {
            source,
            tick: 0,
            paused: false,
            history: VecDeque::with_capacity(HISTORY),
            selected: SERVICES[0],
            sort: SortBy::Name,
        };
        app.take_sample();
        app
    }

    fn take_sample(&mut self) {
        let sample = self.source.sample(self.tick);
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(sample);
        self.tick += 1;
    }

    /// Take the next sample unless paused. The event loop calls this once
    /// per [`SAMPLE_INTERVAL`].
    pub fn tick(&mut self) {
        if !self.paused {
            self.take_sample();
        }
    }

    pub fn latest(&self) -> &Sample {
        self.history.back().expect("one sample is taken at start")
    }

    /// The services of the latest sample in table order.
    pub fn rows(&self) -> Vec<&ServiceSample> {
        let mut rows: Vec<_> = self.latest().services.iter().collect();
        match self.sort {
            SortBy::Name => rows.sort_by_key(|s| s.name),
            SortBy::Rate => rows.sort_by_key(|s| std::cmp::Reverse(s.rate)),
            SortBy::Latency => rows.sort_by(|a, b| b.p99.total_cmp(&a.p99)),
            SortBy::Health => {
                rows.sort_by(|a, b| b.health().cmp(&a.health()).then(a.name.cmp(b.name)))
            }
        }
        rows
    }

    fn move_selection(&mut self, down: bool) {
        let names: Vec<_> = self.rows().iter().map(|s| s.name).collect();
        let at = names.iter().position(|&n| n == self.selected).unwrap_or(0);
        let next = if down {
            (at + 1).min(names.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.selected = names[next];
    }

    /// Apply one event. `None` means the sampling interval passed.
    pub fn update(&mut self, event: Option<ImmediateEvent>) -> Flow {
        match event {
            None => self.tick(),
            Some(ImmediateEvent::Input(InteractionInput::Key { key, phase, .. }))
                if phase != KeyPhase::Release =>
            {
                match key {
                    KeySymbol::Character('q') | KeySymbol::Escape => return Flow::Quit,
                    KeySymbol::Down | KeySymbol::Character('j') => self.move_selection(true),
                    KeySymbol::Up | KeySymbol::Character('k') => self.move_selection(false),
                    KeySymbol::Character('s') => self.sort = self.sort.next(),
                    KeySymbol::Character(' ') => self.paused = !self.paused,
                    _ => {}
                }
            }
            _ => {}
        }
        Flow::Continue
    }

    // ─── Drawing ───────────────────────────────────────────────────────────

    /// Paint the whole screen.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let [header, resources, traffic, bottom, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        self.draw_header(frame, header);
        self.draw_resources(frame, resources);
        let [requests, network] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(traffic);
        self.draw_requests(frame, requests);
        self.draw_network(frame, network);
        let [table, chart] =
            Layout::horizontal([Constraint::Length(44), Constraint::Fill(1)]).areas(bottom);
        self.draw_table(frame, table);
        self.draw_latency(frame, chart);
        let hint = "↑↓ service  s sort  space pause  q quit";
        frame
            .buffer_mut()
            .set_string(help.x + 1, help.y, hint, CellStyle::new().fg(MUTED));
    }

    fn draw_header(&self, frame: &mut Frame<'_>, area: Rect) {
        let buffer = frame.buffer_mut();
        let x = buffer.set_string(
            area.x + 1,
            area.y,
            "Monitoring",
            CellStyle::new().fg(TITLE).bold(),
        );
        let failing = self
            .latest()
            .services
            .iter()
            .filter(|s| s.health() != Health::Healthy)
            .count();
        let (summary, color) = match failing {
            0 => ("all services healthy".to_owned(), GREEN),
            1 => ("1 service needs attention".to_owned(), AMBER),
            n => (format!("{n} services need attention"), AMBER),
        };
        let x = buffer.set_string(x + 2, area.y, &summary, CellStyle::new().fg(color));
        let state = if self.paused { "  [paused]" } else { "" };
        buffer.set_string(
            x,
            area.y,
            &format!("  sample {}{state}", self.tick),
            CellStyle::new().fg(MUTED),
        );
    }

    fn draw_resources(&self, frame: &mut Frame<'_>, area: Rect) {
        let block = panel("Resources");
        let inner = block.inner(area);
        frame.render_widget(&block, area);
        let latest = self.latest();
        let rows = Layout::vertical([Constraint::Length(1); 3]).split(inner);
        for (row, (label, value)) in rows.iter().zip([
            ("CPU", latest.cpu),
            ("Memory", latest.memory),
            ("Disk", latest.disk),
        ]) {
            frame.render_widget(&gauge(label, value), *row);
        }
    }

    fn draw_requests(&self, frame: &mut Frame<'_>, area: Rect) {
        let total: u64 = self.latest().services.iter().map(|s| s.rate).sum();
        let block = panel(&format!("Requests  {total}/s"));
        let inner = block.inner(area);
        frame.render_widget(&block, area);
        let values = self.series(inner.width, |s| s.services.iter().map(|s| s.rate).sum());
        frame.render_widget(&sparkline(values, inner.width, inner.height, BLUE), inner);
    }

    fn draw_network(&self, frame: &mut Frame<'_>, area: Rect) {
        let latest = self.latest();
        let block = panel(&format!(
            "Network  ↓{} ↑{} KB/s",
            latest.received, latest.sent
        ));
        let inner = block.inner(area);
        frame.render_widget(&block, area);
        // Two rows each would not fit in three; give "in" two and "out" one.
        let [down, up] = Layout::vertical([Constraint::Fill(2), Constraint::Fill(1)]).areas(inner);
        let received: fn(&Sample) -> u64 = |s| s.received;
        let sent: fn(&Sample) -> u64 = |s| s.sent;
        for (area, label, color, value) in
            [(down, "in ", GREEN, received), (up, "out", AMBER, sent)]
        {
            let x =
                frame
                    .buffer_mut()
                    .set_string(area.x, area.y, label, CellStyle::new().fg(color));
            let plot = Rect::new(x + 1, area.y, area.width.saturating_sub(4), area.height);
            let values = self.series(plot.width, value);
            frame.render_widget(&sparkline(values, plot.width, plot.height, color), plot);
        }
    }

    /// The newest `columns` values of one measurement, oldest first.
    fn series(&self, columns: u16, value: impl Fn(&Sample) -> u64) -> Vec<u64> {
        let skip = self.history.len().saturating_sub(usize::from(columns));
        self.history.iter().skip(skip).map(value).collect()
    }

    fn draw_table(&self, frame: &mut Frame<'_>, area: Rect) {
        let block = panel(&format!("Services  by {}", self.sort.label()));
        let inner = block.inner(area);
        frame.render_widget(&block, area);
        let buffer = frame.buffer_mut();
        let header = format!(
            "{:<10} {:>6} {:>7} {:>5}  {}",
            "SERVICE", "REQ/S", "P99 MS", "ERR/S", "STATUS"
        );
        buffer.set_string(inner.x, inner.y, &header, CellStyle::new().fg(MUTED).bold());
        for (index, service) in self.rows().into_iter().enumerate() {
            let y = inner.y + 1 + index as i32;
            if y >= inner.bottom() {
                break;
            }
            let line = format!(
                "{:<10} {:>6} {:>7.0} {:>5}  ",
                service.name, service.rate, service.p99, service.errors
            );
            let x = buffer.set_string(inner.x, y, &line, CellStyle::new());
            let (mark, color) = service.health().mark();
            buffer.set_string(x, y, mark, CellStyle::new().fg(color));
            if service.name == self.selected {
                buffer.set_style(
                    Rect::new(inner.x, y, inner.width, 1),
                    CellStyle::new().reversed(),
                );
            }
        }
    }

    fn draw_latency(&self, frame: &mut Frame<'_>, area: Rect) {
        let block = panel(&format!("Latency  {}", self.selected));
        let inner = block.inner(area);
        frame.render_widget(&block, area);
        if inner.empty() {
            return;
        }
        let window = 60usize;
        let skip = self.history.len().saturating_sub(window);
        let points = |pick: fn(&ServiceSample) -> f64| -> Vec<(f64, f64)> {
            self.history
                .iter()
                .skip(skip)
                .enumerate()
                .filter_map(|(x, sample)| {
                    let service = sample.services.iter().find(|s| s.name == self.selected)?;
                    Some((x as f64, pick(service)))
                })
                .collect()
        };
        let p99 = points(|s| s.p99);
        let top = p99.iter().map(|&(_, y)| y).fold(100.0f64, f64::max);
        let top = (top / 100.0).ceil() * 100.0;
        let x = ChartAxis::new(0.0, (window - 1) as f64)
            .with_ticks(["-60s", "-30s", "now"].map(RichText::plain))
            .with_alignment(ChartAlignment::Center)
            .with_style(text_style(MUTED));
        let y = ChartAxis::new(0.0, top)
            .with_ticks(
                ["0".to_owned(), format!("{}", top / 2.0), format!("{top}")].map(RichText::plain),
            )
            .with_alignment(ChartAlignment::End)
            .with_style(text_style(MUTED));
        let chart = ChartPresentation::new(inner.height, x, y)
            .with_dataset(
                ChartDataset::new(ChartDatasetKind::Line, points(|s| s.p50))
                    .with_name(RichText::plain("p50"))
                    .with_marker(MarkerMode::Braille)
                    .with_style(text_style(GREEN)),
            )
            .with_dataset(
                ChartDataset::new(ChartDatasetKind::Line, p99)
                    .with_name(RichText::plain("p99"))
                    .with_marker(MarkerMode::Braille)
                    .with_style(text_style(AMBER)),
            );
        frame.render_widget(&chart, inner);
    }
}

fn text_style(color: Color) -> TextStyle {
    TextStyle {
        foreground: Some(color),
        ..TextStyle::default()
    }
}

fn panel(title: &str) -> Block {
    Block::new()
        .border(BorderType::Rounded)
        .border_style(CellStyle::new().fg(BORDER))
        .title_text(title)
        .title_style(CellStyle::new().fg(TITLE))
        .padding(1, 0)
}

/// A one-row gauge that turns amber above 70% and red above 90%.
fn gauge(label: &str, value: u64) -> LineGauge {
    let color = match value {
        0..=70 => GREEN,
        71..=90 => AMBER,
        _ => RED,
    };
    LineGauge {
        position: value,
        total: 100,
        label: Some(RichText::plain(format!("{label:<7}{value:>3}% ")).into()),
        filled: LineGaugeSegment {
            symbol: '━',
            style: text_style(color),
            attributes: TextAttributeOverrides::default(),
        },
        unfilled: LineGaugeSegment {
            symbol: '─',
            style: text_style(BORDER),
            attributes: TextAttributeOverrides::default(),
        },
    }
}

fn sparkline(values: Vec<u64>, columns: u16, rows: u16, color: Color) -> Sparkline {
    let low = values.iter().copied().min().unwrap_or(0);
    let high = values.iter().copied().max().unwrap_or(0);
    // Start the scale a little below the lowest value so it keeps a bar.
    let margin = (high - low) / 8 + 1;
    let (low, high) = (to_i64(low.saturating_sub(margin)), to_i64(high));
    let samples = values
        .into_iter()
        .map(|value| SparklineSample {
            value: Some(to_i64(value)),
            style: text_style(color),
            ..SparklineSample::default()
        })
        .collect();
    Sparkline {
        samples,
        columns,
        rows: rows.max(1),
        // Scale to the window's own range so small changes stay visible.
        bounds: Some((low, high.max(low + 1))),
        ..Sparkline::default()
    }
}

fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// The event loop: draw, wait for input until the next sample is due, and
/// take a sample every [`SAMPLE_INTERVAL`].
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
pub fn run(terminal: &mut ImmediateTerminal, app: &mut App) -> Result<(), Error> {
    let mut next_sample = Instant::now() + SAMPLE_INTERVAL;
    loop {
        terminal.draw(|frame| app.draw(frame))?;
        let wait = next_sample.saturating_duration_since(Instant::now());
        if let Some(event) = terminal.next_event(wait)?
            && app.update(Some(event)) == Flow::Quit
        {
            return Ok(());
        }
        // Sample on time even while input keeps arriving.
        let now = Instant::now();
        if now >= next_sample {
            next_sample = now + SAMPLE_INTERVAL;
            app.update(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_simulation_is_deterministic() {
        assert_eq!(Simulated.sample(42), Simulated.sample(42));
        assert_ne!(Simulated.sample(42), Simulated.sample(43));
    }

    #[test]
    fn health_follows_errors_and_latency() {
        let service = |errors, p99| ServiceSample {
            name: "x",
            rate: 100,
            p50: 10.0,
            p99,
            errors,
        };
        assert_eq!(service(0, 100.0).health(), Health::Healthy);
        assert_eq!(service(2, 100.0).health(), Health::Degraded);
        assert_eq!(service(0, 500.0).health(), Health::Degraded);
        assert_eq!(service(9, 100.0).health(), Health::Failing);
    }
}
