//! Opt-in lists whose keyed items own mounted, measured content.

use crate::{
    Error, InteractionInput, Invalidation, Key, KeyPhase, KeySymbol, Node, PointerButton,
    PointerKind, Rect, Session, WidgetOutcome, view::Kind,
};

/// One keyed list entry. Its owner node keeps the item key, so routing,
/// lifecycle and measurement treat the entry as an ordinary container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    pub(crate) node: Node,
    pub(crate) disabled: bool,
}

impl ListItem {
    /// An item whose children are laid out as a column under the item key.
    pub fn new(key: Key, children: Vec<Node>) -> Self {
        Self {
            node: Node::column(key, children),
            disabled: false,
        }
    }

    /// A one-row plain item that uses the first line of its label.
    pub fn label(key: Key, label: impl AsRef<str>) -> Self {
        let line = label.as_ref().lines().next().unwrap_or("");
        Self {
            node: Node::label(key, line),
            disabled: false,
        }
    }

    /// Skip this item during navigation and ignore activation within it.
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// The item's key.
    pub fn key(&self) -> Key {
        self.node.key
    }

    /// Whether the item is skipped during navigation.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// A focusable list of keyed items with measured heights.
///
/// Each item is a mounted owner node. The list allocates `rows` terminal rows,
/// measures every item at the allocated width, and uses the same item
/// rectangles for painting, cursor reveal, pointer activation and scrolling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuredList {
    pub(crate) items: Vec<ListItem>,
    rows: u16,
    cursor: Option<Key>,
    selected: Option<Key>,
    scroll: u16,
    follow_cursor: bool,
}

/// The measured placement of one list item relative to the list content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListExtent {
    pub key: Key,
    pub top: u16,
    pub height: u16,
    pub disabled: bool,
}

/// The arranged list viewport recorded by the frame that painted it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListLayout {
    pub viewport: Rect,
    pub clip: Rect,
    pub offset: u16,
    pub items: Vec<ListExtent>,
}

impl ListLayout {
    pub(crate) fn extent(&self) -> u16 {
        self.items
            .last()
            .map_or(0, |item| item.top.saturating_add(item.height))
    }

    pub(crate) fn max_offset(&self) -> u16 {
        self.extent().saturating_sub(self.viewport.height)
    }

    /// The item painted at a terminal row inside the visible viewport.
    pub(crate) fn item_at(&self, column: u16, row: u16) -> Option<ListExtent> {
        let (column, row) = (i32::from(column), i32::from(row));
        if !self.clip.intersection(self.viewport).contains(column, row) {
            return None;
        }
        let y = row - self.viewport.y + i32::from(self.offset);
        self.items.iter().copied().find(|item| {
            y >= i32::from(item.top) && y < i32::from(item.top) + i32::from(item.height)
        })
    }
}

impl StructuredList {
    /// A list of `items`, `rows` tall, with the cursor on the first enabled item and nothing selected.
    ///
    /// ```
    /// use termite::{ListItem, Node, StructuredList};
    ///
    /// let list = StructuredList::new(vec![ListItem::label(1, "Inbox"), ListItem::label(2, "Sent")], 4);
    /// assert_eq!(list.cursor(), Some(1));
    /// assert_eq!(list.selected(), None);
    /// let node = Node::structured_list(10, list);
    /// # let _ = node;
    /// ```
    pub fn new(items: Vec<ListItem>, rows: u16) -> Self {
        let cursor = items.iter().find(|item| !item.disabled).map(ListItem::key);
        Self {
            items,
            rows: rows.max(1),
            cursor,
            selected: None,
            scroll: 0,
            follow_cursor: true,
        }
    }

    /// Select and highlight an item before mounting. The view rejects a key
    /// that does not name an enabled item.
    pub fn initially_selected(mut self, key: Key) -> Self {
        self.selected = Some(key);
        self.cursor = Some(key);
        self.follow_cursor = true;
        self
    }

    /// The items.
    pub fn items(&self) -> &[ListItem] {
        &self.items
    }

    /// The height in rows.
    pub fn rows(&self) -> u16 {
        self.rows
    }

    /// The item under the cursor, if any.
    pub fn cursor(&self) -> Option<Key> {
        self.cursor
    }

    /// The selected item, if any.
    pub fn selected(&self) -> Option<Key> {
        self.selected
    }

    /// The retained vertical offset in rows, as of the last painted frame.
    pub fn scroll(&self) -> u16 {
        self.scroll
    }

    pub(crate) fn enabled(&self) -> bool {
        self.items.iter().any(|item| !item.disabled)
    }

    fn contains_enabled(&self, key: Key) -> bool {
        self.items
            .iter()
            .any(|item| item.key() == key && !item.disabled)
    }

