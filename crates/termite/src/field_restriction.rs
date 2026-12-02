//! Opt-in input restrictions that reject field edits before they are committed.

use std::{num::NonZeroUsize, sync::LazyLock};

use serde::Deserialize;
use unicode_segmentation::UnicodeSegmentation;

use crate::FieldPattern;

/// The character class a restricted field accepts while typing.
///
/// The patterns match the pinned Textual `Input.type` restrictions, which
/// accept every prefix of a value that the type can complete, such as `-`
/// or `1e` for a number.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldInputType {
    /// Any text.
    #[default]
    Text,
    /// An optional sign followed by digits, with single underscores between digits.
    Integer,
    /// An integer with an optional fraction and exponent.
    Number,
}

static INTEGER: LazyLock<FieldPattern> = LazyLock::new(|| {
    FieldPattern::new(r"[-+]?(?:\d*|\d+_)*").expect("integer restriction compiles")
});
static NUMBER: LazyLock<FieldPattern> = LazyLock::new(|| {
    FieldPattern::new(r"[-+]?(?:\d*|\d+_)*\.?(?:\d*|\d+_)*(?:\d[eE]?[-+]?(?:\d*|\d+_)*)?")
        .expect("number restriction compiles")
});

impl FieldInputType {
    fn pattern(self) -> Option<&'static FieldPattern> {
        match self {
            Self::Text => None,
            Self::Integer => Some(&INTEGER),
            Self::Number => Some(&NUMBER),
        }
    }
}

/// Rules that every typed, pasted, deleted or completed field value must satisfy.
///
/// A rejected edit leaves the value, caret, selection, undo history and
/// validation state unchanged and reports [`crate::EditEvent::Restricted`].
/// Restrictions are independent of validators: they never add validation
/// failures, and programmatic values are not checked.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldRestriction {
    /// The accepted character class.
    #[serde(default, rename = "type")]
    pub input_type: FieldInputType,
    /// A regular expression that must match the whole value.
    #[serde(default)]
    pub pattern: Option<FieldPattern>,
    /// The largest number of graphemes the value may hold.
    #[serde(default)]
    pub max_length: Option<NonZeroUsize>,
    /// Ring the terminal bell for each rejected edit.
    #[serde(default)]
    pub bell: bool,
}

impl FieldRestriction {
    /// A restriction that accepts any text and stays silent.
    pub fn new() -> Self {
        Self::default()
    }

    /// Accept only values of the given type.
    #[must_use]
    pub fn input_type(mut self, input_type: FieldInputType) -> Self {
        self.input_type = input_type;
        self
    }

    /// Accept only values that the pattern matches entirely.
    #[must_use]
    pub fn pattern(mut self, pattern: FieldPattern) -> Self {
        self.pattern = Some(pattern);
        self
    }

    /// Accept at most `graphemes` graphemes.
    #[must_use]
    pub fn max_length(mut self, graphemes: NonZeroUsize) -> Self {
        self.max_length = Some(graphemes);
        self
    }

    /// Ring the terminal bell when an edit is rejected.
    #[must_use]
    pub fn bell(mut self, bell: bool) -> Self {
        self.bell = bell;
        self
    }

    /// Whether a field may hold `value`, checking length, pattern and then type.
    pub fn allows(&self, value: &str) -> bool {
        self.max_length
            .is_none_or(|limit| value.graphemes(true).nth(limit.get()).is_none())
            && self
                .pattern
                .as_ref()
                .is_none_or(|pattern| pattern.matches(value))
            && self
                .input_type
                .pattern()
                .is_none_or(|pattern| pattern.matches(value))
    }
}
