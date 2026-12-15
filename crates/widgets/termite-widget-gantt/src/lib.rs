//! A timeline (Gantt) chart for Termite: one row per task, bars scaled to
//! the width, and a day axis.
//!
//! ```text
//! Design  ████████
//! Build       ▓▓▓▓▓▓▓▓░░░░
//! Ship                  ██
//!         0         10
//! ```
//!
//! It is a [`CustomWidget`], so the same value draws in an immediate-mode
//! frame and mounts in a retained view. While focused, Up and Down (or
//! `k` and `j`) move the selected row and Enter activates it; a press on a
//! row selects it. Changes emit `selected:<row>` and `activated:<row>`.
//!
//! Stylesheet parts (`gantt > .gantt--<part>`): `label`, `bar` (planned
//! work), `done` (the completed share of a bar), `selected` (the selected
//! row's label) and `axis`.

use termite::accessibility::Role;
use termite::immediate::{Buffer, CellStyle};
use termite::widget_api::{
    Accessibility, CustomWidget, EventContext, EventResult, Measure, RenderContext, WidgetInput,
};
use termite::{Color, KeySymbol, PointerButton, PointerKind, Rect, Size};

/// The widest task label column, in cells.
pub const MAX_LABEL: usize = 12;

/// The number of columns the bars want when nothing else sizes the chart.
pub const PREFERRED_BARS: u16 = 32;

/// One row of the chart: a task from `start` to `end` (in days), with
/// `progress` percent done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub start: u32,
    pub end: u32,
    pub progress: u8,
}

impl Task {
    pub fn new(name: impl Into<String>, start: u32, end: u32) -> Self {
        Self {
            name: name.into(),
            start: start.min(end),
            end: end.max(start),
            progress: 0,
        }
    }

    /// The share done, from 0 to 100 percent.
    pub fn progress(mut self, percent: u8) -> Self {
        self.progress = percent.min(100);
        self
    }
}

/// A timeline of tasks with a selected row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gantt {
    tasks: Vec<Task>,
    selected: usize,
}

impl Gantt {
    pub fn new(tasks: impl IntoIterator<Item = Task>) -> Self {
        Self {
            tasks: tasks.into_iter().collect(),
            selected: 0,
        }
    }

    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Select a row, clamped to the tasks. Returns whether it changed.
    pub fn select(&mut self, row: usize) -> bool {
        let row = row.min(self.tasks.len().saturating_sub(1));
        std::mem::replace(&mut self.selected, row) != row
    }

    /// Replace a task's progress.
    pub fn set_progress(&mut self, row: usize, percent: u8) {
        if let Some(task) = self.tasks.get_mut(row) {
            task.progress = percent.min(100);
        }
    }

    fn label_width(&self) -> u16 {
        self.tasks
            .iter()
            .map(|task| task.name.chars().count())
            .max()
            .unwrap_or(0)
            .min(MAX_LABEL) as u16
    }

    /// The first and last day the chart covers.
    pub fn span(&self) -> (u32, u32) {
        let start = self.tasks.iter().map(|task| task.start).min().unwrap_or(0);
        let end = self.tasks.iter().map(|task| task.end).max().unwrap_or(0);
        (start, end.max(start + 1))
    }

    fn column(day: u32, (start, end): (u32, u32), width: u16) -> u16 {
        let offset = u64::from(day - start);
        let length = u64::from(end - start);
        ((offset * u64::from(width) + length / 2) / length) as u16
    }

    fn change(&mut self, row: usize, context: &mut EventContext) -> EventResult {
        if self.select(row) {
            context.emit(format!("selected:{}", self.selected));
        }
        EventResult::Consumed
    }
}

