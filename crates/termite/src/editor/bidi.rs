//! Visual order for fields and editors with bidirectional text.
//!
//! The value, the cursor, the selection and undo stay logical. While the
//! active bidi context ([`termite_render::bidi::active_bidi`]) affects the
//! value, each display row is painted in visual order and the caret, pointer
//! hits and Left/Right work on visual cells:
//!
//! - A row holds its clusters in visual order and one end-of-row cell, the
//!   caret cell after the last cluster. In a left-to-right paragraph that
//!   cell follows the clusters on the right; in a right-to-left paragraph it
//!   precedes them on the left, and the row is padded so that its clusters
//!   end at the right edge of the editor.
//! - The caret at a logical offset is drawn on the cell of the cluster that
//!   starts there, or on the end-of-row cell at the end of the row, so every
//!   offset of a row has exactly one cell (a terminal has one caret cell).
//! - Left and Right move to the caret cell on the left or right on lines
//!   with right-to-left text, unless the editor's `caret_movement` is
//!   logical; at the edge of a row they step logically to the adjacent line.
//! - A pointer hit lands on the offset whose caret cell is nearest.
//!
//! Masked fields, template fields and documents with literal tabs keep
//! logical order.

use std::ops::Range;

use termite_render::bidi::{Bidi, BidiText, active_bidi, mirror_cluster, needs_bidi};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::{
    EditMode, Editor, EditorCaret, EditorLayout, EditorPaint, EditorRow, EditorStyles,
    EditorViewport, KeySymbol, clipped, editor_display_glyph, editor_surface_text, line_bounds,
    next_boundary, previous_boundary, push_editor_row,
};
use crate::{
    AttributedRichText, AttributedTextSpan, CaretMovement, TextSpan, parts::PartStyle,
    syntax_profile::SyntaxPaint,
};

/// The bidi context the editor paints and moves in, when it changes
/// anything for this editor.
fn active(editor: &Editor) -> Option<Bidi> {
    let bidi = active_bidi();
    if editor.mask.is_some()
        || editor.template.is_some()
        || (editor.mode == EditMode::Document && editor.value().contains('\t'))
    {
        return None;
    }
    let value = editor.value();
    (bidi.affects(value) || (value.is_empty() && bidi.affects(&editor.placeholder))).then_some(bidi)
}

/// One caret position of a row: its cell and the logical offset.
#[derive(Debug, Clone, Copy)]
struct Slot {
    column: usize,
    width: usize,
    offset: usize,
}

/// One display row in visual order.
struct VisualRow {
    /// Byte ranges of the clusters in logical order, with cell widths and
    /// whether each lies in a right-to-left run.
    clusters: Vec<(Range<usize>, usize, bool)>,
    /// Logical cluster indices from left to right.
    order: Vec<usize>,
    rtl: bool,
    /// Blank cells before the end-of-row cell of a right-to-left row.
    pad: usize,
    end: usize,
}

impl VisualRow {
    fn new(
        text: &str,
        resolved: &BidiText<'_>,
        range: Range<usize>,
        block: usize,
        width: impl Fn(&str) -> usize,
    ) -> Self {
        let clusters: Vec<(Range<usize>, usize)> = text[range.clone()]
            .grapheme_indices(true)
            .map(|(offset, cluster)| {
                let start = range.start + offset;
                (start..start + cluster.len(), width(cluster))
            })
            .collect();
        let ranges: Vec<_> = clusters.iter().map(|(range, _)| range.clone()).collect();
        let line = resolved.line(&ranges);
        let rtl = resolved.is_rtl(range.start);
        let cells: usize = clusters.iter().map(|(_, width)| width).sum();
        Self {
            clusters: clusters
                .into_iter()
                .enumerate()
                .map(|(index, (range, width))| (range, width, line.is_rtl(index)))
                .collect(),
            order: line.order().to_vec(),
            rtl,
            pad: if rtl {
                block.saturating_sub(cells + 1)
            } else {
                0
            },
            end: range.end,
        }
    }

