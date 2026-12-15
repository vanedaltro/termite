//! A {{widget_name}} widget for [Termite](https://github.com/vanedaltro/termite).
//!
//! The widget implements Termite's third-party widget contract,
//! `termite::widget_api::CustomWidget`, so one value works in both modes:
//!
//! - immediate mode: `frame.render_custom(&widget, area)`;
//! - a retained view: `Node::custom_widget(key, &WidgetHandle::new(widget))`.
//!
//! The sample is an on/off switch: Enter, Space or a click toggles it and
//! emits `toggled:on` or `toggled:off`. Replace it with your widget.

use termite::accessibility::Role;
use termite::immediate::{Buffer, CellStyle};
use termite::widget_api::{
    Accessibility, CustomWidget, EventContext, EventResult, Measure, RenderContext, WidgetInput,
};
use termite::{Color, KeySymbol, PointerButton, PointerKind, Rect, Size};

/// The stylesheet type name: `{{widget_name}} { ... }` and
/// `{{widget_name}} > .{{widget_name}}--on { ... }` style it.
pub const TYPE_NAME: &str = "{{widget_name}}";

/// An on/off switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct {{widget_name | pascal_case}} {
    label: String,
    on: bool,
}

impl {{widget_name | pascal_case}} {
    pub fn new(label: impl Into<String>, on: bool) -> Self {
        Self {
            label: label.into(),
            on,
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    fn toggle(&mut self, context: &mut EventContext) -> EventResult {
        self.on = !self.on;
        context.emit(if self.on { "toggled:on" } else { "toggled:off" });
        EventResult::Consumed
    }
}

impl CustomWidget for {{widget_name | pascal_case}} {
    fn type_name(&self) -> &str {
        TYPE_NAME
    }

    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
        // Each part has a default that the stylesheet (retained mode) or a
        // PartStyles map (immediate mode) can override.
        let (text, part, color) = if self.on {
            ("[ ON  ]", "on", Color::Rgb(152, 195, 121))
        } else {
            ("[ OFF ]", "off", Color::Rgb(224, 108, 117))
        };
        let mut style = CellStyle::new().fg(color).bold().patch(context.part(part));
        if context.focused() {
            style = style.reversed();
        }
        let x = buffer.set_string(area.x, area.y, text, style);
        let label = CellStyle::new().patch(context.part("label"));
        buffer.set_string(x + 1, area.y, &self.label, label);
    }

    fn measure(&self, _available: Size) -> Measure {
        let columns = 8 + self.label.chars().count() as u16;
        Measure::new(Size::new(7, 1), Size::new(columns, 1))
    }

    fn focusable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        match event {
            WidgetInput::Key {
                key: KeySymbol::Enter | KeySymbol::Character(' '),
                ..
            } => self.toggle(context),
            WidgetInput::Pointer {
                kind: PointerKind::Down(PointerButton::Left),
                ..
            } => self.toggle(context),
            _ => EventResult::Ignored,
        }
    }

    fn parts(&self) -> &[&str] {
        &["on", "off", "label"]
    }

    fn classes(&self) -> Vec<String> {
        vec![if self.on { "-on" } else { "-off" }.to_owned()]
    }

    fn accessibility(&self) -> Accessibility {
        Accessibility::new(Role::Button)
            .label(self.label.clone())
            .value(if self.on { "on" } else { "off" })
    }
}
