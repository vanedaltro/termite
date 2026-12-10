//! Splitting a rectangle into rows or columns by constraints.

use crate::Rect;

/// How much space one segment of a [`Layout`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Constraint {
    /// Exactly this many cells, shrinking only when the area is too small.
    Length(u16),
    /// At least this many cells; grows into free space when no segment
    /// is a [`Constraint::Fill`].
    Min(u16),
    /// At most this many cells; grows up to the limit into space left over
    /// after fills and minimums.
    Max(u16),
    /// This percentage of the available space (after margins and spacing).
    Percentage(u16),
    /// This fraction of the available space.
    Ratio(u32, u32),
    /// A share of the free space proportional to the weight.
    Fill(u16),
}

/// Where segments go when they do not use all of the space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Flex {
    /// Pack segments at the start; free space is left at the end.
    #[default]
    Start,
    /// Pack segments at the end.
    End,
    /// Center the packed segments.
    Center,
    /// Free space only between segments, none at the edges.
    SpaceBetween,
    /// Equal space around each segment, half as much at the edges.
    SpaceAround,
    /// Equal space between segments and at both edges.
    SpaceEvenly,
    /// The last segment grows to fill the free space.
    Legacy,
}

/// The axis a [`Layout`] splits along.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Segments are columns, laid out left to right.
    Horizontal,
    /// Segments are rows, laid out top to bottom.
    #[default]
    Vertical,
}

/// Empty space kept inside an area's edges.
///
/// This type is closed: it stays exhaustive and gains no field or variant
/// before a major release.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Margin {
    /// Cells kept inside the left and right edges.
    pub horizontal: u16,
    /// Rows kept inside the top and bottom edges.
    pub vertical: u16,
}

impl Margin {
    /// A margin of `horizontal` cells on the left and right and `vertical` rows on the top and bottom.
    pub const fn new(horizontal: u16, vertical: u16) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }
}

/// Splits a rectangle into non-overlapping rows or columns.
///
/// Sizes are resolved in integer cells with a fixed order, so the same
/// constraints and area always give the same rectangles:
///
/// 1. Margins are removed and `spacing` is reserved between segments.
/// 2. `Length`, `Percentage` and `Ratio` take their size and `Min` its
///    minimum; `Max` and `Fill` start empty. Percentages and ratios are
///    taken of the space left after margins and spacing.
/// 3. When those sizes overflow, `Percentage`, `Ratio` and `Length`
///    segments shrink first, in proportion to their size; `Min` segments
///    shrink only after them.
/// 4. Free space goes to `Fill` segments by weight. With no fill it is
///    shared by `Min` segments, then by `Max` segments up to their limits.
/// 5. Space still free is placed by [`Flex`].
///
/// Proportional shares are rounded with the largest-remainder method
/// (ties go to the earlier segment), so they always add up exactly.
///
/// ```
/// use termite::{Rect, immediate::{Constraint, Layout}};
///
/// let [header, body, footer] = Layout::vertical([
///     Constraint::Length(1),
///     Constraint::Fill(1),
///     Constraint::Length(1),
/// ])
/// .areas(Rect::new(0, 0, 40, 10));
/// assert_eq!(body, Rect::new(0, 1, 40, 8));
/// # let _ = (header, footer);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Layout {
    direction: Direction,
    constraints: Vec<Constraint>,
    margin: Margin,
    spacing: u16,
    flex: Flex,
}

