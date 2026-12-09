use crate::{Key, Node, Rect, Size, Style};

/// The size of a grid row or column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    /// A fixed number of cells.
    Cells(u16),
    /// A share of the remaining space, weighted against the other fractional tracks.
    Fraction(u16),
}

/// A grid of tracks with children placed on cells and spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    /// The column tracks, left to right.
    pub columns: Vec<Track>,
    /// The row tracks, top to bottom.
    pub rows: Vec<Track>,
    /// The gap between columns in cells.
    pub column_gap: u16,
    /// The gap between rows in cells.
    pub row_gap: u16,
    /// The children and their cells.
    pub children: Vec<GridItem>,
}

/// A child placed on a [`Grid`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridItem {
    /// The first column, from zero.
    pub column: u16,
    /// The first row, from zero.
    pub row: u16,
    /// The number of columns it spans; at least 1.
    pub column_span: u16,
    /// The number of rows it spans; at least 1.
    pub row_span: u16,
    /// The child.
    pub node: Node,
}

/// A side of a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// The top.
    Top,
    /// The right.
    Right,
    /// The bottom.
    Bottom,
    /// The left.
    Left,
}

/// A node docked to an edge of a [`Node::dock`] container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dock {
    /// The edge it is docked to.
    pub edge: Edge,
    /// Its size across that edge in cells: rows for top and bottom, columns for left and right.
    pub length: u16,
    /// The docked node.
    pub node: Node,
}

/// A node drawn over the base of a [`Node::layers`] container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// The column offset from the container's left edge.
    pub x: i16,
    /// The row offset from the container's top edge.
    pub y: i16,
    /// The layer's size.
    pub size: Size,
    /// The layer's node.
    pub node: Node,
}

/// A text command of a [`Node::canvas`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawText {
    /// The column offset from the canvas's left edge.
    pub x: i16,
    /// The row offset from the canvas's top edge.
    pub y: i16,
    /// The text.
    pub text: String,
    /// The text's style.
    pub style: Style,
}

/// Where a laid-out node landed in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// The node's key.
    pub key: Key,
    /// The node's bounds in cells.
    pub bounds: Rect,
    /// The visible part of the bounds after clipping by its ancestors.
    pub clip: Rect,
}

pub(crate) struct Tracks {
    entries: Vec<(u16, u16)>,
}

pub(crate) enum GridLength {
    Fixed(f64),
    Auto(u16),
    Fraction { weight: f64, minimum: u16 },
}

impl GridLength {
    pub(crate) fn needs_measurement(tracks: &[Self], available: Option<u16>) -> bool {
        // A bounded fractional span is sized by the remaining space on its axis.
        let has_fraction = tracks.iter().any(|track| track.weight() > 0.0);
        if has_fraction {
            available.is_none()
        } else {
            tracks.iter().any(|track| matches!(track, Self::Auto(_)))
        }
    }

    pub(crate) fn raise_minimum(&mut self, measured: u16) {
        if let Self::Auto(minimum) | Self::Fraction { minimum, .. } = self {
            *minimum = (*minimum).max(measured);
        }
    }

    fn weight(&self) -> f64 {
        match *self {
            Self::Fraction { weight, .. } => weight.max(0.0),
            _ => 0.0,
        }
    }

    fn fixed_cells(&self) -> f64 {
        match *self {
            Self::Fixed(cells) => cells,
            Self::Auto(cells) => f64::from(cells),
            Self::Fraction { .. } => 0.0,
        }
    }
}

pub(crate) struct GridSpanMeasurement {
    pub(crate) start: usize,
    pub(crate) count: usize,
    pub(crate) cells: u16,
}

impl GridSpanMeasurement {
    fn remaining(&self, tracks: &[GridLength], gap: u16) -> f64 {
        let fixed: f64 = tracks.iter().map(GridLength::fixed_cells).sum();
        let gutters = f64::from(gap) * (self.count - 1) as f64;
        (f64::from(self.cells) - fixed - gutters).max(0.0)
    }
}

