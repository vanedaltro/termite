//! Snapshot assertions, their files and diffs, and the Pilot input driver.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};
use termite::{
    Color, EditEvent, EditMode, Editor, Event, KeySymbol, Modifiers, Node, Session, Size, Style,
    Theme, Widget, WidgetOutcome, document,
    testing::{
        Pilot, SnapshotError, SnapshotOutcome, Snapshots, UpdateMode, compare_snapshots,
        snapshot_report,
    },
};

/// A fresh, empty directory for one test's snapshot files.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "termite-snapshot-tests-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn greeting(text: &str) -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Hi").styled(Style {
                foreground: Color::Rgb(0x67, 0xe8, 0xc0),
                background: Color::Default,
                bold: true,
            }),
            Node::label(3, text),
        ],
    )
}

fn session(text: &str) -> Session {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session.submit(greeting(text)).unwrap();
    session
}

fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn snapshot_text_records_symbols_styles_and_a_legend() {
    let frame = session("there").draw().unwrap();
    assert_eq!(
        frame.snapshot_text(),
        "termite snapshot v1 8x3\n\
         -- text\n\
         |Hi      |\n\
         |there   |\n\
         |        |\n\
         -- styles\n\
         |AABBBBBB|\n\
         |CCCCCBBB|\n\
         |BBBBBBBB|\n\
         -- legend\n\
         A fg=#67e8c0 bg=default bold\n\
         B fg=default bg=default\n\
         C fg=white bg=default\n"
    );
}

#[test]
fn wide_glyphs_and_attributes_keep_columns_aligned() {
    let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
    session
        .submit(Node::attributed_text(
            1,
            termite::AttributedRichText::from_markup("[italic underline]界[/] |x").unwrap(),
        ))
        .unwrap();
    let text = session.draw().unwrap().snapshot_text();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines[2], "|界 |x |", "{text}");
    assert_eq!(lines[4], "|AABBBC|", "{text}");
    assert_eq!(lines[6], "A fg=white bg=default italic underline", "{text}");
    assert_eq!(lines[7], "B fg=white bg=default", "{text}");
    assert_eq!(lines[8], "C fg=default bg=default", "{text}");
}