impl Layout {
    /// A layout along `direction` with `constraints`, no margin, no spacing and the default flex.
    pub fn new(direction: Direction, constraints: impl IntoIterator<Item = Constraint>) -> Self {
        Self {
            direction,
            constraints: constraints.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Rows, top to bottom.
    pub fn vertical(constraints: impl IntoIterator<Item = Constraint>) -> Self {
        Self::new(Direction::Vertical, constraints)
    }

    /// Columns, left to right.
    pub fn horizontal(constraints: impl IntoIterator<Item = Constraint>) -> Self {
        Self::new(Direction::Horizontal, constraints)
    }

    /// Set the direction.
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Replace the constraints.
    pub fn constraints(mut self, constraints: impl IntoIterator<Item = Constraint>) -> Self {
        self.constraints = constraints.into_iter().collect();
        self
    }

    /// The same margin on all four sides.
    pub fn margin(mut self, margin: u16) -> Self {
        self.margin = Margin::new(margin, margin);
        self
    }

    /// Cells kept inside the left and right edges.
    pub fn horizontal_margin(mut self, margin: u16) -> Self {
        self.margin.horizontal = margin;
        self
    }

    /// Rows kept inside the top and bottom edges.
    pub fn vertical_margin(mut self, margin: u16) -> Self {
        self.margin.vertical = margin;
        self
    }

    /// Empty cells between neighbouring segments.
    pub fn spacing(mut self, spacing: u16) -> Self {
        self.spacing = spacing;
        self
    }

    /// Set where leftover space goes.
    pub fn flex(mut self, flex: Flex) -> Self {
        self.flex = flex;
        self
    }

    /// The rectangles for `area`, one per constraint.
    pub fn split(&self, area: Rect) -> Vec<Rect> {
        let inner = area.inner(self.margin.horizontal, self.margin.vertical);
        let (start, length) = match self.direction {
            Direction::Horizontal => (inner.x, inner.width),
            Direction::Vertical => (inner.y, inner.height),
        };
        let segments = solve(&self.constraints, length, self.spacing, self.flex);
        segments
            .into_iter()
            .map(|(offset, size)| {
                let position = start.saturating_add(i32::from(offset));
                match self.direction {
                    Direction::Horizontal => Rect::new(position, inner.y, size, inner.height),
                    Direction::Vertical => Rect::new(inner.x, position, inner.width, size),
                }
            })
            .collect()
    }

    /// [`Layout::split`] into a fixed number of rectangles.
    ///
    /// # Panics
    ///
    /// When the layout does not have exactly `N` constraints.
    pub fn areas<const N: usize>(&self, area: Rect) -> [Rect; N] {
        self.split(area)
            .try_into()
            .unwrap_or_else(|areas: Vec<Rect>| {
                panic!(
                    "layout has {} constraints but {N} areas were requested",
                    areas.len()
                )
            })
    }
}

/// Distribute `total` among `weights` exactly, by the largest remainder.
fn distribute(total: u32, weights: &[u64]) -> Vec<u32> {
    let sum: u64 = weights.iter().sum();
    if sum == 0 || weights.is_empty() {
        return vec![0; weights.len()];
    }
    let mut shares: Vec<u32> = weights
        .iter()
        .map(|&weight| (u64::from(total) * weight / sum) as u32)
        .collect();
    let mut remainders: Vec<(u64, usize)> = weights
        .iter()
        .enumerate()
        .map(|(index, &weight)| (u64::from(total) * weight % sum, index))
        .collect();
    // Largest remainder first; ties go to the earlier segment.
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let given: u32 = shares.iter().sum();
    for &(_, index) in remainders.iter().take((total - given) as usize) {
        shares[index] += 1;
    }
    shares
}

/// Remove `amount` from the selected sizes in proportion to their size.
fn shrink(sizes: &mut [u32], selected: &[bool], amount: u32) -> u32 {
    let weights: Vec<u64> = sizes
        .iter()
        .zip(selected)
        .map(|(&size, &on)| if on { u64::from(size) } else { 0 })
        .collect();
    let available: u64 = weights.iter().sum();
    let amount = amount.min(available as u32);
    for (size, cut) in sizes.iter_mut().zip(distribute(amount, &weights)) {
        *size -= cut;
    }
    amount
}

/// Resolve each constraint to an (offset, size) pair along one axis.
fn solve(constraints: &[Constraint], length: u16, spacing: u16, flex: Flex) -> Vec<(u16, u16)> {
    let count = constraints.len();
    if count == 0 {
        return Vec::new();
    }
    let gaps = u32::from(spacing) * (count as u32 - 1);
    let available = u32::from(length).saturating_sub(gaps);
    let spacing = if gaps > u32::from(length) {
        // Not even the spacing fits: drop it rather than overflow.
        0
    } else {
        u32::from(spacing)
    };
    let available = if spacing == 0 {
        u32::from(length)
    } else {
        available
    };
    let mut sizes: Vec<u32> = constraints
        .iter()
        .map(|constraint| match *constraint {
            Constraint::Length(length) => u32::from(length),
            Constraint::Min(minimum) => u32::from(minimum),
            Constraint::Max(_) | Constraint::Fill(_) => 0,
            Constraint::Percentage(percent) => available * u32::from(percent.min(100)) / 100,
            Constraint::Ratio(_, 0) => 0,
            Constraint::Ratio(numerator, denominator) => {
                (u64::from(available) * u64::from(numerator.min(denominator))
                    / u64::from(denominator)) as u32
            }
        })
        .collect();

    let used: u32 = sizes.iter().sum();
    if used > available {
        let mut excess = used - available;
        let fixed: Vec<bool> = constraints
            .iter()
            .map(|constraint| {
                matches!(
                    constraint,
                    Constraint::Length(_) | Constraint::Percentage(_) | Constraint::Ratio(..)
                )
            })
            .collect();
        excess -= shrink(&mut sizes, &fixed, excess);
        let minimums: Vec<bool> = constraints
            .iter()
            .map(|constraint| matches!(constraint, Constraint::Min(_)))
            .collect();
        shrink(&mut sizes, &minimums, excess);
    }

    let mut free = available.saturating_sub(sizes.iter().sum());
    let fills: Vec<u64> = constraints
        .iter()
        .map(|constraint| match *constraint {
            Constraint::Fill(weight) => u64::from(weight),
            _ => 0,
        })
        .collect();
    let has_fill = constraints
        .iter()
        .any(|constraint| matches!(constraint, Constraint::Fill(_)));
    if has_fill && free > 0 {
        // Fill(0) segments only share space when every fill has weight zero.
        let weights: Vec<u64> = if fills.iter().all(|&weight| weight == 0) {
            constraints
                .iter()
                .map(|constraint| u64::from(matches!(constraint, Constraint::Fill(_))))
                .collect()
        } else {
            fills
        };
        for (size, share) in sizes.iter_mut().zip(distribute(free, &weights)) {
            *size += share;
        }
        free = 0;
    }
    if free > 0 {
        let minimums: Vec<u64> = constraints
            .iter()
            .map(|constraint| u64::from(matches!(constraint, Constraint::Min(_))))
            .collect();
        if minimums.contains(&1) {
            for (size, share) in sizes.iter_mut().zip(distribute(free, &minimums)) {
                *size += share;
            }
            free = 0;
        }
    }
    // Max segments grow equally, each up to its limit, until space runs out.
    while free > 0 {
        let open: Vec<usize> = constraints
            .iter()
            .enumerate()
            .filter(|&(index, constraint)| {
                matches!(constraint, Constraint::Max(limit) if sizes[index] < u32::from(*limit))
            })
            .map(|(index, _)| index)
            .collect();
        if open.is_empty() {
            break;
        }
        let weights: Vec<u64> = (0..count)
            .map(|index| u64::from(open.contains(&index)))
            .collect();
        let shares = distribute(free, &weights);
        for &index in &open {
            let Constraint::Max(limit) = constraints[index] else {
                unreachable!("open segments are Max constraints")
            };
            let grant = shares[index].min(u32::from(limit) - sizes[index]);
            sizes[index] += grant;
            free -= grant;
        }
    }

    // Place the segments, spending the free space as flex says.
    let mut before = 0u32;
    let mut between = vec![spacing; count - 1];
    match flex {
        Flex::Start => {}
        Flex::End => before = free,
        Flex::Center => before = free / 2,
        Flex::Legacy => {
            if let Some(last) = sizes.last_mut() {
                *last += free;
            }
        }
        Flex::SpaceBetween => {
            if count > 1 {
                let weights = vec![1u64; count - 1];
                for (gap, share) in between.iter_mut().zip(distribute(free, &weights)) {
                    *gap += share;
                }
            } else {
                before = free / 2;
            }
        }
        Flex::SpaceEvenly => {
            let shares = distribute(free, &vec![1u64; count + 1]);
            before = shares[0];
            for (gap, share) in between.iter_mut().zip(&shares[1..count]) {
                *gap += share;
            }
        }
        Flex::SpaceAround => {
            // Edges get one part, each gap two.
            let mut weights = vec![2u64; count + 1];
            weights[0] = 1;
            weights[count] = 1;
            let shares = distribute(free, &weights);
            before = shares[0];
            for (gap, share) in between.iter_mut().zip(&shares[1..count]) {
                *gap += share;
            }
        }
    }
    let mut offset = before;
    let mut segments = Vec::with_capacity(count);
    for (index, &size) in sizes.iter().enumerate() {
        let start = offset.min(u32::from(length));
        let size = size.min(u32::from(length) - start);
        segments.push((start as u16, size as u16));
        offset = start + size + between.get(index).copied().unwrap_or(0);
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;
    use Constraint::*;

    fn widths(constraints: &[Constraint], length: u16) -> Vec<u16> {
        Layout::horizontal(constraints.iter().copied())
            .split(Rect::new(0, 0, length, 1))
            .iter()
            .map(|area| area.width)
            .collect()
    }

    fn spans(layout: Layout, length: u16) -> Vec<(i32, u16)> {
        layout
            .split(Rect::new(0, 0, length, 1))
            .iter()
            .map(|area| (area.x, area.width))
            .collect()
    }

    #[test]
    fn fixed_constraints_take_their_size_and_leave_the_rest() {
        assert_eq!(widths(&[Length(3), Length(4)], 10), [3, 4]);
        assert_eq!(widths(&[Percentage(50), Percentage(25)], 10), [5, 2]);
        assert_eq!(widths(&[Ratio(1, 3), Ratio(2, 3)], 10), [3, 6]);
        assert_eq!(widths(&[Ratio(1, 0)], 10), [0]);
        assert_eq!(widths(&[Percentage(250)], 10), [10]);
    }

    #[test]
    fn fills_share_free_space_by_weight_with_exact_rounding() {
        assert_eq!(widths(&[Fill(1), Fill(1), Fill(1)], 10), [4, 3, 3]);
        assert_eq!(widths(&[Fill(1), Fill(2)], 10), [3, 7]);
        assert_eq!(widths(&[Length(4), Fill(1)], 10), [4, 6]);
        assert_eq!(widths(&[Fill(0), Fill(0)], 5), [3, 2]);
        assert_eq!(widths(&[Fill(0), Fill(1)], 5), [0, 5]);
        // A fill takes the space before Min segments grow.
        assert_eq!(widths(&[Min(2), Fill(1)], 10), [2, 8]);
    }

    #[test]
    fn min_and_max_grow_in_order_without_a_fill() {
        assert_eq!(widths(&[Min(2), Length(3)], 10), [7, 3]);
        assert_eq!(widths(&[Min(2), Min(2)], 9), [5, 4]);
        assert_eq!(widths(&[Max(4), Length(2)], 10), [4, 2]);
        assert_eq!(widths(&[Max(4), Max(10)], 10), [4, 6]);
        assert_eq!(widths(&[Max(3), Min(1)], 10), [0, 10]);
    }

    #[test]
    fn overflow_shrinks_fixed_segments_before_minimums() {
        assert_eq!(widths(&[Length(8), Length(8)], 10), [5, 5]);
        assert_eq!(widths(&[Length(6), Min(6)], 10), [4, 6]);
        assert_eq!(widths(&[Length(2), Min(6), Min(6)], 8), [0, 4, 4]);
        assert_eq!(widths(&[Length(5)], 0), [0]);
        assert_eq!(widths(&[], 10), Vec::<u16>::new());
        // Sizes always add up to at most the area.
        for length in 0..30 {
            let total: u16 = widths(&[Length(7), Percentage(40), Min(3), Fill(2)], length)
                .iter()
                .sum();
            assert!(total <= length, "{length}");
        }
    }

    #[test]
    fn flex_places_free_space() {
        let layout = || Layout::horizontal([Length(2), Length(2)]);
        assert_eq!(spans(layout(), 10), [(0, 2), (2, 2)]);
        assert_eq!(spans(layout().flex(Flex::End), 10), [(6, 2), (8, 2)]);
        assert_eq!(spans(layout().flex(Flex::Center), 10), [(3, 2), (5, 2)]);
        assert_eq!(
            spans(layout().flex(Flex::SpaceBetween), 10),
            [(0, 2), (8, 2)]
        );
        assert_eq!(
            spans(layout().flex(Flex::SpaceEvenly), 10),
            [(2, 2), (6, 2)]
        );
        assert_eq!(
            spans(layout().flex(Flex::SpaceAround), 10),
            [(2, 2), (7, 2)]
        );
        assert_eq!(spans(layout().flex(Flex::Legacy), 10), [(0, 2), (2, 8)]);
        assert_eq!(
            spans(Layout::horizontal([Length(2)]).flex(Flex::SpaceBetween), 10),
            [(4, 2)]
        );
    }

    #[test]
    fn margins_and_spacing_reduce_the_available_space() {
        let layout = Layout::horizontal([Fill(1), Fill(1)]).spacing(2);
        assert_eq!(spans(layout, 10), [(0, 4), (6, 4)]);
        let layout = Layout::horizontal([Percentage(50), Percentage(50)]).spacing(2);
        assert_eq!(spans(layout, 10), [(0, 4), (6, 4)]);
        // Spacing that cannot fit is dropped.
        let layout = Layout::horizontal([Fill(1), Fill(1), Fill(1)]).spacing(4);
        assert_eq!(spans(layout, 3), [(0, 1), (1, 1), (2, 1)]);
        let [area] = Layout::vertical([Fill(1)])
            .margin(1)
            .areas(Rect::new(5, 5, 10, 6));
        assert_eq!(area, Rect::new(6, 6, 8, 4));
        let [area] = Layout::vertical([Fill(1)])
            .horizontal_margin(2)
            .vertical_margin(0)
            .areas(Rect::new(0, 0, 3, 2));
        assert_eq!(area, Rect::new(1, 0, 0, 2));
    }

    #[test]
    fn vertical_layouts_split_rows_at_the_area_origin() {
        let rows = Layout::vertical([Length(1), Fill(1), Length(1)]).split(Rect::new(3, 2, 7, 5));
        assert_eq!(
            rows,
            [
                Rect::new(3, 2, 7, 1),
                Rect::new(3, 3, 7, 3),
                Rect::new(3, 6, 7, 1)
            ]
        );
    }

    #[test]
    #[should_panic(expected = "layout has 2 constraints but 3 areas were requested")]
    fn areas_require_one_constraint_per_area() {
        let _: [Rect; 3] = Layout::vertical([Length(1), Length(1)]).areas(Rect::new(0, 0, 1, 1));
    }
}
