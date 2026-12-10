//! Termite's frame benchmarks.
//!
//! Each [`Scenario`] builds a headless session at a fixed size and then
//! produces one frame per [`Workload::frame`] call: it changes the app state
//! the way a real app would (a rebuilt scene, a new label, a scrolled table, a
//! pushed chart point, a new stylesheet, a scene sent as JSON) and draws.
//! [`measure`] runs a workload for a number of frames and reports the median
//! frame time, the heap allocations each frame makes and the bytes a live
//! fullscreen session would write to the terminal for it.
//!
//! The criterion suite (`cargo bench -p termite-bench`) times the same
//! workloads; the `frame-report` binary prints all three measurements.
//! Allocation counts need [`CountingAllocator`] installed as the binary's
//! global allocator, which both do.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use termite::{
    ChartAxis, ChartDataset, ChartDatasetKind, ChartLive, ChartPresentation, EditMode, Editor,
    Error, InteractionInput, KeyPhase, KeySymbol, LogView, MarkerMode, Modifiers, Node, Property,
    RenderedFrame, Session, Size, Table, TableColumn, TableOptions, TablePosition, TableRow, Theme,
    Update, WallTime, Widget, testing::terminal_update,
};

#[allow(dead_code, unused_imports)]
#[path = "../../termite/examples/gallery.rs"]
mod gallery;
#[allow(dead_code, unused_imports)]
#[path = "../../termite/examples/system_monitor.rs"]
mod system_monitor;

// ─── Allocation counting ────────────────────────────────────────────────────

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);

/// The system allocator with two counters: allocation calls (reallocations
/// included) and the bytes they requested. Install it in a benchmark binary:
///
/// ```ignore
/// #[global_allocator]
/// static ALLOCATOR: termite_bench::CountingAllocator = termite_bench::CountingAllocator;
/// ```
pub struct CountingAllocator;

// SAFETY: every call forwards to `System` with the caller's arguments; the
// counters are plain atomics.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: forwarded unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: forwarded unchanged.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: forwarded unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        // SAFETY: forwarded unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// Allocation calls and requested bytes so far in this process.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AllocationCount {
    pub allocations: u64,
    pub bytes: u64,
}

impl AllocationCount {
    /// The counters now. They stay at zero unless [`CountingAllocator`] is
    /// the global allocator.
    pub fn now() -> Self {
        Self {
            allocations: ALLOCATIONS.load(Ordering::Relaxed),
            bytes: ALLOCATED_BYTES.load(Ordering::Relaxed),
        }
    }

    fn since(self, start: Self) -> Self {
        Self {
            allocations: self.allocations - start.allocations,
            bytes: self.bytes - start.bytes,
        }
    }
}

/// Whether [`CountingAllocator`] is installed, so allocation counts mean something.
pub fn counting_allocator_installed() -> bool {
    let before = AllocationCount::now();
    drop(std::hint::black_box(Box::new([0u8; 32])));
    AllocationCount::now().allocations > before.allocations
}

// ─── Scenarios ──────────────────────────────────────────────────────────────

/// One frame of app work: change the state the way the scenario describes,
/// then draw.
pub trait Workload {
    fn frame(&mut self) -> Result<RenderedFrame, Error>;
}

/// A named workload at one terminal size.
pub struct Scenario {
    /// The criterion group, such as `full_redraw_monitor`.
    pub name: &'static str,
    pub size: Size,
    /// What one frame does.
    pub description: &'static str,
    /// Count terminal bytes against an erased screen, as a full redraw writes
    /// them, instead of against the previous frame.
    pub full_repaint: bool,
    build: fn(Size) -> Result<Box<dyn Workload>, Error>,
}

impl Scenario {
    /// The benchmark ID: `name/COLUMNSxROWS`.
    pub fn id(&self) -> String {
        format!("{}/{}", self.name, self.size_label())
    }

    /// The size part of the ID, such as `120x40`.
    pub fn size_label(&self) -> String {
        format!("{}x{}", self.size.columns, self.size.rows)
    }

    /// A fresh session with the scenario's app mounted and its first frame drawn.
    pub fn build(&self) -> Result<Box<dyn Workload>, Error> {
        (self.build)(self.size)
    }
}

