//! Pure, viewport-independent text and selection state.

use std::{collections::VecDeque, num::NonZeroU16, ops::Range};

use unicode_segmentation::UnicodeSegmentation;

use termite_render::text;

use crate::{
    AttributedRichText, AttributedTextSpan, EditorSyntax, InteractionInput, KeyPhase, KeySymbol,
    Modifiers, RichText, TextSpan, TextStyle,
    parts::{Part, PartStyle, WidgetParts},
    syntax::SyntaxToken,
    syntax_profile::SyntaxPaint,
};

mod bidi;

const HISTORY_LIMIT: usize = 64;
/// Subdued text for the suffix of a provider completion.
const COMPLETION_PREVIEW: TextStyle = TextStyle {
    foreground: Some(crate::Color::Indexed(8)),
    background: None,
    bold: None,
};
const DOCUMENT_LIMIT: usize = 1 << 20;
pub(crate) const DEFAULT_DOCUMENT_TAB_WIDTH: NonZeroU16 = NonZeroU16::new(4).unwrap();

/// What the Tab key does in a document editor.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentTabMode {
    /// Insert the editor's configured indent.
    #[default]
    Indent,
    /// Insert one literal tab byte.
    Literal,
    /// Insert spaces through the next document tab stop.
    Spaces,
    /// Route Tab and Shift+Tab through focus traversal.
    Focus,
}

/// Whether an [`Editor`] holds one line or a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditMode {
    /// One line: line breaks become spaces and Enter submits.
    Field,
    /// Multiple lines: Enter inserts a line break.
    Document,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    anchor: usize,
    cursor: usize,
}

/// What an edit did.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EditEvent {
    /// Nothing changed.
    Ignored,
    /// Only the caret or selection moved.
    Selection,
    /// The text changed.
    Changed,
    /// The selection was copied; it holds the copied text.
    Copied(String),
    /// The selection was cut; it holds the removed text.
    Cut(String),
    /// Copy and cut are refused in a masked field.
    ClipboardUnavailable,
    /// Enter submitted a valid field; it holds the value.
    Submitted(String),
    /// The editor is read-only.
    ReadOnly,
    /// The edit would exceed the size limit.
    LimitExceeded,
    /// The field's input restriction rejected the edit and kept the previous state.
    Restricted,
    /// The edit or submission failed validation, with this message.
    ValidationError(&'static str),
}

/// A built-in validation rule for a field.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Validation {
    /// No rule.
    #[default]
    None,
    /// The value must not be empty.
    Required,
    /// The value must be digits only.
    Digits,
    /// The value's length must lie within a range.
    Length {
        /// The fewest grapheme clusters allowed.
        min: usize,
        /// The most grapheme clusters allowed.
        max: usize,
    },
}

impl Validation {
    /// Check `value` against the rule, returning the failure message.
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

/// A text editor's value, caret, selection, history and options.
///
/// Mount it with [`Widget::editor`](crate::Widget::editor) or edit it directly.
///
/// ```
/// use termite::{EditEvent, EditMode, Editor};
///
/// let mut editor = Editor::new(EditMode::Field, "Hello");
/// assert_eq!(editor.cursor(), 5);
/// assert_eq!(editor.insert(", world"), EditEvent::Changed);
/// assert_eq!(editor.value(), "Hello, world");
/// assert_eq!(editor.undo(), EditEvent::Changed);
/// assert_eq!(editor.value(), "Hello");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    mode: EditMode,
    state: Snapshot,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    suggestions: Vec<String>,
    completion: Option<crate::field_completion::Completion>,
    /// Highest completion revision ever issued, kept across provider removal
    /// so a re-added provider never reuses a revision an old ticket carries.
    completion_revision: u64,
    suggestion_menu: Option<crate::field_suggestion_menu::MenuState>,
    /// Refuse edits while still allowing selection and copying.
    pub read_only: bool,
    /// A built-in validation rule.
    pub validation: Validation,
    validators: Vec<crate::FieldValidator>,
    host_validation: crate::field_validation::HostValidation,
    allow_empty: bool,
    validate_on: Vec<crate::ValidationTrigger>,
    template: Option<crate::InputTemplate>,
    restriction: Option<crate::FieldRestriction>,
    /// Text shown while the value is empty.
    pub placeholder: String,
    /// Draw every character as this mask, as in a password field.
    pub mask: Option<char>,
    /// The text Tab inserts in a document in the indent tab mode; four spaces by default.
    pub indent: String,
    /// Show line numbers in a document.
    pub line_numbers: bool,
    /// Wrap long lines at the editor's width.
    pub soft_wrap: bool,
    /// Claim Ctrl/Alt+Left/Right, Ctrl/Alt+Backspace/Delete and the readline
    /// Alt+B/F/D for word movement and deletion. Off by default, so these
    /// keys stay free for application bindings as before.
    pub word_movement: bool,
    tab_width: NonZeroU16,
    tab_mode: DocumentTabMode,
    /// A built-in syntax highlighter.
    pub syntax: Option<EditorSyntax>,
    /// Optional style for every cell of the caret's source line, painted to
    /// the editor's right edge. Selection and the visible caret take priority.
    pub cursor_line: Option<TextStyle>,
    /// Optional style for a bracket after the caret and its matching partner
    /// while nothing is selected.
    pub matching_bracket: Option<TextStyle>,
    /// Blink the focused caret on the session clock unless the editor is
    /// read-only or the session prefers reduced motion.
    pub caret_blink: bool,
    /// A session syntax profile name. When set it replaces `syntax` paint.
    pub syntax_profile: Option<String>,
    pub(crate) scroll_anchor: ScrollAnchor,
    preferred_column: Option<usize>,
    /// Uncommitted input-method text shown at the caret.
    preedit: Option<Preedit>,
    /// The preedit cells of a paint copy made by [`Editor::with_preedit`].
    preedit_paint: Option<Range<usize>>,
    /// How Left and Right move on lines with right-to-left text while the
    /// session reorders bidirectional text (ABI 1.145).
    pub caret_movement: crate::CaretMovement,
}

/// Uncommitted input-method composition text of a field or editor.
///
/// The preedit is shown at the caret, replacing the selection on screen,
/// but it is not part of the value: undo history, validation and `changed`
/// events never see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preedit {
    /// The composition text.
    pub text: String,
    /// The composition caret, a UTF-8 byte offset into `text` at a
    /// grapheme boundary.
    pub caret: usize,
}

impl Preedit {
    /// A preedit with its caret clamped to a grapheme boundary of `text`;
    /// `None` puts the caret at the end.
    pub fn new(text: impl Into<String>, caret: Option<usize>) -> Self {
        let text = text.into();
        let caret = caret.map_or(text.len(), |caret| {
            if caret >= text.len() {
                text.len()
            } else {
                boundary_at_or_before(&text, caret)
            }
        });
        Self { text, caret }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollAnchor {
    Initial,
    Caret,
    Manual,
}

impl Editor {
    /// An editor in `mode` holding `value`, with the caret at the end.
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
            completion: None,
            completion_revision: 0,
            suggestion_menu: None,
            read_only: false,
            validation: Validation::None,
            validators: Vec::new(),
            host_validation: crate::field_validation::HostValidation::default(),
            allow_empty: false,
            validate_on: Vec::new(),
            template: None,
            restriction: None,
            placeholder: String::new(),
            mask: None,
            indent: "    ".into(),
            line_numbers: false,
            soft_wrap: false,
            word_movement: false,
            tab_width: DEFAULT_DOCUMENT_TAB_WIDTH,
            tab_mode: DocumentTabMode::Indent,
            syntax: None,
            cursor_line: None,
            matching_bracket: None,
            caret_blink: false,
            syntax_profile: None,
            scroll_anchor: ScrollAnchor::Initial,
            preferred_column: None,
            preedit: None,
            preedit_paint: None,
            caret_movement: crate::CaretMovement::Visual,
        }
    }

    /// Whether the editor holds one line or a document.
    pub fn mode(&self) -> EditMode {
        self.mode
    }

