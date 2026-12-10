//! The release plan draws identical frames in immediate and retained mode,
//! and its retained view routes input to the chart.

#[allow(dead_code)]
#[path = "../examples/gantt_plan.rs"]
mod gantt_plan;

use std::time::Duration;

use gantt_plan::{Plan, THEME};
use termite::immediate::ImmediateTerminal;
use termite::testing::{Snapshots, compare_snapshots};
use termite::widget_api::{WidgetHandle, testing};
use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, RenderedFrame, Session, Size};
use termite_widget_gantt::{Gantt, Task};

fn immediate_frame(plan: &Plan, size: Size) -> RenderedFrame {
    let mut terminal = ImmediateTerminal::headless(size, THEME).unwrap();
    terminal
        .draw(|frame| gantt_plan::draw(frame, plan))
        .unwrap()
}

fn retained_session(plan: &Plan, size: Size) -> Session {
    let mut session = Session::headless(size, THEME).unwrap();
    session.submit(gantt_plan::retained_view(plan)).unwrap();
    session
}

fn assert_same(plan: &Plan, size: Size) -> RenderedFrame {
    let immediate = immediate_frame(plan, size);
    let retained = retained_session(plan, size).draw().unwrap();
    let comparison = compare_snapshots(&retained.snapshot_text(), &immediate.snapshot_text());
    assert_eq!(
        comparison.differing_cells, 0,
        "at {size:?}:\n{}",
        comparison.diff
    );
    assert_eq!(
        immediate.snapshot_attributed_bytes(),
        retained.snapshot_attributed_bytes()
    );
    immediate
}

#[test]
fn the_plan_matches_its_retained_version_cell_for_cell() {
    let plan = Plan::default();
    for size in [Size::new(48, 9), Size::new(30, 12), Size::new(80, 10)] {
        for row in 0..6 {
            plan.chart.update(|chart| chart.select(row));
            assert_same(&plan, size);
        }
    }
    plan.advance();
    assert_same(&plan, Size::new(48, 9));
}

#[test]
fn single_charts_draw_the_same_in_both_modes() {
    for tasks in [
        vec![Task::new("Only", 0, 1)],
        vec![
            Task::new("A very long task name", 5, 50).progress(33),
            Task::new("B", 0, 100).progress(100),
        ],
    ] {
        let handle = WidgetHandle::new(Gantt::new(tasks));
        for size in [Size::new(20, 3), Size::new(60, 4)] {
            testing::assert_modes_match(&handle, size, THEME, "");
        }
    }
}

#[test]
fn plan_snapshot() {
    let snapshots =
        Snapshots::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots")).svg(false);
    let mut frame = assert_same(&Plan::default(), Size::new(48, 9));
    snapshots.assert(&mut frame, "gantt-plan");
}

#[test]
fn the_retained_chart_selects_rows_and_updates_the_status() {
    let plan = Plan::default();
    let mut session = retained_session(&plan, Size::new(48, 9));
    session.draw().unwrap();
    for _ in 0..2 {
        session
            .inject_interaction(InteractionInput::Key {
                key: KeySymbol::Down,
                phase: KeyPhase::Press,
                modifiers: Modifiers::default(),
            })
            .unwrap();
        session.poll_interaction(Duration::ZERO).unwrap();
    }
    assert_eq!(plan.chart.read(Gantt::selected), 2);
    session.submit(gantt_plan::retained_view(&plan)).unwrap();
    let text = session.draw().unwrap().snapshot_text();
    assert!(text.contains("Template: days 8–14, 40% done"), "{text}");
    assert_same(&plan, Size::new(48, 9));
}