/// Every scenario, in report order.
pub fn scenarios() -> Vec<Scenario> {
    let wide = Size::new(120, 40);
    let huge = Size::new(300, 100);
    let text = Size::new(80, 24);
    let mut list = Vec::new();
    for size in [wide, huge] {
        list.push(Scenario {
            name: "full_redraw_monitor",
            size,
            description: "Rebuild the whole system monitor scene and draw it",
            full_repaint: true,
            build: |size| Ok(Box::new(MonitorRedraw::new(size)?)),
        });
    }
    for size in [wide, huge] {
        list.push(Scenario {
            name: "full_redraw_gallery",
            size,
            description: "Rebuild the whole widget gallery scene and draw it",
            full_repaint: true,
            build: |size| Ok(Box::new(GalleryRedraw::new(size)?)),
        });
    }
    list.extend([
        Scenario {
            name: "label_update",
            size: wide,
            description: "Change one label of the system monitor and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(LabelUpdate::new(size)?)),
        },
        Scenario {
            name: "table_scroll_100k",
            size: wide,
            description: "Move the cursor of a 100,000-row table one row down, scrolling it, and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(TableScroll::new(size)?)),
        },
        Scenario {
            name: "log_scroll_100k",
            size: wide,
            description: "Scroll a 100,000-line log one line and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(LogScroll::new(size)?)),
        },
        Scenario {
            name: "chart_push_1",
            size: wide,
            description: "Push 1 point into a 10,000-point live chart and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(ChartPush::new(size, 1)?)),
        },
        Scenario {
            name: "chart_push_1000",
            size: wide,
            description: "Push 1,000 points into a 10,000-point live chart and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(ChartPush::new(size, 1000)?)),
        },
        Scenario {
            name: "stylesheet_500_rules",
            size: wide,
            description: "Replace a 500-rule stylesheet over 200 labels and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(StylesheetSwap::new(size)?)),
        },
        Scenario {
            name: "scene_json_submit",
            size: wide,
            description: "Submit a dashboard scene as protocol JSON (200-row table, chart, labels) and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(SceneJson::new(size)?)),
        },
        Scenario {
            name: "text_ascii_wrap",
            size: text,
            description: "Replace 64 KiB of ASCII prose in a word-wrapped text node and draw it at 80 columns",
            full_repaint: false,
            build: |size| Ok(Box::new(TextWrap::new(size, ascii_prose)?)),
        },
        Scenario {
            name: "text_mixed_wrap",
            size: text,
            description: "Replace 64 KiB of the mixed-script corpus lines in a word-wrapped text node and draw it",
            full_repaint: false,
            build: |size| Ok(Box::new(TextWrap::new(size, mixed_prose)?)),
        },
        Scenario {
            name: "editor_type_ascii",
            size: text,
            description: "Type one ASCII character into a focused document editor and draw (1,000 per editor)",
            full_repaint: false,
            build: |size| Ok(Box::new(EditorTyping::new(size, ASCII_KEYS)?)),
        },
        Scenario {
            name: "editor_type_cjk",
            size: text,
            description: "Type one CJK character into a focused document editor and draw (1,000 per editor)",
            full_repaint: false,
            build: |size| Ok(Box::new(EditorTyping::new(size, CJK_KEYS)?)),
        },
        Scenario {
            name: "emoji_label_update",
            size: wide,
            description: "Change 20 labels that mix emoji, flags, CJK and ASCII and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(EmojiLabels::new(size)?)),
        },
        Scenario {
            name: "text_bidi_label",
            size: wide,
            description: "Change 20 labels of Hebrew and Arabic with numbers and Latin, reordered by the bidi algorithm, and draw",
            full_repaint: false,
            build: |size| Ok(Box::new(BidiLabels::new(size)?)),
        },
    ]);
    list
}

// ─── Text scenarios ─────────────────────────────────────────────────────────

/// Bytes of text in the wrap scenarios.
pub const TEXT_BYTES: usize = 64 * 1024;
const TEXT_NODE: u64 = 4;
const EDITOR: u64 = 5;
/// Characters typed into one editor before the editor is replaced.
pub const TYPED_PER_EDITOR: usize = 1000;
const ASCII_KEYS: &str = "the quick brown fox jumps over the lazy dog ";
const CJK_KEYS: &str = "混合与中文测试你好漢字ひらがなカタカナ한국어키보드";

