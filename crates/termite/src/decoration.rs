/// Border glyph families shared by decorations that draw along widget edges.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LineKind {
    Ascii,
    Blank,
    Block,
    Dashed,
    Double,
    Heavy,
    HorizontalKey,
    Inner,
    Outer,
    Panel,
    Round,
    Solid,
    Tab,
    Tall,
    Thick,
    VerticalKey,
    Wide,
}

impl LineKind {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "ascii" => Self::Ascii,
            "blank" => Self::Blank,
            "block" => Self::Block,
            "dashed" => Self::Dashed,
            "double" => Self::Double,
            "heavy" => Self::Heavy,
            "hkey" => Self::HorizontalKey,
            "inner" => Self::Inner,
            "outer" => Self::Outer,
            "panel" => Self::Panel,
            "round" => Self::Round,
            "solid" => Self::Solid,
            "tall" => Self::Tall,
            "thick" => Self::Thick,
            "vkey" => Self::VerticalKey,
            "tab" => Self::Tab,
            "wide" => Self::Wide,
            _ => return None,
        })
    }

    pub(crate) fn uses_outer_background(self) -> bool {
        matches!(
            self,
            Self::Inner | Self::Block | Self::Panel | Self::Tall | Self::Tab | Self::Wide
        )
    }

    pub(crate) fn flips_caption(self, top: bool) -> bool {
        matches!(self, Self::Tab) || top && matches!(self, Self::Panel)
    }

    pub(crate) fn glyphs(self) -> EdgeGlyphs {
        let [
            top_left,
            top,
            top_right,
            left,
            right,
            bottom_left,
            bottom,
            bottom_right,
        ] = match self {
            Self::Ascii => ["+", "-", "+", "|", "|", "+", "-", "+"],
            Self::Blank => [" "; 8],
            Self::Block => ["▄", "▄", "▄", "█", "█", "▀", "▀", "▀"],
            Self::Dashed => ["┏", "╍", "┓", "╏", "╏", "┗", "╍", "┛"],
            Self::Double => ["╔", "═", "╗", "║", "║", "╚", "═", "╝"],
            Self::Heavy => ["┏", "━", "┓", "┃", "┃", "┗", "━", "┛"],
            Self::HorizontalKey => ["▔", "▔", "▔", " ", " ", "▁", "▁", "▁"],
            Self::Inner => ["▗", "▄", "▖", "▐", "▌", "▝", "▀", "▘"],
            Self::Outer => ["▛", "▀", "▜", "▌", "▐", "▙", "▄", "▟"],
            Self::Panel => ["▊", "█", "▎", "▊", "▎", "▊", "▁", "▎"],
            Self::Round => ["╭", "─", "╮", "│", "│", "╰", "─", "╯"],
            Self::Solid => ["┌", "─", "┐", "│", "│", "└", "─", "┘"],
            Self::Tall => ["▊", "▔", "▎", "▊", "▎", "▊", "▁", "▎"],
            Self::Thick => ["█", "▀", "█", "█", "█", "█", "▄", "█"],
            Self::VerticalKey => ["▏", " ", "▕", "▏", "▕", "▏", " ", "▕"],
            Self::Wide | Self::Tab => ["▁", "▁", "▁", "▎", "▊", "▔", "▔", "▔"],
        };
        use EdgeColorRole::{Current, Inner, InnerInk, Outer, OuterInk};
        let roles = match self {
            Self::Inner => [Outer; 8],
            Self::Block => [Outer, Outer, Outer, Inner, Inner, Outer, Outer, Outer],
            Self::Panel | Self::Tall => [
                OuterInk, Inner, Outer, OuterInk, Outer, OuterInk, Inner, Outer,
            ],
            Self::Wide | Self::Tab => [Outer, Outer, Outer, Inner, InnerInk, Outer, Outer, Outer],
            _ => [Current; 8],
        };
        let [
            top_left,
            top,
            top_right,
            left,
            right,
            bottom_left,
            bottom,
            bottom_right,
        ] = {
            let symbols = [
                top_left,
                top,
                top_right,
                left,
                right,
                bottom_left,
                bottom,
                bottom_right,
            ];
            std::array::from_fn(|index| EdgeGlyph {
                symbol: symbols[index],
                color: roles[index],
            })
        };
        EdgeGlyphs {
            top_left,
            top,
            top_right,
            left,
            right,
            bottom_left,
            bottom,
            bottom_right,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum EdgeColorRole {
    Current,
    Inner,
    Outer,
    OuterInk,
    InnerInk,
}

#[derive(Clone, Copy)]
pub(crate) struct EdgeGlyph {
    pub(crate) symbol: &'static str,
    pub(crate) color: EdgeColorRole,
}

pub(crate) struct EdgeGlyphs {
    pub(crate) top_left: EdgeGlyph,
    pub(crate) top: EdgeGlyph,
    pub(crate) top_right: EdgeGlyph,
    pub(crate) left: EdgeGlyph,
    pub(crate) right: EdgeGlyph,
    pub(crate) bottom_left: EdgeGlyph,
    pub(crate) bottom: EdgeGlyph,
    pub(crate) bottom_right: EdgeGlyph,
}

/// Space consumed by the top, right, bottom and left edges of a widget.
#[derive(Default, Clone, Copy)]
pub(crate) struct EdgeInsets {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

impl EdgeInsets {
    pub(crate) fn new([top, right, bottom, left]: [i32; 4]) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub(crate) fn from_edges([top, right, bottom, left]: [bool; 4]) -> Self {
        Self {
            top: top.into(),
            right: right.into(),
            bottom: bottom.into(),
            left: left.into(),
        }
    }

    pub(crate) fn content_width(self, width: u16) -> u16 {
        extent(i32::from(width) - self.left - self.right)
    }

    pub(crate) fn vertical(self) -> i32 {
        self.top + self.bottom
    }

    pub(crate) fn combined(self, other: Self) -> Self {
        Self::new([
            self.top + other.top,
            self.right + other.right,
            self.bottom + other.bottom,
            self.left + other.left,
        ])
    }

    pub(crate) fn content_bounds(self, outer: crate::Rect) -> crate::Rect {
        crate::Rect::new(
            outer
                .x
                .saturating_add(self.left.min(i32::from(outer.width))),
            outer
                .y
                .saturating_add(self.top.min(i32::from(outer.height))),
            self.content_width(outer.width),
            extent(i32::from(outer.height) - self.vertical()),
        )
    }
}

pub(crate) fn extent(cells: i32) -> u16 {
    cells.clamp(0, i32::from(u16::MAX)) as u16
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum KeylineWeight {
    Thin,
    Heavy,
    Double,
}

impl KeylineWeight {
    pub(crate) fn glyph(self, connections: u8) -> &'static str {
        let glyphs = match self {
            Self::Thin => [
                " ", "╵", "╶", "└", "╷", "│", "┌", "├", "╴", "┘", "─", "┴", "┐", "┤", "┬", "┼",
            ],
            Self::Heavy => [
                " ", "╹", "╺", "┗", "╻", "┃", "┏", "┣", "╸", "┛", "━", "┻", "┓", "┫", "┳", "╋",
            ],
            Self::Double => [
                " ", "║", "═", "╚", "║", "║", "╔", "╠", "═", "╝", "═", "╩", "╗", "╣", "╦", "╬",
            ],
        };
        glyphs[usize::from(connections)]
    }
}

/// Joins the single-cell outlines outside the displayed children of one container.
/// A rectangle difference grid keeps overlapping child areas out of the linework.
pub(crate) struct KeylineGrid {
    clip: crate::Rect,
    connections: Vec<u8>,
    coverage: Vec<i32>,
}

impl KeylineGrid {
    const NORTH: u8 = 1;
    const EAST: u8 = 2;
    const SOUTH: u8 = 4;
    const WEST: u8 = 8;

    pub(crate) fn new(clip: crate::Rect) -> Self {
        let width = usize::from(clip.width);
        let height = usize::from(clip.height);
        Self {
            clip,
            connections: vec![0; width * height],
            coverage: vec![0; (width + 1) * (height + 1)],
        }
    }

    pub(crate) fn add_child(&mut self, child: crate::Rect) {
        if child.empty() {
            return;
        }
        let covered = child.intersection(self.clip);
        if !covered.empty() {
            let col = |x| (x - self.clip.x) as usize;
            let row = |y| (y - self.clip.y) as usize * (usize::from(self.clip.width) + 1);
            let (left, right) = (col(covered.x), col(covered.right()));
            let (top, bottom) = (row(covered.y), row(covered.bottom()));
            self.coverage[top + left] += 1;
            self.coverage[top + right] -= 1;
            self.coverage[bottom + left] -= 1;
            self.coverage[bottom + right] += 1;
        }

        let (left, right) = (child.x.saturating_sub(1), child.right());
        let (top, bottom) = (child.y.saturating_sub(1), child.bottom());
        self.horizontal(left, right, top, Self::SOUTH);
        self.horizontal(left, right, bottom, Self::NORTH);
        self.vertical(left, top, bottom);
        self.vertical(right, top, bottom);
    }

    fn horizontal(&mut self, left: i32, right: i32, y: i32, corner: u8) {
        if y < self.clip.y || y >= self.clip.bottom() {
            return;
        }
        for x in left.max(self.clip.x)..right.saturating_add(1).min(self.clip.right()) {
            let directions = match x {
                x if x == left => Self::EAST | corner,
                x if x == right => Self::WEST | corner,
                _ => Self::EAST | Self::WEST,
            };
            self.join(x, y, directions);
        }
    }

    fn vertical(&mut self, x: i32, top: i32, bottom: i32) {
        if x < self.clip.x || x >= self.clip.right() {
            return;
        }
        for y in top.saturating_add(1).max(self.clip.y)..bottom.min(self.clip.bottom()) {
            self.join(x, y, Self::NORTH | Self::SOUTH);
        }
    }

    fn join(&mut self, x: i32, y: i32, directions: u8) {
        let column = (x - self.clip.x) as usize;
        let row = (y - self.clip.y) as usize;
        self.connections[row * usize::from(self.clip.width) + column] |= directions;
    }

    pub(crate) fn paint(
        mut self,
        weight: KeylineWeight,
        mut paint: impl FnMut(i32, i32, &'static str),
    ) {
        let width = usize::from(self.clip.width);
        let stride = width + 1;
        for (row, line) in self.connections.chunks_exact(width).enumerate() {
            let mut horizontal = 0;
            for (column, &directions) in line.iter().enumerate() {
                let index = row * stride + column;
                horizontal += self.coverage[index];
                let above = index
                    .checked_sub(stride)
                    .map_or(0, |index| self.coverage[index]);
                self.coverage[index] = horizontal + above;
                if directions != 0 && self.coverage[index] == 0 {
                    paint(
                        self.clip.x + column as i32,
                        self.clip.y + row as i32,
                        weight.glyph(directions),
                    );
                }
            }
        }
    }
}
