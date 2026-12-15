//! The terminal an immediate-mode application draws to.

use std::time::Duration;

use super::{Buffer, Frame, RetainedRenderer};
use crate::{
    Cursor, Error, InteractionInput, Node, PostedMessage, Rect, RuntimeEvent, Session,
    SessionEvent, SessionOptions, Size, Theme, Waker,
};

/// The node key of the buffer an immediate frame is presented through.
const ROOT: crate::Key = 1;

/// What [`ImmediateTerminal::next_event`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImmediateEvent {
    /// A key, pointer, paste or focus report from the terminal (or injected
    /// into a headless terminal).
    Input(InteractionInput),
    /// The terminal changed size. The next frame has the new size.
    Resized(Size),
    /// A message posted through a [`Waker`] or [`ImmediateTerminal::post`].
    Posted(PostedMessage),
    /// A timer tick or finished worker from the session's scheduler.
    Runtime(RuntimeEvent),
    /// [`Waker::wake`] was called with no message.
    Woken,
    /// The session has an animation step or a toast due: draw.
    Frame,
}

impl ImmediateEvent {
    fn from_input(input: InteractionInput) -> Self {
        match input {
            InteractionInput::Resize { columns, rows } => Self::Resized(Size::new(columns, rows)),
            input => Self::Input(input),
        }
    }
}

/// A terminal for applications that own their loop and redraw every frame.
///
/// ```no_run
/// use std::time::Duration;
/// use termite::{InteractionInput, KeySymbol, Theme};
/// use termite::immediate::{ImmediateEvent, ImmediateTerminal};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut terminal = ImmediateTerminal::live(Theme::default())?;
/// let mut presses = 0;
/// loop {
///     terminal.draw(|frame| {
///         let text = format!("pressed {presses} keys, q quits");
///         frame.render_widget(text.as_str(), frame.area());
///     })?;
///     if let Some(ImmediateEvent::Input(InteractionInput::Key { key, .. })) =
///         terminal.poll_event(Duration::from_millis(250))?
///     {
///         if key == KeySymbol::Character('q') {
///             break;
///         }
///         presses += 1;
///     }
/// }
/// terminal.close()
/// # }
/// ```
///
/// It wraps a [`Session`], so the frame goes through Termite's renderer:
/// cell diffing, minimal terminal output, the color policy, capability
/// fallbacks, snapshots and SVG export are the same as for a retained view.
/// Events come from the same input decoding, so the session's [`Waker`],
/// posted messages, async [`Session::next_event`] and resize reports work
/// unchanged; [`ImmediateTerminal::session_mut`] reaches the rest.
pub struct ImmediateTerminal {
    session: Session,
    renderer: ImmediateRenderer,
}

/// Builds immediate frames and presents them through a [`Session`] the
/// caller owns.
///
/// [`ImmediateTerminal`] uses one internally. Use it directly when another
/// owner drives the session, such as a
/// `browser::BrowserPage` (feature `web`) for WebAssembly or a
/// browser host: call [`ImmediateRenderer::present`] from the transport's
/// dispatch callback and the transport paints the frame.
pub struct ImmediateRenderer {
    buffer: Buffer,
    retained: RetainedRenderer,
    frames: u64,
}

impl ImmediateRenderer {
    /// A renderer whose retained nodes use `theme`.
    pub fn new(theme: Theme) -> Self {
        Self {
            buffer: Buffer::empty(Rect::default()),
            retained: RetainedRenderer::new(theme),
            frames: 0,
        }
    }

    /// The number of frames presented so far.
    pub fn frame_count(&self) -> u64 {
        self.frames
    }

    /// The theme retained nodes drawn into frames use.
    pub fn set_theme(&mut self, theme: Theme) {
        self.retained.set_theme(theme);
    }

    /// The stylesheet retained nodes drawn into frames use.
    pub fn set_stylesheet(&mut self, css: &str) -> Result<(), Error> {
        self.retained.set_stylesheet(css)
    }

