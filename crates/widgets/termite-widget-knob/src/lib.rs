//! A rotary gauge for Termite: an arc of eleven segments around a value.
//!
//! ```text
//! ┏━━───╮
//! ┃ 42  │
//! ┗ VOL ╯
//! ```
//!
//! The arc fills clockwise from the bottom-left corner as the value rises.
//! It is a [`CustomWidget`], so the same value draws in an immediate-mode
//! frame ([`Frame::render_custom`](termite::immediate::Frame::render_custom))
//! and mounts in a retained view
//! ([`Node::custom_widget`](termite::Node::custom_widget)).
//!
//! Keys while focused: Up, Right and `+` step up; Down, Left and `-` step
//! down; Home and End jump to the ends. The mouse wheel steps, and a press
//! or drag on the top row sets the value from its column. Every change
//! emits `changed:<value>`.
//!
//! Stylesheet parts (`knob > .knob--<part>`): `track` (the unfilled arc),
//! `fill` (the filled arc), `value` and `label`. A focused knob shows its
//! value reversed.

use termite::immediate::{Buffer, CellStyle};
use termite::widget_api::{
    Accessibility, CustomWidget, EventContext, EventResult, Measure, RenderContext, Role,
    WidgetInput,
};
use termite::{Color, KeySymbol, PointerButton, PointerKind, Rect, Size};

/// The knob's size in cells: it never stretches.
pub const SIZE: Size = Size::new(7, 3);

/// The arc's cells, clockwise from the bottom-left corner.
const ARC: [(u16, u16); 11] = [
    (0, 2),
    (0, 1),
    (0, 0),
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (6, 1),
    (6, 2),
];

/// A rotary gauge between `min` and `max`.
#[derive(Debug, Clone, PartialEq)]
pub struct Knob {
    label: String,
    value: i32,
    min: i32,
    max: i32,
    step: i32,
}

impl Knob {
    /// A knob from 0 to 100 in steps of 1.
    pub fn new(label: impl Into<String>, value: i32) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(0, 100),
            min: 0,
            max: 100,
            step: 1,
        }
    }

    /// Change the range; the value is clamped into it.
    pub fn range(mut self, min: i32, max: i32) -> Self {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        self.min = min;
        self.max = max;
        self.value = self.value.clamp(min, max);
        self
    }

    /// The amount one key press or wheel notch changes the value.
    pub fn step(mut self, step: i32) -> Self {
        self.step = step.max(1);
        self
    }

    pub fn value(&self) -> i32 {
        self.value
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Set the value, clamped into the range. Returns whether it changed.
    pub fn set_value(&mut self, value: i32) -> bool {
        let value = value.clamp(self.min, self.max);
        std::mem::replace(&mut self.value, value) != value
    }

    /// How many of the arc's segments the value fills.
    pub fn filled_segments(&self) -> usize {
        let span = i64::from(self.max) - i64::from(self.min);
        if span == 0 {
            return ARC.len();
        }
        let offset = i64::from(self.value) - i64::from(self.min);
        ((offset * ARC.len() as i64 + span / 2) / span) as usize
    }

    fn glyph(position: (u16, u16), filled: bool) -> &'static str {
        match (position, filled) {
            ((0, 0), true) => "┏",
            ((0, 0), false) => "╭",
            ((6, 0), true) => "┓",
            ((6, 0), false) => "╮",
            ((0, 2), true) => "┗",
            ((0, 2), false) => "╰",
            ((6, 2), true) => "┛",
            ((6, 2), false) => "╯",
            ((_, 0), true) => "━",
            ((_, 0), false) => "─",
            (_, true) => "┃",
            (_, false) => "│",
        }
    }

    fn change(&mut self, value: i32, context: &mut EventContext) -> EventResult {
        if self.set_value(value) {
            context.emit(format!("changed:{}", self.value));
        }
        EventResult::Consumed
    }
}

/// Center `text` in `width` cells, cutting it when it is longer.
fn centered(text: &str, width: usize) -> String {
    let text: String = text.chars().take(width).collect();
    let count = text.chars().count();
    let left = (width - count) / 2;
    format!(
        "{}{text}{}",
        " ".repeat(left),
        " ".repeat(width - count - left)
    )
}

