//! A btop-style system monitor that puts the chart features together: a
//! big-digit clock and headline numbers, an interactive CPU history with a
//! threshold line, a load average on a second Y axis and a crosshair with
//! zoom and pan, a live network chart that new samples are appended to, a
//! per-core heatmap over time, stacked memory bars, a latency histogram and
//! box plot, and a process table.
//!
//! Run with `cargo run -p termite-tui --example system_monitor`. The data
//! comes from a seeded simulation driven by the session clock, so the same
//! wall time always shows the same frame, natively and in WebAssembly.
//! Breakpoint classes collapse panels on narrow or short terminals.
//!
//! Keys: `?` toggles the help panel, `s` sorts processes by CPU or memory,
//! Space pauses, Tab focuses the CPU chart (arrows move its crosshair, `+`
//! and `-` zoom, `h` and `l` pan, `0` resets) and Escape or `q` exits.
//! `--svg` prints a frame at a fixed clock, `--no-color` paints the no-color
//! fallback, and `--ticks N` exits after N new seconds (the PTY check uses it).

use std::{collections::BTreeMap, time::Duration};
use termite::{
    BarChart, BarLayout, BarOrientation, BarSeries, BigText, BindingScope, Breakpoints,
    ChartAlignment, ChartAnnotation, ChartAxis, ChartAxisSide, ChartBox, ChartDataset,
    ChartDatasetKind, ChartInteraction, ChartLegend, ChartLegendLimit, ChartLegendPosition,
    ChartLineStyle, ChartLive, ChartPresentation, ChartTimeLabels, ClockFormat, Color, ColorPolicy,
    Error, Event, Heatmap, Histogram, HistogramBins, InputModes, KeyBinding, KeySymbol, MarkerMode,
    Modifiers, NoColorPreference, Node, Property, RichText, Session, Shortcut, Size, Table,
    TableColumn, TableOptions, TableRow, TextAlign, TextSpan, TextStyle, Theme, Update, WallTime,
    Widget,
};

