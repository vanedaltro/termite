use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Write},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        KeyboardEnhancementFlags, MouseButton, MouseEventKind, PopKeyboardEnhancementFlags,
        PushKeyboardEnhancementFlags,
    },
    execute, queue,
    style::{Attribute, Color as TerminalColor, SetAttribute},
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::{
    AttributedStyle, Backend, Cursor, Error, InputModes, InteractionInput, KeyPhase, KeySymbol,
    Modifiers, PointerButton, PointerKind, Rect, RenderedFrame, SessionOptions, Size, Viewport,
    backend_output::{Fullscreen, write_hyperlink_style},
    panel::Panel,
};

static TERMINAL_OWNED: AtomicBool = AtomicBool::new(false);

pub(crate) struct LiveTerminal {
    surface: Option<Surface>,
    backend: Backend,
    viewport: Viewport,
    area: Rect,
    modes: TerminalModes,
    linked_cells: Vec<(u16, u16)>,
    pointer_shape: Option<&'static str>,
    scrolling_regions: bool,
    needs_clear: bool,
    /// Graphics protocol images on screen.
    images: crate::image::ProtocolImages,
    /// The graphics protocol detected for this terminal.
    image_protocol: crate::ImageProtocol,
    /// The width probe switched DEC mode 2027 on; it is switched off on
    /// close and suspend and on again on resume.
    grapheme_mode: bool,
    /// The session reorders bidirectional text: explicit bidi mode (BDSM
    /// reset) is requested while acquired and restored on close and suspend.
    explicit_bidi: bool,
    /// The screen-reader mode writes a transcript instead of cells.
    transcript: bool,
    /// Direct terminal reads while Kitty key phases are on.
    #[cfg(unix)]
    raw_input: RawInput,
}

/// Terminal input decoded by Termite instead of Crossterm.
#[cfg(unix)]
#[derive(Default)]
struct RawInput {
    active: bool,
    decoder: crate::kitty_input::Decoder,
    pending: std::collections::VecDeque<InteractionInput>,
}

/// The cursor positions one draw writes: the application cursor, shown, and
/// the followed caret, which only moves the hidden cursor.
#[derive(Clone, Copy, Default)]
pub(crate) struct DrawCursors {
    pub(crate) cursor: Option<Cursor>,
    pub(crate) caret: Option<Cursor>,
}

// One surface exists per live session, so boxing the panel saves nothing.
#[allow(clippy::large_enum_variant)]
enum Surface {
    Fullscreen(Box<Fullscreen>),
    Panel(Panel),
    /// The screen-reader mode: plain lines appended in the normal screen
    /// buffer, never cells. The area only sizes the layout.
    Transcript,
}

#[derive(Default)]
struct TerminalModes {
    raw: bool,
    alternate: bool,
    hidden: bool,
    input: InputModes,
    /// DEC mode 2027 (grapheme cluster widths) is on.
    grapheme_widths: bool,
    /// ECMA-48 BDSM is reset (explicit mode): the terminal does not reorder.
    explicit_bidi: bool,
}

impl LiveTerminal {
    pub(crate) fn open(options: SessionOptions) -> Result<Self, Error> {
        Self::open_after_raw(options, || Ok(()))
    }

