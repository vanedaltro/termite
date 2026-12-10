//! Keyed choice and list state shared by the terminal controls.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, InteractionInput, Key, KeyPhase, KeySymbol,
    RichText, TextAlign, TextOverflow, TextSpan, TextStyle, WidgetOutcome, label,
    parts::{Part, PartStyle, WidgetParts},
    widget::ScrollMovement,
};

/// How a [`Choice`] presents and selects its items.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ChoiceKind {
    /// Check boxes that toggle independently.
    Checkbox,
    /// On/off switches that toggle independently.
    Switch,
    /// Radio buttons: one item selected.
    Radio,
    /// A drop-down select: one committed item.
    Select,
    /// A list of options: one selected item, activated by Enter or a click.
    Options,
    /// A list where any number of items can be selected.
    MultiSelect,
    /// A plain list whose items are activated by Enter or a click.
    List,
}

/// Where an open select menu is drawn.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SelectPresentation {
    /// Expand the menu in place and reflow the following controls.
    #[default]
    Inline,
    /// Draw the menu over the active screen below the arranged anchor.
    Floating,
}

/// Frame for a floating select anchor and its menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectAppearance {
    /// A one-row anchor and a borderless menu.
    #[default]
    Compact,
    /// Add a one-cell border around the anchor and the menu.
    Bordered,
}

/// Whether a select may hold no committed value.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SelectValuePolicy {
    /// Start empty and keep a committed value once one is chosen. The
    /// default. The wire name is `sticky`; `legacy` is still accepted as an
    /// alias until 0.7.
    #[default]
    #[serde(alias = "legacy")]
    Sticky,
    /// Offer a first menu row that clears the committed value.
    Clearable,
    /// Always commit an enabled option.
    Required,
}

/// How a radio choice moves its cursor and commits a value.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RadioMode {
    /// Always commit an enabled item and commit on arrow movement. The
    /// default. The wire name is `commit_on_move`; `legacy` is still accepted
    /// as an alias until 0.7.
    #[default]
    #[serde(alias = "legacy")]
    CommitOnMove,
    /// One item that Space, Enter and clicks toggle between checked and unchecked.
    Standalone,
    /// Arrow keys move a cursor and Space, Enter or a click commits it.
    Set,
}

/// The search query resets when no search key arrives within this interval.
pub const SELECT_SEARCH_TIMEOUT: Duration = Duration::from_millis(700);

/// Default menu surface height of a floating select, including borders.
pub const FLOATING_SELECT_ROWS: u16 = 12;

/// A menu entry: the clear row of a clearable select or a keyed option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Blank,
    Item(Key),
}

/// One item of a [`Choice`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceItem {
    /// The item's key, unique in the choice.
    pub key: Key,
    /// The label.
    #[serde(default)]
    pub label: String,
    /// The item cannot be chosen; navigation skips it.
    #[serde(default)]
    pub disabled: bool,
    /// A keyed row that paints a horizontal rule. Option and multi-select
    /// lists accept separators; the cursor, search, pointer and selection
    /// skip them like disabled rows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub separator: bool,
}

impl ChoiceItem {
    /// An enabled row with a label.
    pub fn new(key: Key, label: impl Into<String>) -> Self {
        Self {
            key,
            label: label.into(),
            disabled: false,
            separator: false,
        }
    }

    /// A separator row between option groups.
    pub fn separator(key: Key) -> Self {
        Self {
            key,
            label: String::new(),
            disabled: true,
            separator: true,
        }
    }
}

/// A list, options list, radio group, check list, switch list or select.
///
/// Mount it with [`Node::widget`](crate::Node::widget) and [`Widget::Choice`](crate::Widget::Choice); changes arrive as [`WidgetOutcome::Chosen`](crate::WidgetOutcome::Chosen) and related events.
///
/// ```
/// use termite::{Choice, ChoiceItem, ChoiceKind, Node, Session, Size, Theme, Widget};
///
/// # fn main() -> Result<(), termite::Error> {
/// let items = vec![ChoiceItem::new(1, "Red"), ChoiceItem::new(2, "Green")];
/// let choice = Choice::new(ChoiceKind::Radio, items, 2);
/// assert_eq!(choice.cursor(), Some(1));
/// let mut session = Session::headless(Size::new(12, 2), Theme::default())?;
/// session.submit(Node::widget(7, Widget::Choice(choice)))?;
/// session.draw()?;
/// # Ok(())
/// # }
/// ```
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
    presentation: SelectPresentation,
    appearance: SelectAppearance,
    value_policy: SelectValuePolicy,
    search: bool,
    prompt: String,
    styled_prompt: Option<AttributedRichText>,
    styled_labels: BTreeMap<Key, AttributedRichText>,
    blank_cursor: bool,
    query: String,
    query_at: Option<Duration>,
    radio_mode: RadioMode,
    auto_selected: bool,
}

