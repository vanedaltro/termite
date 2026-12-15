//! One immediate-mode frame and the widget traits that draw into it.

use std::{fmt, sync::Arc};

use super::{Buffer, CellStyle};
use crate::{AttributedStyle, Error, Node, Rect, Session, Size, Theme};

/// Something that draws itself into a rectangle of a [`Buffer`] once.
///
/// Implement it for a value or a reference, whichever suits the widget:
/// `impl ImmediateWidget for &Gauge` lets a caller keep the gauge after
/// drawing it. Closures taking `(Rect, &mut Buffer)` are widgets too.
pub trait ImmediateWidget {
    /// Draw into `area` of `buffer`.
    fn render(self, area: Rect, buffer: &mut Buffer);
}

/// A widget whose drawing reads and updates state the application keeps
/// between frames, such as a list's selection and scroll offset.
pub trait StatefulImmediateWidget {
    /// The state the widget reads and updates.
    type State: ?Sized;
    /// Draw into `area` of `buffer`, reading and updating `state`.
    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut Self::State);
}

impl<F: FnOnce(Rect, &mut Buffer)> ImmediateWidget for F {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        self(area, buffer);
    }
}

impl ImmediateWidget for &str {
    /// Plain text, wrapped inside the area like a retained label.
    fn render(self, area: Rect, buffer: &mut Buffer) {
        buffer.set_rich_text(
            area,
            &crate::RichText::plain(self),
            AttributedStyle::default(),
        );
    }
}

impl ImmediateWidget for &String {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        self.as_str().render(area, buffer);
    }
}

/// Renders retained nodes into frames through private headless sessions.
///
/// Each distinct region size keeps its own session, so a node submitted
/// with the same keys frame after frame keeps its mounted state (scroll
/// positions, caches) the way it would in a retained view.
pub(crate) struct RetainedRenderer {
    theme: Theme,
    stylesheet: String,
    sessions: Vec<(Size, Session)>,
}

/// How many region sizes keep a session before the oldest is dropped.
const RETAINED_SESSIONS: usize = 8;

impl RetainedRenderer {
    pub(crate) fn new(theme: Theme) -> Self {
        Self {
            theme,
            stylesheet: String::new(),
            sessions: Vec::new(),
        }
    }

    pub(crate) fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.sessions.clear();
    }

    pub(crate) fn set_stylesheet(&mut self, css: &str) -> Result<(), Error> {
        // Validate once, so a bad stylesheet fails where it is set.
        let mut probe = Session::headless(Size::new(1, 1), self.theme)?;
        probe.set_stylesheet(css)?;
        self.stylesheet = css.to_owned();
        self.sessions.clear();
        Ok(())
    }

    fn session(&mut self, size: Size) -> Result<&mut Session, Error> {
        if let Some(index) = self.sessions.iter().position(|(at, _)| *at == size) {
            let entry = self.sessions.remove(index);
            self.sessions.push(entry);
        } else {
            let mut session = Session::headless(size, self.theme)?;
            if !self.stylesheet.is_empty() {
                session.set_stylesheet(&self.stylesheet)?;
            }
            if self.sessions.len() == RETAINED_SESSIONS {
                self.sessions.remove(0);
            }
            self.sessions.push((size, session));
        }
        Ok(&mut self.sessions.last_mut().expect("session just stored").1)
    }

    /// Paint `node` at the size of `area` and copy its cells into `buffer`.
    pub(crate) fn render(
        &mut self,
        node: Node,
        area: Rect,
        buffer: &mut Buffer,
    ) -> Result<(), Error> {
        let area = area.intersection(buffer.area());
        if area.empty() {
            return Ok(());
        }
        let session = self.session(Size::new(area.width, area.height))?;
        session.submit(node)?;
        let painted = session.draw()?;
        let local = buffer.area();
        for row in 0..area.height {
            for column in 0..area.width {
                let (Some(cell), Some(attributes)) = (
                    painted.cell(column, row),
                    painted.text_attributes(column, row),
                ) else {
                    continue;
                };
                if cell.width() == 0 {
                    continue;
                }
                let x = area.x + i32::from(column) - local.x;
                let y = area.y + i32::from(row) - local.y;
                buffer.put_local(
                    x as u16,
                    y as u16,
                    cell.symbol(),
                    AttributedStyle {
                        style: cell.style(),
                        attributes,
                    },
                );
            }
        }
        Ok(())
    }
}

/// One frame of an immediate-mode application.
///
/// [`ImmediateTerminal::draw`](super::ImmediateTerminal::draw) hands a
/// fresh frame to the drawing closure; everything drawn replaces the
/// previous frame. Termite then diffs the cells against what the terminal
/// shows and writes only the changes.
///
/// ```
/// use termite::immediate::{ImmediateTerminal, List, ListState};
/// use termite::{Node, Rect, Size, Theme};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut terminal = ImmediateTerminal::headless(Size::new(20, 4), Theme::default())?;
/// let mut state = ListState::default().with_selected(Some(1));
/// let frame = terminal.draw(|frame| {
///     assert_eq!(frame.count(), 0);
///     frame.render_stateful_widget(List::plain(["one", "two"]), Rect::new(0, 0, 20, 2), &mut state);
///     frame.render_node(Node::label(1, "retained"), Rect::new(0, 3, 20, 1));
/// })?;
/// assert!(frame.snapshot_text().contains("retained"));
/// # Ok(())
/// # }
/// ```
pub struct Frame<'a> {
    pub(crate) buffer: &'a mut Buffer,
    pub(crate) retained: &'a mut RetainedRenderer,
    pub(crate) cursor: Option<(u16, u16)>,
    pub(crate) count: u64,
    pub(crate) error: Option<Error>,
}

