//! An immediate-mode dashboard: the application owns the loop and redraws
//! the whole screen each frame with [`ImmediateTerminal::draw`]. It has a
//! tab bar, two gauges, a throughput sparkline, a selectable service list,
//! a latency chart, a process table drawn from a retained node and a page
//! of text, in the spirit of the classic immediate-mode terminal demos but
//! written from scratch.
//!
//! The same screen is also built with the retained API ([`retained_view`]
//! and [`RETAINED_CSS`]); `--retained` runs that version, and the
//! `immediate_mode` tests check that both draw identical frames for the
//! same state.
//!
//! Keys: Left and Right (or Tab) switch tabs, Up and Down move the service
//! selection, Space pauses the simulation, and `q` or Escape exits.
//! `--svg` prints the first frame as SVG. `--inline ROWS` draws in an inline
//! viewport of that many rows below the prompt. `--frames N` exits after N
//! animation frames and reports each one on standard error (the PTY check
//! uses it).

use std::time::{Duration, Instant};

use termite::immediate::{
    Block, BorderType, CellStyle, Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout,
    List, ListState, Paragraph, Tabs,
};
use termite::{
    AttributedRichText, AttributedTextSpan, Backend, ChartAlignment, ChartAxis, ChartDataset,
    ChartDatasetKind, ChartPresentation, Color, Error, InputModes, InteractionInput, KeyPhase,
    KeySymbol, LineGauge, LineGaugeSegment, MarkerMode, Node, Rect, RichText, Session,
    SessionOptions, Size, Sparkline, SparklineSample, Style, Table, TableColumn, TableOptions,
    TableRow, TextAttributeOverrides, TextSpan, TextStyle, Theme, Viewport, Widget,
};

const BORDER: Color = Color::Rgb(50, 71, 107);
const TITLE: Color = Color::Rgb(230, 238, 251);
const MUTED: Color = Color::Rgb(130, 152, 184);
const GREEN: Color = Color::Rgb(103, 232, 192);
const AMBER: Color = Color::Rgb(255, 201, 120);
const BLUE: Color = Color::Rgb(129, 184, 255);

pub const TAB_TITLES: [&str; 3] = ["Dashboard", "Processes", "About"];
pub const SERVICES: [&str; 6] = ["api", "search", "billing", "auth", "mailer", "storage"];
const HELP: &str = "←/→ tabs  ↑/↓ select  space pause  q quit";
const ABOUT: &str = "This screen is drawn in immediate mode: every frame the application \
splits the area with a Layout and renders widgets into the rectangles. Termite diffs the \
cells against the terminal and writes only what changed, so a redraw of the whole screen \
costs a few bytes when little moved.";

/// The theme both versions use: unstyled text keeps the terminal's colors.
pub const THEME: Theme = Theme {
    text: Style {
        foreground: Color::Default,
        background: Color::Default,
        bold: false,
    },
    button: Style {
        foreground: Color::Default,
        background: Color::Default,
        bold: false,
    },
    focused_button: Style {
        foreground: Color::Default,
        background: Color::Default,
        bold: true,
    },
    disabled_button: Style {
        foreground: Color::Default,
        background: Color::Default,
        bold: false,
    },
};

/// Everything the screen shows. The simulation is integer-only and
/// seeded by the tick, so a state always draws the same frame everywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoState {
    pub tab: usize,
    pub tick: u64,
    pub paused: bool,
    pub list: ListState,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            tab: 0,
            tick: 0,
            paused: false,
            list: ListState::default().with_selected(Some(0)),
        }
    }
}

/// A deterministic value in `0..range` for a sample index and a series.
fn noise(index: u64, series: u64, range: u64) -> u64 {
    let mut value = index
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(series.wrapping_mul(1_442_695_040_888_963_407));
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 29;
    value % range
}

/// A wave in `0..=100` that drifts with the tick.
fn wave(index: u64, series: u64) -> u64 {
    let phase = (index + series * 7) % 40;
    let triangle = if phase < 20 { phase } else { 40 - phase };
    (20 + triangle * 3 + noise(index, series, 12)).min(100)
}

impl DemoState {
    pub fn cpu(&self) -> u64 {
        wave(self.tick, 1)
    }

    pub fn memory(&self) -> u64 {
        35 + wave(self.tick / 3, 2) / 2
    }

    fn throughput(&self, samples: usize) -> Vec<SparklineSample> {
        (0..samples as u64)
            .map(|offset| {
                let index = self.tick + offset;
                SparklineSample::from(i64::try_from(wave(index, 3)).unwrap_or(0))
            })
            .collect()
    }

    fn latency(&self, series: u64) -> Vec<(f64, f64)> {
        (0..=40u64)
            .map(|x| (x as f64, wave(self.tick + x, series + 10) as f64 * 2.5))
            .collect()
    }

