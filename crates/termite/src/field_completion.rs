//! Opt-in host completion providers for text fields.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

/// The largest number of values a completion cache may retain.
pub const MAX_COMPLETION_CACHE: usize = 256;

/// An application-defined completion provider for a text field.
///
/// The runtime asks the host for the completion of each nonempty value
/// revision and paints the matching suffix as preview text while the field
/// has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldCompletion {
    /// The application's provider identity, echoed in every ticket.
    pub provider: u64,
    /// Compare the value with the completion exactly, or with Unicode case folding.
    #[serde(default = "case_sensitive_default")]
    pub case_sensitive: bool,
    /// The number of completed values to remember. Zero disables the cache.
    #[serde(default)]
    pub cache: usize,
}

fn case_sensitive_default() -> bool {
    true
}

impl FieldCompletion {
    /// A case-sensitive provider without a cache.
    pub fn new(provider: u64) -> Self {
        Self {
            provider,
            case_sensitive: true,
            cache: 0,
        }
    }

    /// Choose exact or case-folded matching.
    #[must_use]
    pub fn case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.case_sensitive = case_sensitive;
        self
    }

    /// Remember up to `entries` completed values, including values without a completion.
    #[must_use]
    pub fn cache(mut self, entries: usize) -> Self {
        self.cache = entries;
        self
    }

    pub(crate) fn valid(&self) -> bool {
        self.cache <= MAX_COMPLETION_CACHE
    }

    fn key(&self, value: &str) -> String {
        if self.case_sensitive {
            value.to_owned()
        } else {
            unicase::UniCase::new(value).to_folded_case()
        }
    }

    /// Return the byte offset of the displayed suffix in a matching completion.
    fn suffix_start(&self, value: &str, completion: &str) -> Option<usize> {
        let start = if self.case_sensitive {
            let start = value.len();
            if !completion.starts_with(value)
                || !completion
                    .grapheme_indices(true)
                    .any(|(offset, _)| offset == start)
            {
                return None;
            }
            start
        } else {
            let target = self.key(value);
            let mut folded = String::new();
            let mut found = (folded == target).then_some(0);
            for (offset, grapheme) in completion.grapheme_indices(true) {
                if found.is_some() || !target.starts_with(&folded) {
                    break;
                }
                folded.push_str(&unicase::UniCase::new(grapheme).to_folded_case());
                if folded == target {
                    found = Some(offset + grapheme.len());
                }
            }
            found?
        };
        (start < completion.len()).then_some(start)
    }
}

/// Identifies the mounted field, provider and value revision of one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldCompletionTicket {
    /// The mount generation of the field.
    pub generation: u64,
    /// The provider's id.
    pub provider: u64,
    /// The revision of the field value the request was made for.
    pub revision: u64,
}

/// The current field value for a host provider to complete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldCompletionRequest {
    /// The ticket to answer with.
    pub ticket: FieldCompletionTicket,
    /// The field value to complete.
    pub value: String,
}

/// The canonical completion for the current value and the suffix it displays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldCompletionState {
    /// The provider that supplied the completion.
    pub provider: u64,
    /// The value revision it applies to.
    pub revision: u64,
    /// The current revision is waiting for a host result.
    pub pending: bool,
    /// The canonical completion that acceptance stores.
    pub completion: Option<String>,
    /// The part of the completion painted after the value.
    pub suffix: Option<String>,
    /// The current result came from the cache rather than the host.
    pub cached: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Status {
    /// The empty value has no completion and makes no request.
    Idle,
    Pending,
    Resolved {
        completion: Option<(String, usize)>,
        cached: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Completion {
    config: FieldCompletion,
    revision: u64,
    status: Status,
    cache: VecDeque<(String, Option<String>)>,
}

impl Completion {
    pub(crate) fn new(config: FieldCompletion, revision: u64, value: &str) -> Self {
        let mut completion = Self {
            config,
            revision,
            status: Status::Idle,
            cache: VecDeque::new(),
        };
        completion.refresh(value);
        completion
    }

    pub(crate) fn config(&self) -> FieldCompletion {
        self.config
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// Start a new value revision and resolve it from the cache when possible.
    pub(crate) fn invalidate(&mut self, value: &str) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("completion revisions exhausted");
        self.refresh(value);
    }

    fn refresh(&mut self, value: &str) {
        if value.is_empty() {
            self.status = Status::Idle;
            return;
        }
        let key = self.config.key(value);
        let Some(index) = self.cache.iter().position(|(entry, _)| *entry == key) else {
            self.status = Status::Pending;
            return;
        };
        let entry = self.cache.remove(index).expect("cache index");
        self.status = Status::Resolved {
            completion: self.matched(value, entry.1.as_deref()),
            cached: true,
        };
        self.cache.push_back(entry);
    }

    fn matched(&self, value: &str, completion: Option<&str>) -> Option<(String, usize)> {
        let completion = completion?;
        let start = self.config.suffix_start(value, completion)?;
        Some((completion.to_owned(), start))
    }

    pub(crate) fn request(&self, generation: u64, value: &str) -> Option<FieldCompletionRequest> {
        (self.status == Status::Pending).then(|| FieldCompletionRequest {
            ticket: FieldCompletionTicket {
                generation,
                provider: self.config.provider,
                revision: self.revision,
            },
            value: value.into(),
        })
    }

    /// Resolve the pending revision. Stale tickets leave the current state intact.
    pub(crate) fn finish(
        &mut self,
        ticket: FieldCompletionTicket,
        value: &str,
        completion: Option<String>,
    ) -> bool {
        if ticket.provider != self.config.provider
            || ticket.revision != self.revision
            || self.status != Status::Pending
        {
            return false;
        }
        let matched = self.matched(value, completion.as_deref());
        if self.config.cache > 0 {
            if self.cache.len() == self.config.cache {
                self.cache.pop_front();
            }
            self.cache.push_back((
                self.config.key(value),
                matched.as_ref().map(|(text, _)| text.clone()),
            ));
        }
        self.status = Status::Resolved {
            completion: matched,
            cached: false,
        };
        true
    }

    /// The canonical completion and its displayed suffix.
    pub(crate) fn visible(&self) -> Option<(&str, &str)> {
        match &self.status {
            Status::Resolved {
                completion: Some((text, start)),
                ..
            } => Some((text, &text[*start..])),
            _ => None,
        }
    }

    pub(crate) fn state(&self) -> FieldCompletionState {
        let visible = self.visible();
        FieldCompletionState {
            provider: self.config.provider,
            revision: self.revision,
            pending: self.status == Status::Pending,
            completion: visible.map(|(text, _)| text.into()),
            suffix: visible.map(|(_, suffix)| suffix.into()),
            cached: matches!(self.status, Status::Resolved { cached: true, .. }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes_start_at_grapheme_boundaries() {
        let exact = FieldCompletion::new(1);
        assert_eq!(exact.suffix_start("ab", "about"), Some(2));
        assert_eq!(exact.suffix_start("ab", "ab"), None);
        assert_eq!(exact.suffix_start("Ab", "about"), None);
        // A combining mark extends the final grapheme of the value.
        assert_eq!(exact.suffix_start("e", "e\u{301}clair"), None);
        let folded = exact.case_sensitive(false);
        assert_eq!(folded.suffix_start("al", "Alpha"), Some(2));
        assert_eq!(folded.suffix_start("STRASSE", "straße!"), Some(7));
        assert_eq!(folded.suffix_start("stras", "straße"), None);
        assert_eq!(folded.suffix_start("", "x"), Some(0));
    }
}
