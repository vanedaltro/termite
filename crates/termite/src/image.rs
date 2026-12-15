//! Inline raster images: decoding, cell fallback and terminal graphics protocols.
//!
//! An image node always paints subcell glyphs into the frame, so headless
//! snapshots, SVG export and covered images show the picture with text cells.
//! A live terminal that supports a graphics protocol shows the real image over
//! those cells while its whole visible rectangle is unobstructed.

use std::{
    collections::hash_map::DefaultHasher,
    fmt,
    hash::{Hash, Hasher},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
pub use termite_render::{ImageAlign, ImageCellMode, ImageFit, ImageLayout, RgbaImage};
use termite_render::{ImageCell, resample_region};

use crate::{Color, Key, Rect, RenderedFrame, Size, raster::MarkerMode};

/// The largest encoded image accepted, in bytes.
pub const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;
/// The largest decoded image accepted, in pixels.
pub const MAX_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;
/// The widest or tallest decoded image accepted, in pixels.
pub const MAX_IMAGE_SIDE: u32 = 16_384;

/// The cell size in pixels assumed when the terminal does not report one.
/// Cell fallbacks and SVG export always use it.
pub const DEFAULT_CELL_PIXELS: (u16, u16) = (8, 16);

/// How an image reaches the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageProtocol {
    /// Use the session's protocol: a forced session protocol, otherwise the
    /// one detected for the terminal.
    #[default]
    Auto,
    /// The Kitty graphics protocol (Kitty, Ghostty, WezTerm).
    Kitty,
    /// iTerm2 inline images (iTerm2, WezTerm, VS Code).
    Iterm2,
    /// DEC Sixel graphics (foot, mlterm, xterm with Sixel).
    Sixel,
    /// Subcell glyphs only, which work in every terminal.
    Cells,
    /// The browser transport's image layer. Reported only; requesting it
    /// behaves like `auto`.
    #[serde(skip_deserializing)]
    Browser,
}

impl ImageProtocol {
    /// The protocol's lowercase name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Kitty => "kitty",
            Self::Iterm2 => "iterm2",
            Self::Sixel => "sixel",
            Self::Cells => "cells",
            Self::Browser => "browser",
        }
    }

    /// Resolve a requested protocol against the session default.
    pub(crate) fn resolve(self, session: Self) -> Self {
        match self {
            Self::Auto | Self::Browser => session,
            requested => requested,
        }
    }

    /// Whether the terminal draws pixels for this protocol.
    pub(crate) const fn terminal_graphics(self) -> bool {
        matches!(self, Self::Kitty | Self::Iterm2 | Self::Sixel)
    }

    /// Detect the graphics protocol from the environment.
    ///
    /// `TERMITE_IMAGE_PROTOCOL` (`kitty`, `iterm2`, `sixel` or `cells`) wins.
    /// Inside tmux or screen, images use cells.
    pub fn detect() -> Self {
        Self::detect_from(|name| std::env::var(name).ok())
    }

    pub(crate) fn detect_from(var: impl Fn(&str) -> Option<String>) -> Self {
        if let Some(forced) = var("TERMITE_IMAGE_PROTOCOL") {
            match forced.trim().to_ascii_lowercase().as_str() {
                "kitty" => return Self::Kitty,
                "iterm2" => return Self::Iterm2,
                "sixel" => return Self::Sixel,
                "cells" | "none" | "off" => return Self::Cells,
                _ => {}
            }
        }
        let term = var("TERM").unwrap_or_default();
        let program = var("TERM_PROGRAM").unwrap_or_default();
        if var("TMUX").is_some() || term.starts_with("screen") || term.starts_with("tmux") {
            return Self::Cells;
        }
        if var("KITTY_WINDOW_ID").is_some()
            || term.contains("kitty")
            || term.contains("ghostty")
            || matches!(program.as_str(), "ghostty" | "WezTerm")
        {
            return Self::Kitty;
        }
        if program == "iTerm.app"
            || var("LC_TERMINAL").as_deref() == Some("iTerm2")
            || program == "vscode"
        {
            return Self::Iterm2;
        }
        if term.contains("sixel")
            || term.starts_with("foot")
            || term.starts_with("mlterm")
            || program == "contour"
        {
            return Self::Sixel;
        }
        Self::Cells
    }
}

/// An image that could not be decoded or loaded.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageError {
    /// Neither a PNG nor a JPEG signature.
    UnsupportedFormat,
    /// The data is damaged or uses an unsupported variant.
    Malformed(String),
    /// The encoded data or the decoded pixels exceed the limits.
    TooLarge,
    /// A file path was given while file access is disabled, or the path
    /// leaves the permitted directory.
    FileAccess(String),
    /// Invalid base64 image data.
    Base64,
}

impl fmt::Display for ImageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat => formatter.write_str("image is neither PNG nor JPEG"),
            Self::Malformed(message) => write!(formatter, "malformed image: {message}"),
            Self::TooLarge => formatter.write_str("image exceeds the size limits"),
            Self::FileAccess(message) => write!(formatter, "image file access denied: {message}"),
            Self::Base64 => formatter.write_str("image data is not valid base64"),
        }
    }
}

impl std::error::Error for ImageError {}

/// The source format of a decoded image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// A PNG file.
    Png,
    /// A JPEG file.
    Jpeg,
    /// Pixels supplied directly.
    Rgba,
}

impl ImageFormat {
    /// The format's lowercase name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Rgba => "rgba",
        }
    }
}

type CellsKey = ((u16, u16), ImageCellMode, ImageLayout);

struct ImageData {
    id: u64,
    pixels: RgbaImage,
    format: ImageFormat,
    /// The PNG or JPEG bytes the image was decoded from, for the browser.
    encoded: Option<Arc<[u8]>>,
    cells: Mutex<Option<(CellsKey, Arc<[ImageCell]>)>>,
}

