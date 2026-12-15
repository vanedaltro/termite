//! One test per row of the reduced-motion audit in
//! `openspec/changes/archive/2026-12-09-add-accessibility/design.md`, section 1.1.
//!
//! Each animated row runs the same scene twice: with motion, the frame
//! drawn right after the trigger differs from the frame once the motion has
//! settled; with reduced motion, the first frame is already the settled one,
//! so no intermediate frame is ever drawn.

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Blink, Easing, Motion, MotionEvent, MotionTiming, MotionValue, Node, Notification, Pane,
    ProgressBar, RenderedFrame, Session, Size, Style, TabStrip, TabTrack, TextAttributes, Theme,
    document, testing::terminal_update,
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn request(session: &mut Session, request: Value) -> Value {
    document::execute(session, &request.to_string())
        .unwrap_or_else(|error| panic!("{request}: {error}"))
}

type Picture = Vec<(String, Style, Option<TextAttributes>)>;

fn picture(frame: &RenderedFrame) -> Picture {
    let size = frame.size();
    (0..size.rows)
        .flat_map(|row| (0..size.columns).map(move |column| (column, row)))
        .map(|(column, row)| {
            let cell = frame.cell(column, row).unwrap();
            (
                cell.symbol().to_owned(),
                cell.style(),
                frame.text_attributes(column, row),
            )
        })
        .collect()
}

/// The frames drawn right after `trigger` and `settle` later, with or
/// without reduced motion.
fn frames(
    size: Size,
    reduced: bool,
    setup: &dyn Fn(&mut Session),
    trigger: &dyn Fn(&mut Session),
    settle: Duration,
) -> (Picture, Picture) {
    let mut session = Session::headless(size, Theme::default()).unwrap();
    setup(&mut session);
    session.draw().unwrap();
    session.set_reduced_motion(reduced).unwrap();
    trigger(&mut session);
    let first = picture(&session.draw().unwrap());
    session.advance_clock(settle).unwrap();
    let settled = picture(&session.draw().unwrap());
    (first, settled)
}

/// Motion draws an intermediate frame; reduced motion draws none.
fn assert_reduced_motion_skips_intermediate_frames(
    size: Size,
    setup: &dyn Fn(&mut Session),
    trigger: &dyn Fn(&mut Session),
    settle: Duration,
) {
    let (first, settled) = frames(size, false, setup, trigger, settle);
    assert!(
        first != settled,
        "the scene animates without reduced motion"
    );
    let (first, settled) = frames(size, true, setup, trigger, settle);
    assert!(
        first == settled,
        "reduced motion draws the settled frame at once"
    );
}

#[test]
fn row_01_programmatic_transitions_jump_to_the_target() {
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    session.set_reduced_motion(true).unwrap();
    let motion = Motion {
        from: MotionValue::Number(0),
        to: MotionValue::Number(100),
        timing: MotionTiming::Duration(ms(500)),
        delay: Duration::ZERO,
        easing: Easing::Linear,
    };
    session.start_transition(1, motion).unwrap();
    assert_eq!(
        session.transition_value(1).unwrap(),
        Some(MotionValue::Number(100))
    );
    assert_eq!(
        session.poll_motion().unwrap(),
        Some(MotionEvent::Completed {
            id: termite::TransitionId::new(1),
            value: MotionValue::Number(100)
        })
    );
}

#[test]
fn row_02_stylesheet_transitions_start_no_motion() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(6, 1),
        &|session| {
            session
                .submit(Node::label(1, "tint").with_id("tint"))
                .unwrap();
            session
                .set_stylesheet("#tint { background: #000000; transition: background 1s; }")
                .unwrap();
        },
        &|session| {
            session
                .set_stylesheet(
                    "#tint { background: #000000; transition: background 1s; } \
                     #tint { background: #c80000; }",
                )
                .unwrap();
            session.advance_clock(ms(1)).unwrap();
        },
        ms(2000),
    );
}

#[test]
fn row_03_animated_scrolling_moves_immediately() {
    use termite::{ScrollMotion, ScrollOptions};
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(8, 4),
        &|session| {
            let rows = (0..20)
                .map(|row| Node::label(10 + row, format!("R{row:02}")))
                .collect();
            session
                .submit(Node::scroll(
                    1,
                    Size::new(8, 20),
                    0,
                    0,
                    Node::column(2, rows),
                ))
                .unwrap();
        },
        &|session| {
            let motion = ScrollMotion::duration(ms(400)).with_easing(Easing::Linear);
            session
                .scroll_to_with(
                    1,
                    None,
                    Some(16),
                    ScrollOptions::default().with_motion(motion),
                )
                .unwrap();
            session.advance_clock(ms(100)).unwrap();
        },
        ms(1000),
    );
}