    /// Configure literal tab stops and the Tab key's action for a document.
    pub fn set_document_tabs(
        &mut self,
        width: NonZeroU16,
        mode: DocumentTabMode,
    ) -> Result<(), &'static str> {
        if self.mode != EditMode::Document {
            return Err("tab options require a document editor");
        }
        if width != self.tab_width {
            self.preferred_column = None;
        }
        self.tab_width = width;
        self.tab_mode = mode;
        Ok(())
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
        if self.mode == previous.mode && self.template == previous.template {
            self.state = previous.state.clone();
            self.undo = previous.undo.clone();
            self.redo = previous.redo.clone();
            self.scroll_anchor = previous.scroll_anchor;
            self.preferred_column = if self.tab_width == previous.tab_width {
                previous.preferred_column
            } else {
                None
            };
            if !self.read_only {
                self.preedit.clone_from(&previous.preedit);
            }
        }
        self.retain_completion(previous);
        if let (Some(menu), Some(old)) = (&mut self.suggestion_menu, previous.suggestion_menu)
            && menu.config == old.config
        {
            *menu = old;
        }
    }

    /// Keep an unchanged provider's revision, pending request and cache. A
    /// replaced or re-added provider starts after every revision issued
    /// before, so earlier tickets stay stale.
    fn retain_completion(&mut self, previous: &Self) {
        self.completion_revision = previous.issued_completion_revision();
        let Some(config) = self.completion.as_ref().map(|state| state.config()) else {
            return;
        };
        match &previous.completion {
            Some(old) if old.config() == config => self.completion = Some(old.clone()),
            _ => {
                self.completion = Some(crate::field_completion::Completion::new(
                    config,
                    self.next_completion_revision(),
                    &self.state.text,
                ));
            }
        }
    }

    /// The highest completion revision this editor has issued.
    fn issued_completion_revision(&self) -> u64 {
        self.completion
            .as_ref()
            .map_or(self.completion_revision, |state| {
                state.revision().max(self.completion_revision)
            })
    }

    fn next_completion_revision(&self) -> u64 {
        self.issued_completion_revision()
            .checked_add(1)
            .expect("completion revisions exhausted")
    }

    /// The text.
    pub fn value(&self) -> &str {
        &self.state.text
    }
    /// Cursor byte offset at a grapheme boundary.
    pub fn cursor(&self) -> usize {
        self.state.cursor
    }
    /// The selected byte range; empty when nothing is selected.
    pub fn selection(&self) -> Range<usize> {
        self.state.anchor.min(self.state.cursor)..self.state.anchor.max(self.state.cursor)
    }

    /// The cursor as a cluster index: the number of grapheme clusters before it.
    pub fn cursor_grapheme(&self) -> usize {
        text::clusters(&self.value()[..self.cursor()]).count()
    }

    /// The selection as a range of cluster indices.
    pub fn selection_graphemes(&self) -> Range<usize> {
        let selection = self.selection();
        let start = text::clusters(&self.value()[..selection.start]).count();
        start..start + text::clusters(&self.value()[selection]).count()
    }

    /// The caret's display column on its source line, in cells under the
    /// active width profile: document tabs expand to their tab stop, a masked
    /// field counts mask glyphs and a template field counts its formatted
    /// display. The line-number gutter and soft-wrapped rows are not counted.
    pub fn cursor_column(&self) -> usize {
        if self.template.is_some() && self.mask.is_none() {
            return usize::from(self.caret_cells().0);
        }
        let prefix = &self.value()[..self.cursor()];
        self.display_columns(prefix.rsplit('\n').next().unwrap_or_default())
    }

    /// Install a compiled field mask and format the current value with it.
    pub fn set_template(&mut self, template: crate::InputTemplate) -> Result<(), &'static str> {
        if self.mode != EditMode::Field || self.mask.is_some() {
            return Err("templates require a field without password masking");
        }
        if self.completion.is_some() {
            return Err("completion providers require a field without a template");
        }
        if self.restriction.is_some() {
            return Err("input restrictions require a field without a template");
        }
        if self.suggestion_menu.is_some() {
            return Err("suggestion menus require a field without a template");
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

    /// The template display shared by measurement, paint, scrolling and hits.
    fn template_display(&self, template: &crate::InputTemplate) -> String {
        template.display_with(self.value(), &self.placeholder)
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

    /// Whether a validator requires a value.
    pub(crate) fn required(&self) -> bool {
        self.validators
            .iter()
            .any(|rule| matches!(rule, crate::FieldValidator::Required))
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

    /// Configure an opt-in restriction that rejects disallowed edits.
    ///
    /// The current value is kept even when the restriction would reject it.
    pub fn set_restriction(
        &mut self,
        restriction: Option<crate::FieldRestriction>,
    ) -> Result<(), &'static str> {
        if restriction.is_some() && (self.mode != EditMode::Field || self.template.is_some()) {
            return Err("input restrictions require a field without a template");
        }
        self.restriction = restriction;
        Ok(())
    }

    /// The configured input restriction.
    pub fn restriction(&self) -> Option<&crate::FieldRestriction> {
        self.restriction.as_ref()
    }

    /// Configure an opt-in host completion provider for a field.
    ///
    /// Reconfiguring an identical provider keeps its pending request and cache.
    pub fn set_completion(
        &mut self,
        completion: Option<crate::FieldCompletion>,
    ) -> Result<(), &'static str> {
        let Some(config) = completion else {
            self.completion_revision = self.issued_completion_revision();
            self.completion = None;
            return Ok(());
        };
        if self.mode != EditMode::Field || self.template.is_some() {
            return Err("completion providers require a field without a template");
        }
        if !config.valid() {
            return Err("completion cache exceeds its limit");
        }
        if self
            .completion
            .as_ref()
            .is_some_and(|state| state.config() == config)
        {
            return Ok(());
        }
        let revision = self.next_completion_revision();
        self.completion = Some(crate::field_completion::Completion::new(
            config,
            revision,
            self.value(),
        ));
        Ok(())
    }

    /// The configured completion provider.
    pub fn completion(&self) -> Option<crate::FieldCompletion> {
        self.completion.as_ref().map(|state| state.config())
    }

    /// The current provider result, its revision and the displayed suffix.
    pub fn completion_state(&self) -> Option<crate::FieldCompletionState> {
        self.completion.as_ref().map(|state| state.state())
    }

    pub(crate) fn completion_request(
        &self,
        generation: u64,
    ) -> Option<crate::FieldCompletionRequest> {
        self.completion.as_ref()?.request(generation, self.value())
    }

    pub(crate) fn finish_completion(
        &mut self,
        ticket: crate::FieldCompletionTicket,
        completion: Option<String>,
    ) -> Result<bool, ()> {
        let completion = completion.map(|text| normalize(self.mode, &text));
        if completion
            .as_ref()
            .is_some_and(|text| text.len() > DOCUMENT_LIMIT)
        {
            return Err(());
        }
        let Some(state) = &mut self.completion else {
            return Ok(false);
        };
        Ok(state.finish(ticket, &self.state.text, completion))
    }

    /// The canonical completion and painted suffix of a visible preview.
    fn completion_preview(&self) -> Option<(&str, &str)> {
        self.completion.as_ref()?.visible()
    }

    /// Replace the suggestions the editor offers.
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

    /// Configure an opt-in floating suggestion menu for a field.
    ///
    /// Masked fields, fields with a template and document editors are rejected.
    /// Reconfiguring with the same options keeps the menu's open state.
    pub fn set_suggestion_menu(
        &mut self,
        menu: Option<crate::FieldSuggestionMenu>,
    ) -> Result<(), &'static str> {
        let Some(config) = menu else {
            self.suggestion_menu = None;
            return Ok(());
        };
        if self.mode != EditMode::Field || self.template.is_some() || self.mask.is_some() {
            return Err("suggestion menus require an unmasked field without a template");
        }
        if self
            .suggestion_menu
            .is_none_or(|state| state.config != config)
        {
            self.suggestion_menu = Some(crate::field_suggestion_menu::MenuState::new(config));
        }
        Ok(())
    }

    /// The configured suggestion menu.
    pub fn suggestion_menu(&self) -> Option<crate::FieldSuggestionMenu> {
        self.suggestion_menu.map(|state| state.config)
    }

    /// Candidates a suggestion menu offers for the current value: the
    /// provider's visible completion first, then matching static suggestions
    /// in their configured order. Duplicates and the current value are left out.
    pub fn suggestion_menu_candidates(&self) -> Vec<String> {
        let mut candidates: Vec<String> = Vec::new();
        let provider = self.completion_preview().map(|(text, _)| text);
        for candidate in provider.into_iter().chain(self.suggestions()) {
            if candidate != self.value() && !candidates.iter().any(|seen| seen == candidate) {
                candidates.push(candidate.to_owned());
            }
        }
        candidates
    }

    /// The menu's runtime state when it can show on this field. A mask added
    /// after configuration, or read-only mode, keeps the menu closed.
    pub(crate) fn suggestion_menu_state(&self) -> Option<&crate::field_suggestion_menu::MenuState> {
        self.suggestion_menu
            .as_ref()
            .filter(|_| self.mask.is_none() && self.template.is_none() && !self.read_only)
    }

    pub(crate) fn suggestion_menu_state_mut(
        &mut self,
    ) -> Option<&mut crate::field_suggestion_menu::MenuState> {
        let usable = self.mask.is_none() && self.template.is_none() && !self.read_only;
        self.suggestion_menu.as_mut().filter(|_| usable)
    }

    /// Open the menu after an edit with its first candidate highlighted. An
    /// emptied field closes it.
    pub(crate) fn reopen_suggestion_menu(&mut self) {
        let open = !self.value().is_empty();
        if let Some(state) = self.suggestion_menu_state_mut() {
            state.reset(open);
        }
    }

    /// Close the suggestion menu. Returns whether it was open.
    pub(crate) fn close_suggestion_menu(&mut self) -> bool {
        match &mut self.suggestion_menu {
            Some(state) if state.open => {
                state.reset(false);
                true
            }
            _ => false,
        }
    }

    /// Replace the value with a menu candidate and put the caret at its end.
    pub(crate) fn accept_menu_candidate(&mut self, candidate: &str) -> EditEvent {
        let event = self.replace(0..self.value().len(), candidate);
        if event == EditEvent::Changed {
            let end = self.value().len();
            self.move_to(end, false);
        }
        event
    }

    /// Replace the whole value with the suggestion at `index`. Ignored when there is none.
    pub fn apply_suggestion(&mut self, index: usize) -> EditEvent {
        let replacement = self.suggestions().nth(index).map(str::to_owned);
        if let Some(replacement) = replacement {
            self.replace(0..self.value().len(), &replacement)
        } else {
            EditEvent::Ignored
        }
    }

    /// Replace the selection with `value` as one edit.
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
            self.value_changed();
            return EditEvent::Changed;
        }
        if self.state.text.len() - range.len() + pending.len() > DOCUMENT_LIMIT {
            return EditEvent::LimitExceeded;
        }
        if self.state.text[range.clone()] == pending {
            return EditEvent::Ignored;
        }
        if let Some(restriction) = &self.restriction {
            let mut candidate = self.state.text.clone();
            candidate.replace_range(range.clone(), &pending);
            if !restriction.allows(&candidate) {
                return EditEvent::Restricted;
            }
        }
        self.push_undo(self.state.clone());
        self.redo.clear();
        self.state.text.replace_range(range.clone(), &pending);
        let position = range.start + pending.len();
        // Insertion can merge adjacent graphemes, so recheck the new boundary.
        self.move_to(boundary_at_or_after(&self.state.text, position), false);
        self.value_changed();
        EditEvent::Changed
    }

    fn value_changed(&mut self) {
        self.host_validation.invalidate();
        if let Some(completion) = &mut self.completion {
            completion.invalidate(&self.state.text);
        }
    }

    fn push_undo(&mut self, state: Snapshot) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(state);
    }

    /// Undo the last edit.
    pub fn undo(&mut self) -> EditEvent {
        if self.read_only {
            return EditEvent::ReadOnly;
        }
        if let Some(previous) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.state, previous));
            self.preferred_column = None;
            self.value_changed();
            EditEvent::Changed
        } else {
            EditEvent::Ignored
        }
    }

    /// Redo the last undone edit.
    pub fn redo(&mut self) -> EditEvent {
        if self.read_only {
            return EditEvent::ReadOnly;
        }
        if let Some(next) = self.redo.pop() {
            let previous = std::mem::replace(&mut self.state, next);
            self.push_undo(previous);
            self.preferred_column = None;
            self.value_changed();
            EditEvent::Changed
        } else {
            EditEvent::Ignored
        }
    }

    /// Apply one input as an edit, caret movement or clipboard action.
    pub fn handle_input(&mut self, input: &InteractionInput) -> EditEvent {
        match input {
            InteractionInput::Paste { text } | InteractionInput::Text { text } => self.insert(text),
            InteractionInput::Compose { phase, text, caret } => self.compose(*phase, text, *caret),
            // While a composition is open, keys belong to the input method:
            // Escape cancels it and every other key is ignored.
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                ..
            } if self.preedit.is_some() => {
                if *key == KeySymbol::Escape {
                    self.cancel_preedit();
                    EditEvent::Selection
                } else {
                    EditEvent::Ignored
                }
            }
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } => self.key(key, *modifiers),
            _ => EditEvent::Ignored,
        }
    }

    /// The open input-method composition, if any.
    pub fn preedit(&self) -> Option<&Preedit> {
        self.preedit.as_ref()
    }

    /// Apply one input-method composition step.
    ///
    /// `Start` and `Update` set the preedit (`caret` is a byte offset into
    /// `text`, the end when `None`) and return [`EditEvent::Selection`]
    /// when the shown preedit changed. `Commit` drops the preedit and
    /// inserts `text` over the selection as one undo step, returning the
    /// insertion's event (an empty commit only ends the composition).
    /// `Cancel` drops the preedit. A read-only editor never composes.
    pub fn compose(
        &mut self,
        phase: crate::ComposePhase,
        text: &str,
        caret: Option<usize>,
    ) -> EditEvent {
        use crate::ComposePhase;
        match phase {
            ComposePhase::Start | ComposePhase::Update => {
                if self.read_only {
                    return EditEvent::ReadOnly;
                }
                let preedit = Some(Preedit::new(text, caret));
                if self.preedit == preedit {
                    return EditEvent::Ignored;
                }
                self.preedit = preedit;
                EditEvent::Selection
            }
            ComposePhase::Commit => {
                let had = self.preedit.take().is_some();
                if text.is_empty() {
                    return if had {
                        EditEvent::Selection
                    } else {
                        EditEvent::Ignored
                    };
                }
                match self.insert(text) {
                    EditEvent::Ignored if had => EditEvent::Selection,
                    event => event,
                }
            }
            ComposePhase::Cancel => {
                if self.cancel_preedit() {
                    EditEvent::Selection
                } else {
                    EditEvent::Ignored
                }
            }
        }
    }

    /// Drop the open composition. Returns whether one was open.
    pub fn cancel_preedit(&mut self) -> bool {
        self.preedit.take().is_some()
    }

    /// A paint copy with the preedit shown at the caret in place of the
    /// selection, or `None` without a composition. The copy carries no
    /// undo history; its caret sits at the preedit caret and its
    /// [`Self::preedit_paint`] range marks the preedit cells.
    pub(crate) fn with_preedit(&self) -> Option<Self> {
        let preedit = self.preedit.as_ref()?;
        let selection = self.selection();
        let mut copy = Self {
            mode: self.mode,
            state: self.state.clone(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            suggestions: Vec::new(),
            completion: None,
            completion_revision: self.completion_revision,
            suggestion_menu: None,
            read_only: self.read_only,
            validation: self.validation,
            validators: Vec::new(),
            host_validation: crate::field_validation::HostValidation::default(),
            allow_empty: self.allow_empty,
            validate_on: Vec::new(),
            template: self.template.clone(),
            restriction: None,
            placeholder: self.placeholder.clone(),
            mask: self.mask,
            indent: self.indent.clone(),
            line_numbers: self.line_numbers,
            soft_wrap: self.soft_wrap,
            word_movement: self.word_movement,
            tab_width: self.tab_width,
            tab_mode: self.tab_mode,
            syntax: self.syntax,
            cursor_line: self.cursor_line,
            matching_bracket: self.matching_bracket,
            caret_blink: self.caret_blink,
            syntax_profile: self.syntax_profile.clone(),
            scroll_anchor: self.scroll_anchor,
            preferred_column: None,
            preedit: None,
            preedit_paint: None,
            caret_movement: self.caret_movement,
        };
        // The copy is measured like the editor itself, under the active
        // width profile (B.3), so the preedit cells follow the profile too.
        if let Some(template) = &self.template {
            // A template shows the slots the preedit would fill, if it fits.
            let pending = normalize(self.mode, &preedit.text);
            if let Ok((text, position)) = template.edit(self.value(), selection.clone(), &pending)
                && text.len() <= DOCUMENT_LIMIT
            {
                let start = selection.start.min(position);
                copy.state = Snapshot {
                    text,
                    cursor: position,
                    anchor: position,
                };
                copy.preedit_paint = Some(start..position);
            }
            return Some(copy);
        }
        let text = normalize(self.mode, &preedit.text);
        let caret = normalize(self.mode, &preedit.text[..preedit.caret]).len();
        copy.state.text.replace_range(selection.clone(), &text);
        let start = selection.start;
        let caret = boundary_at_or_after(&copy.state.text, start + caret);
        copy.state.cursor = caret;
        copy.state.anchor = caret;
        copy.preedit_paint = Some(start..start + text.len());
        Some(copy)
    }

    fn key(&mut self, key: &KeySymbol, modifiers: Modifiers) -> EditEvent {
        if let Some(event) = self.template_group_key(key, modifiers) {
            return event;
        }
        if let Some(event) = self.word_key(key, modifiers) {
            return event;
        }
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
            KeySymbol::Tab if self.mode == EditMode::Document && !modifiers.shift => {
                self.insert_tab()
            }
            KeySymbol::Right
                if !modifiers.shift
                    && !self.read_only
                    && self.selection().is_empty()
                    && cursor == self.value().len()
                    && self.completion_preview().is_some() =>
            {
                let (completion, _) = self.completion_preview().expect("visible completion");
                let completion = completion.to_owned();
                self.replace(0..self.value().len(), &completion)
            }
            KeySymbol::Left
            | KeySymbol::Right
            | KeySymbol::Home
            | KeySymbol::End
            | KeySymbol::Up
            | KeySymbol::Down => self.move_cursor(key, modifiers.shift),
            _ => EditEvent::Ignored,
        }
    }

    /// Group navigation and deletion between template separator runs.
    fn template_group_key(&mut self, key: &KeySymbol, modifiers: Modifiers) -> Option<EditEvent> {
        if self.template.is_none() || modifiers.super_key || modifiers.meta || modifiers.hyper {
            return None;
        }
        let only_control = modifiers.control && !modifiers.alt;
        Some(match key {
            KeySymbol::Left | KeySymbol::Right if only_control => {
                self.move_group(*key == KeySymbol::Right, modifiers.shift)
            }
            KeySymbol::Character('w' | 'W') if only_control && !modifiers.shift => {
                self.clear_group(true)
            }
            KeySymbol::Backspace if modifiers.control != modifiers.alt && !modifiers.shift => {
                self.clear_group(false)
            }
            _ => return None,
        })
    }

    /// Word movement and deletion (UAX #29 word boundaries), when
    /// [`Self::word_movement`] is on.
    ///
    /// Ctrl or Alt (not both) with Left/Right moves by word, Shift extends the
    /// selection; with Backspace/Delete it deletes to the previous word start
    /// or the next word end. Alt+B, Alt+F and Alt+D are the readline forms
    /// that macOS terminals send for Option+Left, Option+Right and
    /// Option+Delete. Templates keep their group rules instead.
    fn word_key(&mut self, key: &KeySymbol, modifiers: Modifiers) -> Option<EditEvent> {
        if !self.word_movement
            || self.template.is_some()
            || modifiers.super_key
            || modifiers.meta
            || modifiers.hyper
            || modifiers.control == modifiers.alt
        {
            return None;
        }
        let alt = modifiers.alt;
        Some(match key {
            KeySymbol::Left => self.move_word(false, modifiers.shift),
            KeySymbol::Right => self.move_word(true, modifiers.shift),
            KeySymbol::Character('b' | 'B') if alt => self.move_word(false, modifiers.shift),
            KeySymbol::Character('f' | 'F') if alt => self.move_word(true, modifiers.shift),
            KeySymbol::Backspace => self.delete_word(false),
            KeySymbol::Delete => self.delete_word(true),
            KeySymbol::Character('d') if alt && !modifiers.shift => self.delete_word(true),
            _ => return None,
        })
    }

    /// The previous word start (`forward` false) or the next word end from the
    /// cursor. A masked field reveals no word structure, so it moves to the
    /// start or end of the line.
    fn word_target(&self, forward: bool) -> usize {
        let text = self.value();
        let cursor = self.cursor();
        if self.mask.is_some() {
            let (start, end) = line_bounds(text, cursor);
            return if forward { end } else { start };
        }
        if forward {
            word_end_after(text, cursor)
        } else {
            word_start_before(text, cursor)
        }
    }

    fn move_word(&mut self, forward: bool, extend: bool) -> EditEvent {
        let position = self.word_target(forward);
        self.move_to(position, extend);
        EditEvent::Selection
    }

    fn delete_word(&mut self, forward: bool) -> EditEvent {
        let mut range = self.selection();
        if range.is_empty() {
            let cursor = self.cursor();
            let target = self.word_target(forward);
            range = cursor.min(target)..cursor.max(target);
        }
        if range.is_empty() {
            return EditEvent::Ignored;
        }
        self.replace(range, "")
    }

    /// Byte offsets of the start, each editable group start, and the end.
    fn group_boundaries(&self) -> Vec<usize> {
        let Some(template) = &self.template else {
            return Vec::new();
        };
        let text = self.value();
        let mut boundaries: Vec<usize> = std::iter::once(0)
            .chain(
                template
                    .group_starts()
                    .map(|index| template_offset(text, index)),
            )
            .chain(std::iter::once(text.len()))
            .collect();
        boundaries.dedup();
        boundaries
    }

    fn move_group(&mut self, forward: bool, extend: bool) -> EditEvent {
        let cursor = self.cursor();
        let boundaries = self.group_boundaries();
        let position = if forward {
            boundaries.into_iter().find(|&offset| offset > cursor)
        } else {
            boundaries.into_iter().rev().find(|&offset| offset < cursor)
        };
        self.move_to(position.unwrap_or(cursor), extend);
        EditEvent::Selection
    }

    /// Clear slots back to the group start, or forward to the group end.
    fn clear_group(&mut self, backward: bool) -> EditEvent {
        let selection = self.selection();
        if !selection.is_empty() {
            return self.replace(selection, "");
        }
        let Some(template) = &self.template else {
            return EditEvent::Ignored;
        };
        let text = self.value();
        let cursor = self.cursor();
        let index = text[..cursor].graphemes(true).count();
        let start = if backward {
            let mut starts = template.group_starts().filter(|&start| start <= index);
            let current = starts.next_back();
            match current {
                Some(start) if start < index => start,
                Some(_) => starts.next_back().unwrap_or(index),
                None => index,
            }
        } else {
            index
        };
        let end = if backward {
            index
        } else {
            template.group_end(index)
        };
        let range = template_offset(text, start)..template_offset(text, end);
        self.replace(range, "")
    }

    fn insert_tab(&mut self) -> EditEvent {
        match self.tab_mode {
            DocumentTabMode::Indent => self.insert(&self.indent.clone()),
            DocumentTabMode::Literal => self.insert("\t"),
            DocumentTabMode::Spaces => {
                let offset = self.selection().start;
                let (start, _) = line_bounds(self.value(), offset);
                let column = self.display_columns(&self.value()[start..offset]);
                self.insert(&" ".repeat(self.tab_padding(column)))
            }
            DocumentTabMode::Focus => EditEvent::Ignored,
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
        if matches!(key, KeySymbol::Left | KeySymbol::Right)
            && (extend || self.selection().is_empty())
            && let Some(position) = bidi::visual_step(self, key)
        {
            self.move_to(position, extend);
            return EditEvent::Selection;
        }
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
        if let Some(cells) = bidi::caret_cells(self, 0) {
            return cells;
        }
        if let Some(template) = self.template.as_ref().filter(|_| self.mask.is_none()) {
            let display = self.template_display(template);
            let offset = self.template_caret(template, &display);
            let width = display[offset..]
                .graphemes(true)
                .next()
                .map_or(1, cluster_cells);
            return (
                u16::try_from(text_cells(&display[..offset])).unwrap_or(u16::MAX),
                0,
                u16::try_from(width.max(1)).unwrap_or(u16::MAX),
            );
        }
        let prefix = &self.value()[..self.cursor()];
        let line = prefix.bytes().filter(|&byte| byte == b'\n').count();
        let tail = prefix.rsplit('\n').next().unwrap_or_default();
        let text_column = self.display_columns(tail);
        let mut column = text_column;
        column += self.unwrapped_gutter();
        let width = self.value()[self.cursor()..]
            .graphemes(true)
            .next()
            .filter(|glyph| *glyph != "\n")
            .map_or(1, |glyph| self.glyph_width(glyph, text_column));
        (
            u16::try_from(column).unwrap_or(u16::MAX),
            u16::try_from(line).unwrap_or(u16::MAX),
            u16::try_from(width.max(1)).unwrap_or(u16::MAX),
        )
    }

    /// Visible display rows, relative to the viewport, of the caret's document line.
    pub(crate) fn cursor_line_rows(
        &self,
        layout: Option<&EditorLayout>,
        scroll: u16,
        rows: u16,
    ) -> Range<u16> {
        let (first, last) = match layout {
            Some(layout) => {
                let (start, end) = line_bounds(self.value(), self.cursor());
                (layout.row_at(start), layout.row_at(end))
            }
            None => {
                let line = self.value()[..self.cursor()]
                    .bytes()
                    .filter(|&byte| byte == b'\n')
                    .count();
                (line, line)
            }
        };
        let row = |index: usize| {
            u16::try_from(index.saturating_sub(usize::from(scroll)))
                .unwrap_or(u16::MAX)
                .min(rows)
        };
        if last < usize::from(scroll) {
            return 0..0;
        }
        row(first)..row(last + 1)
    }

    pub(crate) fn scroll_limits(&self, columns: u16, rows: u16) -> (u16, u16) {
        if let Some(template) = self.template.as_ref().filter(|_| self.mask.is_none()) {
            let width = text_cells(&self.template_display(template)).saturating_add(1);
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
            width = width.max(line_width + self.unwrapped_gutter() + 1);
        }
        (
            u16::try_from(width.saturating_sub(usize::from(columns))).unwrap_or(u16::MAX),
            u16::try_from(lines.saturating_sub(usize::from(rows))).unwrap_or(u16::MAX),
        )
    }

    pub(crate) fn aligned_width(&self) -> u16 {
        if self.value().is_empty() && self.template.is_none() {
            crate::render::text_columns(&editor_surface_text(&self.placeholder)).saturating_add(1)
        } else {
            self.scroll_limits(0, 0).0
        }
    }

    /// Set the cursor-line and matching-bracket styles. They are rejected for
    /// a masked or template field, whose cells must not reveal the value's
    /// structure, and the previous styles are kept.
    pub fn set_cursor_decorations(
        &mut self,
        cursor_line: Option<TextStyle>,
        matching_bracket: Option<TextStyle>,
    ) -> Result<(), &'static str> {
        if (cursor_line.is_some() || matching_bracket.is_some()) && !self.decorated() {
            return Err("cursor decorations need an unmasked editor without a template");
        }
        self.cursor_line = cursor_line;
        self.matching_bracket = matching_bracket;
        Ok(())
    }

    /// Paint-only decorations apply to editors without a mask or template.
    pub(crate) fn decorated(&self) -> bool {
        self.mask.is_none() && self.template.is_none()
    }

    /// Whether the focused caret blinks, given the session's motion preference.
    pub(crate) fn caret_blinks(&self, reduced_motion: bool) -> bool {
        self.caret_blink && !self.read_only && !reduced_motion
    }

    /// Byte offsets of the bracket after the caret and its partner. Like
    /// Textual, the search skips nested pairs of any bracket kind, ignores a
    /// closing bracket that does not close the innermost opening one, and
    /// reports nothing while text is selected.
    pub(crate) fn matching_brackets(&self) -> Option<[usize; 2]> {
        if !self.selection().is_empty() {
            return None;
        }
        const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
        let text = self.value();
        let cursor = self.cursor();
        let bracket = text[cursor..].chars().next()?;
        let opening = |c: char| PAIRS.iter().find(|pair| pair.0 == c).map(|pair| pair.1);
        let closing = |c: char| PAIRS.iter().find(|pair| pair.1 == c).map(|pair| pair.0);
        let mut stack = Vec::new();
        if opening(bracket).is_some() {
            for (offset, candidate) in text[cursor..].char_indices() {
                if let Some(close) = opening(candidate) {
                    stack.push(close);
                } else if closing(candidate).is_some() && stack.last() == Some(&candidate) {
                    stack.pop();
                    if stack.is_empty() {
                        return Some([cursor, cursor + offset]);
                    }
                }
            }
        } else if closing(bracket).is_some() {
            let end = cursor + bracket.len_utf8();
            for (offset, candidate) in text[..end].char_indices().rev() {
                if let Some(open) = closing(candidate) {
                    stack.push(open);
                } else if opening(candidate).is_some() && stack.last() == Some(&candidate) {
                    stack.pop();
                    if stack.is_empty() {
                        return Some([offset, cursor]);
                    }
                }
            }
        }
        None
    }

    /// Convert the model to styled, scrollable text without exposing masked characters.
    pub fn display(
        &self,
        selection_style: TextStyle,
        scroll_x: u16,
        scroll_y: u16,
        rows: u16,
    ) -> RichText {
        self.display_for_widget(
            selection_style,
            None,
            (scroll_x, scroll_y),
            u16::MAX,
            rows,
            EditorCaret::default(),
            None,
        )
        .into_text()
    }

    // The paint inputs mirror the editor state they come from.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn display_for_widget(
        &self,
        selection_style: TextStyle,
        parts: Option<&WidgetParts>,
        (scroll_x, scroll_y): (u16, u16),
        columns: u16,
        rows: u16,
        caret: EditorCaret,
        syntax: Option<SyntaxPaint>,
    ) -> AttributedRichText {
        self.display_view(
            EditorPaint::new(self, selection_style, parts),
            EditorViewport {
                columns,
                rows,
                scroll_x,
                scroll_y,
            },
            caret,
            None,
            syntax,
        )
    }

    // The paint inputs mirror the editor state they come from.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn display_wrapped(
        &self,
        selection_style: TextStyle,
        parts: Option<&WidgetParts>,
        scroll: u16,
        rows: u16,
        caret: EditorCaret,
        layout: &EditorLayout,
        syntax: Option<SyntaxPaint>,
    ) -> AttributedRichText {
        self.display_view(
            EditorPaint::new(self, selection_style, parts),
            EditorViewport {
                columns: layout.columns,
                rows,
                scroll_x: 0,
                scroll_y: scroll,
            },
            caret,
            Some(layout),
            syntax,
        )
    }

    fn display_view(
        &self,
        paint: EditorPaint,
        viewport: EditorViewport,
        caret_state: EditorCaret,
        layout: Option<&EditorLayout>,
        syntax: Option<SyntaxPaint>,
    ) -> AttributedRichText {
        let focused = caret_state.focused;
        if self.mode == EditMode::Document && self.mask.is_none() && self.value().contains('\t') {
            return self.display_tabbed(viewport, paint, caret_state, layout, syntax);
        }
        if let Some(text) =
            bidi::display(self, paint, viewport, caret_state, layout, syntax.clone())
        {
            return text;
        }
        let EditorViewport {
            rows,
            scroll_x,
            scroll_y,
            ..
        } = viewport;
        let selection = self.selection();
        if let Some(template) = self.template.as_ref().filter(|_| self.mask.is_none()) {
            let display = self.template_display(template);
            let caret = self.template_caret(template, &display);
            let mut source = self.value().grapheme_indices(true);
            let mut spans = Vec::new();
            let preedit = self.preedit_paint.clone().unwrap_or_default();
            for (index, (offset, grapheme)) in display.grapheme_indices(true).enumerate() {
                let stored = source.next();
                let selected = stored.is_some_and(|(offset, _)| selection.contains(&offset));
                let composing = template.editable(index)
                    && stored.is_some_and(|(offset, _)| preedit.contains(&offset));
                let empty = template.editable(index) && stored.is_none_or(|(_, text)| text == " ");
                let glyph = editor_display_glyph(grapheme);
                spans.push(if caret_state.shown() && offset == caret && composing {
                    paint.caret.over(paint.preedit).span(glyph)
                } else if caret_state.shown() && offset == caret {
                    paint.caret.span(glyph)
                } else if composing {
                    paint.preedit.span(glyph)
                } else if selected {
                    paint.selection.span(glyph)
                } else if empty && !self.placeholder.is_empty() {
                    PartStyle::layer(paint.placeholder, TEMPLATE_PLACEHOLDER.into()).span(glyph)
                } else {
                    TextSpan::plain(glyph).into()
                });
            }
            if caret_state.shown() && caret == display.len() {
                spans.push(paint.caret.span(" "));
            } else if focused && caret == display.len() {
                spans.push(TextSpan::plain(" ").into());
            }
            return clipped(spans, scroll_x, scroll_y, rows);
        }
        let mut styles = EditorStyles::new(self, paint, caret_state, syntax);
        let caret = styles.caret_style();
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        if self.state.text.is_empty() {
            // The placeholder sits on the (empty) cursor line.
            spans.push(
                PartStyle::layer(paint.placeholder, styles.line(0))
                    .span(editor_surface_text(&self.placeholder)),
            );
        } else {
            let mut line = 1;
            let mut visual_rows = layout
                .into_iter()
                .flat_map(|layout| &layout.rows)
                .peekable();
            for (offset, grapheme) in self.state.text.grapheme_indices(true) {
                if let Some(layout) = layout {
                    if let Some(row) = visual_rows.next_if(|row| row.start == offset) {
                        push_editor_row(&mut spans, layout.gutter, row, styles.gutter());
                    }
                } else if self.line_numbers
                    && (offset == 0 || self.state.text.as_bytes()[offset - 1] == b'\n')
                {
                    spans.push(styles.gutter().span(self.line_number_label(line)));
                    line += 1;
                }
                if focused && offset == self.cursor() && grapheme == "\n" {
                    spans.push(caret.span(" "));
                }
                let mut value = match self.mask {
                    Some(mask) if grapheme != "\n" => mask.to_string(),
                    _ => editor_display_glyph(grapheme).into(),
                };
                if let Some(layout) = layout
                    && grapheme != "\n"
                    && cluster_cells(&value) > layout.width
                {
                    value = "�".into();
                }
                spans.push(styles.at(offset).span(value));
            }
            if let Some(layout) = layout {
                if let Some(row) = visual_rows.next() {
                    push_editor_row(&mut spans, layout.gutter, row, styles.gutter());
                }
            } else if self.line_numbers && self.state.text.ends_with('\n') {
                let style = styles.gutter();
                spans.push(style.span(self.line_number_label(line)));
            }
        }
        let preview = self.completion_preview().filter(|_| focused);
        let at_end = focused && self.cursor() == self.value().len();
        if let Some((_, suffix)) = preview {
            // Caret reveal assumes a one-cell caret, so a wide first suffix
            // grapheme keeps the plain caret cell in front of the preview.
            let mut at_end = at_end;
            for (index, grapheme) in suffix.graphemes(true).enumerate() {
                let value: String = self
                    .mask
                    .map_or_else(|| editor_display_glyph(grapheme).into(), String::from);
                if at_end && index == 0 && cluster_cells(&value) != 1 {
                    spans.push(caret.span(" "));
                    at_end = false;
                }
                spans.push(if at_end && index == 0 && caret_state.shown() {
                    caret.span(value)
                } else {
                    styles.paint.suggestion.span(value)
                });
            }
        } else if at_end {
            spans.push(caret.span(" "));
        }
        clipped(spans, scroll_x, scroll_y, rows)
    }

    fn display_tabbed(
        &self,
        viewport: EditorViewport,
        paint: EditorPaint,
        caret_state: EditorCaret,
        layout: Option<&EditorLayout>,
        syntax: Option<SyntaxPaint>,
    ) -> AttributedRichText {
        let focused = caret_state.focused;
        let mut styles = EditorStyles::new(self, paint, caret_state, syntax);
        let caret = styles.caret_style();
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        let first = usize::from(viewport.scroll_y);
        let left = usize::from(viewport.scroll_x);
        let window = left..left + usize::from(viewport.columns);
        let mut paint = |index, row: EditorRow, gutter, row_width| {
            if index != first {
                spans.push(TextSpan::plain("\n").into());
            }
            self.paint_tabbed_row(&mut spans, &mut styles, row, gutter, row_width, &window);
            if focused
                && row.end == self.cursor()
                && layout.is_none_or(|layout| layout.row_at(self.cursor()) == index)
                && (row.end == self.value().len() || self.value().as_bytes()[row.end] == b'\n')
            {
                let column = gutter
                    + self
                        .line_cells(&self.value()[row.start..row.end], row.source_column)
                        .map(|(_, _, _, width)| width.min(row_width))
                        .sum::<usize>();
                if window.contains(&column) {
                    spans.push(caret.span(" "));
                }
            }
        };
        let rows = usize::from(viewport.rows);
        if let Some(layout) = layout {
            for (index, row) in layout
                .rows
                .iter()
                .copied()
                .enumerate()
                .skip(first)
                .take(rows)
            {
                paint(index, row, layout.gutter, layout.width);
            }
        } else {
            let mut start = 0;
            let source_rows = self.value().split('\n').enumerate().map(|(index, line)| {
                let row = EditorRow {
                    start,
                    end: start + line.len(),
                    source_column: 0,
                    line_number: self.line_numbers.then_some(index + 1),
                    continuation: false,
                };
                start = row.end + 1;
                (index, row)
            });
            for (index, row) in source_rows.skip(first).take(rows) {
                let gutter = row
                    .line_number
                    .map_or(0, |number| number.to_string().len() + 3);
                paint(index, row, gutter, usize::MAX);
            }
        }
        clipped(spans, 0, 0, viewport.rows)
    }

    fn paint_tabbed_row(
        &self,
        spans: &mut Vec<AttributedTextSpan>,
        styles: &mut EditorStyles,
        row: EditorRow,
        gutter: usize,
        row_width: usize,
        window: &Range<usize>,
    ) {
        if gutter > 0 {
            let style = styles.gutter();
            for (column, glyph) in editor_gutter(gutter, row.line_number)
                .graphemes(true)
                .enumerate()
            {
                if window.contains(&column) {
                    spans.push(style.span(glyph));
                }
            }
        }
        let mut column = gutter;
        for (offset, glyph, _, source_width) in
            self.line_cells(&self.value()[row.start..row.end], row.source_column)
        {
            if column >= window.end {
                break;
            }
            let end = column + source_width.min(row_width);
            let visible = end.min(window.end).saturating_sub(column.max(window.start));
            if visible > 0 {
                let tab = self.expands_tab(glyph);
                let whole = column >= window.start && end <= window.end;
                let (text, style) = if tab {
                    (" ".repeat(visible), styles.at(row.start + offset))
                } else if whole {
                    let symbol = if source_width > row_width {
                        "�"
                    } else {
                        glyph
                    };
                    (symbol.into(), styles.at(row.start + offset))
                } else {
                    (" ".repeat(visible), styles.line(row.start + offset))
                };
                spans.push(style.span(text));
            }
            column = end;
        }
    }
}