pub(crate) const CSS: &str = "
    #sysmon { background: #0a1020; padding: 0 1; }
    #topbar { layout: horizontal; height: 1; background: #101b30; }
    #brand { width: 22; color: #67e8c0; bold: true; }
    #host { width: 1fr; color: #adc4e5; }
    #uptime { width: 20; color: #adc4e5; text-align: right; }
    #state { width: 12; color: #67e8c0; text-align: right; bold: true; }
    #headline { layout: horizontal; height: 6; margin-top: 1; }
    .metric { width: 1fr; }
    #time-metric { width: 34; }
    .caption { height: 1; color: #8298b8; }
    #clock { glyph-color: #e6eefb; }
    #cpu-big { glyph-color: #67e8c0; }
    #mem-big { glyph-color: #b7a4ff; }
    #net-big { glyph-color: #81b8ff; }
    #charts { layout: horizontal; height: 13; }
    #cpu { width: 2fr; }
    #net { width: 1fr; }
    #middle { layout: horizontal; height: 12; }
    #cores { width: 3fr; }
    #memory { width: 2fr; }
    #lower { layout: horizontal; height: 10; }
    #procs { width: 2fr; }
    #latency { width: 1fr; }
    #spread { width: 1fr; }
    #help { width: 1fr; color: #adc4e5; }
    #footer { height: 1; color: #8298b8; }
    .panel {
        border: round #32476b; border-title-color: #e6eefb; border-title-style: bold;
        padding: 0 1; color: #8298b8;
        chart-threshold-color: #ff6b6b; chart-annotation-color: #ffd166;
        chart-crosshair-color: #4a5f86; chart-tooltip-color: #e6eefb;
        bar-axis-color: #4a5f86; bar-label-color: #c3d2ea; bar-legend-color: #c3d2ea;
        heatmap-label-color: #c3d2ea; heatmap-legend-color: #c3d2ea;
    }
    .panel:focus-within { border: round #67e8c0; }
    .-medium #spread { display: none; }
    .-narrow #net { display: none; }
    .-narrow #host { display: none; }
    .-narrow #mem-metric { display: none; }
    .-narrow #net-metric { display: none; }
    .-narrow #middle { display: none; }
    .-narrow #latency { display: none; }
    .-narrow #spread { display: none; }
    .-short #middle { display: none; }
    .-tiny #middle { display: none; }
    .-tiny #headline { display: none; }
    .-tiny #charts { height: 12; }
";

const MUTED: Color = Color::Rgb(130, 152, 184);
const TEXT: Color = Color::Rgb(230, 238, 251);
const GREEN: Color = Color::Rgb(103, 232, 192);
const BLUE: Color = Color::Rgb(129, 184, 255);
const AMBER: Color = Color::Rgb(255, 201, 120);
const VIOLET: Color = Color::Rgb(183, 164, 255);
const RED: Color = Color::Rgb(255, 128, 140);
const SLATE: Color = Color::Rgb(74, 95, 134);

const QUIT: u64 = 1;
const HELP: u64 = 2;
const SORT: u64 = 3;
const PAUSE: u64 = 4;

const ROOT: u64 = 100;
pub(crate) const UPTIME: u64 = 104;
const STATE: u64 = 105;
pub(crate) const CLOCK: u64 = 110;
pub(crate) const CPU_BIG: u64 = 111;
const MEM_BIG: u64 = 112;
const NET_BIG: u64 = 113;
pub(crate) const CPU_CHART: u64 = 120;
pub(crate) const NET_CHART: u64 = 121;
const CORES_MAP: u64 = 130;
const MEMORY_BARS: u64 = 131;
const PROCESSES: u64 = 140;
const LATENCY: u64 = 141;
const SPREAD: u64 = 142;
const HELP_TEXT: u64 = 150;

/// Simulated CPU cores, one heatmap row each.
const CORES: usize = 8;
/// Seconds of CPU history in the interactive chart.
const HISTORY: i64 = 180;
/// Seconds shown by the live network chart.
const NET_WINDOW: i64 = 60;
/// Seconds (columns) in the per-core heatmap.
const HEAT_COLUMNS: i64 = 40;
/// Seconds of requests summarised by the latency panels.
const LATENCY_WINDOW: i64 = 30;
/// The slow panels rebuild every this many seconds, like btop's update interval.
const REFRESH: i64 = 2;
/// Simulation seed: a different seed gives a different, equally repeatable machine.
const SEED: u64 = 0x5eed_7e57_ab1e_0001;
/// The clock the `--svg` frame and the snapshot tests show: 2026-12-06 10:22:08 UTC.
pub(crate) const FIXED_CLOCK: i64 = 1_796_552_528;

// ─── Simulation ─────────────────────────────────────────────────────────────

/// A deterministic machine whose every reading is a pure function of the
/// seed and the second it is read at. It uses only `+ - * /` and integer
/// hashing, so every platform, WebAssembly included, computes the same bits.
#[derive(Debug, Clone, Copy)]
struct Machine {
    seed: u64,
}

/// SplitMix64's finaliser: a well-mixed 64-bit hash.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A triangle wave in [0, 1] with the given period in seconds.
fn triangle(t: i64, period: i64) -> f64 {
    let phase = t.rem_euclid(period) as f64 / period as f64;
    1.0 - (2.0 * phase - 1.0).abs()
}

impl Machine {
    /// A uniform value in [0, 1) for one second and channel.
    fn unit(self, t: i64, channel: u64) -> f64 {
        let hash = mix(self.seed ^ mix(t as u64 ^ channel.wrapping_mul(0xd6e8_feb8_6659_fd93)));
        (hash >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Smooth noise in [0, 1): random knots every `span` seconds, eased between.
    fn smooth(self, t: i64, span: i64, channel: u64) -> f64 {
        let knot = t.div_euclid(span);
        let f = t.rem_euclid(span) as f64 / span as f64;
        let ease = f * f * (3.0 - 2.0 * f);
        let (a, b) = (self.unit(knot, channel), self.unit(knot + 1, channel));
        a + (b - a) * ease
    }

    /// A build job every two minutes loads most cores for about 25 seconds.
    fn build(self, t: i64) -> f64 {
        let phase = t.rem_euclid(120);
        match phase {
            0..=4 => phase as f64 / 5.0,
            5..=24 => 1.0,
            25..=29 => (30 - phase) as f64 / 5.0,
            _ => 0.0,
        }
    }

    /// Busy percentage of one core.
    fn core(self, t: i64, core: usize) -> f64 {
        const BASE: [f64; CORES] = [24.0, 36.0, 17.0, 41.0, 11.0, 29.0, 14.0, 31.0];
        let channel = 10 + core as u64;
        let wave = 14.0 * triangle(t + core as i64 * 7, 23 + core as i64 * 4);
        let drift = 26.0 * self.smooth(t, 9, channel) - 9.0;
        let jitter = 7.0 * self.unit(t, channel + 100);
        let build = if core % 4 == 3 { 0.35 } else { 1.0 } * 64.0 * self.build(t + core as i64);
        (BASE[core] + wave + drift + jitter + build).clamp(0.5, 99.5)
    }

    fn cpu(self, t: i64) -> f64 {
        (0..CORES).map(|core| self.core(t, core)).sum::<f64>() / CORES as f64
    }

    /// Received and sent MB/s and thousands of packets per second.
    fn network(self, t: i64) -> (f64, f64, f64) {
        let surge = if t.rem_euclid(97) < 14 { 48.0 } else { 0.0 };
        let rx = 22.0 + 30.0 * self.smooth(t, 6, 40) + 9.0 * self.unit(t, 41) + surge;
        let tx = 6.0 + 14.0 * self.smooth(t, 11, 42) + 4.0 * self.unit(t, 43) + surge * 0.3;
        let packets = (rx + tx) * 0.62 + 6.0 * self.unit(t, 44);
        (rx, tx, packets)
    }

    /// GiB of RAM in use and in the page cache, and GiB of swap in use.
    fn memory(self, t: i64) -> (f64, f64, f64) {
        let used = 13.5 + 3.0 * self.smooth(t, 30, 50) + 4.5 * self.build(t);
        let cache = 7.0 + 2.5 * self.smooth(t, 45, 51);
        let swap = 0.6 + 1.1 * self.smooth(t, 60, 52);
        (used, cache, swap)
    }

    /// Request latencies in milliseconds for one endpoint during one second.
    fn latencies(self, t: i64, endpoint: usize) -> impl Iterator<Item = f64> {
        const BASE: [f64; 4] = [18.0, 9.0, 3.0, 34.0];
        let busy = 1.0 + 0.6 * self.build(t);
        (0..6u64).map(move |request| {
            let channel = 60 + endpoint as u64 * 8 + request;
            let spread = self.unit(t, channel) + self.unit(t, channel + 400);
            let tail = self.unit(t, channel + 800);
            let tail = tail * tail * tail * tail * 70.0;
            BASE[endpoint] * busy * (0.45 + 0.55 * spread) + tail
        })
    }

    /// One process's CPU percentage.
    fn process_cpu(self, t: i64, process: &Process) -> f64 {
        let channel = 200 + process.pid;
        let busy = process.cpu * (0.4 + 1.2 * self.smooth(t, 5, channel));
        let build = if process.builds {
            340.0 * self.build(t)
        } else {
            0.0
        };
        busy + build
    }
}

#[derive(Debug, Clone, Copy)]
struct Process {
    pid: u64,
    user: &'static str,
    command: &'static str,
    /// Typical CPU percentage and resident memory in GiB.
    cpu: f64,
    memory: f64,
    /// Takes part in the periodic build.
    builds: bool,
}

const PROCESSES_LIST: [Process; 10] = [
    Process {
        pid: 48211,
        user: "dev",
        command: "rustc --crate-name termite",
        cpu: 4.0,
        memory: 1.9,
        builds: true,
    },
    Process {
        pid: 1187,
        user: "postgres",
        command: "postgres: checkpointer",
        cpu: 6.5,
        memory: 2.4,
        builds: false,
    },
    Process {
        pid: 3302,
        user: "dev",
        command: "rust-analyzer",
        cpu: 9.0,
        memory: 3.1,
        builds: false,
    },
    Process {
        pid: 912,
        user: "www",
        command: "nginx: worker process",
        cpu: 5.5,
        memory: 0.2,
        builds: false,
    },
    Process {
        pid: 2210,
        user: "dev",
        command: "node vite --port 5173",
        cpu: 7.0,
        memory: 0.8,
        builds: false,
    },
    Process {
        pid: 1544,
        user: "redis",
        command: "redis-server *:6379",
        cpu: 3.0,
        memory: 0.6,
        builds: false,
    },
    Process {
        pid: 5120,
        user: "dev",
        command: "python3 train.py --epochs 40",
        cpu: 21.0,
        memory: 4.4,
        builds: false,
    },
    Process {
        pid: 48230,
        user: "dev",
        command: "cargo build --workspace",
        cpu: 1.5,
        memory: 0.3,
        builds: true,
    },
    Process {
        pid: 701,
        user: "root",
        command: "sshd: dev@pts/0",
        cpu: 0.6,
        memory: 0.1,
        builds: false,
    },
    Process {
        pid: 88,
        user: "root",
        command: "kworker/u16:2-events",
        cpu: 1.2,
        memory: 0.0,
        builds: false,
    },
];

// ─── View ───────────────────────────────────────────────────────────────────

fn style(color: Color) -> TextStyle {
    TextStyle {
        foreground: Some(color),
        ..TextStyle::default()
    }
}

fn markup(key: u64, source: &str) -> Node {
    Node::rich_text(
        key,
        RichText::from_markup(source).expect("valid system monitor markup"),
    )
}

fn panel(node: Node, id: &str, title: &str) -> Node {
    node.identified(id)
        .class("panel")
        .with_border_title(RichText::plain(title))
}

fn legend(position: ChartLegendPosition) -> ChartLegend {
    ChartLegend::new(position)
        .with_width(ChartLegendLimit::Uncapped)
        .with_height(ChartLegendLimit::Uncapped)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Cpu,
    Memory,
}

/// What the monitor shows; the session holds everything else.
pub(crate) struct App {
    machine: Machine,
    /// The newest simulated second, in Unix seconds.
    now: i64,
    /// The first second the monitor ran, for the uptime readout.
    started: i64,
    offset: i32,
    paused: bool,
    help: bool,
    sort: Sort,
}

impl App {
    /// A monitor whose newest sample is the session's current wall time.
    pub(crate) fn new(session: &Session) -> Result<Self, Error> {
        let wall = session.wall_time()?;
        Ok(Self {
            machine: Machine { seed: SEED },
            now: wall.unix_seconds(),
            started: wall.unix_seconds(),
            offset: wall.offset_seconds(),
            paused: false,
            help: false,
            sort: Sort::Cpu,
        })
    }

    /// Install the stylesheet, breakpoints, key bindings and the first frame.
    pub(crate) fn mount(&self, session: &mut Session) -> Result<(), Error> {
        session.set_stylesheet(CSS)?;
        session.set_breakpoints(
            Breakpoints::default()
                .with_horizontal([(0, "-narrow"), (90, "-medium"), (120, "-wide")])
                .with_vertical([(0, "-tiny"), (32, "-short"), (44, "-tall")]),
        )?;
        session.submit(self.view())?;
        for (key, action, label) in [
            (KeySymbol::Escape, QUIT, "Exit"),
            (KeySymbol::Character('q'), QUIT, "Exit"),
            (KeySymbol::Character('?'), HELP, "Help"),
            (KeySymbol::Character('s'), SORT, "Sort processes"),
            (KeySymbol::Character(' '), PAUSE, "Pause"),
        ] {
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
            )?;
        }
        session.focus(CPU_CHART)
    }

    /// Apply a key action. Returns `true` when the app should exit.
    pub(crate) fn act(&mut self, session: &mut Session, action: u64) -> Result<bool, Error> {
        match action {
            QUIT => return Ok(true),
            HELP => self.help = !self.help,
            SORT => {
                self.sort = match self.sort {
                    Sort::Cpu => Sort::Memory,
                    Sort::Memory => Sort::Cpu,
                };
            }
            PAUSE => {
                self.paused = !self.paused;
                if !self.paused {
                    // Catch up with the clock in one rebuild.
                    self.now = self.now.max(session.wall_time()?.unix_seconds());
                }
            }
            _ => return Ok(false),
        }
        session.submit(self.view())?;
        Ok(false)
    }

    /// Follow the session clock. Each new second appends one point per
    /// network series and updates the big digits and the uptime in place;
    /// every [`REFRESH`] seconds the slow panels are rebuilt from the same
    /// simulation, which also reseeds the live chart's window. Returns
    /// whether anything changed.
    pub(crate) fn tick(&mut self, session: &mut Session) -> Result<bool, Error> {
        if self.paused {
            return Ok(false);
        }
        let target = session.wall_time()?.unix_seconds();
        if target <= self.now {
            return Ok(false);
        }
        let refresh = target.div_euclid(REFRESH) != self.now.div_euclid(REFRESH)
            || target - self.now > NET_WINDOW;
        if refresh {
            self.now = target;
            session.submit(self.view())?;
            return Ok(true);
        }
        for second in self.now + 1..=target {
            let (rx, tx, packets) = self.machine.network(second);
            let x = self.net_x(second);
            session.append_chart_points(NET_CHART, "rx", &[(x, rx)])?;
            session.append_chart_points(NET_CHART, "tx", &[(x, tx)])?;
            session.append_chart_points(NET_CHART, "pkts", &[(x, packets)])?;
        }
        self.now = target;
        session.set_big_text(CLOCK, self.clock())?;
        session.set_big_text(CPU_BIG, self.cpu_headline())?;
        session.set_big_text(MEM_BIG, self.memory_headline())?;
        session.set_big_text(NET_BIG, self.network_headline())?;
        session.update(&[Update {
            key: UPTIME,
            property: Property::Text(self.uptime()),
        }])?;
        Ok(true)
    }

    fn wall(&self) -> WallTime {
        WallTime::new(self.now, self.offset).unwrap_or(WallTime::EPOCH)
    }

    fn clock(&self) -> String {
        ClockFormat::parse("%H:%M:%S")
            .expect("valid clock format")
            .format(&self.wall())
    }

    fn cpu_headline(&self) -> String {
        format!("{:.0}%", self.machine.cpu(self.now))
    }

    fn memory_headline(&self) -> String {
        format!("{:.0}%", self.machine.memory(self.now).0 / 32.0 * 100.0)
    }

    fn network_headline(&self) -> String {
        format!("{:.0}", self.machine.network(self.now).0)
    }

    fn uptime(&self) -> String {
        // The simulated host booted three days before the monitor started.
        let up = (self.now - self.started).max(0) + 3 * 86_400 + 4 * 3600 + 12 * 60;
        format!(
            "up {}d {:02}:{:02}:{:02}",
            up / 86_400,
            up / 3600 % 24,
            up / 60 % 60,
            up % 60
        )
    }

    /// Network chart X values: seconds since the monitor started.
    fn net_x(&self, second: i64) -> f64 {
        (second - self.started) as f64
    }

    pub(crate) fn view(&self) -> Node {
        let topbar = Node::row(
            101,
            vec![
                markup(102, "[fg=#67e8c0]◆[/] [bold]termite sysmon[/]").identified("brand"),
                Node::label(103, "devbox-01 · 8 cores · 32 GiB · simulated").identified("host"),
                Node::label(UPTIME, self.uptime()).identified("uptime"),
                Node::label(
                    STATE,
                    if self.paused {
                        "❚❚ PAUSED"
                    } else {
                        "● LIVE"
                    },
                )
                .identified("state"),
            ],
        )
        .identified("topbar");
        let lower = if self.help {
            Node::row(108, vec![self.help_panel()]).identified("lower")
        } else {
            Node::row(108, vec![self.processes(), self.latency(), self.spread()])
                .identified("lower")
        };
        Node::column(
            ROOT,
            vec![
                topbar,
                self.headline(),
                Node::row(106, vec![self.cpu_chart(), self.net_chart()]).identified("charts"),
                Node::row(107, vec![self.cores(), self.memory()]).identified("middle"),
                lower,
                Node::label(
                    109,
                    "Tab chart · ←→ cursor · +/- zoom · h/l pan · 0 reset · s sort · Space pause · ? help · q quit",
                )
                .identified("footer"),
            ],
        )
        .identified("sysmon")
    }

    fn headline(&self) -> Node {
        let metric = |key: u64, id: &str, caption: &str, big: Node| {
            Node::column(
                key,
                vec![Node::label(key + 1, caption).class("caption"), big],
            )
            .identified(id)
            .class("metric")
        };
        Node::row(
            160,
            vec![
                metric(
                    161,
                    "time-metric",
                    "LOCAL TIME",
                    Node::big_text(CLOCK, BigText::new(self.clock())).identified("clock"),
                ),
                metric(
                    163,
                    "cpu-metric",
                    "CPU",
                    Node::big_text(
                        CPU_BIG,
                        BigText::new(self.cpu_headline()).with_align(TextAlign::End),
                    )
                    .identified("cpu-big"),
                ),
                metric(
                    165,
                    "mem-metric",
                    "MEMORY IN USE",
                    Node::big_text(
                        MEM_BIG,
                        BigText::new(self.memory_headline()).with_align(TextAlign::End),
                    )
                    .identified("mem-big"),
                ),
                metric(
                    167,
                    "net-metric",
                    "NETWORK RX MB/S",
                    Node::big_text(
                        NET_BIG,
                        BigText::new(self.network_headline()).with_align(TextAlign::End),
                    )
                    .identified("net-big"),
                ),
            ],
        )
        .identified("headline")
    }

    /// CPU over the last three minutes with a 90% alert line and the load
    /// average on the right axis. The chart is interactive, so it is rebuilt
    /// rather than appended to; keyed resubmission keeps the user's zoom and
    /// cursor. X is seconds before now.
    fn cpu_chart(&self) -> Node {
        let first = self.now - HISTORY;
        // The one-minute load average: a 60-second running mean of busy cores.
        let busy: Vec<f64> = (first - 59..=self.now)
            .map(|t| self.machine.cpu(t) * CORES as f64 / 100.0)
            .collect();
        let mut window: f64 = busy[..59].iter().sum();
        let mut cpu = Vec::with_capacity(HISTORY as usize + 1);
        let mut load = Vec::with_capacity(HISTORY as usize + 1);
        for (index, t) in (first..=self.now).enumerate() {
            window += busy[index + 59];
            let x = (t - self.now) as f64;
            cpu.push((x, (self.machine.cpu(t) * 10.0).round() / 10.0));
            load.push((x, (window / 60.0 * 100.0).round() / 100.0));
            window -= busy[index];
        }
        let chart = ChartPresentation::new(
            11,
            ChartAxis::new(-HISTORY as f64, 0.0)
                .with_ticks(["-3m", "-2m", "-1m", "now"].map(RichText::plain))
                .with_alignment(ChartAlignment::Center)
                .with_style(style(MUTED)),
            ChartAxis::new(0.0, 100.0)
                .with_ticks(["0%", "50%", "100%"].map(RichText::plain))
                .with_alignment(ChartAlignment::End)
                .with_style(style(MUTED)),
        )
        .with_y2(
            ChartAxis::new(0.0, CORES as f64)
                .with_ticks(["0", "4", "8"].map(RichText::plain))
                .with_style(style(MUTED)),
        )
        .with_legend(legend(ChartLegendPosition::TopLeft))
        .with_annotation(
            ChartAnnotation::horizontal_line(90.0)
                .with_label(RichText::plain("alert 90%"))
                .with_line(ChartLineStyle::Dashed),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Area, cpu)
                .with_name(RichText::plain("cpu %"))
                .with_marker(MarkerMode::Braille)
                .with_style(style(GREEN)),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, load)
                .with_name(RichText::plain("load"))
                .with_marker(MarkerMode::Braille)
                .with_style(style(AMBER))
                .with_axis(ChartAxisSide::Right),
        );
        panel(
            Node::interactive_chart(CPU_CHART, chart, ChartInteraction::default()),
            "cpu",
            " CPU · last 3 min · load avg (R) ",
        )
    }

    /// Network throughput as a live chart: between rebuilds each second's
    /// sample is appended and the X axis follows the newest point.
    fn net_chart(&self) -> Node {
        let window = (self.now - NET_WINDOW - 1..=self.now).map(|t| (t, self.machine.network(t)));
        let (mut rx, mut tx, mut packets) = (Vec::new(), Vec::new(), Vec::new());
        for (t, (r, s, p)) in window {
            let x = self.net_x(t);
            rx.push((x, r));
            tx.push((x, s));
            packets.push((x, p));
        }
        let chart = ChartPresentation::new(
            11,
            ChartAxis::new(0.0, NET_WINDOW as f64)
                .with_alignment(ChartAlignment::Center)
                .with_style(style(MUTED)),
            ChartAxis::new(0.0, 125.0)
                .with_ticks(["0", "60", "125"].map(RichText::plain))
                .with_alignment(ChartAlignment::End)
                .with_style(style(MUTED)),
        )
        .with_y2(
            ChartAxis::new(0.0, 100.0)
                .with_ticks(["0", "50k", "100k"].map(RichText::plain))
                .with_style(style(MUTED)),
        )
        .with_live(
            ChartLive::default()
                .with_capacity(4 * NET_WINDOW as usize)
                .with_window(NET_WINDOW as f64)
                .following()
                .with_time_labels(ChartTimeLabels::Elapsed, 3),
        )
        .with_legend(legend(ChartLegendPosition::TopLeft))
        .with_annotation(
            ChartAnnotation::horizontal_line(100.0)
                .with_label(RichText::plain("link 100 MB/s"))
                .with_line(ChartLineStyle::Dotted),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Area, rx)
                .with_name(RichText::plain("rx"))
                .with_marker(MarkerMode::Braille)
                .with_style(style(BLUE)),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, tx)
                .with_name(RichText::plain("tx"))
                .with_marker(MarkerMode::Braille)
                .with_style(style(VIOLET)),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Scatter, packets)
                .with_name(RichText::plain("pkts"))
                .with_marker(MarkerMode::Custom('·'))
                .with_style(style(SLATE))
                .with_axis(ChartAxisSide::Right),
        );
        panel(
            Node::chart_presentation(NET_CHART, chart),
            "net",
            " Network MB/s · pkts/s (R) ",
        )
    }

    /// Busy percentage per core and second, newest on the right.
    fn cores(&self) -> Node {
        let first = self.now - HEAT_COLUMNS + 1;
        let values: Vec<Vec<Option<f64>>> = (0..CORES)
            .map(|core| {
                (first..=self.now)
                    .map(|t| Some(self.machine.core(t, core).round()))
                    .collect()
            })
            .collect();
        let labels = (0..HEAT_COLUMNS).map(|column| match HEAT_COLUMNS - 1 - column {
            0 => "now".to_owned(),
            ago if ago % 10 == 0 => format!("-{ago}s"),
            _ => String::new(),
        });
        let heatmap = Heatmap::new(values)
            .with_row_labels((0..CORES).map(|core| format!("c{core}")))
            .with_column_labels(labels)
            .with_range(0.0, 100.0);
        panel(
            Node::heatmap(CORES_MAP, heatmap),
            "cores",
            " Per-core load % ",
        )
    }

    /// RAM and swap as stacked bars of used, cached and free GiB.
    fn memory(&self) -> Node {
        let (used, cache, swap) = self.machine.memory(self.now);
        let chart = BarChart::new(10)
            .with_categories([format!("RAM {used:.1}/32G"), format!("swap {swap:.1}/8G")])
            .with_series(
                BarSeries::new([used, swap])
                    .with_name("used")
                    .with_style(style(VIOLET)),
            )
            .with_series(
                BarSeries::new([cache, 0.0])
                    .with_name("cache")
                    .with_style(style(BLUE)),
            )
            .with_series(
                BarSeries::new([32.0 - used - cache, 8.0 - swap])
                    .with_name("free")
                    .with_style(style(SLATE)),
            )
            .with_layout(BarLayout::Percent)
            .with_orientation(BarOrientation::Horizontal)
            .with_bar_width(2)
            .with_bar_gap(1);
        panel(Node::bar_chart(MEMORY_BARS, chart), "memory", " Memory ")
    }

    fn request_latencies(&self, endpoint: usize) -> Vec<f64> {
        (self.now - LATENCY_WINDOW + 1..=self.now)
            .flat_map(|t| self.machine.latencies(t, endpoint))
            .collect()
    }

    /// Every request of the last 30 seconds, binned by latency.
    fn latency(&self) -> Node {
        let samples: Vec<f64> = (0..4)
            .flat_map(|endpoint| self.request_latencies(endpoint))
            .collect();
        let histogram = Histogram::new(8, samples)
            .with_bins(HistogramBins::Width(10.0))
            .with_range(0.0, 100.0)
            .with_bar_width(2)
            .with_gap(0)
            .with_name("requests")
            .with_style(style(AMBER));
        panel(
            Node::histogram(LATENCY, histogram),
            "latency",
            " Latency ms ",
        )
    }

    /// Latency spread per endpoint as Tukey box plots.
    fn spread(&self) -> Node {
        let chart = ChartPresentation::new(
            8,
            ChartAxis::new(-0.5, 3.5),
            ChartAxis::new(0.0, 120.0)
                .with_ticks(["0", "60", "120"].map(RichText::plain))
                .with_alignment(ChartAlignment::End),
        )
        .without_legend()
        .with_dataset(
            ChartDataset::box_plot(["api", "db", "kv", "auth"].iter().enumerate().map(
                |(endpoint, label)| {
                    ChartBox::from_samples(endpoint as f64, self.request_latencies(endpoint))
                        .with_label(*label)
                },
            ))
            .with_style(style(GREEN)),
        );
        panel(
            Node::chart_presentation(SPREAD, chart),
            "spread",
            " Per endpoint ",
        )
    }

    fn processes(&self) -> Node {
        let headers = [
            ("PID", 7),
            ("USER", 9),
            ("CPU%", 6),
            ("MEM", 6),
            ("COMMAND", 30),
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
        let mut processes: Vec<(&Process, f64)> = PROCESSES_LIST
            .iter()
            .map(|process| (process, self.machine.process_cpu(self.now, process)))
            .collect();
        match self.sort {
            Sort::Cpu => processes.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.pid.cmp(&b.0.pid))),
            Sort::Memory => processes.sort_by(|a, b| {
                b.0.memory
                    .total_cmp(&a.0.memory)
                    .then(a.0.pid.cmp(&b.0.pid))
            }),
        }
        let mut styled = BTreeMap::new();
        let rows = processes
            .iter()
            .map(|(process, cpu)| {
                let key = process.pid;
                let level = if *cpu >= 80.0 {
                    RED
                } else if *cpu >= 20.0 {
                    AMBER
                } else {
                    GREEN
                };
                let cpu_text = format!("{cpu:>5.1}");
                styled.insert(
                    (key, 2),
                    vec![TextSpan::plain(cpu_text.clone()).styled(style(level))],
                );
                styled.insert(
                    (key, 4),
                    vec![TextSpan::plain(process.command).styled(style(TEXT))],
                );
                TableRow {
                    key,
                    cells: BTreeMap::from([
                        (0, process.pid.to_string()),
                        (1, process.user.into()),
                        (2, cpu_text),
                        (3, format!("{:>4.1}G", process.memory)),
                        (4, process.command.into()),
                    ]),
                }
            })
            .collect();
        let table = Table::new(
            columns,
            rows,
            TableOptions {
                height: 8,
                ..TableOptions::default()
            },
        )
        .with_styled_cells(styled)
        .with_cursor_visible(false);
        let title = match self.sort {
            Sort::Cpu => " Processes · by CPU (s) ",
            Sort::Memory => " Processes · by memory (s) ",
        };
        panel(
            Node::widget(PROCESSES, Widget::table(table)),
            "procs",
            title,
        )
    }

    fn help_panel(&self) -> Node {
        panel(
            markup(
                HELP_TEXT,
                "[fg=#ffc978]Tab[/]        focus the CPU chart        [fg=#ffc978]s[/]      sort processes by CPU or memory\n\
                 [fg=#ffc978]← →[/]        move the crosshair         [fg=#ffc978]Space[/]  pause and resume sampling\n\
                 [fg=#ffc978]↑ ↓[/]        switch cpu / load          [fg=#ffc978]?[/]      close this help\n\
                 [fg=#ffc978]+ - wheel[/]  zoom in and out            [fg=#ffc978]q Esc[/]  quit\n\
                 [fg=#ffc978]h l drag[/]   pan the zoomed window\n\
                 [fg=#ffc978]0 Home[/]     reset the view             The data is simulated from a fixed seed.",
            ),
            "help",
            " Keys ",
        )
    }
}

