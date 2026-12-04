//! A working calculator: large digits over a grid of styled buttons.
//!
//! Run with `cargo run -p termite --example calculator`. Use the mouse or the
//! keyboard (digits, `.`, `+ - * /`, `=` or Enter, `c`, `n` for +/-, `%`,
//! Backspace). Escape or `q` exits. `--svg` prints a fixed frame.

use std::time::Duration;
use termite::{
    BindingScope, Error, Event, Grid, GridItem, InputModes, KeyBinding, KeySymbol, Modifiers, Node,
    Session, Shortcut, Size, Theme, Track,
};

pub(crate) const CSS: &str = "
    #calculator { background: #0a1020; padding: 1 2; }
    #display { height: 7; background: #14233d; padding: 1 2; margin-bottom: 1; }
    #expression { height: 1; color: #8298b8; content-align: right middle; }
    #value { height: 3; margin-top: 1; color: #e6eefb; content-align: right middle; }
    #keys { height: 1fr; }
    button {
        width: 1fr; height: 3; content-align: center middle; bold: true;
        background: #1a2b48; color: #e6eefb;
        border-top: tall #24395e; border-bottom: tall #101b30;
    }
    button:hover { background: #20345a; }
    button:focus { background: #24406a; color: #67e8c0; }
    .function { background: #b7a4ff; color: #101b30; border-top: tall #d4c9ff; border-bottom: tall #7e6cc4; }
    .function:hover { background: #c4b5ff; }
    .function:focus { background: #c9bbff; color: #101b30; }
    .operator { background: #ffc978; color: #101b30; border-top: tall #ffe0a8; border-bottom: tall #c4924a; }
    .operator:hover { background: #ffd590; }
    .operator:focus { background: #ffdca0; color: #101b30; }
    .active { background: #67e8c0; color: #101b30; border-top: tall #a4f3dc; border-bottom: tall #3fae8e; }
";

const DISPLAY: u64 = 3;
const EXPRESSION: u64 = 4;
pub(crate) const QUIT: u64 = 100;

/// One calculator key: its label, its action and the keyboard keys that press it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Press {
    Digit(u8),
    Point,
    Operator(Op),
    Equals,
    Clear,
    Negate,
    Percent,
    Backspace,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Op {
    fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Subtract => "−",
            Op::Multiply => "×",
            Op::Divide => "÷",
        }
    }

    fn apply(self, left: f64, right: f64) -> f64 {
        match self {
            Op::Add => left + right,
            Op::Subtract => left - right,
            Op::Multiply => left * right,
            Op::Divide => left / right,
        }
    }
}

/// The button grid: label, press, column, row, column span and class.
const KEYS: [(&str, Press, u16, u16, u16, &str); 19] = [
    ("C", Press::Clear, 0, 0, 1, "function"),
    ("+/-", Press::Negate, 1, 0, 1, "function"),
    ("%", Press::Percent, 2, 0, 1, "function"),
    ("÷", Press::Operator(Op::Divide), 3, 0, 1, "operator"),
    ("7", Press::Digit(7), 0, 1, 1, "digit"),
    ("8", Press::Digit(8), 1, 1, 1, "digit"),
    ("9", Press::Digit(9), 2, 1, 1, "digit"),
    ("×", Press::Operator(Op::Multiply), 3, 1, 1, "operator"),
    ("4", Press::Digit(4), 0, 2, 1, "digit"),
    ("5", Press::Digit(5), 1, 2, 1, "digit"),
    ("6", Press::Digit(6), 2, 2, 1, "digit"),
    ("−", Press::Operator(Op::Subtract), 3, 2, 1, "operator"),
    ("1", Press::Digit(1), 0, 3, 1, "digit"),
    ("2", Press::Digit(2), 1, 3, 1, "digit"),
    ("3", Press::Digit(3), 2, 3, 1, "digit"),
    ("+", Press::Operator(Op::Add), 3, 3, 1, "operator"),
    ("0", Press::Digit(0), 0, 4, 2, "digit"),
    (".", Press::Point, 2, 4, 1, "digit"),
    ("=", Press::Equals, 3, 4, 1, "operator"),
];

/// Button keys and action ids are the index into `KEYS` plus this offset.
const BUTTON: u64 = 10;

/// Calculator state: the number being typed, the stored operand and the
/// pending operator.
#[derive(Default)]
struct Calculator {
    entry: String,
    stored: Option<f64>,
    pending: Option<Op>,
    /// Shown instead of `entry` after `=` or an operator.
    result: Option<f64>,
    /// The last completed calculation, such as `355 ÷ 113 =`.
    history: String,
    error: bool,
}

impl Calculator {
    fn value(&self) -> f64 {
        if self.entry.is_empty() {
            self.result.unwrap_or(0.0)
        } else {
            self.entry.parse().unwrap_or(0.0)
        }
    }

    fn display(&self) -> String {
        if self.error {
            "Error".into()
        } else if self.entry.is_empty() {
            format_number(self.result.unwrap_or(0.0))
        } else {
            self.entry.clone()
        }
    }

    fn expression(&self) -> String {
        match (self.stored, self.pending) {
            (Some(stored), Some(op)) => format!("{} {}", format_number(stored), op.symbol()),
            _ => self.history.clone(),
        }
    }

    fn press(&mut self, press: Press) {
        if self.error && press != Press::Clear {
            return;
        }
        match press {
            Press::Digit(digit) => {
                if self.entry.len() < 12 {
                    if self.entry == "0" {
                        self.entry.clear();
                    }
                    self.entry.push(char::from(b'0' + digit));
                }
            }
            Press::Point => {
                if self.entry.is_empty() {
                    self.entry.push('0');
                }
                if !self.entry.contains('.') {
                    self.entry.push('.');
                }
            }
            Press::Operator(op) => {
                if !self.entry.is_empty() || self.stored.is_none() {
                    self.settle();
                    self.stored = Some(self.result.unwrap_or(0.0));
                }
                self.pending = Some(op);
            }
            Press::Equals => {
                self.settle();
                self.stored = None;
                self.pending = None;
            }
            Press::Clear => *self = Self::default(),
            Press::Negate => {
                if self.entry.is_empty() {
                    self.result = Some(-self.value());
                } else if let Some(rest) = self.entry.strip_prefix('-') {
                    self.entry = rest.to_owned();
                } else {
                    self.entry.insert(0, '-');
                }
            }
            Press::Percent => {
                let value = self.value() / 100.0;
                self.entry = format_number(value);
            }
            Press::Backspace => {
                self.entry.pop();
                if self.entry == "-" {
                    self.entry.clear();
                }
            }
        }
    }

    /// Apply the pending operator to the stored operand and the entry.
    fn settle(&mut self) {
        let value = self.value();
        let result = match (self.stored, self.pending) {
            (Some(stored), Some(op)) => {
                self.history = format!(
                    "{} {} {} =",
                    format_number(stored),
                    op.symbol(),
                    format_number(value)
                );
                op.apply(stored, value)
            }
            _ => value,
        };
        self.entry.clear();
        if result.is_finite() {
            self.result = Some(result);
        } else {
            self.error = true;
        }
    }
}

/// Show up to twelve significant digits without trailing zeros.
fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let digits = value.abs().log10().floor() as i32 + 1;
    if !(-6..=12).contains(&digits) {
        return format!("{value:.6e}");
    }
    let decimals = (12 - digits.max(1)).max(0) as usize;
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn view(calculator: &Calculator, active: Option<Op>) -> Node {
    let display = Node::column(
        2,
        vec![
            Node::label(EXPRESSION, calculator.expression()).identified("expression"),
            Node::formatted_digits(DISPLAY, calculator.display()).identified("value"),
        ],
    )
    .identified("display");
    let children = KEYS
        .iter()
        .enumerate()
        .map(|(index, (label, press, column, row, span, class))| {
            let id = BUTTON + index as u64;
            let mut button = Node::button(id, *label, id).class(*class);
            if matches!(press, Press::Operator(op) if Some(*op) == active) {
                button = button.class("active");
            }
            GridItem {
                column: *column,
                row: *row,
                column_span: *span,
                row_span: 1,
                node: button,
            }
        })
        .collect();
    let keys = Node::grid(
        5,
        Grid {
            columns: vec![Track::Fraction(1); 4],
            rows: vec![Track::Cells(3); 5],
            column_gap: 2,
            row_gap: 1,
            children,
        },
    )
    .identified("keys");
    Node::column(1, vec![display, keys]).identified("calculator")
}

fn bind(session: &mut Session, key: KeySymbol, action: u64, label: &str) -> Result<(), Error> {
    session.bind_key(
        BindingScope::Global,
        KeyBinding {
            shortcut: Shortcut {
                key,
                modifiers: Modifiers::default(),
            },
            action,
            label: label.into(),
            priority: 0,
            repeat: false,
            id: None,
        },
    )
}

/// Keyboard keys for each press, in addition to the buttons themselves.
fn bindings(session: &mut Session) -> Result<(), Error> {
    bind(session, KeySymbol::Escape, QUIT, "Exit")?;
    bind(session, KeySymbol::Character('q'), QUIT, "Exit")?;
    for (index, (label, press, ..)) in KEYS.iter().enumerate() {
        let action = BUTTON + index as u64;
        let keys: &[char] = match press {
            Press::Digit(digit) => &[char::from(b'0' + digit)][..],
            Press::Point => &['.', ','],
            Press::Operator(Op::Add) => &['+'],
            Press::Operator(Op::Subtract) => &['-'],
            Press::Operator(Op::Multiply) => &['*', 'x'],
            Press::Operator(Op::Divide) => &['/'],
            Press::Equals => &['='],
            Press::Clear => &['c'],
            Press::Negate => &['n'],
            Press::Percent => &['%'],
            Press::Backspace => &[],
        };
        for key in keys {
            bind(session, KeySymbol::Character(*key), action, label)?;
        }
    }
    // Enter always means `=`, even while a button has focus.
    bind(session, KeySymbol::Enter, ENTER, "=")?;
    bind(session, KeySymbol::Backspace, DELETE, "Delete")
}

/// Actions for the keys that have no button of their own.
const DELETE: u64 = 90;
const ENTER: u64 = 91;

fn press_for(action: u64) -> Option<Press> {
    match action {
        DELETE => Some(Press::Backspace),
        ENTER => Some(Press::Equals),
        _ => KEYS
            .get(usize::try_from(action.checked_sub(BUTTON)?).ok()?)
            .map(|key| key.1),
    }
}

/// The calculator and the operator waiting for its second operand, which
/// stays highlighted. The browser demo drives the same app.
#[derive(Default)]
pub(crate) struct App {
    calculator: Calculator,
    active: Option<Op>,
}

impl App {
    /// Show the calculator in `session` with its keyboard bindings.
    pub(crate) fn mount(&self, session: &mut Session) -> Result<(), Error> {
        session.set_stylesheet(CSS)?;
        session.submit(view(&self.calculator, self.active))?;
        bindings(session)?;
        session.focus(BUTTON + 18)
    }

    /// Apply one action; actions that press no calculator key are ignored.
    pub(crate) fn act(&mut self, session: &mut Session, action: u64) -> Result<(), Error> {
        if handle(&mut self.calculator, &mut self.active, action) {
            session.submit(view(&self.calculator, self.active))?;
        }
        Ok(())
    }
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(78, 29), Theme::default())?
    } else {
        Session::live_with_input(
            Theme::default(),
            InputModes {
                mouse: true,
                ..InputModes::default()
            },
        )?
    };
    let mut app = App::default();
    if svg {
        // 355 / 113 is a close approximation of pi.
        for press in [3, 5, 5].map(Press::Digit) {
            app.calculator.press(press);
        }
        app.calculator.press(Press::Operator(Op::Divide));
        for press in [1, 1, 3].map(Press::Digit) {
            app.calculator.press(press);
        }
        app.calculator.press(Press::Equals);
    }
    app.mount(&mut session)?;
    loop {
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        match session
            .poll_interaction(Duration::from_millis(50))?
            .map(|event| event.outcome)
        {
            Some(Event::Quit | Event::Action(QUIT)) => break,
            Some(Event::Action(action)) => app.act(&mut session, action)?,
            _ => continue,
        }
    }
    session.close()
}

/// Apply one button or key action. Returns false when the action is not a key.
fn handle(calculator: &mut Calculator, active: &mut Option<Op>, action: u64) -> bool {
    let Some(press) = press_for(action) else {
        return false;
    };
    calculator.press(press);
    *active = match press {
        Press::Operator(op) => Some(op),
        Press::Digit(_) | Press::Point | Press::Backspace => *active,
        _ => None,
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use termite::{RoutedInput, assert_snapshot, testing::Pilot};

    /// The calculator in a headless pilot, fed the same way as `main`.
    struct App {
        pilot: Pilot,
        calculator: Calculator,
        active: Option<Op>,
    }

    impl App {
        fn new() -> Result<Self, Error> {
            let mut pilot = Pilot::new(78, 29)?;
            pilot.set_stylesheet(CSS)?;
            let calculator = Calculator::default();
            pilot.submit(view(&calculator, None))?;
            bindings(&mut pilot)?;
            pilot.focus(BUTTON + 18)?;
            Ok(Self {
                pilot,
                calculator,
                active: None,
            })
        }

        fn apply(&mut self, routed: impl IntoIterator<Item = RoutedInput>) -> Result<(), Error> {
            for routed in routed {
                if let Event::Action(action) = routed.outcome
                    && handle(&mut self.calculator, &mut self.active, action)
                {
                    self.pilot.submit(view(&self.calculator, self.active))?;
                }
            }
            Ok(())
        }

        fn click(&mut self, label: &str) -> Result<(), Error> {
            let index = KEYS.iter().position(|key| key.0 == label).expect("a key");
            let routed = self.pilot.click_key(BUTTON + index as u64)?;
            self.apply(routed)
        }

        fn type_keys(&mut self, text: &str) -> Result<(), Error> {
            let routed = self.pilot.type_text(text)?;
            self.apply(routed)
        }
    }

    #[test]
    fn typed_keys_divide_355_by_113() -> Result<(), Error> {
        let mut app = App::new()?;
        app.type_keys("355/113=")?;
        assert_eq!(app.calculator.display(), "3.14159292035");
        assert_snapshot!(app.pilot, "calculator_typed_division");
        Ok(())
    }

    #[test]
    fn clicked_buttons_highlight_the_pending_operator() -> Result<(), Error> {
        let mut app = App::new()?;
        for label in ["7", "×", "6"] {
            app.click(label)?;
        }
        assert_eq!(app.active, Some(Op::Multiply));
        assert_snapshot!(app.pilot, "calculator_pending_multiply");
        app.click("=")?;
        assert_eq!(app.calculator.display(), "42");
        assert_eq!(app.active, None);
        Ok(())
    }
}
