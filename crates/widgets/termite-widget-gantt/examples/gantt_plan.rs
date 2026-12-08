//! A release plan drawn with the `termite-widget-gantt` crate, in immediate
//! mode (the default) or as a retained view (`--retained`).
//!
//! ```sh
//! cargo run -p termite-widget-gantt --example gantt_plan
//! cargo run -p termite-widget-gantt --example gantt_plan -- --retained
//! cargo run -p termite-widget-gantt --example gantt_plan -- --snapshot
//! ```
//!
//! Up and Down select a task, `+` advances its progress, q quits. Both
//! modes draw identical frames (see this crate's tests).

use std::time::Duration;

use termite::immediate::{Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout};
use termite::widget_api::{CustomWidget, RenderContext, WidgetHandle, dispatch};
use termite::{Event, InteractionInput, Key, KeySymbol, Node, Session, Size, Theme, WidgetOutcome};
use termite_widget_gantt::{Gantt, Task};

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

const ROOT: Key = 1;
const TITLE: Key = 2;
const CHART: Key = 3;
const STATUS: Key = 4;

/// The plan's state, shared by both modes.
pub struct Plan {
    pub chart: WidgetHandle<Gantt>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            chart: WidgetHandle::new(Gantt::new([
                Task::new("Contract", 0, 6).progress(100),
                Task::new("Scene node", 3, 10).progress(80),
                Task::new("Template", 8, 14).progress(40),
                Task::new("Knob & Gantt", 10, 18).progress(25),
                Task::new("Docs", 15, 21),
                Task::new("Release", 21, 23),
            ])),
        }
    }
}

impl Plan {
    fn rows(&self) -> u16 {
        self.chart.read(|chart| chart.tasks().len() as u16 + 1)
    }

    fn status(&self) -> String {
        self.chart
            .read(|chart| match chart.tasks().get(chart.selected()) {
                Some(task) => format!(
                    "{}: days {}–{}, {}% done",
                    task.name, task.start, task.end, task.progress
                ),
                None => "no tasks".to_owned(),
            })
    }

    /// Advance the selected task by a quarter.
    pub fn advance(&self) {
        self.chart.update(|chart| {
            let row = chart.selected();
            let progress = chart.tasks()[row].progress;
            chart.set_progress(row, progress.saturating_add(25));
        });
    }
}

fn areas(plan: &Plan, area: termite::Rect) -> [termite::Rect; 3] {
    Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(plan.rows()),
        Constraint::Length(1),
    ])
    .areas(area)
}

/// Draw the plan into an immediate-mode frame, with the chart focused as
/// the retained view focuses its only focusable widget.
pub fn draw(frame: &mut Frame<'_>, plan: &Plan) {
    let [title, chart, status] = areas(plan, frame.area());
    frame.render_widget("Release plan", title);
    plan.chart.read(|gantt| {
        let context = RenderContext::new(frame.theme()).with_focus(gantt.focusable());
        frame.render_custom_with(gantt, chart, &context);
    });
    frame.render_widget(plan.status().as_str(), status);
}

/// The same screen as a retained view.
pub fn retained_view(plan: &Plan) -> Node {
    Node::column(
        ROOT,
        vec![
            Node::label(TITLE, "Release plan"),
            Node::custom_widget(CHART, &plan.chart),
            Node::label(STATUS, plan.status()),
        ],
    )
}

fn quit(input: &InteractionInput) -> bool {
    matches!(
        input,
        InteractionInput::Key {
            key: KeySymbol::Character('q'),
            ..
        }
    )
}

fn plus(input: &InteractionInput) -> bool {
    matches!(
        input,
        InteractionInput::Key {
            key: KeySymbol::Character('+'),
            ..
        }
    )
}

fn immediate(plan: &Plan) -> Result<(), termite::Error> {
    let mut terminal = ImmediateTerminal::live(THEME)?;
    loop {
        terminal.draw(|frame| draw(frame, plan))?;
        let Some(ImmediateEvent::Input(input)) = terminal.next_event(Duration::from_millis(250))?
        else {
            continue;
        };
        if quit(&input) {
            break;
        }
        if plus(&input) {
            plan.advance();
            continue;
        }
        let size = terminal.size()?;
        let [_, chart, _] = areas(plan, termite::Rect::new(0, 0, size.columns, size.rows));
        plan.chart.update(|gantt| dispatch(gantt, &input, chart));
    }
    terminal.close()
}

fn retained(plan: &Plan) -> Result<(), termite::Error> {
    let mut session = Session::live(THEME)?;
    session.submit(retained_view(plan))?;
    loop {
        session.draw()?;
        let Some(routed) = session.poll_interaction(Duration::from_millis(250))? else {
            continue;
        };
        if quit(&routed.input) || routed.outcome == Event::Quit {
            break;
        }
        if plus(&routed.input) {
            plan.advance();
        }
        while let Some(event) = session.poll_widget()? {
            if let WidgetOutcome::CustomMessage { .. } = event.outcome {
                // The status line reads the selection from the handle.
            }
        }
        session.submit(retained_view(plan))?;
    }
    session.close()
}

fn main() -> Result<(), termite::Error> {
    let plan = Plan::default();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--snapshot") {
        let mut terminal = ImmediateTerminal::headless(Size::new(48, 9), THEME)?;
        let frame = terminal.draw(|frame| draw(frame, &plan))?;
        print!("{}", frame.snapshot_text());
        return Ok(());
    }
    if arguments.iter().any(|argument| argument == "--retained") {
        retained(&plan)
    } else {
        immediate(&plan)
    }
}