/// A decoded raster image. Clones share the pixels.
#[derive(Clone)]
pub struct Image(Arc<ImageData>);

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (self.0.id == other.0.id
                && self.width() == other.width()
                && self.height() == other.height())
    }
}

impl Eq for Image {}

impl fmt::Debug for Image {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Image")
            .field("width", &self.width())
            .field("height", &self.height())
            .field("format", &self.0.format)
            .field("id", &format_args!("{:016x}", self.0.id))
            .finish()
    }
}

fn content_id(pixels: &RgbaImage) -> u64 {
    // FNV-1a: stable across processes, so browser image ids are too.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in pixels
        .width()
        .to_le_bytes()
        .into_iter()
        .chain(pixels.height().to_le_bytes())
        .chain(pixels.pixels().iter().copied())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn check_dimensions(width: u32, height: u32) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::Malformed("empty image".into()));
    }
    if width > MAX_IMAGE_SIDE
        || height > MAX_IMAGE_SIDE
        || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS
    {
        return Err(ImageError::TooLarge);
    }
    Ok(())
}

impl Image {
    fn build(pixels: RgbaImage, format: ImageFormat, encoded: Option<Arc<[u8]>>) -> Self {
        Self(Arc::new(ImageData {
            id: content_id(&pixels),
            pixels,
            format,
            encoded,
            cells: Mutex::new(None),
        }))
    }

    /// Decode PNG or JPEG bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, ImageError> {
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(ImageError::TooLarge);
        }
        let (pixels, format) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            (decode_png(bytes)?, ImageFormat::Png)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            (decode_jpeg(bytes)?, ImageFormat::Jpeg)
        } else {
            return Err(ImageError::UnsupportedFormat);
        };
        Ok(Self::build(pixels, format, Some(Arc::from(bytes))))
    }

    /// Decode base64 PNG or JPEG data.
    pub fn decode_base64(data: &str) -> Result<Self, ImageError> {
        if data.len() / 4 * 3 > MAX_IMAGE_BYTES + 3 {
            return Err(ImageError::TooLarge);
        }
        Self::decode(&base64_decode(data).ok_or(ImageError::Base64)?)
    }

    /// Wrap straight-alpha RGBA pixels, four bytes per pixel, row-major.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, ImageError> {
        check_dimensions(width, height)?;
        let pixels = RgbaImage::new(width, height, pixels)
            .ok_or_else(|| ImageError::Malformed("pixel buffer length".into()))?;
        Ok(Self::build(pixels, ImageFormat::Rgba, None))
    }

    /// Read and decode a file inside `root`. Relative paths are resolved
    /// against `root`; the resolved file must stay inside it.
    pub fn open_within(root: &Path, path: &str) -> Result<Self, ImageError> {
        let denied = |message: &str| ImageError::FileAccess(format!("{path}: {message}"));
        let root = root
            .canonicalize()
            .map_err(|_| denied("the image directory is unavailable"))?;
        let resolved = root
            .join(path)
            .canonicalize()
            .map_err(|_| denied("no such file"))?;
        if !resolved.starts_with(&root) {
            return Err(denied("outside the image directory"));
        }
        let metadata = std::fs::metadata(&resolved).map_err(|_| denied("no such file"))?;
        if !metadata.is_file() {
            return Err(denied("not a file"));
        }
        if metadata.len() > MAX_IMAGE_BYTES as u64 {
            return Err(ImageError::TooLarge);
        }
        let bytes = std::fs::read(&resolved).map_err(|_| denied("unreadable"))?;
        Self::decode(&bytes)
    }

    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.0.pixels.width()
    }

    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.0.pixels.height()
    }

    /// The format the image was decoded from.
    pub fn format(&self) -> ImageFormat {
        self.0.format
    }

    /// The decoded straight-alpha RGBA pixels.
    pub fn pixels(&self) -> &RgbaImage {
        &self.0.pixels
    }

    /// A content hash: equal pixels give equal ids.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// The image as a PNG or JPEG data URI, for the browser and SVG export.
    pub(crate) fn data_uri(&self) -> String {
        let (mime, bytes) = match (&self.0.encoded, self.0.format) {
            (Some(bytes), ImageFormat::Jpeg) => ("image/jpeg", bytes.to_vec()),
            (Some(bytes), ImageFormat::Png) => ("image/png", bytes.to_vec()),
            _ => (
                "image/png",
                encode_png(self.width(), self.height(), self.0.pixels.pixels()),
            ),
        };
        format!("data:{mime};base64,{}", base64_encode(&bytes))
    }

    /// Subcell cells for an area, cached for the last size and options.
    pub(crate) fn cells(
        &self,
        size: (u16, u16),
        mode: ImageCellMode,
        layout: ImageLayout,
    ) -> Arc<[ImageCell]> {
        let key = (size, mode, layout);
        let mut cache = self
            .0
            .cells
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((cached, cells)) = cache.as_ref()
            && *cached == key
        {
            return Arc::clone(cells);
        }
        let cell = (
            u32::from(DEFAULT_CELL_PIXELS.0),
            u32::from(DEFAULT_CELL_PIXELS.1),
        );
        let cells: Arc<[ImageCell]> =
            termite_render::image_cells(&self.0.pixels, size, cell, mode, layout).into();
        *cache = Some((key, Arc::clone(&cells)));
        cells
    }

    /// Render the `visible` cells of an `area` at `cell` pixels per cell.
    /// Returns the pixel width, height and RGBA bytes.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn render(
        &self,
        layout: ImageLayout,
        area: (u16, u16),
        visible: Rect,
        cell: (u16, u16),
    ) -> (u32, u32, Vec<u8>) {
        let (cell_width, cell_height) = (u32::from(cell.0.max(1)), u32::from(cell.1.max(1)));
        let grid = (
            u32::from(area.0) * cell_width,
            u32::from(area.1) * cell_height,
        );
        let region = (
            visible.x.max(0) as u32 * cell_width,
            visible.y.max(0) as u32 * cell_height,
            u32::from(visible.width) * cell_width,
            u32::from(visible.height) * cell_height,
        );
        let samples = resample_region(&self.0.pixels, grid, (1, 1), layout, region);
        (region.2, region.3, samples.into_iter().flatten().collect())
    }
}

