//! A three-knob mixer drawn with the `termite-widget-knob` crate, in
//! immediate mode (the default) or as a retained view (`--retained`).
//!
//! ```sh
//! cargo run -p termite-widget-knob --example knob_mixer
//! cargo run -p termite-widget-knob --example knob_mixer -- --retained
//! cargo run -p termite-widget-knob --example knob_mixer -- --snapshot
//! ```
//!
//! Tab moves between knobs, arrows turn the focused one, q quits. Both
//! modes draw identical frames (see this crate's tests).

use std::time::Duration;

use termite::immediate::{Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout};
use termite::widget_api::{RenderContext, WidgetHandle, dispatch};
use termite::{
    Event, InteractionInput, Key, KeyPhase, KeySymbol, Node, Session, Size, Theme, WidgetOutcome,
};
use termite_widget_knob::Knob;

/// Plain text in the terminal's own colors, as immediate-mode strings draw it.
pub const THEME: Theme = Theme {
    text: termite::Style {
        foreground: termite::Color::Default,
        background: termite::Color::Default,
        bold: false,
    },
    button: termite::Style {
        foreground: termite::Color::Default,
        background: termite::Color::Default,
        bold: false,
    },
    focused_button: termite::Style {
        foreground: termite::Color::Cyan,
        background: termite::Color::Default,
        bold: true,
    },
    disabled_button: termite::Style {
        foreground: termite::Color::Default,
        background: termite::Color::Default,
        bold: false,
    },
};

/// Each knob takes this many columns, one more than its own width.
pub const SLOT: u16 = 8;

/// The retained view's stylesheet: knobs sit in fixed slots, as the
/// immediate layout places them.
pub const CSS: &str = "knob { width: 8; }";

const TITLE: Key = 1;
const ROW: Key = 2;
const STATUS: Key = 3;
const ROOT: Key = 4;
const FIRST_KNOB: Key = 10;

/// The mixer's state, shared by both modes.
pub struct Mixer {
    pub knobs: Vec<WidgetHandle<Knob>>,
    pub focus: usize,
    pub last: String,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            knobs: vec![
                WidgetHandle::new(Knob::new("VOL", 72)),
                WidgetHandle::new(Knob::new("BASS", 35)),
                WidgetHandle::new(Knob::new("TREB", 50).step(5)),
            ],
            focus: 0,
            last: "ready".to_owned(),
        }
    }
}

impl Mixer {
    fn status(&self) -> String {
        let values: Vec<String> = self
            .knobs
            .iter()
            .map(|knob| knob.read(|knob| format!("{} {}", knob.label(), knob.value())))
            .collect();
        format!("{} · {}", values.join(" "), self.last)
    }
}

/// Draw the mixer into an immediate-mode frame.
pub fn draw(frame: &mut Frame<'_>, mixer: &Mixer) {
    let [title, row, status] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    frame.render_widget("Mixer", title);
    let slots = Layout::horizontal(mixer.knobs.iter().map(|_| Constraint::Length(SLOT)))
        .split(row);
    for (index, (knob, slot)) in mixer.knobs.iter().zip(slots.iter()).enumerate() {
        let context = RenderContext::new(frame.theme()).with_focus(index == mixer.focus);
        knob.read(|knob| frame.render_custom_with(knob, *slot, &context));
    }
    frame.render_widget(mixer.status().as_str(), status);
}

/// The same screen as a retained view.
pub fn retained_view(mixer: &Mixer) -> Node {
    Node::column(
        ROOT,
        vec![
            Node::label(TITLE, "Mixer"),
            Node::row(
                ROW,
                mixer
                    .knobs
                    .iter()
                    .enumerate()
                    .map(|(index, knob)| Node::custom_widget(FIRST_KNOB + index as Key, knob))
                    .collect(),
            ),
            Node::label(STATUS, mixer.status()),
        ],
    )
}

/// A retained session showing the mixer with the knob at `mixer.focus`
/// focused.
pub fn retained_session(mixer: &Mixer, size: Size) -> Result<Session, termite::Error> {
    let mut session = Session::headless(size, THEME)?;
    session.set_stylesheet(CSS)?;
    session.submit(retained_view(mixer))?;
    session.focus(FIRST_KNOB + mixer.focus as Key)?;
    Ok(session)
}

fn knob_area(frame_size: Size, index: usize) -> termite::Rect {
    let row = termite::Rect::new(0, 1, frame_size.columns, 3);
    Layout::horizontal((0..3).map(|_| Constraint::Length(SLOT))).split(row)[index]
}

fn immediate(mixer: &mut Mixer) -> Result<(), termite::Error> {
    let mut terminal = ImmediateTerminal::live(THEME)?;
    loop {
        terminal.draw(|frame| draw(frame, mixer))?;
        let Some(ImmediateEvent::Input(input)) = terminal.next_event(Duration::from_millis(250))?
        else {
            continue;
        };
        match &input {
            InteractionInput::Key {
                key: KeySymbol::Character('q'),
                ..
            } => break,
            InteractionInput::Key {
                key: KeySymbol::Tab,
                phase: KeyPhase::Press,
                modifiers,
            } => {
                let count = mixer.knobs.len();
                mixer.focus = if modifiers.shift {
                    (mixer.focus + count - 1) % count
                } else {
                    (mixer.focus + 1) % count
                };
            }
            InteractionInput::Key { .. } => {
                let area = knob_area(terminal.size()?, mixer.focus);
                let outcome = mixer.knobs[mixer.focus].update(|knob| dispatch(knob, &input, area));
                if let Some(message) = outcome.messages.last() {
                    mixer.last = message.clone();
                }
            }
            InteractionInput::Pointer { .. } => {
                let size = terminal.size()?;
                for index in 0..mixer.knobs.len() {
                    let area = knob_area(size, index);
                    let outcome = mixer.knobs[index].update(|knob| dispatch(knob, &input, area));
                    if outcome.result == termite::widget_api::EventResult::Consumed {
                        mixer.focus = index;
                    }
                    if let Some(message) = outcome.messages.last() {
                        mixer.last = message.clone();
                    }
                }
            }
            _ => {}
        }
    }
    terminal.close()
}

fn retained(mixer: &mut Mixer) -> Result<(), termite::Error> {
    let mut session = Session::live(THEME)?;
    session.set_stylesheet(CSS)?;
    session.submit(retained_view(mixer))?;
    loop {
        session.draw()?;
        let Some(routed) = session.poll_interaction(Duration::from_millis(250))? else {
            continue;
        };
        if matches!(
            routed.input,
            InteractionInput::Key {
                key: KeySymbol::Character('q'),
                ..
            }
        ) || routed.outcome == Event::Quit
        {
            break;
        }
        while let Some(event) = session.poll_widget()? {
            if let WidgetOutcome::CustomMessage { message } = event.outcome {
                mixer.last = message;
            }
        }
        session.submit(retained_view(mixer))?;
    }
    session.close()
}

fn main() -> Result<(), termite::Error> {
    let mut mixer = Mixer::default();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--snapshot") {
        let mut terminal = ImmediateTerminal::headless(Size::new(30, 5), THEME)?;
        let frame = terminal.draw(|frame| draw(frame, &mixer))?;
        print!("{}", frame.snapshot_text());
        return Ok(());
    }
    if arguments.iter().any(|argument| argument == "--retained") {
        retained(&mut mixer)
    } else {
        immediate(&mut mixer)
    }
}