    /// Build a frame at the session's size with `paint` and make it the
    /// session's view, without flushing it to a terminal. The session's
    /// previous view is replaced.
    pub fn present(
        &mut self,
        session: &mut Session,
        paint: impl FnOnce(&mut Frame<'_>),
    ) -> Result<(), Error> {
        self.try_present(session, |frame| {
            paint(frame);
            Ok::<(), Error>(())
        })
    }

    /// [`ImmediateRenderer::present`] with a fallible closure: on an error
    /// the session keeps its previous view.
    pub fn try_present<E: From<Error>>(
        &mut self,
        session: &mut Session,
        paint: impl FnOnce(&mut Frame<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        let size = refresh_size(session)?;
        self.buffer.resize(Rect::new(0, 0, size.columns, size.rows));
        self.buffer.reset();
        let mut frame = Frame::new(&mut self.buffer, &mut self.retained, self.frames);
        let painted = paint(&mut frame);
        let cursor = frame.cursor;
        if let Some(error) = frame.error.take() {
            return Err(error.into());
        }
        painted?;
        session.submit(Node::cell_buffer(ROOT, self.buffer.cells().clone()))?;
        session.set_cursor(cursor.map(|(column, row)| Cursor { column, row }))?;
        self.frames += 1;
        Ok(())
    }
}

/// The size of the session's next frame, following a live terminal that
/// was resized since the last poll.
fn refresh_size(session: &mut Session) -> Result<Size, Error> {
    session.ensure_open()?;
    #[cfg(not(target_arch = "wasm32"))]
    if let crate::Mode::Live(terminal) = &mut session.mode {
        let size = match terminal.refresh_panel()? {
            Some(size) => size,
            None => terminal.size()?,
        };
        if size != session.size {
            crate::cell_count(size)?;
            session.size = size;
            session.invalidate(crate::Invalidation::Layout);
        }
    }
    Ok(session.size)
}

impl ImmediateTerminal {
    /// A terminal of a fixed size with no terminal attached, for tests,
    /// snapshots and exports. Use [`ImmediateTerminal::inject`] to feed it
    /// input.
    pub fn headless(size: Size, theme: Theme) -> Result<Self, Error> {
        Ok(Self::from_session(Session::headless(size, theme)?))
    }

    /// Take over the whole terminal (the alternate screen) through
    /// Crossterm, with the default input reports.
    pub fn live(theme: Theme) -> Result<Self, Error> {
        Ok(Self::from_session(Session::live(theme)?))
    }

    /// Open a terminal with explicit options: a backend, an inline or fixed
    /// viewport, input reports and scrolling regions.
    pub fn with_options(options: SessionOptions, theme: Theme) -> Result<Self, Error> {
        Ok(Self::from_session(Session::open(options, theme)?))
    }

    /// Present immediate frames through an existing session. The session's
    /// current view is replaced by the first frame.
    pub fn from_session(session: Session) -> Self {
        let theme = session.theme;
        Self {
            session,
            renderer: ImmediateRenderer::new(theme),
        }
    }

    /// The underlying session.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The underlying session: its waker, timers, color policy, title,
    /// clipboard and every other runtime service.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The underlying session, consuming the terminal.
    pub fn into_session(self) -> Session {
        self.session
    }

    /// The number of frames drawn so far.
    pub fn frame_count(&self) -> u64 {
        self.renderer.frame_count()
    }

    /// The size the next frame will have.
    pub fn size(&mut self) -> Result<Size, Error> {
        refresh_size(&mut self.session)
    }

    /// Replace the theme, used for retained nodes drawn into frames.
    pub fn set_theme(&mut self, theme: Theme) -> Result<(), Error> {
        self.session.set_theme(theme)?;
        self.renderer.set_theme(theme);
        Ok(())
    }

    /// The stylesheet retained nodes use when a frame draws them with
    /// [`Frame::render_node`].
    pub fn set_stylesheet(&mut self, css: &str) -> Result<(), Error> {
        self.session.ensure_open()?;
        self.renderer.set_stylesheet(css)
    }

    /// Build a frame with `paint` and hand it to the session without
    /// flushing it to the terminal; `draw` calls it and then flushes.
    pub fn prepare(&mut self, paint: impl FnOnce(&mut Frame<'_>)) -> Result<(), Error> {
        let Self { session, renderer } = self;
        crate::text::with_profile(session.width_profile(), || renderer.present(session, paint))
    }

    /// Draw one frame: run `paint`, then let Termite diff the cells against
    /// the terminal and write only what changed. Returns the painted frame,
    /// which snapshot and SVG helpers accept.
    pub fn draw(
        &mut self,
        paint: impl FnOnce(&mut Frame<'_>),
    ) -> Result<crate::RenderedFrame, Error> {
        self.prepare(paint)?;
        self.session.draw()
    }

    /// [`ImmediateTerminal::draw`] with a fallible closure: an error from
    /// `paint` leaves the terminal showing the previous frame.
    pub fn try_draw<E: From<Error>>(
        &mut self,
        paint: impl FnOnce(&mut Frame<'_>) -> Result<(), E>,
    ) -> Result<crate::RenderedFrame, E> {
        let Self { session, renderer } = self;
        crate::text::with_profile(session.width_profile(), || {
            renderer.try_present(session, paint)
        })?;
        Ok(self.session.draw()?)
    }

    /// The frame the terminal shows now, painted if the session has
    /// pending changes.
    pub fn current_frame(&mut self) -> Result<crate::RenderedFrame, Error> {
        self.session.inspect_frame().cloned()
    }

    /// Wait up to `timeout` for the next event.
    ///
    /// Deprecated since 0.6: the same method is now
    /// [`ImmediateTerminal::poll_event`]. In 0.7 the name `next_event` moves
    /// to the asynchronous read that is [`ImmediateTerminal::next_event_async`]
    /// today, matching [`Session::next_event`](crate::Session::next_event).
    #[deprecated(since = "0.6.0", note = "renamed to `poll_event`")]
    pub fn next_event(&mut self, timeout: Duration) -> Result<Option<ImmediateEvent>, Error> {
        self.poll_event(timeout)
    }

    /// Wait up to `timeout` for the next event, blocking the thread. Returns
    /// `None` when the timeout passes or a [`Waker`] woke the loop without a
    /// message.
    pub fn poll_event(&mut self, timeout: Duration) -> Result<Option<ImmediateEvent>, Error> {
        if let Some(message) = self.session.poll_posted()? {
            return Ok(Some(ImmediateEvent::Posted(message)));
        }
        if let Some(routed) = self.session.poll_interaction(timeout)? {
            return Ok(Some(ImmediateEvent::from_input(routed.input)));
        }
        if let Some(message) = self.session.poll_posted()? {
            return Ok(Some(ImmediateEvent::Posted(message)));
        }
        if let Some(event) = self.session.poll_runtime()? {
            return Ok(Some(ImmediateEvent::Runtime(event)));
        }
        Ok(None)
    }

    /// Wait for the next event without blocking the thread, on any
    /// executor (see [`Session::next_event`]).
    pub async fn next_event_async(&mut self) -> Result<ImmediateEvent, Error> {
        Ok(match self.session.next_event().await? {
            SessionEvent::Input(routed) => ImmediateEvent::from_input(routed.input),
            SessionEvent::Posted(message) => ImmediateEvent::Posted(message),
            SessionEvent::Runtime(event) => ImmediateEvent::Runtime(event),
            SessionEvent::Woken => ImmediateEvent::Woken,
            SessionEvent::Frame => ImmediateEvent::Frame,
        })
    }

    /// A cloneable handle other threads and tasks use to wake the loop and
    /// post messages to it.
    pub fn waker(&mut self) -> Waker {
        self.session.waker()
    }

    /// Queue a message from the loop's own thread.
    pub fn post(&mut self, tag: u64, payload: Option<String>) -> Result<(), Error> {
        self.session.post(tag, payload)
    }

    /// Queue input on a headless terminal, as the terminal would report
    /// it. A [`InteractionInput::Resize`] changes the size of the frames
    /// drawn after the event is read. Returns false when the input report
    /// is disabled.
    pub fn inject(&mut self, input: InteractionInput) -> Result<bool, Error> {
        self.session.inject_interaction(input)
    }

    /// Restore the terminal and close the session.
    pub fn close(&mut self) -> Result<(), Error> {
        self.session.close()
    }
}

impl crate::testing::SnapshotSource for ImmediateTerminal {
    fn snapshot_frame(&mut self) -> Result<crate::RenderedFrame, Error> {
        self.current_frame()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::backend_output::{changed_cells, draw_ansi};
    use crate::immediate::{CellStyle, Paragraph};

    /// The bytes the live terminal writes to move from `previous` to `next`.
    fn output(previous: Option<&crate::RenderedFrame>, next: &crate::RenderedFrame) -> Vec<u8> {
        let size = next.size();
        let mut bytes = Vec::new();
        draw_ansi(
            &mut bytes,
            Rect::new(0, 0, size.columns, size.rows),
            changed_cells(previous, next, size, false),
            false,
        )
        .unwrap();
        bytes
    }

    #[test]
    fn redrawing_the_whole_frame_writes_only_the_changed_cells() {
        let mut terminal =
            ImmediateTerminal::headless(Size::new(40, 10), Theme::default()).unwrap();
        let scene = |value: u32| {
            move |frame: &mut Frame<'_>| {
                frame.set_style(frame.area(), CellStyle::new().bg(crate::Color::Indexed(17)));
                let text = format!("Requests served: {value}");
                frame.render_widget(Paragraph::plain(text), frame.area());
                frame
                    .buffer_mut()
                    .set_string(0, 9, "q quit", CellStyle::new().bold());
            }
        };
        let first = terminal.draw(scene(41)).unwrap();
        let second = terminal.draw(scene(42)).unwrap();
        let changed: Vec<_> = changed_cells(Some(&first), &second, second.size(), false)
            .map(|(column, row, cell, _)| (column, row, cell.symbol().to_owned()))
            .collect();
        assert_eq!(changed, [(18, 0, "2".to_owned())]);
        let full = output(None, &first);
        let update = output(Some(&first), &second);
        assert!(
            update.len() * 10 < full.len(),
            "{} vs {}",
            update.len(),
            full.len()
        );
        assert!(String::from_utf8_lossy(&update).contains('2'));
        // An identical frame writes nothing at all.
        let third = terminal.draw(scene(42)).unwrap();
        assert!(output(Some(&second), &third).is_empty());
    }
}