    fn open_after_raw(
        options: SessionOptions,
        after_raw: impl FnOnce() -> io::Result<()>,
    ) -> Result<Self, Error> {
        let SessionOptions {
            backend,
            viewport,
            input: requested,
            scrolling_regions,
            accessibility,
        } = options;
        let transcript = accessibility.screen_reader;
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(Error::NoTerminal);
        }
        // Frames, hyperlinks and cursor shapes are written as VT sequences, so
        // a Windows console must accept them (Windows 10 1809 or later).
        // Crossterm switches on virtual terminal processing for this check.
        #[cfg(windows)]
        if !crossterm::ansi_support::supports_ansi() {
            return Err(Error::Io(io::Error::other(
                "the console does not support virtual terminal sequences",
            )));
        }
        if TERMINAL_OWNED.swap(true, Ordering::AcqRel) {
            return Err(Error::TerminalInUse);
        }
        let mut live = Self {
            surface: None,
            backend,
            viewport,
            area: Rect::default(),
            modes: TerminalModes::default(),
            linked_cells: Vec::new(),
            pointer_shape: None,
            scrolling_regions: scrolling_regions
                && !transcript
                && cfg!(unix)
                && backend == Backend::Crossterm
                && viewport == Viewport::Fullscreen,
            needs_clear: false,
            images: Default::default(),
            image_protocol: crate::ImageProtocol::detect(),
            #[cfg(unix)]
            raw_input: RawInput::default(),
            grapheme_mode: false,
            explicit_bidi: false,
            transcript,
        };
        live.acquire(requested, after_raw)?;
        Ok(live)
    }

    fn acquire(
        &mut self,
        requested: InputModes,
        after_raw: impl FnOnce() -> io::Result<()>,
    ) -> Result<(), Error> {
        let (columns, rows) = terminal::size()?;
        let screen = Size::new(columns, rows);
        crate::cell_count(screen)?;
        if !terminal::is_raw_mode_enabled()? {
            self.modes.raw = true;
            terminal::enable_raw_mode()?;
        }
        after_raw()?;
        if self.transcript {
            // No alternate screen, no hidden cursor and no cell output: the
            // transcript is appended where the shell left the cursor.
            self.modes.acquire_input(requested)?;
            self.surface = Some(Surface::Transcript);
            self.area = self.transcript_area(screen);
            self.needs_clear = false;
            return Ok(());
        }
        let (surface, area) = if self.viewport == Viewport::Fullscreen {
            self.modes.acquire_input(requested)?;
            self.modes.alternate = true;
            execute!(io::stdout(), EnterAlternateScreen)?;
            let renderer = Box::new(Fullscreen::open(self.backend, screen)?);
            (
                Surface::Fullscreen(renderer),
                Rect::new(0, 0, columns, rows),
            )
        } else {
            let panel = Panel::new(self.viewport, screen, io::stdout())?;
            self.modes.acquire_input(requested)?;
            let area = panel.area();
            (Surface::Panel(panel), area)
        };
        self.surface = Some(surface);
        self.area = area;
        self.needs_clear = false;
        self.modes.set_hidden(true)?;
        if self.grapheme_mode && !self.modes.grapheme_widths {
            self.modes.grapheme_widths = true;
            let mut stdout = io::stdout().lock();
            stdout
                .write_all(b"\x1b[?2027h")
                .and_then(|()| stdout.flush())?;
        }
        if self.explicit_bidi {
            self.modes.set_explicit_bidi(true)?;
        }
        Ok(())
    }

    /// Ask a terminal that implements the Terminal BiDi proposal (VTE,
    /// mlterm) not to reorder the text Termite already reorders: `CSI 8 l`
    /// (BDSM explicit mode), with `CSI 8 h` written back on close, suspend
    /// and when turned off. Other terminals ignore both sequences. The
    /// screen-reader transcript is written in logical order, so the terminal
    /// keeps reordering it and nothing is requested.
    pub(crate) fn set_explicit_bidi(&mut self, explicit: bool) -> io::Result<()> {
        self.explicit_bidi = explicit;
        if self.surface.is_some() && !self.transcript {
            self.modes.set_explicit_bidi(explicit)?;
        }
        Ok(())
    }

    /// The layout area of the screen-reader mode: the viewport's size at the
    /// origin, since nothing is painted.
    fn transcript_area(&self, screen: Size) -> Rect {
        match self.viewport {
            Viewport::Fixed { .. } => {
                let area = self.viewport.fixed_area(screen);
                Rect::new(0, 0, area.width, area.height)
            }
            Viewport::Inline { rows } => Rect::new(0, 0, screen.columns, rows.min(screen.rows)),
            _ => Rect::new(0, 0, screen.columns, screen.rows),
        }
    }

    /// Append transcript lines in the normal screen buffer, each ending with
    /// a carriage return and line feed so the cursor rests after the last.
    pub(crate) fn write_transcript(
        &mut self,
        lines: &[crate::accessibility::TranscriptLine],
    ) -> io::Result<()> {
        let mut output = Vec::new();
        for line in lines {
            output.extend_from_slice(line.text.as_bytes());
            output.extend_from_slice(b"\r\n");
        }
        let mut stdout = io::stdout().lock();
        stdout.write_all(&output).and_then(|()| stdout.flush())
    }

    /// Run the width probe on the first row of the session's area. Only the
    /// Crossterm backend on Unix reads the replies (before its own event
    /// reader); other backends and platforms report why the probe did not run.
    pub(crate) fn probe_text_width(
        &mut self,
        timeout: Duration,
    ) -> Result<(crate::ProbeReport, Option<String>), Error> {
        if self.transcript {
            return Ok((
                crate::ProbeReport::skipped("the screen-reader mode writes no cells to measure"),
                None,
            ));
        }
        if self.backend != Backend::Crossterm || !cfg!(unix) {
            return Ok((
                crate::ProbeReport::skipped(
                    "the width probe needs the crossterm backend on a Unix terminal",
                ),
                None,
            ));
        }
        if self.area.empty() {
            return Ok((crate::ProbeReport::skipped("the session has no rows"), None));
        }
        #[cfg(unix)]
        {
            let row = u16::try_from(self.area.y.max(0))
                .unwrap_or(0)
                .saturating_add(1);
            let mut stdout = io::stdout().lock();
            let (report, version) = crate::width_probe::run(
                &mut stdout,
                crate::event_loop::os::terminal_input(),
                row,
                timeout,
            )?;
            use crate::Mode2027;
            if report.mode_2027_enabled {
                self.grapheme_mode = true;
                self.modes.grapheme_widths = true;
            } else if !matches!(
                report.mode_2027_before,
                Mode2027::Set | Mode2027::PermanentlySet | Mode2027::PermanentlyReset
            ) {
                // The probe asked for mode 2027 without knowing whether the
                // terminal had it off; without a confirmed switch, undo it.
                stdout.write_all(b"\x1b[?2027l")?;
                stdout.flush()?;
            }
            drop(stdout);
            // The scratch row was erased: repaint everything next frame.
            self.needs_clear = true;
            Ok((report, version))
        }
        #[cfg(not(unix))]
        {
            let _ = timeout;
            unreachable!("checked above")
        }
    }

    pub(crate) fn resume(&mut self, requested: InputModes) -> Result<Size, Error> {
        self.acquire(requested, || Ok(()))?;
        Ok(self.size()?)
    }

    pub(crate) fn size(&self) -> io::Result<Size> {
        match self.surface.as_ref().expect("terminal is open") {
            Surface::Fullscreen(renderer) => renderer.dimensions(),
            Surface::Panel(panel) => Ok(Size::new(panel.area().width, panel.area().height)),
            Surface::Transcript => Ok(Size::new(self.area.width, self.area.height)),
        }
    }

    pub(crate) const fn area(&self) -> Rect {
        self.area
    }

    pub(crate) const fn backend(&self) -> Backend {
        self.backend
    }

    pub(crate) const fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub(crate) fn refresh_panel(&mut self) -> Result<Option<Size>, Error> {
        if !matches!(self.surface, Some(Surface::Panel(_))) {
            return Ok(None);
        }
        let (columns, rows) = terminal::size()?;
        self.resize_panel(Size::new(columns, rows)).map(Some)
    }

    fn resize_panel(&mut self, screen: Size) -> Result<Size, Error> {
        crate::cell_count(screen)?;
        if let Some(Surface::Panel(panel)) = &mut self.surface {
            panel.resize(screen)?;
            if self.area != panel.area() {
                self.linked_cells.clear();
                self.area = panel.area();
            }
            Ok(Size::new(self.area.width, self.area.height))
        } else if matches!(self.surface, Some(Surface::Transcript)) {
            self.area = self.transcript_area(screen);
            Ok(Size::new(self.area.width, self.area.height))
        } else {
            self.area = Rect::new(0, 0, screen.columns, screen.rows);
            Ok(screen)
        }
    }

    /// The graphics protocol detected for this terminal.
    pub(crate) const fn image_protocol(&self) -> crate::ImageProtocol {
        self.image_protocol
    }

    pub(crate) const fn scrolling_regions(&self) -> bool {
        self.scrolling_regions
    }

    pub(crate) fn scroll_rows(
        &mut self,
        top: u16,
        bottom: u16,
        amount: i16,
        cursor: Option<Cursor>,
    ) -> Result<(), Error> {
        if !self.scrolling_regions {
            return Err(Error::unsupported("terminal scrolling regions"));
        }
        let rows = self.size()?.rows;
        if bottom > rows || bottom.saturating_sub(top) < 2 {
            return Err(Error::InvalidSize);
        }
        let amount =
            i32::from(amount).clamp(-i32::from(bottom - top), i32::from(bottom - top)) as i16;
        if amount != 0 {
            let Some(Surface::Fullscreen(renderer)) = &mut self.surface else {
                unreachable!("scroll region requires a fullscreen backend");
            };
            renderer.scroll(top..bottom, amount)?;
            self.needs_clear = true;
            if let Some(point) = cursor {
                execute!(io::stdout(), MoveTo(point.column, point.row))?;
            }
        }
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> io::Result<()> {
        self.linked_cells.clear();
        self.needs_clear = false;
        let deletes = self.images.clear();
        if !deletes.is_empty() {
            self.write_effect(&deletes)?;
        }
        match self.surface.as_mut().expect("terminal is open") {
            Surface::Fullscreen(renderer) => renderer.erase(),
            Surface::Panel(panel) => panel.clear(),
            Surface::Transcript => Ok(()),
        }
    }

    pub(crate) fn insert_before(&mut self, text: &str) -> Result<(), Error> {
        if !matches!(self.viewport, Viewport::Inline { .. }) {
            return Err(Error::unsupported("inline scrollback"));
        }
        if matches!(self.surface, Some(Surface::Transcript)) {
            let lines: Vec<_> = text
                .split_terminator('\n')
                .map(|line| crate::accessibility::TranscriptLine {
                    kind: crate::accessibility::TranscriptKind::Output,
                    text: crate::accessibility::plain_line(line),
                })
                .collect();
            return Ok(self.write_transcript(&lines)?);
        }
        self.refresh_panel()?;
        let Some(Surface::Panel(panel)) = &mut self.surface else {
            unreachable!("inline viewport uses a panel");
        };
        panel.insert_before(text)?;
        self.area = panel.area();
        self.linked_cells.clear();
        Ok(())
    }

    /// Write a control sequence after the last flushed frame on the owning adapter.
    pub(crate) fn write_effect(&mut self, command: &[u8]) -> io::Result<()> {
        match self.surface.as_mut().expect("terminal is open") {
            Surface::Fullscreen(renderer) => renderer.write_control(command),
            Surface::Panel(panel) => panel.write_control(command),
            Surface::Transcript => {
                let mut stdout = io::stdout().lock();
                stdout.write_all(command).and_then(|()| stdout.flush())
            }
        }
    }

    pub(crate) fn configure_input_modes(
        &mut self,
        requested: InputModes,
    ) -> io::Result<InputModes> {
        self.modes.acquire_input(requested)?;
        Ok(self.modes.input)
    }

    pub(crate) fn input_modes(&self) -> InputModes {
        self.modes.input
    }

    /// Read one input, waiting up to `timeout`. With `wake`, a wake, post or
    /// worker result on another thread ends the wait early.
    pub(crate) fn poll(
        &mut self,
        timeout: Duration,
        wake: Option<&crate::event_loop::Shared>,
    ) -> Result<Option<crate::routing::QueuedInput>, Error> {
        use crate::routing::QueuedInput;

        if !resize_handler_patched() {
            // Crossterm installs its resize handler with its event source on
            // the first poll. Create it without waiting, so the handler is
            // fixed before this poll blocks. Input is only read while the
            // application polls, so a host reading its own stdin is unaffected.
            event::poll(Duration::ZERO)?;
            resize_handler_on_alternate_stack();
        }
        let Some(mut input) = self.next_input(timeout, wake)? else {
            return Ok(None);
        };
        match &mut input {
            InteractionInput::Resize { columns, rows } => {
                let size = self.resize_panel(Size::new(*columns, *rows))?;
                *columns = size.columns;
                *rows = size.rows;
            }
            InteractionInput::Pointer {
                column,
                row,
                pointer,
                ..
            } if self.viewport != Viewport::Fullscreen => {
                let outside = !self.area.contains(i32::from(*column), i32::from(*row));
                let tracks_pointer = matches!(
                    pointer,
                    PointerKind::Move | PointerKind::Drag(_) | PointerKind::Up(_)
                );
                *column = column.saturating_sub(self.area.x as u16);
                *row = row.saturating_sub(self.area.y as u16);
                if outside {
                    return Ok(tracks_pointer.then_some(QueuedInput::OutsidePointer(input)));
                }
            }
            _ => {}
        }
        Ok(Some(QueuedInput::Interaction(input)))
    }

    /// Wait until Crossterm has an event, or until `wake` reports work for
    /// the owner thread. Without `wake` this is Crossterm's own poll.
    ///
    /// Crossterm may buffer events it read earlier, so its non-blocking poll
    /// runs before every wait on the terminal input, the wake notifier and
    /// (on Unix) the resize pipe.
    fn wait_event(timeout: Duration, wake: Option<&crate::event_loop::Shared>) -> io::Result<bool> {
        use crate::event_loop::os;

        let Some(wake) = wake else {
            return event::poll(timeout);
        };
        let deadline = std::time::Instant::now().checked_add(timeout);
        loop {
            if event::poll(Duration::ZERO)? {
                return Ok(true);
            }
            let remaining = deadline.map_or(timeout, |deadline| {
                deadline.saturating_duration_since(std::time::Instant::now())
            });
            if remaining.is_zero() {
                return Ok(false);
            }
            let interrupt = wake.interrupt_notifier()?;
            // Drain before checking, so a wake after the check still ends the wait.
            interrupt.drain();
            if wake.interrupt_pending() {
                return Ok(false);
            }
            let resize = os::resize_notifier();
            let mut handles = vec![os::terminal_input(), interrupt.raw()];
            if let Some(resize) = resize {
                handles.push(resize.raw());
            }
            if let os::Wait::Ready(2) = os::wait(&handles, Some(remaining))?
                && let Some(resize) = resize
            {
                resize.drain();
            }
        }
    }

    #[cfg(not(windows))]
    fn next_input(
        &mut self,
        timeout: Duration,
        wake: Option<&crate::event_loop::Shared>,
    ) -> io::Result<Option<InteractionInput>> {
        #[cfg(unix)]
        if self.modes.input.key_phases || !self.raw_input.pending.is_empty() {
            return self.next_raw_input(timeout, wake);
        }
        if !Self::wait_event(timeout, wake)? {
            return Ok(None);
        }
        Ok(Some(normalize(event::read()?)))
    }

    /// Read the terminal bytes directly while Kitty key phases are on, so
    /// the associated text Crossterm drops reaches the session. Waits on the
    /// terminal input, the wake notifier and the resize pipe like
    /// [`Self::wait_event`].
    #[cfg(unix)]
    fn next_raw_input(
        &mut self,
        timeout: Duration,
        wake: Option<&crate::event_loop::Shared>,
    ) -> io::Result<Option<InteractionInput>> {
        use crate::event_loop::os;

        let raw = &mut self.raw_input;
        if self.modes.input.key_phases && !raw.active {
            // Take over from Crossterm: keep the events it already parsed.
            raw.active = true;
            while event::poll(Duration::ZERO)? {
                raw.pending.push_back(normalize(event::read()?));
            }
        } else if !self.modes.input.key_phases {
            // Key phases were turned off: hand back to Crossterm after the
            // inputs already decoded.
            raw.active = false;
            return Ok(raw.pending.pop_front());
        }
        let deadline = std::time::Instant::now().checked_add(timeout);
        let input = os::terminal_input();
        loop {
            if let Some(next) = raw.pending.pop_front() {
                return Ok(Some(next));
            }
            let remaining = deadline.map_or(timeout, |deadline| {
                deadline.saturating_duration_since(std::time::Instant::now())
            });
            let interrupt = wake
                .map(crate::event_loop::Shared::interrupt_notifier)
                .transpose()?;
            if let (Some(wake), Some(interrupt)) = (wake, &interrupt) {
                // Drain before checking, so a wake after the check still ends the wait.
                interrupt.drain();
                if wake.interrupt_pending() {
                    return Ok(None);
                }
            }
            let resize = os::resize_notifier();
            let mut handles = vec![input];
            handles.extend(resize.map(os::Notifier::raw));
            handles.extend(interrupt.as_ref().map(|interrupt| interrupt.raw()));
            match os::wait(&handles, Some(remaining))? {
                os::Wait::Ready(0) => {
                    let mut bytes = [0_u8; 4096];
                    // SAFETY: the buffer is writable for its length.
                    let read = unsafe { libc::read(input, bytes.as_mut_ptr().cast(), bytes.len()) };
                    if read < 0 {
                        let error = io::Error::last_os_error();
                        if !matches!(
                            error.kind(),
                            io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                        ) {
                            return Err(error);
                        }
                    } else if read == 0 {
                        return Err(io::ErrorKind::UnexpectedEof.into());
                    } else {
                        let length = usize::try_from(read).unwrap_or(0);
                        raw.decoder.feed(&bytes[..length], &mut raw.pending);
                        // A lone Escape byte with nothing after it is the key.
                        if raw.decoder.pending_escape()
                            && matches!(
                                os::wait(&[input], Some(Duration::ZERO))?,
                                os::Wait::Timeout
                            )
                        {
                            raw.decoder.flush_escape(&mut raw.pending);
                        }
                    }
                }
                os::Wait::Ready(1) if resize.is_some() => {
                    if let Some(resize) = resize {
                        resize.drain();
                    }
                    let (columns, rows) = terminal::size()?;
                    raw.pending
                        .push_back(InteractionInput::Resize { columns, rows });
                }
                os::Wait::Timeout => return Ok(raw.pending.pop_front()),
                os::Wait::Ready(_) | os::Wait::Interrupted => {}
            }
            if remaining.is_zero() && raw.pending.is_empty() {
                return Ok(None);
            }
        }
    }

    /// The Windows console reports every key release, while other terminals
    /// report releases only when key phases are enabled. Drop releases the
    /// session did not ask for, so keys act once, and keep waiting for the
    /// rest of the timeout.
    #[cfg(windows)]
    fn next_input(
        &self,
        timeout: Duration,
        wake: Option<&crate::event_loop::Shared>,
    ) -> io::Result<Option<InteractionInput>> {
        let deadline = std::time::Instant::now().checked_add(timeout);
        let mut wait = timeout;
        loop {
            if !Self::wait_event(wait, wake)? {
                return Ok(None);
            }
            let input = normalize(event::read()?);
            let unrequested_release = !self.modes.input.key_phases
                && matches!(
                    input,
                    InteractionInput::Key {
                        phase: KeyPhase::Release,
                        ..
                    }
                );
            if !unrequested_release {
                return Ok(Some(input));
            }
            if let Some(deadline) = deadline {
                wait = deadline.saturating_duration_since(std::time::Instant::now());
            }
        }
    }

    pub(crate) fn draw(
        &mut self,
        frame: &RenderedFrame,
        hyperlinks: bool,
        cursors: DrawCursors,
        pointer_shape: Option<&'static str>,
        images: crate::ImageProtocol,
        resync: bool,
    ) -> Result<(), Error> {
        let DrawCursors { cursor, caret } = cursors;
        let screen = match self.surface.as_ref().expect("terminal is open") {
            // The screen-reader mode writes its transcript, never cells.
            Surface::Transcript => return Ok(()),
            Surface::Fullscreen(renderer) => renderer.dimensions()?,
            Surface::Panel(_) => {
                let (columns, rows) = terminal::size()?;
                Size::new(columns, rows)
            }
        };
        let cell = if frame.image_placements().is_empty() {
            crate::image::DEFAULT_CELL_PIXELS
        } else {
            crate::image::terminal_cell_pixels()
        };
        let plan = crate::image::ProtocolImages::plan(
            frame,
            (self.area.x, self.area.y),
            screen,
            images,
            cell,
        );
        let (deletes, repaint) = self.images.withdraw(&plan);
        if !deletes.is_empty() {
            self.write_effect(&deletes)?;
        }
        if self.needs_clear || repaint {
            self.clear()?;
        }
        match self.surface.as_mut().expect("terminal is open") {
            Surface::Fullscreen(renderer) => self.area = renderer.paint(frame, resync)?,
            Surface::Panel(panel) => panel.draw(frame, resync)?,
            Surface::Transcript => {}
        }
        let shown = self.images.show(plan);
        if !shown.is_empty() {
            self.write_effect(&shown)?;
        }
        let area = self.area;
        let inside = |point: &Cursor| point.column < area.width && point.row < area.height;
        let visible_cursor = cursor.filter(inside);
        if hyperlinks || !self.linked_cells.is_empty() {
            self.draw_hyperlinks(frame, self.area, hyperlinks, resync)?;
        }
        // A followed caret moves the hidden cursor, so a terminal input method
        // draws its preedit there; an application cursor keeps priority.
        if let Some(point) = visible_cursor.or(caret.filter(inside)) {
            match self.surface.as_mut().expect("terminal is open") {
                Surface::Panel(panel) => panel.set_cursor(point)?,
                Surface::Fullscreen(_) => execute!(io::stdout(), MoveTo(point.column, point.row))?,
                Surface::Transcript => {}
            }
        }
        self.modes.set_hidden(visible_cursor.is_none())?;
        self.set_pointer_shape(pointer_shape)?;
        Ok(())
    }

    fn set_pointer_shape(&mut self, shape: Option<&'static str>) -> io::Result<()> {
        if self.pointer_shape == shape {
            return Ok(());
        }
        let mut stdout = io::stdout().lock();
        // Own one stack entry so closing a panel restores the host's pointer shape.
        match (self.pointer_shape, shape) {
            (None, Some(shape)) => write!(stdout, "\x1b]22;>{shape}\x1b\\")?,
            (Some(_), Some(shape)) => write!(stdout, "\x1b]22;={shape}\x1b\\")?,
            (_, None) => stdout.write_all(b"\x1b]22;<\x1b\\")?,
        }
        self.pointer_shape = shape;
        stdout.flush()
    }

    fn draw_hyperlinks(
        &mut self,
        frame: &RenderedFrame,
        area: Rect,
        enabled: bool,
        resync: bool,
    ) -> io::Result<()> {
        let mut cells: BTreeMap<_, _> = self
            .linked_cells
            .iter()
            .map(|&(column, row)| ((row, column), None))
            .collect();
        if enabled {
            for (column, row, url) in frame.hyperlink_cells() {
                cells.insert((row, column), Some(url));
            }
        }
        const END_LINK: &[u8] = b"\x1b]8;;\x1b\\";
        let mut output = Vec::new();
        let mut linked_cells = Vec::new();
        let mut run: Option<(u16, u16, AttributedStyle, Option<&str>)> = None;
        for ((row, column), target) in cells {
            let Some(cell) = frame.cell(column, row).filter(|cell| cell.width() > 0) else {
                continue;
            };
            if row >= area.height || cell.width() > area.width.saturating_sub(column) {
                continue;
            }
            let style = AttributedStyle {
                style: cell.style(),
                attributes: frame
                    .text_attributes(column, row)
                    .expect("visible frame cell"),
            };
            if run != Some((row, column, style, target)) {
                if run.is_some_and(|(_, _, _, active)| active.is_some()) {
                    output.extend_from_slice(END_LINK);
                }
                queue!(output, MoveTo(area.x as u16 + column, area.y as u16 + row))?;
                write_hyperlink_style(&mut output, style, self.backend)?;
                if let Some(url) = target {
                    write!(output, "\x1b]8;;{url}\x1b\\")?;
                }
            }
            if target.is_some() {
                linked_cells.push((column, row));
            }
            if resync && crate::backend_output::uncertain_width(cell.symbol()) {
                crate::backend_output::write_resynchronised(
                    &mut output,
                    cell.symbol(),
                    area.x as u16 + column,
                    cell.width(),
                )?;
            } else {
                output.extend_from_slice(cell.symbol().as_bytes());
            }
            run = Some((row, column + cell.width(), style, target));
        }
        if !output.is_empty() {
            if run.is_some_and(|(_, _, _, active)| active.is_some()) {
                output.extend_from_slice(END_LINK);
            }
            queue!(output, SetAttribute(Attribute::Reset))?;
            let mut terminal = io::stdout().lock();
            if let Err(error) = terminal.write_all(&output).and_then(|()| terminal.flush()) {
                let _ = terminal.write_all(END_LINK).and_then(|()| terminal.flush());
                return Err(error);
            }
        }
        self.linked_cells = linked_cells;
        Ok(())
    }

    pub(crate) fn restore(&mut self) -> io::Result<()> {
        let deletes = self.images.clear();
        let images = if deletes.is_empty() || self.surface.is_none() {
            Ok(())
        } else {
            self.write_effect(&deletes)
        };
        let pointer = images.and(self.set_pointer_shape(None));
        let hyperlinks = if self.linked_cells.is_empty() {
            Ok(())
        } else {
            self.linked_cells.clear();
            let mut terminal = io::stdout().lock();
            terminal
                .write_all(b"\x1b]8;;\x1b\\")
                .and_then(|()| terminal.flush())
        };
        let mut surface = self.surface.take();
        let positioned = if let Some(Surface::Panel(panel)) = &mut surface {
            panel.finish()
        } else {
            Ok(())
        };
        let released = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(surface)))
            .map_err(|_| io::Error::other("terminal backend failed during teardown"));
        let restored = self.modes.restore();
        pointer
            .and(hyperlinks)
            .and(positioned)
            .and(released)
            .and(restored)
    }
}