fn clipped(
    spans: Vec<AttributedTextSpan>,
    scroll_x: u16,
    scroll_y: u16,
    rows: u16,
) -> AttributedRichText {
    AttributedRichText::new(spans)
        .with_flow(crate::TextAlign::default(), crate::TextOverflow::Clip)
        .with_viewport(scroll_x, scroll_y, Some(rows))
}

/// Resolved part styles for one editor paint.
#[derive(Clone, Copy)]
pub(crate) struct EditorPaint {
    caret: PartStyle,
    selection: PartStyle,
    placeholder: Option<PartStyle>,
    suggestion: PartStyle,
    gutter: Option<PartStyle>,
    cursor_line: Option<PartStyle>,
    bracket_match: Option<PartStyle>,
    /// Uncommitted input-method text: the `preedit` part over an underline.
    preedit: PartStyle,
    /// Lexical token parts, indexed by [`SyntaxToken`].
    tokens: [Option<PartStyle>; SyntaxToken::ALL.len()],
}

impl EditorPaint {
    /// A lexical token's paint: its part over its default style.
    fn token(&self, token: SyntaxToken) -> PartStyle {
        PartStyle::layer(self.tokens[token as usize], token.default_style().into())
    }

    fn new(editor: &Editor, selection_style: TextStyle, parts: Option<&WidgetParts>) -> Self {
        let part = |part| parts.and_then(|parts| parts.get(part));
        let selection = PartStyle::layer(part(Part::Selection), selection_style.into());
        // The cursor-line and bracket-match parts layer over the editor's own
        // `cursor_line` and `matching_bracket` styles, and either one turns the
        // decoration on. Neither paints on a masked or template field.
        let decoration = |part: Option<PartStyle>, own: Option<TextStyle>| {
            (part.is_some() || own.is_some())
                .then(|| PartStyle::layer(part, own.map(PartStyle::from).unwrap_or_default()))
                .filter(|_| editor.decorated())
        };
        Self {
            caret: PartStyle::layer(part(Part::Caret), selection),
            selection,
            placeholder: part(Part::Placeholder),
            suggestion: PartStyle::layer(part(Part::Suggestion), COMPLETION_PREVIEW.into()),
            gutter: part(Part::Gutter),
            cursor_line: decoration(part(Part::CursorLine), editor.cursor_line),
            bracket_match: decoration(part(Part::BracketMatch), editor.matching_bracket),
            preedit: PartStyle::layer(part(Part::Preedit), PREEDIT),
            tokens: SyntaxToken::ALL.map(|token| part(token.part())),
        }
    }