    /// Apply one key; returns false when the demo should exit.
    pub fn key(&mut self, key: &KeySymbol) -> bool {
        match key {
            KeySymbol::Character('q') | KeySymbol::Escape => return false,
            KeySymbol::Right | KeySymbol::Tab => self.tab = (self.tab + 1) % TAB_TITLES.len(),
            KeySymbol::Left => self.tab = (self.tab + TAB_TITLES.len() - 1) % TAB_TITLES.len(),
            KeySymbol::Down => self.list.select_next(SERVICES.len()),
            KeySymbol::Up => self.list.select_previous(SERVICES.len()),
            KeySymbol::Character(' ') => self.paused = !self.paused,
            _ => {}
        }
        true
    }

    pub fn advance(&mut self) {
        if !self.paused {
            self.tick += 1;
        }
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

pub fn tabs(state: &DemoState) -> Tabs {
    Tabs::new(TAB_TITLES)
        .select(Some(state.tab))
        .style(CellStyle::new().fg(MUTED))
        .highlight_style(CellStyle::new().fg(GREEN).bold())
}

pub fn gauge(label: &str, value: u64, color: Color) -> LineGauge {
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

pub fn sparkline(state: &DemoState, columns: u16) -> Sparkline {
    Sparkline {
        samples: state.throughput(usize::from(columns)),
        columns,
        rows: 3,
        bounds: Some((0, 100)),
        ..Sparkline::default()
    }
}

pub fn services(state: &DemoState) -> List {
    let items = SERVICES.iter().enumerate().map(|(index, name)| {
        let healthy = noise(state.tick / 8, index as u64 + 20, 10) > 1;
        let (mark, color) = if healthy {
            ("●", GREEN)
        } else {
            ("▲", AMBER)
        };
        AttributedRichText::new(vec![
            AttributedTextSpan::from(TextSpan::plain(format!("{mark} ")).styled(text_style(color))),
            TextSpan::plain(*name).into(),
        ])
    });
    List::new(items)
        .highlight_symbol("▶ ")
        .highlight_style(CellStyle::new().fg(TITLE).bold())
}

pub fn chart(state: &DemoState) -> ChartPresentation {
    let x = ChartAxis::new(0.0, 40.0)
        .with_ticks(["-40", "-20", "now"].map(RichText::plain))
        .with_alignment(ChartAlignment::Center)
        .with_style(text_style(MUTED));
    let y = ChartAxis::new(0.0, 250.0)
        .with_ticks(["0", "125", "250"].map(RichText::plain))
        .with_alignment(ChartAlignment::End)
        .with_style(text_style(MUTED));
    ChartPresentation::new(24, x, y)
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, state.latency(1))
                .with_name(RichText::plain("p50"))
                .with_marker(MarkerMode::Braille)
                .with_style(text_style(GREEN)),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, state.latency(2))
                .with_name(RichText::plain("p99"))
                .with_marker(MarkerMode::Braille)
                .with_style(text_style(BLUE)),
        )
}

pub fn process_table(state: &DemoState) -> Table {
    let columns = vec![
        TableColumn {
            key: 0,
            header: "PID".into(),
            width: 6,
            footer: None,
        },
        TableColumn {
            key: 1,
            header: "Service".into(),
            width: 10,
            footer: None,
        },
        TableColumn {
            key: 2,
            header: "CPU".into(),
            width: 6,
            footer: None,
        },
        TableColumn {
            key: 3,
            header: "Memory".into(),
            width: 8,
            footer: None,
        },
    ];
    let rows = SERVICES
        .iter()
        .enumerate()
        .map(|(index, name)| TableRow {
            key: index as u64,
            cells: [
                (0, format!("{}", 4100 + index * 37)),
                (1, (*name).to_string()),
                (
                    2,
                    format!("{:>3}%", noise(state.tick, index as u64 + 30, 90)),
                ),
                (
                    3,
                    format!(
                        "{:>4} MB",
                        64 + noise(state.tick / 4, index as u64 + 40, 900)
                    ),
                ),
            ]
            .into_iter()
            .collect(),
        })
        .collect();
    Table::new(
        columns,
        rows,
        TableOptions {
            height: 8,
            ..TableOptions::default()
        },
    )
    .with_cursor_visible(false)
}

/// The node key of the process table, shared by both versions.
pub const TABLE: u64 = 40;

/// Draw the whole screen for `state` into `frame`.
pub fn draw(frame: &mut Frame<'_>, state: &mut DemoState) {
    let [bar, body, help] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    frame.render_widget(tabs(state), bar);
    let hint = RichText::new(vec![TextSpan::plain(HELP).styled(text_style(MUTED))]);
    frame.render_widget(&hint, help);
    match state.tab {
        0 => draw_dashboard(frame, state, body),
        1 => {
            let block = panel("Processes");
            let inner = block.inner(body);
            frame.render_widget(&block, body);
            // A retained widget drawn into an immediate frame.
            frame.render_node(
                Node::widget(TABLE, Widget::table(process_table(state))),
                inner,
            );
        }
        _ => {
            let paragraph = Paragraph::plain(ABOUT).block(panel("About"));
            frame.render_widget(paragraph, body);
        }
    }
}