fn table_scene(session: &mut Session) {
    let columns: Vec<_> = (1..=5)
        .map(|key| json!({"key": key, "header": format!("{}", (b'@' + key as u8) as char), "width": 4}))
        .collect();
    let rows: Vec<_> = (1..=8)
        .map(|row| {
            let cells: serde_json::Map<String, Value> = (1..=5)
                .map(|column| {
                    (
                        column.to_string(),
                        json!(format!("{}{row}", (b'@' + column as u8) as char)),
                    )
                })
                .collect();
            json!({"key": row * 10, "cells": cells})
        })
        .collect();
    request(
        session,
        json!({"op": "submit", "root": {"kind": "table", "key": 15, "columns": columns,
               "rows": rows, "options": {"height": 4, "pinned_rows": 1, "pinned_columns": 1}}}),
    );
}

#[test]
fn row_04_table_cursor_animation_moves_immediately() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(11, 4),
        &table_scene,
        &|session| {
            request(
                session,
                json!({"op": "move_table_cursor", "key": 15, "row": 80, "column": 5, "animate": true}),
            );
        },
        ms(2000),
    );
}

#[test]
fn row_05_log_append_reveals_the_end_immediately() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(6, 2),
        &|session| {
            request(
                session,
                json!({"op": "submit", "root": {"kind": "log", "key": 6, "rows": 2, "follow_tail": true}}),
            );
            request(
                session,
                json!({"op": "append_log_lines", "key": 6, "lines": ["a0", "b1"]}),
            );
        },
        &|session| {
            request(
                session,
                json!({"op": "append_log_lines", "key": 6, "lines": ["c2", "d3", "e4", "f5"], "animate": true}),
            );
        },
        ms(2000),
    );
}

#[test]
fn row_06_footer_key_strip_scrolls_immediately() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(8, 5),
        &|session| {
            request(
                session,
                json!({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
                    {"kind": "button", "key": 2, "text": "Body", "action": 1},
                    {"kind": "footer", "key": 5, "options": {"animated_scroll": true}}]}}),
            );
            for (key, label, action) in [("a", "Alpha", 31), ("b", "Wide界", 32), ("c", "Last", 33)]
            {
                request(
                    session,
                    json!({"op": "bind_key", "scope": "global", "binding": {
                        "shortcut": {"key": {"character": key}}, "label": label, "action": action}}),
                );
            }
        },
        &|session| {
            request(
                session,
                json!({"op": "inject_interaction", "input": {"kind": "pointer", "column": 2,
                       "row": 1, "pointer": {"wheel": {"x": 0, "y": 12}}}}),
            );
            request(session, json!({"op": "poll_interaction", "timeout_ms": 0}));
        },
        ms(2000),
    );
}

#[test]
fn row_07_pane_tab_track_moves_immediately() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(14, 4),
        &|session| {
            let panes = ["Alpha", "Beta", "Gamma"]
                .into_iter()
                .zip(11..)
                .map(|(label, key)| Pane {
                    label: label.into(),
                    node: Node::label(key, label.to_lowercase()),
                })
                .collect();
            let track = TabTrack::default()
                .with_duration_ms(400)
                .with_easing(Easing::Linear);
            session
                .submit(
                    Node::tabs_with_strip(1, panes, None, TabStrip::default())
                        .with_tab_track(track),
                )
                .unwrap();
        },
        &|session| {
            session.set_active_pane(1, Some(13)).unwrap();
            session.advance_clock(ms(100)).unwrap();
        },
        ms(2000),
    );
}

#[test]
fn row_08_loading_indicator_shows_a_static_label() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(16, 3),
        &|session| {
            session.submit(Node::label(2, "content")).unwrap();
        },
        &|session| {
            request(
                session,
                json!({"op": "set_loading", "key": 2, "loading": true}),
            );
        },
        ms(700),
    );
}

#[test]
fn row_09_editor_caret_stays_steady() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(12, 2),
        &|session| {
            request(
                session,
                json!({"op": "submit", "root": {"kind": "editor", "mode": "document", "key": 1,
                       "value": "text", "rows": 2, "options": {"caret_blink": true}}}),
            );
            session.focus(1).unwrap();
        },
        &|_| {},
        ms(500),
    );
}

#[test]
fn row_10_animated_components_use_the_timeline() {
    assert_reduced_motion_skips_intermediate_frames(
        Size::new(16, 4),
        &|session| {
            request(
                session,
                json!({"op": "submit", "root": {"kind": "animated", "key": 41, "transition": 90,
                       "property": "position", "child": {"kind": "label", "key": 42, "text": "Fly"}}}),
            );
        },
        &|session| {
            request(
                session,
                json!({"op": "start_transition", "id": 90, "from": {"position": {"x": 0, "y": 0}},
                       "to": {"position": {"x": 8, "y": 2}}, "timing": {"millis": 400}}),
            );
            session.advance_clock(ms(100)).unwrap();
        },
        ms(2000),
    );
}

