//! Drive the log viewer headless with scripted input and compare the
//! screen with the snapshots in `tests/snapshots`.
//!
//! A missing snapshot is written on the first local run; review and commit
//! it. `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` accepts changed ones. With
//! `CI` set, a missing or different snapshot fails.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use log_viewer::{App, Flow, Level};
use termite::immediate::ImmediateTerminal;
use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, Size, Theme, assert_snapshot};

const SAMPLE: &str = "\
09:00:01 INFO  server: listening on 127.0.0.1:8080
09:00:02 DEBUG config: loaded 12 settings
09:00:05 INFO  http: GET /health 200 1ms
09:00:07 WARN  db: slow query took 812ms
09:00:09 ERROR payments: upstream timeout after 5000ms
    at payments::client::charge (client.rs:88)
09:00:10 INFO  http: POST /orders 201 48ms
09:00:12 TRACE scheduler: tick
09:00:15 WARN  payments: retry 1 of 3 after timeout
09:00:16 INFO  payments: charge succeeded
";

/// A log file of its own for each test, in the system temporary directory.
fn log_file(name: &str, contents: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("log-viewer-tests-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, contents).unwrap();
    path
}

fn start(path: PathBuf) -> (ImmediateTerminal, App) {
    let terminal = ImmediateTerminal::headless(Size::new(72, 10), Theme::default()).unwrap();
    let mut app = App::new(path);
    app.poll();
    (terminal, app)
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

/// Queue the keys as the terminal would report them, then run every queued
/// event through the app, exactly as the event loop does, and draw.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn send(
    terminal: &mut ImmediateTerminal,
    app: &mut App,
    keys: impl IntoIterator<Item = KeySymbol>,
) {
    for symbol in keys {
        terminal.inject(key(symbol)).unwrap();
    }
    while let Some(event) = terminal.next_event(Duration::ZERO).unwrap() {
        assert_eq!(app.update(Some(event)), Flow::Continue);
    }
    terminal.draw(|frame| app.draw(frame)).unwrap();
}

fn typed(text: &str) -> Vec<KeySymbol> {
    text.chars().map(KeySymbol::Character).collect()
}

#[test]
fn opens_at_the_end_of_the_file() {
    let (mut terminal, mut app) = start(log_file("open.log", SAMPLE));
    send(&mut terminal, &mut app, []);
    // A continuation line takes the level of the line before it.
    assert_eq!(app.entries()[5].level, Level::Error);
    assert_snapshot!(terminal, "log_viewer_open");
}

#[test]
fn level_keys_hide_less_severe_lines() {
    let (mut terminal, mut app) = start(log_file("levels.log", SAMPLE));
    send(&mut terminal, &mut app, [KeySymbol::Character('2')]);
    assert_eq!(app.minimum, Level::Warn);
    assert_eq!(app.visible().len(), 4);
    assert_snapshot!(terminal, "log_viewer_warnings");
}

#[test]
fn search_highlights_and_jumps_between_matches() {
    let (mut terminal, mut app) = start(log_file("search.log", SAMPLE));
    let mut keys = vec![KeySymbol::Character('/')];
    keys.extend(typed("timeout"));
    keys.push(KeySymbol::Enter);
    send(&mut terminal, &mut app, keys);
    assert_eq!(app.search, "timeout");
    send(&mut terminal, &mut app, [KeySymbol::Character('n')]);
    assert!(!app.following, "jumping to a match stops following");
    assert_snapshot!(terminal, "log_viewer_search");
}

#[test]
fn the_filter_prompt_keeps_matching_lines_only() {
    let (mut terminal, mut app) = start(log_file("filter.log", SAMPLE));
    let mut keys = vec![KeySymbol::Character('f')];
    keys.extend(typed("payments"));
    send(&mut terminal, &mut app, keys);
    assert_snapshot!(terminal, "log_viewer_filter_prompt");
    send(&mut terminal, &mut app, [KeySymbol::Enter]);
    assert_eq!(app.visible().len(), 4);
    assert_snapshot!(terminal, "log_viewer_filtered");
    send(&mut terminal, &mut app, [KeySymbol::Escape]);
    assert!(app.filter.is_empty());
}

#[test]
fn follows_lines_appended_to_the_file() {
    let path = log_file("follow.log", SAMPLE);
    let (mut terminal, mut app) = start(path.clone());
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    // A line without its newline yet is held back until it is complete.
    write!(file, "09:00:20 ERROR disk: no space left").unwrap();
    file.flush().unwrap();
    app.update(None);
    assert_eq!(app.entries().len(), 10);
    writeln!(file, " on /var").unwrap();
    file.flush().unwrap();
    // A timed-out wait (None) is when the event loop polls the file.
    app.update(None);
    send(&mut terminal, &mut app, []);
    assert_eq!(
        app.entries().last().unwrap().text,
        "09:00:20 ERROR disk: no space left on /var"
    );
    assert_snapshot!(terminal, "log_viewer_followed");

    // A truncated (rotated) file is read again from the start.
    fs::write(&path, "10:00:00 INFO  rotated\n").unwrap();
    app.update(None);
    assert_eq!(app.entries().last().unwrap().text, "10:00:00 INFO  rotated");
}

#[test]
fn scrolling_up_stops_following_and_end_resumes() {
    let (mut terminal, mut app) = start(log_file("scroll.log", &SAMPLE.repeat(3)));
    send(&mut terminal, &mut app, [KeySymbol::Home]);
    assert!(!app.following);
    send(&mut terminal, &mut app, [KeySymbol::End]);
    assert!(app.following);
}

#[test]
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn q_quits() {
    let (mut terminal, mut app) = start(log_file("quit.log", SAMPLE));
    terminal.inject(key(KeySymbol::Character('q'))).unwrap();
    let event = terminal.next_event(Duration::ZERO).unwrap();
    assert_eq!(app.update(event), Flow::Quit);
}