impl Choice {
    /// A choice of `kind` over `items`, `rows` tall, with the cursor on the first enabled item.
    pub fn new(kind: ChoiceKind, mut items: Vec<ChoiceItem>, rows: u16) -> Self {
        // Separators share the disabled row's navigation, search and hit rules.
        for item in items.iter_mut().filter(|item| item.separator) {
            item.disabled = true;
        }
        let cursor = items
            .iter()
            .find(|item| !item.disabled)
            .map(|item| item.key);
        let mut selected = BTreeSet::new();
        let mut auto_selected = false;
        if kind == ChoiceKind::Radio
            && let Some(key) = cursor
        {
            selected.insert(key);
            auto_selected = true;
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
            presentation: SelectPresentation::Inline,
            appearance: SelectAppearance::Compact,
            value_policy: SelectValuePolicy::Sticky,
            search: false,
            prompt: "Choose".to_owned(),
            styled_prompt: None,
            styled_labels: BTreeMap::new(),
            blank_cursor: false,
            query: String::new(),
            query_at: None,
            radio_mode: RadioMode::CommitOnMove,
            auto_selected,
        }
    }

    /// Choose standalone or radio-set interaction for a radio choice.
    /// Both opt-in modes start unchecked unless keys are selected.
    pub fn with_radio_mode(mut self, mode: RadioMode) -> Self {
        self.radio_mode = mode;
        if mode != RadioMode::CommitOnMove && self.auto_selected {
            self.selected.clear();
            self.auto_selected = false;
        }
        self.normalize_radio();
        self
    }

    /// How a radio group treats its selection.
    pub fn radio_mode(&self) -> RadioMode {
        self.radio_mode
    }

    fn radio_opt_in(&self) -> bool {
        self.kind == ChoiceKind::Radio && self.radio_mode != RadioMode::CommitOnMove
    }

    fn contains(&self, key: Key) -> bool {
        self.items.iter().any(|item| item.key == key)
    }

    /// Keep the first checked key in display order and place the cursor on an
    /// enabled row, preferring the committed one.
    fn normalize_radio(&mut self) {
        if !self.radio_opt_in() {
            return;
        }
        if self.selected.iter().all(|&key| self.contains(key)) {
            self.selected = self.selected().take(1).collect();
        }
        self.cursor = self
            .selected
            .first()
            .copied()
            .filter(|&key| self.contains_enabled(key))
            .or_else(|| self.first_enabled());
        self.follow_cursor = true;
        self.reveal_cursor();
    }

    /// Set the checked value of one item of a standalone radio or radio set.
    /// In a set, checking an item replaces the committed key and unchecking
    /// the committed item keeps it. Returns the committed change, if any.
    pub(crate) fn set_radio_value(
        &mut self,
        item: Key,
        value: bool,
    ) -> Result<Option<WidgetOutcome>, ()> {
        if !self.radio_opt_in() || !self.contains(item) {
            return Err(());
        }
        let checked = self.selected.contains(&item);
        if checked == value || (self.radio_mode == RadioMode::Set && !value) {
            return Ok(None);
        }
        if self.radio_mode == RadioMode::Set {
            self.selected.clear();
            if self.contains_enabled(item) {
                self.cursor = Some(item);
                self.follow_cursor = true;
                self.reveal_cursor();
            }
        }
        if value {
            self.selected.insert(item);
        } else {
            self.selected.remove(&item);
        }
        Ok(Some(WidgetOutcome::Chosen {
            item,
            selected: self.selected().collect(),
        }))
    }

