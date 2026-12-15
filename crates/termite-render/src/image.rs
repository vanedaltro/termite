//! Decoded RGBA images: fitting, area-averaged resampling and subcell cells.
//!
//! Everything here is integer arithmetic, so the same image paints the same
//! cells on every target, including the alloc-only renderer.

use alloc::{vec, vec::Vec};

use crate::{CellBuffer, Color, Rect, Style};

/// Straight-alpha RGBA pixels with eight bits per channel, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl RgbaImage {
    /// Wrap `width * height * 4` bytes. Returns `None` for an empty image or a
    /// buffer of the wrong length.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        (width > 0 && height > 0 && pixels.len() == expected).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /// The width in pixels.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// The height in pixels.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The RGBA bytes, row by row.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let index = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.pixels[index],
            self.pixels[index + 1],
            self.pixels[index + 2],
            self.pixels[index + 3],
        ]
    }
}

/// How an image fills the area it is laid out in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ImageFit {
    /// Scale to fit inside the area, keeping the aspect ratio.
    #[default]
    Contain,
    /// Scale to cover the area, keeping the aspect ratio and cropping the rest.
    Cover,
    /// Stretch to the area.
    Fill,
    /// Keep the natural size and crop what does not fit.
    None,
}

/// Where a fitted image sits on one axis of its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ImageAlign {
    /// At the start: left or top.
    Start,
    /// Centered.
    #[default]
    Center,
    /// At the end: right or bottom.
    End,
}

/// A fitted image rectangle in area units. It may extend past the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitRect {
    /// The left edge.
    pub x: i64,
    /// The top edge.
    pub y: i64,
    /// The width.
    pub width: i64,
    /// The height.
    pub height: i64,
}

fn rounded_ratio(value: u64, numerator: u64, denominator: u64) -> i64 {
    let scaled = u128::from(value) * u128::from(numerator);
    let denominator = u128::from(denominator.max(1));
    ((scaled + denominator / 2) / denominator).max(1) as i64
}

fn aligned(area: i64, extent: i64, align: ImageAlign) -> i64 {
    match align {
        ImageAlign::Start => 0,
        ImageAlign::Center => (area - extent).div_euclid(2),
        ImageAlign::End => area - extent,
    }
}

/// Place an image of `source` pixels in an `area`. With [`ImageFit::None`], one
/// source pixel is one area unit.
pub fn fit_rect(
    source: (u32, u32),
    area: (u64, u64),
    fit: ImageFit,
    horizontal: ImageAlign,
    vertical: ImageAlign,
) -> FitRect {
    let (source_width, source_height) = (u64::from(source.0.max(1)), u64::from(source.1.max(1)));
    let (area_width, area_height) = area;
    // Compare area_width / area_height with source_width / source_height.
    let wider = u128::from(area_width) * u128::from(source_height)
        >= u128::from(area_height) * u128::from(source_width);
    let (width, height) = match fit {
        ImageFit::Fill => (area_width as i64, area_height as i64),
        ImageFit::None => (source_width as i64, source_height as i64),
        ImageFit::Contain if wider => (
            rounded_ratio(area_height, source_width, source_height),
            area_height as i64,
        ),
        ImageFit::Contain => (
            area_width as i64,
            rounded_ratio(area_width, source_height, source_width),
        ),
        ImageFit::Cover if wider => (
            area_width as i64,
            rounded_ratio(area_width, source_height, source_width),
        ),
        ImageFit::Cover => (
            rounded_ratio(area_height, source_width, source_height),
            area_height as i64,
        ),
    };
    FitRect {
        x: aligned(area_width as i64, width, horizontal),
        y: aligned(area_height as i64, height, vertical),
        width,
        height,
    }
}

/// The most source pixels averaged on one axis of a sample.
const MAX_TAPS: i64 = 16;

/// Resample an image into a `grid` of samples, each `sample` area units in
/// size, after fitting it into the grid's area.
///
/// Each sample averages the source pixels under it with premultiplied alpha.
/// A sample whose center lies outside the fitted image is transparent.
pub fn resample(
    image: &RgbaImage,
    grid: (u32, u32),
    sample: (u32, u32),
    layout: ImageLayout,
) -> Vec<[u8; 4]> {
    resample_region(image, grid, sample, layout, (0, 0, grid.0, grid.1))
}