fn decode_png(bytes: &[u8]) -> Result<RgbaImage, ImageError> {
    let malformed = |error: png::DecodingError| ImageError::Malformed(error.to_string());
    let mut decoder = png::Decoder::new_with_limits(
        io::Cursor::new(bytes),
        png::Limits {
            bytes: (MAX_IMAGE_PIXELS * 8) as usize,
        },
    );
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|error| match error {
        png::DecodingError::LimitsExceeded => ImageError::TooLarge,
        error => malformed(error),
    })?;
    let (width, height) = (reader.info().width, reader.info().height);
    check_dimensions(width, height)?;
    let size = reader.output_buffer_size().ok_or(ImageError::TooLarge)?;
    let mut buffer = vec![0; size];
    let info = reader.next_frame(&mut buffer).map_err(malformed)?;
    let data = &buffer[..info.buffer_size()];
    let pixel_count = width as usize * height as usize;
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(&data[..pixel_count * 4]),
        png::ColorType::Rgb => {
            for &[red, green, blue] in data.as_chunks::<3>().0.iter().take(pixel_count) {
                rgba.extend_from_slice(&[red, green, blue, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for &[gray, alpha] in data.as_chunks::<2>().0.iter().take(pixel_count) {
                rgba.extend_from_slice(&[gray, gray, gray, alpha]);
            }
        }
        png::ColorType::Grayscale => {
            for &gray in data.iter().take(pixel_count) {
                rgba.extend_from_slice(&[gray, gray, gray, 255]);
            }
        }
        png::ColorType::Indexed => {
            return Err(ImageError::Malformed("unexpanded palette".into()));
        }
    }
    RgbaImage::new(width, height, rgba)
        .ok_or_else(|| ImageError::Malformed("truncated pixel data".into()))
}

fn decode_jpeg(bytes: &[u8]) -> Result<RgbaImage, ImageError> {
    use zune_jpeg::zune_core::{
        bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
    };
    let malformed = |error: zune_jpeg::errors::DecodeErrors| {
        ImageError::Malformed(format!("{error:?}").chars().take(200).collect())
    };
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(MAX_IMAGE_SIDE as usize)
        .set_max_height(MAX_IMAGE_SIDE as usize);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(malformed)?;
    let info = decoder
        .info()
        .ok_or_else(|| ImageError::Malformed("missing JPEG header".into()))?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    check_dimensions(width, height)?;
    let pixels = decoder.decode().map_err(malformed)?;
    RgbaImage::new(width, height, pixels)
        .ok_or_else(|| ImageError::Malformed("truncated pixel data".into()))
}

/// Encode RGBA pixels as a PNG file.
pub(crate) fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().expect("PNG header into memory");
    writer
        .write_image_data(rgba)
        .expect("PNG pixels into memory");
    writer.finish().expect("PNG end into memory");
    output
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard padded base64.
pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                output.push(BASE64[(value >> (18 - 6 * index)) as usize & 63] as char);
            } else {
                output.push('=');
            }
        }
    }
    output
}

/// Decode standard base64, ignoring ASCII whitespace; padding is optional.
pub(crate) fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(text.len() / 4 * 3);
    let (mut buffer, mut bits, mut padding) = (0_u32, 0_u32, 0);
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padding += 1;
                continue;
            }
            byte if byte.is_ascii_whitespace() => continue,
            _ => return None,
        };
        if padding > 0 {
            return None;
        }
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((buffer >> bits) as u8);
        }
    }
    (padding <= 2 && bits < 6).then_some(output)
}

/// An image node: a decoded image and how it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageView {
    pub(crate) image: Image,
    pub(crate) layout: ImageLayout,
    pub(crate) fallback: ImageCellMode,
    pub(crate) protocol: ImageProtocol,
    pub(crate) alt: String,
    pub(crate) columns: Option<u16>,
    pub(crate) rows: Option<u16>,
}

impl ImageView {
    /// Show `image` fitted to the node's area with its default alignment and cell fallback.
    pub fn new(image: Image) -> Self {
        Self {
            image,
            layout: ImageLayout::default(),
            fallback: ImageCellMode::default(),
            protocol: ImageProtocol::Auto,
            alt: String::new(),
            columns: None,
            rows: None,
        }
    }

    /// Set how the image fits its area.
    pub fn with_fit(mut self, fit: ImageFit) -> Self {
        self.layout.fit = fit;
        self
    }

    /// Set where the image sits in its area on each axis.
    pub fn with_align(mut self, horizontal: ImageAlign, vertical: ImageAlign) -> Self {
        self.layout.horizontal = horizontal;
        self.layout.vertical = vertical;
        self
    }

    /// The subcells used where no graphics protocol shows the image.
    pub fn with_fallback(mut self, fallback: ImageCellMode) -> Self {
        self.fallback = fallback;
        self
    }

    /// Force a protocol for this image instead of the session's.
    pub fn with_protocol(mut self, protocol: ImageProtocol) -> Self {
        self.protocol = protocol;
        self
    }

