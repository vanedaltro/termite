//! The live terminal on WebAssembly, where no terminal exists.
//!
//! `LiveTerminal` is uninhabited: opening one fails, so every method on it is
//! unreachable and the session's live and suspended paths compile unchanged.
//! WebAssembly hosts drive a headless session through [`crate::browser`].

use std::{convert::Infallible, io, time::Duration};

use crate::{
    Backend, Cursor, Error, InputModes, Rect, RenderedFrame, SessionOptions, Size, Viewport,
};

pub(crate) struct LiveTerminal(Infallible);

/// The cursor positions one draw writes (see the native terminal). The
/// stand-in never draws, so the fields are only written.
#[allow(dead_code)]
#[derive(Clone, Copy, Default)]
pub(crate) struct DrawCursors {
    pub(crate) cursor: Option<Cursor>,
    pub(crate) caret: Option<Cursor>,
}

impl LiveTerminal {
    pub(crate) fn open(_options: SessionOptions) -> Result<Self, Error> {
        Err(Error::unsupported("live terminal on WebAssembly"))
    }

    pub(crate) fn resume(&mut self, _requested: InputModes) -> Result<Size, Error> {
        match self.0 {}
    }

    pub(crate) fn size(&self) -> io::Result<Size> {
        match self.0 {}
    }

    pub(crate) const fn area(&self) -> Rect {
        match self.0 {}
    }

    pub(crate) const fn backend(&self) -> Backend {
        match self.0 {}
    }

    pub(crate) const fn viewport(&self) -> Viewport {
        match self.0 {}
    }

    pub(crate) fn refresh_panel(&mut self) -> Result<Option<Size>, Error> {
        match self.0 {}
    }

    pub(crate) const fn image_protocol(&self) -> crate::ImageProtocol {
        match self.0 {}
    }

    pub(crate) const fn scrolling_regions(&self) -> bool {
        match self.0 {}
    }

    pub(crate) fn scroll_rows(
        &mut self,
        _top: u16,
        _bottom: u16,
        _amount: i16,
        _cursor: Option<Cursor>,
    ) -> Result<(), Error> {
        match self.0 {}
    }

    pub(crate) fn clear(&mut self) -> io::Result<()> {
        match self.0 {}
    }

    pub(crate) fn insert_before(&mut self, _text: &str) -> Result<(), Error> {
        match self.0 {}
    }

    pub(crate) fn write_transcript(
        &mut self,
        _lines: &[crate::accessibility::TranscriptLine],
    ) -> io::Result<()> {
        match self.0 {}
    }

    pub(crate) fn write_effect(&mut self, _command: &[u8]) -> io::Result<()> {
        match self.0 {}
    }

    pub(crate) fn configure_input_modes(
        &mut self,
        _requested: InputModes,
    ) -> io::Result<InputModes> {
        match self.0 {}
    }

    pub(crate) fn input_modes(&self) -> InputModes {
        match self.0 {}
    }

    pub(crate) fn poll(
        &mut self,
        _timeout: Duration,
        _wake: Option<&crate::event_loop::Shared>,
    ) -> Result<Option<crate::routing::QueuedInput>, Error> {
        match self.0 {}
    }

    pub(crate) fn draw(
        &mut self,
        _frame: &RenderedFrame,
        _hyperlinks: bool,
        _cursors: DrawCursors,
        _pointer_shape: Option<&'static str>,
        _images: crate::ImageProtocol,
        _resync: bool,
    ) -> Result<(), Error> {
        match self.0 {}
    }

    pub(crate) fn probe_text_width(
        &mut self,
        _timeout: Duration,
    ) -> Result<(crate::ProbeReport, Option<String>), Error> {
        match self.0 {}
    }

    pub(crate) fn set_explicit_bidi(&mut self, _explicit: bool) -> io::Result<()> {
        match self.0 {}
    }

    pub(crate) fn restore(&mut self) -> io::Result<()> {
        match self.0 {}
    }
}

// Matches the native terminal, which restores the screen when dropped.
impl Drop for LiveTerminal {
    fn drop(&mut self) {
        match self.0 {}
    }
}