fn number_after(arguments: &[String], flag: &str) -> Option<u64> {
    arguments
        .iter()
        .position(|argument| argument == flag)
        .and_then(|index| arguments.get(index + 1))
        .and_then(|value| value.parse().ok())
}

fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().collect();
    let svg = arguments.iter().any(|argument| argument == "--svg");
    let no_color = arguments.iter().any(|argument| argument == "--no-color");
    let ticks = number_after(&arguments, "--ticks");
    let mut session = if svg {
        let mut session =
            Session::headless_with_input(Size::new(120, 44), Theme::default(), InputModes::ALL)?;
        session.set_wall_time(WallTime::new(FIXED_CLOCK, 0).expect("valid wall time"))?;
        session
    } else {
        Session::live_with_input(
            Theme::default(),
            InputModes {
                mouse: true,
                ..InputModes::default()
            },
        )?
    };
    if no_color {
        session.set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))?;
    }
    let mut app = App::new(&session)?;
    app.mount(&mut session)?;
    if svg {
        // One appended second, then the crosshair on the newest samples.
        session.advance_clock(Duration::from_secs(1))?;
        app.tick(&mut session)?;
        for _ in 0..12 {
            session.inject_interaction(termite::InteractionInput::Key {
                key: KeySymbol::Left,
                phase: termite::KeyPhase::Press,
                modifiers: Modifiers::default(),
            })?;
            session.poll_interaction(Duration::ZERO)?;
        }
        println!("{}", session.draw()?.snapshot_svg());
        return session.close();
    }
    let mut seen = 0;
    loop {
        session.draw()?;
        if let Some(Event::Quit | Event::Action(QUIT)) = match session
            .poll_interaction(Duration::from_millis(100))?
            .map(|event| event.outcome)
        {
            Some(Event::Action(action)) if action != QUIT => {
                app.act(&mut session, action)?;
                None
            }
            outcome => outcome,
        } {
            break;
        }
        if app.tick(&mut session)? {
            seen += 1;
            if ticks.is_some() {
                eprintln!("tick {seen}");
            }
        }
        if ticks.is_some_and(|count| seen >= count) {
            break;
        }
    }
    session.close()
}

