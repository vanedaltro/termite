use crate::{Key, Node, Size, Style};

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

    pub(crate) fn right(self) -> i32 {
        self.x.saturating_add(i32::from(self.width))
    }
    pub(crate) fn bottom(self) -> i32 {
        self.y.saturating_add(i32::from(self.height))
    }
    pub(crate) fn empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Cells(u16),
    Fraction(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    pub columns: Vec<Track>,
    pub rows: Vec<Track>,
    pub column_gap: u16,
    pub row_gap: u16,
    pub children: Vec<GridItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridItem {
    pub column: u16,
    pub row: u16,
    pub column_span: u16,
    pub row_span: u16,
    pub node: Node,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dock {
    pub edge: Edge,
    pub length: u16,
    pub node: Node,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub x: i16,
    pub y: i16,
    pub size: Size,
    pub node: Node,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawText {
    pub x: i16,
    pub y: i16,
    pub text: String,
    pub style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub key: Key,
    pub bounds: Rect,
    pub clip: Rect,
}

pub(crate) struct Tracks {
    entries: Vec<(u16, u16)>,
}

impl Tracks {
    pub(crate) fn new(tracks: &[Track], length: u16, gap: u16) -> Self {
        let gaps = tracks.len().saturating_sub(1);
        let total_gap = gaps
            .saturating_mul(usize::from(gap))
            .min(usize::from(length)) as u16;
        let room = length - total_gap;
        let mut remaining = room;
        let mut widths = Vec::with_capacity(tracks.len());
        let weight: u64 = tracks
            .iter()
            .map(|track| match track {
                Track::Cells(_) => 0,
                Track::Fraction(weight) => u64::from(*weight),
            })
            .sum();

        for track in tracks {
            let width = match track {
                Track::Cells(width) => (*width).min(remaining),
                Track::Fraction(_) => 0,
            };
            remaining -= width;
            widths.push(width);
        }

        if let Some(weight) = std::num::NonZeroU64::new(weight) {
            let mut leftover = remaining;
            for (track, width) in tracks.iter().zip(&mut widths) {
                if let Track::Fraction(value) = track {
                    *width = (u64::from(remaining) * u64::from(*value) / weight.get()) as u16;
                    leftover -= *width;
                }
            }
            for (track, width) in tracks.iter().zip(&mut widths) {
                if leftover == 0 {
                    break;
                }
                if matches!(track, Track::Fraction(value) if *value > 0) {
                    *width += 1;
                    leftover -= 1;
                }
            }
        }

        let mut offset: u16 = 0;
        let entries = widths
            .into_iter()
            .map(|width| {
                let entry = (offset, width);
                offset = offset.saturating_add(width).saturating_add(gap).min(length);
                entry
            })
            .collect();
        Self { entries }
    }

    pub(crate) fn span(&self, start: u16, span: u16) -> (i32, u16) {
        let start = usize::from(start);
        let count = usize::from(span);
        let (left, _) = self.entries[start];
        let (right, width) = self.entries[start + count - 1];
        (i32::from(left), right.saturating_add(width) - left)
    }
}

pub(crate) fn take_dock(area: &mut Rect, edge: Edge, length: u16) -> Rect {
    let previous = *area;
    match edge {
        Edge::Top | Edge::Bottom => {
            let height = length.min(area.height);
            area.height -= height;
            let mut dock = Rect { height, ..previous };
            if edge == Edge::Top {
                area.y += i32::from(height);
            } else {
                dock.y = area.bottom();
            }
            dock
        }
        Edge::Left | Edge::Right => {
            let width = length.min(area.width);
            area.width -= width;
            let mut dock = Rect { width, ..previous };
            if edge == Edge::Left {
                area.x += i32::from(width);
            } else {
                dock.x = area.right();
            }
            dock
        }
    }
}