impl CustomWidget for Knob {
    fn type_name(&self) -> &str {
        "knob"
    }

    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
        let accent = Color::Rgb(255, 176, 0);
        let track = CellStyle::new()
            .fg(Color::Rgb(88, 88, 96))
            .patch(context.part("track"));
        let fill = CellStyle::new().fg(accent).patch(context.part("fill"));
        let filled = self.filled_segments();
        for (index, &(x, y)) in ARC.iter().enumerate() {
            if x >= area.width || y >= area.height {
                continue;
            }
            let lit = index < filled;
            buffer.set_string(
                area.x + i32::from(x),
                area.y + i32::from(y),
                Self::glyph((x, y), lit),
                if lit { fill } else { track },
            );
        }
        let mut value = CellStyle::new().bold().patch(context.part("value"));
        if context.focused() {
            value = value.reversed();
        }
        buffer.set_string(
            area.x + 1,
            area.y + 1,
            &centered(&self.value.to_string(), 5),
            value,
        );
        let label = CellStyle::new().dim().patch(context.part("label"));
        buffer.set_string(
            area.x + 1,
            area.y + 2,
            &centered(&self.label, 5),
            label,
        );
    }

    fn measure(&self, _available: Size) -> Measure {
        Measure::fixed(SIZE)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        let step = self.step;
        match event {
            WidgetInput::Key { key, .. } => match key {
                KeySymbol::Up | KeySymbol::Right | KeySymbol::Character('+') => {
                    self.change(self.value.saturating_add(step), context)
                }
                KeySymbol::Down | KeySymbol::Left | KeySymbol::Character('-') => {
                    self.change(self.value.saturating_sub(step), context)
                }
                KeySymbol::Home => self.change(self.min, context),
                KeySymbol::End => self.change(self.max, context),
                _ => EventResult::Ignored,
            },
            WidgetInput::Pointer { kind, column, row, .. } => match kind {
                PointerKind::Wheel { y, .. } if *y < 0 => {
                    self.change(self.value.saturating_add(step), context)
                }
                PointerKind::Wheel { y, .. } if *y > 0 => {
                    self.change(self.value.saturating_sub(step), context)
                }
                PointerKind::Down(PointerButton::Left) | PointerKind::Drag(PointerButton::Left)
                    if *row == 0 =>
                {
                    // The top row spans the range left to right.
                    let width = i64::from(SIZE.columns - 1);
                    let column = i64::from((*column).min(SIZE.columns - 1));
                    let span = i64::from(self.max) - i64::from(self.min);
                    let value = i64::from(self.min) + (span * column + width / 2) / width;
                    self.change(value as i32, context)
                }
                PointerKind::Down(PointerButton::Left) => EventResult::Consumed,
                _ => EventResult::Ignored,
            },
            _ => EventResult::Ignored,
        }
    }

    fn parts(&self) -> &[&str] {
        &["track", "fill", "value", "label"]
    }

    fn classes(&self) -> Vec<String> {
        if self.value == self.max {
            vec!["-max".to_owned()]
        } else if self.value == self.min {
            vec!["-min".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn accessibility(&self) -> Accessibility {
        Accessibility::new(Role::Slider)
            .label(self.label.clone())
            .value(self.value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use termite::widget_api::{PartStyles, dispatch_input, testing};
    use termite::{Modifiers, Theme};

    fn key(key: KeySymbol) -> WidgetInput {
        WidgetInput::Key {
            key,
            modifiers: Modifiers::default(),
            repeat: false,
        }
    }

    #[test]
    fn the_arc_fills_with_the_value() {
        assert_eq!(Knob::new("a", 0).filled_segments(), 0);
        assert_eq!(Knob::new("a", 50).filled_segments(), 6);
        assert_eq!(Knob::new("a", 100).filled_segments(), 11);
        let buffer = testing::render_buffer(
            &Knob::new("VOL", 42),
            SIZE,
            &RenderContext::new(Theme::default()),
        );
        assert_eq!(buffer.lines(), ["┏━━───╮", "┃ 42  │", "┗ VOL ╯"]);
    }

    #[test]
    fn keys_and_the_wheel_step_within_the_range() {
        let mut knob = Knob::new("a", 98).step(2);
        let up = dispatch_input(&mut knob, &key(KeySymbol::Up), SIZE);
        assert_eq!(up.messages, ["changed:100"]);
        let again = dispatch_input(&mut knob, &key(KeySymbol::Up), SIZE);
        assert_eq!(again.result, EventResult::Consumed);
        assert!(again.messages.is_empty(), "no change at the maximum");
        dispatch_input(&mut knob, &key(KeySymbol::Home), SIZE);
        assert_eq!(knob.value(), 0);
        let wheel = WidgetInput::Pointer {
            column: 3,
            row: 1,
            kind: PointerKind::Wheel { x: 0, y: -1 },
            modifiers: Modifiers::default(),
        };
        dispatch_input(&mut knob, &wheel, SIZE);
        assert_eq!(knob.value(), 2);
        let ignored = dispatch_input(&mut knob, &key(KeySymbol::Character('x')), SIZE);
        assert_eq!(ignored.result, EventResult::Ignored);
    }

    #[test]
    fn a_press_on_the_top_row_sets_the_value_from_its_column() {
        let mut knob = Knob::new("a", 0);
        let press = |column| WidgetInput::Pointer {
            column,
            row: 0,
            kind: PointerKind::Down(PointerButton::Left),
            modifiers: Modifiers::default(),
        };
        dispatch_input(&mut knob, &press(3), SIZE);
        assert_eq!(knob.value(), 50);
        dispatch_input(&mut knob, &press(6), SIZE);
        assert_eq!(knob.value(), 100);
        assert_eq!(knob.classes(), ["-max"]);
    }

    #[test]
    fn parts_restyle_the_arc() {
        let parts = PartStyles::new().with("fill", CellStyle::new().fg(Color::Rgb(1, 2, 3)));
        let context = RenderContext::new(Theme::default()).with_parts(&parts);
        let buffer = testing::render_buffer(&Knob::new("a", 100), SIZE, &context);
        assert_eq!(
            buffer.cell(0, 0).unwrap().style.foreground,
            Color::Rgb(1, 2, 3)
        );
    }
}