fn draw_dashboard(frame: &mut Frame<'_>, state: &mut DemoState, area: Rect) {
    let [resources, throughput, bottom] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Length(5),
        Constraint::Fill(1),
    ])
    .areas(area);

    let block = panel("Resources");
    let [cpu, memory] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)])
        .areas(block.inner(resources));
    frame.render_widget(&block, resources);
    frame.render_widget(&gauge("CPU", state.cpu(), GREEN), cpu);
    frame.render_widget(&gauge("Memory", state.memory(), BLUE), memory);

    let block = panel("Throughput");
    let inner = block.inner(throughput);
    frame.render_widget(&block, throughput);
    frame.render_widget(&sparkline(state, inner.width), inner);

    let [list_area, chart_area] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Fill(1)]).areas(bottom);
    let list = services(state).block(panel("Services"));
    frame.render_stateful_widget(&list, list_area, &mut state.list);
    let block = panel("Latency (ms)");
    let inner = block.inner(chart_area);
    frame.render_widget(&block, chart_area);
    frame.render_widget(&chart(state), inner);
}

/// The stylesheet of the retained version.
pub const RETAINED_CSS: &str = "
    .panel { border: round #32476b; border-title-color: #e6eefb; padding: 0 1; }
    .fill { height: 1fr; }
    #bar { height: 1; }
    #help { height: 1; color: #8298b8; }
    #body { height: 1fr; }
    #resources { height: 4; }
    #throughput { height: 5; }
    #bottom { height: 1fr; }
    #services { width: 35%; }
    #latency { width: 1fr; }
    .gauge { height: 1; }
";

fn panel_node(key: u64, id: &str, title: &str, children: Vec<Node>) -> Node {
    Node::column(key, children)
        .identified(id)
        .class("panel")
        .with_border_title(RichText::plain(title))
}

/// The first visible row of the service list, as `List` scrolls it.
fn list_offset(offset: usize, selected: Option<usize>, rows: usize) -> usize {
    match selected {
        Some(selected) if selected < offset => selected,
        Some(selected) if rows > 0 && selected >= offset + rows => selected + 1 - rows,
        _ => offset,
    }
}

/// The service list as one line of rich text per row: the selected row is
/// padded to the full width so its highlight covers the row.
fn service_lines(state: &DemoState, rows: u16, columns: u16) -> Node {
    let selected = state.list.selected();
    let offset = list_offset(state.list.offset(), selected, usize::from(rows));
    let mut spans = Vec::new();
    for (index, name) in SERVICES
        .iter()
        .enumerate()
        .skip(offset)
        .take(usize::from(rows))
    {
        let healthy = noise(state.tick / 8, index as u64 + 20, 10) > 1;
        let (mark, color) = if healthy {
            ("●", GREEN)
        } else {
            ("▲", AMBER)
        };
        let chosen = selected == Some(index);
        let style = |color: Option<Color>| {
            if chosen {
                TextStyle {
                    foreground: color.or(Some(TITLE)),
                    bold: Some(true),
                    ..TextStyle::default()
                }
            } else {
                TextStyle {
                    foreground: color,
                    ..TextStyle::default()
                }
            }
        };
        if !spans.is_empty() {
            spans.push(TextSpan::plain("\n"));
        }
        let prefix = if chosen { "▶ " } else { "  " };
        spans.push(TextSpan::plain(prefix).styled(style(None)));
        spans.push(TextSpan::plain(format!("{mark} ")).styled(style(Some(color))));
        spans.push(TextSpan::plain(*name).styled(style(None)));
        if chosen {
            let used = 4 + name.len();
            let padding = usize::from(columns).saturating_sub(used);
            spans.push(TextSpan::plain(" ".repeat(padding)).styled(style(None)));
        }
    }
    Node::rich_text(33, RichText::new(spans)).class("fill")
}

/// The same screen built as a retained node tree. `size` is the screen
/// size: the list needs its visible rows and columns to scroll and
/// highlight the way `List` does, and the sparkline its width.
pub fn retained_view(state: &DemoState, size: Size) -> Node {
    let mut tab_spans = Vec::new();
    for (index, title) in TAB_TITLES.iter().enumerate() {
        if index > 0 {
            tab_spans.push(TextSpan::plain("│").styled(text_style(MUTED)));
        }
        let style = if index == state.tab {
            TextStyle {
                foreground: Some(GREEN),
                bold: Some(true),
                ..TextStyle::default()
            }
        } else {
            text_style(MUTED)
        };
        tab_spans.push(TextSpan::plain(format!(" {title} ")).styled(style));
    }
    let body = match state.tab {
        0 => {
            // Bar, help, the two upper panels and the list's border.
            let rows = size.rows.saturating_sub(1 + 1 + 4 + 5 + 2);
            let list_columns = (size.columns * 35 / 100).saturating_sub(4);
            Node::column(
                10,
                vec![
                    panel_node(
                        20,
                        "resources",
                        "Resources",
                        vec![
                            Node::line_gauge(21, gauge("CPU", state.cpu(), GREEN)).class("gauge"),
                            Node::line_gauge(22, gauge("Memory", state.memory(), BLUE))
                                .class("gauge"),
                        ],
                    ),
                    panel_node(
                        23,
                        "throughput",
                        "Throughput",
                        vec![Node::sparkline(
                            24,
                            sparkline(state, size.columns.saturating_sub(4)),
                        )],
                    ),
                    Node::row(
                        30,
                        vec![
                            panel_node(
                                31,
                                "services",
                                "Services",
                                vec![service_lines(state, rows, list_columns)],
                            ),
                            panel_node(
                                32,
                                "latency",
                                "Latency (ms)",
                                vec![Node::chart_presentation(34, chart(state)).class("fill")],
                            ),
                        ],
                    )
                    .identified("bottom"),
                ],
            )
            .identified("body")
        }
        1 => panel_node(
            10,
            "body",
            "Processes",
            vec![Node::widget(TABLE, Widget::table(process_table(state))).class("fill")],
        ),
        _ => panel_node(
            10,
            "body",
            "About",
            vec![Node::rich_text(11, RichText::plain(ABOUT)).class("fill")],
        ),
    };
    Node::column(
        1,
        vec![
            Node::rich_text(2, RichText::new(tab_spans)).identified("bar"),
            body,
            Node::label(3, HELP).identified("help"),
        ],
    )
}

fn number_after(arguments: &[String], flag: &str) -> Option<u64> {
    let index = arguments.iter().position(|argument| argument == flag)?;
    arguments.get(index + 1)?.parse().ok()
}

fn run_retained(state: &mut DemoState) -> Result<(), Error> {
    let mut session = Session::live(THEME)?;
    session.set_stylesheet(RETAINED_CSS)?;
    loop {
        let size = session.draw()?.size();
        session.submit(retained_view(state, size))?;
        session.draw()?;
        if let Some(routed) = session.poll_interaction(Duration::from_millis(250))? {
            if let InteractionInput::Key {
                key,
                phase: KeyPhase::Press,
                ..
            } = &routed.input
                && !state.key(key)
            {
                break;
            }
        } else {
            state.advance();
        }
    }
    session.close()
}

fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut state = DemoState::default();
    if arguments.iter().any(|argument| argument == "--svg") {
        let mut terminal = ImmediateTerminal::headless(Size::new(80, 30), THEME)?;
        let frame = terminal.draw(|frame| draw(frame, &mut state))?;
        println!("{}", frame.snapshot_svg());
        return Ok(());
    }
    if arguments.iter().any(|argument| argument == "--retained") {
        return run_retained(&mut state);
    }
    let frames = number_after(&arguments, "--frames");
    let mut terminal = match number_after(&arguments, "--inline") {
        // An inline viewport below the shell prompt instead of the whole screen.
        Some(rows) => ImmediateTerminal::with_options(
            SessionOptions {
                backend: Backend::Crossterm,
                viewport: Viewport::Inline {
                    rows: u16::try_from(rows).unwrap_or(u16::MAX),
                },
                input: InputModes::default(),
                scrolling_regions: false,
                ..SessionOptions::default()
            },
            THEME,
        )?,
        None => ImmediateTerminal::live(THEME)?,
    };
    let mut next_tick = Instant::now() + Duration::from_millis(250);
    let result = (|| -> Result<(), Error> {
        loop {
            terminal.draw(|frame| draw(frame, &mut state))?;
            if frames.is_some() {
                eprintln!("frame {}", terminal.frame_count());
            }
            if frames.is_some_and(|limit| terminal.frame_count() > limit) {
                return Ok(());
            }
            let wait = next_tick.saturating_duration_since(Instant::now());
            match terminal.next_event(wait)? {
                Some(ImmediateEvent::Input(InteractionInput::Key {
                    key,
                    phase: KeyPhase::Press,
                    ..
                })) => {
                    if !state.key(&key) {
                        return Ok(());
                    }
                }
                Some(_) => {}
                None => {
                    state.advance();
                    next_tick = Instant::now() + Duration::from_millis(250);
                }
            }
        }
    })();
    terminal.close()?;
    result
}