    /// Text describing the image, reported by state queries and exports.
    pub fn with_alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = alt.into();
        self
    }

    /// The preferred size in cells. Without one, the image asks for one
    /// column per eight pixels and keeps its aspect ratio.
    pub fn with_size(mut self, columns: Option<u16>, rows: Option<u16>) -> Self {
        self.columns = columns;
        self.rows = rows;
        self
    }

    /// The image.
    pub fn image(&self) -> &Image {
        &self.image
    }

    /// How the image fits and aligns.
    pub fn layout(&self) -> ImageLayout {
        self.layout
    }

    /// The cell fallback for terminals without a graphics protocol.
    pub fn fallback(&self) -> ImageCellMode {
        self.fallback
    }

    /// The graphics protocol the view requests.
    pub fn protocol(&self) -> ImageProtocol {
        self.protocol
    }

    /// The text alternative.
    pub fn alt(&self) -> &str {
        &self.alt
    }

    pub(crate) fn valid(&self) -> bool {
        self.columns != Some(0) && self.rows != Some(0)
    }

    /// The intrinsic width in cells.
    pub(crate) fn intrinsic_columns(&self) -> u16 {
        self.columns.unwrap_or_else(|| {
            let columns = self
                .image
                .width()
                .div_ceil(u32::from(DEFAULT_CELL_PIXELS.0));
            u16::try_from(columns).unwrap_or(u16::MAX).max(1)
        })
    }

    /// The preferred height in cells at a width.
    pub(crate) fn desired_rows(&self, width: u16) -> u16 {
        self.rows.unwrap_or_else(|| {
            let width = u64::from(self.columns.map_or(width, |columns| columns.min(width)));
            let pixels = width * u64::from(DEFAULT_CELL_PIXELS.0) * u64::from(self.image.height());
            let per_row = u64::from(self.image.width()) * u64::from(DEFAULT_CELL_PIXELS.1);
            u16::try_from(pixels.div_ceil(per_row.max(1)))
                .unwrap_or(u16::MAX)
                .max(1)
        })
    }

    /// The glyph for a fallback cell's foreground bits.
    pub(crate) fn glyph(&self, bits: u8) -> char {
        let mode = match self.fallback {
            ImageCellMode::HalfBlock => MarkerMode::HalfBlock,
            ImageCellMode::Quadrant => MarkerMode::Quadrant,
            ImageCellMode::Braille => MarkerMode::Braille,
            _ => MarkerMode::HalfBlock,
        };
        mode.symbol(usize::from(bits))
    }
}

/// Convert a fallback color to a frame color.
pub(crate) fn rgb(color: Option<[u8; 3]>) -> Option<Color> {
    color.map(|[red, green, blue]| Color::Rgb(red, green, blue))
}

/// An image painted into a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImagePlacement {
    pub key: Key,
    pub view: ImageView,
    /// The node's whole area in frame cells.
    pub area: Rect,
    /// The part of the area painted after clipping.
    pub visible: Rect,
    /// The fallback cells as painted, to detect anything painted over them.
    pub cells_hash: u64,
}

impl ImagePlacement {
    /// The fitted image in absolute pixels for `cell`-sized cells:
    /// `x`, `y`, `width` and `height`. It may extend past the visible cells.
    pub fn pixel_rect(&self, cell: (u32, u32)) -> [i64; 4] {
        let layout = self.view.layout;
        let fitted = termite_render::fit_rect(
            (self.view.image.width(), self.view.image.height()),
            (
                u64::from(self.area.width) * u64::from(cell.0),
                u64::from(self.area.height) * u64::from(cell.1),
            ),
            layout.fit,
            layout.horizontal,
            layout.vertical,
        );
        [
            i64::from(self.area.x) * i64::from(cell.0) + fitted.x,
            i64::from(self.area.y) * i64::from(cell.1) + fitted.y,
            fitted.width,
            fitted.height,
        ]
    }

    /// The visible rectangle relative to the area.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn local_visible(&self) -> Rect {
        Rect::new(
            self.visible.x - self.area.x,
            self.visible.y - self.area.y,
            self.visible.width,
            self.visible.height,
        )
    }

    /// Whether every visible cell still holds what the image painted.
    pub fn unobstructed(&self, frame: &RenderedFrame) -> bool {
        frame.region_hash(self.visible) == self.cells_hash
    }
}