    /// The cursor-line style to fill past the end of each cursor-line row.
    pub(crate) fn cursor_line(&self) -> Option<PartStyle> {
        self.cursor_line
    }

    pub(crate) fn resolve(editor: &Editor, parts: Option<&WidgetParts>) -> Self {
        Self::new(editor, crate::widget::EDITOR_SELECTION, parts)
    }
}

/// How the caret of an editor being painted appears.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EditorCaret {
    /// The editor has focus, so it has a caret position to paint.
    pub(crate) focused: bool,
    /// The caret is in the hidden phase of its blink.
    pub(crate) blink_hidden: bool,
}

impl EditorCaret {
    fn shown(self) -> bool {
        self.focused && !self.blink_hidden
    }
}

/// The interval between caret visibility changes, as in Textual's TextArea.
pub(crate) const CARET_BLINK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

/// Whether a blinking caret is in its visible phase, counting from the last
/// focus change or input at `epoch`.
pub(crate) fn caret_blink_visible(epoch: std::time::Duration, now: std::time::Duration) -> bool {
    (now.saturating_sub(epoch).as_millis() / CARET_BLINK_INTERVAL.as_millis()).is_multiple_of(2)
}

struct EditorStyles {
    highlights: Vec<(Range<usize>, PartStyle)>,
    index: usize,
    syntax: Option<SyntaxPaint>,
    selection: Range<usize>,
    paint: EditorPaint,
    caret: Option<usize>,
    /// The caret offset, which marks the cursor line even while the caret is hidden.
    cursor: usize,
    active_line: Option<std::ops::RangeInclusive<usize>>,
    brackets: [Option<usize>; 2],
    /// Preedit cells of a composition paint copy.
    preedit: Range<usize>,
}

