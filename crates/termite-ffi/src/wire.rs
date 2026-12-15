// The legacy C view (`termite_inject`, `termite_poll`) keeps the basic input model for the life of ABI 1; Rust removed it from its public API in 0.7.

use std::{slice, str};
use termite::{Color, Event, LegacyInput, Node, Size, Style};

use super::{Fallible, INVALID_ARGUMENT, INVALID_UTF8, INVALID_VIEW};

/// One node of a view in `termite_submit`'s flat, parent-first array.
#[repr(C)]
pub struct TermiteNode {
    /// The node's key.
    pub key: u64,
    /// The action a button reports.
    pub action: u64,
    /// The node's UTF-8 text; may be null when `text_length` is zero.
    pub text: *const u8,
    /// The text's length in bytes.
    pub text_length: u32,
    /// The index of the parent container in the array, or `u32::MAX` for the root.
    pub parent: u32,
    /// `TERMITE_ROW`, `TERMITE_COLUMN`, `TERMITE_LABEL` or `TERMITE_BUTTON`.
    pub kind: u32,
    /// `TERMITE_DISABLED` and `TERMITE_STYLED` bits.
    pub flags: u32,
    /// The style, used when `TERMITE_STYLED` is set.
    pub style: TermiteStyle,
}

/// A node style. Color codes: 0 default, 1 white, 2 cyan, `0x100 | index`, `0x01RRGGBB`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TermiteStyle {
    /// The text color code.
    pub foreground: u32,
    /// The background color code.
    pub background: u32,
    /// 1 for bold, 0 for normal; other values are rejected.
    pub bold: u32,
}

/// An event `termite_poll` writes.
#[repr(C)]
pub struct TermiteEvent {
    /// The pressed button's action for `TERMITE_ACTION`, or the component key for `TERMITE_TARGETED`.
    pub action: u64,
    /// `TERMITE_IDLE` through `TERMITE_TARGETED`.
    pub kind: u32,
    /// The new width, for `TERMITE_RESIZED`.
    pub columns: u16,
    /// The new height, for `TERMITE_RESIZED`.
    pub rows: u16,
}

// ABI 1 freezes these layouts (docs/stability.md). They match the structs in
// termite.h, which tests/c/abi_layout.c asserts from the C side, and the
// ctypes structures of the Python binding (tests/python/test_public_api.py).
// A change here breaks every compiled client, so the build fails instead.
const _: () = {
    use std::mem::{align_of, offset_of, size_of};
    assert!(size_of::<TermiteStyle>() == 12 && align_of::<TermiteStyle>() == 4);
    assert!(offset_of!(TermiteStyle, foreground) == 0);
    assert!(offset_of!(TermiteStyle, background) == 4);
    assert!(offset_of!(TermiteStyle, bold) == 8);

    assert!(size_of::<TermiteEvent>() == 16);
    assert!(offset_of!(TermiteEvent, action) == 0);
    assert!(offset_of!(TermiteEvent, kind) == 8);
    assert!(offset_of!(TermiteEvent, columns) == 12);
    assert!(offset_of!(TermiteEvent, rows) == 14);

    let pointer = size_of::<*const u8>();
    assert!(offset_of!(TermiteNode, key) == 0);
    assert!(offset_of!(TermiteNode, action) == 8);
    assert!(offset_of!(TermiteNode, text) == 16);
    assert!(offset_of!(TermiteNode, text_length) == 16 + pointer);
    assert!(offset_of!(TermiteNode, parent) == 20 + pointer);
    assert!(offset_of!(TermiteNode, kind) == 24 + pointer);
    assert!(offset_of!(TermiteNode, flags) == 28 + pointer);
    assert!(offset_of!(TermiteNode, style) == 32 + pointer);
    let unpadded = 44 + pointer;
    let align = align_of::<TermiteNode>();
    assert!(align == align_of::<u64>());
    assert!(size_of::<TermiteNode>() == unpadded.div_ceil(align) * align);
    if pointer == 8 {
        assert!(size_of::<TermiteNode>() == 56);
    }
};

const MAX_NODES: u32 = 65_536;
const MAX_TEXT_BYTES: usize = 1_048_576;