/// Resample only the `region` (`x`, `y`, `width`, `height` in samples) of
/// [`resample`]'s grid, row-major.
pub fn resample_region(
    image: &RgbaImage,
    grid: (u32, u32),
    sample: (u32, u32),
    layout: ImageLayout,
    region: (u32, u32, u32, u32),
) -> Vec<[u8; 4]> {
    let (columns, rows) = grid;
    let (sample_width, sample_height) = (i64::from(sample.0.max(1)), i64::from(sample.1.max(1)));
    let area = (
        u64::from(columns) * sample_width as u64,
        u64::from(rows) * sample_height as u64,
    );
    let placed = fit_rect(
        (image.width, image.height),
        area,
        layout.fit,
        layout.horizontal,
        layout.vertical,
    );
    let source = (i64::from(image.width), i64::from(image.height));
    // Map one axis of a sample box to a half-open source pixel range.
    let span = |start: i64, size: i64, offset: i64, extent: i64, pixels: i64| {
        let low = ((start - offset) * pixels).div_euclid(extent);
        let high = ((start + size - offset) * pixels + extent - 1).div_euclid(extent);
        let low = low.clamp(0, pixels - 1);
        let high = high.clamp(low + 1, pixels);
        (low, high)
    };
    let (left, top) = (i64::from(region.0), i64::from(region.1));
    let right = (left + i64::from(region.2)).min(i64::from(columns));
    let bottom = (top + i64::from(region.3)).min(i64::from(rows));
    let width = (right - left).max(0);
    let mut samples = vec![[0; 4]; (width * (bottom - top).max(0)) as usize];
    for row in top..bottom {
        let y = row * sample_height;
        let center_y = 2 * y + sample_height;
        if center_y < 2 * placed.y || center_y >= 2 * (placed.y + placed.height) {
            continue;
        }
        let (y0, y1) = span(y, sample_height, placed.y, placed.height, source.1);
        for column in left..right {
            let x = column * sample_width;
            let center_x = 2 * x + sample_width;
            if center_x < 2 * placed.x || center_x >= 2 * (placed.x + placed.width) {
                continue;
            }
            let (x0, x1) = span(x, sample_width, placed.x, placed.width, source.0);
            samples[((row - top) * width + column - left) as usize] =
                average(image, (x0, x1), (y0, y1));
        }
    }
    samples
}

fn taps(range: (i64, i64)) -> impl Iterator<Item = u32> {
    let step = ((range.1 - range.0) + MAX_TAPS - 1) / MAX_TAPS;
    (range.0..range.1)
        .step_by(step.max(1) as usize)
        .map(|value| value as u32)
}

fn average(image: &RgbaImage, xs: (i64, i64), ys: (i64, i64)) -> [u8; 4] {
    let (mut red, mut green, mut blue) = (0_u64, 0_u64, 0_u64);
    let (mut alpha, mut count) = (0_u64, 0_u64);
    for y in taps(ys) {
        for x in taps(xs) {
            let [r, g, b, a] = image.pixel(x, y);
            let a = u64::from(a);
            red += u64::from(r) * a;
            green += u64::from(g) * a;
            blue += u64::from(b) * a;
            alpha += a;
            count += 1;
        }
    }
    if alpha == 0 {
        return [0; 4];
    }
    let channel = |sum: u64| ((sum + alpha / 2) / alpha) as u8;
    [
        channel(red),
        channel(green),
        channel(blue),
        ((alpha + count / 2) / count) as u8,
    ]
}

/// The subcell resolution used to show an image with text cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ImageCellMode {
    /// Two vertical pixels per cell, each with its own color.
    #[default]
    HalfBlock,
    /// Two by two pixels per cell, in two colors.
    Quadrant,
    /// Two by four Braille dots per cell, in one color.
    Braille,
}

impl ImageCellMode {
    /// Subcells per cell, as columns and rows.
    pub const fn resolution(self) -> (u32, u32) {
        match self {
            Self::HalfBlock => (1, 2),
            Self::Quadrant => (2, 2),
            Self::Braille => (2, 4),
        }
    }
}

