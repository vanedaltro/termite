//! The knob mixer draws identical frames in immediate and retained mode,
//! and its retained view routes input to the focused knob.

#[allow(dead_code)]
#[path = "../examples/knob_mixer.rs"]
mod knob_mixer;

use std::time::Duration;

use knob_mixer::{Mixer, THEME};
use termite::immediate::ImmediateTerminal;
use termite::testing::{Snapshots, compare_snapshots};
use termite::widget_api::{WidgetHandle, testing};
use termite::{
    InteractionInput, KeyPhase, KeySymbol, Modifiers, RenderedFrame, Size, WidgetOutcome,
};
use termite_widget_knob::Knob;

fn immediate_frame(mixer: &Mixer, size: Size) -> RenderedFrame {
    let mut terminal = ImmediateTerminal::headless(size, THEME).unwrap();
    terminal
        .draw(|frame| knob_mixer::draw(frame, mixer))
        .unwrap()
}

fn retained_frame(mixer: &Mixer, size: Size) -> RenderedFrame {
    knob_mixer::retained_session(mixer, size)
        .unwrap()
        .draw()
        .unwrap()
}

fn assert_same(mixer: &Mixer, size: Size) -> RenderedFrame {
    let immediate = immediate_frame(mixer, size);
    let retained = retained_frame(mixer, size);
    let comparison = compare_snapshots(&retained.snapshot_text(), &immediate.snapshot_text());
    assert_eq!(
        comparison.differing_cells, 0,
        "focus {} at {size:?}:\n{}",
        mixer.focus, comparison.diff
    );
    assert_eq!(
        immediate.snapshot_attributed_bytes(),
        retained.snapshot_attributed_bytes()
    );
    immediate
}

#[test]
fn the_mixer_matches_its_retained_version_cell_for_cell() {
    for size in [Size::new(30, 5), Size::new(40, 8)] {
        for focus in 0..3 {
            let mixer = Mixer {
                focus,
                ..Mixer::default()
            };
            assert_same(&mixer, size);
        }
    }
    let mixer = Mixer::default();
    mixer.knobs[1].update(|knob| knob.set_value(100));
    mixer.knobs[2].update(|knob| knob.set_value(0));
    assert_same(&mixer, Size::new(30, 5));
}

#[test]
fn every_knob_value_draws_the_same_in_both_modes() {
    for value in [0, 9, 10, 50, 91, 100] {
        let handle = WidgetHandle::new(Knob::new("GAIN", value));
        testing::assert_modes_match(&handle, termite_widget_knob::SIZE, THEME, "");
    }
}

#[test]
fn mixer_snapshot() {
    let snapshots =
        Snapshots::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots")).svg(false);
    let mut frame = assert_same(&Mixer::default(), Size::new(30, 5));
    snapshots.assert(&mut frame, "knob-mixer");
}

#[test]
fn the_retained_mixer_turns_the_focused_knob() {
    let mixer = Mixer::default();
    let mut session = knob_mixer::retained_session(&mixer, Size::new(30, 5)).unwrap();
    session.draw().unwrap();
    let mut press = |key| {
        session
            .inject_interaction(InteractionInput::Key {
                key,
                phase: KeyPhase::Press,
                modifiers: Modifiers::default(),
            })
            .unwrap();
        session.poll_interaction(Duration::ZERO).unwrap();
    };
    press(KeySymbol::Tab);
    press(KeySymbol::Up);
    press(KeySymbol::Up);
    assert_eq!(mixer.knobs[1].read(Knob::value), 37);
    assert_eq!(mixer.knobs[0].read(Knob::value), 72);
    let messages: Vec<_> = std::iter::from_fn(|| session.poll_widget().unwrap())
        .map(|event| (event.key, event.outcome))
        .collect();
    assert_eq!(
        messages,
        [
            (
                11,
                WidgetOutcome::CustomMessage {
                    message: "changed:36".into()
                }
            ),
            (
                11,
                WidgetOutcome::CustomMessage {
                    message: "changed:37".into()
                }
            ),
        ]
    );
}