pub(crate) fn hash_cells(frame: &RenderedFrame, rect: Rect) -> u64 {
    let mut hasher = DefaultHasher::new();
    (rect.x, rect.y, rect.width, rect.height).hash(&mut hasher);
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let (Ok(column), Ok(row)) = (u16::try_from(x), u16::try_from(y)) else {
                continue;
            };
            if let Some(cell) = frame.cell(column, row) {
                cell.symbol().hash(&mut hasher);
                crate::render::encode_color(cell.style().foreground).hash(&mut hasher);
                crate::render::encode_color(cell.style().background).hash(&mut hasher);
                cell.style().bold.hash(&mut hasher);
                format!("{:?}", frame.text_attributes(column, row)).hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

/// Kitty graphics: transmit RGBA pixels and place them over `columns` by
/// `rows` cells at the cursor, without moving the cursor.
pub fn kitty_sequence(
    id: u32,
    width: u32,
    height: u32,
    rgba: &[u8],
    columns: u16,
    rows: u16,
) -> Vec<u8> {
    const CHUNK: usize = 4096;
    let data = base64_encode(rgba);
    let chunks: Vec<&[u8]> = data.as_bytes().chunks(CHUNK).collect();
    let mut output = Vec::with_capacity(data.len() + chunks.len() * 16 + 64);
    for (index, chunk) in chunks.iter().enumerate() {
        let more = index + 1 < chunks.len();
        output.extend_from_slice(b"\x1b_G");
        if index == 0 {
            write!(
                output,
                "a=T,f=32,s={width},v={height},i={id},c={columns},r={rows},C=1,q=2"
            )
            .expect("Vec write");
            if more {
                output.extend_from_slice(b",m=1");
            }
        } else {
            output.extend_from_slice(if more { b"m=1" } else { b"m=0" });
        }
        output.push(b';');
        output.extend_from_slice(chunk);
        output.extend_from_slice(b"\x1b\\");
    }
    output
}

/// Kitty graphics: delete an image and free its data.
pub fn kitty_delete(id: u32) -> Vec<u8> {
    format!("\x1b_Ga=d,d=I,i={id},q=2\x1b\\").into_bytes()
}

/// iTerm2 inline image: show a PNG over `columns` by `rows` cells at the
/// cursor, without moving the cursor.
pub fn iterm2_sequence(png: &[u8], columns: u16, rows: u16) -> Vec<u8> {
    format!(
        "\x1b]1337;File=inline=1;size={};width={columns};height={rows};preserveAspectRatio=0;doNotMoveCursor=1:{}\x07",
        png.len(),
        base64_encode(png)
    )
    .into_bytes()
}

/// Sixel graphics for RGBA pixels in the 216-color cube. Pixels with alpha
/// below one half stay transparent.
pub fn sixel_sequence(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let level = |value: u8| (u16::from(value) * 5 + 127) / 255;
    let index_at = |x: u32, y: u32| -> Option<u8> {
        let offset = (y as usize * width as usize + x as usize) * 4;
        let pixel = &rgba[offset..offset + 4];
        (pixel[3] >= 128)
            .then(|| (level(pixel[0]) * 36 + level(pixel[1]) * 6 + level(pixel[2])) as u8)
    };
    let mut used = [false; 216];
    for y in 0..height {
        for x in 0..width {
            if let Some(index) = index_at(x, y) {
                used[usize::from(index)] = true;
            }
        }
    }
    let mut output = Vec::new();
    write!(output, "\x1bP0;1;0q\"1;1;{width};{height}").expect("Vec write");
    for (index, _) in used.iter().enumerate().filter(|(_, used)| **used) {
        let percent = |component: usize| component * 20;
        write!(
            output,
            "#{index};2;{};{};{}",
            percent(index / 36),
            percent(index / 6 % 6),
            percent(index % 6)
        )
        .expect("Vec write");
    }
    let bands = height.div_ceil(6);
    for band in 0..bands {
        let mut colors: Vec<u8> = Vec::new();
        let mut rows = vec![[0_u8; 216]; width as usize];
        for x in 0..width {
            for bit in 0..6 {
                let y = band * 6 + bit;
                if y >= height {
                    break;
                }
                if let Some(index) = index_at(x, y) {
                    rows[x as usize][usize::from(index)] |= 1 << bit;
                    if !colors.contains(&index) {
                        colors.push(index);
                    }
                }
            }
        }
        colors.sort_unstable();
        for (position, &color) in colors.iter().enumerate() {
            write!(output, "#{color}").expect("Vec write");
            let sixels: Vec<u8> = (0..width as usize)
                .map(|x| 63 + rows[x][usize::from(color)])
                .collect();
            let end = sixels
                .iter()
                .rposition(|&sixel| sixel != 63)
                .map_or(0, |last| last + 1);
            let mut x = 0;
            while x < end {
                let sixel = sixels[x];
                let run = sixels[x..end]
                    .iter()
                    .take_while(|&&next| next == sixel)
                    .count();
                if run > 3 {
                    write!(output, "!{run}").expect("Vec write");
                    output.push(sixel);
                } else {
                    output.extend(std::iter::repeat_n(sixel, run));
                }
                x += run;
            }
            if position + 1 < colors.len() {
                output.push(b'$');
            }
        }
        if band + 1 < bands {
            output.push(b'-');
        }
    }
    output.extend_from_slice(b"\x1b\\");
    output
}

/// The terminal's cell size in pixels, or the default when it reports none.
#[cfg(target_arch = "wasm32")]
pub(crate) const fn terminal_cell_pixels() -> (u16, u16) {
    DEFAULT_CELL_PIXELS
}

/// The terminal's cell size in pixels, or the default when it reports none.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn terminal_cell_pixels() -> (u16, u16) {
    match crossterm::terminal::window_size() {
        Ok(size) if size.columns > 0 && size.rows > 0 && size.width > 0 && size.height > 0 => {
            let width = size.width / size.columns;
            let height = size.height / size.rows;
            if width > 0 && height > 0 {
                (width, height)
            } else {
                DEFAULT_CELL_PIXELS
            }
        }
        _ => DEFAULT_CELL_PIXELS,
    }
}

/// What makes a shown protocol image current.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct Signature {
    key: Key,
    image: u64,
    protocol: ImageProtocol,
    layout: ImageLayout,
    /// The area and visible rectangle in screen cells.
    area: Rect,
    visible: Rect,
    cell: (u16, u16),
    screen: Size,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct Shown {
    signature: Signature,
    kitty: Option<u32>,
}

/// Graphics protocol images currently on a live terminal.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Default)]
pub(crate) struct ProtocolImages {
    shown: Vec<Shown>,
    next_id: u32,
}

/// Protocol images a frame wants on screen.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct ImagePlan<'frame> {
    wanted: Vec<(Signature, &'frame ImagePlacement)>,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl ProtocolImages {
    /// Choose the frame's images that a graphics protocol shows: those whose
    /// resolved protocol draws pixels and whose visible cells are unobstructed.
    /// Sixel images never reach the last screen row, where drawing one would
    /// scroll the terminal.
    pub(crate) fn plan<'frame>(
        frame: &'frame RenderedFrame,
        offset: (i32, i32),
        screen: Size,
        session: ImageProtocol,
        cell: (u16, u16),
    ) -> ImagePlan<'frame> {
        let shift = |rect: Rect| Rect {
            x: rect.x + offset.0,
            y: rect.y + offset.1,
            ..rect
        };
        let wanted = frame
            .image_placements()
            .iter()
            .filter_map(|placement| {
                let protocol = placement.view.protocol.resolve(session);
                if !protocol.terminal_graphics()
                    || placement.visible.empty()
                    || !placement.unobstructed(frame)
                {
                    return None;
                }
                let visible = shift(placement.visible);
                if protocol == ImageProtocol::Sixel && visible.bottom() >= i32::from(screen.rows) {
                    return None;
                }
                Some((
                    Signature {
                        key: placement.key,
                        image: placement.view.image.id(),
                        protocol,
                        layout: placement.view.layout,
                        area: shift(placement.area),
                        visible,
                        cell,
                        screen,
                    },
                    placement,
                ))
            })
            .collect();
        ImagePlan { wanted }
    }

    /// Remove shown images the plan no longer wants. Returns Kitty delete
    /// commands and whether a pixel image (iTerm2 or Sixel) left the screen,
    /// which needs a full repaint to restore the cells beneath it.
    pub(crate) fn withdraw(&mut self, plan: &ImagePlan<'_>) -> (Vec<u8>, bool) {
        let mut deletes = Vec::new();
        let mut repaint = false;
        self.shown.retain(|shown| {
            let keep = plan
                .wanted
                .iter()
                .any(|(signature, _)| *signature == shown.signature);
            if !keep {
                match shown.kitty {
                    Some(id) => deletes.extend(kitty_delete(id)),
                    None => repaint = true,
                }
            }
            keep
        });
        (deletes, repaint)
    }

    /// Commands that draw the planned images not shown yet.
    pub(crate) fn show(&mut self, plan: ImagePlan<'_>) -> Vec<u8> {
        let mut output = Vec::new();
        for (signature, placement) in plan.wanted {
            if self.shown.iter().any(|shown| shown.signature == signature) {
                continue;
            }
            let visible = placement.local_visible();
            let (width, height, rgba) = placement.view.image.render(
                placement.view.layout,
                (placement.area.width, placement.area.height),
                visible,
                signature.cell,
            );
            // Move the cursor to the image's first visible cell (1-based CUP).
            write!(
                output,
                "\x1b[{};{}H",
                signature.visible.y as u16 + 1,
                signature.visible.x as u16 + 1
            )
            .expect("Vec write");
            let (columns, rows) = (visible.width, visible.height);
            let kitty = match signature.protocol {
                ImageProtocol::Kitty => {
                    self.next_id = self.next_id % 0x00ff_ffff + 1;
                    let id = self.next_id;
                    output.extend(kitty_sequence(id, width, height, &rgba, columns, rows));
                    Some(id)
                }
                ImageProtocol::Iterm2 => {
                    output.extend(iterm2_sequence(
                        &encode_png(width, height, &rgba),
                        columns,
                        rows,
                    ));
                    None
                }
                _ => {
                    output.extend(sixel_sequence(width, height, &rgba));
                    None
                }
            };
            self.shown.push(Shown { signature, kitty });
        }
        output
    }

    /// Forget every shown image and return Kitty delete commands for them.
    pub(crate) fn clear(&mut self) -> Vec<u8> {
        self.shown
            .drain(..)
            .filter_map(|shown| shown.kitty)
            .flat_map(kitty_delete)
            .collect()
    }
}

