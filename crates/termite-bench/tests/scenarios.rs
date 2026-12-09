//! The benchmark scenarios measure what their names say.

use std::sync::{Mutex, MutexGuard};

use termite_bench::{
    AllocationCount, CountingAllocator, STYLE_RULES, TEXT_BYTES, TYPED_PER_EDITOR, ascii_prose,
    counting_allocator_installed, dashboard_scene_json, many_rules_stylesheet, measure,
    mixed_prose, scenarios,
};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The allocation counters are process-wide, so tests that read them take
/// turns instead of counting each other's allocations.
static COUNTERS: Mutex<()> = Mutex::new(());

fn counters() -> MutexGuard<'static, ()> {
    COUNTERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn scenario(id: &str) -> termite_bench::Scenario {
    scenarios()
        .into_iter()
        .find(|scenario| scenario.id() == id)
        .unwrap_or_else(|| panic!("no scenario {id}"))
}

#[test]
fn the_suite_covers_every_planned_workload_once() {
    let ids: Vec<_> = scenarios().iter().map(|scenario| scenario.id()).collect();
    assert_eq!(
        ids,
        [
            "full_redraw_monitor/120x40",
            "full_redraw_monitor/300x100",
            "full_redraw_gallery/120x40",
            "full_redraw_gallery/300x100",
            "label_update/120x40",
            "table_scroll_100k/120x40",
            "log_scroll_100k/120x40",
            "chart_push_1/120x40",
            "chart_push_1000/120x40",
            "stylesheet_500_rules/120x40",
            "scene_json_submit/120x40",
            "text_ascii_wrap/80x24",
            "text_mixed_wrap/80x24",
            "editor_type_ascii/80x24",
            "editor_type_cjk/80x24",
            "emoji_label_update/120x40",
            "text_bidi_label/120x40",
        ]
    );
}

#[test]
fn the_counting_allocator_counts_calls_and_bytes() {
    let _counters = counters();
    assert!(counting_allocator_installed());
    let before = AllocationCount::now();
    let buffer = std::hint::black_box(vec![0u8; 4096]);
    let after = AllocationCount::now();
    drop(buffer);
    assert!(after.allocations > before.allocations);
    assert!(after.bytes - before.bytes >= 4096);
}

#[test]
fn every_frame_changes_the_screen_or_repaints_it() {
    let _counters = counters();
    for scenario in scenarios() {
        let mut workload = scenario.build().unwrap();
        let first = workload.frame().unwrap();
        let second = workload.frame().unwrap();
        assert_eq!(first.size(), scenario.size, "{}", scenario.id());
        if !scenario.full_repaint {
            assert_ne!(
                first.snapshot_bytes(),
                second.snapshot_bytes(),
                "{} draws the same frame twice",
                scenario.id()
            );
        }
    }
}

#[test]
fn a_label_update_writes_a_small_fraction_of_a_full_redraw() {
    let _counters = counters();
    let full = measure(&scenario("full_redraw_monitor/120x40"), 3).unwrap();
    let label = measure(&scenario("label_update/120x40"), 3).unwrap();
    assert!(label.terminal_bytes > 0);
    assert!(
        label.terminal_bytes * 20 < full.terminal_bytes,
        "label {} bytes, full redraw {} bytes",
        label.terminal_bytes,
        full.terminal_bytes
    );
    assert!(
        label.allocations > 0 && full.allocations > label.allocations,
        "label {} allocations, full redraw {}",
        label.allocations,
        full.allocations
    );
}

#[test]
fn scrolling_shifts_every_visible_row() {
    let _counters = counters();
    // One row of scrolling rewrites most of the screen, unlike a label update.
    let label = measure(&scenario("label_update/120x40"), 3).unwrap();
    for id in ["table_scroll_100k/120x40", "log_scroll_100k/120x40"] {
        let scroll = measure(&scenario(id), 3).unwrap();
        assert!(
            scroll.terminal_bytes > label.terminal_bytes * 10,
            "{id}: {} bytes",
            scroll.terminal_bytes
        );
    }
}

#[test]
fn the_stylesheet_has_the_declared_number_of_rules_and_variants_differ() {
    let sheet = many_rules_stylesheet(0);
    assert_eq!(sheet.matches('{').count(), STYLE_RULES);
    assert_ne!(sheet, many_rules_stylesheet(1));
}

#[test]
fn the_scene_request_is_valid_protocol_json() {
    let _counters = counters();
    let mut session =
        termite::Session::headless(termite::Size::new(120, 40), termite::Theme::default()).unwrap();
    termite::document::execute(&mut session, &dashboard_scene_json(3)).unwrap();
    let frame = session.draw().unwrap();
    let text = frame.snapshot_text();
    assert!(text.contains("Dashboard tick 3"), "{text}");
    assert!(text.contains("host-1"), "{text}");
}

#[test]
fn the_wrap_texts_are_64_kib_and_the_mixed_one_leaves_ascii() {
    for text in [ascii_prose(0), mixed_prose(0)] {
        assert!(text.len() <= TEXT_BYTES && text.len() > TEXT_BYTES - 256);
        assert_ne!(text.lines().next(), None);
    }
    assert!(ascii_prose(0).is_ascii());
    assert_ne!(ascii_prose(0), ascii_prose(1));
    let mixed = mixed_prose(0);
    for sample in [
        "café",
        "नमस्ते",
        "สวัสดี",
        "السلام",
        "中文",
        "한국어",
        "👨\u{200d}👩",
    ] {
        assert!(mixed.contains(sample), "{sample}");
    }
}

#[test]
fn the_text_scenarios_draw_their_text() {
    let _counters = counters();
    for (id, needle) in [
        ("text_ascii_wrap/80x24", "frame1"),
        ("text_mixed_wrap/80x24", "frame1"),
        ("emoji_label_update/120x40", "🚀"),
        // Reordered: the number that ends the logical line comes first.
        ("text_bidi_label/120x40", "1 רמשנ README.md ץבוק 00"),
    ] {
        let mut workload = scenario(id).build().unwrap();
        let text = workload.frame().unwrap().snapshot_text();
        assert!(text.contains(needle), "{id}: {text}");
    }
    // The wrapped text fills every row: words wrap instead of running off the right edge.
    let mut workload = scenario("text_ascii_wrap/80x24").build().unwrap();
    let text = workload.frame().unwrap().snapshot_text();
    assert!(
        text.lines().take(24).all(|line| !line.trim().is_empty()),
        "{text}"
    );
}

#[test]
fn the_typing_scenarios_type_one_key_per_frame_into_a_fresh_editor() {
    let _counters = counters();
    for (id, typed) in [
        ("editor_type_ascii/80x24", "the quick"),
        ("editor_type_cjk/80x24", "混合与中文"),
    ] {
        let mut workload = scenario(id).build().unwrap();
        let mut frame = None;
        for _ in 0..typed.chars().count() {
            frame = Some(workload.frame().unwrap());
        }
        let text = frame.unwrap().snapshot_text();
        assert!(text.contains(typed), "{id}: {text}");
        // After TYPED_PER_EDITOR keys the next key starts a new, empty editor.
        for _ in typed.chars().count()..TYPED_PER_EDITOR {
            workload.frame().unwrap();
        }
        let text = workload.frame().unwrap().snapshot_text();
        assert!(!text.contains(typed), "{id}: {text}");
    }
}