#[test]
fn a_stored_snapshot_matches_and_cleans_up_stale_review_files() {
    let dir = scratch("match");
    let snapshots = Snapshots::new(&dir).update(UpdateMode::New);
    assert_eq!(
        snapshots.check(&mut session("there"), "greeting").unwrap(),
        SnapshotOutcome::Created
    );
    fs::write(dir.join("greeting.snap.new"), "stale").unwrap();
    fs::write(dir.join("greeting.diff.html"), "stale").unwrap();
    let snapshots = snapshots.update(UpdateMode::Never);
    assert_eq!(
        snapshots.check(&mut session("there"), "greeting").unwrap(),
        SnapshotOutcome::Matched
    );
    assert_eq!(files(&dir), ["greeting.snap"]);
    assert_eq!(
        fs::read_to_string(dir.join("greeting.snap")).unwrap(),
        session("there").draw().unwrap().snapshot_text()
    );
    // The assertion form passes silently too.
    snapshots.assert(&mut session("there"), "greeting");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_mismatch_reports_a_cell_diff_and_writes_review_files() {
    let dir = scratch("mismatch");
    let snapshots = Snapshots::new(&dir).update(UpdateMode::New);
    snapshots.check(&mut session("there"), "greeting").unwrap();
    let error = snapshots
        .check(&mut session("thete"), "greeting")
        .unwrap_err();
    let SnapshotError::Mismatch(mismatch) = &error else {
        panic!("expected a mismatch, got {error}");
    };
    assert_eq!(mismatch.differing_cells, 1);
    assert_eq!(
        mismatch.diff,
        "1 cell differs in 1 row\n\
         @@ row 1 @@\n\
         - |there   |\n\
         + |thete   |\n\
         \x20     ^\n"
    );
    let message = error.to_string();
    assert!(
        message.contains("snapshot `greeting` does not match"),
        "{message}"
    );
    assert!(message.contains("TERMITE_UPDATE_SNAPSHOTS=1"), "{message}");
    assert_eq!(
        files(&dir),
        ["greeting.diff.html", "greeting.snap", "greeting.snap.new"]
    );
    // The stored snapshot is untouched; the new frame waits for review.
    assert!(
        fs::read_to_string(dir.join("greeting.snap"))
            .unwrap()
            .contains("|there   |")
    );
    assert_eq!(
        fs::read_to_string(&mismatch.new_path).unwrap(),
        session("thete").draw().unwrap().snapshot_text()
    );
    let report = fs::read_to_string(&mismatch.report_path).unwrap();
    assert!(report.starts_with("<!doctype html>"), "{report}");
    assert!(report.contains("Expected") && report.contains("Actual"));
    // Only the changed cell is highlighted on each side.
    assert_eq!(report.matches("class=\"d\"").count(), 2, "{report}");
    assert!(
        report.contains("<span style=\"color:#ffffff;\">the</span><span class=\"d\" style=\"color:#ffffff;\">r</span>"),
        "{report}"
    );
    assert!(
        report.contains("<span class=\"d\" style=\"color:#ffffff;\">t</span>"),
        "{report}"
    );
    assert!(report.contains("color:#67e8c0;"), "{report}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[should_panic(expected = "1 cell differs in 1 row")]
fn the_assertion_panics_with_the_diff() {
    let dir = scratch("panics");
    let snapshots = Snapshots::new(&dir).update(UpdateMode::New);
    snapshots.assert(&mut session("there"), "greeting");
    snapshots.assert(&mut session("thete"), "greeting");
}

#[test]
fn style_only_changes_name_the_old_and_new_styles() {
    let mut red = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    red.submit(Node::label(1, "ok").styled(Style {
        foreground: Color::Rgb(255, 0, 0),
        ..Style::default()
    }))
    .unwrap();
    let mut plain = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    plain.submit(Node::label(1, "ok")).unwrap();
    let comparison = compare_snapshots(
        &red.draw().unwrap().snapshot_text(),
        &plain.draw().unwrap().snapshot_text(),
    );
    assert!(!comparison.equal);
    assert_eq!(comparison.differing_cells, 2);
    assert_eq!(
        comparison.diff,
        "2 cells differ in 1 row\n\
         @@ row 0 @@\n\
         \x20 |ok  |\n\
         \x20  ^^\n\
         \x20 style at columns 0-1: fg=#ff0000 bg=default -> fg=white bg=default\n"
    );
}

#[test]
fn a_size_change_is_reported() {
    let small = session("there").draw().unwrap().snapshot_text();
    let mut wide = Session::headless(Size::new(9, 3), Theme::default()).unwrap();
    wide.submit(greeting("there")).unwrap();
    let comparison = compare_snapshots(&small, &wide.draw().unwrap().snapshot_text());
    assert_eq!(comparison.differing_cells, 3);
    assert!(
        comparison
            .diff
            .starts_with("3 cells differ in 3 rows; the size changed from 8x3 to 9x3\n"),
        "{}",
        comparison.diff
    );
}

#[test]
fn undecodable_snapshots_fall_back_to_a_line_diff() {
    let actual = session("there").draw().unwrap().snapshot_text();
    let comparison = compare_snapshots("hand edited\n", &actual);
    assert!(!comparison.equal);
    assert!(
        comparison
            .diff
            .starts_with("the expected snapshot cannot be decoded"),
        "{}",
        comparison.diff
    );
    assert!(
        comparison
            .diff
            .contains("- hand edited\n+ termite snapshot v1 8x3\n")
    );
    let report = snapshot_report("broken", "hand edited\n", &actual);
    assert!(report.contains("(not a version 1 snapshot)"));
}

#[test]
fn update_mode_always_replaces_a_different_snapshot() {
    let dir = scratch("update");
    Snapshots::new(&dir)
        .update(UpdateMode::New)
        .check(&mut session("there"), "greeting")
        .unwrap();
    let _ = Snapshots::new(&dir)
        .update(UpdateMode::Never)
        .check(&mut session("thete"), "greeting");
    assert_eq!(files(&dir).len(), 3);
    let snapshots = Snapshots::new(&dir).update(UpdateMode::Always);
    assert_eq!(
        snapshots.check(&mut session("thete"), "greeting").unwrap(),
        SnapshotOutcome::Updated
    );
    assert_eq!(files(&dir), ["greeting.snap"]);
    assert!(
        fs::read_to_string(dir.join("greeting.snap"))
            .unwrap()
            .contains("|thete   |")
    );
    assert_eq!(
        snapshots.check(&mut session("thete"), "greeting").unwrap(),
        SnapshotOutcome::Matched
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_snapshot_is_recorded_or_refused_by_mode() {
    let dir = scratch("missing");
    let error = Snapshots::new(&dir)
        .update(UpdateMode::Never)
        .check(&mut session("there"), "fresh")
        .unwrap_err();
    let SnapshotError::Missing { path, new_path, .. } = &error else {
        panic!("expected a missing snapshot, got {error}");
    };
    assert!(!path.exists());
    assert!(new_path.exists());
    assert!(error.to_string().contains("snapshot `fresh` is missing"));
    assert_eq!(files(&dir), ["fresh.snap.new"]);
    assert_eq!(
        Snapshots::new(&dir)
            .update(UpdateMode::New)
            .check(&mut session("there"), "fresh")
            .unwrap(),
        SnapshotOutcome::Created
    );
    assert_eq!(files(&dir), ["fresh.snap"]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_environment_selects_the_update_mode() {
    use UpdateMode::{Always, Never, New};
    for (update, ci, mode) in [
        (None, None, New),
        (Some(""), None, New),
        (Some("auto"), None, New),
        (None, Some("true"), Never),
        (None, Some("1"), Never),
        (None, Some("false"), New),
        (None, Some("0"), New),
        (Some("1"), Some("true"), Always),
        (Some("always"), None, Always),
        (Some("YES"), None, Always),
        (Some("new"), Some("true"), New),
        (Some("0"), None, Never),
        (Some("never"), None, Never),
    ] {
        assert_eq!(
            UpdateMode::from_values(update, ci),
            mode,
            "{update:?} {ci:?}"
        );
    }
}

#[test]
fn snapshot_names_cannot_leave_the_directory() {
    let dir = scratch("names");
    let snapshots = Snapshots::new(&dir).update(UpdateMode::Always);
    for name in ["", "../escape", "a/b", ".hidden", "sp ace"] {
        assert!(
            matches!(
                snapshots.check(&mut session("x"), name),
                Err(SnapshotError::InvalidName(_))
            ),
            "{name:?}"
        );
    }
    assert!(files(&dir).is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn svg_companions_are_stored_and_compared() {
    let dir = scratch("svg");
    let snapshots = Snapshots::new(&dir).svg(true).update(UpdateMode::New);
    snapshots.check(&mut session("there"), "greeting").unwrap();
    assert_eq!(files(&dir), ["greeting.snap", "greeting.svg"]);
    assert_eq!(
        fs::read_to_string(dir.join("greeting.svg")).unwrap(),
        session("there").draw().unwrap().snapshot_svg()
    );
    fs::write(dir.join("greeting.svg"), "<svg/>").unwrap();
    let error = snapshots
        .check(&mut session("there"), "greeting")
        .unwrap_err();
    assert!(
        error.to_string().contains("the SVG rendering differs"),
        "{error}"
    );
    assert!(dir.join("greeting.svg.new").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn snapshots_are_deterministic_across_sessions_and_clocks() {
    let scene = || {
        let mut session = Session::headless(Size::new(30, 4), Theme::default()).unwrap();
        session
            .submit(
                Node::header_with_action(
                    1,
                    termite::HeaderOptions::default(),
                    termite::HeaderAction {
                        label: "+".into(),
                        action: 7,
                    },
                )
                .with_header_clock(Some(termite::HeaderClock::default())),
            )
            .unwrap();
        session
    };
    let first = scene().draw().unwrap().snapshot_text();
    let second = scene().draw().unwrap().snapshot_text();
    assert_eq!(first, second);
    // The virtual clock starts at the epoch, so the header shows midnight.
    assert!(first.contains("00:00:00"), "{first}");
    let mut later = scene();
    later.advance_clock(Duration::from_secs(61)).unwrap();
    let moved = later.draw().unwrap().snapshot_text();
    assert!(moved.contains("00:01:01"), "{moved}");
    let mut again = scene();
    again.advance_clock(Duration::from_secs(61)).unwrap();
    assert_eq!(again.draw().unwrap().snapshot_text(), moved);
}

#[test]
fn the_document_protocol_returns_the_same_text_and_diff() {
    let mut session = session("there");
    let reply = document::execute(&mut session, r#"{"op":"snapshot_text"}"#).unwrap();
    let text = session.draw().unwrap().snapshot_text();
    assert_eq!(reply, json!({"version": 1, "text": text}));

    let request = json!({"op": "snapshot_diff", "expected": text, "name": "greeting"});
    let reply = document::execute(&mut session, &request.to_string()).unwrap();
    assert_eq!(reply["equal"], json!(true));
    assert_eq!(reply["differing_cells"], json!(0));
    assert_eq!(reply["diff"], json!(""));

    let changed = text.replace("there", "thete");
    let request = json!({"op": "snapshot_diff", "expected": changed, "actual": text});
    let reply = document::execute(&mut session, &request.to_string()).unwrap();
    assert_eq!(reply["equal"], json!(false));
    assert_eq!(reply["differing_cells"], json!(1));
    let expected = compare_snapshots(&changed, &text);
    assert_eq!(reply["diff"], Value::String(expected.diff));
    assert_eq!(
        reply["report"],
        Value::String(snapshot_report("snapshot", &changed, &text))
    );
}

#[test]
fn the_assert_snapshot_macro_uses_the_crate_snapshot_directory() {
    let mut session = session("there");
    termite::assert_snapshot!(session, "snapshot_testing_greeting");
    let mut pilot = Pilot::from_session(session);
    termite::assert_snapshot!(pilot, "snapshot_testing_greeting");
    let mut frame = pilot.frame().unwrap();
    termite::assert_snapshot!(frame, "snapshot_testing_greeting");
    let stored = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots/snapshot_testing_greeting.snap");
    assert_eq!(fs::read_to_string(stored).unwrap(), frame.snapshot_text());
}

const SAVE: u64 = 7;

fn form() -> Node {
    let mut field = Editor::new(EditMode::Field, "");
    field.placeholder = "Name".into();
    Node::column(
        1,
        vec![
            Node::widget(2, Widget::editor(field, 1)).identified("name"),
            Node::button(3, "Save", SAVE).identified("save"),
        ],
    )
}

#[test]
fn the_pilot_types_presses_and_clicks() {
    let mut pilot = Pilot::new(20, 4).unwrap();
    pilot.submit(form()).unwrap();
    pilot.focus(2).unwrap();
    let typed = pilot.type_text("Ada").unwrap();
    assert_eq!(typed.len(), 3);
    assert!(pilot.screen_text().unwrap().starts_with("Ada "));
    let routed = pilot.press(KeySymbol::Enter).unwrap().unwrap();
    assert_eq!(routed.target, Some(2));
    let submitted = std::iter::from_fn(|| pilot.poll_widget().unwrap()).any(|event| {
        matches!(event.outcome, WidgetOutcome::Edit { event: EditEvent::Submitted(ref text) } if text == "Ada")
    });
    assert!(submitted);

    let clicks = pilot.click("#save").unwrap();
    assert_eq!(clicks.len(), 2);
    assert!(
        clicks
            .iter()
            .any(|routed| routed.outcome == Event::Action(SAVE)),
        "{clicks:?}"
    );
    assert_eq!(pilot.click_point(3).unwrap(), (9, 1));
    assert_eq!(pilot.focused_key(), Some(3));

    let back = pilot
        .press_with(
            KeySymbol::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(back.target, Some(3));
    assert_eq!(pilot.focused_key(), Some(2));
    assert!(pilot.click("#missing").is_err());
}

#[test]
fn the_pilot_pastes_resizes_and_advances_the_clock() {
    let mut pilot = Pilot::new(20, 4).unwrap();
    pilot.submit(form()).unwrap();
    pilot.focus(2).unwrap();
    pilot.paste("Grace").unwrap();
    assert!(pilot.screen_text().unwrap().starts_with("Grace"));
    pilot.resize(12, 3).unwrap();
    assert_eq!(pilot.frame().unwrap().size(), Size::new(12, 3));
    let timer = pilot
        .schedule_timer(1, Duration::from_millis(500), None, 42)
        .unwrap();
    pilot.advance(Duration::from_millis(500)).unwrap();
    let fired = std::iter::from_fn(|| pilot.poll_runtime().unwrap())
        .any(|event| format!("{event:?}").contains(&format!("{timer:?}")));
    assert!(fired);
    let session = pilot.into_session();
    assert_eq!(session.focused_key(), Some(2));
}
