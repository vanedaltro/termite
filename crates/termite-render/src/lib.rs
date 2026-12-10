//! Alloc-only terminal geometry, cell buffers, and shared widget rendering.
//!
//! `termite-render` is the part of the Termite runtime that needs only
//! `alloc`: it lays out styled text into terminal cells, paints it into a
//! [`CellBuffer`], and draws the small presentations (sparklines, gauges,
//! big text, image cells) that the retained runtime shares. It builds for
//! bare-metal targets such as `thumbv7em-none-eabihf`. Most applications use
//! the `termite-tui` crate, which re-exports these types.
//!
//! # Quick start
//!
//! ```
//! use termite_render::{CellBuffer, Color, Rect, RichText, Size, Style, TextSpan, TextStyle};
//!
//! let mut buffer = CellBuffer::new(Size::new(12, 1)).expect("a small buffer");
//! let warning = TextStyle { foreground: Some(Color::Cyan), ..TextStyle::default() };
//! let text = RichText::new(vec![TextSpan::plain("Hi "), TextSpan::plain("there").styled(warning)]);
//! let area = Rect::new(0, 0, 12, 1);
//! buffer.paint(&text, area, area, Style::default());
//! assert_eq!(buffer.cell(0, 0).unwrap().symbol, "H");
//! assert_eq!(buffer.cell(3, 0).unwrap().style.foreground, Color::Cyan);
//! ```
//!
//! # Module map
//!
//! | Area | Items |
//! | --- | --- |
//! | Geometry | [`Rect`], [`Size`] |
//! | Cells and styles | [`Cell`], [`CellBuffer`], [`Color`], [`Style`], [`TextAttributes`], [`TextAttributeOverrides`] |
//! | Styled text | [`RichText`], [`TextSpan`], [`AttributedRichText`], [`TextFlow`], [`escape_markup`] |
//! | Widths and graphemes | [`text`]: width profiles, cluster classes and measurement |
//! | Bidirectional text | [`bidi`] |
//! | Presentations | [`Sparkline`], [`LineGauge`], [`Progress`], [`BigText`] |
//! | Images | [`RgbaImage`], [`ImageLayout`], [`image_cells`] |
//! | Clocks | [`WallTime`], [`ClockFormat`] |
//!
//! # Cargo features
//!
//! - `std`: a per-thread active width profile and bidi context
//!   (`text::with_profile`, `bidi::with_bidi`). Without it every measurement
//!   uses the default profile unless one is passed explicitly.
#![no_std]
#![deny(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod bidi;
mod bidi_mirroring;
mod big_text;
mod buffer;
mod clock;
mod geometry;
mod image;
mod markup;
mod rich_text;
mod sparkline;
mod style;
pub mod text;
mod visual;

pub use big_text::{BigText, BigTextFont};
pub use buffer::{CellBuffer, replace_cells};
pub use clock::{ClockFormat, ClockFormatError, WallTime, WallTimeError};
pub use geometry::{Rect, Size};
pub use image::{
    FitRect, HALF_BLOCKS, ImageAlign, ImageCell, ImageCellMode, ImageFit, ImageLayout, RgbaImage,
    fit_rect, image_cells, resample, resample_region,
};
pub use markup::{MarkupError, escape_markup};
pub use rich_text::{
    AttributedRichText, AttributedTextSpan, RichText, TextAlign, TextFlow, TextGlyph, TextOverflow,
    TextSpan, TextStyle, TextTarget,
};
#[allow(deprecated)]
pub use rich_text::{display_symbol, rendered_graphemes};
pub use sparkline::{
    Sparkline, SparklineDirection, SparklineSample, SparklineSummary, sparkline_buckets,
};
pub use style::{
    AttributedStyle, Blink, Cell, Color, Style, TextAttributeOverrides, TextAttributes, Underline,
};
pub use visual::{LineGauge, LineGaugeSegment, Progress, ProgressKind, sparkline};
