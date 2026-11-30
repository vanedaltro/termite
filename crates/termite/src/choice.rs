//! Keyed choice and list state shared by the terminal controls.

use std::collections::{BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    Color, InteractionInput, Key, KeyPhase, KeySymbol, RichText, TextOverflow, TextSpan, TextStyle,
    WidgetOutcome, widget::ScrollMovement,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceKind {
    Checkbox,
    Switch,
    Radio,
    Select,
    Options,
    MultiSelect,
    List,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceItem {
    pub key: Key,
    pub label: String,
    #[serde(default)]
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    kind: ChoiceKind,
    items: Vec<ChoiceItem>,
    selected: BTreeSet<Key>,
    cursor: Option<Key>,
    scroll: usize,
    follow_cursor: bool,
    expanded: bool,
    rows: u16,
    button_first: bool,
}

impl Choice {
    pub fn new(kind: ChoiceKind, items: Vec<ChoiceItem>, rows: u16) -> Self {
        let cursor = items
            .iter()
            .find(|item| !item.disabled)
            .map(|item| item.key);
        let mut selected = BTreeSet::new();
        if kind == ChoiceKind::Radio
            && let Some(key) = cursor
        {
            selected.insert(key);
        }
        Self {
            kind,
            items,
            selected,
            cursor,
            scroll: 0,
            follow_cursor: true,
            expanded: false,
            rows: rows.max(1),
            button_first: true,
        }
    }

    /// Set the initial selected keys before mounting this control.
    /// The view rejects selections that do not fit the control.
    pub fn initially_selected(mut self, keys: impl IntoIterator<Item = Key>) -> Self {
        self.selected = keys.into_iter().collect();
        if let Some(first) = self
            .items
            .iter()
            .find(|item| self.selected.contains(&item.key))
        {
            self.cursor = Some(first.key);
            self.reveal_cursor();
        }
        self
    }

    pub fn kind(&self) -> ChoiceKind {
        self.kind
    }

    /// Place the indicator before or after the label of a checkbox or radio.
    pub fn with_button_first(mut self, button_first: bool) -> Self {
        self.button_first = button_first;
        self
    }

    pub fn selected(&self) -> impl Iterator<Item = Key> + '_ {
        self.items
            .iter()
            .filter(|item| self.selected.contains(&item.key))
            .map(|item| item.key)
    }

    pub fn cursor(&self) -> Option<Key> {
        self.cursor
    }

    pub fn expanded(&self) -> bool {
        self.expanded
    }

    pub(crate) fn dismiss(&mut self) -> bool {
        if !self.expanded {
            return false;
        }
        self.expanded = false;
        self.cursor = self.selected.first().copied().or_else(|| {
            self.items
                .iter()
                .find(|item| !item.disabled)
                .map(|item| item.key)
        });
        self.follow_cursor = true;
        self.reveal_cursor();
        true
    }

    pub(crate) fn rows(&self) -> u16 {
        if self.kind == ChoiceKind::Select && !self.expanded {
            1
        } else {
            self.rows
        }
    }

    pub(crate) fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        self.items.iter().all(|item| keys.insert(item.key))
            && self.selected.iter().all(|&key| self.contains_enabled(key))
            && (self.kind == ChoiceKind::MultiSelect || self.selected.len() <= 1)
            && (self.kind != ChoiceKind::Radio || !self.enabled() || !self.selected.is_empty())
            && (!matches!(self.kind, ChoiceKind::Checkbox | ChoiceKind::Switch)
                || self.items.len() == 1)
            && (self.button_first || matches!(self.kind, ChoiceKind::Checkbox | ChoiceKind::Radio))
    }

    pub(crate) fn enabled(&self) -> bool {
        self.items.iter().any(|item| !item.disabled)
    }

    pub(crate) fn pointer_shape(&self, row: u16, allocated_rows: u16) -> Option<&'static str> {
        let rows = self.viewport_rows(allocated_rows);
        if row >= rows {
            return None;
        }
        match self.kind {
            ChoiceKind::Select if !self.expanded => Some(if self.enabled() {
                "pointer"
            } else {
                "not-allowed"
            }),
            ChoiceKind::Checkbox | ChoiceKind::Switch | ChoiceKind::Radio => {
                let item = self
                    .items
                    .get(self.displayed_offset(rows) + usize::from(row))?;
                Some(if item.disabled {
                    "not-allowed"
                } else {
                    "pointer"
                })
            }
            _ => None,
        }
    }

    fn contains_enabled(&self, key: Key) -> bool {
        self.items
            .iter()
            .any(|item| item.key == key && !item.disabled)
    }

    pub(crate) fn retain(&mut self, old: &Self) {
        if self.kind != old.kind {
            return;
        }
        if matches!(self.kind, ChoiceKind::Options | ChoiceKind::MultiSelect)
            && old.cursor.is_none()
            && old.enabled()
        {
            self.cursor = None;
        } else {
            self.cursor = old
                .cursor
                .filter(|&key| self.contains_enabled(key))
                .or(self.cursor);
        }
        self.selected = old
            .selected
            .iter()
            .copied()
            .filter(|&key| self.contains_enabled(key))
            .collect();
        if self.kind == ChoiceKind::Radio
            && self.selected.is_empty()
            && let Some(cursor) = self.cursor
        {
            self.selected.insert(cursor);
        }
        self.expanded = old.expanded;
        self.scroll = old.scroll;
        self.follow_cursor = old.follow_cursor || self.cursor != old.cursor;
        if self.follow_cursor {
            self.reveal_cursor();
        }
    }

    pub(crate) fn input(
        &mut self,
        input: &InteractionInput,
        hit_row: Option<u16>,
        allocated_rows: u16,
    ) -> Option<WidgetOutcome> {
        let rows = self.viewport_rows(allocated_rows);
        self.scroll = self.displayed_offset(rows);
        match input {
            InteractionInput::Pointer {
                pointer: crate::PointerKind::Down(crate::PointerButton::Left),
                ..
            } => {
                let row = hit_row.filter(|&row| row < rows)?;
                if self.kind == ChoiceKind::Select && !self.expanded {
                    return self.activate_cursor();
                }
                let item = self.items.get(self.scroll + usize::from(row))?;
                if item.disabled {
                    return None;
                }
                self.cursor = Some(item.key);
                self.follow_cursor = true;
                self.activate_cursor()
            }
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if *modifiers == crate::Modifiers::default() => match key {
                KeySymbol::Up | KeySymbol::Down | KeySymbol::Left | KeySymbol::Right => {
                    self.step(matches!(key, KeySymbol::Up | KeySymbol::Left), rows)
                }
                _ if self.handles_page_key(input) => self.navigate_page(key, rows),
                KeySymbol::Enter | KeySymbol::Character(' ') => self.activate_cursor(),
                KeySymbol::Escape if self.dismiss() => {
                    Some(WidgetOutcome::Cursor { item: self.cursor })
                }
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn handles_page_key(&self, input: &InteractionInput) -> bool {
        matches!(self.kind, ChoiceKind::Options | ChoiceKind::MultiSelect)
            && matches!(input, InteractionInput::Key {
                key: KeySymbol::Home | KeySymbol::End | KeySymbol::PageUp | KeySymbol::PageDown,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if *modifiers == crate::Modifiers::default())
    }

    fn step(&mut self, backward: bool, rows: u16) -> Option<WidgetOutcome> {
        let enabled: Vec<_> = self
            .items
            .iter()
            .filter(|item| !item.disabled)
            .map(|item| item.key)
            .collect();
        if enabled.is_empty() {
            return None;
        }
        let old = self
            .cursor
            .and_then(|key| enabled.iter().position(|&candidate| candidate == key));
        let next = match (old, backward) {
            (Some(old), true) => (old + enabled.len() - 1) % enabled.len(),
            (Some(old), false) => (old + 1) % enabled.len(),
            (None, true) => enabled.len() - 1,
            (None, false) => 0,
        };
        self.cursor = Some(enabled[next]);
        self.follow_cursor = true;
        self.scroll = self.revealed_offset(rows);
        if self.kind == ChoiceKind::Radio {
            self.activate_cursor()
        } else {
            Some(WidgetOutcome::Cursor { item: self.cursor })
        }
    }

    fn navigate_page(&mut self, key: &KeySymbol, rows: u16) -> Option<WidgetOutcome> {
        let current = self
            .cursor
            .and_then(|key| self.items.iter().position(|item| item.key == key));
        let (items, from_end) = match (key, current) {
            (KeySymbol::PageUp, Some(index)) => (
                &self.items[..=index.saturating_sub(usize::from(rows))],
                true,
            ),
            (KeySymbol::PageDown, Some(index)) => {
                let target = (index + usize::from(rows)).min(self.items.len() - 1);
                (&self.items[target..], false)
            }
            _ => (
                self.items.as_slice(),
                matches!(key, KeySymbol::End | KeySymbol::PageDown),
            ),
        };
        let mut enabled = items.iter().filter(|item| !item.disabled);
        let next = if from_end {
            enabled.next_back()
        } else {
            enabled.next()
        }
        .map(|item| item.key);
        let changed = self.cursor != next;
        self.cursor = next;
        self.follow_cursor = true;
        self.scroll = self.revealed_offset(rows);
        changed.then_some(WidgetOutcome::Cursor { item: next })
    }

    fn reveal_cursor(&mut self) {
        self.scroll = self.revealed_offset(self.rows);
    }

    pub(crate) fn wheel(&mut self, distance: i8, allocated_rows: u16) -> Option<ScrollMovement> {
        if self.kind == ChoiceKind::Select && !self.expanded {
            return None;
        }
        let rows = self.viewport_rows(allocated_rows);
        let before = self.displayed_offset(rows);
        let limit = self.items.len().saturating_sub(usize::from(rows));
        let after = before
            .saturating_add_signed(isize::from(distance))
            .min(limit);
        if before != after {
            self.follow_cursor = false;
            self.scroll = after;
        }
        Some(ScrollMovement {
            before: (0, before),
            after: (0, after),
        })
    }

    fn viewport_rows(&self, allocated_rows: u16) -> u16 {
        self.rows().min(allocated_rows).max(1)
    }

    fn displayed_offset(&self, rows: u16) -> usize {
        if self.follow_cursor {
            self.revealed_offset(rows)
        } else {
            self.scroll
                .min(self.items.len().saturating_sub(usize::from(rows)))
        }
    }

    fn revealed_offset(&self, rows: u16) -> usize {
        let height = usize::from(rows);
        let tail = self.items.len().saturating_sub(height);
        let mut scroll = self.scroll.min(tail);
        if let Some(index) = self
            .cursor
            .and_then(|key| self.items.iter().position(|item| item.key == key))
        {
            if index < scroll {
                scroll = index;
            } else if index >= scroll + height {
                scroll = index + 1 - height;
            }
        }
        scroll
    }

    fn activate_cursor(&mut self) -> Option<WidgetOutcome> {
        let key = self.cursor?;
        match self.kind {
            ChoiceKind::Checkbox | ChoiceKind::Switch | ChoiceKind::MultiSelect => {
                if !self.selected.remove(&key) {
                    self.selected.insert(key);
                }
            }
            ChoiceKind::Select if !self.expanded => {
                self.expanded = true;
                self.reveal_cursor();
                return Some(WidgetOutcome::Cursor { item: self.cursor });
            }
            ChoiceKind::Radio | ChoiceKind::Select => {
                self.selected.clear();
                self.selected.insert(key);
                self.expanded = false;
            }
            ChoiceKind::Options | ChoiceKind::List => {
                self.selected.clear();
                self.selected.insert(key);
                return Some(WidgetOutcome::Activated { item: key });
            }
        }
        Some(WidgetOutcome::Chosen {
            item: key,
            selected: self.selected().collect(),
        })
    }

    fn row_label<'a>(&self, item: &'a ChoiceItem) -> &'a str {
        let label = item.label.lines().next().unwrap_or("");
        if !self.button_first {
            label.trim_end()
        } else {
            label
        }
    }

    fn row_text(&self, item: &ChoiceItem, indicator: &str) -> String {
        let label = self.row_label(item);
        if self.button_first {
            format!("{indicator} {label}")
        } else {
            format!("{label} {indicator}")
        }
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        let widest = self
            .items
            .iter()
            .map(|item| crate::render::text_columns(&self.row_text(item, "   ")))
            .max()
            .unwrap_or(0);
        if self.kind == ChoiceKind::Select {
            widest.max(crate::render::text_columns("▾ Choose"))
        } else {
            widest
        }
    }

    pub(crate) fn display(&self, focused: bool, allocated_rows: u16) -> RichText {
        let mut spans = Vec::new();
        let rows = self.viewport_rows(allocated_rows);
        if self.kind == ChoiceKind::Select && !self.expanded {
            let current = self
                .items
                .iter()
                .find(|item| self.selected.contains(&item.key))
                .map_or("Choose", |item| self.row_label(item));
            spans.push(TextSpan::plain(format!("▾ {current}")));
        } else {
            for (index, item) in self
                .items
                .iter()
                .skip(self.displayed_offset(rows))
                .take(usize::from(rows))
                .enumerate()
            {
                if index > 0 {
                    spans.push(TextSpan::plain("\n"));
                }
                let selected = self.selected.contains(&item.key);
                let prefix = match (self.kind, selected) {
                    (ChoiceKind::Checkbox | ChoiceKind::MultiSelect, true) => "[x]",
                    (ChoiceKind::Checkbox | ChoiceKind::MultiSelect, false) => "[ ]",
                    (ChoiceKind::Switch, true) => "on ",
                    (ChoiceKind::Switch, false) => "off",
                    (ChoiceKind::Radio, true) => "(*)",
                    (ChoiceKind::Radio, false) => "( )",
                    _ => "   ",
                };
                let cursor = focused && self.cursor == Some(item.key);
                let style = TextStyle {
                    foreground: if item.disabled {
                        Some(Color::Indexed(8))
                    } else {
                        cursor.then_some(Color::Cyan)
                    },
                    bold: cursor.then_some(true),
                    ..TextStyle::default()
                };
                spans.push(TextSpan::plain(self.row_text(item, prefix)).styled(style));
            }
        }
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(rows),
            ..RichText::default()
        }
    }
}
