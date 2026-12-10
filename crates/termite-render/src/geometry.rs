/// A rectangle of cells. The position may be negative or past the screen.
///
/// ```
/// use termite_render::Rect;
///
/// let area = Rect::new(0, 0, 10, 4);
/// let inner = area.intersection(Rect::new(8, 2, 5, 5));
/// assert_eq!(inner, Rect::new(8, 2, 2, 2));
/// assert!(inner.contains(9, 3) && !inner.contains(10, 3));
/// ```
///
/// This type is closed: it stays exhaustive and gains no field or variant
/// before a major release.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Rect {
    /// The left column.
    pub x: i32,
    /// The top row.
    pub y: i32,
    /// The width in cells.
    pub width: u16,
    /// The height in rows.
    pub height: u16,
}

impl Rect {
    /// A rectangle at `x`, `y` of `width` by `height` cells.
    pub const fn new(x: i32, y: i32, width: u16, height: u16) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether the cell at `x`, `y` is inside.
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The overlap of two rectangles; empty when they do not meet.
    pub fn intersection(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        Self::new(
            x,
            y,
            right.saturating_sub(x).max(0) as u16,
            bottom.saturating_sub(y).max(0) as u16,
        )
    }

    /// The column just past the right edge.
    pub fn right(self) -> i32 {
        self.x.saturating_add(i32::from(self.width))
    }
    /// The row just past the bottom edge.
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(i32::from(self.height))
    }
    /// Whether the rectangle has no cells.
    pub fn empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// The number of cells the rectangle covers.
    pub fn area(self) -> u32 {
        u32::from(self.width) * u32::from(self.height)
    }

    /// Shrink the rectangle by `horizontal` columns on the left and right and
    /// `vertical` rows on the top and bottom. A margin wider than the
    /// rectangle leaves an empty rectangle at its centre.
    pub fn inner(self, horizontal: u16, vertical: u16) -> Self {
        let width = self.width.saturating_sub(horizontal.saturating_mul(2));
        let height = self.height.saturating_sub(vertical.saturating_mul(2));
        let x = self.x.saturating_add(i32::from((self.width - width) / 2));
        let y = self.y.saturating_add(i32::from((self.height - height) / 2));
        Self::new(x, y, width, height)
    }

    /// The smallest rectangle containing both rectangles. An empty rectangle
    /// contributes nothing.
    pub fn union(self, other: Self) -> Self {
        if self.empty() {
            return other;
        }
        if other.empty() {
            return self;
        }
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(
            x,
            y,
            u16::try_from(right - x).unwrap_or(u16::MAX),
            u16::try_from(bottom - y).unwrap_or(u16::MAX),
        )
    }

    /// Move the rectangle by a column and row offset.
    pub fn offset(self, dx: i32, dy: i32) -> Self {
        Self::new(
            self.x.saturating_add(dx),
            self.y.saturating_add(dy),
            self.width,
            self.height,
        )
    }

    /// Whether the rectangles share at least one cell.
    pub fn intersects(self, other: Self) -> bool {
        !self.intersection(other).empty()
    }

    /// The rows of the rectangle, each one row high and as wide as it.
    pub fn rows(self) -> impl Iterator<Item = Self> {
        (0..self.height)
            .map(move |row| Self::new(self.x, self.y.saturating_add(i32::from(row)), self.width, 1))
    }

    /// The columns of the rectangle, each one column wide and as tall as it.
    pub fn columns(self) -> impl Iterator<Item = Self> {
        (0..self.width).map(move |column| {
            Self::new(
                self.x.saturating_add(i32::from(column)),
                self.y,
                1,
                self.height,
            )
        })
    }
}

/// A size in cells.
///
/// This type is closed: it stays exhaustive and gains no field or variant
/// before a major release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// The width in cells.
    pub columns: u16,
    /// The height in rows.
    pub rows: u16,
}

impl Size {
    /// A size of `columns` by `rows` cells.
    pub const fn new(columns: u16, rows: u16) -> Self {
        Self { columns, rows }
    }

    /// The number of cells, or `None` when it exceeds 1,048,576.
    pub fn cell_count(self) -> Option<usize> {
        let count = usize::from(self.columns) * usize::from(self.rows);
        (count <= 1_048_576).then_some(count)
    }
}