impl Drop for LiveTerminal {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

impl TerminalModes {
    fn set_hidden(&mut self, hidden: bool) -> io::Result<()> {
        if self.hidden != hidden {
            if hidden {
                self.hidden = true;
                execute!(io::stdout(), Hide)?;
            } else {
                execute!(io::stdout(), Show)?;
                self.hidden = false;
            }
        }
        Ok(())
    }

    fn set_explicit_bidi(&mut self, explicit: bool) -> io::Result<()> {
        if self.explicit_bidi != explicit {
            if explicit {
                self.explicit_bidi = true;
                write_bidi_mode(false)?;
            } else {
                write_bidi_mode(true)?;
                self.explicit_bidi = false;
            }
        }
        Ok(())
    }

    fn acquire_input(&mut self, requested: InputModes) -> io::Result<()> {
        if !requested.key_phases && self.input.key_phases {
            disable_key_phases()?;
            self.input.key_phases = false;
        }
        if requested.key_phases
            && !self.input.key_phases
            && terminal::supports_keyboard_enhancement().unwrap_or(false)
        {
            self.input.key_phases = true;
            execute!(
                io::stdout(),
                PushKeyboardEnhancementFlags(key_phase_flags())
            )?;
        }
        if !requested.mouse && self.input.mouse {
            disable_mouse()?;
            self.input.mouse = false;
        }
        if requested.mouse && !self.input.mouse {
            self.input.mouse = true;
            execute!(io::stdout(), EnableMouseCapture)?;
        }
        if !requested.paste && self.input.paste {
            disable_paste()?;
            self.input.paste = false;
        }
        if requested.paste && !self.input.paste {
            self.input.paste = true;
            execute!(io::stdout(), EnableBracketedPaste)?;
        }
        if !requested.focus && self.input.focus {
            disable_focus()?;
            self.input.focus = false;
        }
        if requested.focus && !self.input.focus {
            self.input.focus = true;
            execute!(io::stdout(), EnableFocusChange)?;
        }
        Ok(())
    }