    /// Draw an open select menu inline or over the active screen.
    pub fn with_presentation(mut self, presentation: SelectPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Choose the compact or bordered floating frame.
    pub fn with_appearance(mut self, appearance: SelectAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Allow a select to clear its value, or require an enabled value.
    pub fn with_value_policy(mut self, policy: SelectValuePolicy) -> Self {
        self.value_policy = policy;
        self.normalize_value();
        self
    }

    /// Let printable keys highlight a matching option while the menu is open.
    pub fn with_search(mut self, search: bool) -> Self {
        self.search = search;
        self
    }

    /// Text shown when no value is committed, also used by the clear row.
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }

    /// Show an attributed prompt instead of the plain prompt text.
    pub fn with_styled_prompt(mut self, prompt: AttributedRichText) -> Self {
        self.styled_prompt = Some(prompt);
        self
    }

    /// Show an attributed label for the item with `key` instead of its plain label.
    pub fn with_styled_label(mut self, key: Key, label: AttributedRichText) -> Self {
        self.styled_labels.insert(key, label);
        self
    }

    /// Where an open select menu is drawn.
    pub fn presentation(&self) -> SelectPresentation {
        self.presentation
    }

    /// The frame of a floating select.
    pub fn appearance(&self) -> SelectAppearance {
        self.appearance
    }

    /// Whether a select may hold no committed value.
    pub fn value_policy(&self) -> SelectValuePolicy {
        self.value_policy
    }

    /// Whether typing searches the items.
    pub fn search_enabled(&self) -> bool {
        self.search
    }

    /// True when a clearable select highlights its clear row.
    pub fn blank_highlighted(&self) -> bool {
        self.blank_cursor
    }

    /// The active search text at a session time. It is empty after the idle timeout.
    pub fn search_query(&self, now: Duration) -> &str {
        match self.query_at {
            Some(at) if now.saturating_sub(at) < SELECT_SEARCH_TIMEOUT => &self.query,
            _ => "",
        }
    }

    fn select_options_default(&self) -> bool {
        self.presentation == SelectPresentation::Inline
            && self.appearance == SelectAppearance::Compact
            && self.value_policy == SelectValuePolicy::Sticky
            && !self.search
            && self.prompt == "Choose"
            && self.styled_prompt.is_none()
    }

    fn blank(&self) -> bool {
        self.kind == ChoiceKind::Select && self.value_policy == SelectValuePolicy::Clearable
    }

    pub(crate) fn floating(&self) -> bool {
        self.kind == ChoiceKind::Select && self.presentation == SelectPresentation::Floating
    }

    pub(crate) fn floating_open(&self) -> bool {
        self.floating() && self.expanded
    }

    pub(crate) fn bordered(&self) -> bool {
        self.floating() && self.appearance == SelectAppearance::Bordered
    }

    fn first_enabled(&self) -> Option<Key> {
        self.items
            .iter()
            .find(|item| !item.disabled)
            .map(|item| item.key)
    }

    /// Restore the closed cursor and apply the required or clearable value policy.
    fn normalize_value(&mut self) {
        if self.kind != ChoiceKind::Select {
            return;
        }
        if self.value_policy == SelectValuePolicy::Required
            && self.selected.is_empty()
            && let Some(first) = self.first_enabled()
        {
            self.selected.insert(first);
            self.cursor = Some(first);
        }
        if !self.expanded {
            self.blank_cursor = self.blank() && self.selected.is_empty();
            self.cursor = if self.blank_cursor {
                None
            } else {
                self.selected
                    .first()
                    .copied()
                    .or_else(|| self.first_enabled())
            };
        }
        self.follow_cursor = true;
        self.reveal_cursor();
    }

    fn entry_count(&self) -> usize {
        self.items.len() + usize::from(self.blank())
    }

    fn entry(&self, index: usize) -> Option<(Slot, bool)> {
        if self.blank() {
            if index == 0 {
                return Some((Slot::Blank, false));
            }
            return self
                .items
                .get(index - 1)
                .map(|item| (Slot::Item(item.key), item.disabled));
        }
        self.items
            .get(index)
            .map(|item| (Slot::Item(item.key), item.disabled))
    }

    fn cursor_slot(&self) -> Option<Slot> {
        if self.blank_cursor {
            Some(Slot::Blank)
        } else {
            self.cursor.map(Slot::Item)
        }
    }

    fn cursor_index(&self) -> Option<usize> {
        match self.cursor_slot()? {
            Slot::Blank => Some(0),
            Slot::Item(key) => self
                .items
                .iter()
                .position(|item| item.key == key)
                .map(|index| index + usize::from(self.blank())),
        }
    }

    fn set_cursor(&mut self, slot: Slot) {
        match slot {
            Slot::Blank => {
                self.blank_cursor = true;
                self.cursor = None;
            }
            Slot::Item(key) => {
                self.blank_cursor = false;
                self.cursor = Some(key);
            }
        }
        self.follow_cursor = true;
    }

    fn eligible(&self) -> Vec<Slot> {
        self.blank()
            .then_some(Slot::Blank)
            .into_iter()
            .chain(
                self.items
                    .iter()
                    .filter(|item| !item.disabled)
                    .map(|item| Slot::Item(item.key)),
            )
            .collect()
    }

    /// Set the initial selected keys before mounting this control.
    /// The view rejects selections that do not fit the control.
    pub fn initially_selected(mut self, keys: impl IntoIterator<Item = Key>) -> Self {
        self.selected = keys.into_iter().collect();
        self.auto_selected = false;
        if let Some(first) = self
            .items
            .iter()
            .find(|item| self.selected.contains(&item.key))
        {
            self.cursor = Some(first.key);
            self.reveal_cursor();
        }
        self.normalize_value();
        self.normalize_radio();
        self
    }

    /// The configured rows, separators included.
    pub(crate) fn items(&self) -> &[ChoiceItem] {
        &self.items
    }

    /// The plain text of an item's label, styled or not.
    pub(crate) fn item_label(&self, item: &ChoiceItem) -> String {
        self.styled_labels
            .get(&item.key)
            .map_or_else(|| item.label.clone(), crate::accessibility::plain_text)
    }

    /// The plain text of the select prompt.
    pub(crate) fn prompt_text(&self) -> String {
        self.styled_prompt
            .as_ref()
            .map_or_else(|| self.prompt.clone(), crate::accessibility::plain_text)
    }

    /// How the choice presents and selects its items.
    pub fn kind(&self) -> ChoiceKind {
        self.kind
    }

    /// Place the indicator before or after the label of a checkbox or radio.
    pub fn with_button_first(mut self, button_first: bool) -> Self {
        self.button_first = button_first;
        self
    }

    /// The selected items, in item order.
    pub fn selected(&self) -> impl Iterator<Item = Key> + '_ {
        self.items
            .iter()
            .filter(|item| self.selected.contains(&item.key))
            .map(|item| item.key)
    }

