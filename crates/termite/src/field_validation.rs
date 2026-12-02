use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use unicode_segmentation::UnicodeSegmentation;

/// The field lifecycle events that can publish validation results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationTrigger {
    Changed,
    Blur,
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
    pub fn get(self) -> f64 {
        f64::from_bits(self.0)
    }
}

/// A compiled regular expression that must match the whole field.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct FieldPattern(regex::Regex);

impl FieldPattern {
    pub fn new(pattern: &str) -> Result<Self, regex::Error> {
        // Verify the supplied expression before adding the surrounding group.
        regex::Regex::new(pattern)?;
        regex::Regex::new(&format!("\\A(?:{pattern})\\z")).map(Self)
    }

    pub(crate) fn matches(&self, value: &str) -> bool {
        self.0.is_match(value)
    }
}

impl TryFrom<String> for FieldPattern {
    type Error = regex::Error;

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
    Required,
    Digits,
    Length {
        min: Option<usize>,
        max: Option<usize>,
    },
    Integer {
        min: Option<i64>,
        max: Option<i64>,
    },
    Number {
        min: Option<NumberBound>,
        max: Option<NumberBound>,
    },
    Regex {
        pattern: FieldPattern,
    },
    Url,
    Host {
        id: u64,
    },
}

/// A diagnostic with a stable code and human-readable reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValidationFailure {
    pub code: &'static str,
    pub message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validator: Option<u64>,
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
    pub generation: u64,
    pub revision: u64,
}

/// The value and validator IDs for a host to check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldValidationRequest {
    pub ticket: FieldValidationTicket,
    pub value: String,
    pub validators: Vec<u64>,
}

/// The host's result for one configured validator.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldValidationResult {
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