impl EditorStyles {
    fn new(
        editor: &Editor,
        paint: EditorPaint,
        caret: EditorCaret,
        syntax: Option<SyntaxPaint>,
    ) -> Self {
        let cursor = editor.cursor();
        let syntax = syntax.filter(|_| editor.mask.is_none());
        Self {
            highlights: editor
                .syntax
                .filter(|_| editor.mask.is_none() && syntax.is_none())
                .map_or_else(Vec::new, |syntax| {
                    syntax
                        .tokens(editor.value())
                        .into_iter()
                        .map(|(range, token)| (range, paint.token(token)))
                        .filter(|(_, style)| *style != PartStyle::default())
                        .collect()
                }),
            index: 0,
            syntax,
            selection: editor.selection(),
            paint,
            caret: caret.shown().then_some(cursor),
            cursor,
            active_line: paint.cursor_line.map(|_| {
                let (start, end) = line_bounds(editor.value(), cursor);
                start..=end
            }),
            // Like Textual's TextArea, a selection suppresses bracket matching.
            brackets: match paint.bracket_match {
                Some(_) => editor
                    .matching_brackets()
                    .map_or([None; 2], |pair| pair.map(Some)),
                None => [None; 2],
            },
            preedit: editor.preedit_paint.clone().unwrap_or_default(),
        }
    }