    pub(crate) fn valid(&self) -> bool {
        self.selected.is_none_or(|key| self.contains_enabled(key))
            && self.items.iter().all(
                |item| !matches!(&item.node.kind, Kind::Column(children) if children.is_empty()),
            )
    }

    pub(crate) fn retain(&mut self, old: &Self) {
        self.cursor = old
            .cursor
            .filter(|&key| self.contains_enabled(key))
            .or(self.cursor);
        self.selected = old.selected.filter(|&key| self.contains_enabled(key));
        self.scroll = old.scroll;
        self.follow_cursor = old.follow_cursor || self.cursor != old.cursor;
    }

    /// The offset painted for measured item extents and a viewport height.
    pub(crate) fn display_offset(&self, items: &[ListExtent], rows: u16) -> u16 {
        let total = items
            .last()
            .map_or(0, |item| item.top.saturating_add(item.height));
        let tail = total.saturating_sub(rows);
        let mut offset = self.scroll.min(tail);
        if self.follow_cursor
            && let Some(item) = items.iter().find(|item| Some(item.key) == self.cursor)
        {
            let bottom = item.top.saturating_add(item.height);
            if item.top < offset || item.height >= rows {
                offset = item.top;
            } else if bottom > offset.saturating_add(rows) {
                offset = bottom - rows;
            }
        }
        offset.min(tail)
    }

    pub(crate) fn store_offset(&mut self, offset: u16) -> bool {
        let changed = self.scroll != offset;
        self.scroll = offset;
        changed
    }

    fn step(&mut self, backward: bool) -> Option<WidgetOutcome> {
        let enabled: Vec<Key> = self
            .items
            .iter()
            .filter(|item| !item.disabled)
            .map(ListItem::key)
            .collect();
        if enabled.is_empty() {
            return None;
        }
        let old = self
            .cursor
            .and_then(|key| enabled.iter().position(|&candidate| candidate == key));
        let next = match (old, backward) {
            (Some(old), true) => (old + enabled.len() - 1) % enabled.len(),
            (Some(old), false) => (old + 1) % enabled.len(),
            (None, true) => enabled.len() - 1,
            (None, false) => 0,
        };
        self.move_cursor(Some(enabled[next]))
    }

    fn edge(&mut self, last: bool) -> Option<WidgetOutcome> {
        let mut enabled = self.items.iter().filter(|item| !item.disabled);
        let next = if last {
            enabled.next_back()
        } else {
            enabled.next()
        }
        .map(ListItem::key);
        next?;
        self.move_cursor(next)
    }

    fn move_cursor(&mut self, next: Option<Key>) -> Option<WidgetOutcome> {
        let changed = self.cursor != next;
        self.cursor = next;
        self.follow_cursor = true;
        changed.then_some(WidgetOutcome::Cursor { item: next })
    }

    fn activate(&mut self, key: Key) -> Option<WidgetOutcome> {
        if !self.contains_enabled(key) {
            return None;
        }
        self.cursor = Some(key);
        self.selected = Some(key);
        self.follow_cursor = true;
        Some(WidgetOutcome::Activated { item: key })
    }

    fn key(&mut self, key: &KeySymbol) -> Option<Option<WidgetOutcome>> {
        Some(match key {
            KeySymbol::Up => self.step(true),
            KeySymbol::Down => self.step(false),
            KeySymbol::Home => self.edge(false),
            KeySymbol::End => self.edge(true),
            KeySymbol::Enter | KeySymbol::Character(' ') => {
                self.cursor.and_then(|key| self.activate(key))
            }
            _ => return None,
        })
    }
}

impl Session {
    /// Read a structured list on the active view.
    pub fn structured_list(&self, key: Key) -> Option<&StructuredList> {
        match &self.root.as_ref()?.find(key)?.kind {
            Kind::List(list) => Some(list),
            _ => None,
        }
    }

    fn structured_list_mut(&mut self, key: Key) -> Option<&mut StructuredList> {
        match &mut self.root.as_mut()?.find_mut(key)?.kind {
            Kind::List(list) => Some(list),
            _ => None,
        }
    }

    /// Store the offsets that the last frame painted for each list.
    pub(crate) fn sync_list_offsets(&mut self) {
        let Some(frame) = &self.frame else { return };
        let offsets: Vec<(Key, u16)> = frame
            .list_layouts()
            .iter()
            .map(|(&key, layout)| (key, layout.offset))
            .collect();
        for (key, offset) in offsets {
            if let Some(list) = self.structured_list_mut(key) {
                list.store_offset(offset);
            }
        }
    }