    /// Caret slots from left to right.
    fn slots(&self) -> Vec<Slot> {
        let mut slots = Vec::with_capacity(self.clusters.len() + 1);
        let end = |column| Slot {
            column,
            width: 1,
            offset: self.end,
        };
        let mut column = self.pad;
        if self.rtl {
            slots.push(end(column));
            column += 1;
        }
        for &index in &self.order {
            let (range, width, _) = &self.clusters[index];
            slots.push(Slot {
                column,
                width: *width,
                offset: range.start,
            });
            column += width;
        }
        if !self.rtl {
            slots.push(end(column));
        }
        slots
    }

    fn slot_at(&self, offset: usize) -> Slot {
        let slots = self.slots();
        slots
            .iter()
            .find(|slot| slot.offset == offset)
            .or_else(|| slots.iter().find(|slot| slot.offset == self.end))
            .copied()
            .unwrap_or(Slot {
                column: 0,
                width: 1,
                offset,
            })
    }

    /// The offset whose caret cell is nearest to `column`.
    fn hit(&self, column: usize) -> usize {
        self.slots()
            .into_iter()
            .min_by_key(|slot| {
                if column < slot.column {
                    slot.column - column
                } else {
                    column.saturating_sub(slot.column + slot.width.max(1) - 1)
                }
            })
            .map_or(self.end, |slot| slot.offset)
    }
}

/// The widest unwrapped line, or the placeholder of an empty editor.
fn content_width(editor: &Editor) -> usize {
    if editor.value().is_empty() {
        return editor.display_columns(&editor_surface_text(&editor.placeholder));
    }
    editor
        .value()
        .split('\n')
        .map(|line| editor.display_columns(line))
        .max()
        .unwrap_or(0)
}

/// The cells after the gutter that unwrapped rows span: the widest line and
/// its caret cell, or the editor's width when that is wider and known.
fn unwrapped_block(editor: &Editor, columns: u16) -> usize {
    let columns = if columns == u16::MAX {
        0
    } else {
        usize::from(columns)
    };
    (content_width(editor) + 1).max(columns.saturating_sub(editor.unwrapped_gutter()))
}

fn glyph_cells(editor: &Editor) -> impl Fn(&str) -> usize + '_ {
    |cluster| editor.glyph_width(cluster, 0)
}

/// The placeholder row of an empty editor in a right-to-left paragraph.
fn placeholder_row(editor: &Editor, bidi: Bidi, columns: u16) -> Option<(VisualRow, String)> {
    let placeholder = editor_surface_text(&editor.placeholder).into_owned();
    let resolved = BidiText::new(&placeholder, bidi);
    if !resolved.is_rtl(0) {
        return None;
    }
    let block = unwrapped_block(editor, columns);
    let row = VisualRow::new(
        &placeholder,
        &resolved,
        0..placeholder.len(),
        block,
        glyph_cells(editor),
    );
    Some((row, placeholder))
}

impl Editor {
    /// [`Editor::caret_cells`] for an editor `columns` wide, which places
    /// the caret of a right-to-left row against the right edge.
    pub(crate) fn caret_cells_in(&self, columns: u16) -> (u16, u16, u16) {
        caret_cells(self, columns).unwrap_or_else(|| self.caret_cells())
    }

    /// [`Editor::hit_unwrapped`] for an editor `columns` wide.
    pub(crate) fn hit_unwrapped_in(&self, row: usize, column: usize, columns: u16) -> usize {
        hit_unwrapped(self, row, column, columns).unwrap_or_else(|| self.hit_unwrapped(row, column))
    }
}

