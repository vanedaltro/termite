//! A multi-step form wizard, in immediate mode.
//!
//! The wizard signs a user up in three steps (account, plan, details) and
//! ends on a summary. Each step is validated when the user moves on;
//! errors appear under their fields and focus moves to the first one. The
//! user can go back at any time without losing what they typed.
//!
//! The structure is the one every cookbook starter uses:
//!
//! - [`App`] holds all state. [`App::update`] applies one event and
//!   [`App::draw`] paints the whole screen; neither touches the terminal,
//!   so tests drive them with a headless terminal.
//! - [`run`] is the event loop the binary uses.
//!
//! To adapt it, change [`App::new`] (the steps and fields) and
//! [`App::validate`] (the rules).

use std::time::Duration;

use termite::immediate::{
    Block, BorderType, CellStyle, Constraint, Frame, ImmediateEvent, ImmediateTerminal, Layout,
};
use termite::text::{active_profile, str_width};
use termite::{
    Color, Error, InteractionInput, KeyPhase, KeySymbol, Modifiers, PointerButton, PointerKind,
    Rect,
};

const ACCENT: Color = Color::Rgb(129, 184, 255);
const MUTED: Color = Color::Rgb(130, 152, 184);
const DONE: Color = Color::Rgb(103, 232, 192);
const ERROR: Color = Color::Rgb(240, 113, 120);
const FIELD_BG: Color = Color::Rgb(32, 44, 66);

/// What the loop does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

/// The value of one field and how it is edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Free text. `cursor` counts characters from the start.
    Text { value: String, cursor: usize },
    /// One of several options, changed with Left and Right.
    Choice {
        options: &'static [&'static str],
        selected: usize,
    },
    /// A check box, toggled with Space.
    Toggle(bool),
}

impl Input {
    fn text() -> Self {
        Input::Text {
            value: String::new(),
            cursor: 0,
        }
    }

    /// The value as the summary shows it.
    pub fn display(&self) -> String {
        match self {
            Input::Text { value, .. } => value.clone(),
            Input::Choice { options, selected } => options[*selected].to_owned(),
            Input::Toggle(on) => if *on { "yes" } else { "no" }.to_owned(),
        }
    }
}

/// One labelled field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
    pub input: Input,
    pub error: Option<String>,
}

impl Field {
    fn new(id: &'static str, label: &'static str, input: Input) -> Self {
        Self {
            id,
            label,
            input,
            error: None,
        }
    }
}

/// A page of the wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub title: &'static str,
    pub fields: Vec<Field>,
}

/// Where keyboard focus is on the current step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Field(usize),
    Back,
    Next,
}

/// The whole state of the wizard.
#[derive(Debug, Clone)]
pub struct App {
    pub steps: Vec<Step>,
    /// The current step; `steps.len()` is the summary.
    pub step: usize,
    pub focus: Focus,
    /// Set when the user confirmed the summary.
    pub submitted: bool,
    /// Where the Back and Next buttons were drawn, for pointer clicks.
    buttons: [Rect; 2],
}

