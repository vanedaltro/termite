//! Keyed tree and application-supplied directory entries.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::Deserialize;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, Key, KeySymbol, RichText, TextAlign,
    TextOverflow, TextSpan, TextStyle, WidgetOutcome, label,
    parts::{Part, PartStyle, WidgetParts},
    widget::ScrollMovement,
};

/// One item of a [`Tree`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreeEntry {
    /// The item's key, unique in the tree.
    pub key: Key,
    /// The label.
    pub label: String,
    /// The item's children.
    #[serde(default)]
    pub children: TreeChildren,
}

/// The children of a [`TreeEntry`].
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeChildren {
    /// No children.
    #[default]
    Leaf,
    /// These children.
    Branch(Vec<TreeEntry>),
    /// A directory whose entries are read when the item expands; see [`WidgetOutcome::DirectoryRequested`](crate::WidgetOutcome::DirectoryRequested).
    Directory(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TreeNode {
    key: Key,
    label: String,
    children: NodeChildren,
}

impl From<TreeEntry> for TreeNode {
    fn from(entry: TreeEntry) -> Self {
        let children = match entry.children {
            TreeChildren::Leaf => NodeChildren::Leaf,
            TreeChildren::Branch(entries) => NodeChildren::Branch(nodes(entries)),
            TreeChildren::Directory(path) => NodeChildren::Directory(path),
        };
        Self {
            key: entry.key,
            label: entry.label,
            children,
        }
    }
}

fn nodes(entries: Vec<TreeEntry>) -> Vec<TreeNode> {
    entries.into_iter().map(TreeNode::from).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NodeChildren {
    Leaf,
    Branch(Vec<TreeNode>),
    Directory(String),
    Pending {
        path: String,
        ticket: u64,
    },
    Loaded {
        path: String,
        entries: Vec<TreeNode>,
    },
    Failed {
        path: String,
        message: String,
    },
}

impl NodeChildren {
    fn entries(&self) -> &[TreeNode] {
        match self {
            Self::Branch(entries) | Self::Loaded { entries, .. } => entries,
            _ => &[],
        }
    }

    fn entries_mut(&mut self) -> &mut [TreeNode] {
        match self {
            Self::Branch(entries) | Self::Loaded { entries, .. } => entries,
            _ => &mut [],
        }
    }

    fn directory_path(&self) -> Option<&str> {
        match self {
            Self::Directory(path)
            | Self::Pending { path, .. }
            | Self::Loaded { path, .. }
            | Self::Failed { path, .. } => Some(path),
            _ => None,
        }
    }
}

/// A tree of expandable items with a cursor.
///
/// Mount it with [`Widget::tree`](crate::Widget::tree).
///
/// ```
/// use termite::{Node, Tree, TreeChildren, TreeEntry, Widget};
///
/// let entries = vec![TreeEntry {
///     key: 1,
///     label: "src".into(),
///     children: TreeChildren::Branch(vec![TreeEntry {
///         key: 2,
///         label: "main.rs".into(),
///         children: TreeChildren::Leaf,
///     }]),
/// }];
/// let tree = Tree::new(entries, 5);
/// assert_eq!(tree.cursor(), Some(1));
/// let node = Node::widget(1, Widget::tree(tree));
/// # let _ = node;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    entries: Vec<TreeNode>,
    expanded: BTreeSet<Key>,
    cursor: Option<Key>,
    scroll: usize,
    follow_cursor: bool,
    /// The visible height in rows.
    pub rows: u16,
    styled_labels: BTreeMap<Key, AttributedRichText>,
    /// Configured branches declared open on first mount.
    initial: BTreeSet<Key>,
    /// Declared branches still waiting for the session to open them.
    opening: BTreeSet<Key>,
}

struct Visible<'a> {
    entry: &'a TreeNode,
    parent: Option<Key>,
    depth: usize,
    /// Whether no later sibling follows this entry.
    last: bool,
    /// Whether this entry came from a directory listing.
    listed: bool,
}

impl Tree {
    /// A tree of `entries`, `rows` tall, with the cursor on the first item.
    pub fn new(entries: Vec<TreeEntry>, rows: u16) -> Self {
        let entries = nodes(entries);
        let cursor = entries.first().map(|entry| entry.key);
        Self {
            entries,
            expanded: BTreeSet::new(),
            cursor,
            scroll: 0,
            follow_cursor: true,
            rows: rows.max(1),
            styled_labels: BTreeMap::new(),
            initial: BTreeSet::new(),
            opening: BTreeSet::new(),
        }
    }

    /// Declare configured branches that start expanded when the tree first mounts.
    ///
    /// Each key must name a configured branch or directory entry. The
    /// declaration applies once: a keyed resubmission keeps the user's
    /// current expansion and only opens declared entries that are new.
    /// Directory entries request their listing as a user expansion would,
    /// and the cursor stays on the first row.
    pub fn with_expanded(mut self, keys: impl IntoIterator<Item = Key>) -> Self {
        self.initial.extend(keys);
        self.opening = self.initial.clone();
        self
    }

    /// Show an attributed label for the configured entry with `key` instead of its plain label.
    pub fn with_styled_label(mut self, key: Key, label: AttributedRichText) -> Self {
        self.styled_labels.insert(key, label);
        self
    }

    /// The item under the cursor, if any.
    pub fn cursor(&self) -> Option<Key> {
        self.cursor
    }

    /// The expanded items.
    pub fn expanded(&self) -> impl Iterator<Item = Key> + '_ {
        self.expanded.iter().copied()
    }

    pub(crate) fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        collect_keys(&self.entries, &mut keys)
            && self
                .styled_labels
                .iter()
                .all(|(key, text)| keys.contains(key) && label::valid(text))
            && self
                .initial
                .iter()
                .all(|&key| find(&self.entries, key).is_some_and(expandable))
    }

    /// Open declared branches that have not been opened yet, in tree order.
    ///
    /// Returns the directory requests the expansion issued; each takes its
    /// own ticket, counting up from `ticket`.
    pub(crate) fn open_initial(&mut self, ticket: &mut u64) -> Vec<WidgetOutcome> {
        fn order(entries: &[TreeNode], wanted: &BTreeSet<Key>, out: &mut Vec<Key>) {
            for entry in entries {
                if wanted.contains(&entry.key) {
                    out.push(entry.key);
                }
                order(entry.children.entries(), wanted, out);
            }
        }
        if self.opening.is_empty() {
            return Vec::new();
        }
        let opening = std::mem::take(&mut self.opening);
        let mut keys = Vec::new();
        order(&self.entries, &opening, &mut keys);
        let mut requests = Vec::new();
        for key in keys {
            if self.expanded.contains(&key) {
                continue;
            }
            if let Some(outcome @ WidgetOutcome::DirectoryRequested { .. }) =
                self.expand(key, *ticket)
            {
                *ticket = ticket.checked_add(1).expect("directory tickets exhausted");
                requests.push(outcome);
            }
        }
        requests
    }

    fn visible(&self) -> Vec<Visible<'_>> {
        fn visit<'a>(
            entries: &'a [TreeNode],
            expanded: &BTreeSet<Key>,
            (parent, listed): (Option<Key>, bool),
            depth: usize,
            out: &mut Vec<Visible<'a>>,
        ) {
            for (index, entry) in entries.iter().enumerate() {
                out.push(Visible {
                    entry,
                    parent,
                    depth,
                    last: index + 1 == entries.len(),
                    listed,
                });
                if expanded.contains(&entry.key) {
                    let listed = matches!(entry.children, NodeChildren::Loaded { .. });
                    visit(
                        entry.children.entries(),
                        expanded,
                        (Some(entry.key), listed),
                        depth + 1,
                        out,
                    );
                }
            }
        }
        let mut out = Vec::new();
        visit(&self.entries, &self.expanded, (None, false), 0, &mut out);
        out
    }

    pub(crate) fn retain(&mut self, old: &Self) {
        fn carry(new: &mut [TreeNode], previous: &[TreeNode]) {
            for entry in new {
                let Some(old) = previous.iter().find(|old| old.key == entry.key) else {
                    continue;
                };
                if let NodeChildren::Directory(path) = &entry.children
                    && old.children.directory_path() == Some(path)
                {
                    entry.children = old.children.clone();
                } else {
                    carry(entry.children.entries_mut(), old.children.entries());
                }
            }
        }
        let configured = self.entries.clone();
        carry(&mut self.entries, &old.entries);
        if !self.valid() {
            self.entries = configured;
        }
        self.expanded = old
            .expanded
            .iter()
            .copied()
            .filter(|&key| {
                find(&self.entries, key)
                    .is_some_and(|node| !matches!(node.children, NodeChildren::Leaf))
            })
            .collect();
        self.cursor = old
            .cursor
            .filter(|key| {
                self.visible()
                    .iter()
                    .any(|visible| visible.entry.key == *key)
            })
            .or(self.cursor);
        self.scroll = old.scroll;
        self.follow_cursor = old.follow_cursor || self.cursor != old.cursor;
        // Declared branches open again only when the previous tree had no
        // expandable entry with that key; otherwise the user's state wins.
        self.opening = self
            .initial
            .iter()
            .copied()
            .filter(|&key| !find(&old.entries, key).is_some_and(expandable))
            .collect();
    }

    pub(crate) fn key(
        &mut self,
        key: &KeySymbol,
        modifiers: crate::Modifiers,
        ticket: u64,
        allocated_rows: u16,
    ) -> Option<WidgetOutcome> {
        let cursor = self.cursor?;
        let visible = self.visible();
        let index = visible.iter().position(|row| row.entry.key == cursor)?;
        let rows = self.rows.min(allocated_rows);
        let scroll = self.displayed_offset(&visible, rows);
        if modifiers
            == (crate::Modifiers {
                shift: true,
                ..crate::Modifiers::default()
            })
        {
            let target = branch_target(&visible, index, key)?;
            return self.select(visible[target].entry.key, scroll);
        }
        if modifiers != crate::Modifiers::default() {
            return None;
        }
        let page = usize::from(rows.saturating_sub(1));
        match key {
            KeySymbol::Up => self.select(visible[index.saturating_sub(1)].entry.key, scroll),
            KeySymbol::Down => self.select(
                visible[(index + 1).min(visible.len() - 1)].entry.key,
                scroll,
            ),
            KeySymbol::Home => self.select(visible.first()?.entry.key, scroll),
            KeySymbol::End => self.select(visible.last()?.entry.key, scroll),
            KeySymbol::PageUp => self.select(visible[index.saturating_sub(page)].entry.key, scroll),
            KeySymbol::PageDown => {
                let target = (index + page).min(visible.len() - 1);
                self.select(visible[target].entry.key, scroll)
            }
            KeySymbol::Left if !self.expanded.contains(&cursor) => {
                self.select(visible[index].parent?, scroll)
            }
            KeySymbol::Left => self.collapse(cursor, scroll),
            KeySymbol::Right if self.expanded.contains(&cursor) => {
                self.select(visible[index].entry.children.entries().first()?.key, scroll)
            }
            KeySymbol::Right => self.expand(cursor, ticket),
            KeySymbol::Enter if matches!(visible[index].entry.children, NodeChildren::Leaf) => {
                Some(WidgetOutcome::Activated { item: cursor })
            }
            KeySymbol::Enter | KeySymbol::Character(' ') if self.expanded.contains(&cursor) => {
                self.collapse(cursor, scroll)
            }
            KeySymbol::Enter | KeySymbol::Character(' ') => self.expand(cursor, ticket),
            _ => None,
        }
    }

    pub(crate) fn click(&mut self, row: u16, allocated_rows: u16) -> Option<WidgetOutcome> {
        let rows = self.rows.min(allocated_rows);
        if row >= rows {
            return None;
        }
        let visible = self.visible();
        let scroll = self.displayed_offset(&visible, rows);
        self.select(visible.get(scroll + usize::from(row))?.entry.key, scroll)
    }

    pub(crate) fn wheel(&mut self, distance: i8, allocated_rows: u16) -> ScrollMovement {
        let rows = self.rows.min(allocated_rows);
        let visible = self.visible();
        let max = visible.len().saturating_sub(usize::from(rows));
        let before = self.displayed_offset(&visible, rows);
        let after = before.saturating_add_signed(isize::from(distance)).min(max);
        if after != before {
            self.scroll = after;
            self.follow_cursor = false;
        }
        ScrollMovement {
            before: (0, before),
            after: (0, after),
        }
    }

    /// Shift+Space: expand every expandable sibling of the cursor when none
    /// of them is expanded, otherwise collapse the expanded ones. Siblings
    /// share the cursor's parent; top-level entries are siblings of each
    /// other. Each unloaded directory takes its own ticket, counting up from
    /// `first_ticket`. Outcomes follow sibling order and only report
    /// branches whose state changed.
    pub(crate) fn toggle_siblings(
        &mut self,
        first_ticket: u64,
        allocated_rows: u16,
    ) -> Vec<WidgetOutcome> {
        let Some(cursor) = self.cursor else {
            return Vec::new();
        };
        let visible = self.visible();
        let Some(index) = visible.iter().position(|row| row.entry.key == cursor) else {
            return Vec::new();
        };
        let rows = self.rows.min(allocated_rows);
        let scroll = self.displayed_offset(&visible, rows);
        let siblings: Vec<Key> = match visible[index].parent {
            Some(parent) => find(&self.entries, parent)
                .map(|node| node.children.entries())
                .unwrap_or_default(),
            None => self.entries.as_slice(),
        }
        .iter()
        .filter(|node| !matches!(node.children, NodeChildren::Leaf))
        .map(|node| node.key)
        .collect();
        let expand = siblings.iter().all(|key| !self.expanded.contains(key));
        let mut ticket = first_ticket;
        let mut outcomes = Vec::new();
        for key in siblings {
            if expand {
                if let Some(outcome) = self.expand(key, ticket) {
                    if matches!(outcome, WidgetOutcome::DirectoryRequested { .. }) {
                        ticket = ticket.checked_add(1).expect("directory tickets exhausted");
                    }
                    outcomes.push(outcome);
                }
            } else if self.expanded.contains(&key) {
                outcomes.extend(self.collapse(key, scroll));
            }
        }
        self.scroll = scroll;
        self.follow_cursor = true;
        outcomes
    }

    fn select(&mut self, key: Key, scroll: usize) -> Option<WidgetOutcome> {
        self.cursor = Some(key);
        self.scroll = scroll;
        self.follow_cursor = true;
        Some(WidgetOutcome::Cursor { item: self.cursor })
    }

    fn displayed_offset(&self, visible: &[Visible<'_>], rows: u16) -> usize {
        let height = usize::from(rows);
        let max = visible.len().saturating_sub(height);
        let scroll = self.scroll.min(max);
        if self.follow_cursor
            && let Some(index) = visible
                .iter()
                .position(|row| Some(row.entry.key) == self.cursor)
        {
            return scroll.min(index).max((index + 1).saturating_sub(height));
        }
        scroll
    }

    fn collapse(&mut self, key: Key, scroll: usize) -> Option<WidgetOutcome> {
        self.expanded.remove(&key);
        self.scroll = scroll;
        self.follow_cursor = true;
        Some(WidgetOutcome::TreeExpanded {
            item: key,
            expanded: false,
        })
    }

    fn expand(&mut self, key: Key, ticket: u64) -> Option<WidgetOutcome> {
        let entry = find_mut(&mut self.entries, key)?;
        if matches!(entry.children, NodeChildren::Leaf) {
            return None;
        }
        self.expanded.insert(key);
        if let NodeChildren::Directory(path) | NodeChildren::Failed { path, .. } = &entry.children {
            let path = path.clone();
            entry.children = NodeChildren::Pending {
                path: path.clone(),
                ticket,
            };
            return Some(WidgetOutcome::DirectoryRequested {
                item: key,
                path,
                ticket,
            });
        }
        Some(WidgetOutcome::TreeExpanded {
            item: key,
            expanded: true,
        })
    }

    pub(crate) fn finish(
        &mut self,
        ticket: u64,
        result: Result<Vec<TreeEntry>, String>,
    ) -> Result<bool, ()> {
        fn pending(entries: &[TreeNode], expected: u64) -> Option<(Key, &str)> {
            for entry in entries {
                if let NodeChildren::Pending { path, ticket } = &entry.children
                    && *ticket == expected
                {
                    return Some((entry.key, path));
                }
                if let Some(found) = pending(entry.children.entries(), expected) {
                    return Some(found);
                }
            }
            None
        }
        let Some((key, path)) = pending(&self.entries, ticket) else {
            return Ok(false);
        };
        let path = path.to_owned();
        let replacement = match result {
            Ok(entries) => {
                let entries = nodes(entries);
                let mut keys = HashSet::new();
                if !collect_keys(&self.entries, &mut keys) || !collect_keys(&entries, &mut keys) {
                    return Err(());
                }
                NodeChildren::Loaded { path, entries }
            }
            Err(message) => NodeChildren::Failed { path, message },
        };
        find_mut(&mut self.entries, key)
            .expect("pending entry exists")
            .children = replacement;
        Ok(true)
    }

    fn entry_spans(&self, visible: &Visible<'_>, style: TextStyle) -> Vec<AttributedTextSpan> {
        let [indent, marker, name, suffix] = self.entry_segments(visible);
        let prefix = format!("{indent}{marker} ");
        match self.styled_labels.get(&visible.entry.key) {
            Some(text) => {
                let mut spans = vec![label::plain(prefix, style)];
                spans.extend(label::with_state(label::first_line(text, false), style));
                if !suffix.is_empty() {
                    spans.push(label::plain(suffix, style));
                }
                spans
            }
            None => vec![label::plain(format!("{prefix}{name}{suffix}"), style)],
        }
    }

    /// Indentation, marker, first label line and status suffix of one row.
    fn entry_segments<'a>(&self, visible: &Visible<'a>) -> [std::borrow::Cow<'a, str>; 4] {
        let entry = visible.entry;
        let expanded = self.expanded.contains(&entry.key);
        let marker = match entry.children {
            NodeChildren::Leaf => "·",
            _ if expanded => "▾",
            _ => "▸",
        };
        let suffix = match (&entry.children, expanded) {
            (NodeChildren::Pending { .. }, true) => " (loading)".to_owned(),
            (NodeChildren::Failed { message, .. }, true) => {
                let first_line = message.lines().next().unwrap_or("");
                format!(" (error: {first_line})")
            }
            _ => String::new(),
        };
        [
            "  ".repeat(visible.depth).into(),
            marker.into(),
            entry.label.lines().next().unwrap_or("").into(),
            suffix.into(),
        ]
    }

    /// Two-cell guide units for each indentation level of the visible row at `index`.
    fn guides(visible: &[Visible<'_>], index: usize) -> String {
        let row = &visible[index];
        let mut units = Vec::with_capacity(row.depth);
        if row.depth > 0 {
            units.push(if row.last { "└─" } else { "├─" });
        }
        let mut parent = row.parent;
        let mut position = index;
        while let Some(key) = parent {
            let Some(ancestor) = visible[..position]
                .iter()
                .rposition(|candidate| candidate.entry.key == key)
            else {
                break;
            };
            if visible[ancestor].depth == 0 {
                break;
            }
            units.push(if visible[ancestor].last { "  " } else { "│ " });
            parent = visible[ancestor].parent;
            position = ancestor;
        }
        units.reverse();
        units.concat()
    }

    /// Display the tree with stylesheet guide and directory label parts.
    ///
    /// Guides replace the two-cell indentation units only when the tree's
    /// stylesheet declares a `tree-guide` part, so row widths and hits stay put.
    pub(crate) fn display_parts(
        &self,
        focused: bool,
        allocated_rows: u16,
        parts: &WidgetParts,
    ) -> AttributedRichText {
        let rows = self.rows.min(allocated_rows);
        let visible = self.visible();
        let scroll = self.displayed_offset(&visible, rows);
        let mut spans: Vec<AttributedTextSpan> = Vec::new();
        for index in (scroll..visible.len()).take(usize::from(rows)) {
            if index > scroll {
                spans.push(TextSpan::plain("\n").into());
            }
            let row = &visible[index];
            let current = focused && self.cursor == Some(row.entry.key);
            let base = PartStyle::from(Self::row_style(current));
            let base = match parts.get(Part::TreeCursor) {
                Some(cursor) if current => cursor.over(base),
                _ => base,
            };
            let [indent, marker, name, suffix] = self.entry_segments(row);
            match parts.get(Part::TreeGuide) {
                Some(guide) if row.depth > 0 => {
                    spans.push(guide.over(base).span(Self::guides(&visible, index)));
                }
                _ if !indent.is_empty() => spans.push(base.span(indent)),
                _ => {}
            }
            let branch = !matches!(row.entry.children, NodeChildren::Leaf);
            let listed = row.listed || row.entry.children.directory_path().is_some();
            let kind = listed.then(|| {
                PartStyle::layer(
                    parts.get(if branch {
                        Part::TreeFolder
                    } else {
                        Part::TreeFile
                    }),
                    base,
                )
            });
            let hidden = |style: PartStyle| match parts.get(Part::TreeHidden) {
                Some(hidden) if listed && name.starts_with('.') => hidden.over(style),
                _ => style,
            };
            let named = hidden(kind.unwrap_or(base));
            spans.push(named.span(format!("{marker} ")));
            if let Some(text) = self.styled_labels.get(&row.entry.key) {
                // A styled label keeps its own spans under the row's name part.
                let styled = label::first_line(text, false);
                spans.extend(PartStyle::paint_over(Some(named), styled));
                if !suffix.is_empty() {
                    spans.push(base.span(suffix));
                }
                continue;
            }
            let extension = (listed && !branch)
                .then(|| name.rfind('.').filter(|&dot| dot > 0))
                .flatten();
            match (extension, parts.get(Part::TreeExtension)) {
                (Some(dot), Some(part)) => {
                    spans.push(named.span(&name[..dot]));
                    spans.push(hidden(part.over(kind.unwrap_or(base))).span(&name[dot..]));
                }
                _ => spans.push(named.span(name)),
            }
            if !suffix.is_empty() {
                spans.push(base.span(suffix));
            }
        }
        AttributedRichText::new(spans)
            .with_flow(crate::TextAlign::default(), TextOverflow::Clip)
            .with_viewport(0, 0, Some(rows))
    }

    fn row_style(current: bool) -> TextStyle {
        {
            let mut value = TextStyle::new();
            value.foreground = current.then_some(Color::BrightCyan);
            value.bold = current.then_some(true);
            value
        }
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        self.visible()
            .iter()
            .map(|entry| label::columns(&self.entry_spans(entry, TextStyle::default())))
            .max()
            .unwrap_or(0)
    }

    /// The entry shown on a visible row.
    pub(crate) fn entry_at_row(&self, row: u16, allocated_rows: u16) -> Option<Key> {
        let rows = self.rows.min(allocated_rows);
        if row >= rows {
            return None;
        }
        let visible = self.visible();
        let scroll = self.displayed_offset(&visible, rows);
        visible
            .get(scroll + usize::from(row))
            .map(|row| row.entry.key)
    }

    pub(crate) fn has_styled_labels(&self) -> bool {
        !self.styled_labels.is_empty()
    }

    /// The rows arranged in `allocated_rows`, with each entry's label, level,
    /// position among its siblings and expansion, for the semantic tree.
    pub(crate) fn accessible_rows(
        &self,
        allocated_rows: u16,
    ) -> Vec<crate::accessibility::TreeRow> {
        let rows = self.rows.min(allocated_rows);
        let visible = self.visible();
        let mut sizes: std::collections::HashMap<Option<Key>, u64> =
            std::collections::HashMap::new();
        let positions: Vec<u64> = visible
            .iter()
            .map(|row| {
                let size = sizes.entry(row.parent).or_insert(0);
                *size += 1;
                *size
            })
            .collect();
        let scroll = self.displayed_offset(&visible, rows);
        (scroll..visible.len())
            .take(usize::from(rows))
            .map(|index| {
                let row = &visible[index];
                let label = self
                    .styled_labels
                    .get(&row.entry.key)
                    .map_or_else(|| row.entry.label.clone(), crate::accessibility::plain_text);
                crate::accessibility::TreeRow {
                    key: row.entry.key,
                    label,
                    level: u32::try_from(row.depth + 1).unwrap_or(u32::MAX),
                    position: [positions[index], sizes[&row.parent]],
                    expanded: (!matches!(row.entry.children, NodeChildren::Leaf))
                        .then(|| self.expanded.contains(&row.entry.key)),
                }
            })
            .collect()
    }

    pub(crate) fn display(&self, focused: bool, allocated_rows: u16) -> RichText {
        self.display_attributed(focused, allocated_rows).into_text()
    }

    pub(crate) fn display_attributed(
        &self,
        focused: bool,
        allocated_rows: u16,
    ) -> AttributedRichText {
        let rows = self.rows.min(allocated_rows);
        let visible = self.visible();
        let scroll = self.displayed_offset(&visible, rows);
        let mut spans = Vec::new();
        for (index, visible) in visible
            .iter()
            .skip(scroll)
            .take(usize::from(rows))
            .enumerate()
        {
            if index > 0 {
                spans.push(TextSpan::plain("\n").into());
            }
            let current = focused && self.cursor == Some(visible.entry.key);
            spans.extend(self.entry_spans(visible, Self::row_style(current)));
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(rows))
    }
}