impl<'a> Frame<'a> {
    pub(crate) fn new(
        buffer: &'a mut Buffer,
        retained: &'a mut RetainedRenderer,
        count: u64,
    ) -> Self {
        Self {
            buffer,
            retained,
            cursor: None,
            count,
            error: None,
        }
    }

    /// The whole drawable area.
    pub fn area(&self) -> Rect {
        self.buffer.area()
    }

    /// The cells of this frame, for direct drawing.
    pub fn buffer_mut(&mut self) -> &mut Buffer {
        self.buffer
    }

    /// The theme of the terminal this frame draws to.
    pub fn theme(&self) -> Theme {
        self.retained.theme
    }

    /// The number of frames drawn before this one by the same terminal.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Draw a widget into `area`.
    pub fn render_widget<W: ImmediateWidget>(&mut self, widget: W, area: Rect) {
        widget.render(area, self.buffer);
    }

    /// Draw a widget into `area` with state the application keeps.
    pub fn render_stateful_widget<W: StatefulImmediateWidget>(
        &mut self,
        widget: W,
        area: Rect,
        state: &mut W::State,
    ) {
        widget.render(area, self.buffer, state);
    }

    /// Show the terminal cursor at an absolute position after this frame.
    /// Without a call the cursor stays hidden. A position outside the area
    /// is ignored.
    pub fn set_cursor_position(&mut self, (x, y): (i32, i32)) {
        let area = self.area();
        self.cursor = area
            .contains(x, y)
            .then(|| ((x - area.x) as u16, (y - area.y) as u16));
    }

    /// Draw a retained Termite node (a table, a Markdown view, an editor,
    /// a chart, anything [`Node`] builds) into `area`.
    ///
    /// The node is laid out and painted at the size of `area` by the same
    /// renderer a retained view uses, with the terminal's theme and
    /// stylesheet, and its cells are copied into the frame. Later drawing
    /// in the frame paints over them. Raster images use their cell
    /// rendering here; a graphics-protocol image needs a retained view.
    ///
    /// An error (an invalid node or stylesheet) is reported by the
    /// terminal's `draw` call and the region is left as it was.
    pub fn render_node(&mut self, node: Node, area: Rect) {
        if self.error.is_some() {
            return;
        }
        if let Err(error) = self.retained.render(node, area, self.buffer) {
            self.error = Some(error);
        }
    }

    /// Patch the style of `area`, a shorthand for the buffer's `set_style`.
    pub fn set_style(&mut self, area: Rect, style: impl Into<CellStyle>) {
        self.buffer.set_style(area, style);
    }
}

/// The paint callback of a [`Node::immediate`] region.
#[derive(Clone)]
pub(crate) struct ImmediateCanvas {
    paint: Arc<dyn Fn(&mut Frame<'_>) + Send + Sync>,
}

impl ImmediateCanvas {
    pub(crate) fn new(paint: impl Fn(&mut Frame<'_>) + Send + Sync + 'static) -> Self {
        Self {
            paint: Arc::new(paint),
        }
    }

    /// Run the callback on a buffer the size of the laid-out region, with
    /// the region's top-left cell at (0, 0).
    pub(crate) fn paint(&self, size: Size, theme: Theme) -> Buffer {
        let mut buffer = Buffer::try_empty(Rect::new(0, 0, size.columns, size.rows))
            .unwrap_or_else(|| Buffer::empty(Rect::default()));
        let mut retained = RetainedRenderer::new(theme);
        let mut frame = Frame::new(&mut buffer, &mut retained, 0);
        (self.paint)(&mut frame);
        buffer
    }
}

impl PartialEq for ImmediateCanvas {
    /// Two regions are equal when they share the same callback, so a view
    /// rebuilt with a new closure repaints.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.paint, &other.paint)
    }
}

impl Eq for ImmediateCanvas {}

impl fmt::Debug for ImmediateCanvas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ImmediateCanvas")
    }
}

impl Node {
    /// An immediate-mode region inside a retained view.
    ///
    /// `paint` runs every time the region repaints, with a [`Frame`] the
    /// size of the region's laid-out area and its top-left cell at (0, 0),
    /// so immediate widgets and layouts can draw part of a retained
    /// screen. `size` is the region's natural size, which layout uses when
    /// the stylesheet gives it no width or height.
    ///
    /// Like any painter, the callback must draw the same cells for the same
    /// state; a view rebuilt with a new closure always repaints.
    ///
    /// ```
    /// use termite::{Node, Size};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let node = Node::immediate(1, Size::new(10, 1), |frame| {
    ///     let area = frame.area();
    ///     frame.render_widget("immediate", area);
    /// });
    /// # let mut session = termite::Session::headless(termite::Size::new(40, 12), termite::Theme::default())?;
    /// # session.submit(node)?;
    /// # session.draw()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn immediate(
        key: crate::Key,
        size: Size,
        paint: impl Fn(&mut Frame<'_>) + Send + Sync + 'static,
    ) -> Self {
        Self::new(
            key,
            crate::view::Kind::Immediate {
                canvas: ImmediateCanvas::new(paint),
                size,
            },
        )
    }
}