pub(crate) unsafe fn tree(pointer: *const TermiteNode, count: u32) -> Fallible<Node> {
    if pointer.is_null() || count == 0 || count > MAX_NODES {
        return Err(INVALID_ARGUMENT);
    }
    let nodes = unsafe { slice::from_raw_parts(pointer, count as usize) };
    let mut depths = vec![0; nodes.len()];
    let mut total_text = 0usize;
    for (index, node) in nodes.iter().enumerate() {
        if index == 0 {
            if node.parent != u32::MAX {
                return Err(INVALID_VIEW);
            }
        } else {
            let parent = node.parent as usize;
            if parent >= index || !matches!(nodes[parent].kind, 1 | 2) {
                return Err(INVALID_VIEW);
            }
            depths[index] = depths[parent] + 1;
            if depths[index] >= 128 {
                return Err(INVALID_VIEW);
            }
        }
        total_text = total_text
            .checked_add(node.text_length as usize)
            .ok_or(INVALID_VIEW)?;
        if total_text > MAX_TEXT_BYTES {
            return Err(INVALID_VIEW);
        }
    }

    let mut children: Vec<Vec<Node>> = (0..count).map(|_| Vec::new()).collect();
    for (index, node) in nodes.iter().enumerate().rev() {
        let subtree = unsafe { build_node(node, &mut children[index]) }?;
        if index == 0 {
            return Ok(subtree);
        }
        children[node.parent as usize].push(subtree);
    }
    Err(INVALID_VIEW)
}

unsafe fn build_node(node: &TermiteNode, children: &mut Vec<Node>) -> Fallible<Node> {
    if node.flags & !3 != 0 {
        return Err(INVALID_VIEW);
    }
    let mut result = match node.kind {
        1 | 2 => {
            children.reverse();
            let children = std::mem::take(children);
            if node.kind == 1 {
                Node::row(node.key, children)
            } else {
                Node::column(node.key, children)
            }
        }
        3 | 4 => {
            let text = if node.text_length == 0 {
                ""
            } else {
                if node.text.is_null() {
                    return Err(INVALID_ARGUMENT);
                }
                let bytes = unsafe { slice::from_raw_parts(node.text, node.text_length as usize) };
                str::from_utf8(bytes).map_err(|_| INVALID_UTF8)?
            };
            if node.kind == 3 {
                Node::label(node.key, text)
            } else {
                Node::button(node.key, text, node.action)
            }
        }
        _ => return Err(INVALID_VIEW),
    };
    if node.flags & 1 != 0 {
        result = result.disabled();
    }
    if node.flags & 2 != 0 {
        if node.style.bold > 1 {
            return Err(INVALID_ARGUMENT);
        }
        result = result.with_style(
            Style::new()
                .with_foreground(decode_color(node.style.foreground)?)
                .with_background(decode_color(node.style.background)?)
                .with_bold(node.style.bold == 1),
        );
    }
    Ok(result)
}

fn decode_color(value: u32) -> Fallible<Color> {
    match value {
        0 => Ok(Color::Default),
        1 => Ok(Color::BrightWhite),
        2 => Ok(Color::BrightCyan),
        0x100..=0x1ff => Ok(Color::Indexed(value as u8)),
        0x01000000..=0x01ffffff => Ok(Color::Rgb(
            (value >> 16) as u8,
            (value >> 8) as u8,
            value as u8,
        )),
        _ => Err(INVALID_ARGUMENT),
    }
}

pub(crate) fn input(kind: u32, columns: u16, rows: u16) -> Fallible<LegacyInput> {
    match kind {
        1 => Ok(LegacyInput::Tab),
        2 => Ok(LegacyInput::BackTab),
        3 => Ok(LegacyInput::Enter),
        4 => Ok(LegacyInput::Escape),
        5 => Ok(LegacyInput::Interrupt),
        6 => Ok(LegacyInput::Resize(Size::new(columns, rows))),
        7 => Ok(LegacyInput::Pointer {
            column: columns,
            row: rows,
        }),
        _ => Err(INVALID_ARGUMENT),
    }
}

pub(crate) fn event(event: Event) -> TermiteEvent {
    let (kind, action, size) = match event {
        Event::Idle => (0, 0, Size::new(0, 0)),
        Event::Updated => (1, 0, Size::new(0, 0)),
        Event::Resized(size) => (2, 0, size),
        Event::Action(action) => (3, action, Size::new(0, 0)),
        Event::Quit => (4, 0, Size::new(0, 0)),
        Event::Targeted(key) => (5, key, Size::new(0, 0)),
        // The ABI 1.0 event struct has no kind for later events; they read as idle.
        _ => (0, 0, Size::new(0, 0)),
    };
    TermiteEvent {
        action,
        kind,
        columns: size.columns,
        rows: size.rows,
    }
}
