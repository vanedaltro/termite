//! Pure, viewport-independent text and selection state.

use std::{collections::VecDeque, ops::Range};

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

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
        match self {
            Self::None => Ok(()),
            Self::Required if value.trim().is_empty() => Err("a value is required"),
            Self::Digits
                if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                Err("enter digits only")
            }
            Self::Length { min, max } if !(min..=max).contains(&value.graphemes(true).count()) => {
                Err("value length is outside the allowed range")
            }
            _ => Ok(()),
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
    pub placeholder: String,
    pub mask: Option<char>,
    pub indent: String,
    pub line_numbers: bool,
    pub syntax: Option<EditorSyntax>,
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
            placeholder: String::new(),
            mask: None,
            indent: "    ".into(),
            line_numbers: false,
            syntax: None,
        }
    }

    pub fn mode(&self) -> EditMode {
        self.mode
    }

    pub(crate) fn retain_state(&mut self, previous: &Self) {
        self.state = previous.state.clone();
        self.undo = previous.undo.clone();
        self.redo = previous.redo.clone();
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
                    range.start = previous_boundary(self.value(), cursor);
                }
                self.replace(range, "")
            }
            KeySymbol::Delete => {
                let mut range = self.selection();
                if range.is_empty() {
                    range.end = next_boundary(self.value(), cursor);
                }
                self.replace(range, "")
            }
            KeySymbol::Enter if self.mode == EditMode::Field => {
                match self.validation.check(self.value()) {
                    Ok(()) => EditEvent::Submitted(self.value().into()),
                    Err(error) => EditEvent::ValidationError(error),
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

    fn shortcut(&mut self, key: &KeySymbol, shift: bool) -> EditEvent {
        match key {
            KeySymbol::Character('a' | 'A') => {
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
            KeySymbol::Left => previous_boundary(text, cursor),
            KeySymbol::Right => next_boundary(text, cursor),
            KeySymbol::Home => line_bounds(text, cursor).0,
            KeySymbol::End => line_bounds(text, cursor).1,
            KeySymbol::Up => vertical_cursor(text, cursor, false),
            KeySymbol::Down => vertical_cursor(text, cursor, true),
            _ => cursor,
        };
        self.move_to(position, extend);
        EditEvent::Selection
    }

    fn move_to(&mut self, position: usize, extend: bool) {
        self.state.cursor = position;
        if !extend {
            self.state.anchor = position;
        }
    }

    pub(crate) fn caret_position(&self) -> (u16, u16) {
        let prefix = &self.value()[..self.cursor()];
        let line = prefix.bytes().filter(|&byte| byte == b'\n').count();
        let tail = prefix.rsplit('\n').next().unwrap_or_default();
        let mut column = match self.mask {
            Some(mask) => tail.graphemes(true).count() * mask.width().unwrap_or(0),
            None => tail.width(),
        };
        if self.line_numbers {
            column += (line + 1).to_string().len() + 3;
        }
        (
            u16::try_from(column).unwrap_or(u16::MAX),
            u16::try_from(line).unwrap_or(u16::MAX),
        )
    }

    pub(crate) fn scroll_limits(&self, columns: u16, rows: u16) -> (u16, u16) {
        let mut lines = 0usize;
        let mut width = 0usize;
        for line in self.value().split('\n') {
            lines += 1;
            let line_width = match self.mask {
                Some(mask) => line.graphemes(true).count() * mask.width().unwrap_or(0),
                None => line.width(),
            };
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
        let selection = self.selection();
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
            for (offset, grapheme) in self.state.text.grapheme_indices(true) {
                if self.line_numbers
                    && (offset == 0 || self.state.text.as_bytes()[offset - 1] == b'\n')
                {
                    spans.push(TextSpan::plain(format!("{line} │ ")));
                    line += 1;
                }
                if focused && offset == self.cursor() && grapheme == "\n" {
                    spans.push(TextSpan::plain(" ").styled(selection_style));
                }
                let value = match self.mask {
                    Some(mask) if grapheme != "\n" => mask.to_string(),
                    _ => grapheme.into(),
                };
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
            if self.line_numbers && self.state.text.ends_with('\n') {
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

fn vertical_cursor(text: &str, offset: usize, down: bool) -> usize {
    let (start, end) = line_bounds(text, offset);
    let column = text[start..offset].graphemes(true).count();
    let (before, after) = if down && end < text.len() {
        line_bounds(text, end + 1)
    } else if !down && start > 0 {
        line_bounds(text, start - 1)
    } else {
        return offset;
    };
    text[before..after]
        .grapheme_indices(true)
        .nth(column)
        .map_or(after, |(column, _)| before + column)
}
