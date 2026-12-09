//! Pointer selection of read-only text across components on one screen.
use std::{borrow::Cow, collections::HashMap, ops::Range};

use unicode_segmentation::UnicodeSegmentation;

use crate::{
    ComponentId, Error, InteractionInput, Invalidation, Key, Node, PointerButton, PointerClick,
    PointerKind, Session,
};

/// The style painted over selected graphemes, shared with editor selections.
pub(crate) const TEXT_SELECTION: crate::TextStyle = crate::widget::EDITOR_SELECTION;

/// One end of a text selection: a mounted component and a grapheme offset in its source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct TextSelectionPoint {
    /// The component.
    pub component: ComponentId,
    /// The grapheme offset in its source text.
    pub offset: usize,
}

/// The selected range in visible node order, with the plain text it covers.
/// Authored hard breaks are kept, soft wraps add nothing, and successive
/// nodes are joined by one newline.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TextSelection {
    /// Where the selection starts.
    pub start: TextSelectionPoint,
    /// Where the selection ends.
    pub end: TextSelectionPoint,
    /// The selected plain text.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Endpoint {
    component: ComponentId,
    /// A byte offset on a grapheme boundary of the node's source text.
    offset: usize,
}

/// The selection state of one screen. It lives in that screen's routing, so
/// it is suspended with the screen and dropped when the screen is removed.
#[derive(Debug, Clone, Default)]
pub(crate) struct TextSelectionState {
    endpoints: Option<(Endpoint, Endpoint)>,
    dragging: bool,
    /// Selected source byte ranges by node, refreshed before each paint.
    ranges: HashMap<Key, Range<usize>>,
}

/// A painted grapheme of selectable text in absolute cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SelectionGlyph {
    pub(crate) column: i32,
    pub(crate) row: i32,
    pub(crate) width: u16,
    pub(crate) source: usize,
}

impl TextSelectionState {
    pub(crate) fn selected_range(&self, key: Key) -> Option<Range<usize>> {
        self.ranges.get(&key).cloned()
    }

    pub(crate) fn release_pointer(&mut self) {
        self.dragging = false;
    }

    pub(crate) fn unmount(&mut self, id: ComponentId) {
        if self
            .endpoints
            .is_some_and(|(anchor, focus)| anchor.component == id || focus.component == id)
        {
            self.endpoints = None;
            self.dragging = false;
            self.ranges.clear();
        }
    }

    /// Recompute the painted ranges for the current view.
    pub(crate) fn refresh(&mut self, root: Option<&Node>) {
        self.ranges.clear();
        if let Some(resolved) = self.resolve(root) {
            self.ranges = resolved.ranges();
        }
    }

    fn is_empty(&self) -> bool {
        self.endpoints.is_none_or(|(anchor, focus)| anchor == focus)
    }

    fn resolve<'a>(&self, root: Option<&'a Node>) -> Option<Resolved<'a>> {
        let (anchor, focus) = self.endpoints.filter(|(anchor, focus)| anchor != focus)?;
        let mut nodes = Vec::new();
        collect(root?, &mut nodes);
        let locate = |endpoint: Endpoint| {
            let index = nodes
                .iter()
                .position(|(key, _)| *key == endpoint.component.key)?;
            Some((index, snap(&nodes[index].1, endpoint.offset)))
        };
        let (anchor_at, focus_at) = (locate(anchor)?, locate(focus)?);
        let (start, end, start_id, end_id) = if anchor_at <= focus_at {
            (anchor_at, focus_at, anchor.component, focus.component)
        } else {
            (focus_at, anchor_at, focus.component, anchor.component)
        };
        Some(Resolved {
            nodes,
            start,
            end,
            ids: (start_id, end_id),
        })
    }
}

fn collect<'a>(node: &'a Node, nodes: &mut Vec<(Key, Cow<'a, str>)>) {
    if let Some(text) = node.selectable_text() {
        nodes.push((node.key, text));
    }
    node.visit_displayed_children(|child| collect(child, nodes));
}

/// Clamp a byte offset to the nearest grapheme boundary at or before it.
fn snap(text: &str, offset: usize) -> usize {
    if offset >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .map(|(start, _)| start)
        .take_while(|&start| start <= offset)
        .last()
        .unwrap_or(0)
}

fn grapheme_end(text: &str, offset: usize) -> usize {
    text.get(offset..)
        .and_then(|rest| rest.graphemes(true).next())
        .map_or(offset, |grapheme| offset + grapheme.len())
}

fn grapheme_index(text: &str, offset: usize) -> usize {
    text[..offset].graphemes(true).count()
}

struct Resolved<'a> {
    nodes: Vec<(Key, Cow<'a, str>)>,
    start: (usize, usize),
    end: (usize, usize),
    ids: (ComponentId, ComponentId),
}

