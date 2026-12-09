//! The linear screen-reader rendering of a semantic tree.

use super::{AccessibilityTree, AccessibleNode, Checked, Role};

/// The words that describe a node's value and states, in reading order.
fn state_words(node: &AccessibleNode) -> Vec<String> {
    let states = &node.states;
    let mut words = Vec::new();
    if let Some(checked) = states.checked {
        words.push(
            match checked {
                Checked::True => "checked",
                Checked::False => "not checked",
                Checked::Mixed => "partially checked",
            }
            .to_owned(),
        );
    }
    if let Some(expanded) = states.expanded {
        words.push(if expanded { "expanded" } else { "collapsed" }.to_owned());
    }
    if states.selected == Some(true) {
        words.push("selected".to_owned());
    }
    if states.pressed == Some(true) {
        words.push("pressed".to_owned());
    }
    for (set, word) in [
        (states.disabled, "disabled"),
        (states.read_only, "read only"),
        (states.required, "required"),
        (states.invalid, "invalid"),
        (states.busy, "busy"),
        (states.multiselectable, "multiselectable"),
    ] {
        if set {
            words.push(word.to_owned());
        }
    }
    words
}

/// The most characters of a value an outline line carries.
const VALUE_LIMIT: usize = 80;

/// A value on one line: whitespace runs collapse to one space, and a long
/// value ends with an ellipsis.
fn one_line(value: &str) -> String {
    let line = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= VALUE_LIMIT {
        return line;
    }
    let mut short: String = line.chars().take(VALUE_LIMIT - 1).collect();
    short.push('…');
    short
}

/// `<role> <name>, <value>, <states>` for one node.
pub(crate) fn describe(node: &AccessibleNode) -> String {
    let role = node
        .role_description
        .as_deref()
        .unwrap_or(node.role.as_str());
    let mut line = role.to_owned();
    if let Some(name) = node.name.as_deref().filter(|name| !name.is_empty()) {
        line.push(' ');
        line.push_str(name);
    }
    let mut parts = Vec::new();
    if let Some(value) = node
        .value_text()
        .map(|value| one_line(&value))
        .filter(|value| !value.is_empty() && Some(value.as_str()) != node.name.as_deref())
    {
        parts.push(value);
    }
    parts.extend(state_words(node));
    if node.role == Role::Treeitem
        && let Some(level) = node.level
    {
        parts.push(format!("level {level}"));
    }
    for part in parts {
        line.push_str(", ");
        line.push_str(&part);
    }
    line
}

/// One outline line for a landmark, heading or control, or `None` for a node
/// the outline skips.
fn outline_line(node: &AccessibleNode) -> Option<String> {
    if node.role == Role::Heading {
        let level = node
            .level
            .map_or_else(String::new, |level| format!(" level {level}"));
        return Some(format!(
            "heading{level}: {}",
            node.name.as_deref().unwrap_or_default()
        ));
    }
    if node.states.focusable {
        return Some(describe(node));
    }
    if node.role.landmark() {
        let role = node
            .role_description
            .as_deref()
            .unwrap_or(node.role.as_str());
        return Some(match node.name.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => format!("{role}: {name}"),
            None => role.to_owned(),
        });
    }
    None
}

/// The focus line: the focused node with its position among the controls,
/// or within its set for an active descendant such as a list option.
pub(crate) fn focus_line(tree: &AccessibilityTree) -> Option<String> {
    let active = tree.node(tree.active.as_deref()?)?;
    let mut line = describe(active);
    if active.states.focusable {
        let controls: Vec<&str> = tree
            .nodes
            .iter()
            .filter(|node| node.states.focusable)
            .map(|node| node.id.as_str())
            .collect();
        if let Some(index) = controls.iter().position(|id| *id == active.id) {
            line.push_str(&format!(", {} of {} controls", index + 1, controls.len()));
        }
    } else if let Some([position, size]) = active.position {
        line.push_str(&format!(", {position} of {size}"));
    }
    Some(line)
}

/// The linear rendering: the screen title, one outline line per landmark,
/// heading and control in reading order, and the focus line.
pub(crate) fn render(tree: &AccessibilityTree, width: Option<u16>) -> String {
    let mut lines = Vec::new();
    if let Some(root) = tree.nodes.first() {
        lines.push(format!(
            "Screen: {}",
            root.name.as_deref().unwrap_or_default()
        ));
    }
    lines.extend(tree.nodes.iter().skip(1).filter_map(outline_line));
    if let Some(focus) = focus_line(tree) {
        lines.push(format!("Focus: {focus}"));
    }
    let mut text = String::new();
    for line in lines {
        for wrapped in wrap(&line, width) {
            text.push_str(&wrapped);
            text.push('\n');
        }
    }
    text
}

/// Wrap `line` at spaces to at most `width` characters, breaking words that
/// are longer than a line.
fn wrap(line: &str, width: Option<u16>) -> Vec<String> {
    let Some(width) = width.map(usize::from).filter(|&width| width > 0) else {
        return vec![line.to_owned()];
    };
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut count = 0;
    for word in line.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        if count > 0 && count + 1 + word.len() > width {
            lines.push(std::mem::take(&mut current));
            count = 0;
        }
        if count > 0 {
            current.push(' ');
            count += 1;
        }
        while count + word.len() > width {
            let rest = word.split_off(width - count);
            current.extend(word);
            lines.push(std::mem::take(&mut current));
            count = 0;
            word = rest;
        }
        count += word.len();
        current.extend(word);
    }
    lines.push(current);
    lines
}

#[cfg(test)]
mod tests {
    use super::wrap;

    #[test]
    fn wraps_at_spaces_and_breaks_long_words() {
        assert_eq!(wrap("button Save", None), ["button Save"]);
        assert_eq!(
            wrap("button Save changes", Some(11)),
            ["button Save", "changes"]
        );
        assert_eq!(wrap("abcdefghij", Some(4)), ["abcd", "efgh", "ij"]);
    }
}
