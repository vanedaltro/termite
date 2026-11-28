use crate::{Key, Node, Rect, Size, Style};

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

pub(crate) enum GridLength {
    Fixed(f64),
    Fraction { weight: f64, minimum: u16 },
}

#[derive(Clone, Copy)]
pub(crate) enum FlowLength {
    Fixed(u16),
    Flexible {
        weight: f64,
        min: u16,
        max: u16,
        extra: u16,
    },
}

pub(crate) fn resolve_flow_lengths(lengths: &[FlowLength], available: u16) -> Vec<u16> {
    // Compare totals before rounding so fractional remainders can follow authored order.
    let total_at = |unit: f64| {
        lengths
            .iter()
            .map(|length| match *length {
                FlowLength::Fixed(cells) => f64::from(cells),
                FlowLength::Flexible {
                    weight,
                    min,
                    max,
                    extra,
                } => (weight * unit + f64::from(extra))
                    .max(f64::from(min))
                    .min(f64::from(max)),
            })
            .sum::<f64>()
    };
    let goal = f64::from(available);
    let unit = if total_at(0.0) >= goal {
        0.0
    } else if total_at(f64::MAX) <= goal {
        f64::MAX
    } else {
        let mut high = 1.0;
        while high < f64::MAX / 2.0 && total_at(high) < goal {
            high *= 2.0;
        }
        let mut low = 0.0;
        for _ in 0..52 {
            let mid = low + (high - low) / 2.0;
            if total_at(mid) < goal {
                low = mid;
            } else {
                high = mid;
            }
        }
        high
    };
    let mut spare = usize::from(available);
    let mut rounded: Vec<_> = lengths
        .iter()
        .map(|length| {
            let result = match *length {
                FlowLength::Fixed(cells) => (cells, false),
                FlowLength::Flexible {
                    weight,
                    min,
                    max,
                    extra,
                } => {
                    let exact = (weight * unit + f64::from(extra))
                        .max(f64::from(min))
                        .min(f64::from(max));
                    let cells = (exact + 1e-7).floor() as u16;
                    (cells, exact > f64::from(cells) + 1e-7)
                }
            };
            spare = spare.saturating_sub(usize::from(result.0));
            result
        })
        .collect();
    for (cells, fractional) in &mut rounded {
        if spare == 0 {
            break;
        }
        if *fractional {
            *cells += 1;
            spare -= 1;
        }
    }
    rounded.into_iter().map(|(cells, _)| cells).collect()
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

    pub(crate) fn stylesheet(lengths: &[GridLength], available: Option<u16>, gap: u16) -> Self {
        let gutters = f64::from(gap) * lengths.len().saturating_sub(1) as f64;
        let mut fixed = 0.0;
        let mut total_weight = 0.0;
        let mut minimum_unit: f64 = 0.0;
        for length in lengths {
            match *length {
                GridLength::Fixed(cells) => fixed += cells,
                GridLength::Fraction { weight, minimum } if weight > 0.0 => {
                    total_weight += weight;
                    minimum_unit = minimum_unit.max(f64::from(minimum) / weight);
                }
                GridLength::Fraction { .. } => {}
            }
        }
        let unit = match available {
            Some(available) if total_weight > 0.0 => {
                (f64::from(available) - gutters - fixed).max(0.0) / total_weight
            }
            Some(_) => 0.0,
            None => minimum_unit,
        };
        let mut offset = 0.0;
        let entries = lengths
            .iter()
            .map(|length| {
                let cells = match *length {
                    GridLength::Fixed(cells) => cells,
                    GridLength::Fraction { weight, .. } if weight > 0.0 => weight * unit,
                    GridLength::Fraction { .. } => 0.0,
                };
                let start = (offset + 1e-9_f64).floor() as u16;
                offset += cells;
                let end = (offset + 1e-9_f64).floor() as u16;
                offset += f64::from(gap);
                (start, end.saturating_sub(start))
            })
            .collect();
        Self { entries }
    }

    pub(crate) fn extent(&self) -> u16 {
        self.entries
            .last()
            .map_or(0, |&(offset, length)| offset.saturating_add(length))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GridSlot {
    pub(crate) column: u16,
    pub(crate) row: u16,
    pub(crate) columns: u16,
    pub(crate) rows: u16,
}

pub(crate) struct GridCursor {
    column: u16,
    row: u16,
    columns: u16,
    rows: u16,
    active_spans: Vec<GridSlot>,
}

impl GridCursor {
    pub(crate) fn new(columns: u16, rows: u16) -> Self {
        Self {
            column: 0,
            row: 0,
            columns,
            rows: if rows == 0 { u16::MAX } else { rows },
            active_spans: Vec::new(),
        }
    }

    pub(crate) fn place(&mut self, [columns, rows]: [u16; 2]) -> Option<GridSlot> {
        while self.row < self.rows {
            if self.column == self.columns {
                self.column = 0;
                self.row += 1;
                self.active_spans
                    .retain(|slot| slot.row + slot.rows > self.row);
                continue;
            }
            let columns = columns.min(self.columns - self.column);
            let end = self.column + columns;
            if let Some(blocked) = self
                .active_spans
                .iter()
                .filter(|slot| slot.column < end && slot.column + slot.columns > self.column)
                .map(|slot| slot.column + slot.columns)
                .max()
            {
                self.column = blocked;
                continue;
            }
            let slot = GridSlot {
                column: self.column,
                row: self.row,
                columns,
                rows: rows.min(self.rows - self.row),
            };
            self.column = end;
            if slot.rows > 1 {
                self.active_spans.push(slot);
            }
            return Some(slot);
        }
        None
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
