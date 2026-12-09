//! Alloc-only terminal geometry, cell buffers, and shared widget rendering.
#![no_std]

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
    TextSpan, TextStyle, TextTarget, display_symbol, rendered_graphemes,
};
pub use sparkline::{
    Sparkline, SparklineDirection, SparklineSample, SparklineSummary, sparkline_buckets,
};
pub use style::{
    AttributedStyle, Blink, Cell, Color, Style, TextAttributeOverrides, TextAttributes, Underline,
};
pub use visual::{LineGauge, LineGaugeSegment, Progress, ProgressKind, sparkline};