    /// The cursor-line layer underneath every other part on the active line.
    fn line(&self, offset: usize) -> PartStyle {
        match (&self.active_line, self.paint.cursor_line) {
            (Some(line), Some(style)) if line.contains(&offset) => style,
            _ => PartStyle::default(),
        }
    }

    /// The style of a focused caret cell that has no source grapheme. In the
    /// hidden phase of a blink it shows only the cursor line.
    fn caret_style(&self) -> PartStyle {
        let line = self.line(self.cursor);
        if self.caret.is_some() {
            self.paint.caret.over(line)
        } else {
            line
        }
    }

    /// The line-number gutter keeps its own style on the cursor line.
    fn gutter(&self) -> PartStyle {
        self.paint.gutter.unwrap_or_default()
    }

    /// The run of profile paint that covers `offset`, if a profile paints.
    fn syntax_run(&mut self, offset: usize) -> Option<PartStyle> {
        let runs = self.syntax.as_ref()?;
        while runs
            .get(self.index)
            .is_some_and(|(range, ..)| range.end <= offset)
        {
            self.index += 1;
        }
        Some(
            runs.get(self.index)
                .filter(|(range, ..)| range.contains(&offset))
                .map_or_else(PartStyle::default, |(_, style, attributes)| PartStyle {
                    style: *style,
                    attributes: *attributes,
                }),
        )
    }

