//! Item grids: rows and columns that arrange their children as a stylesheet
//! grid whose column count follows the container width.
//!
//! The column count is the largest count whose columns are at least the
//! minimum width, counting the stylesheet column gutter, and is never more
//! than the number of placed children or less than one. Children fill rows in
//! order, and the stylesheet column tracks (one fraction each by default)
//! share the width, so leftover cells are spread across the columns. Rows are
//! sized to their tallest member, which stretches the others unless stretching
//! is disabled. This follows Textual's `ItemGrid` with `min_column_width`.

use crate::{Node, ViewError, view::Kind};

/// Automatic grid columns for a row or column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemGrid {
    /// The narrowest permitted column. Must be at least one cell.
    pub min_column_width: u16,
    /// Stretch each child to the height of its row. Enabled by default.
    pub stretch_height: bool,
}

impl ItemGrid {
    /// Columns at least `min_column_width` cells wide, with children stretched to their row's height.
    pub fn new(min_column_width: u16) -> Self {
        Self {
            min_column_width,
            stretch_height: true,
        }
    }

    /// Keep each child's own height instead of stretching it to its row.
    pub fn stretch_height(mut self, stretch: bool) -> Self {
        self.stretch_height = stretch;
        self
    }

    /// The column count for `width` content cells, `gap` cells between
    /// columns and `children` placed children.
    pub(crate) fn columns(self, width: u16, gap: u16, children: usize) -> u16 {
        let gap = u32::from(gap);
        let fit = (u32::from(width) + gap) / (u32::from(self.min_column_width) + gap);
        let fit = fit.min(u32::try_from(children).unwrap_or(u32::MAX));
        u16::try_from(fit).unwrap_or(u16::MAX).max(1)
    }
}

impl Node {
    /// Arrange this row's or column's children in an item grid whose columns
    /// are at least `min_column_width` cells wide.
    pub fn item_grid(self, min_column_width: u16) -> Self {
        self.with_item_grid(ItemGrid::new(min_column_width))
    }

    /// Arrange this row's or column's children with `grid`.
    pub fn with_item_grid(mut self, grid: ItemGrid) -> Self {
        self.item_grid = Some(grid);
        self
    }

    pub(crate) fn validate_item_grid(&self) -> Result<(), ViewError> {
        match self.item_grid {
            Some(grid)
                if grid.min_column_width == 0
                    || !matches!(self.kind, Kind::Row(_) | Kind::Column(_)) =>
            {
                Err(ViewError::UnsupportedProperty(self.key))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ItemGrid;

    #[test]
    fn columns_follow_the_minimum_width() {
        let grid = ItemGrid::new(10);
        assert_eq!(grid.columns(25, 0, 5), 2);
        assert_eq!(grid.columns(30, 0, 5), 3);
        assert_eq!(grid.columns(52, 0, 5), 5);
        assert_eq!(grid.columns(80, 0, 5), 5);
        assert_eq!(grid.columns(9, 0, 5), 1);
        assert_eq!(grid.columns(0, 0, 0), 1);
        // A gutter is counted between columns only: 3 * 10 + 2 * 2 = 34.
        assert_eq!(grid.columns(34, 2, 5), 3);
        assert_eq!(grid.columns(33, 2, 5), 2);
        assert_eq!(ItemGrid::new(1).columns(u16::MAX, u16::MAX, usize::MAX), 1);
    }
}