    fn restore(&mut self) -> io::Result<()> {
        let mut error = Ok(());
        for (flag, cleanup) in [
            (&mut self.hidden, show_cursor as fn() -> io::Result<()>),
            (&mut self.input.focus, disable_focus),
            (&mut self.input.paste, disable_paste),
            (&mut self.input.mouse, disable_mouse),
            (&mut self.input.key_phases, disable_key_phases),
            (&mut self.grapheme_widths, disable_grapheme_widths),
            (&mut self.explicit_bidi, restore_implicit_bidi),
            (&mut self.alternate, leave_screen),
            (&mut self.raw, terminal::disable_raw_mode),
        ] {
            if *flag {
                match cleanup() {
                    Ok(()) => *flag = false,
                    Err(failure) if error.is_ok() => error = Err(failure),
                    Err(_) => {}
                }
            }
        }
        error
    }
}

impl Drop for TerminalModes {
    fn drop(&mut self) {
        let _ = self.restore();
        TERMINAL_OWNED.store(false, Ordering::Release);
    }
}

fn disable_focus() -> io::Result<()> {
    execute!(io::stdout(), DisableFocusChange)
}
fn disable_paste() -> io::Result<()> {
    execute!(io::stdout(), DisableBracketedPaste)
}
fn disable_mouse() -> io::Result<()> {
    execute!(io::stdout(), DisableMouseCapture)
}
/// The Kitty progressive enhancements a key-phase session requests. On
/// Unix, Termite reads the input itself ([`crate::kitty_input`]) and adds
/// flag 16, report associated text, which Crossterm does not name.
fn key_phase_flags() -> KeyboardEnhancementFlags {
    let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES;
    if cfg!(unix) {
        flags | KeyboardEnhancementFlags::from_bits_retain(REPORT_ASSOCIATED_TEXT)
    } else {
        flags
    }
}

/// Kitty progressive enhancement flag 16.
const REPORT_ASSOCIATED_TEXT: u8 = 0b1_0000;

fn disable_key_phases() -> io::Result<()> {
    execute!(io::stdout(), PopKeyboardEnhancementFlags)
}
fn disable_grapheme_widths() -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(b"\x1b[?2027l")
        .and_then(|()| stdout.flush())
}

