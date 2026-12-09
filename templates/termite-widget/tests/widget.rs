//! Snapshot and behaviour tests for the widget.
//!
//! `snapshot` draws the widget in immediate and retained mode, checks that
//! both draw identical cells and compares the result with the snapshot in
//! `tests/snapshots`. A missing snapshot is written on the first local run;
//! `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` rewrites changed ones. CI never
//! writes snapshots, so commit them.

use std::time::Duration;

use termite::testing::Snapshots;
use termite::widget_api::{WidgetHandle, testing};
use termite::{
    InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Session, Size, Theme, WidgetOutcome,
};
use {{crate_name}}::{{widget_name | pascal_case}};

/// Draw the widget in both modes, require identical cells and compare the
/// frame with `tests/snapshots/<name>.snap`.
fn snapshot(widget: {{widget_name | pascal_case}}, size: Size, name: &str) {
    let handle = WidgetHandle::new(widget);
    testing::assert_modes_match(&handle, size, Theme::default(), "");
    let mut frame = testing::retained_frame(&handle, size, Theme::default(), "").unwrap();
    Snapshots::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots"))
        .assert(&mut frame, name);
}

#[test]
fn snapshots() {
    snapshot({{widget_name | pascal_case}}::new("Wi-Fi", true), Size::new(16, 1), "widget-on");
    snapshot({{widget_name | pascal_case}}::new("Wi-Fi", false), Size::new(16, 1), "widget-off");
}

#[test]
fn enter_toggles_the_focused_widget_in_a_retained_view() {
    let handle = WidgetHandle::new({{widget_name | pascal_case}}::new("Wi-Fi", false));
    let mut session = Session::headless(Size::new(16, 1), Theme::default()).unwrap();
    session.submit(Node::custom_widget(1, &handle)).unwrap();
    session.draw().unwrap();
    session
        .inject_interaction(InteractionInput::Key {
            key: KeySymbol::Enter,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    assert!(handle.read({{widget_name | pascal_case}}::is_on));
    let event = session.poll_widget().unwrap().expect("a message");
    assert_eq!(
        event.outcome,
        WidgetOutcome::CustomMessage {
            message: "toggled:on".into()
        }
    );
    assert_eq!(
        session.query("{{widget_name}}.-on").unwrap(),
        vec![1],
        "the type name and state classes match selectors"
    );
}