/// The mixed-script corpus lines (Latin, Vietnamese, Devanagari, Thai,
/// Arabic, Hebrew, CJK, Korean, emoji and joiners).
pub const CORPUS: [&str; 10] = [
    include_str!("../../../tests/fixtures/text-corpus/latin.txt"),
    include_str!("../../../tests/fixtures/text-corpus/vietnamese.txt"),
    include_str!("../../../tests/fixtures/text-corpus/hindi.txt"),
    include_str!("../../../tests/fixtures/text-corpus/thai.txt"),
    include_str!("../../../tests/fixtures/text-corpus/arabic.txt"),
    include_str!("../../../tests/fixtures/text-corpus/hebrew.txt"),
    include_str!("../../../tests/fixtures/text-corpus/chinese.txt"),
    include_str!("../../../tests/fixtures/text-corpus/japanese.txt"),
    include_str!("../../../tests/fixtures/text-corpus/korean.txt"),
    include_str!("../../../tests/fixtures/text-corpus/emoji.txt"),
];

/// [`TEXT_BYTES`] of ASCII prose in paragraphs; `variant` changes the first word.
pub fn ascii_prose(variant: u64) -> String {
    const WORDS: [&str; 16] = [
        "terminal", "layout", "renders", "the", "widget", "tree", "into", "cells", "and", "writes",
        "only", "changed", "rows", "to", "a", "screen",
    ];
    let mut text = format!("frame{variant} ");
    let mut index = 0usize;
    while text.len() < TEXT_BYTES {
        text.push_str(WORDS[(index * 7 + index / 16) % WORDS.len()]);
        index += 1;
        text.push(if index.is_multiple_of(97) { '\n' } else { ' ' });
    }
    text.truncate(TEXT_BYTES);
    text
}

/// [`TEXT_BYTES`] (rounded down to a line) of corpus lines; `variant`
/// changes the first word.
pub fn mixed_prose(variant: u64) -> String {
    let lines: Vec<&str> = CORPUS.iter().flat_map(|file| file.lines()).collect();
    let mut text = format!("frame{variant} ");
    let mut index = 0usize;
    loop {
        let line = lines[index % lines.len()];
        if text.len() + line.len() + 1 > TEXT_BYTES {
            break;
        }
        text.push_str(line);
        text.push(if index % 3 == 2 { '\n' } else { ' ' });
        index += 1;
    }
    text
}

fn wrapped_text(text: String) -> Node {
    Node::rich_text(
        TEXT_NODE,
        termite::RichText {
            align: termite::TextAlign::Justify,
            ..termite::RichText::plain(text)
        },
    )
}

struct TextWrap {
    session: Session,
    texts: [String; 2],
    next: usize,
}

impl TextWrap {
    fn new(size: Size, text: fn(u64) -> String) -> Result<Self, Error> {
        let texts = [text(0), text(1)];
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(wrapped_text(texts[0].clone()))?;
        session.draw()?;
        Ok(Self {
            session,
            texts,
            next: 1,
        })
    }
}

impl Workload for TextWrap {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.session
            .submit(wrapped_text(self.texts[self.next].clone()))?;
        self.next = 1 - self.next;
        self.session.draw()
    }
}

struct EditorTyping {
    session: Session,
    rows: u16,
    keys: Vec<char>,
    typed: usize,
    editors: u64,
}

impl EditorTyping {
    fn new(size: Size, keys: &str) -> Result<Self, Error> {
        let mut workload = Self {
            session: Session::headless(size, Theme::default())?,
            rows: size.rows,
            keys: keys.chars().collect(),
            typed: 0,
            editors: 0,
        };
        workload.replace_editor()?;
        workload.session.draw()?;
        Ok(workload)
    }

    /// Mount an empty editor (a new key each time, so it starts empty) and focus it.
    fn replace_editor(&mut self) -> Result<(), Error> {
        self.editors += 1;
        let key = EDITOR + self.editors * 10;
        self.session.submit(Node::widget(
            key,
            Widget::editor(Editor::new(EditMode::Document, ""), self.rows),
        ))?;
        self.session.focus(key)?;
        self.typed = 0;
        Ok(())
    }
}