/// BDSM (ECMA-48 mode 8): set is implicit mode, where the terminal reorders.
fn write_bidi_mode(implicit: bool) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(crate::text_bidi::bdsm(implicit))
        .and_then(|()| stdout.flush())
}
fn restore_implicit_bidi() -> io::Result<()> {
    write_bidi_mode(true)
}

pub(crate) fn normalize(input: Event) -> InteractionInput {
    match input {
        Event::Resize(columns, rows) => InteractionInput::Resize { columns, rows },
        Event::FocusGained => InteractionInput::TerminalFocus { focused: true },
        Event::FocusLost => InteractionInput::TerminalFocus { focused: false },
        Event::Paste(text) => InteractionInput::Paste { text },
        Event::Key(event) => {
            let mut modifiers = Modifiers::from(event.modifiers);
            modifiers.shift |= event.code == KeyCode::BackTab;
            InteractionInput::Key {
                key: key_symbol(event.code),
                phase: match event.kind {
                    KeyEventKind::Press => KeyPhase::Press,
                    KeyEventKind::Repeat => KeyPhase::Repeat,
                    KeyEventKind::Release => KeyPhase::Release,
                },
                modifiers,
            }
        }
        Event::Mouse(event) => InteractionInput::Pointer {
            column: event.column,
            row: event.row,
            modifiers: event.modifiers.into(),
            pointer: match event.kind {
                MouseEventKind::Down(button) => PointerKind::Down(button.into()),
                MouseEventKind::Up(button) => PointerKind::Up(button.into()),
                MouseEventKind::Drag(button) => PointerKind::Drag(button.into()),
                MouseEventKind::Moved => PointerKind::Move,
                MouseEventKind::ScrollDown => PointerKind::Wheel { x: 0, y: 1 },
                MouseEventKind::ScrollUp => PointerKind::Wheel { x: 0, y: -1 },
                MouseEventKind::ScrollLeft => PointerKind::Wheel { x: -1, y: 0 },
                MouseEventKind::ScrollRight => PointerKind::Wheel { x: 1, y: 0 },
            },
        },
    }
}