fn clamp(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

/// The visual caret cell of an unwrapped editor, when bidi applies.
pub(super) fn caret_cells(editor: &Editor, columns: u16) -> Option<(u16, u16, u16)> {
    let bidi = active(editor)?;
    let value = editor.value();
    if value.is_empty() {
        let (row, _) = placeholder_row(editor, bidi, columns)?;
        let slot = row.slot_at(row.end);
        return Some((clamp(editor.unwrapped_gutter() + slot.column), 0, 1));
    }
    let resolved = BidiText::new(value, bidi);
    let cursor = editor.cursor();
    let (start, end) = line_bounds(value, cursor);
    let line = value[..cursor]
        .bytes()
        .filter(|&byte| byte == b'\n')
        .count();
    let row = VisualRow::new(
        value,
        &resolved,
        start..end,
        unwrapped_block(editor, columns),
        glyph_cells(editor),
    );
    let slot = row.slot_at(cursor);
    Some((
        clamp(editor.unwrapped_gutter() + slot.column),
        clamp(line),
        clamp(slot.width.max(1)),
    ))
}

/// The offset under an unwrapped cell, when bidi applies.
fn hit_unwrapped(editor: &Editor, row: usize, column: usize, columns: u16) -> Option<usize> {
    let bidi = active(editor)?;
    let value = editor.value();
    if value.is_empty() {
        return Some(0);
    }
    let resolved = BidiText::new(value, bidi);
    let block = unwrapped_block(editor, columns);
    let column = column.saturating_sub(editor.unwrapped_gutter());
    let mut base = 0;
    for (index, line) in value.split('\n').enumerate() {
        if index == row {
            let row = VisualRow::new(
                value,
                &resolved,
                base..base + line.len(),
                block,
                glyph_cells(editor),
            );
            return Some(row.hit(column));
        }
        base += line.len() + 1;
    }
    Some(value.len())
}

fn wrapped_row(
    layout: &EditorLayout,
    editor: &Editor,
    resolved: &BidiText<'_>,
    row: EditorRow,
) -> VisualRow {
    VisualRow::new(
        editor.value(),
        resolved,
        row.start..row.end,
        layout.width + 1,
        |cluster| editor.glyph_width(cluster, 0).min(layout.width),
    )
}

/// The visual caret cell of a soft-wrapped editor, when bidi applies.
pub(super) fn wrapped_caret_cell(
    layout: &EditorLayout,
    editor: &Editor,
) -> Option<(u16, u16, u16)> {
    let bidi = active(editor)?;
    let resolved = BidiText::new(editor.value(), bidi);
    let cursor = editor.cursor();
    let index = layout.row_at(cursor);
    let row = *layout.rows.get(index)?;
    let slot =
        wrapped_row(layout, editor, &resolved, row).slot_at(cursor.clamp(row.start, row.end));
    Some((
        clamp(layout.gutter + slot.column),
        clamp(index),
        clamp(slot.width.max(1)),
    ))
}

/// The offset under a soft-wrapped cell, when bidi applies.
pub(super) fn wrapped_hit(
    layout: &EditorLayout,
    editor: &Editor,
    row: usize,
    column: usize,
) -> Option<Option<usize>> {
    let bidi = active(editor)?;
    let resolved = BidiText::new(editor.value(), bidi);
    let Some(&visual) = layout.rows.get(row) else {
        return Some(None);
    };
    let column = column.saturating_sub(layout.gutter);
    Some(Some(
        wrapped_row(layout, editor, &resolved, visual).hit(column),
    ))
}

/// Visual Left or Right on a line with right-to-left text: the offset of
/// the caret cell on that side, or the logically adjacent line at the edge.
pub(super) fn visual_step(editor: &Editor, key: &KeySymbol) -> Option<usize> {
    let bidi = active(editor).filter(|bidi| bidi.reorder)?;
    if editor.caret_movement == CaretMovement::Logical {
        return None;
    }
    let value = editor.value();
    let cursor = editor.cursor();
    let (start, end) = line_bounds(value, cursor);
    if !needs_bidi(&value[start..end]) {
        return None;
    }
    let resolved = BidiText::new(value, bidi);
    let row = VisualRow::new(value, &resolved, start..end, 0, glyph_cells(editor));
    let slots = row.slots();
    let at = slots.iter().position(|slot| slot.offset == cursor)?;
    let left = *key == KeySymbol::Left;
    let next = if left {
        at.checked_sub(1)
    } else {
        Some(at + 1).filter(|&next| next < slots.len())
    };
    Some(match next {
        Some(next) => slots[next].offset,
        // Past the edge: the line before (left of a left-to-right row) or
        // after (left of a right-to-left row), like a logical step.
        None if left != row.rtl => previous_boundary(value, start),
        None => next_boundary(value, end),
    })
}

/// Paint an editor in visual order, when bidi applies.
pub(super) fn display(
    editor: &Editor,
    paint: EditorPaint,
    viewport: EditorViewport,
    caret_state: EditorCaret,
    layout: Option<&EditorLayout>,
    syntax: Option<SyntaxPaint>,
) -> Option<AttributedRichText> {
    let bidi = active(editor)?;
    let EditorViewport {
        columns,
        rows,
        scroll_x,
        scroll_y,
    } = viewport;
    let focused = caret_state.focused;
    let mut styles = EditorStyles::new(editor, paint, caret_state, syntax);
    let caret = styles.caret_style();
    let gutter = styles.gutter();
    let mut spans: Vec<AttributedTextSpan> = Vec::new();
    let value = editor.value();
    if value.is_empty() {
        let (row, placeholder) = placeholder_row(editor, bidi, columns)?;
        let line = styles.line(0);
        if row.pad > 0 {
            spans.push(line.span(" ".repeat(row.pad)));
        }
        spans.push(if focused { caret } else { line }.span(" "));
        let style = PartStyle::layer(paint.placeholder, line);
        for &index in &row.order {
            let (range, _, rtl) = &row.clusters[index];
            spans.push(style.span(shown(&placeholder[range.clone()], *rtl)));
        }
        return Some(clipped(spans, scroll_x, scroll_y, rows));
    }
    let resolved = BidiText::new(value, bidi);
    let cursor = editor.cursor();
    let mut paint_row = |spans: &mut Vec<AttributedTextSpan>, row: VisualRow, caret_here: bool| {
        // Styles follow logical order, as the styler expects.
        let cluster_styles: Vec<PartStyle> = row
            .clusters
            .iter()
            .map(|(range, _, _)| styles.at(range.start))
            .collect();
        let line = styles.line(row.end);
        let end_cell = if focused && caret_here && cursor == row.end {
            Some(caret.span(" "))
        } else if row.rtl {
            Some(line.span(" "))
        } else {
            None
        };
        if row.rtl {
            if row.pad > 0 {
                spans.push(line.span(" ".repeat(row.pad)));
            }
            spans.extend(end_cell.clone());
        }
        for &index in &row.order {
            let (range, _, rtl) = &row.clusters[index];
            let glyph = editor_display_glyph(&value[range.clone()]);
            let text = match layout {
                Some(layout)
                    if termite_render::text::display_symbol(glyph).width() > layout.width =>
                {
                    "�".to_owned()
                }
                _ => shown(glyph, *rtl),
            };
            spans.push(cluster_styles[index].span(text));
        }
        if !row.rtl {
            spans.extend(end_cell);
        }
    };
    if let Some(layout) = layout {
        let caret_row = layout.row_at(cursor);
        for (index, row) in layout.rows.iter().enumerate() {
            if index > 0 && !row.continuation {
                spans.push(TextSpan::plain("\n").into());
            }
            push_editor_row(&mut spans, layout.gutter, row, gutter);
            let visual = wrapped_row(layout, editor, &resolved, *row);
            paint_row(&mut spans, visual, index == caret_row);
        }
    } else {
        let block = unwrapped_block(editor, columns);
        let mut base = 0;
        for (index, line) in value.split('\n').enumerate() {
            if index > 0 {
                spans.push(TextSpan::plain("\n").into());
            }
            if editor.line_numbers {
                spans.push(gutter.span(editor.line_number_label(index + 1)));
            }
            let row = VisualRow::new(
                value,
                &resolved,
                base..base + line.len(),
                block,
                glyph_cells(editor),
            );
            paint_row(&mut spans, row, true);
            base += line.len() + 1;
        }
    }
    Some(clipped(spans, scroll_x, scroll_y, rows))
}

/// A cluster as painted: mirrored in a right-to-left run.
fn shown(cluster: &str, rtl: bool) -> String {
    rtl.then(|| mirror_cluster(cluster))
        .flatten()
        .unwrap_or_else(|| cluster.to_owned())
}