pub const PLANS: &[&str] = &["Free", "Team", "Enterprise"];

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let steps = vec![
            Step {
                title: "Account",
                fields: vec![
                    Field::new("name", "Full name", Input::text()),
                    Field::new("email", "Email", Input::text()),
                ],
            },
            Step {
                title: "Plan",
                fields: vec![
                    Field::new(
                        "plan",
                        "Plan",
                        Input::Choice {
                            options: PLANS,
                            selected: 0,
                        },
                    ),
                    Field::new("seats", "Seats", Input::text()),
                ],
            },
            Step {
                title: "Details",
                fields: vec![
                    Field::new("company", "Company", Input::text()),
                    Field::new("newsletter", "Send me product news", Input::Toggle(false)),
                ],
            },
        ];
        Self {
            steps,
            step: 0,
            focus: Focus::Field(0),
            submitted: false,
            buttons: [Rect::default(); 2],
        }
    }

    /// The value of a field by id, as the summary shows it.
    pub fn value(&self, id: &str) -> String {
        self.steps
            .iter()
            .flat_map(|step| &step.fields)
            .find(|field| field.id == id)
            .map(|field| field.input.display())
            .unwrap_or_default()
    }

    fn on_summary(&self) -> bool {
        self.step == self.steps.len()
    }

    /// Check one field. Rules may read other fields: seats depend on the
    /// plan, and the company is required for paid plans.
    pub fn validate(&self, id: &str) -> Result<(), String> {
        let value = self.value(id);
        let value = value.trim();
        match id {
            "name" if value.is_empty() => Err("Enter your name".into()),
            "name" if value.chars().count() > 40 => Err("Use at most 40 characters".into()),
            "email" => {
                let (user, domain) = value.split_once('@').unwrap_or(("", ""));
                let valid = !user.is_empty()
                    && domain.contains('.')
                    && !domain.starts_with('.')
                    && !domain.ends_with('.')
                    && !domain.contains('@')
                    && !value.contains(' ');
                if valid {
                    Ok(())
                } else {
                    Err("Enter an address like ada@example.com".into())
                }
            }
            "seats" => match value.parse::<u32>() {
                Err(_) => Err("Enter a whole number".into()),
                Ok(0) => Err("At least one seat".into()),
                Ok(seats) if self.value("plan") == "Free" && seats > 1 => {
                    Err("The Free plan has one seat".into())
                }
                Ok(seats) if seats > 500 => Err("Contact us for more than 500 seats".into()),
                Ok(_) => Ok(()),
            },
            "company" if self.value("plan") != "Free" && value.is_empty() => {
                Err("Paid plans need a company name".into())
            }
            _ => Ok(()),
        }
    }

    /// Validate the current step; on failure focus the first invalid field.
    fn validate_step(&mut self) -> bool {
        let results: Vec<_> = self.steps[self.step]
            .fields
            .iter()
            .map(|field| self.validate(field.id).err())
            .collect();
        let first_error = results.iter().position(Option::is_some);
        for (field, error) in self.steps[self.step].fields.iter_mut().zip(results) {
            field.error = error;
        }
        if let Some(index) = first_error {
            self.focus = Focus::Field(index);
            return false;
        }
        true
    }

    fn next(&mut self) {
        if self.on_summary() {
            self.submitted = true;
            return;
        }
        if self.validate_step() {
            self.step += 1;
            self.focus = if self.on_summary() {
                Focus::Next
            } else {
                Focus::Field(0)
            };
        }
    }

    fn back(&mut self) {
        if self.step > 0 {
            self.step -= 1;
            self.focus = Focus::Field(0);
        }
    }

    /// The focus order on this step: every field, then Back and Next.
    fn focus_order(&self) -> Vec<Focus> {
        let fields = if self.on_summary() {
            0
        } else {
            self.steps[self.step].fields.len()
        };
        let mut order: Vec<Focus> = (0..fields).map(Focus::Field).collect();
        if self.step > 0 {
            order.push(Focus::Back);
        }
        order.push(Focus::Next);
        order
    }

    fn move_focus(&mut self, forward: bool) {
        let order = self.focus_order();
        let at = order.iter().position(|&f| f == self.focus).unwrap_or(0);
        let next = if forward {
            (at + 1) % order.len()
        } else {
            (at + order.len() - 1) % order.len()
        };
        self.focus = order[next];
    }

    /// Apply one event. `None` (a timed-out wait) changes nothing.
    pub fn update(&mut self, event: Option<ImmediateEvent>) -> Flow {
        match event {
            Some(ImmediateEvent::Input(InteractionInput::Key {
                key,
                phase,
                modifiers,
            })) if phase != KeyPhase::Release => self.key(key, modifiers),
            Some(ImmediateEvent::Input(InteractionInput::Paste { text })) => {
                for c in text.chars().filter(|c| !c.is_control()) {
                    self.edit(KeySymbol::Character(c));
                }
                Flow::Continue
            }
            Some(ImmediateEvent::Input(InteractionInput::Pointer {
                column,
                row,
                pointer: PointerKind::Down(PointerButton::Left),
                ..
            })) => {
                let (x, y) = (i32::from(column), i32::from(row));
                if self.step > 0 && self.buttons[0].contains(x, y) {
                    self.back();
                } else if self.buttons[1].contains(x, y) {
                    self.next();
                }
                Flow::Continue
            }
            _ => Flow::Continue,
        }
    }

    fn key(&mut self, key: KeySymbol, modifiers: Modifiers) -> Flow {
        if modifiers.control && key == KeySymbol::Character('c') {
            return Flow::Quit;
        }
        if self.submitted {
            // The confirmation screen: any key closes the app.
            return Flow::Quit;
        }
        match key {
            KeySymbol::Tab if modifiers.shift => self.move_focus(false),
            KeySymbol::Tab | KeySymbol::Down => self.move_focus(true),
            KeySymbol::Up => self.move_focus(false),
            KeySymbol::Escape => self.back(),
            KeySymbol::Enter => match self.focus {
                Focus::Back => self.back(),
                Focus::Field(_) | Focus::Next => self.next(),
            },
            KeySymbol::Character(' ') if matches!(self.focus, Focus::Back) => self.back(),
            KeySymbol::Character(' ') if matches!(self.focus, Focus::Next) => self.next(),
            key => self.edit(key),
        }
        Flow::Continue
    }

    /// Edit the focused field.
    fn edit(&mut self, key: KeySymbol) {
        let Focus::Field(index) = self.focus else {
            return;
        };
        if self.on_summary() {
            return;
        }
        let field = &mut self.steps[self.step].fields[index];
        let changed = match &mut field.input {
            Input::Text { value, cursor } => edit_text(value, cursor, key),
            Input::Choice { options, selected } => match key {
                KeySymbol::Left => {
                    *selected = (*selected + options.len() - 1) % options.len();
                    true
                }
                KeySymbol::Right | KeySymbol::Character(' ') => {
                    *selected = (*selected + 1) % options.len();
                    true
                }
                _ => false,
            },
            Input::Toggle(on) => match key {
                KeySymbol::Character(' ') => {
                    *on = !*on;
                    true
                }
                _ => false,
            },
        };
        // Editing a field clears its error until the next validation.
        if changed {
            field.error = None;
        }
    }

    /// Paint the whole screen.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let block = Block::new()
            .border(BorderType::Rounded)
            .border_style(CellStyle::new().fg(MUTED))
            .title_text("Create an account")
            .title_style(CellStyle::new().fg(ACCENT).bold())
            .padding(1, 0);
        let inner = block.inner(frame.area());
        frame.render_widget(&block, frame.area());
        let [progress, _, body, buttons, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        self.draw_progress(frame, progress);
        if self.submitted {
            self.draw_done(frame, body);
            return;
        }
        if self.on_summary() {
            self.draw_summary(frame, body);
        } else {
            self.draw_fields(frame, body);
        }
        self.draw_buttons(frame, buttons);
        let hint = "Tab next field  Enter continue  Esc back  Ctrl+C quit";
        frame
            .buffer_mut()
            .set_string(help.x, help.y, hint, CellStyle::new().fg(MUTED));
    }

    /// `● Account ─ ● Plan ─ ○ Details ─ ○ Summary`
    fn draw_progress(&self, frame: &mut Frame<'_>, area: Rect) {
        let buffer = frame.buffer_mut();
        let titles = self.steps.iter().map(|step| step.title).chain(["Summary"]);
        let mut x = area.x;
        for (index, title) in titles.enumerate() {
            if index > 0 {
                x = buffer.set_string(x, area.y, " ─ ", CellStyle::new().fg(MUTED));
            }
            let (mark, style) = if index < self.step || self.submitted {
                ("✓ ", CellStyle::new().fg(DONE))
            } else if index == self.step {
                ("● ", CellStyle::new().fg(ACCENT).bold())
            } else {
                ("○ ", CellStyle::new().fg(MUTED))
            };
            x = buffer.set_string(x, area.y, mark, style);
            x = buffer.set_string(x, area.y, title, style);
        }
    }

    fn draw_fields(&self, frame: &mut Frame<'_>, area: Rect) {
        let mut y = area.y;
        for (index, field) in self.steps[self.step].fields.iter().enumerate() {
            let focused = self.focus == Focus::Field(index);
            let buffer = frame.buffer_mut();
            let label_style = if focused {
                CellStyle::new().fg(ACCENT).bold()
            } else {
                CellStyle::new()
            };
            buffer.set_string(area.x, y, field.label, label_style);
            y += 1;
            let line = Rect::new(area.x, y, area.width.min(40), 1);
            let mut cursor = None;
            match &field.input {
                Input::Text { value, cursor: at } => {
                    buffer.set_style(line, CellStyle::new().bg(FIELD_BG));
                    buffer.set_string(line.x + 1, y, value, CellStyle::new());
                    let before: String = value.chars().take(*at).collect();
                    cursor = Some(line.x + 1 + str_width(&before, &active_profile()) as i32);
                }
                Input::Choice { options, selected } => {
                    let mut x = line.x;
                    for (option, name) in options.iter().enumerate() {
                        let mark = if option == *selected {
                            "(•) "
                        } else {
                            "( ) "
                        };
                        let style = if option == *selected {
                            CellStyle::new().bold()
                        } else {
                            CellStyle::new().fg(MUTED)
                        };
                        x = buffer.set_string(x, y, mark, style);
                        x = buffer.set_string(x, y, name, style) + 2;
                    }
                }
                Input::Toggle(on) => {
                    let mark = if *on { "[x] yes" } else { "[ ] no" };
                    buffer.set_string(line.x, y, mark, CellStyle::new());
                }
            }
            if focused && !matches!(field.input, Input::Text { .. }) {
                buffer.set_style(Rect::new(line.x, y, 1, 1), CellStyle::new().reversed());
            }
            y += 1;
            if let Some(error) = &field.error {
                buffer.set_string(area.x, y, &format!("✗ {error}"), CellStyle::new().fg(ERROR));
            }
            y += 2;
            if let (true, Some(x)) = (focused, cursor) {
                frame.set_cursor_position((x, y - 3));
            }
        }
    }

    fn draw_summary(&self, frame: &mut Frame<'_>, area: Rect) {
        let buffer = frame.buffer_mut();
        buffer.set_string(
            area.x,
            area.y,
            "Check your answers, then press Enter to create the account.",
            CellStyle::new(),
        );
        let fields = self.steps.iter().flat_map(|step| &step.fields);
        for (row, field) in fields.enumerate() {
            let y = area.y + 2 + row as i32;
            buffer.set_string(area.x, y, field.label, CellStyle::new().fg(MUTED));
            buffer.set_string(
                area.x + 22,
                y,
                &display_or_dash(&field.input),
                CellStyle::new().bold(),
            );
        }
    }

    fn draw_done(&self, frame: &mut Frame<'_>, area: Rect) {
        let buffer = frame.buffer_mut();
        let message = format!("✓ Welcome, {}! Your account is ready.", self.value("name"));
        buffer.set_string(
            area.x,
            area.y + 1,
            &message,
            CellStyle::new().fg(DONE).bold(),
        );
        buffer.set_string(
            area.x,
            area.y + 3,
            "Press any key to close.",
            CellStyle::new().fg(MUTED),
        );
    }

    fn draw_buttons(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let next = if self.on_summary() {
            "[ Create account ]"
        } else {
            "[ Next ]"
        };
        let buffer = frame.buffer_mut();
        let style = |focused: bool| {
            if focused {
                CellStyle::new().fg(ACCENT).bold().reversed()
            } else {
                CellStyle::new().fg(ACCENT)
            }
        };
        let mut x = area.x;
        self.buttons[0] = Rect::default();
        if self.step > 0 {
            let end = buffer.set_string(x, area.y, "[ Back ]", style(self.focus == Focus::Back));
            self.buttons[0] = Rect::new(x, area.y, (end - x) as u16, 1);
            x = end + 2;
        }
        let end = buffer.set_string(x, area.y, next, style(self.focus == Focus::Next));
        self.buttons[1] = Rect::new(x, area.y, (end - x) as u16, 1);
    }
}