impl Resolved<'_> {
    fn slices(&self) -> impl Iterator<Item = (Key, &str, Range<usize>)> {
        (self.start.0..=self.end.0).map(|index| {
            let (key, text) = &self.nodes[index];
            let from = if index == self.start.0 {
                self.start.1
            } else {
                0
            };
            let to = if index == self.end.0 {
                self.end.1
            } else {
                text.len()
            };
            (*key, text.as_ref(), from..to)
        })
    }

    fn ranges(&self) -> HashMap<Key, Range<usize>> {
        self.slices()
            .filter(|(_, _, range)| !range.is_empty())
            .map(|(key, _, range)| (key, range))
            .collect()
    }

    fn selection(&self) -> TextSelection {
        let text = self
            .slices()
            .map(|(_, text, range)| &text[range])
            .collect::<Vec<_>>()
            .join("\n");
        TextSelection {
            start: TextSelectionPoint {
                component: self.ids.0,
                offset: grapheme_index(&self.nodes[self.start.0].1, self.start.1),
            },
            end: TextSelectionPoint {
                component: self.ids.1,
                offset: grapheme_index(&self.nodes[self.end.0].1, self.end.1),
            },
            text,
        }
    }
}

/// The source offset of the caret before the pointer cell within a node's painted glyphs.
fn caret(glyphs: &[SelectionGlyph], text: &str, column: i32, row: i32) -> usize {
    if let Some(glyph) = glyphs.iter().find(|glyph| {
        glyph.row == row && (glyph.column..glyph.column + i32::from(glyph.width)).contains(&column)
    }) {
        return glyph.source;
    }
    let mut on_row = glyphs.iter().filter(|glyph| glyph.row == row).peekable();
    if let Some(first) = on_row.peek().copied() {
        // A reordered row may start (on the left) with its logical end and
        // end with its logical start; beside it, the pointer takes the
        // logical edge that is painted on that side.
        let (start, end) = glyphs.iter().filter(|glyph| glyph.row == row).fold(
            (first, first),
            |(start, end), glyph| {
                (
                    if glyph.source < start.source {
                        glyph
                    } else {
                        start
                    },
                    if glyph.source > end.source {
                        glyph
                    } else {
                        end
                    },
                )
            },
        );
        if column < first.column {
            return if first.source == start.source {
                first.source
            } else {
                grapheme_end(text, end.source)
            };
        }
        let before = on_row
            .rfind(|glyph| glyph.column <= column)
            .unwrap_or(first);
        let last = glyphs
            .iter()
            .rfind(|glyph| glyph.row == row)
            .unwrap_or(first);
        if column >= last.column + i32::from(last.width) && last.source != end.source {
            return start.source;
        }
        return grapheme_end(text, before.source);
    }
    if let Some(next) = glyphs.iter().find(|glyph| glyph.row > row) {
        return next.source;
    }
    glyphs
        .last()
        .map_or(0, |last| grapheme_end(text, last.source))
}

impl Session {
    /// The current text selection on the active screen, if it covers any text.
    pub fn text_selection(&mut self) -> Result<Option<TextSelection>, Error> {
        self.ensure_open()?;
        Ok(self
            .routing
            .text_selection
            .resolve(self.root.as_ref())
            .map(|resolved| resolved.selection()))
    }

    /// Copy the selected text into the session clipboard and return it.
    /// Without a selection the clipboard is unchanged.
    pub fn copy_text_selection(&mut self) -> Result<Option<String>, Error> {
        let text = self.text_selection()?.map(|selection| selection.text);
        if let Some(text) = &text {
            self.clipboard = Some(text.clone());
        }
        Ok(text)
    }

    /// Clear the active screen's text selection. Returns whether text was selected.
    pub fn clear_text_selection(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        let state = &mut self.routing.text_selection;
        let selected = !state.is_empty();
        state.endpoints = None;
        state.dragging = false;
        if selected {
            self.invalidate(Invalidation::Paint);
        }
        Ok(selected)
    }