    /// The list owning the outermost disabled item that holds `key`, if any.
    /// Everything inside a disabled item is inert: it cannot take focus and
    /// pointer input on it is routed to the owning list, which ignores it.
    pub(crate) fn disabled_list_owner(&self, key: Key) -> Option<Key> {
        let mut child = None;
        let mut owner = None;
        for component in self.components.ancestors_including(Some(key)) {
            let list_key = component.id.key;
            if let Some(item) = child
                && component.kind == crate::ComponentKind::Choice
                && self.structured_list(list_key).is_some_and(|list| {
                    list.items
                        .iter()
                        .any(|candidate| candidate.key() == item && candidate.disabled)
                })
            {
                owner = Some(list_key);
            }
            child = Some(list_key);
        }
        owner
    }

    /// Scroll every list that holds a focused descendant, innermost first, so
    /// the descendant's arranged rectangle is visible in the list viewport.
    pub(crate) fn reveal_list_descendant(&mut self, key: Key) -> Result<bool, Error> {
        let lists: Vec<Key> = self
            .components
            .ancestors_including(Some(key))
            .skip(1)
            .filter(|component| component.kind == crate::ComponentKind::Choice)
            .map(|component| component.id.key)
            .filter(|&list| self.structured_list(list).is_some())
            .collect();
        let mut moved = false;
        for list_key in lists {
            let Some(frame) = &self.frame else { break };
            let (Some(target), Some(layout)) =
                (frame.arranged_bounds(key), frame.list_layout(list_key))
            else {
                continue;
            };
            let offset = i32::from(layout.offset);
            let rows = i32::from(layout.viewport.height);
            let top = offset + target.y - layout.viewport.y;
            let height = i32::from(target.height);
            let next = if top < offset || height >= rows {
                top
            } else if top + height > offset + rows {
                top + height - rows
            } else {
                offset
            };
            let next = u16::try_from(next.clamp(0, i32::from(layout.max_offset()))).unwrap_or(0);
            if next == layout.offset {
                continue;
            }
            let list = self.structured_list_mut(list_key).expect("list was found");
            list.scroll = next;
            list.follow_cursor = false;
            self.invalidate(Invalidation::Layout);
            self.paint_frame_cache()?;
            moved = true;
        }
        Ok(moved)
    }

    /// Route input addressed to a list or to a non-interactive descendant of one.
    pub(crate) fn route_list(
        &mut self,
        target: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let mut owner = None;
        // Buttons and focusable controls own presses inside an item; only a
        // nested scroll container owns the wheel, since route_widget already
        // ran for widgets that consume it.
        let mut interactive = false;
        let mut scrolls = false;
        for component in self.components.ancestors_including(Some(target)) {
            let key = component.id.key;
            if self.structured_list(key).is_some() {
                owner = Some(key);
                break;
            }
            let scroll = self.scroll_container(key);
            scrolls |= scroll;
            interactive |= self.buttons.contains_key(&key) || self.focusable(key) || scroll;
        }
        let Some(list_key) = owner else {
            return Ok(false);
        };
        let outcome = match input {
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if target == list_key && *modifiers == crate::Modifiers::default() => {
                let list = self.structured_list_mut(list_key).expect("list was found");
                match list.key(key) {
                    Some(outcome) => outcome,
                    None => return Ok(false),
                }
            }
            InteractionInput::Pointer {
                column,
                row,
                pointer: PointerKind::Down(PointerButton::Left),
                ..
            } if !interactive => {
                let frame = self.refresh_frame()?;
                let Some(item) = frame
                    .list_layout(list_key)
                    .and_then(|layout| layout.item_at(*column, *row))
                else {
                    return Ok(false);
                };
                if item.disabled {
                    return Ok(true);
                }
                self.set_focus(Some(list_key));
                let list = self.structured_list_mut(list_key).expect("list was found");
                list.activate(item.key)
            }
            InteractionInput::Pointer {
                pointer: PointerKind::Wheel { y, .. },
                ..
            } if !scrolls && *y != 0 => {
                let frame = self.refresh_frame()?;
                let Some(layout) = frame.list_layout(list_key) else {
                    return Ok(false);
                };
                let before = layout.offset;
                let after = before
                    .saturating_add_signed(i16::from(*y))
                    .min(layout.max_offset());
                if before == after {
                    return Ok(false);
                }
                let list = self.structured_list_mut(list_key).expect("list was found");
                list.scroll = after;
                list.follow_cursor = false;
                Some(WidgetOutcome::Scrolled { x: 0, y: after })
            }
            _ => return Ok(false),
        };
        if let Some(outcome) = outcome {
            self.queue_widget(list_key, outcome);
        }
        self.invalidate(Invalidation::Layout);
        Ok(true)
    }
}
