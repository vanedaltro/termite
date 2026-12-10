//! Test helpers for widget crates: draw a widget in both modes and compare.
//!
//! ```
//! use termite::immediate::Buffer;
//! use termite::widget_api::{CustomWidget, RenderContext, WidgetHandle, testing};
//! use termite::{Rect, Size, Theme};
//!
//! struct Hello;
//!
//! impl CustomWidget for Hello {
//!     fn type_name(&self) -> &str {
//!         "hello"
//!     }
//!     fn render(&self, area: Rect, buffer: &mut Buffer, _: &RenderContext<'_>) {
//!         buffer.set_string(area.x, area.y, "hello", termite::immediate::CellStyle::new());
//!     }
//! }
//!
//! let handle = WidgetHandle::new(Hello);
//! let text = testing::assert_modes_match(&handle, Size::new(8, 1), Theme::default(), "");
//! assert!(text.contains("|hello   |"));
//! ```

use super::{CustomWidget, PartStyles, RenderContext, WidgetHandle};
use crate::{
    Error, Node, RenderedFrame, Session, Size, Theme,
    immediate::{Buffer, ImmediateTerminal},
    testing::compare_snapshots,
};

/// The key [`retained_frame`] mounts the widget under.
pub const WIDGET_KEY: crate::Key = 1;

/// Draw `widget` filling a headless immediate-mode terminal of `size`.
///
/// The widget is drawn focused when it is focusable, as a retained view
/// focuses the only focusable widget, so both modes compare equal.
pub fn immediate_frame<W: CustomWidget + ?Sized>(
    widget: &W,
    size: Size,
    theme: Theme,
    parts: &PartStyles,
) -> Result<RenderedFrame, Error> {
    let mut terminal = ImmediateTerminal::headless(size, theme)?;
    let focused = widget.focusable();
    terminal.draw(|frame| {
        let context = RenderContext::new(frame.theme())
            .with_focus(focused)
            .with_parts(parts);
        frame.render_custom_with(widget, frame.area(), &context);
    })
}

/// Mount the widget as the only node of a headless retained session of
/// `size`, with `css` as its stylesheet, and draw it.
pub fn retained_frame<W: CustomWidget + Send + 'static>(
    handle: &WidgetHandle<W>,
    size: Size,
    theme: Theme,
    css: &str,
) -> Result<RenderedFrame, Error> {
    let mut session = Session::headless(size, theme)?;
    if !css.is_empty() {
        session.set_stylesheet(css)?;
    }
    session.submit(Node::custom_widget(WIDGET_KEY, handle))?;
    session.draw()
}

/// Draw the widget once into a bare [`Buffer`] of `size` with an explicit
/// context, for unit tests that inspect cells.
pub fn render_buffer<W: CustomWidget + ?Sized>(
    widget: &W,
    size: Size,
    context: &RenderContext<'_>,
) -> Buffer {
    let mut buffer = Buffer::empty(crate::Rect::new(0, 0, size.columns, size.rows));
    super::render(widget, buffer.area(), &mut buffer, context);
    buffer
}

/// Draw the widget in both modes and panic with a cell diff unless every
/// cell (symbol, colors and attributes) matches. Returns the snapshot text,
/// ready for [`Snapshots`](crate::testing::Snapshots) or an inline assert.
///
/// `css` styles the retained view; the immediate frame gets no part styles,
/// so pass an empty stylesheet unless the widget ignores its parts. Use
/// [`immediate_frame`] with [`PartStyles`] to compare styled parts.
pub fn assert_modes_match<W: CustomWidget + Send + 'static>(
    handle: &WidgetHandle<W>,
    size: Size,
    theme: Theme,
    css: &str,
) -> String {
    let retained = retained_frame(handle, size, theme, css).expect("retained frame");
    let immediate = handle
        .read(|widget| immediate_frame(widget, size, theme, &PartStyles::new()))
        .expect("immediate frame");
    let comparison = compare_snapshots(&retained.snapshot_text(), &immediate.snapshot_text());
    assert_eq!(
        comparison.differing_cells, 0,
        "immediate and retained frames differ:\n{}",
        comparison.diff
    );
    assert_eq!(
        retained.snapshot_attributed_bytes(),
        immediate.snapshot_attributed_bytes(),
        "text attributes differ"
    );
    immediate.snapshot_text()
}