/// A value for the summary, with a dash for an empty one.
fn display_or_dash(input: &Input) -> String {
    let value = input.display();
    if value.trim().is_empty() {
        "—".to_owned()
    } else {
        value
    }
}

/// Apply an editing key to a single-line text value. Returns whether the
/// value changed.
fn edit_text(value: &mut String, cursor: &mut usize, key: KeySymbol) -> bool {
    let length = value.chars().count();
    *cursor = (*cursor).min(length);
    let byte =
        |value: &str, at: usize| value.char_indices().nth(at).map_or(value.len(), |(i, _)| i);
    match key {
        KeySymbol::Character(c) if !c.is_control() => {
            value.insert(byte(value, *cursor), c);
            *cursor += 1;
            true
        }
        KeySymbol::Backspace if *cursor > 0 => {
            *cursor -= 1;
            value.remove(byte(value, *cursor));
            true
        }
        KeySymbol::Delete if *cursor < length => {
            value.remove(byte(value, *cursor));
            true
        }
        KeySymbol::Left => {
            *cursor = cursor.saturating_sub(1);
            false
        }
        KeySymbol::Right => {
            *cursor = (*cursor + 1).min(length);
            false
        }
        KeySymbol::Home => {
            *cursor = 0;
            false
        }
        KeySymbol::End => {
            *cursor = length;
            false
        }
        _ => false,
    }
}

