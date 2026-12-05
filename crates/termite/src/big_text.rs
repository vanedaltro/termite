//! Big-digit text nodes: session operations around the alloc-only
//! [`crate::BigText`] layout.

use crate::{BigText, Error, Invalidation, Key, Session, ViewError, view::Kind};

impl Session {
    /// The big text mounted at `key`.
    pub fn big_text(&self, key: Key) -> Option<&BigText> {
        match &self.root.as_ref()?.find(key)?.kind {
            Kind::BigText(text) => Some(text),
            _ => None,
        }
    }

    /// Replace the text of a mounted big text node and return whether it
    /// changed. The component keeps its identity; layout is invalidated
    /// only when the measured width changes, otherwise only paint.
    pub fn set_big_text(&mut self, key: Key, text: impl Into<String>) -> Result<bool, Error> {
        self.ensure_open()?;
        let text = text.into();
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let Kind::BigText(big) = &mut node.kind else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if big.text == text {
            return Ok(false);
        }
        let candidate = BigText {
            text,
            ..(**big).clone()
        };
        if !candidate.valid() {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        let relayout = candidate.columns() != big.columns();
        **big = candidate;
        self.invalidate(if relayout {
            Invalidation::Layout
        } else {
            Invalidation::Paint
        });
        Ok(true)
    }
}