impl From<MouseButton> for PointerButton {
    fn from(button: MouseButton) -> Self {
        match button {
            MouseButton::Left => Self::Left,
            MouseButton::Middle => Self::Middle,
            MouseButton::Right => Self::Right,
        }
    }
}

impl From<KeyModifiers> for Modifiers {
    fn from(value: KeyModifiers) -> Self {
        Self {
            shift: value.contains(KeyModifiers::SHIFT),
            control: value.contains(KeyModifiers::CONTROL),
            alt: value.contains(KeyModifiers::ALT),
            super_key: value.contains(KeyModifiers::SUPER),
            hyper: value.contains(KeyModifiers::HYPER),
            meta: value.contains(KeyModifiers::META),
        }
    }
}

fn key_symbol(code: KeyCode) -> KeySymbol {
    match code {
        KeyCode::Backspace => KeySymbol::Backspace,
        KeyCode::Enter => KeySymbol::Enter,
        KeyCode::Left => KeySymbol::Left,
        KeyCode::Right => KeySymbol::Right,
        KeyCode::Up => KeySymbol::Up,
        KeyCode::Down => KeySymbol::Down,
        KeyCode::Home => KeySymbol::Home,
        KeyCode::End => KeySymbol::End,
        KeyCode::PageUp => KeySymbol::PageUp,
        KeyCode::PageDown => KeySymbol::PageDown,
        KeyCode::Tab | KeyCode::BackTab => KeySymbol::Tab,
        KeyCode::Delete => KeySymbol::Delete,
        KeyCode::Insert => KeySymbol::Insert,
        KeyCode::F(value) => KeySymbol::Function(value),
        KeyCode::Char(value) => KeySymbol::Character(value),
        KeyCode::Null => KeySymbol::Null,
        KeyCode::Esc => KeySymbol::Escape,
        KeyCode::CapsLock => KeySymbol::CapsLock,
        KeyCode::ScrollLock => KeySymbol::ScrollLock,
        KeyCode::NumLock => KeySymbol::NumLock,
        KeyCode::PrintScreen => KeySymbol::PrintScreen,
        KeyCode::Pause => KeySymbol::Pause,
        KeyCode::Menu => KeySymbol::Menu,
        KeyCode::KeypadBegin => KeySymbol::KeypadBegin,
        KeyCode::Media(value) => KeySymbol::Media(format!("{value:?}")),
        KeyCode::Modifier(value) => KeySymbol::Modifier(format!("{value:?}")),
    }
}

