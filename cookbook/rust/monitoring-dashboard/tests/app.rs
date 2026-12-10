//! Drive the dashboard headless with scripted input and simulated samples,
//! and compare the screen with the snapshots in `tests/snapshots`.
//!
//! The simulation depends only on the sample number, so the frames are the
//! same on every machine. Tests take samples by calling `update(None)`, as
//! the event loop does when the sampling interval passes.
//!
//! A missing snapshot is written on the first local run; review and commit
//! it. `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` accepts changed ones. With
//! `CI` set, a missing or different snapshot fails.

use std::time::Duration;

use monitoring_dashboard::{App, Flow, HISTORY, Health, Sample, Simulated, SortBy, Source};
use termite::immediate::ImmediateTerminal;
use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, Size, Theme, assert_snapshot};

fn start(samples: u64) -> (ImmediateTerminal, App) {
    let terminal = ImmediateTerminal::headless(Size::new(100, 26), Theme::default()).unwrap();
    let mut app = App::new(Box::new(Simulated));
    for _ in 1..samples {
        app.update(None);
    }
    (terminal, app)
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

/// Queue keys as the terminal would report them, run every queued event
/// through the app as the event loop does, then draw.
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

#[test]
fn a_minute_of_healthy_traffic() {
    let (mut terminal, mut app) = start(60);
    send(&mut terminal, &mut app, []);
    assert!(
        app.latest()
            .services
            .iter()
            .all(|s| s.health() == Health::Healthy)
    );
    assert_snapshot!(terminal, "monitoring_dashboard_healthy");
}

#[test]
fn an_incident_shows_in_the_header_table_and_chart() {
    // Payments has an incident between samples 20 and 39.
    let (mut terminal, mut app) = start(35);
    send(
        &mut terminal,
        &mut app,
        std::iter::repeat_n(KeySymbol::Character('s'), 3),
    );
    assert_eq!(app.sort, SortBy::Health);
    assert_eq!(
        app.rows()[0].name,
        "payments",
        "the worst service sorts first"
    );
    // Select it: the chart follows the selection.
    send(&mut terminal, &mut app, [KeySymbol::Up, KeySymbol::Up]);
    assert_eq!(app.selected, "payments");
    assert_snapshot!(terminal, "monitoring_dashboard_incident");
}

#[test]
fn pausing_stops_sampling() {
    let (mut terminal, mut app) = start(5);
    send(&mut terminal, &mut app, [KeySymbol::Character(' ')]);
    app.update(None);
    assert_eq!(app.tick, 5);
    send(&mut terminal, &mut app, [KeySymbol::Character(' ')]);
    app.update(None);
    assert_eq!(app.tick, 6);
}

#[test]
fn the_history_is_bounded() {
    let (_terminal, app) = start(HISTORY as u64 + 30);
    assert_eq!(app.history.len(), HISTORY);
}

/// Any `Source` can feed the dashboard: here, a flat one.
struct Flat;

impl Source for Flat {
    fn sample(&mut self, tick: u64) -> Sample {
        let mut sample = Simulated.sample(0);
        sample.cpu = 95;
        sample.memory = tick.min(100);
        sample
    }
}

#[test]
fn custom_sources_plug_in() {
    let mut terminal = ImmediateTerminal::headless(Size::new(100, 26), Theme::default()).unwrap();
    let mut app = App::new(Box::new(Flat));
    send(&mut terminal, &mut app, []);
    assert_eq!(app.latest().cpu, 95);
    let screen = terminal.current_frame().unwrap().snapshot_text();
    assert!(screen.contains("CPU     95%"), "{screen}");
}