fn blinking_label(session: &mut Session) -> RenderedFrame {
    request(
        session,
        json!({"op": "submit", "root": {"kind": "rich_text", "key": 1, "spans": [
            {"text": "SLOW", "attributes": {"blink": "slow"}},
            {"text": "FAST", "attributes": {"blink": "rapid"}}]}}),
    );
    session.draw().unwrap()
}

/// SGR parameters written in a terminal byte stream.
fn sgr_parameters(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut parameters = Vec::new();
    for sequence in text.split("\x1b[").skip(1) {
        if let Some(end) = sequence.find('m')
            && sequence[..end]
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b';' || byte == b':')
        {
            let body = &sequence[..end];
            if body.starts_with("38;") || body.starts_with("48;") || body.starts_with("58;") {
                continue;
            }
            parameters.extend(body.split(';').map(str::to_owned));
        }
    }
    parameters
}

#[test]
fn row_11_sgr_blink_is_kept_out_of_terminal_output() {
    let mut session = Session::headless(Size::new(10, 1), Theme::default()).unwrap();
    let frame = blinking_label(&mut session);
    // The frame keeps the attribute for snapshots and inspection.
    assert_eq!(frame.text_attributes(0, 0).unwrap().blink, Blink::Slow);
    assert_eq!(frame.text_attributes(4, 0).unwrap().blink, Blink::Rapid);
    let moving = sgr_parameters(&terminal_update(None, &frame));
    assert!(
        moving.contains(&"5".to_owned()) && moving.contains(&"6".to_owned()),
        "{moving:?}"
    );

    // A live session writes this copy under reduced motion, for every backend
    // and viewport; tests/verify_transport.py checks the written bytes.
    let still = termite::testing::without_blink(&frame);
    let bytes = terminal_update(None, &still);
    let parameters = sgr_parameters(&bytes);
    assert!(
        !parameters.contains(&"5".to_owned()) && !parameters.contains(&"6".to_owned()),
        "{parameters:?}"
    );
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("SLOW") && text.contains("FAST"), "{text:?}");
    assert_eq!(still.text_attributes(0, 0), Some(TextAttributes::default()));
}

// Row 12, the browser painter's blink, follows the session flag through the
// browser frame protocol; that belongs to the browser mirror (package C).

#[test]
fn row_13_indeterminate_progress_is_app_driven_and_reads_the_flag() {
    let mut session = Session::headless(Size::new(12, 1), Theme::default()).unwrap();
    session.set_reduced_motion(true).unwrap();
    let mut bar = ProgressBar::new(0.0, None);
    // An app advances the highlight only while motion is allowed.
    let mut phase = 0;
    for _ in 0..3 {
        if !session.reduced_motion().unwrap() {
            phase += 1;
        }
        bar.phase = phase;
        session.submit(Node::progress_bar(1, bar.clone())).unwrap();
        session.advance_clock(ms(100)).unwrap();
    }
    assert_eq!(phase, 0);
    let still = picture(&session.draw().unwrap());
    session.advance_clock(ms(1000)).unwrap();
    // The runtime never moves the highlight on its own.
    assert_eq!(picture(&session.draw().unwrap()), still);
}

#[test]
fn row_14_apps_read_the_reduced_motion_flag() {
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    assert!(!session.reduced_motion().unwrap());
    assert_eq!(
        request(&mut session, json!({"op": "reduced_motion"})),
        json!({"enabled": false})
    );
    assert_eq!(
        request(
            &mut session,
            json!({"op": "reduced_motion", "enabled": true})
        ),
        Value::Null
    );
    assert!(session.reduced_motion().unwrap());
    assert_eq!(
        request(&mut session, json!({"op": "reduced_motion"})),
        json!({"enabled": true})
    );
    session.set_reduced_motion(false).unwrap();
    assert_eq!(
        request(&mut session, json!({"op": "reduced_motion"})),
        json!({"enabled": false})
    );
    session.close().unwrap();
    assert!(session.reduced_motion().is_err());
}

#[test]
fn row_15_notifications_appear_and_expire_without_motion() {
    for reduced in [false, true] {
        let mut session = Session::headless(Size::new(30, 6), Theme::default()).unwrap();
        session.set_reduced_motion(reduced).unwrap();
        session.submit(Node::label(1, "body")).unwrap();
        session
            .notify(Notification::new(termite::RichText::plain("Saved")).with_timeout(ms(1000)))
            .unwrap();
        let shown = picture(&session.draw().unwrap());
        session.advance_clock(ms(500)).unwrap();
        assert_eq!(
            picture(&session.draw().unwrap()),
            shown,
            "reduced: {reduced}"
        );
        session.advance_clock(ms(600)).unwrap();
        let expired = picture(&session.draw().unwrap());
        assert_ne!(expired, shown);
        assert!(
            !expired.iter().any(|(symbol, ..)| symbol == "S"),
            "reduced: {reduced}"
        );
    }
}