/// One cell of an image shown with subcells.
///
/// Bit `row * columns + column` of `bits` is set for each subcell drawn in the
/// foreground color. The background is `None` where the cell's existing
/// background shows through. A cell with no bits and no background is fully
/// transparent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageCell {
    /// The subcells drawn in the foreground color.
    pub bits: u8,
    /// The foreground color, if any subcell uses it.
    pub foreground: Option<[u8; 3]>,
    /// The background color, or `None` where the existing background shows.
    pub background: Option<[u8; 3]>,
}

impl ImageCell {
    /// Whether the cell draws nothing.
    pub const fn transparent(&self) -> bool {
        self.bits == 0 && self.background.is_none()
    }
}

/// Alpha at or above this value counts as an opaque subcell.
const OPAQUE: u8 = 128;

fn mean(colors: impl Iterator<Item = [u8; 3]>) -> Option<[u8; 3]> {
    let (mut sum, mut count) = ([0_u32; 3], 0_u32);
    for color in colors {
        for (total, channel) in sum.iter_mut().zip(color) {
            *total += u32::from(channel);
        }
        count += 1;
    }
    (count > 0).then(|| sum.map(|total| ((total + count / 2) / count) as u8))
}

fn luma([red, green, blue]: [u8; 3]) -> u32 {
    299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue)
}

fn distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    a.iter()
        .zip(b)
        .map(|(&x, y)| (i32::from(x) - i32::from(y)).pow(2) as u32)
        .sum()
}

/// Options that place an image in cells.
///
/// New options may be added in a minor release, so build the value from
/// [`ImageLayout::new`] (or `Default`) and the `with_*` setters rather than
/// a struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ImageLayout {
    /// How the image fills its area.
    pub fit: ImageFit,
    /// Where it sits horizontally.
    pub horizontal: ImageAlign,
    /// Where it sits vertically.
    pub vertical: ImageAlign,
}

impl ImageLayout {
    /// A contained, centered image: the same as `ImageLayout::default()`.
    pub const fn new() -> Self {
        Self {
            fit: ImageFit::Contain,
            horizontal: ImageAlign::Center,
            vertical: ImageAlign::Center,
        }
    }

    /// The same layout with the image filling its area by `value`.
    #[must_use]
    pub const fn with_fit(mut self, value: ImageFit) -> Self {
        self.fit = value;
        self
    }

    /// The same layout with the image placed horizontally at `value`.
    #[must_use]
    pub const fn with_horizontal(mut self, value: ImageAlign) -> Self {
        self.horizontal = value;
        self
    }

    /// The same layout with the image placed vertically at `value`.
    #[must_use]
    pub const fn with_vertical(mut self, value: ImageAlign) -> Self {
        self.vertical = value;
        self
    }
}

/// Show an image in `columns` by `rows` cells of `cell` area units each.
///
/// The result is row-major. Use the cell size of the frames the cells end up
/// in, so fitting keeps the image's aspect ratio on screen.
pub fn image_cells(
    image: &RgbaImage,
    (columns, rows): (u16, u16),
    cell: (u32, u32),
    mode: ImageCellMode,
    layout: ImageLayout,
) -> Vec<ImageCell> {
    let (across, down) = mode.resolution();
    let grid = (u32::from(columns) * across, u32::from(rows) * down);
    let sample = ((cell.0 / across).max(1), (cell.1 / down).max(1));
    let samples = resample(image, grid, sample, layout);
    let mut cells = Vec::with_capacity(usize::from(columns) * usize::from(rows));
    let mut subcells = Vec::with_capacity((across * down) as usize);
    for row in 0..u32::from(rows) {
        for column in 0..u32::from(columns) {
            subcells.clear();
            for y in 0..down {
                for x in 0..across {
                    let index = (row * down + y) * grid.0 + column * across + x;
                    let pixel = samples[index as usize];
                    subcells.push((pixel[3] >= OPAQUE).then_some([pixel[0], pixel[1], pixel[2]]));
                }
            }
            cells.push(cell_from_subcells(mode, &subcells));
        }
    }
    cells
}

