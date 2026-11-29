//! Keyed tree and application-supplied directory entries.

use std::collections::{BTreeSet, HashSet};

use serde::Deserialize;

use crate::{
    Color, Key, KeySymbol, RichText, TextOverflow, TextSpan, TextStyle, WidgetOutcome,
    widget::ScrollMovement,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreeEntry {
    pub key: Key,
    pub label: String,
    #[serde(default)]
    pub children: TreeChildren,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeChildren {
    #[default]
    Leaf,
    Branch(Vec<TreeEntry>),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    entries: Vec<TreeNode>,
    expanded: BTreeSet<Key>,
    cursor: Option<Key>,
    scroll: usize,
    pub rows: u16,
}

struct Visible<'a> {
    entry: &'a TreeNode,
    parent: Option<Key>,
    depth: usize,
}

impl Tree {
    pub fn new(entries: Vec<TreeEntry>, rows: u16) -> Self {
        let entries = nodes(entries);
        let cursor = entries.first().map(|entry| entry.key);
        Self {
            entries,
            expanded: BTreeSet::new(),
            cursor,
            scroll: 0,
            rows: rows.max(1),
        }
    }

    pub fn cursor(&self) -> Option<Key> {
        self.cursor
    }

    pub fn expanded(&self) -> impl Iterator<Item = Key> + '_ {
        self.expanded.iter().copied()
    }

    pub(crate) fn valid(&self) -> bool {
        collect_keys(&self.entries, &mut HashSet::new())
    }

    fn visible(&self) -> Vec<Visible<'_>> {
        fn visit<'a>(
            entries: &'a [TreeNode],
            expanded: &BTreeSet<Key>,
            parent: Option<Key>,
            depth: usize,
            out: &mut Vec<Visible<'a>>,
        ) {
            for entry in entries {
                out.push(Visible {
                    entry,
                    parent,
                    depth,
                });
                if expanded.contains(&entry.key) {
                    visit(
                        entry.children.entries(),
                        expanded,
                        Some(entry.key),
                        depth + 1,
                        out,
                    );
                }
            }
        }
        let mut out = Vec::new();
        visit(&self.entries, &self.expanded, None, 0, &mut out);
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
        self.reveal_cursor();
    }

    pub(crate) fn key(&mut self, key: &KeySymbol, ticket: u64) -> Option<WidgetOutcome> {
        let cursor = self.cursor?;
        let visible = self.visible();
        let index = visible.iter().position(|row| row.entry.key == cursor)?;
        match key {
            KeySymbol::Up => self.select(visible[index.saturating_sub(1)].entry.key),
            KeySymbol::Down => self.select(visible[(index + 1).min(visible.len() - 1)].entry.key),
            KeySymbol::Home => self.select(visible.first()?.entry.key),
            KeySymbol::End => self.select(visible.last()?.entry.key),
            KeySymbol::Left if !self.expanded.contains(&cursor) => {
                self.select(visible[index].parent?)
            }
            KeySymbol::Left => self.collapse(cursor),
            KeySymbol::Right if self.expanded.contains(&cursor) => {
                self.select(visible[index].entry.children.entries().first()?.key)
            }
            KeySymbol::Right => self.expand(cursor, ticket),
            KeySymbol::Enter if matches!(visible[index].entry.children, NodeChildren::Leaf) => {
                Some(WidgetOutcome::Activated { item: cursor })
            }
            KeySymbol::Enter if self.expanded.contains(&cursor) => self.collapse(cursor),
            KeySymbol::Enter => self.expand(cursor, ticket),
            _ => None,
        }
    }

    pub(crate) fn click(&mut self, row: u16) -> Option<WidgetOutcome> {
        let key = self
            .visible()
            .get(self.scroll + usize::from(row))?
            .entry
            .key;
        self.select(key)
    }

    pub(crate) fn wheel(&mut self, distance: i8) -> ScrollMovement {
        let max = self.visible().len().saturating_sub(usize::from(self.rows));
        let before = self.scroll.min(max);
        self.scroll = before.saturating_add_signed(isize::from(distance)).min(max);
        ScrollMovement {
            before: (0, before),
            after: (0, self.scroll),
        }
    }

    fn select(&mut self, key: Key) -> Option<WidgetOutcome> {
        self.cursor = Some(key);
        self.reveal_cursor();
        Some(WidgetOutcome::Cursor { item: self.cursor })
    }

    fn reveal_cursor(&mut self) {
        let visible = self.visible();
        let height = usize::from(self.rows);
        let max = visible.len().saturating_sub(height);
        let index = visible
            .iter()
            .position(|row| Some(row.entry.key) == self.cursor);
        self.scroll = self.scroll.min(max);
        if let Some(index) = index {
            self.scroll = self
                .scroll
                .min(index)
                .max((index + 1).saturating_sub(height));
        }
    }

    fn collapse(&mut self, key: Key) -> Option<WidgetOutcome> {
        self.expanded.remove(&key);
        self.reveal_cursor();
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

    fn entry_text(&self, visible: &Visible<'_>) -> String {
        let entry = visible.entry;
        let expanded = self.expanded.contains(&entry.key);
        let marker = match entry.children {
            NodeChildren::Leaf => "·",
            _ if expanded => "▾",
            _ => "▸",
        };
        let suffix = match (&entry.children, expanded) {
            (NodeChildren::Pending { .. }, true) => " (loading)".to_owned(),
            (NodeChildren::Failed { message, .. }, true) => format!(" (error: {message})"),
            _ => String::new(),
        };
        format!(
            "{}{marker} {}{suffix}",
            "  ".repeat(visible.depth),
            entry.label
        )
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        self.visible()
            .iter()
            .map(|entry| crate::render::text_columns(&self.entry_text(entry)))
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn display(&self, focused: bool) -> RichText {
        let mut spans = Vec::new();
        for (index, visible) in self
            .visible()
            .iter()
            .skip(self.scroll)
            .take(usize::from(self.rows))
            .enumerate()
        {
            if index > 0 {
                spans.push(TextSpan::plain("\n"));
            }
            let current = focused && self.cursor == Some(visible.entry.key);
            spans.push(TextSpan::plain(self.entry_text(visible)).styled(TextStyle {
                foreground: current.then_some(Color::Cyan),
                bold: current.then_some(true),
                ..TextStyle::default()
            }));
        }
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(self.rows),
            ..RichText::default()
        }
    }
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