impl Workload for EditorTyping {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        if self.typed == TYPED_PER_EDITOR {
            self.replace_editor()?;
        }
        let character = self.keys[self.typed % self.keys.len()];
        self.typed += 1;
        self.session.inject_interaction(InteractionInput::Key {
            key: KeySymbol::Character(character),
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })?;
        self.session.poll_interaction(Duration::ZERO)?;
        // Drop the editor's change events, as an app that reads them would.
        while self.session.poll_widget()?.is_some() {}
        self.session.draw()
    }
}

/// Labels of the emoji scenario.
pub const EMOJI_LABELS: u64 = 20;
const EMOJI_SAMPLES: [&str; 8] = [
    "Done ✅ in 3s 🚀",
    "👨‍👩‍👧‍👦 family",
    "flags 🇧🇷🇯🇵🇺🇦",
    "❤️ ✈️ ⌚ ↔️",
    "👍🏽 👋🏿 skin",
    "中文测试，你好！",
    "keycap 1️⃣ #️⃣",
    "plain ascii text",
];

fn emoji_view(tick: u64) -> Node {
    let labels = (0..EMOJI_LABELS)
        .map(|index| {
            let sample = EMOJI_SAMPLES[((index + tick) % EMOJI_SAMPLES.len() as u64) as usize];
            Node::label(100 + index, format!("{index:02} {sample} {tick}"))
        })
        .collect();
    Node::column(1, labels)
}

/// Right-to-left corpus lines with numbers, Latin runs and brackets.
const BIDI_SAMPLES: [&str; 5] = [
    "גרסה 2.5 שוחררה ב-2026",
    "קובץ README.md נשמר",
    "السلام عليكم (مرحبا)",
    "العدد ٤٢ من ١٠٠",
    "שָׁלוֹם [עולם]",
];

fn bidi_view(tick: u64) -> Node {
    let labels = (0..EMOJI_LABELS)
        .map(|index| {
            let sample = BIDI_SAMPLES[((index + tick) % BIDI_SAMPLES.len() as u64) as usize];
            Node::label(100 + index, format!("{index:02} {sample} {tick}"))
        })
        .collect();
    Node::column(1, labels)
}

/// Labels with right-to-left text in a session that reorders them.
struct BidiLabels {
    session: Session,
    tick: u64,
}

impl BidiLabels {
    fn new(size: Size) -> Result<Self, Error> {
        let mut session = Session::headless(size, Theme::default())?;
        session.set_bidi(termite::BidiMode::On)?;
        session.submit(bidi_view(0))?;
        session.draw()?;
        Ok(Self { session, tick: 0 })
    }
}

impl Workload for BidiLabels {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.tick += 1;
        self.session.submit(bidi_view(self.tick))?;
        self.session.draw()
    }
}

struct EmojiLabels {
    session: Session,
    tick: u64,
}

impl EmojiLabels {
    fn new(size: Size) -> Result<Self, Error> {
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(emoji_view(0))?;
        session.draw()?;
        Ok(Self { session, tick: 0 })
    }
}

impl Workload for EmojiLabels {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.tick += 1;
        self.session.submit(emoji_view(self.tick))?;
        self.session.draw()
    }
}

fn monitor_session(size: Size) -> Result<(Session, system_monitor::App), Error> {
    let mut session = Session::headless(size, Theme::default())?;
    session.set_wall_time(WallTime::new(system_monitor::FIXED_CLOCK, 0).expect("valid time"))?;
    let app = system_monitor::App::new(&session)?;
    app.mount(&mut session)?;
    session.draw()?;
    Ok((session, app))
}

struct MonitorRedraw {
    session: Session,
    app: system_monitor::App,
}

impl MonitorRedraw {
    fn new(size: Size) -> Result<Self, Error> {
        let (session, app) = monitor_session(size)?;
        Ok(Self { session, app })
    }
}

impl Workload for MonitorRedraw {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.session.submit(self.app.view())?;
        self.session.draw()
    }
}

struct GalleryRedraw {
    session: Session,
}