#[cfg(test)]
mod tests {
    use super::*;
    use termite::{assert_snapshot, testing::Pilot};

    fn pilot(columns: u16, rows: u16) -> Result<(Pilot, App), Error> {
        let mut pilot = Pilot::new(columns, rows)?;
        pilot.set_wall_time(WallTime::new(FIXED_CLOCK, 0).expect("valid wall time"))?;
        let app = App::new(&pilot)?;
        app.mount(&mut pilot)?;
        Ok((pilot, app))
    }

    #[test]
    fn readings_are_a_pure_function_of_the_clock() {
        let machine = Machine { seed: SEED };
        let other = Machine { seed: SEED };
        for t in [FIXED_CLOCK - 500, FIXED_CLOCK, FIXED_CLOCK + 77] {
            assert_eq!(machine.cpu(t).to_bits(), other.cpu(t).to_bits());
            let (rx, tx, packets) = machine.network(t);
            assert!(rx > 0.0 && tx > 0.0 && packets > 0.0);
            for core in 0..CORES {
                assert!((0.5..=99.5).contains(&machine.core(t, core)));
            }
        }
        // The periodic build crosses the 90% alert line.
        let peak = (0..120)
            .map(|t| machine.cpu(FIXED_CLOCK + t))
            .fold(0.0, f64::max);
        assert!(peak > 90.0, "{peak}");
    }