    /// The item under the cursor, if any.
    pub fn cursor(&self) -> Option<Key> {
        self.cursor
    }

    /// Whether a select's menu is open.
    pub fn expanded(&self) -> bool {
        self.expanded
    }

    pub(crate) fn dismiss(&mut self) -> bool {
        if !self.expanded {
            return false;
        }
        self.expanded = false;
        self.clear_query();
        self.blank_cursor = false;
        self.cursor = self
            .selected
            .first()
            .copied()
            .or_else(|| self.first_enabled());
        self.normalize_value();
        true
    }

    fn clear_query(&mut self) {
        self.query.clear();
        self.query_at = None;
    }

    pub(crate) fn rows(&self) -> u16 {
        if self.floating() {
            if self.bordered() { 3 } else { 1 }
        } else if self.kind == ChoiceKind::Select && !self.expanded {
            1
        } else {
            self.rows
        }
    }

    /// Height of the floating menu surface before viewport clamping, including borders.
    pub(crate) fn menu_surface_rows(&self) -> u16 {
        let border = if self.bordered() { 2 } else { 0 };
        let entries = u16::try_from(self.entry_count()).unwrap_or(u16::MAX);
        entries
            .max(1)
            .saturating_add(border)
            .min(self.rows.max(1 + border))
    }