impl GalleryRedraw {
    fn new(size: Size) -> Result<Self, Error> {
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(gallery::view())?;
        session.draw()?;
        Ok(Self { session })
    }
}

impl Workload for GalleryRedraw {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.session.submit(gallery::view())?;
        self.session.draw()
    }
}

struct LabelUpdate {
    session: Session,
    count: u64,
}

impl LabelUpdate {
    fn new(size: Size) -> Result<Self, Error> {
        let (session, _) = monitor_session(size)?;
        Ok(Self { session, count: 0 })
    }
}

impl Workload for LabelUpdate {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.count += 1;
        self.session.update(&[Update {
            key: system_monitor::UPTIME,
            property: Property::Text(format!("up 0d 00:00:{:02}", self.count % 60)),
        }])?;
        self.session.draw()
    }
}

/// Rows in the large table and log scenarios.
pub const LARGE_ROWS: u64 = 100_000;
const TABLE: u64 = 1;
const LOG: u64 = 2;

struct TableScroll {
    session: Session,
    row: u64,
}

impl TableScroll {
    fn new(size: Size) -> Result<Self, Error> {
        let columns = ["ID", "Host", "Status", "Latency"]
            .into_iter()
            .enumerate()
            .map(|(index, header)| TableColumn {
                key: index as u64,
                header: header.into(),
                width: 24,
                footer: None,
            })
            .collect();
        let rows = (0..LARGE_ROWS)
            .map(|key| TableRow {
                key,
                cells: BTreeMap::from([
                    (0, format!("{key:06}")),
                    (1, format!("node-{:03}.example.net", key % 997)),
                    (2, ["ok", "degraded", "down"][(key % 3) as usize].to_owned()),
                    (3, format!("{} ms", key % 250)),
                ]),
            })
            .collect();
        let table = Table::new(
            columns,
            rows,
            TableOptions::new().with_height(size.rows.saturating_sub(2)),
        );
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(Node::widget(TABLE, Widget::table(table)))?;
        let mut workload = Self {
            session,
            row: LARGE_ROWS / 2,
        };
        workload.move_to(workload.row)?;
        workload.session.draw()?;
        Ok(workload)
    }

    fn move_to(&mut self, row: u64) -> Result<bool, Error> {
        self.session.move_table_cursor(
            TABLE,
            TablePosition {
                row: Some(row),
                column: Some(0),
            },
            true,
        )
    }
}

impl Workload for TableScroll {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.row = (self.row + 1) % LARGE_ROWS;
        self.move_to(self.row)?;
        self.session.draw()
    }
}

struct LogScroll {
    session: Session,
    top: usize,
}

impl LogScroll {
    fn new(size: Size) -> Result<Self, Error> {
        let mut log = LogView::new(LARGE_ROWS as usize, false);
        for line in 0..LARGE_ROWS {
            log.append_plain(format!(
                "{line:06} INFO request served path=/api/items/{} status=200 in {} ms",
                line % 4096,
                line % 97
            ));
        }
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(Node::widget(LOG, Widget::log(log, size.rows)))?;
        let top = LARGE_ROWS as usize / 2;
        session.scroll_log(LOG, 0, top)?;
        session.draw()?;
        Ok(Self { session, top })
    }
}

impl Workload for LogScroll {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.top = (self.top + 1) % (LARGE_ROWS as usize - 100);
        self.session.scroll_log(LOG, 0, self.top)?;
        self.session.draw()
    }
}

/// Points the live chart keeps.
pub const CHART_POINTS: usize = 10_000;
const CHART: u64 = 3;

fn wave(x: f64) -> f64 {
    50.0 + 30.0 * (x / 40.0).sin() + 10.0 * (x / 7.0).cos()
}

struct ChartPush {
    session: Session,
    next_x: f64,
    batch: usize,
    points: Vec<(f64, f64)>,
}