fn measure_grid_spans(
    lengths: &mut [GridLength],
    spans: &mut [GridSpanMeasurement],
    gap: u16,
) -> f64 {
    // Resolve shorter spans first so larger spans can reuse their measured track sizes.
    spans.sort_by_key(|span| span.count);
    let mut fractional_spans = Vec::new();
    for span in spans {
        let tracks = &mut lengths[span.start..span.start + span.count];
        let weight: f64 = tracks.iter().map(GridLength::weight).sum();
        if weight > 0.0 {
            fractional_spans.push((span, weight));
            continue;
        }

        let extra = (span.remaining(tracks, gap) - 1e-9).ceil() as usize;
        let auto_count = tracks
            .iter()
            .filter(|track| matches!(track, GridLength::Auto(_)))
            .count();
        let autos = tracks.iter_mut().filter_map(|track| match track {
            GridLength::Auto(cells) => Some(cells),
            _ => None,
        });
        if extra > 0 && auto_count > 0 {
            let cells_per_track = extra / auto_count;
            let remainder = extra % auto_count;
            for (index, cells) in autos.enumerate() {
                *cells =
                    cells.saturating_add((cells_per_track + usize::from(index < remainder)) as u16);
            }
        }
    }

    fractional_spans
        .into_iter()
        .fold(0.0_f64, |unit, (span, weight)| {
            let tracks = &lengths[span.start..span.start + span.count];
            unit.max(span.remaining(tracks, gap) / weight)
        })
}

#[derive(Clone, Copy)]
pub(crate) enum FlowLimit {
    Fixed(f64),
    Fraction {
        weight: f64,
        insets: u16,
        content_box: bool,
    },
}

impl FlowLimit {
    pub(crate) fn at(self, unit: f64) -> f64 {
        match self {
            Self::Fixed(cells) => cells,
            Self::Fraction {
                weight,
                insets,
                content_box,
            } => {
                let cells = weight * unit;
                let insets = f64::from(insets);
                (if content_box {
                    cells + insets
                } else {
                    cells.max(insets)
                })
                .min(f64::from(u16::MAX))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FlowLength {
    Fixed(f64),
    Flexible {
        weight: f64,
        min: FlowLimit,
        max: FlowLimit,
        intrinsic_min: u16,
        extra: u16,
    },
}

impl FlowLength {
    fn at(self, unit: f64) -> f64 {
        match self {
            Self::Fixed(cells) => cells,
            Self::Flexible {
                weight,
                min,
                max,
                intrinsic_min,
                extra,
            } => (weight * unit + f64::from(extra))
                .max(f64::from(intrinsic_min))
                .max(min.at(unit))
                .min(max.at(unit)),
        }
    }
}

pub(crate) fn resolve_flow_lengths(lengths: &[FlowLength], available: u16) -> Vec<u16> {
    let total_at = |unit: f64| lengths.iter().map(|length| length.at(unit)).sum::<f64>();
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
    let mut offset = 0.0;
    let mut start = 0.0;
    lengths
        .iter()
        .map(|length| {
            offset += length.at(unit);
            let end = (offset + 1e-7).floor();
            let cells = (end - start) as u16;
            start = end;
            cells
        })
        .collect()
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

    pub(crate) fn stylesheet(
        lengths: &mut [GridLength],
        spans: &mut [GridSpanMeasurement],
        available: Option<u16>,
        gap: u16,
    ) -> Self {
        let gutters = f64::from(gap) * lengths.len().saturating_sub(1) as f64;
        let mut fixed = 0.0;
        let mut total_weight = 0.0;
        let mut minimum_unit = measure_grid_spans(lengths, spans, gap);
        for length in lengths.iter() {
            match *length {
                GridLength::Fraction { weight, minimum } if weight > 0.0 => {
                    total_weight += weight;
                    minimum_unit = minimum_unit.max(f64::from(minimum) / weight);
                }
                _ => fixed += length.fixed_cells(),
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
                    GridLength::Fraction { weight, .. } if weight > 0.0 => weight * unit,
                    _ => length.fixed_cells(),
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

#[derive(Clone)]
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