    pub(crate) fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        let opt_in = self.radio_opt_in();
        self.items.iter().all(|item| keys.insert(item.key))
            && self.selected.iter().all(|&key| {
                if opt_in {
                    self.contains(key)
                } else {
                    self.contains_enabled(key)
                }
            })
            && (self.kind == ChoiceKind::MultiSelect || self.selected.len() <= 1)
            && (self.kind != ChoiceKind::Radio
                || opt_in
                || !self.enabled()
                || !self.selected.is_empty())
            && (self.radio_mode == RadioMode::CommitOnMove || self.kind == ChoiceKind::Radio)
            && (self.radio_mode != RadioMode::Standalone || self.items.len() == 1)
            && (!matches!(self.kind, ChoiceKind::Checkbox | ChoiceKind::Switch)
                || self.items.len() == 1)
            && (self.button_first || matches!(self.kind, ChoiceKind::Checkbox | ChoiceKind::Radio))
            && (self.kind == ChoiceKind::Select || self.select_options_default())
            && (self.value_policy != SelectValuePolicy::Required || self.selected.len() == 1)
            && !self.prompt.contains(['\n', '\r'])
            && self.items.iter().all(|item| {
                !item.separator
                    || (matches!(self.kind, ChoiceKind::Options | ChoiceKind::MultiSelect)
                        && item.label.is_empty())
            })
            && self.styled_prompt.as_ref().is_none_or(|prompt| {
                label::valid(prompt)
                    && !prompt
                        .as_text()
                        .spans
                        .iter()
                        .any(|span| span.text.contains(['\n', '\r']))
            })
            && self
                .styled_labels
                .iter()
                .all(|(key, text)| keys.contains(key) && label::valid(text))
    }

    pub(crate) fn enabled(&self) -> bool {
        self.blank() || self.items.iter().any(|item| !item.disabled)
    }

    pub(crate) fn pointer_shape(&self, row: u16, allocated_rows: u16) -> Option<&'static str> {
        let rows = self.viewport_rows(allocated_rows);
        if row >= rows {
            return None;
        }
        match self.kind {
            ChoiceKind::Select if !self.expanded || self.floating() => Some(if self.enabled() {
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
        if self.kind != old.kind || self.radio_mode != old.radio_mode {
            return;
        }
        if self.radio_opt_in() {
            self.selected = old
                .selected
                .iter()
                .copied()
                .filter(|&key| self.contains(key))
                .collect();
            self.normalize_radio();
            self.cursor = old
                .cursor
                .filter(|&key| self.contains_enabled(key))
                .or(self.cursor);
            self.scroll = old.scroll;
            self.follow_cursor = old.follow_cursor || self.cursor != old.cursor;
            if self.follow_cursor {
                self.reveal_cursor();
            }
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
        if self.kind == ChoiceKind::Select {
            if self.expanded && self.blank() && old.blank_cursor {
                self.set_cursor(Slot::Blank);
            }
            if self.expanded && self.search && old.search {
                self.query = old.query.clone();
                self.query_at = old.query_at;
            }
            let opted_in = self.floating() || self.value_policy != SelectValuePolicy::Sticky;
            if opted_in && (!self.expanded || self.selected.is_empty()) {
                self.normalize_value();
            }
        }
        if self.follow_cursor {
            self.reveal_cursor();
        }
    }

    /// Append a printable key to the search query and highlight the best enabled match.
    fn search_key(&mut self, character: char, now: Duration) -> Option<WidgetOutcome> {
        if self
            .query_at
            .is_some_and(|at| now.saturating_sub(at) >= SELECT_SEARCH_TIMEOUT)
        {
            self.query.clear();
        }
        self.query.push(character);
        self.query_at = Some(now);
        let needle = self.query.to_lowercase();
        let found = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.disabled)
            .filter_map(|(index, item)| {
                let label = self.row_label(item).to_lowercase();
                let byte = label.find(&needle)?;
                // Rank by the clusters before the match, not code points.
                Some((
                    crate::text::clusters(&label[..byte]).count(),
                    index,
                    item.key,
                ))
            })
            .min_by_key(|&(offset, index, _)| (offset, index))
            .map(|(_, _, key)| key);
        let key = found?;
        if self.cursor_slot() == Some(Slot::Item(key)) {
            return None;
        }
        self.set_cursor(Slot::Item(key));
        Some(WidgetOutcome::Cursor { item: self.cursor })
    }

    fn searches(&self, input: &InteractionInput) -> Option<char> {
        match input {
            InteractionInput::Key {
                key: KeySymbol::Character(character),
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if self.kind == ChoiceKind::Select
                && self.search
                && self.expanded
                && !modifiers.control
                && !modifiers.alt
                && !modifiers.super_key
                && !modifiers.hyper
                && !modifiers.meta
                && !character.is_control()
                && (*character != ' ' || !self.query.is_empty()) =>
            {
                Some(*character)
            }
            _ => None,
        }
    }

    /// Whether a key is consumed even when it produces no outcome.
    pub(crate) fn consumes_key(&self, input: &InteractionInput) -> bool {
        self.handles_page_key(input) || self.searches(input).is_some()
    }

    /// Close an open floating menu from its anchor without committing.
    pub(crate) fn close_from_anchor(&mut self) -> Option<WidgetOutcome> {
        self.dismiss()
            .then_some(WidgetOutcome::Cursor { item: self.cursor })
    }

    /// Route input. `allocated_rows` is the visible menu row count for an
    /// open floating select and `hit_row` is then relative to its first item row.
    pub(crate) fn input(
        &mut self,
        input: &InteractionInput,
        hit_row: Option<u16>,
        allocated_rows: u16,
        now: Duration,
    ) -> Option<WidgetOutcome> {
        let rows = self.viewport_rows(allocated_rows);
        self.scroll = self.displayed_offset(rows);
        if let Some(character) = self.searches(input) {
            let outcome = self.search_key(character, now);
            self.scroll = self.revealed_offset(rows);
            return outcome;
        }
        match input {
            InteractionInput::Pointer {
                pointer: crate::PointerKind::Down(crate::PointerButton::Left),
                ..
            } => {
                let row = hit_row.filter(|&row| row < rows)?;
                if self.kind == ChoiceKind::Select && !self.expanded {
                    return self.activate_cursor();
                }
                let (slot, disabled) = self.entry(self.scroll + usize::from(row))?;
                if disabled {
                    return None;
                }
                let moved = self.cursor_slot() != Some(slot);
                self.set_cursor(slot);
                let outcome = self.activate_cursor();
                if outcome.is_none() && moved && self.radio_opt_in() {
                    return Some(WidgetOutcome::Cursor { item: self.cursor });
                }
                outcome
            }
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if *modifiers == crate::Modifiers::default() => match key {
                KeySymbol::Up | KeySymbol::Down if self.floating() && !self.expanded => {
                    self.activate_cursor()
                }
                KeySymbol::Up | KeySymbol::Down | KeySymbol::Left | KeySymbol::Right
                    if self.radio_mode == RadioMode::Standalone =>
                {
                    None
                }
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
        let enabled = self.eligible();
        if enabled.is_empty() {
            return None;
        }
        let current = self.cursor_slot();
        let old = current.and_then(|slot| enabled.iter().position(|&candidate| candidate == slot));
        let next = match (old, backward) {
            (Some(old), true) => (old + enabled.len() - 1) % enabled.len(),
            (Some(old), false) => (old + 1) % enabled.len(),
            (None, true) => enabled.len() - 1,
            (None, false) => 0,
        };
        let moved = current != Some(enabled[next]);
        self.set_cursor(enabled[next]);
        self.scroll = self.revealed_offset(rows);
        match (self.kind, self.radio_mode) {
            (ChoiceKind::Radio, RadioMode::CommitOnMove) => self.activate_cursor(),
            // A radio set reports cursor movement and commits only on activation.
            (ChoiceKind::Radio, _) => moved.then_some(WidgetOutcome::Cursor { item: self.cursor }),
            _ => Some(WidgetOutcome::Cursor { item: self.cursor }),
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
        let rows = if self.floating() {
            self.menu_surface_rows()
                .saturating_sub(if self.bordered() { 2 } else { 0 })
        } else {
            self.rows
        };
        self.scroll = self.revealed_offset(rows.max(1));
    }

    pub(crate) fn wheel(&mut self, distance: i8, allocated_rows: u16) -> Option<ScrollMovement> {
        if self.kind == ChoiceKind::Select && !self.expanded {
            return None;
        }
        let rows = self.viewport_rows(allocated_rows);
        let before = self.displayed_offset(rows);
        let limit = self.entry_count().saturating_sub(usize::from(rows));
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
        if self.floating() {
            // Floating menus receive their visible item rows from the composed frame.
            return allocated_rows.max(1);
        }
        self.rows().min(allocated_rows).max(1)
    }

    fn displayed_offset(&self, rows: u16) -> usize {
        if self.follow_cursor {
            self.revealed_offset(rows)
        } else {
            self.scroll
                .min(self.entry_count().saturating_sub(usize::from(rows)))
        }
    }

    fn revealed_offset(&self, rows: u16) -> usize {
        let height = usize::from(rows);
        let tail = self.entry_count().saturating_sub(height);
        let mut scroll = self.scroll.min(tail);
        if let Some(index) = self.cursor_index() {
            if index < scroll {
                scroll = index;
            } else if index >= scroll + height {
                scroll = index + 1 - height;
            }
        }
        scroll
    }

    fn activate_cursor(&mut self) -> Option<WidgetOutcome> {
        if self.kind == ChoiceKind::Select && !self.expanded {
            if !self.enabled() {
                return None;
            }
            self.expanded = true;
            self.clear_query();
            if self.cursor.is_none() && !self.blank_cursor {
                self.cursor = self.first_enabled();
            }
            self.follow_cursor = true;
            self.reveal_cursor();
            return Some(WidgetOutcome::Cursor { item: self.cursor });
        }
        if self.kind == ChoiceKind::Select && self.blank_cursor {
            let cleared = !self.selected.is_empty();
            self.selected.clear();
            self.dismiss();
            return Some(if cleared {
                WidgetOutcome::SelectCleared {}
            } else {
                WidgetOutcome::Cursor { item: None }
            });
        }
        let key = self.cursor?;
        match self.kind {
            ChoiceKind::Checkbox | ChoiceKind::Switch | ChoiceKind::MultiSelect => {
                if !self.selected.remove(&key) {
                    self.selected.insert(key);
                }
            }
            ChoiceKind::Radio if self.radio_mode == RadioMode::Standalone => {
                if !self.selected.remove(&key) {
                    self.selected.insert(key);
                }
            }
            ChoiceKind::Radio if self.radio_mode == RadioMode::Set => {
                if self.selected.contains(&key) {
                    return None;
                }
                self.selected.clear();
                self.selected.insert(key);
            }
            ChoiceKind::Radio => {
                self.selected.clear();
                self.selected.insert(key);
            }
            ChoiceKind::Select => {
                self.selected.clear();
                self.selected.insert(key);
                self.expanded = false;
                self.clear_query();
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

    /// The first label line, attributed when the item has a styled label.
    fn row_label_spans(&self, item: &ChoiceItem, style: TextStyle) -> Vec<AttributedTextSpan> {
        match self.styled_labels.get(&item.key) {
            Some(text) => label::with_state(label::first_line(text, !self.button_first), style),
            None => vec![label::plain(self.row_label(item), style)],
        }
    }

    fn row_spans(
        &self,
        item: &ChoiceItem,
        indicator: &str,
        style: TextStyle,
    ) -> Vec<AttributedTextSpan> {
        let mut spans = Vec::new();
        if self.button_first {
            spans.push(label::plain(format!("{indicator} "), style));
            spans.extend(self.row_label_spans(item, style));
        } else {
            spans.extend(self.row_label_spans(item, style));
            spans.push(label::plain(format!(" {indicator}"), style));
        }
        spans
    }

    fn prompt_spans(&self, style: TextStyle) -> Vec<AttributedTextSpan> {
        match &self.styled_prompt {
            Some(prompt) => label::with_state(label::first_line(prompt, false), style),
            None => vec![label::plain(self.prompt.as_str(), style)],
        }
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        let widest = self
            .items
            .iter()
            .filter(|item| !item.separator)
            .map(|item| label::columns(&self.row_spans(item, "   ", TextStyle::default())))
            .max()
            .unwrap_or(0);
        if self.kind != ChoiceKind::Select {
            return widest;
        }
        let mut prompt = vec![label::plain("▾ ", TextStyle::default())];
        prompt.extend(self.prompt_spans(TextStyle::default()));
        let prompt = label::columns(&prompt);
        let blank = if self.blank() {
            prompt.saturating_add(2)
        } else {
            0
        };
        let border = if self.bordered() { 2 } else { 0 };
        widest.max(prompt).max(blank).saturating_add(border)
    }

    fn preview(&self) -> Vec<AttributedTextSpan> {
        let style = TextStyle::default();
        let mut spans = vec![label::plain("▾ ", style)];
        match self
            .items
            .iter()
            .find(|item| self.selected.contains(&item.key))
        {
            Some(item) => spans.extend(self.row_label_spans(item, style)),
            None => spans.extend(self.prompt_spans(style)),
        }
        spans
    }

    fn entry_line(&self, slot: Slot, focused: bool, columns: u16) -> Vec<AttributedTextSpan> {
        if self.separator_item(slot).is_some() {
            return vec![label::plain("─".repeat(usize::from(columns)), SEPARATOR)];
        }
        let style = self.entry_style(slot, focused);
        let item = match slot {
            Slot::Blank => None,
            Slot::Item(key) => Some(
                self.items
                    .iter()
                    .find(|item| item.key == key)
                    .expect("menu entries name existing items"),
            ),
        };
        let Some(item) = item else {
            let mut spans = vec![label::plain("    ", style)];
            spans.extend(self.prompt_spans(style));
            return spans;
        };
        let prefix = self.indicator(item).map_or("   ", |(prefix, _)| prefix);
        self.row_spans(item, prefix, style)
    }

    /// The base style of a row: muted when disabled or blank, cyan and bold under the cursor.
    fn entry_style(&self, slot: Slot, focused: bool) -> TextStyle {
        let cursor = focused && self.cursor_slot() == Some(slot);
        let disabled = match slot {
            Slot::Item(key) => self
                .items
                .iter()
                .any(|item| item.key == key && item.disabled),
            Slot::Blank => false,
        };
        TextStyle {
            foreground: if disabled || (!cursor && slot == Slot::Blank) {
                Some(Color::Indexed(8))
            } else {
                cursor.then_some(Color::Cyan)
            },
            bold: cursor.then_some(true),
            ..TextStyle::default()
        }
    }

    fn separator_item(&self, slot: Slot) -> Option<&ChoiceItem> {
        let Slot::Item(key) = slot else {
            return None;
        };
        self.items
            .iter()
            .find(|item| item.key == key && item.separator)
    }

    /// The indicator glyphs of a toggle row and whether its item is selected.
    fn indicator(&self, item: &ChoiceItem) -> Option<(&'static str, bool)> {
        let selected = self.selected.contains(&item.key);
        let prefix = match (self.kind, selected) {
            (ChoiceKind::Checkbox | ChoiceKind::MultiSelect, true) => "[x]",
            (ChoiceKind::Checkbox | ChoiceKind::MultiSelect, false) => "[ ]",
            (ChoiceKind::Switch, true) => "on ",
            (ChoiceKind::Switch, false) => "off",
            (ChoiceKind::Radio, true) => "(*)",
            (ChoiceKind::Radio, false) => "( )",
            _ => return None,
        };
        Some((prefix, selected))
    }

    /// One row split into independently styled row and indicator parts.
    fn entry_spans(
        &self,
        slot: Slot,
        focused: bool,
        columns: u16,
        parts: &WidgetParts,
    ) -> Vec<AttributedTextSpan> {
        if self.separator_item(slot).is_some() {
            let rule = parts.get(Part::OptionSeparator);
            return PartStyle::paint_over(rule, self.entry_line(slot, focused, columns));
        }
        let cursor = focused && self.cursor_slot() == Some(slot);
        let item = match slot {
            Slot::Item(key) => self.items.iter().find(|item| item.key == key),
            Slot::Blank => None,
        };
        let state = if item.is_some_and(|item| item.disabled) {
            parts.get(Part::OptionDisabled)
        } else if cursor {
            parts.get(Part::OptionHighlight)
        } else {
            None
        };
        let Some((item, (indicator, selected))) =
            item.and_then(|item| Some((item, self.indicator(item)?)))
        else {
            return PartStyle::paint_over(state, self.entry_line(slot, focused, columns));
        };
        let base = self.entry_style(slot, focused);
        let row = PartStyle::layer(state, base.into());
        let mark = PartStyle::layer(parts.get(Part::Indicator), row);
        let mark = match self.kind {
            ChoiceKind::Switch => PartStyle::layer(parts.get(Part::Slider), mark),
            _ => mark,
        };
        let mark = match selected {
            true => PartStyle::layer(parts.get(Part::IndicatorSelected), mark),
            false => mark,
        };
        let label = PartStyle::paint_over(state, self.row_label_spans(item, base));
        let mut spans = Vec::with_capacity(label.len() + 2);
        if self.button_first {
            spans.push(mark.span(indicator));
            spans.push(row.span(" "));
            spans.extend(label);
        } else {
            spans.extend(label);
            spans.push(row.span(" "));
            spans.push(mark.span(indicator));
        }
        spans
    }

    fn entry_lines(&self, focused: bool, rows: u16, columns: u16) -> Vec<Vec<AttributedTextSpan>> {
        (self.displayed_offset(rows)..self.entry_count())
            .take(usize::from(rows))
            .filter_map(|index| self.entry(index))
            .map(|(slot, _)| self.entry_line(slot, focused, columns))
            .collect()
    }

    /// Visible rows of an open floating menu, starting at its scroll offset.
    pub(crate) fn menu_lines(&self, focused: bool, rows: u16) -> Vec<Vec<AttributedTextSpan>> {
        // Floating selects have no separators, so the rule width is unused.
        self.entry_lines(focused, rows.max(1), 0)
    }

    /// Whether a visible floating menu row can be committed by pointer.
    pub(crate) fn menu_row_enabled(&self, row: u16, rows: u16) -> Option<bool> {
        if row >= rows {
            return None;
        }
        self.entry(self.displayed_offset(rows) + usize::from(row))
            .map(|(_, disabled)| !disabled)
    }

    /// Display the choice with stylesheet part overrides on its rows and indicators.
    pub(crate) fn display_parts(
        &self,
        focused: bool,
        allocated_rows: u16,
        columns: u16,
        parts: &WidgetParts,
    ) -> AttributedRichText {
        if self.floating() || (self.kind == ChoiceKind::Select && !self.expanded) {
            return self.display(focused, allocated_rows, columns).into();
        }
        let rows = self.viewport_rows(allocated_rows);
        let mut spans = Vec::new();
        let slots = (self.displayed_offset(rows)..self.entry_count())
            .take(usize::from(rows))
            .filter_map(|index| self.entry(index));
        for (index, (slot, _)) in slots.enumerate() {
            if index > 0 {
                spans.push(TextSpan::plain("\n").into());
            }
            spans.extend(self.entry_spans(slot, focused, columns, parts));
        }
        AttributedRichText::new(spans)
            .with_flow(crate::TextAlign::default(), TextOverflow::Clip)
            .with_viewport(0, 0, Some(rows))
    }

    /// The item shown on a visible list row. `menu` names the rows of an open
    /// floating menu; otherwise `row` is relative to the arranged control.
    pub(crate) fn item_at_row(&self, row: u16, allocated_rows: u16, menu: bool) -> Option<Key> {
        if self.floating() != menu || (self.kind == ChoiceKind::Select && !self.expanded) {
            return None;
        }
        let rows = self.viewport_rows(allocated_rows);
        if row >= rows {
            return None;
        }
        match self
            .entry(self.displayed_offset(rows) + usize::from(row))?
            .0
        {
            Slot::Item(key) => Some(key),
            Slot::Blank => None,
        }
    }

    pub(crate) fn has_styled_labels(&self) -> bool {
        !self.styled_labels.is_empty() || self.styled_prompt.is_some()
    }

    pub(crate) fn display(&self, focused: bool, allocated_rows: u16, columns: u16) -> RichText {
        self.display_attributed(focused, allocated_rows, columns)
            .into_text()
    }

    pub(crate) fn display_attributed(
        &self,
        focused: bool,
        allocated_rows: u16,
        columns: u16,
    ) -> AttributedRichText {
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        let rows = self.viewport_rows(allocated_rows);
        let finish = |spans, rows| {
            AttributedRichText::new(spans)
                .with_flow(TextAlign::Start, TextOverflow::Clip)
                .with_viewport(0, 0, Some(rows))
        };
        if self.floating() {
            let preview = self.preview();
            if self.bordered() {
                let inner = usize::from(columns.saturating_sub(2));
                let fitted = fit_spans(preview, inner);
                let padding = inner.saturating_sub(usize::from(label::columns(&fitted)));
                spans.push(TextSpan::plain(format!("┌{}┐\n│", "─".repeat(inner))).into());
                spans.extend(fitted);
                spans.push(
                    TextSpan::plain(format!("{}│\n└{}┘", " ".repeat(padding), "─".repeat(inner)))
                        .into(),
                );
            } else {
                spans.extend(preview);
            }
            return finish(spans, self.rows());
        }
        if self.kind == ChoiceKind::Select && !self.expanded {
            spans.extend(self.preview());
        } else {
            for (index, line) in self
                .entry_lines(focused, rows, columns)
                .into_iter()
                .enumerate()
            {
                if index > 0 {
                    spans.push(TextSpan::plain("\n").into());
                }
                spans.extend(line);
            }
        }
        finish(spans, rows)
    }
}

/// Keep the leading graphemes of attributed runs that fit within `columns` cells.
pub(crate) fn fit_spans(spans: Vec<AttributedTextSpan>, columns: usize) -> Vec<AttributedTextSpan> {
    let mut used = 0;
    let mut fitted = Vec::new();
    for mut span in spans {
        let text = fit_columns(&span.span.text, columns.saturating_sub(used));
        let full = text.len() == span.span.text.len();
        used += usize::from(crate::render::text_columns(&text));
        span.span.text = text;
        fitted.push(span);
        if !full {
            break;
        }
    }
    fitted
}

/// Muted rule painted across a separator row.
const SEPARATOR: TextStyle = TextStyle {
    foreground: Some(Color::Indexed(8)),
    background: None,
    bold: None,
};

/// Keep the leading graphemes of one line that fit within `columns` cells.
pub(crate) fn fit_columns(text: &str, columns: usize) -> String {
    let mut used = 0;
    let mut fitted = String::new();
    for (_, glyph, width) in crate::text_width::rendered(text) {
        if used + width > columns {
            break;
        }
        used += width;
        fitted.push_str(glyph);
    }
    fitted
}