/// The event loop: draw, wait for an event, apply it.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
pub fn run(terminal: &mut ImmediateTerminal, app: &mut App) -> Result<(), Error> {
    loop {
        terminal.draw(|frame| app.draw(frame))?;
        let event = terminal.next_event(Duration::from_secs(1))?;
        if app.update(event) == Flow::Quit {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_editing_moves_by_characters() {
        let (mut value, mut cursor) = (String::from("añb"), 3);
        edit_text(&mut value, &mut cursor, KeySymbol::Left);
        edit_text(&mut value, &mut cursor, KeySymbol::Backspace);
        assert_eq!((value.as_str(), cursor), ("ab", 1));
        edit_text(&mut value, &mut cursor, KeySymbol::Character('é'));
        assert_eq!((value.as_str(), cursor), ("aéb", 2));
    }

    #[test]
    fn email_rules() {
        let mut app = App::new();
        for (email, ok) in [
            ("ada@example.com", true),
            ("ada@example", false),
            ("@example.com", false),
            ("ada@@example.com", false),
            ("ada lovelace@example.com", false),
        ] {
            app.steps[0].fields[1].input = Input::Text {
                value: email.into(),
                cursor: 0,
            };
            assert_eq!(app.validate("email").is_ok(), ok, "{email}");
        }
    }
}
