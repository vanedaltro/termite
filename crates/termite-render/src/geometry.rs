#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u16, height: u16) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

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

    pub fn right(self) -> i32 {
        self.x.saturating_add(i32::from(self.width))
    }
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(i32::from(self.height))
    }
    pub fn empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
}

impl Size {
    pub const fn new(columns: u16, rows: u16) -> Self {
        Self { columns, rows }
    }

    pub fn cell_count(self) -> Option<usize> {
        let count = usize::from(self.columns) * usize::from(self.rows);
        (count <= 1_048_576).then_some(count)
    }
}
