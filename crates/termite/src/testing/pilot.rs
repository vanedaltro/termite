//! A scripted input driver for headless sessions.

use std::{
    ops::{Deref, DerefMut},
    time::Duration,
};

use crate::{
    Error, InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, PointerButton, PointerKind,
    RenderedFrame, RoutedInput, Session, Size, Theme, ViewError,
};

use super::SnapshotSource;

/// Drives a headless [`Session`] the way a person at a terminal would.
///
/// Every method injects normalized input through
/// [`Session::inject_interaction`] and immediately routes it with one
/// [`Session::poll_interaction`], returning what the runtime did, so tests can
/// feed actions to their own update logic. The pilot dereferences to its
/// session for everything else, such as `submit`, `set_stylesheet`, `focus`
/// and `query`.
///
/// Applications whose own step function polls input can call
/// `inject_interaction` through the pilot instead and keep their loop.
pub struct Pilot {
    session: Session,
}

impl Pilot {
    /// Open a headless session of this size with the default theme and every
    /// optional input report enabled.
    pub fn new(columns: u16, rows: u16) -> Result<Self, Error> {
        Session::headless(Size::new(columns, rows), Theme::default()).map(Self::from_session)
    }

    /// Drive an existing headless session.
    pub fn from_session(session: Session) -> Self {
        Self { session }
    }

    /// The driven session.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The driven session, for changes.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The driven session, consuming the pilot.
    pub fn into_session(self) -> Session {
        self.session
    }

    /// Inject one input and route it. Returns `None` when the headless session
    /// does not accept that kind of input.
    pub fn send(&mut self, input: InteractionInput) -> Result<Option<RoutedInput>, Error> {
        if !self.session.inject_interaction(input)? {
            return Ok(None);
        }
        self.session.poll_interaction(Duration::ZERO)
    }

    /// Press and route one key without modifiers.
    pub fn press(&mut self, key: KeySymbol) -> Result<Option<RoutedInput>, Error> {
        self.press_with(key, Modifiers::default())
    }

    /// Press and route one key with modifiers, such as Shift+Tab or Ctrl+K.
    pub fn press_with(
        &mut self,
        key: KeySymbol,
        modifiers: Modifiers,
    ) -> Result<Option<RoutedInput>, Error> {
        self.send(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        })
    }

    /// Type `text` one grapheme cluster at a time, in order.
    ///
    /// A cluster of one character is pressed as its key. A cluster of several
    /// characters (an emoji sequence, a letter with combining marks) is sent
    /// as one `text` input, as a terminal or input method delivers it, so it
    /// is never split into keys. Clusters with control characters (such as
    /// CR LF) are still pressed one key per character.
    pub fn type_text(&mut self, text: &str) -> Result<Vec<RoutedInput>, Error> {
        let mut routed = Vec::new();
        for (_, cluster) in crate::text::clusters(text) {
            let mut characters = cluster.chars();
            match (characters.next(), characters.next()) {
                (Some(ch), None) => routed.extend(self.press(KeySymbol::Character(ch))?),
                _ if cluster.chars().any(char::is_control) => {
                    for ch in cluster.chars() {
                        routed.extend(self.press(KeySymbol::Character(ch))?);
                    }
                }
                _ => routed.extend(self.send(InteractionInput::Text {
                    text: cluster.into(),
                })?),
            }
        }
        Ok(routed)
    }

    /// Paste `text` as one bracketed paste.
    pub fn paste(&mut self, text: &str) -> Result<Option<RoutedInput>, Error> {
        self.send(InteractionInput::Paste { text: text.into() })
    }

    /// Press and release the left button on a cell.
    pub fn click_at(&mut self, column: u16, row: u16) -> Result<Vec<RoutedInput>, Error> {
        let mut routed = Vec::new();
        for pointer in [
            PointerKind::Down(PointerButton::Left),
            PointerKind::Up(PointerButton::Left),
        ] {
            routed.extend(self.send(InteractionInput::Pointer {
                column,
                row,
                pointer,
                modifiers: Modifiers::default(),
            })?);
        }
        Ok(routed)
    }

    /// Click the middle of a node's visible area.
    pub fn click_key(&mut self, key: Key) -> Result<Vec<RoutedInput>, Error> {
        let (column, row) = self.click_point(key)?;
        self.click_at(column, row)
    }

    /// Click the first node, in tree order, that matches a stylesheet selector.
    pub fn click(&mut self, selector: &str) -> Result<Vec<RoutedInput>, Error> {
        let key = *self
            .session
            .query(selector)?
            .first()
            .ok_or(Error::InvalidView(ViewError::QueryNoMatch))?;
        self.click_key(key)
    }

    /// The cell a click on `key` uses: the middle of its visible area.
    pub fn click_point(&mut self, key: Key) -> Result<(u16, u16), Error> {
        let frame = self.session.inspect_frame()?;
        let size = frame.size();
        let clip = frame
            .geometry()
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.clip.intersection(entry.bounds))
            .filter(|clip| clip.width > 0 && clip.height > 0)
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let column = clip.x + i32::from((clip.width - 1) / 2);
        let row = clip.y + i32::from((clip.height - 1) / 2);
        match (u16::try_from(column), u16::try_from(row)) {
            (Ok(column), Ok(row)) if column < size.columns && row < size.rows => Ok((column, row)),
            _ => Err(Error::InvalidView(ViewError::UnknownComponent(key))),
        }
    }

    /// Resize the headless viewport and route the resize.
    pub fn resize(&mut self, columns: u16, rows: u16) -> Result<Option<RoutedInput>, Error> {
        self.send(InteractionInput::Resize { columns, rows })
    }

    /// Advance the session's virtual clock, running due timers and motion.
    pub fn advance(&mut self, elapsed: Duration) -> Result<(), Error> {
        self.session.advance_clock(elapsed)
    }

    /// Paint and return the current frame.
    pub fn frame(&mut self) -> Result<RenderedFrame, Error> {
        self.session.inspect_frame().cloned()
    }

    /// The current frame's symbols, one line per row, without styles.
    pub fn screen_text(&mut self) -> Result<String, Error> {
        let frame = self.frame()?;
        let columns = usize::from(frame.size().columns).max(1);
        Ok(frame
            .cells()
            .chunks(columns)
            .map(|row| {
                row.iter()
                    .map(|cell| cell.symbol.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

impl Deref for Pilot {
    type Target = Session;

    fn deref(&self) -> &Session {
        &self.session
    }
}

impl DerefMut for Pilot {
    fn deref_mut(&mut self) -> &mut Session {
        &mut self.session
    }
}

impl SnapshotSource for Pilot {
    fn snapshot_frame(&mut self) -> Result<RenderedFrame, Error> {
        self.frame()
    }
}