    #[test]
    fn wide_monitor_at_a_fixed_clock() -> Result<(), Error> {
        let (mut pilot, _) = pilot(120, 44)?;
        assert_eq!(pilot.breakpoint_classes()?, ["-wide", "-tall"]);
        assert_snapshot!(pilot, "system_monitor_wide");
        Ok(())
    }

    #[test]
    fn narrow_terminals_collapse_panels() -> Result<(), Error> {
        let (mut pilot, _) = pilot(72, 32)?;
        assert_eq!(pilot.breakpoint_classes()?, ["-narrow", "-short"]);
        let frame = pilot.frame()?;
        let shown = |key| frame.geometry().iter().any(|entry| entry.key == key);
        assert!(shown(CPU_CHART) && shown(PROCESSES) && shown(CLOCK));
        assert!(!shown(NET_CHART) && !shown(CORES_MAP) && !shown(LATENCY));
        assert_snapshot!(pilot, "system_monitor_narrow");
        Ok(())
    }

    #[test]
    fn each_second_appends_and_every_other_second_rebuilds() -> Result<(), Error> {
        let (mut pilot, mut app) = pilot(120, 44)?;
        // The count and the newest X of the live chart's first series.
        let points = |pilot: &Pilot| {
            pilot.chart_presentation(NET_CHART).map(|chart| {
                let points = &chart.datasets[0].points;
                (points.len(), points.last().map(|point| point.0))
            })
        };
        let before = points(&pilot);
        assert_eq!(before, Some((62, Some(0.0))));
        // FIXED_CLOCK is even, so the next second stays inside the refresh
        // interval: one point is appended and the oldest leaves the window.
        pilot.advance(Duration::from_secs(1))?;
        assert!(app.tick(&mut pilot)?);
        assert_eq!(points(&pilot), Some((62, Some(1.0))));
        assert_eq!(
            pilot.big_text(CLOCK).map(|text| text.text.clone()),
            Some("10:22:09".to_owned())
        );
        // No new second, no change.
        assert!(!app.tick(&mut pilot)?);
        // The next second rebuilds the scene from the simulation; the live
        // window it seeds matches the appended one.
        pilot.advance(Duration::from_secs(1))?;
        assert!(app.tick(&mut pilot)?);
        assert_eq!(points(&pilot), Some((62, Some(2.0))));
        Ok(())
    }