fn show_cursor() -> io::Result<()> {
    execute!(io::stdout(), Show)
}
fn leave_screen() -> io::Result<()> {
    execute!(io::stdout(), LeaveAlternateScreen)
}

pub(crate) fn terminal_color(color: crate::Color) -> TerminalColor {
    match color {
        crate::Color::Default => TerminalColor::Reset,
        crate::Color::Black => TerminalColor::Black,
        crate::Color::Red => TerminalColor::DarkRed,
        crate::Color::Green => TerminalColor::DarkGreen,
        crate::Color::Yellow => TerminalColor::DarkYellow,
        crate::Color::Blue => TerminalColor::DarkBlue,
        crate::Color::Magenta => TerminalColor::DarkMagenta,
        crate::Color::Cyan => TerminalColor::DarkCyan,
        crate::Color::White => TerminalColor::Grey,
        crate::Color::BrightBlack => TerminalColor::DarkGrey,
        crate::Color::BrightRed => TerminalColor::Red,
        crate::Color::BrightGreen => TerminalColor::Green,
        crate::Color::BrightYellow => TerminalColor::Yellow,
        crate::Color::BrightBlue => TerminalColor::Blue,
        crate::Color::BrightMagenta => TerminalColor::Magenta,
        crate::Color::BrightCyan => TerminalColor::Cyan,
        crate::Color::BrightWhite => TerminalColor::White,
        crate::Color::Indexed(value) => TerminalColor::AnsiValue(value),
        crate::Color::Rgb(r, g, b) => TerminalColor::Rgb { r, g, b },
        _ => TerminalColor::Reset,
    }
}

/// Add `SA_ONSTACK` to the installed SIGWINCH handler, once per process.
///
/// Crossterm registers its resize handler through `signal-hook` with
/// `SA_RESTART | SA_SIGINFO` only. A Go host requires every non-Go handler to
/// use `SA_ONSTACK`: a signal delivered to a Go thread otherwise runs on the
/// goroutine stack and the Go runtime aborts. The flag only selects an
/// alternate stack where a thread has one, so other hosts are unaffected.
static RESIZE_HANDLER_PATCHED: AtomicBool = AtomicBool::new(!cfg!(unix));

fn resize_handler_patched() -> bool {
    RESIZE_HANDLER_PATCHED.load(Ordering::Acquire)
}

#[cfg(unix)]
fn resize_handler_on_alternate_stack() {
    if add_alternate_stack_flag(libc::SIGWINCH) {
        RESIZE_HANDLER_PATCHED.store(true, Ordering::Release);
    }
}

#[cfg(not(unix))]
fn resize_handler_on_alternate_stack() {}