/// How an image node is shown in the current frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageState {
    /// The protocol that shows the image: the node's, the session's or the
    /// detected one.
    pub protocol: ImageProtocol,
    /// The protocol the node requested.
    pub requested: ImageProtocol,
    /// Whether the protocol draws the real image now. False for cells, for an
    /// image outside the viewport and for one partly covered by other paint,
    /// which then shows its cell fallback.
    pub graphics: bool,
    /// Whether other paint covers part of the visible image.
    pub covered: bool,
    /// The cell fallback the image uses.
    pub fallback: ImageCellMode,
    /// How the image fits its area.
    pub fit: ImageFit,
    /// The source format's name.
    pub format: &'static str,
    /// The decoded image size in pixels.
    pub image: [u32; 2],
    /// The laid-out area in cells.
    pub cells: [u16; 2],
    /// The visible part of the area, in frame cells.
    pub visible: Rect,
    /// The pixel size of one cell used to render the image.
    pub cell_pixels: [u16; 2],
    /// The rendered size of the whole area: pixels for a graphics protocol,
    /// subcells for the cell fallback.
    pub pixels: [u32; 2],
    /// The text alternative.
    pub alt: String,
}

impl crate::Session {
    /// Force a graphics protocol for every image node that does not force
    /// one, or `None` to use the detected protocol.
    pub fn set_image_protocol(
        &mut self,
        protocol: Option<ImageProtocol>,
    ) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.image_protocol_override = protocol.filter(|protocol| *protocol != ImageProtocol::Auto);
        Ok(())
    }

    /// The protocol an image node set to `auto` uses: the forced session
    /// protocol, otherwise the detected one.
    pub fn image_protocol(&self) -> ImageProtocol {
        self.image_protocol_override
            .unwrap_or_else(|| self.detected_image_protocol())
    }

    /// The protocol the session detected: the terminal's for a live session,
    /// the browser layer for a browser transport, otherwise cells.
    pub fn detected_image_protocol(&self) -> ImageProtocol {
        match &self.mode {
            crate::Mode::Live(terminal) | crate::Mode::Suspended(terminal) => {
                terminal.image_protocol()
            }
            _ if self.browser_images => ImageProtocol::Browser,
            _ => ImageProtocol::Cells,
        }
    }

    /// Let scene documents read image files inside `root`, or forbid file
    /// paths with `None` (the default). The directory must exist.
    pub fn set_image_file_root(&mut self, root: Option<&Path>) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.image_file_root = match root {
            Some(root) => {
                let root = root.canonicalize()?;
                if !root.is_dir() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "image file root is not a directory",
                    )
                    .into());
                }
                Some(root)
            }
            None => None,
        };
        Ok(())
    }

    /// The directory scene image paths may read, if file access is enabled.
    pub fn image_file_root(&self) -> Option<&Path> {
        self.image_file_root.as_deref()
    }

    /// Describe a mounted image node as the current frame shows it.
    pub fn image_state(&mut self, key: Key) -> Result<Option<ImageState>, crate::Error> {
        let Some(view) = self.image_view(key).cloned() else {
            return Ok(None);
        };
        let session = self.image_protocol();
        let live = matches!(&self.mode, crate::Mode::Live(_));
        let frame = self.inspect_frame()?;
        let placement = frame.image_placement(key);
        let protocol = view.protocol.resolve(session);
        let covered = placement.is_some_and(|placement| !placement.unobstructed(frame));
        let graphics = protocol != ImageProtocol::Cells
            && placement.is_some_and(|placement| !placement.visible.empty())
            && !covered;
        let area = placement.map_or(Rect::default(), |placement| placement.area);
        let cell = if live && protocol.terminal_graphics() {
            terminal_cell_pixels()
        } else {
            DEFAULT_CELL_PIXELS
        };
        let pixels = if protocol == ImageProtocol::Cells {
            let (across, down) = view.fallback.resolution();
            [
                u32::from(area.width) * across,
                u32::from(area.height) * down,
            ]
        } else {
            [
                u32::from(area.width) * u32::from(cell.0),
                u32::from(area.height) * u32::from(cell.1),
            ]
        };
        Ok(Some(ImageState {
            protocol,
            requested: view.protocol,
            graphics,
            covered,
            fallback: view.fallback,
            fit: view.layout.fit,
            format: view.image.format().as_str(),
            image: [view.image.width(), view.image.height()],
            cells: [area.width, area.height],
            visible: placement.map_or(Rect::default(), |placement| placement.visible),
            cell_pixels: [cell.0, cell.1],
            pixels,
            alt: view.alt.clone(),
        }))
    }

    /// The image node mounted at `key`.
    pub fn image_view(&self, key: Key) -> Option<&ImageView> {
        match &self.root.as_ref()?.find(key)?.kind {
            crate::view::Kind::Image(view) => Some(view),
            _ => None,
        }
    }
}

