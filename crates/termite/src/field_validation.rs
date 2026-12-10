use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use unicode_segmentation::UnicodeSegmentation;

/// The field lifecycle events that can publish validation results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationTrigger {
    /// Every change to the text.
    Changed,
    /// The field losing focus.
    Blur,
    /// Enter submitting the field.
    Submitted,
}

/// An inclusive finite numeric bound for field validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "f64")]
pub struct NumberBound(u64);

impl TryFrom<f64> for NumberBound {
    type Error = &'static str;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        value
            .is_finite()
            .then(|| Self(value.to_bits()))
            .ok_or("number bounds must be finite")
    }
}

impl NumberBound {
    /// The bound's value.
    pub fn get(self) -> f64 {
        f64::from_bits(self.0)
    }
}

/// A compiled regular expression that must match the whole field.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct FieldPattern(regex::Regex);

/// A regular expression that does not compile, from [`FieldPattern::new`]
/// or [`LogHighlightRule::new`](crate::LogHighlightRule::new).
///
/// It wraps the regular expression engine's error, so the engine is not part
/// of the API.
///
/// ```
/// use termite::FieldPattern;
///
/// let error = FieldPattern::new("[").unwrap_err();
/// assert!(error.to_string().contains("unclosed character class"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternError {
    message: String,
}

impl PatternError {
    pub(crate) fn new(error: regex::Error) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for PatternError {}

impl FieldPattern {
    /// Compile `pattern`, which must match the whole field value.
    pub fn new(pattern: &str) -> Result<Self, PatternError> {
        // Verify the supplied expression before adding the surrounding group.
        regex::Regex::new(pattern).map_err(PatternError::new)?;
        regex::Regex::new(&format!("\\A(?:{pattern})\\z"))
            .map(Self)
            .map_err(PatternError::new)
    }

    pub(crate) fn matches(&self, value: &str) -> bool {
        self.0.is_match(value)
    }
}

impl TryFrom<String> for FieldPattern {
    type Error = PatternError;

    fn try_from(pattern: String) -> Result<Self, Self::Error> {
        Self::new(&pattern)
    }
}

impl PartialEq for FieldPattern {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_str() == other.0.as_str()
    }
}

impl Eq for FieldPattern {}

/// A field validator applied to the current text at submission and inspection.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FieldValidator {
    /// The value must not be blank.
    Required,
    /// The value must be one or more ASCII digits.
    Digits,
    /// The value's length in grapheme clusters must lie within the bounds.
    Length {
        /// The fewest clusters allowed.
        min: Option<usize>,
        /// The most clusters allowed.
        max: Option<usize>,
    },
    /// The value must parse as a signed 64-bit integer within the bounds.
    Integer {
        /// The smallest value allowed.
        min: Option<i64>,
        /// The largest value allowed.
        max: Option<i64>,
    },
    /// The value must parse as a finite number within the bounds.
    Number {
        /// The smallest value allowed.
        min: Option<NumberBound>,
        /// The largest value allowed.
        max: Option<NumberBound>,
    },
    /// The whole value must match a regular expression.
    Regex {
        /// The expression.
        pattern: FieldPattern,
    },
    /// The value must be an absolute URL with a host.
    Url,
    /// The application checks the value; see [`FieldValidationRequest`].
    Host {
        /// Identifies this validator in requests and results.
        id: u64,
    },
}

/// A diagnostic with a stable code and human-readable reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValidationFailure {
    /// A stable code, such as `"required"` or `"integer_range"`.
    pub code: &'static str,
    /// A readable reason.
    pub message: &'static str,
    /// The host validator that failed, if it was one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validator: Option<u64>,
    /// The host's explanation, if it gave one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl ValidationFailure {
    pub(crate) fn new(code: &'static str, message: &'static str) -> Self {
        Self {
            code,
            message,
            validator: None,
            detail: None,
        }
    }
}

/// Identifies the current mounted field and its validation revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldValidationTicket {
    /// The mount generation of the field.
    pub generation: u64,
    /// The validation revision of the field's value.
    pub revision: u64,
}

/// The value and validator IDs for a host to check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldValidationRequest {
    /// The ticket to answer with.
    pub ticket: FieldValidationTicket,
    /// The value to check.
    pub value: String,
    /// The host validators to run, by id.
    pub validators: Vec<u64>,
}