/// Set `SA_ONSTACK` on `signal`'s installed handler. Returns whether a
/// handler is installed and now carries the flag.
#[cfg(unix)]
fn add_alternate_stack_flag(signal: libc::c_int) -> bool {
    // SAFETY: `sigaction` reads and writes a zeroed, fully owned struct.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(signal, std::ptr::null(), &mut action) != 0 {
            return false;
        }
        if action.sa_sigaction == libc::SIG_DFL || action.sa_sigaction == libc::SIG_IGN {
            return false;
        }
        if action.sa_flags & libc::SA_ONSTACK != 0 {
            return true;
        }
        action.sa_flags |= libc::SA_ONSTACK;
        libc::sigaction(signal, &action, std::ptr::null_mut()) == 0
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn installed_signal_handlers_gain_the_alternate_stack_flag() {
        extern "C" fn ignore(_: libc::c_int) {}
        let flags = |signal| unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            assert_eq!(libc::sigaction(signal, std::ptr::null(), &mut action), 0);
            action.sa_flags
        };
        // A default disposition has no handler to patch.
        assert!(!add_alternate_stack_flag(libc::SIGUSR2));
        // A handler installed the way signal-hook does gains SA_ONSTACK and
        // keeps its other flags.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = ignore as *const () as usize;
            action.sa_flags = libc::SA_RESTART;
            assert_eq!(
                libc::sigaction(libc::SIGUSR2, &action, std::ptr::null_mut()),
                0
            );
        }
        assert_eq!(flags(libc::SIGUSR2) & libc::SA_ONSTACK, 0);
        assert!(add_alternate_stack_flag(libc::SIGUSR2));
        assert_ne!(flags(libc::SIGUSR2) & libc::SA_ONSTACK, 0);
        assert_ne!(flags(libc::SIGUSR2) & libc::SA_RESTART, 0);
        // Patching again is a no-op that still reports success.
        assert!(add_alternate_stack_flag(libc::SIGUSR2));
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = libc::SIG_DFL;
            libc::sigaction(libc::SIGUSR2, &action, std::ptr::null_mut());
        }
    }

    #[test]
    #[ignore = "run by verify-consumers.sh on a pseudoterminal"]
    fn startup_rollback_pty() {
        assert!(!terminal::is_raw_mode_enabled().unwrap());
        let result = LiveTerminal::open_after_raw(
            SessionOptions {
                backend: Backend::Crossterm,
                viewport: Viewport::Fullscreen,
                input: InputModes::default(),
                scrolling_regions: false,
                accessibility: Default::default(),
            },
            || {
                assert!(terminal::is_raw_mode_enabled().unwrap());
                Err(io::Error::other("injected startup failure"))
            },
        );
        assert!(
            matches!(result, Err(Error::Io(error)) if error.to_string() == "injected startup failure")
        );
        assert!(!terminal::is_raw_mode_enabled().unwrap());
        assert!(!TERMINAL_OWNED.load(Ordering::Acquire));
    }

    /// Drain every source until idle, then report whether the readiness
    /// handle stays quiet. A terminal may send stray reports, so retry.
    fn settles(session: &mut crate::Session, handle: crate::RawWaitHandle) -> bool {
        use crate::event_loop::os;
        (0..20).any(|_| {
            while session.poll_posted().unwrap().is_some() {}
            while session.poll_runtime().unwrap().is_some() {}
            while session.poll_legacy(Duration::ZERO).unwrap() != crate::Event::Idle {}
            matches!(
                os::wait(&[handle], Some(Duration::from_millis(50))).unwrap(),
                os::Wait::Timeout
            )
        })
    }

    #[test]
    #[ignore = "run by verify-consumers.sh on a pseudoterminal"]
    fn wakeable_live_poll_pty() {
        use crate::event_loop::os;
        use std::time::Instant;

        let mut session = crate::Session::live(crate::Theme::default()).unwrap();
        session.submit(crate::Node::label(1, "Waiting")).unwrap();
        session.draw().unwrap();
        let waker = session.waker();

        // A wake from another thread ends a blocking live poll early.
        let remote = waker.clone();
        let wake = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            assert!(remote.wake());
        });
        // A pseudoconsole may report its size or focus first; skip those.
        let started = Instant::now();
        while session.poll_legacy(Duration::from_secs(30)).unwrap() != crate::Event::Idle {
            assert!(started.elapsed() < Duration::from_secs(10));
        }
        assert!(started.elapsed() < Duration::from_secs(10));
        wake.join().unwrap();

        // So does a post, for the routed poll.
        let remote = waker.clone();
        let post = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            remote.post(5, Some("live".into())).unwrap();
        });
        let started = Instant::now();
        while session.poll_posted().unwrap().is_none() {
            assert!(started.elapsed() < Duration::from_secs(10));
            session.poll_interaction(Duration::from_secs(30)).unwrap();
        }
        post.join().unwrap();

        // A resize signal also ends the wait, through the resize pipe.
        #[cfg(unix)]
        {
            let resize = std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                let size = libc::winsize {
                    ws_row: 9,
                    ws_col: 30,
                    ws_xpixel: 0,
                    ws_ypixel: 0,
                };
                // SAFETY: plain terminal and signal calls on owned values.
                unsafe {
                    libc::ioctl(libc::STDIN_FILENO, libc::TIOCSWINSZ, &size);
                    libc::kill(libc::getpid(), libc::SIGWINCH);
                }
            });
            let started = Instant::now();
            loop {
                let routed = session.poll_interaction(Duration::from_secs(30)).unwrap();
                // Without the resize pipe the poll only returns at its timeout.
                assert!(started.elapsed() < Duration::from_secs(10));
                if routed
                    .is_some_and(|routed| routed.outcome == crate::Event::Resized(Size::new(30, 9)))
                {
                    break;
                }
            }
            resize.join().unwrap();
        }

        // The readiness handle follows posts and the armed timer deadline.
        let handle = session.wait_handle().unwrap();
        assert!(settles(&mut session, handle));
        waker.post(6, None).unwrap();
        assert!(matches!(
            os::wait(&[handle], Some(Duration::from_secs(10))).unwrap(),
            os::Wait::Ready(0)
        ));
        assert!(settles(&mut session, handle));
        session
            .schedule_timer(1, Duration::from_millis(100), None, 9)
            .unwrap();
        session.poll_legacy(Duration::ZERO).unwrap();
        let started = Instant::now();
        assert!(matches!(
            os::wait(&[handle], Some(Duration::from_secs(10))).unwrap(),
            os::Wait::Ready(0)
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
        let mut fired = false;
        let started = Instant::now();
        while !fired && started.elapsed() < Duration::from_secs(5) {
            fired = matches!(
                session.poll_runtime().unwrap(),
                Some(crate::RuntimeEvent::Timer { action: 9, .. })
            );
        }
        assert!(fired);
        session.close().unwrap();
        assert!(!terminal::is_raw_mode_enabled().unwrap());
    }

    #[test]
    #[ignore = "run by verify-consumers.sh on a pseudoterminal"]
    fn scoped_suspension_pty() {
        let mut session = crate::Session::live(crate::Theme::default()).unwrap();
        session
            .submit(crate::Node::label(1, "Retained view"))
            .unwrap();
        let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            session
                .with_suspended_terminal(|| {
                    assert!(!terminal::is_raw_mode_enabled().unwrap());
                    assert!(matches!(
                        crate::Session::live(crate::Theme::default()),
                        Err(Error::TerminalInUse)
                    ));
                    panic!("host panic");
                })
                .unwrap();
        }))
        .expect_err("host panic must propagate");
        assert_eq!(error.downcast_ref::<&str>(), Some(&"host panic"));
        assert!(!session.terminal_suspended().unwrap());
        assert!(terminal::is_raw_mode_enabled().unwrap());
        assert!(session.suspend_terminal().unwrap());
        session.close().unwrap();
        assert!(!terminal::is_raw_mode_enabled().unwrap());
        assert!(!TERMINAL_OWNED.load(Ordering::Acquire));
    }
}