    #[test]
    fn keys_toggle_help_sort_and_pause() -> Result<(), Error> {
        let (mut pilot, mut app) = pilot(120, 44)?;
        for (key, action) in [('?', HELP), ('s', SORT), (' ', PAUSE)] {
            let routed = pilot.press(KeySymbol::Character(key))?;
            assert_eq!(
                routed.map(|routed| routed.outcome),
                Some(Event::Action(action))
            );
            assert!(!app.act(&mut pilot, action)?);
        }
        let text = pilot.screen_text()?;
        assert!(text.contains("close this help"), "{text}");
        assert!(text.contains("PAUSED"), "{text}");
        pilot.advance(Duration::from_secs(5))?;
        assert!(!app.tick(&mut pilot)?, "a paused monitor does not sample");
        assert!(app.act(&mut pilot, QUIT)?);
        Ok(())
    }

    #[test]
    fn the_cpu_chart_keeps_its_zoom_across_rebuilds() -> Result<(), Error> {
        let (mut pilot, mut app) = pilot(120, 44)?;
        pilot.press(KeySymbol::Character('+'))?;
        let zoomed = pilot.chart_state(CPU_CHART)?;
        assert!(zoomed.zoomed);
        pilot.advance(Duration::from_secs(1))?;
        app.tick(&mut pilot)?;
        pilot.advance(Duration::from_secs(1))?;
        app.tick(&mut pilot)?;
        assert_eq!(pilot.chart_state(CPU_CHART)?.view, zoomed.view);
        Ok(())
    }
}