fn cell_from_subcells(mode: ImageCellMode, subcells: &[Option<[u8; 3]>]) -> ImageCell {
    let mask = subcells
        .iter()
        .enumerate()
        .filter(|(_, color)| color.is_some())
        .fold(0_u8, |mask, (index, _)| mask | (1 << index));
    let all = ((1_u16 << subcells.len()) - 1) as u8;
    let colors: Vec<(usize, [u8; 3])> = subcells
        .iter()
        .enumerate()
        .filter_map(|(index, color)| color.map(|color| (index, color)))
        .collect();
    if colors.is_empty() {
        return ImageCell::default();
    }
    match mode {
        ImageCellMode::HalfBlock => match (subcells[0], subcells[1]) {
            (Some(top), Some(bottom)) if top == bottom => ImageCell {
                bits: 3,
                foreground: Some(top),
                background: None,
            },
            (Some(top), bottom) => ImageCell {
                bits: 1,
                foreground: Some(top),
                background: bottom,
            },
            (None, bottom) => ImageCell {
                bits: 2,
                foreground: bottom,
                background: None,
            },
        },
        ImageCellMode::Quadrant if mask != all => ImageCell {
            bits: mask,
            foreground: mean(colors.iter().map(|(_, color)| *color)),
            background: None,
        },
        ImageCellMode::Quadrant => {
            // Split the four pixels around the two most different colors.
            let mut pair = (0, 0, 0);
            for a in 0..colors.len() {
                for b in a + 1..colors.len() {
                    let far = distance(colors[a].1, colors[b].1);
                    if far > pair.2 {
                        pair = (a, b, far);
                    }
                }
            }
            if pair.2 == 0 {
                return ImageCell {
                    bits: mask,
                    foreground: Some(colors[0].1),
                    background: None,
                };
            }
            let (first, second) = (colors[pair.0].1, colors[pair.1].1);
            let bits = colors
                .iter()
                .filter(|(_, color)| distance(*color, first) <= distance(*color, second))
                .fold(0_u8, |bits, (index, _)| bits | (1 << index));
            let group = |lit: bool| {
                mean(
                    colors
                        .iter()
                        .filter(|(index, _)| (bits & (1 << index) != 0) == lit)
                        .map(|(_, color)| *color),
                )
            };
            ImageCell {
                bits,
                foreground: group(true),
                background: group(false),
            }
        }
        ImageCellMode::Braille => {
            // Light the dots at or above the cell's mean brightness.
            let threshold =
                colors.iter().map(|(_, color)| luma(*color)).sum::<u32>() / colors.len() as u32;
            let lit: Vec<_> = colors
                .iter()
                .filter(|(_, color)| luma(*color) >= threshold)
                .collect();
            ImageCell {
                bits: lit.iter().fold(0, |bits, (index, _)| bits | (1 << index)),
                foreground: mean(lit.iter().map(|(_, color)| *color)),
                background: None,
            }
        }
    }
}

/// Half-block glyphs by foreground bits: none, upper, lower, both.
pub const HALF_BLOCKS: [&str; 4] = [" ", "\u{2580}", "\u{2584}", "\u{2588}"];

impl CellBuffer {
    /// Paint an image into `bounds` with half-block cells, clipped to `clip`.
    ///
    /// Each cell holds two vertical pixels of an eight by sixteen unit cell.
    /// Transparent cells keep their content. Where only one half is opaque,
    /// the cell keeps its background.
    pub fn paint_image(
        &mut self,
        image: &RgbaImage,
        bounds: Rect,
        clip: Rect,
        layout: ImageLayout,
    ) {
        let area = Rect::new(0, 0, self.size().columns, self.size().rows);
        let visible = clip.intersection(bounds).intersection(area);
        if visible.empty() {
            return;
        }
        let cells = image_cells(
            image,
            (bounds.width, bounds.height),
            (8, 16),
            ImageCellMode::HalfBlock,
            layout,
        );
        let color = |rgb: Option<[u8; 3]>| rgb.map(|[r, g, b]| Color::Rgb(r, g, b));
        for y in visible.y..visible.bottom() {
            for x in visible.x..visible.right() {
                let source =
                    ((y - bounds.y) as usize) * usize::from(bounds.width) + (x - bounds.x) as usize;
                let cell = cells[source];
                if cell.transparent() {
                    continue;
                }
                let index = y as usize * usize::from(self.size().columns) + x as usize;
                let previous = self.cells()[index].style.background;
                let style = Style {
                    foreground: color(cell.foreground).unwrap_or_default(),
                    background: color(cell.background).unwrap_or(previous),
                    bold: false,
                };
                self.put(
                    x,
                    y,
                    HALF_BLOCKS[usize::from(cell.bits & 3)],
                    1,
                    style.into(),
                    visible,
                );
            }
        }
    }
}