    fn at(&mut self, offset: usize) -> PartStyle {
        let style = self.source_at(offset);
        match (self.preedit.contains(&offset), self.caret == Some(offset)) {
            // The caret keeps the preedit underline unless its part sets one.
            (true, true) => style.over(self.paint.preedit),
            (true, false) => self.paint.preedit.over(style),
            (false, _) => style,
        }
    }

    fn source_at(&mut self, offset: usize) -> PartStyle {
        let line = self.line(offset);
        let selected = self.caret == Some(offset) || self.selection.contains(&offset);
        if let Some(mut run) = self.syntax_run(offset) {
            // Profile paint composes under the selection and caret, whose set
            // fields win; a selected cell drops the profile's reverse flag.
            if selected {
                run.attributes.reverse = None;
                let part = if self.caret == Some(offset) {
                    self.paint.caret
                } else {
                    self.paint.selection
                };
                return part.over(run.over(line));
            }
            let syntax = run.over(line);
            return match self.paint.bracket_match {
                Some(bracket) if self.brackets.contains(&Some(offset)) => bracket.over(syntax),
                _ => syntax,
            };
        }
        if self.caret == Some(offset) {
            return self.paint.caret.over(line);
        }
        if self.selection.contains(&offset) {
            return self.paint.selection.over(line);
        }
        while self
            .highlights
            .get(self.index)
            .is_some_and(|(range, _)| range.end <= offset)
        {
            self.index += 1;
        }
        let syntax = self
            .highlights
            .get(self.index)
            .filter(|(range, _)| range.contains(&offset))
            .map_or_else(PartStyle::default, |(_, style)| *style)
            .over(line);
        // Like Textual, syntax colors paint over the cursor line and the
        // bracket style paints over both.
        match self.paint.bracket_match {
            Some(bracket) if self.brackets.contains(&Some(offset)) => bracket.over(syntax),
            _ => syntax,
        }
    }
}

#[derive(Clone, Copy)]
struct EditorViewport {
    columns: u16,
    rows: u16,
    scroll_x: u16,
    scroll_y: u16,
}

/// The default paint of preedit cells: a single underline.
const PREEDIT: PartStyle = PartStyle {
    style: TextStyle {
        foreground: None,
        background: None,
        bold: None,
    },
    attributes: crate::TextAttributeOverrides {
        dim: None,
        italic: None,
        overline: None,
        underline: Some(crate::Underline::Single),
        underline_color: None,
        blink: None,
        reverse: None,
        hidden: None,
        strike: None,
    },
};

// The editor uses its own document and caret geometry.
/// Subdued style for empty template slots when a field has a placeholder.
const TEMPLATE_PLACEHOLDER: TextStyle = TextStyle {
    foreground: Some(crate::Color::Indexed(8)),
    background: None,
    bold: None,
};

fn editor_display_glyph(grapheme: &str) -> &str {
    if grapheme == "\t" {
        termite_render::text::display_symbol(grapheme)
    } else {
        grapheme
    }
}