    /// Whether click chains and the copy key act on screen text selection.
    pub fn screen_selection(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.clicks.screen_selection)
    }

    /// Opt in to screen text selection gestures. While enabled, a double click
    /// on a selectable node selects all of its text, a triple click selects the
    /// selectable text of its enclosing container, and Ctrl+C copies a nonempty
    /// selection through [`Session::copy_to_clipboard`] instead of interrupting.
    /// Disabled by default; dragging works either way.
    pub fn set_screen_selection(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        self.clicks.screen_selection = enabled;
        Ok(())
    }

    /// Apply a double or triple primary click on a selectable node.
    pub(crate) fn select_clicked_text(&mut self, click: &PointerClick) -> Result<(), Error> {
        if !self.clicks.screen_selection
            || click.button != PointerButton::Left
            || !matches!(click.count, 2 | 3)
        {
            return Ok(());
        }
        let Some(root) = self.root.as_ref() else {
            return Ok(());
        };
        let mut path = Vec::new();
        if !root.find_displayed_path(click.component.key, &mut path) {
            return Ok(());
        }
        let Some(target) = path.last().copied() else {
            return Ok(());
        };
        if target.selectable_text().is_none() {
            return Ok(());
        }
        // Textual selects the nearest ancestor that can hold children, which is
        // the parent; a root node has no parent and selects itself.
        let scope = if click.count == 3 && path.len() > 1 {
            path[path.len() - 2]
        } else {
            target
        };
        let mut nodes = Vec::new();
        collect(scope, &mut nodes);
        let ends = match (nodes.first(), nodes.last()) {
            (Some((first, _)), Some((last, text))) => Some((*first, *last, text.len())),
            _ => None,
        };
        let Some((first, last, length)) = ends else {
            return Ok(());
        };
        let (Some(first), Some(last)) = (self.component(first), self.component(last)) else {
            return Ok(());
        };
        let state = &mut self.routing.text_selection;
        let before = state.endpoints;
        state.endpoints = Some((
            Endpoint {
                component: first.id,
                offset: 0,
            },
            Endpoint {
                component: last.id,
                offset: length,
            },
        ));
        state.dragging = false;
        if state.endpoints != before {
            self.invalidate(Invalidation::Paint);
        }
        Ok(())
    }

    /// Copy a nonempty selection for the copy key. Returns whether it copied.
    pub(crate) fn copy_screen_selection(&mut self) -> Result<bool, Error> {
        if !self.clicks.screen_selection {
            return Ok(false);
        }
        let Some(selection) = self.text_selection()? else {
            return Ok(false);
        };
        self.copy_to_clipboard(selection.text)?;
        Ok(true)
    }

    fn selectable_point(&mut self, column: u16, row: u16) -> Result<Option<Endpoint>, Error> {
        let frame = self.refresh_frame()?;
        let Some(key) = frame.hit_test(column, row) else {
            return Ok(None);
        };
        let glyphs = frame.selection_glyphs(key).to_vec();
        let Some(text) = self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .and_then(Node::selectable_text)
        else {
            return Ok(None);
        };
        let offset = caret(&glyphs, &text, i32::from(column), i32::from(row));
        Ok(self.component(key).map(|component| Endpoint {
            component: component.id,
            offset,
        }))
    }

    /// Start, extend or finish a pointer selection. Selection never consumes
    /// the input, so links, editors and other owners still receive it.
    pub(crate) fn route_text_selection(
        &mut self,
        input: &InteractionInput,
        outside_viewport: bool,
        scrollbar: bool,
    ) -> Result<(), Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            ..
        } = *input
        else {
            return Ok(());
        };
        let free = !outside_viewport
            && !scrollbar
            && self.routing.capture_owner().is_none()
            && self.routing.scroll_pointer.capture().is_none()
            && self.overlays.pointer_target(column, row).is_none()
            && self.navigation.permits_pointer(self.size, column, row);
        match pointer {
            PointerKind::Down(PointerButton::Left) => {
                if scrollbar {
                    return Ok(());
                }
                let point = if free {
                    self.selectable_point(column, row)?
                } else {
                    None
                };
                let state = &mut self.routing.text_selection;
                let repaint = !state.is_empty();
                state.endpoints = point.map(|point| (point, point));
                state.dragging = point.is_some();
                if repaint {
                    self.invalidate(Invalidation::Paint);
                }
            }
            PointerKind::Drag(PointerButton::Left) | PointerKind::Up(PointerButton::Left)
                if self.routing.text_selection.dragging =>
            {
                let point = if free {
                    self.selectable_point(column, row)?
                } else {
                    None
                };
                let state = &mut self.routing.text_selection;
                let before = state.endpoints;
                if let (Some(point), Some((_, focus))) = (point, state.endpoints.as_mut()) {
                    *focus = point;
                }
                if matches!(pointer, PointerKind::Up(_)) {
                    state.dragging = false;
                    if state.is_empty() {
                        state.endpoints = None;
                    }
                }
                let painted = |endpoints: Option<(Endpoint, Endpoint)>| {
                    endpoints.filter(|(anchor, focus)| anchor != focus)
                };
                if painted(state.endpoints) != painted(before) {
                    self.invalidate(Invalidation::Paint);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(column: i32, row: i32, source: usize) -> SelectionGlyph {
        SelectionGlyph {
            column,
            row,
            width: 1,
            source,
        }
    }

    #[test]
    fn caret_uses_line_ends_and_following_rows() {
        let text = "ab\n\ncd";
        let glyphs = [
            glyph(0, 0, 0),
            glyph(1, 0, 1),
            glyph(0, 2, 4),
            glyph(1, 2, 5),
        ];
        assert_eq!(caret(&glyphs, text, 1, 0), 1);
        assert_eq!(caret(&glyphs, text, 5, 0), 2);
        assert_eq!(caret(&glyphs, text, 0, 1), 4);
        assert_eq!(caret(&glyphs, text, 4, 3), 6);
        assert_eq!(caret(&[], text, 0, 0), 0);
    }

    #[test]
    fn offsets_snap_to_grapheme_boundaries() {
        assert_eq!(snap("e\u{301}x", 1), 0);
        assert_eq!(snap("e\u{301}x", 3), 3);
        assert_eq!(snap("ab", 9), 2);
        assert_eq!(grapheme_index("界a", 3), 1);
    }
}