thread_local! {
    static FILE_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Run a scene build with image file access confined to `root`.
pub(crate) fn with_file_root<T>(root: Option<&Path>, build: impl FnOnce() -> T) -> T {
    let previous = FILE_ROOT.with(|cell| cell.replace(root.map(Path::to_path_buf)));
    let result = build();
    FILE_ROOT.with(|cell| cell.replace(previous));
    result
}

/// Load an image file for the scene being built.
pub(crate) fn open_scene_file(path: &str) -> Result<Image, ImageError> {
    FILE_ROOT.with(|cell| match cell.borrow().as_deref() {
        Some(root) => Image::open_within(root, path),
        None => Err(ImageError::FileAccess(format!(
            "{path}: file access is disabled; enable it with image_options file_root"
        ))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quadrants() -> Image {
        let [red, green, blue, clear] = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [0, 0, 0, 0],
        ];
        Image::from_rgba(2, 2, [red, green, blue, clear].concat()).unwrap()
    }

    fn session(protocol: ImageProtocol, cover: bool) -> crate::Session {
        let mut session =
            crate::Session::headless(Size::new(6, 3), crate::Theme::default()).unwrap();
        let image = crate::Node::image(2, ImageView::new(quadrants()).with_protocol(protocol));
        let root = if cover {
            crate::Node::layers(
                1,
                image,
                vec![crate::Layer {
                    x: 2,
                    y: 1,
                    size: Size::new(1, 1),
                    node: crate::Node::label(3, "x"),
                }],
            )
        } else {
            image
        };
        session.submit(root).unwrap();
        session
    }

    fn frame(protocol: ImageProtocol, cover: bool) -> RenderedFrame {
        session(protocol, cover).draw().unwrap()
    }

    const SCREEN: Size = Size {
        columns: 6,
        rows: 3,
    };

    #[test]
    fn kitty_images_show_once_and_are_deleted_when_covered() {
        let mut images = ProtocolImages::default();
        let shown = frame(ImageProtocol::Kitty, false);
        let plan = ProtocolImages::plan(&shown, (0, 0), SCREEN, ImageProtocol::Cells, (2, 4));
        assert_eq!(images.withdraw(&plan), (Vec::new(), false));
        let output = String::from_utf8(images.show(plan)).unwrap();
        assert!(
            output.starts_with("\x1b[1;1H\x1b_Ga=T,f=32,s=12,v=12,i=1,c=6,r=3,C=1,q=2;"),
            "{output:?}"
        );

        // The same frame keeps the image without sending it again.
        let plan = ProtocolImages::plan(&shown, (0, 0), SCREEN, ImageProtocol::Cells, (2, 4));
        assert_eq!(images.withdraw(&plan), (Vec::new(), false));
        assert!(images.show(plan).is_empty());

        // Covering a cell withdraws the image; its cells show instead.
        let covered = frame(ImageProtocol::Kitty, true);
        let plan = ProtocolImages::plan(&covered, (0, 0), SCREEN, ImageProtocol::Cells, (2, 4));
        assert_eq!(images.withdraw(&plan), (kitty_delete(1), false));
        assert!(images.show(plan).is_empty());

        // A moved image is replaced under a new id.
        let plan = ProtocolImages::plan(&shown, (0, 0), SCREEN, ImageProtocol::Cells, (2, 4));
        images.withdraw(&plan);
        assert!(images.show(plan).starts_with(b"\x1b[1;1H\x1b_Ga=T"));
        let plan = ProtocolImages::plan(
            &shown,
            (2, 1),
            Size::new(9, 5),
            ImageProtocol::Cells,
            (2, 4),
        );
        assert_eq!(images.withdraw(&plan), (kitty_delete(2), false));
        let output = String::from_utf8(images.show(plan)).unwrap();
        assert!(
            output.starts_with("\x1b[2;3H\x1b_Ga=T,f=32,s=12,v=12,i=3,"),
            "{output:?}"
        );

        // Suspension and clears delete what is shown.
        assert_eq!(images.clear(), kitty_delete(3));
        assert!(images.clear().is_empty());
    }

    #[test]
    fn pixel_protocols_repaint_when_an_image_leaves() {
        let mut images = ProtocolImages::default();
        let shown = frame(ImageProtocol::Iterm2, false);
        let plan = ProtocolImages::plan(&shown, (0, 0), SCREEN, ImageProtocol::Cells, (2, 4));
        let output = String::from_utf8(images.show(plan)).unwrap();
        assert!(
            output.starts_with("\x1b[1;1H\x1b]1337;File=inline=1;size="),
            "{output:?}"
        );
        assert!(output.contains(";width=6;height=3;preserveAspectRatio=0;doNotMoveCursor=1:"));
        let covered = frame(ImageProtocol::Iterm2, true);
        let plan = ProtocolImages::plan(&covered, (0, 0), SCREEN, ImageProtocol::Cells, (2, 4));
        assert_eq!(images.withdraw(&plan), (Vec::new(), true));
        assert!(images.clear().is_empty());
    }

    #[test]
    fn protocols_resolve_and_sixel_avoids_the_last_row() {
        let auto = frame(ImageProtocol::Auto, false);
        let cells = |frame: &RenderedFrame, session, screen| {
            ProtocolImages::plan(frame, (0, 0), screen, session, (2, 4))
                .wanted
                .iter()
                .map(|(signature, _)| signature.protocol)
                .collect::<Vec<_>>()
        };
        assert!(cells(&auto, ImageProtocol::Cells, SCREEN).is_empty());
        assert!(cells(&auto, ImageProtocol::Browser, SCREEN).is_empty());
        assert_eq!(
            cells(&auto, ImageProtocol::Kitty, SCREEN),
            [ImageProtocol::Kitty]
        );
        let forced = frame(ImageProtocol::Cells, false);
        assert!(cells(&forced, ImageProtocol::Kitty, SCREEN).is_empty());

        let sixel = frame(ImageProtocol::Sixel, false);
        assert!(cells(&sixel, ImageProtocol::Cells, SCREEN).is_empty());
        let taller = Size::new(6, 4);
        assert_eq!(
            cells(&sixel, ImageProtocol::Cells, taller),
            [ImageProtocol::Sixel]
        );
        let mut images = ProtocolImages::default();
        let plan = ProtocolImages::plan(&sixel, (0, 0), taller, ImageProtocol::Cells, (2, 4));
        let output = String::from_utf8(images.show(plan)).unwrap();
        assert!(
            output.starts_with("\x1b[1;1H\x1bP0;1;0q\"1;1;12;12#"),
            "{output:?}"
        );
    }

    #[test]
    fn rendered_pixels_cover_the_visible_cells() {
        let image = quadrants();
        let (width, height, rgba) = image.render(
            ImageLayout::default(),
            (2, 1),
            Rect::new(1, 0, 1, 1),
            (2, 2),
        );
        assert_eq!((width, height), (2, 2));
        // The right half of a 4x2 area holding the centered 2x2 image.
        assert_eq!(rgba.len(), 16);
        assert_eq!(&rgba[0..4], &[0, 255, 0, 255]);
        assert_eq!(&rgba[8..12], &[0, 0, 0, 0]);
        assert_eq!(&rgba[4..8], &[0, 0, 0, 0]);
    }

    #[test]
    fn base64_round_trips_and_rejects_noise() {
        for length in 0..12 {
            let bytes: Vec<u8> = (0..length)
                .map(|value: u32| (value * 37 + 5) as u8)
                .collect();
            let encoded = base64_encode(&bytes);
            assert_eq!(base64_decode(&encoded), Some(bytes));
        }
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_decode("TW\nFu"), Some(b"Man".to_vec()));
        assert_eq!(base64_decode("TW=Fu"), None);
        assert_eq!(base64_decode("TW*u"), None);
    }

    #[test]
    fn detection_reads_the_terminal_environment() {
        let detect = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(name, value)| ((*name).into(), (*value).into()))
                .collect();
            ImageProtocol::detect_from(|name| {
                pairs
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
            })
        };
        assert_eq!(detect(&[("TERM", "xterm-kitty")]), ImageProtocol::Kitty);
        assert_eq!(detect(&[("TERM_PROGRAM", "WezTerm")]), ImageProtocol::Kitty);
        assert_eq!(
            detect(&[("TERM_PROGRAM", "iTerm.app")]),
            ImageProtocol::Iterm2
        );
        assert_eq!(detect(&[("TERM", "foot")]), ImageProtocol::Sixel);
        assert_eq!(detect(&[("TERM", "xterm-256color")]), ImageProtocol::Cells);
        assert_eq!(
            detect(&[("TERM", "xterm-kitty"), ("TMUX", "/tmp/tmux")]),
            ImageProtocol::Cells
        );
        assert_eq!(
            detect(&[("TERM", "xterm"), ("TERMITE_IMAGE_PROTOCOL", "Sixel")]),
            ImageProtocol::Sixel
        );
        assert_eq!(
            detect(&[("TERM", "xterm-kitty"), ("TERMITE_IMAGE_PROTOCOL", "cells")]),
            ImageProtocol::Cells
        );
    }
}