fn editor_surface_text(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\t') {
        text.replace('\t', editor_display_glyph("\t")).into()
    } else {
        text.into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EditorLayout {
    rows: Vec<EditorRow>,
    columns: u16,
    gutter: usize,
    width: usize,
    end_caret_wrap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EditorRow {
    start: usize,
    end: usize,
    source_column: usize,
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
            columns,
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
        let mut start = (0, 0);
        let mut columns = 0;
        let mut gap = None;
        for (offset, grapheme, column, glyph_width) in editor.line_cells(line, 0) {
            let size = glyph_width.min(width);
            if columns != 0 && columns + size > width {
                let (end, carried) = gap.unwrap_or(((offset, column), 0));
                self.push_row(base, start, end.0, number);
                start = end;
                columns = carried;
                gap = None;
                if columns != 0 && columns + size > width {
                    self.push_row(base, start, offset, number);
                    start = (offset, column);
                    columns = 0;
                }
            }
            columns += size;
            if grapheme == " " && columns <= width {
                gap = Some(((offset + grapheme.len(), column + glyph_width), 0));
            } else if let Some((_, carried)) = &mut gap {
                *carried += size;
            }
        }
        self.push_row(base, start, line.len(), number);
        if self.end_caret_wrap && columns >= width && !line.is_empty() {
            self.push_row(
                base,
                (line.len(), editor.display_columns(line)),
                line.len(),
                number,
            );
        }
    }

    fn push_row(
        &mut self,
        base: usize,
        (start, source_column): (usize, usize),
        end: usize,
        number: usize,
    ) {
        self.rows.push(EditorRow {
            start: base + start,
            end: base + end,
            source_column,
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
                let width = self.row_columns(editor, *row, row.end);
                self.gutter.saturating_add(width).saturating_add(1)
            })
            .max()
            .unwrap_or(0)
            .min(usize::from(u16::MAX)) as u16
    }

    fn row_columns(&self, editor: &Editor, row: EditorRow, end: usize) -> usize {
        editor
            .line_cells(&editor.value()[row.start..end], row.source_column)
            .map(|(_, _, _, width)| width.min(self.width))
            .sum()
    }

    /// The caret's display column (after the gutter), row and cell width.
    pub(crate) fn caret_cell(&self, editor: &Editor) -> (u16, u16, u16) {
        if let Some(cell) = bidi::wrapped_caret_cell(self, editor) {
            return cell;
        }
        let cursor = editor.cursor();
        let index = self.row_at(cursor);
        let Some(row) = self.rows.get(index) else {
            return (0, 0, 1);
        };
        let end = cursor.clamp(row.start, row.end);
        let column = self.gutter + self.row_columns(editor, *row, end);
        let width = editor.value()[cursor..]
            .graphemes(true)
            .next()
            .filter(|glyph| *glyph != "\n")
            .map_or(1, |glyph| {
                editor
                    .glyph_width(glyph, row.source_column + column - self.gutter)
                    .min(self.width)
            });
        let clamp = |value: usize| u16::try_from(value).unwrap_or(u16::MAX);
        (clamp(column), clamp(index), clamp(width.max(1)))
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
        if let Some(hit) = bidi::wrapped_hit(self, editor, row, column) {
            return hit;
        }
        let index = row;
        let row = self.rows.get(index)?;
        let column = column.saturating_sub(self.gutter);
        let mut cells = 0;
        for (offset, _, _, width) in
            editor.line_cells(&editor.value()[row.start..row.end], row.source_column)
        {
            cells += width.min(self.width);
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
                let column: usize = editor
                    .preferred_column
                    .unwrap_or_else(|| self.row_columns(editor, row, editor.cursor()));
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
        if let Some(template) = &self.template {
            if row > 0 {
                return self.value().len();
            }
            let mut start = 0;
            let index = self
                .template_display(template)
                .graphemes(true)
                .position(|glyph| {
                    start += cluster_cells(glyph);
                    start > column
                });
            let offset = index
                .and_then(|index| self.value().grapheme_indices(true).nth(index))
                .map_or(self.value().len(), |(offset, _)| offset);
            return template.next_editable_offset(self.value(), offset);
        }
        let mut base = 0;
        for (index, line) in self.value().split('\n').enumerate() {
            if index == row {
                let gutter = self.unwrapped_gutter();
                return base + self.offset_at_column(line, column.saturating_sub(gutter));
            }
            base += line.len() + 1;
        }
        self.value().len()
    }

    fn tab_padding(&self, column: usize) -> usize {
        let width = usize::from(self.tab_width.get());
        width - column % width
    }

    fn expands_tab(&self, grapheme: &str) -> bool {
        self.mode == EditMode::Document && self.mask.is_none() && grapheme == "\t"
    }

    /// Cells of one cluster at a display column: tabs in documents expand to
    /// the next tab stop, and every other cluster (or the mask glyph) is as
    /// wide as the active width profile says.
    fn glyph_width(&self, grapheme: &str, column: usize) -> usize {
        self.glyph_width_in(&text::active_profile(), grapheme, column)
    }

    fn glyph_width_in(&self, profile: &text::WidthProfile, grapheme: &str, column: usize) -> usize {
        if self.expands_tab(grapheme) {
            return self.tab_padding(column);
        }
        match self.mask {
            Some(mask) => {
                let mut buffer = [0; 4];
                text::cluster_width(mask.encode_utf8(&mut buffer), *profile)
            }
            None => text::cluster_width(grapheme, *profile),
        }
    }

    fn line_cells<'a>(
        &'a self,
        text: &'a str,
        mut column: usize,
    ) -> impl Iterator<Item = (usize, &'a str, usize, usize)> {
        let profile = text::active_profile();
        text.grapheme_indices(true).map(move |(offset, grapheme)| {
            let start = column;
            let width = self.glyph_width_in(&profile, grapheme, start);
            column += width;
            (offset, grapheme, start, width)
        })
    }

    /// Columns of the line-number gutter without soft wrap. Every line shares
    /// the width of the last line's number, as in the soft-wrapped layout.
    fn unwrapped_gutter(&self) -> usize {
        if self.line_numbers {
            self.line_number_digits() + 3
        } else {
            0
        }
    }

    fn line_number_digits(&self) -> usize {
        let lines = self.value().bytes().filter(|&byte| byte == b'\n').count() + 1;
        lines.to_string().len()
    }

    /// A right-aligned line number and separator for the unwrapped gutter.
    fn line_number_label(&self, line: usize) -> String {
        editor_gutter(self.unwrapped_gutter(), Some(line))
    }

    fn display_columns(&self, text: &str) -> usize {
        self.line_cells(text, 0)
            .last()
            .map_or(0, |(_, _, column, width)| column + width)
    }

    fn offset_at_column(&self, text: &str, column: usize) -> usize {
        for (offset, _, start, width) in self.line_cells(text, 0) {
            if start + width > column {
                return offset;
            }
        }
        text.len()
    }
}

fn push_editor_row(
    spans: &mut Vec<AttributedTextSpan>,
    gutter: usize,
    row: &EditorRow,
    style: PartStyle,
) {
    if row.continuation {
        spans.push(TextSpan::plain("\n").into());
    }
    if gutter > 0 {
        spans.push(style.span(editor_gutter(gutter, row.line_number)));
    }
}

fn editor_gutter(gutter: usize, number: Option<usize>) -> String {
    number.map_or_else(
        || " ".repeat(gutter),
        |number| {
            let digits = gutter - 3;
            format!("{number:>digits$} │ ")
        },
    )
}

/// Cells of one cluster under the active width profile (a cluster with a
/// control character is drawn as one U+FFFD cell).
fn cluster_cells(cluster: &str) -> usize {
    text::cluster_width(cluster, text::active_profile())
}

/// Cells of a string as the sum of its clusters under the active profile.
fn text_cells(value: &str) -> usize {
    text::str_width(value, text::active_profile())
}

fn normalize(mode: EditMode, text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    match mode {
        EditMode::Field => normalized.replace('\n', " "),
        EditMode::Document => normalized,
    }
}

/// Byte offset of a template cell, clamped to the stored value.
fn template_offset(text: &str, index: usize) -> usize {
    text.grapheme_indices(true)
        .nth(index)
        .map_or(text.len(), |(offset, _)| offset)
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

fn boundary_at_or_before(text: &str, offset: usize) -> usize {
    let mut boundary = 0;
    for (index, _) in text.grapheme_indices(true) {
        if index > offset {
            break;
        }
        boundary = index;
    }
    boundary
}

fn boundary_at_or_after(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(index, _)| index)
        .find(|&index| index >= offset)
        .unwrap_or(text.len())
}

/// Whether a UAX #29 word segment is a word rather than spaces,
/// punctuation or invisible format characters. Letters, digits, ideographs
/// and symbols such as emoji are words. Scripts without spaces between words
/// (Thai, Chinese, Japanese) segment into single clusters, so word movement
/// steps cluster by cluster there.
fn is_word(segment: &str) -> bool {
    segment.chars().any(|character| {
        !(character.is_whitespace()
            || character.is_control()
            || character.is_ascii_punctuation()
            || matches!(
                character,
                // Latin-1 punctuation, the soft hyphen and the guillemets
                '\u{a1}' | '\u{a7}' | '\u{ab}' | '\u{ad}' | '\u{b6}' | '\u{b7}' | '\u{bb}' | '\u{bf}'
                // Zero-width and directional format characters, general punctuation
                | '\u{200b}'..='\u{200f}'
                | '\u{2010}'..='\u{2027}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2030}'..='\u{205e}'
                | '\u{2060}'..='\u{206f}'
                // CJK and fullwidth punctuation, the byte order mark
                | '\u{3001}'..='\u{3003}'
                | '\u{3008}'..='\u{3011}'
                | '\u{3014}'..='\u{301f}'
                | '\u{fe10}'..='\u{fe19}'
                | '\u{fe30}'..='\u{fe6b}'
                | '\u{feff}'
                | '\u{ff01}'..='\u{ff0f}'
                | '\u{ff1a}'..='\u{ff20}'
                | '\u{ff3b}'..='\u{ff40}'
                | '\u{ff5b}'..='\u{ff65}'
            ))
    })
}

/// The start of the word before `offset`, crossing line breaks; the start of
/// the line when no word precedes the offset on it.
fn word_start_before(text: &str, offset: usize) -> usize {
    let mut offset = offset;
    loop {
        let (start, end) = line_bounds(text, offset);
        let line = &text[start..end];
        let found = text::word_bounds(line)
            .filter(|&(index, segment)| start + index < offset && is_word(segment))
            .last()
            .map(|(index, _)| index);
        match found {
            Some(index) => return start + boundary_at_or_before(line, index),
            None if offset > start || start == 0 => return start,
            // At a line start: continue at the end of the previous line.
            None => offset = start - 1,
        }
    }
}

/// The end of the word after `offset`, crossing line breaks; the end of the
/// line when no word follows the offset on it.
fn word_end_after(text: &str, offset: usize) -> usize {
    let mut offset = offset;
    loop {
        let (start, end) = line_bounds(text, offset);
        let line = &text[start..end];
        let found = text::word_bounds(line)
            .find(|&(index, segment)| start + index + segment.len() > offset && is_word(segment))
            .map(|(index, segment)| index + segment.len());
        match found {
            Some(index) => return start + boundary_at_or_after(line, index),
            None if offset < end || end == text.len() => return end,
            // At a line end: continue at the start of the next line.
            None => offset = end + 1,
        }
    }
}

fn line_bounds(text: &str, offset: usize) -> (usize, usize) {
    let start = text[..offset].rfind('\n').map_or(0, |start| start + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |end| offset + end);
    (start, end)
}