impl ChartPush {
    fn new(size: Size, batch: usize) -> Result<Self, Error> {
        let seed = (0..CHART_POINTS).map(|x| (x as f64, wave(x as f64)));
        let chart = ChartPresentation::new(
            size.rows.saturating_sub(4),
            ChartAxis::new(0.0, CHART_POINTS as f64),
            ChartAxis::new(0.0, 100.0),
        )
        .with_live(
            ChartLive::default()
                .with_capacity(CHART_POINTS)
                .with_window(CHART_POINTS as f64)
                .following(),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, seed).with_marker(MarkerMode::Braille),
        );
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(Node::column(
            10,
            vec![
                Node::label(11, "Live chart"),
                Node::chart_presentation(CHART, chart),
                Node::label(12, "10,000 points"),
            ],
        ))?;
        session.draw()?;
        Ok(Self {
            session,
            next_x: CHART_POINTS as f64,
            batch,
            points: Vec::with_capacity(batch),
        })
    }
}

impl Workload for ChartPush {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.points.clear();
        for _ in 0..self.batch {
            self.points.push((self.next_x, wave(self.next_x)));
            self.next_x += 1.0;
        }
        self.session.append_chart_points(CHART, 0, &self.points)?;
        self.session.draw()
    }
}

/// Rules in the stylesheet scenario.
pub const STYLE_RULES: usize = 500;
const STYLE_ROWS: usize = 20;
const STYLE_COLUMNS: usize = 10;

/// A stylesheet of [`STYLE_RULES`] rules: one per label ID, one per row and
/// class pair through a descendant selector, and a few class and state rules.
/// `variant` changes every color, so each swap restyles every label.
pub fn many_rules_stylesheet(variant: u8) -> String {
    let mut css = String::new();
    let mut rules = 0;
    for index in 0..STYLE_ROWS * STYLE_COLUMNS {
        let shade = (index * 7 + usize::from(variant) * 50) % 200 + 40;
        css.push_str(&format!("#n{index} {{ color: rgb({shade}, 120, 200); }}\n"));
        rules += 1;
    }
    for row in 0..STYLE_ROWS {
        for class in 0..STYLE_COLUMNS {
            let shade = (row * 11 + class * 13 + usize::from(variant) * 30) % 200 + 40;
            css.push_str(&format!(
                "#row{row} .c{class} {{ background: rgb(10, {shade}, 40); }}\n"
            ));
            rules += 1;
        }
    }
    let mut extra = 0;
    while rules < STYLE_RULES {
        let class = extra % STYLE_COLUMNS;
        css.push_str(&match extra % 3 {
            0 => format!(".c{class} {{ bold: {}; }}\n", variant.is_multiple_of(2)),
            1 => format!("row > .c{class}:focus {{ text-style: underline; }}\n"),
            _ => format!("column .c{class}:hover {{ text-style: italic; }}\n"),
        });
        rules += 1;
        extra += 1;
    }
    css
}

struct StylesheetSwap {
    session: Session,
    sheets: [String; 2],
    next: usize,
}

impl StylesheetSwap {
    fn new(size: Size) -> Result<Self, Error> {
        let rows = (0..STYLE_ROWS)
            .map(|row| {
                let labels = (0..STYLE_COLUMNS)
                    .map(|column| {
                        let index = row * STYLE_COLUMNS + column;
                        Node::label(1000 + index as u64, format!("label {index:03}"))
                            .identified(format!("n{index}"))
                            .class(format!("c{column}"))
                    })
                    .collect();
                Node::row(100 + row as u64, labels).identified(format!("row{row}"))
            })
            .collect();
        let mut session = Session::headless(size, Theme::default())?;
        session.submit(Node::column(1, rows))?;
        let sheets = [many_rules_stylesheet(0), many_rules_stylesheet(1)];
        session.set_stylesheet(&sheets[0])?;
        session.draw()?;
        Ok(Self {
            session,
            sheets,
            next: 1,
        })
    }
}

impl Workload for StylesheetSwap {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.session.set_stylesheet(&self.sheets[self.next])?;
        self.next = 1 - self.next;
        self.session.draw()
    }
}

