//! Immediate mode: the application owns its loop and redraws every frame.
//!
//! An [`ImmediateTerminal`] hands a [`Frame`] to a closure on each
//! [`draw`](ImmediateTerminal::draw). The closure splits the area with a
//! [`Layout`], draws [`ImmediateWidget`]s into rectangles and may write
//! cells directly through [`Frame::buffer_mut`]. Nothing is kept between
//! frames except what the application keeps, such as a [`ListState`].
//!
//! ```
//! use termite::{Size, Theme};
//! use termite::immediate::{Block, BorderType, Constraint, ImmediateTerminal, Layout, Paragraph};
//!
//! # fn main() -> Result<(), termite::Error> {
//! let mut terminal = ImmediateTerminal::headless(Size::new(24, 4), Theme::default())?;
//! let frame = terminal.draw(|frame| {
//!     let [title, body] =
//!         Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(frame.area());
//!     frame.render_widget("Immediate mode", title);
//!     let block = Block::new().border(BorderType::Rounded);
//!     frame.render_widget(Paragraph::plain("Hello").block(block), body);
//! })?;
//! assert!(frame.snapshot_text().contains("│Hello"));
//! # Ok(())
//! # }
//! ```
//!
//! Termite still owns everything after the frame is built: the cells go
//! through the same renderer as a retained view, which diffs them against
//! the terminal and writes only the changes, applies the color policy and
//! capability fallbacks, and produces snapshots and SVG exports.
//!
//! The two modes mix both ways:
//!
//! - Termite's data widgets ([`LineGauge`](crate::LineGauge),
//!   [`Sparkline`](crate::Sparkline), [`ChartPresentation`](crate::ChartPresentation),
//!   bar charts, histograms, heatmaps, pie charts, big text and rich text)
//!   are immediate widgets, and [`Frame::render_node`] draws any retained
//!   [`Node`](crate::Node) (a table, a Markdown view, an editor) into a
//!   rectangle.
//! - [`Node::immediate`](crate::Node::immediate) puts an immediate-mode
//!   region inside a retained view.
//!
//! The [Ratatui porting guide](https://github.com/vanedaltro/termite/blob/main/docs/porting-from-ratatui.md)
//! maps Ratatui's `Terminal`, `Frame`, `Buffer`, `Layout` and widget
//! traits to these types.

mod buffer;
mod frame;
mod layout;
mod terminal;
mod widgets;

pub use buffer::{Buffer, CellMut, CellStyle};
pub(crate) use frame::ImmediateCanvas;
use frame::RetainedRenderer;
pub use frame::{Frame, ImmediateWidget, StatefulImmediateWidget};
pub use layout::{Constraint, Direction, Flex, Layout, Margin};
pub use terminal::{ImmediateEvent, ImmediateRenderer, ImmediateTerminal};
pub use widgets::{Block, BorderType, Clear, List, ListState, Paragraph, Tabs};
