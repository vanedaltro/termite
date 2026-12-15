//! The bytes a live fullscreen session writes to present a frame.

use crate::{
    Rect, RenderedFrame,
    backend_output::{changed_cells, draw_ansi},
};

/// The control sequences and text the default (Crossterm) fullscreen adapter
/// writes to the terminal to replace `previous` with `frame`.
///
/// `previous` is the frame already on screen, or `None` for a freshly erased
/// screen, where blank cells are skipped as they are in a live session. A
/// `previous` frame of another size counts as an erased screen too, since a
/// live session erases the screen when the terminal is resized. The result is
/// the cell diff, cursor moves and style changes a live session writes,
/// without the optional extras it may write after them (hyperlinks, images,
/// the cursor position and the pointer shape). The benchmarks use it to count
/// the bytes each frame writes without a terminal.
///
/// ```
/// use termite::{Node, Session, Size, Theme, testing::terminal_update};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = Session::headless(Size::new(20, 1), Theme::default())?;
/// session.submit(Node::label(1, "Count: 1"))?;
/// let first = session.draw()?;
/// session.submit(Node::label(1, "Count: 2"))?;
/// let second = session.draw()?;
/// // Only the changed digit is written again.
/// assert!(terminal_update(Some(&first), &second).len() < terminal_update(None, &first).len());
/// assert!(terminal_update(Some(&second), &second).is_empty());
/// # Ok(())
/// # }
/// ```
pub fn terminal_update(previous: Option<&RenderedFrame>, frame: &RenderedFrame) -> Vec<u8> {
    let size = frame.size();
    let previous = previous.filter(|previous| previous.size() == size);
    let mut bytes = Vec::new();
    draw_ansi(
        &mut bytes,
        Rect::new(0, 0, size.columns, size.rows),
        changed_cells(previous, frame, size, false),
        false,
    )
    .expect("writing to a Vec cannot fail");
    bytes
}

/// The frame a live session writes to the terminal while reduced motion is
/// on: `frame` without SGR slow or rapid blink. Every terminal backend and
/// viewport writes this copy; the session's own frame, its snapshots and
/// `inspect_cell` keep the attribute.
///
/// ```
/// use termite::{Node, Session, Size, Theme, testing::{terminal_update, without_blink}};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = Session::headless(Size::new(8, 1), Theme::default())?;
/// session.set_stylesheet("label { text-style: blink; }")?;
/// session.submit(Node::label(1, "Alert"))?;
/// let frame = session.draw()?;
/// let blinks = |bytes: Vec<u8>| bytes.windows(4).any(|window| window == b"\x1b[5m");
/// assert!(blinks(terminal_update(None, &frame)));
/// assert!(!blinks(terminal_update(None, &without_blink(&frame))));
/// # Ok(())
/// # }
/// ```
pub fn without_blink(frame: &RenderedFrame) -> RenderedFrame {
    frame.without_blink().unwrap_or_else(|| frame.clone())
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::terminal_update;
    use crate::{LegacyInput, Node, Session, Size, Theme};

    fn frame(session: &mut Session, text: &str) -> crate::RenderedFrame {
        session.submit(Node::label(1, text)).unwrap();
        session.draw().unwrap()
    }

    #[test]
    fn writes_only_the_changed_cells_after_a_previous_frame() {
        let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
        let first = frame(&mut session, "Count: 1");
        let second = frame(&mut session, "Count: 2");
        let full = String::from_utf8(terminal_update(None, &first)).unwrap();
        assert!(full.contains("Count: 1"), "{full:?}");
        let diff = String::from_utf8(terminal_update(Some(&first), &second)).unwrap();
        assert!(diff.ends_with("2\x1b[0m"), "{diff:?}");
        assert!(!diff.contains("Count"), "{diff:?}");
        assert!(terminal_update(Some(&second), &second).is_empty());
    }

    #[test]
    fn a_resized_previous_frame_counts_as_an_erased_screen() {
        let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
        let small = frame(&mut session, "Count: 1");
        session
            .inject_legacy(LegacyInput::Resize(Size::new(14, 2)))
            .unwrap();
        session.poll_legacy(std::time::Duration::ZERO).unwrap();
        assert_eq!(session.draw().unwrap().size(), Size::new(14, 2));
        let wide = frame(&mut session, "Count: 1");
        assert_eq!(
            terminal_update(Some(&small), &wide),
            terminal_update(None, &wide)
        );
    }
}