/// A dashboard scene as a protocol `submit` request: a heading, 20 labels,
/// a 200-row table and a 120-point line chart. `tick` changes the heading.
pub fn dashboard_scene_json(tick: u64) -> String {
    use serde_json::json;
    let labels: Vec<_> = (0..20)
        .map(|index| json!({"key": 100 + index, "kind": "label", "text": format!("metric {index}: {}", index * 17 % 100)}))
        .collect();
    let rows: Vec<_> = (0..200)
        .map(|row| {
            let status = ["ok", "slow", "down"][(row % 3) as usize];
            json!({"key": 1000 + row, "cells": {
                "1": format!("{row:04}"), "2": format!("host-{}", row % 13),
                "3": status, "4": format!("{} ms", row * 7 % 300)}})
        })
        .collect();
    let points: Vec<_> = (0..120)
        .map(|x| json!({"x": x, "y": wave(f64::from(x)).round() as i64}))
        .collect();
    json!({"op": "submit", "root": {"key": 1, "kind": "column", "children": [
        {"key": 2, "kind": "label", "text": format!("Dashboard tick {tick}")},
        {"key": 3, "kind": "row", "children": [
            {"key": 4, "kind": "column", "children": labels},
            {"kind": "table", "key": 5, "columns": [
                {"key": 1, "header": "ID", "width": 6}, {"key": 2, "header": "Host", "width": 10},
                {"key": 3, "header": "Status", "width": 8}, {"key": 4, "header": "Latency", "width": 9}],
             "rows": rows, "options": {"height": 20}},
        ]},
        {"key": 6, "kind": "chart", "chart": {"x": {"min": 0, "max": 120}, "y": {"min": 0, "max": 100},
            "rows": 12, "series": [{"name": "load", "kind": "line", "points": points}]}},
    ]}})
    .to_string()
}

struct SceneJson {
    session: Session,
    requests: [String; 2],
    next: usize,
}

impl SceneJson {
    fn new(size: Size) -> Result<Self, Error> {
        let mut session = Session::headless(size, Theme::default())?;
        let requests = [dashboard_scene_json(0), dashboard_scene_json(1)];
        submit_json(&mut session, &requests[0])?;
        session.draw()?;
        Ok(Self {
            session,
            requests,
            next: 1,
        })
    }
}

/// Execute a request through the scene protocol, as a foreign binding does.
/// The benchmark's own scene is always valid, so a rejection is a bug.
fn submit_json(session: &mut Session, request: &str) -> Result<(), Error> {
    if let Err(error) = termite::document::execute(session, request) {
        panic!("the benchmark scene was rejected: {error}");
    }
    Ok(())
}

impl Workload for SceneJson {
    fn frame(&mut self) -> Result<RenderedFrame, Error> {
        submit_json(&mut self.session, &self.requests[self.next])?;
        self.next = 1 - self.next;
        self.session.draw()
    }
}

// ─── Measurement ────────────────────────────────────────────────────────────

/// What [`measure`] found for one scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    pub id: String,
    pub frames: usize,
    /// The median frame time.
    pub median: Duration,
    /// Allocation calls per frame (the median frame).
    pub allocations: u64,
    /// Bytes requested from the allocator per frame (the median frame).
    pub allocated_bytes: u64,
    /// Bytes written to the terminal per frame (the median frame).
    pub terminal_bytes: usize,
}

/// Run `frames` frames of a scenario after a short warm-up and return the
/// medians. Terminal bytes are counted outside the timed region.
pub fn measure(scenario: &Scenario, frames: usize) -> Result<Measurement, Error> {
    let frames = frames.max(1);
    let mut workload = scenario.build()?;
    let mut previous = workload.frame()?;
    let mut times = Vec::with_capacity(frames);
    let mut allocations = Vec::with_capacity(frames);
    let mut allocated = Vec::with_capacity(frames);
    let mut written = Vec::with_capacity(frames);
    for _ in 0..frames {
        let counted = AllocationCount::now();
        let started = Instant::now();
        let frame = workload.frame()?;
        let elapsed = started.elapsed();
        let used = AllocationCount::now().since(counted);
        times.push(elapsed);
        allocations.push(used.allocations);
        allocated.push(used.bytes);
        let base = (!scenario.full_repaint).then_some(&previous);
        written.push(terminal_update(base, &frame).len());
        previous = frame;
    }
    Ok(Measurement {
        id: scenario.id(),
        frames,
        median: median(&mut times),
        allocations: median(&mut allocations),
        allocated_bytes: median(&mut allocated),
        terminal_bytes: median(&mut written),
    })
}

fn median<T: Ord + Copy>(values: &mut [T]) -> T {
    values.sort_unstable();
    values[values.len() / 2]
}