fn branch_target(visible: &[Visible<'_>], index: usize, key: &KeySymbol) -> Option<usize> {
    let owner = visible[index].parent;
    let parent = owner.and_then(|key| visible.iter().position(|row| row.entry.key == key));
    let next_sibling = |from: usize| {
        visible[from + 1..]
            .iter()
            .position(|row| row.parent == visible[from].parent)
            .map(|offset| from + 1 + offset)
    };
    let next_branch = || parent.map(|from| next_sibling(from).unwrap_or(0));
    match key {
        KeySymbol::Left => parent,
        KeySymbol::Right => next_branch(),
        KeySymbol::Up => Some(
            visible[..index]
                .iter()
                .rposition(|row| row.parent == owner)
                .or(parent)
                .unwrap_or(0),
        ),
        KeySymbol::Down => next_sibling(index).or_else(next_branch),
        _ => None,
    }
}

fn expandable(node: &TreeNode) -> bool {
    !matches!(node.children, NodeChildren::Leaf)
}

fn collect_keys(entries: &[TreeNode], keys: &mut HashSet<Key>) -> bool {
    entries
        .iter()
        .all(|entry| keys.insert(entry.key) && collect_keys(entry.children.entries(), keys))
}

fn find(entries: &[TreeNode], key: Key) -> Option<&TreeNode> {
    entries.iter().find_map(|entry| {
        if entry.key == key {
            Some(entry)
        } else {
            find(entry.children.entries(), key)
        }
    })
}

fn find_mut(entries: &mut [TreeNode], key: Key) -> Option<&mut TreeNode> {
    entries.iter_mut().find_map(|entry| {
        if entry.key == key {
            Some(entry)
        } else {
            find_mut(entry.children.entries_mut(), key)
        }
    })
}