/// The host's result for one configured validator.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldValidationResult {
    /// The validator this result is for.
    pub validator: u64,
    /// An optional explanation. A missing error indicates acceptance.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HostValidation {
    pub(crate) revision: u64,
    results: Option<BTreeMap<u64, Option<String>>>,
}

impl HostValidation {
    pub(crate) fn invalidate(&mut self) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("field revisions exhausted");
        self.results = None;
    }

    pub(crate) fn pending(&self) -> bool {
        self.results.is_none()
    }

    pub(crate) fn publish(
        &mut self,
        expected: &[u64],
        results: Vec<FieldValidationResult>,
    ) -> Result<(), ()> {
        if expected.is_empty() || expected.len() != results.len() {
            return Err(());
        }
        let mut received = BTreeMap::new();
        for result in results {
            if received.insert(result.validator, result.error).is_some() {
                return Err(());
            }
        }
        if !expected.iter().all(|id| received.contains_key(id)) {
            return Err(());
        }
        self.results = Some(received);
        Ok(())
    }

    pub(crate) fn failure(&self, validator: u64) -> Option<ValidationFailure> {
        let mut failure = match self
            .results
            .as_ref()
            .and_then(|results| results.get(&validator))
        {
            Some(None) => return None,
            Some(Some(detail)) => ValidationFailure {
                detail: Some(detail.clone()),
                ..ValidationFailure::new("host_rejected", "a custom validator rejected the value")
            },
            None => ValidationFailure::new("host_pending", "waiting for custom validation"),
        };
        failure.validator = Some(validator);
        Some(failure)
    }
}

impl FieldValidator {
    pub(crate) fn valid(&self) -> bool {
        match *self {
            Self::Length { min, max } => ordered(min, max),
            Self::Integer { min, max } => ordered(min, max),
            Self::Number { min, max } => {
                ordered(min.map(NumberBound::get), max.map(NumberBound::get))
            }
            _ => true,
        }
    }

    /// Check `value`, returning the failure. A host validator always reports `host_pending`.
    ///
    /// ```
    /// use termite::FieldValidator;
    ///
    /// let rule = FieldValidator::Integer { min: Some(1), max: Some(10) };
    /// assert!(rule.check("7").is_ok());
    /// assert_eq!(rule.check("12").unwrap_err().code, "integer_range");
    /// assert_eq!(FieldValidator::Required.check("  ").unwrap_err().code, "required");
    /// ```
    pub fn check(&self, value: &str) -> Result<(), ValidationFailure> {
        let (code, message) = match *self {
            Self::Required if value.trim().is_empty() => ("required", "a value is required"),
            Self::Digits
                if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                ("digits", "enter digits only")
            }
            Self::Length { min, max } if !in_range(value.graphemes(true).count(), min, max) => {
                ("length", "value length is outside the allowed range")
            }
            Self::Integer { min, max } => match value.trim().parse::<i64>() {
                Ok(value) if in_range(value, min, max) => return Ok(()),
                Ok(_) => ("integer_range", "integer is outside the allowed range"),
                Err(_) => ("integer", "enter a signed 64-bit integer"),
            },
            Self::Number { min, max } => match value.trim().parse::<f64>() {
                Ok(value) if value.is_finite() => {
                    if in_range(value, min.map(NumberBound::get), max.map(NumberBound::get)) {
                        return Ok(());
                    }
                    ("number_range", "number is outside the allowed range")
                }
                _ => ("number", "enter a finite number"),
            },
            Self::Regex { ref pattern } if !pattern.0.is_match(value) => {
                ("regex", "value does not match the required pattern")
            }
            Self::Url if !valid_url(value) => ("url", "enter an absolute URL with a host"),
            Self::Host { id } => {
                return Err(ValidationFailure {
                    validator: Some(id),
                    ..ValidationFailure::new("host_pending", "waiting for custom validation")
                });
            }
            _ => return Ok(()),
        };
        Err(ValidationFailure::new(code, message))
    }
}

fn valid_url(value: &str) -> bool {
    fluent_uri::Iri::parse(value).is_ok_and(|url| {
        url.authority()
            .is_some_and(|authority| !authority.host().is_empty())
    })
}

fn ordered<T: PartialOrd>(min: Option<T>, max: Option<T>) -> bool {
    min.zip(max).is_none_or(|(min, max)| min <= max)
}

fn in_range<T: PartialOrd>(value: T, min: Option<T>, max: Option<T>) -> bool {
    min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
}
