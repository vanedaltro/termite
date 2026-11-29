//! Pure, viewport-independent text and selection state.

use std::{collections::VecDeque, ops::Range};

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{
    EditorSyntax, InteractionInput, KeyPhase, KeySymbol, Modifiers, RichText, TextOverflow,
    TextSpan, TextStyle,
};

const HISTORY_LIMIT: usize = 64;
const DOCUMENT_LIMIT: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditMode {
    Field,
    Document,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    anchor: usize,
    cursor: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EditEvent {
    Ignored,
    Selection,
    Changed,
    Copied(String),
    Cut(String),
    ClipboardUnavailable,
    Submitted(String),
    ReadOnly,
    LimitExceeded,
    ValidationError(&'static str),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Validation {
    #[default]
    None,
    Required,
    Digits,
    Length {
        min: usize,
        max: usize,
    },
}

impl Validation {
    pub fn check(self, value: &str) -> Result<(), &'static str> {
        self.rule().map_or(Ok(()), |rule| {
            rule.check(value).map_err(|failure| failure.message)
        })
    }

    fn rule(self) -> Option<crate::FieldValidator> {
        use crate::FieldValidator;
        match self {
            Self::None => None,
            Self::Required => Some(FieldValidator::Required),
            Self::Digits => Some(FieldValidator::Digits),
            Self::Length { min, max } => Some(FieldValidator::Length {
                min: Some(min),
                max: Some(max),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    mode: EditMode,
    state: Snapshot,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    suggestions: Vec<String>,
    pub read_only: bool,
    pub validation: Validation,
    validators: Vec<crate::FieldValidator>,
    host_validation: crate::field_validation::HostValidation,
    allow_empty: bool,
    validate_on: Vec<crate::ValidationTrigger>,
    template: Option<crate::InputTemplate>,
    pub placeholder: String,
    pub mask: Option<char>,
    pub indent: String,
    pub line_numbers: bool,
    pub soft_wrap: bool,
    pub syntax: Option<EditorSyntax>,
    pub(crate) scroll_anchor: ScrollAnchor,
    preferred_column: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollAnchor {
    Initial,
    Caret,
    Manual,
}

impl Editor {
    pub fn new(mode: EditMode, value: impl Into<String>) -> Self {
        let text = normalize(mode, &value.into());
        Self {
            mode,
            state: Snapshot {
                cursor: text.len(),
                anchor: text.len(),
                text,
            },
            undo: VecDeque::new(),
            redo: Vec::new(),
            suggestions: Vec::new(),
            read_only: false,
            validation: Validation::None,
            validators: Vec::new(),
            host_validation: crate::field_validation::HostValidation::default(),
            allow_empty: false,
            validate_on: Vec::new(),
            template: None,
            placeholder: String::new(),
            mask: None,
            indent: "    ".into(),
            line_numbers: false,
            soft_wrap: false,
            syntax: None,
            scroll_anchor: ScrollAnchor::Initial,
            preferred_column: None,
        }
    }

    pub fn mode(&self) -> EditMode {
        self.mode
    }

    pub(crate) fn retain_state(&mut self, previous: &Self) {
        self.host_validation.clone_from(&previous.host_validation);
        if self.mode != previous.mode
            || self.template != previous.template
            || self.validators != previous.validators
            || self.allow_empty != previous.allow_empty
        {
            self.host_validation.invalidate();
        }
        if self.mode != previous.mode || self.template != previous.template {
            return;
        }
        self.state = previous.state.clone();
        self.undo = previous.undo.clone();
        self.redo = previous.redo.clone();
        self.scroll_anchor = previous.scroll_anchor;
        self.preferred_column = previous.preferred_column;
    }

    pub fn value(&self) -> &str {
        &self.state.text
    }
    /// Cursor byte offset at a grapheme boundary.
    pub fn cursor(&self) -> usize {
        self.state.cursor
    }
    pub fn selection(&self) -> Range<usize> {
        self.state.anchor.min(self.state.cursor)..self.state.anchor.max(self.state.cursor)
    }

    /// Install a compiled field mask and format the current value with it.
    pub fn set_template(&mut self, template: crate::InputTemplate) -> Result<(), &'static str> {
        if self.mode != EditMode::Field || self.mask.is_some() {
            return Err("templates require a field without password masking");
        }
        if self.template.as_ref() == Some(&template) {
            return Ok(());
        }
        let (text, cursor) = template.edit("", 0..0, self.value())?;
        if text.len() > DOCUMENT_LIMIT {
            return Err("formatted input exceeds the field limit");
        }
        self.state = Snapshot {
            text,
            cursor,
            anchor: cursor,
        };
        self.template = Some(template);
        self.host_validation.invalidate();
        self.undo.clear();
        self.redo.clear();
        Ok(())
    }

    fn template_caret(&self, template: &crate::InputTemplate, display: &str) -> usize {
        let index = self.value()[..self.cursor()].graphemes(true).count();
        let editable = template.next_editable(index);
        display
            .grapheme_indices(true)
            .nth(editable)
            .map_or(display.len(), |(offset, _)| offset)
    }

    /// Configure ordered field validators and whether empty input bypasses them.
    pub fn set_validators(
        &mut self,
        validators: Vec<crate::FieldValidator>,
        allow_empty: bool,
    ) -> Result<(), &'static str> {
        if self.mode != EditMode::Field && (!validators.is_empty() || allow_empty) {
            return Err("validators require field mode");
        }
        if !validators.iter().all(|rule| rule.valid()) {
            return Err("validator bounds are inverted");
        }
        let mut ids = std::collections::HashSet::new();
        if !validators.iter().all(|rule| match *rule {
            crate::FieldValidator::Host { id } => ids.insert(id),
            _ => true,
        }) {
            return Err("duplicate custom validator");
        }
        if self.validators != validators || self.allow_empty != allow_empty {
            self.host_validation.invalidate();
        }
        self.validators = validators;
        self.allow_empty = allow_empty;
        Ok(())
    }

    fn host_validators(&self) -> impl Iterator<Item = u64> + '_ {
        self.validators.iter().filter_map(|rule| match *rule {
            crate::FieldValidator::Host { id } => Some(id),
            _ => None,
        })
    }

    pub(crate) fn host_validation_request(
        &self,
        generation: u64,
    ) -> Option<crate::FieldValidationRequest> {
        if !self.host_validation.pending() || (self.allow_empty && self.value().is_empty()) {
            return None;
        }
        let validators: Vec<_> = self.host_validators().collect();
        if validators.is_empty() {
            return None;
        }
        Some(crate::FieldValidationRequest {
            ticket: crate::FieldValidationTicket {
                generation,
                revision: self.host_validation.revision,
            },
            value: self.value().into(),
            validators,
        })
    }

    pub(crate) fn finish_host_validation(
        &mut self,
        revision: u64,
        results: Vec<crate::FieldValidationResult>,
    ) -> Result<bool, ()> {
        if self.host_validation.revision != revision
            || !self.host_validation.pending()
            || (self.allow_empty && self.value().is_empty())
        {
            return Ok(false);
        }
        let validators: Vec<_> = self.host_validators().collect();
        self.host_validation.publish(&validators, results)?;
        Ok(true)
    }

    /// Select the field events that also publish a full validation result.
    pub fn set_validation_triggers(
        &mut self,
        triggers: Vec<crate::ValidationTrigger>,
    ) -> Result<(), &'static str> {
        if self.mode != EditMode::Field && !triggers.is_empty() {
            return Err("validation events require field mode");
        }
        self.validate_on = triggers;
        Ok(())
    }

    pub(crate) fn validation_on(
        &self,
        trigger: crate::ValidationTrigger,
    ) -> Option<Vec<crate::ValidationFailure>> {
        self.validate_on
            .contains(&trigger)
            .then(|| self.validation_failures().collect())
    }

    /// Return every validation failure in evaluation order.
    pub fn validation_failures(&self) -> impl Iterator<Item = crate::ValidationFailure> + '_ {
        let bypass = self.allow_empty && self.value().is_empty();
        let template = self
            .template
            .as_ref()
            .is_some_and(|template| !bypass && !template.complete(self.value()))
            .then_some(crate::ValidationFailure::new(
                "template_incomplete",
                "complete all required template slots",
            ));
        let legacy = (!bypass)
            .then(|| self.validation.rule())
            .flatten()
            .and_then(|rule| rule.check(self.value()).err());
        let configured = self.validators.iter().filter_map(move |rule| {
            if bypass {
                None
            } else if let crate::FieldValidator::Host { id } = *rule {
                self.host_validation.failure(id)
            } else {
                rule.check(self.value()).err()
            }
        });
        template.into_iter().chain(legacy).chain(configured)
    }

    pub fn set_suggestions(&mut self, suggestions: Vec<String>) {
        self.suggestions = suggestions;
    }

    /// Matching suggestions in provider order for the field's current prefix.
    pub fn suggestions(&self) -> impl Iterator<Item = &str> {
        let prefix = &self.value()[..self.cursor()];
        self.suggestions
            .iter()
            .map(String::as_str)
            .filter(move |candidate| self.mode == EditMode::Field && candidate.starts_with(prefix))
    }

    pub fn apply_suggestion(&mut self, index: usize) -> EditEvent {
        let replacement = self.suggestions().nth(index).map(str::to_owned);
        if let Some(replacement) = replacement {
            self.replace(0..self.value().len(), &replacement)
        } else {
            EditEvent::Ignored
        }
    }

    pub fn insert(&mut self, value: &str) -> EditEvent {
        self.replace(self.selection(), value)
    }

    fn replace(&mut self, range: Range<usize>, value: &str) -> EditEvent {
        if self.read_only {
            return EditEvent::ReadOnly;
        }
        let pending = normalize(self.mode, value);
        if let Some(template) = &self.template {
            let (text, position) = match template.edit(self.value(), range, &pending) {
                Ok(result) => result,
                Err(message) => return EditEvent::ValidationError(message),
            };
            if text.len() > DOCUMENT_LIMIT {
                return EditEvent::LimitExceeded;
            }
            if text == self.state.text {
                return if position == self.cursor() && self.selection().is_empty() {
                    EditEvent::Ignored
                } else {
                    self.move_to(position, false);
                    EditEvent::Selection
                };
            }
            self.push_undo(self.state.clone());
            self.redo.clear();
            self.state.text = text;
            self.move_to(position, false);
            self.host_validation.invalidate();
            return EditEvent::Changed;
        }
        if self.state.text.len() - range.len() + pending.len() > DOCUMENT_LIMIT {
            return EditEvent::LimitExceeded;
        }
        if self.state.text[range.clone()] == pending {
            return EditEvent::Ignored;
        }
        self.push_undo(self.state.clone());
        self.redo.clear();
        self.state.text.replace_range(range.clone(), &pending);
        let position = range.start + pending.len();
        // Insertion can merge adjacent graphemes, so recheck the new boundary.
        self.move_to(boundary_at_or_after(&self.state.text, position), false);
        self.host_validation.invalidate();
        EditEvent::Changed
    }

    fn push_undo(&mut self, state: Snapshot) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(state);
    }

    pub fn undo(&mut self) -> EditEvent {
        if self.read_only {
            return EditEvent::ReadOnly;
        }
        if let Some(previous) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.state, previous));
            self.preferred_column = None;
            self.host_validation.invalidate();
            EditEvent::Changed
        } else {
            EditEvent::Ignored
        }
    }

    pub fn redo(&mut self) -> EditEvent {
        if self.read_only {
            return EditEvent::ReadOnly;
        }
        if let Some(next) = self.redo.pop() {
            let previous = std::mem::replace(&mut self.state, next);
            self.push_undo(previous);
            self.preferred_column = None;
            self.host_validation.invalidate();
            EditEvent::Changed
        } else {
            EditEvent::Ignored
        }
    }

    pub fn handle_input(&mut self, input: &InteractionInput) -> EditEvent {
        match input {
            InteractionInput::Paste { text } => self.insert(text),
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } => self.key(key, *modifiers),
            _ => EditEvent::Ignored,
        }
    }

    fn key(&mut self, key: &KeySymbol, modifiers: Modifiers) -> EditEvent {
        if modifiers.control || modifiers.super_key {
            return self.shortcut(key, modifiers.shift);
        }
        if modifiers.alt || modifiers.meta || modifiers.hyper {
            return EditEvent::Ignored;
        }
        let cursor = self.cursor();
        match key {
            KeySymbol::Character(value) if !value.is_control() => self.insert(&value.to_string()),
            KeySymbol::Backspace => {
                let mut range = self.selection();
                if range.is_empty() {
                    range = self.delete_range(true);
                }
                self.replace(range, "")
            }
            KeySymbol::Delete => {
                let mut range = self.selection();
                if range.is_empty() {
                    range = self.delete_range(false);
                }
                self.replace(range, "")
            }
            KeySymbol::Enter if self.mode == EditMode::Field => {
                match self.validation_failures().next() {
                    None => EditEvent::Submitted(self.value().into()),
                    Some(error) => EditEvent::ValidationError(error.message),
                }
            }
            KeySymbol::Enter => {
                let (start, _) = line_bounds(self.value(), cursor);
                let indentation: String = self.value()[start..cursor]
                    .chars()
                    .take_while(|value| matches!(value, ' ' | '\t'))
                    .collect();
                self.insert(&format!("\n{indentation}"))
            }
            KeySymbol::Tab if self.mode == EditMode::Document => self.insert(&self.indent.clone()),
            KeySymbol::Left
            | KeySymbol::Right
            | KeySymbol::Home
            | KeySymbol::End
            | KeySymbol::Up
            | KeySymbol::Down => self.move_cursor(key, modifiers.shift),
            _ => EditEvent::Ignored,
        }
    }

    fn delete_range(&self, backward: bool) -> Range<usize> {
        let cursor = self.cursor();
        let Some(template) = &self.template else {
            return if backward {
                previous_boundary(self.value(), cursor)..cursor
            } else {
                cursor..next_boundary(self.value(), cursor)
            };
        };
        let mut slots = self
            .value()
            .grapheme_indices(true)
            .enumerate()
            .filter(|(index, _)| template.editable(*index));
        let target = if backward {
            slots.take_while(|(_, (offset, _))| *offset < cursor).last()
        } else {
            slots.find(|(_, (offset, _))| *offset >= cursor)
        };
        target.map_or(cursor..cursor, |(_, (offset, text))| {
            offset..offset + text.len()
        })
    }

    fn shortcut(&mut self, key: &KeySymbol, shift: bool) -> EditEvent {
        match key {
            KeySymbol::Character('a' | 'A') => {
                self.preferred_column = None;
                self.state.anchor = 0;
                self.state.cursor = self.state.text.len();
                EditEvent::Selection
            }
            KeySymbol::Character('c' | 'C' | 'x' | 'X') if self.mask.is_some() => {
                EditEvent::ClipboardUnavailable
            }
            KeySymbol::Character('c' | 'C') => {
                EditEvent::Copied(self.state.text[self.selection()].into())
            }
            KeySymbol::Character('x' | 'X') => {
                let range = self.selection();
                let removed = self.state.text[range.clone()].to_owned();
                match self.replace(range, "") {
                    EditEvent::Changed => EditEvent::Cut(removed),
                    event => event,
                }
            }
            KeySymbol::Character('z' | 'Z') if shift => self.redo(),
            KeySymbol::Character('z' | 'Z') => self.undo(),
            KeySymbol::Character('y' | 'Y') => self.redo(),
            _ => EditEvent::Ignored,
        }
    }

    fn move_cursor(&mut self, key: &KeySymbol, extend: bool) -> EditEvent {
        let cursor = self.cursor();
        let selection = self.selection();
        let text = self.value();
        let position = match key {
            KeySymbol::Left if !extend && !selection.is_empty() => selection.start,
            KeySymbol::Right if !extend && !selection.is_empty() => selection.end,
            KeySymbol::Left => self.delete_range(true).start,
            KeySymbol::Right => {
                let next = self.delete_range(false).end;
                self.template
                    .as_ref()
                    .map_or(next, |template| template.next_editable_offset(text, next))
            }
            KeySymbol::Home => line_bounds(text, cursor).0,
            KeySymbol::End => line_bounds(text, cursor).1,
            KeySymbol::Up | KeySymbol::Down => return self.move_vertical(key, extend),
            _ => cursor,
        };
        self.move_to(position, extend);
        EditEvent::Selection
    }

    fn move_vertical(&mut self, key: &KeySymbol, extend: bool) -> EditEvent {
        let cursor = self.cursor();
        let text = self.value();
        let (start, end) = line_bounds(text, cursor);
        let column = self
            .preferred_column
            .unwrap_or_else(|| self.display_columns(&text[start..cursor]));
        let adjacent = match key {
            KeySymbol::Up if start > 0 => Some(start - 1),
            KeySymbol::Down if end < text.len() => Some(end + 1),
            _ => None,
        };
        let position = adjacent.map_or(cursor, |offset| {
            let (start, end) = line_bounds(text, offset);
            start + self.offset_at_column(&text[start..end], column)
        });
        self.move_to(position, extend);
        self.preferred_column = Some(column);
        EditEvent::Selection
    }

    pub(crate) fn move_to(&mut self, position: usize, extend: bool) {
        self.preferred_column = None;
        self.state.cursor = position;
        if !extend {
            self.state.anchor = position;
        }
    }

    pub(crate) fn caret_cells(&self) -> (u16, u16, u16) {
        if let Some(template) = self.template.as_ref().filter(|_| self.mask.is_none()) {
            let display = template.display(self.value());
            let offset = self.template_caret(template, &display);
            let width = display[offset..]
                .graphemes(true)
                .next()
                .map_or(1, |glyph| termite_render::display_symbol(glyph).width());
            return (
                u16::try_from(display[..offset].width()).unwrap_or(u16::MAX),
                0,
                u16::try_from(width.max(1)).unwrap_or(u16::MAX),
            );
        }
        let prefix = &self.value()[..self.cursor()];
        let line = prefix.bytes().filter(|&byte| byte == b'\n').count();
        let tail = prefix.rsplit('\n').next().unwrap_or_default();
        let mut column = self.display_columns(tail);
        if self.line_numbers {
            column += (line + 1).to_string().len() + 3;
        }
        let width = self.value()[self.cursor()..]
            .graphemes(true)
            .next()
            .filter(|glyph| *glyph != "\n")
            .map_or(1, |glyph| self.glyph_width(glyph));
        (
            u16::try_from(column).unwrap_or(u16::MAX),
            u16::try_from(line).unwrap_or(u16::MAX),
            u16::try_from(width.max(1)).unwrap_or(u16::MAX),
        )
    }

    pub(crate) fn scroll_limits(&self, columns: u16, rows: u16) -> (u16, u16) {
        if let Some(template) = self.template.as_ref().filter(|_| self.mask.is_none()) {
            let width = template.display(self.value()).width().saturating_add(1);
            return (
                u16::try_from(width.saturating_sub(usize::from(columns))).unwrap_or(u16::MAX),
                1u16.saturating_sub(rows),
            );
        }
        let mut lines = 0usize;
        let mut width = 0usize;
        for line in self.value().split('\n') {
            lines += 1;
            let line_width = self.display_columns(line);
            let gutter = if self.line_numbers {
                lines.to_string().len() + 3
            } else {
                0
            };
            width = width.max(line_width + gutter + 1);
        }
        (
            u16::try_from(width.saturating_sub(usize::from(columns))).unwrap_or(u16::MAX),
            u16::try_from(lines.saturating_sub(usize::from(rows))).unwrap_or(u16::MAX),
        )
    }

    pub(crate) fn aligned_width(&self) -> u16 {
        if self.value().is_empty() && self.template.is_none() {
            crate::render::text_columns(&self.placeholder).saturating_add(1)
        } else {
            self.scroll_limits(0, 0).0
        }
    }

    /// Convert the model to styled, scrollable text without exposing masked characters.
    pub fn display(
        &self,
        selection_style: TextStyle,
        scroll_x: u16,
        scroll_y: u16,
        rows: u16,
    ) -> RichText {
        self.display_for_widget(selection_style, scroll_x, scroll_y, rows, false)
    }

    pub(crate) fn display_for_widget(
        &self,
        selection_style: TextStyle,
        scroll_x: u16,
        scroll_y: u16,
        rows: u16,
        focused: bool,
    ) -> RichText {
        self.display_view(selection_style, scroll_x, scroll_y, rows, focused, None)
    }

    pub(crate) fn display_wrapped(
        &self,
        selection_style: TextStyle,
        scroll: u16,
        rows: u16,
        focused: bool,
        layout: &EditorLayout,
    ) -> RichText {
        self.display_view(selection_style, 0, scroll, rows, focused, Some(layout))
    }

    fn display_view(
        &self,
        selection_style: TextStyle,
        scroll_x: u16,
        scroll_y: u16,
        rows: u16,
        focused: bool,
        layout: Option<&EditorLayout>,
    ) -> RichText {
        let selection = self.selection();
        if let Some(template) = self.template.as_ref().filter(|_| self.mask.is_none()) {
            let display = template.display(self.value());
            let caret = self.template_caret(template, &display);
            let mut source = self.value().grapheme_indices(true);
            let mut spans = Vec::new();
            for (offset, grapheme) in display.grapheme_indices(true) {
                let selected = source
                    .next()
                    .is_some_and(|(offset, _)| selection.contains(&offset));
                let span = TextSpan::plain(grapheme);
                spans.push(if selected || (focused && offset == caret) {
                    span.styled(selection_style)
                } else {
                    span
                });
            }
            if focused && caret == display.len() {
                spans.push(TextSpan::plain(" ").styled(selection_style));
            }
            return RichText {
                spans,
                overflow: TextOverflow::Clip,
                scroll_x,
                scroll_y,
                rows: Some(rows),
                ..RichText::default()
            };
        }
        let highlights = self
            .syntax
            .filter(|_| self.mask.is_none())
            .map_or_else(Vec::new, |syntax| syntax.highlights(self.value()));
        let mut highlights = highlights.iter().peekable();
        let mut spans = Vec::new();
        if self.state.text.is_empty() {
            spans.push(TextSpan::plain(self.placeholder.clone()));
        } else {
            let mut line = 1;
            let mut visual_rows = layout
                .into_iter()
                .flat_map(|layout| &layout.rows)
                .peekable();
            for (offset, grapheme) in self.state.text.grapheme_indices(true) {
                if let Some(layout) = layout {
                    if let Some(row) = visual_rows.next_if(|row| row.start == offset) {
                        push_editor_row(&mut spans, layout.gutter, row);
                    }
                } else if self.line_numbers
                    && (offset == 0 || self.state.text.as_bytes()[offset - 1] == b'\n')
                {
                    spans.push(TextSpan::plain(format!("{line} │ ")));
                    line += 1;
                }
                if focused && offset == self.cursor() && grapheme == "\n" {
                    spans.push(TextSpan::plain(" ").styled(selection_style));
                }
                let mut value = match self.mask {
                    Some(mask) if grapheme != "\n" => mask.to_string(),
                    _ => grapheme.into(),
                };
                if let Some(layout) = layout
                    && grapheme != "\n"
                    && termite_render::display_symbol(&value).width() > layout.width
                {
                    value = "�".into();
                }
                let mut span = TextSpan::plain(value);
                while highlights
                    .peek()
                    .is_some_and(|(range, _)| range.end <= offset)
                {
                    highlights.next();
                }
                if let Some((range, style)) = highlights.peek()
                    && range.contains(&offset)
                {
                    span.style = *style;
                }
                if selection.contains(&offset) || (focused && offset == self.cursor()) {
                    span.style = selection_style;
                }
                spans.push(span);
            }
            if let Some(layout) = layout {
                if let Some(row) = visual_rows.next() {
                    push_editor_row(&mut spans, layout.gutter, row);
                }
            } else if self.line_numbers && self.state.text.ends_with('\n') {
                spans.push(TextSpan::plain(format!("{line} │ ")));
            }
        }
        if focused && self.cursor() == self.value().len() {
            spans.push(TextSpan::plain(" ").styled(selection_style));
        }
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            scroll_x,
            scroll_y,
            rows: Some(rows),
            ..RichText::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EditorLayout {
    rows: Vec<EditorRow>,
    gutter: usize,
    width: usize,
    end_caret_wrap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EditorRow {
    start: usize,
    end: usize,
    line_number: Option<usize>,
    continuation: bool,
}

impl EditorLayout {
    pub(crate) fn new(editor: &Editor, columns: u16) -> Self {
        let text = editor.value();
        let gutter = if editor.line_numbers {
            let last_line = text.bytes().filter(|&byte| byte == b'\n').count() + 1;
            let width = last_line.to_string().len() + 3;
            if width < usize::from(columns) {
                width
            } else {
                0
            }
        } else {
            0
        };
        // Leave a cell for the caret at the end of the displayed row.
        let width = usize::from(columns).saturating_sub(gutter + 1).max(1);
        let mut layout = Self {
            rows: Vec::new(),
            gutter,
            width,
            end_caret_wrap: usize::from(columns) == gutter + width,
        };
        let mut base = 0;
        for (number, line) in text.split('\n').enumerate() {
            layout.wrap_line(editor, line, base, number + 1);
            base += line.len() + 1;
        }
        layout
    }

    fn wrap_line(&mut self, editor: &Editor, line: &str, base: usize, number: usize) {
        let width = self.width;
        let mut start = 0;
        let mut columns = 0;
        let mut gap = None;
        for (offset, grapheme) in line.grapheme_indices(true) {
            let size = editor.glyph_width(grapheme).min(width);
            if columns != 0 && columns + size > width {
                let (end, carried) = gap.unwrap_or((offset, 0));
                self.push_row(base, start, end, number);
                start = end;
                columns = carried;
                gap = None;
                if columns != 0 && columns + size > width {
                    self.push_row(base, start, offset, number);
                    start = offset;
                    columns = 0;
                }
            }
            columns += size;
            if grapheme == " " && columns <= width {
                gap = Some((offset + grapheme.len(), 0));
            } else if let Some((_, carried)) = &mut gap {
                *carried += size;
            }
        }
        self.push_row(base, start, line.len(), number);
        if self.end_caret_wrap && columns >= width && !line.is_empty() {
            self.push_row(base, line.len(), line.len(), number);
        }
    }

    fn push_row(&mut self, base: usize, start: usize, end: usize, number: usize) {
        self.rows.push(EditorRow {
            start: base + start,
            end: base + end,
            line_number: (start == 0).then_some(number),
            continuation: start != 0,
        });
    }

    pub(crate) fn row_count(&self) -> u16 {
        u16::try_from(self.rows.len()).unwrap_or(u16::MAX)
    }

    pub(crate) fn aligned_width(&self, editor: &Editor, first: u16, rows: u16) -> u16 {
        if editor.value().is_empty() {
            return editor.aligned_width();
        }
        self.rows
            .iter()
            .skip(usize::from(first))
            .take(usize::from(rows))
            .map(|row| {
                let width = editor.value()[row.start..row.end]
                    .graphemes(true)
                    .map(|glyph| editor.glyph_width(glyph).min(self.width))
                    .sum::<usize>();
                self.gutter.saturating_add(width).saturating_add(1)
            })
            .max()
            .unwrap_or(0)
            .min(usize::from(u16::MAX)) as u16
    }

    pub(crate) fn caret_row(&self, cursor: usize) -> u16 {
        u16::try_from(self.row_at(cursor)).unwrap_or(u16::MAX)
    }

    fn row_at(&self, cursor: usize) -> usize {
        self.rows
            .partition_point(|row| row.start <= cursor)
            .saturating_sub(1)
    }

    pub(crate) fn hit(&self, editor: &Editor, row: usize, column: usize) -> Option<usize> {
        let index = row;
        let row = self.rows.get(index)?;
        let column = column.saturating_sub(self.gutter);
        let mut cells = 0;
        for (offset, grapheme) in editor.value()[row.start..row.end].grapheme_indices(true) {
            cells += editor.glyph_width(grapheme).min(self.width);
            if cells > column {
                return Some(row.start + offset);
            }
        }
        Some(
            if self
                .rows
                .get(index + 1)
                .is_some_and(|next| next.start == row.end)
                && row.start < row.end
            {
                previous_boundary(editor.value(), row.end)
            } else {
                row.end
            },
        )
    }

    pub(crate) fn move_cursor(
        &self,
        editor: &mut Editor,
        key: &KeySymbol,
        extend: bool,
        page: u16,
    ) {
        let index = self.row_at(editor.cursor());
        let row = self.rows[index];
        let mut preferred = None;
        let position = match key {
            KeySymbol::Home => row.start,
            KeySymbol::End => row.end,
            KeySymbol::Up | KeySymbol::Down | KeySymbol::PageUp | KeySymbol::PageDown => {
                let next = match key {
                    KeySymbol::PageUp => index.saturating_sub(usize::from(page.max(1))),
                    KeySymbol::PageDown => {
                        (index + usize::from(page.max(1))).min(self.rows.len() - 1)
                    }
                    KeySymbol::Up => index.saturating_sub(1),
                    _ => (index + 1).min(self.rows.len() - 1),
                };
                let column: usize = editor.preferred_column.unwrap_or_else(|| {
                    editor.value()[row.start..editor.cursor()]
                        .graphemes(true)
                        .map(|glyph| editor.glyph_width(glyph).min(self.width))
                        .sum()
                });
                preferred = Some(column);
                (next != index)
                    .then(|| self.hit(editor, next, column + self.gutter))
                    .flatten()
                    .unwrap_or(editor.cursor())
            }
            _ => editor.cursor(),
        };
        editor.move_to(position, extend);
        editor.preferred_column = preferred;
    }
}

impl Editor {
    pub(crate) fn hit_unwrapped(&self, row: usize, column: usize) -> usize {
        let mut base = 0;
        for (index, line) in self.value().split('\n').enumerate() {
            if index == row {
                let gutter = if self.line_numbers && self.template.is_none() {
                    (index + 1).to_string().len() + 3
                } else {
                    0
                };
                let offset = base + self.offset_at_column(line, column.saturating_sub(gutter));
                return self.template.as_ref().map_or(offset, |template| {
                    template.next_editable_offset(self.value(), offset)
                });
            }
            base += line.len() + 1;
        }
        self.value().len()
    }

    fn glyph_width(&self, grapheme: &str) -> usize {
        self.mask.map_or_else(
            || termite_render::display_symbol(grapheme).width(),
            |mask| termite_render::display_symbol(&mask.to_string()).width(),
        )
    }

    fn display_columns(&self, text: &str) -> usize {
        text.graphemes(true)
            .map(|grapheme| self.glyph_width(grapheme))
            .sum()
    }

    fn offset_at_column(&self, text: &str, column: usize) -> usize {
        let mut cells = 0;
        for (offset, grapheme) in text.grapheme_indices(true) {
            cells += self.glyph_width(grapheme);
            if cells > column {
                return offset;
            }
        }
        text.len()
    }
}

fn push_editor_row(spans: &mut Vec<TextSpan>, gutter: usize, row: &EditorRow) {
    if row.continuation {
        spans.push(TextSpan::plain("\n"));
    }
    if gutter > 0 {
        let text = row.line_number.map_or_else(
            || " ".repeat(gutter),
            |number| {
                let digits = gutter - 3;
                format!("{number:>digits$} │ ")
            },
        );
        spans.push(TextSpan::plain(text));
    }
}

fn normalize(mode: EditMode, text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    match mode {
        EditMode::Field => normalized.replace('\n', " "),
        EditMode::Document => normalized,
    }
}

fn previous_boundary(text: &str, offset: usize) -> usize {
    text[..offset]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(offset, _)| offset)
}

fn next_boundary(text: &str, offset: usize) -> usize {
    text[offset..]
        .graphemes(true)
        .next()
        .map_or(offset, |value| offset + value.len())
}

fn boundary_at_or_after(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(index, _)| index)
        .find(|&index| index >= offset)
        .unwrap_or(text.len())
}

fn line_bounds(text: &str, offset: usize) -> (usize, usize) {
    let start = text[..offset].rfind('\n').map_or(0, |start| start + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |end| offset + end);
    (start, end)
}