impl CustomWidget for Gantt {
    fn type_name(&self) -> &str {
        "gantt"
    }

    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
        let label_width = self.label_width();
        let bars_x = area.x + i32::from(label_width) + 1;
        let bars_width = area.width.saturating_sub(label_width + 1);
        let span = self.span();
        let label = CellStyle::new().patch(context.part("label"));
        let mut selected = CellStyle::new().bold().patch(context.part("selected"));
        if context.focused() {
            selected = selected.reversed();
        }
        let bar = CellStyle::new()
            .fg(Color::Rgb(97, 175, 239))
            .patch(context.part("bar"));
        let done = CellStyle::new()
            .fg(Color::Rgb(152, 195, 121))
            .patch(context.part("done"));
        let rows = usize::from(area.height.saturating_sub(1));
        for (row, task) in self.tasks.iter().enumerate().take(rows) {
            let y = area.y + row as i32;
            let name: String = task.name.chars().take(usize::from(label_width)).collect();
            let style = if row == self.selected {
                selected
            } else {
                label
            };
            buffer.set_string(area.x, y, &name, style);
            if bars_width == 0 {
                continue;
            }
            let from = Self::column(task.start, span, bars_width);
            let to = Self::column(task.end, span, bars_width).max(from + 1);
            let length = to - from;
            let finished = (u32::from(length) * u32::from(task.progress) / 100) as u16;
            for column in from..to.min(bars_width) {
                let finished_cell = column - from < finished;
                buffer.set_string(
                    bars_x + i32::from(column),
                    y,
                    if finished_cell { "█" } else { "▒" },
                    if finished_cell { done } else { bar },
                );
            }
        }
        // The day axis: the first day and a tick every ten columns.
        if area.height > 0 && bars_width > 0 {
            let axis = CellStyle::new().dim().patch(context.part("axis"));
            let y = area.y + i32::from(area.height) - 1;
            let mut column = 0;
            while column < bars_width {
                let day = span.0 + (u32::from(column) * (span.1 - span.0)) / u32::from(bars_width);
                let text = day.to_string();
                if column + text.len() as u16 > bars_width {
                    break;
                }
                buffer.set_string(bars_x + i32::from(column), y, &text, axis);
                column += 10;
            }
        }
    }

    fn measure(&self, available: Size) -> Measure {
        let rows = self.tasks.len() as u16 + 1;
        let columns = self.label_width() + 1 + PREFERRED_BARS;
        Measure::new(
            Size::new(self.label_width() + 2, rows),
            Size::new(columns.min(available.columns), rows),
        )
    }

    fn focusable(&self) -> bool {
        !self.tasks.is_empty()
    }

    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        match event {
            WidgetInput::Key { key, .. } => match key {
                KeySymbol::Up | KeySymbol::Character('k') => {
                    self.change(self.selected.saturating_sub(1), context)
                }
                KeySymbol::Down | KeySymbol::Character('j') => {
                    self.change(self.selected + 1, context)
                }
                KeySymbol::Home => self.change(0, context),
                KeySymbol::End => self.change(usize::MAX, context),
                KeySymbol::Enter => {
                    context.emit(format!("activated:{}", self.selected));
                    EventResult::Consumed
                }
                _ => EventResult::Ignored,
            },
            WidgetInput::Pointer {
                row,
                kind: PointerKind::Down(PointerButton::Left),
                ..
            } if usize::from(*row) < self.tasks.len() => self.change(usize::from(*row), context),
            _ => EventResult::Ignored,
        }
    }

    fn parts(&self) -> &[&str] {
        &["label", "bar", "done", "selected", "axis"]
    }

    fn accessibility(&self) -> Accessibility {
        let mut accessibility = Accessibility::new(Role::Figure).label("Timeline");
        if let Some(task) = self.tasks.get(self.selected) {
            accessibility = accessibility.value(format!(
                "{}: day {} to {}, {}% done",
                task.name, task.start, task.end, task.progress
            ));
        }
        accessibility
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use termite::widget_api::{dispatch_input, testing};
    use termite::{Modifiers, Theme};

    fn plan() -> Gantt {
        Gantt::new([
            Task::new("Design", 0, 4).progress(100),
            Task::new("Build", 2, 8).progress(50),
            Task::new("Ship", 8, 10),
        ])
    }

    #[test]
    fn bars_scale_to_the_width() {
        let buffer = testing::render_buffer(
            &plan(),
            Size::new(17, 4),
            &RenderContext::new(Theme::default()),
        );
        assert_eq!(
            buffer.lines(),
            [
                "Design ████      ",
                "Build    ███▒▒▒  ",
                "Ship           ▒▒",
                "       0         ",
            ]
        );
    }

    #[test]
    fn keys_and_presses_select_rows() {
        let mut gantt = plan();
        let size = Size::new(20, 4);
        let key = |key| WidgetInput::Key {
            key,
            modifiers: Modifiers::default(),
            repeat: false,
        };
        let down = dispatch_input(&mut gantt, &key(KeySymbol::Down), size);
        assert_eq!(down.messages, ["selected:1"]);
        dispatch_input(&mut gantt, &key(KeySymbol::End), size);
        assert_eq!(gantt.selected(), 2);
        let enter = dispatch_input(&mut gantt, &key(KeySymbol::Enter), size);
        assert_eq!(enter.messages, ["activated:2"]);
        let press = WidgetInput::Pointer {
            column: 3,
            row: 0,
            kind: PointerKind::Down(PointerButton::Left),
            modifiers: Modifiers::default(),
        };
        dispatch_input(&mut gantt, &press, size);
        assert_eq!(gantt.selected(), 0);
        let below = WidgetInput::Pointer {
            column: 3,
            row: 3,
            kind: PointerKind::Down(PointerButton::Left),
            modifiers: Modifiers::default(),
        };
        let axis = dispatch_input(&mut gantt, &below, size);
        assert_eq!(axis.result, EventResult::Ignored);
    }

    #[test]
    fn the_chart_measures_its_rows_and_label_column() {
        let gantt = plan();
        let measure = gantt.measure(Size::new(100, 100));
        assert_eq!(measure.preferred, Size::new(7 + PREFERRED_BARS, 4));
        assert_eq!(gantt.measure(Size::new(20, 100)).preferred.columns, 20);
    }
}
