//! Oriented rules and formatted large digits.

use crate::{Error, Invalidation, Key, Session, ViewError, chrome::Chrome, view::Kind};

/// The axis a [`Rule`] is drawn along.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleOrientation {
    /// One row spanning the allocated width.
    #[default]
    Horizontal,
    /// One column spanning the allocated height.
    Vertical,
}

/// The glyph a [`Rule`] repeats. `blank` (also spelled `hidden` or `none`)
/// keeps the rule's box and paints only its background.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleStroke {
    /// `-` and `|`.
    Ascii,
    /// Dashed lines: `╍` and `╏`.
    Dashed,
    /// Double lines: `═` and `║`.
    Double,
    /// Heavy lines: `━` and `┃`.
    Heavy,
    /// Light lines: `─` and `│`.
    #[default]
    Solid,
    /// Full blocks: `█`.
    Thick,
    /// No glyph; only the background is painted.
    #[serde(alias = "hidden", alias = "none")]
    Blank,
}

/// An oriented line used to separate content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Rule {
    /// Whether the rule runs across or down.
    pub orientation: RuleOrientation,
    /// The glyph the rule repeats.
    pub stroke: RuleStroke,
}

impl Rule {
    /// A horizontal rule.
    pub const fn horizontal(stroke: RuleStroke) -> Self {
        Self {
            orientation: RuleOrientation::Horizontal,
            stroke,
        }
    }

    /// A vertical rule.
    pub const fn vertical(stroke: RuleStroke) -> Self {
        Self {
            orientation: RuleOrientation::Vertical,
            stroke,
        }
    }

    /// The glyph repeated along the rule.
    pub(crate) const fn glyph(self) -> char {
        let horizontal = matches!(self.orientation, RuleOrientation::Horizontal);
        match (self.stroke, horizontal) {
            (RuleStroke::Ascii, true) => '-',
            (RuleStroke::Ascii, false) => '|',
            (RuleStroke::Dashed, true) => '╍',
            (RuleStroke::Dashed, false) => '╏',
            (RuleStroke::Double, true) => '═',
            (RuleStroke::Double, false) => '║',
            (RuleStroke::Heavy, true) => '━',
            (RuleStroke::Heavy, false) => '┃',
            (RuleStroke::Solid, true) => '─',
            (RuleStroke::Solid, false) => '│',
            (RuleStroke::Thick, _) => '█',
            (RuleStroke::Blank, _) => ' ',
        }
    }

    /// Default margins `[top, right, bottom, left]` that apply to each side
    /// no stylesheet declaration sets.
    pub(crate) const fn default_margin(self) -> [i32; 4] {
        match self.orientation {
            RuleOrientation::Horizontal => [1, 0, 1, 0],
            RuleOrientation::Vertical => [0, 2, 0, 2],
        }
    }
}

/// A light three-row glyph, or `None` for a grapheme painted literally.
fn light_glyph(grapheme: &str) -> Option<[&'static str; 3]> {
    let mut chars = grapheme.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return None;
    };
    Some(match ch {
        '0' => ["┌─┐", "│ │", "└─┘"],
        '1' => [" ╷ ", " │ ", " ╵ "],
        '2' => ["╶─┐", "┌─┘", "└─╴"],
        '3' => ["╶─┐", " ─┤", "╶─┘"],
        '4' => ["╷ ╷", "└─┤", "  ╵"],
        '5' => ["┌─╴", "└─┐", "╶─┘"],
        '6' => ["┌─╴", "├─┐", "└─┘"],
        '7' => ["╶─┐", "  │", "  ╵"],
        '8' => ["┌─┐", "├─┤", "└─┘"],
        '9' => ["┌─┐", "└─┤", "╶─┘"],
        'A' | 'a' => ["┌─┐", "├─┤", "╵ ╵"],
        'B' | 'b' => ["╷  ", "├─┐", "└─┘"],
        'C' | 'c' => ["┌─╴", "│  ", "└─╴"],
        'D' | 'd' => ["  ╷", "┌─┤", "└─┘"],
        'E' | 'e' => ["┌─╴", "├─ ", "└─╴"],
        'F' | 'f' => ["┌─╴", "├─ ", "╵  "],
        '-' | '−' => ["   ", "───", "   "],
        '+' => [" ╷ ", "╶┼╴", " ╵ "],
        '=' => ["   ", "╶─╴", "╶─╴"],
        '×' | 'x' | '*' => ["╲ ╱", " ╳ ", "╱ ╲"],
        '/' => ["  ╱", " ╱ ", "╱  "],
        '%' => ["• ╱", " ╱ ", "╱ •"],
        '$' => ["┌┼╴", "└┼┐", "╶┼┘"],
        '€' => ["┌─╴", "┼─╴", "└─╴"],
        '£' => ["┌─╴", "┼─ ", "┴─╴"],
        '¥' => ["╷ ╷", "└┬┘", "╶┼╴"],
        '(' => ["┌", "│", "└"],
        ')' => ["┐", "│", "┘"],
        '.' => [" ", " ", "."],
        ',' => [" ", " ", ","],
        ':' => [" ", "•", "•"],
        ' ' => [" ", " ", " "],
        _ => return None,
    })
}

fn heavy(ch: char) -> char {
    match ch {
        '─' => '━',
        '│' => '┃',
        '┌' => '┏',
        '┐' => '┓',
        '└' => '┗',
        '┘' => '┛',
        '├' => '┣',
        '┤' => '┫',
        '┬' => '┳',
        '┴' => '┻',
        '┼' => '╋',
        '╷' => '╻',
        '╵' => '╹',
        '╶' => '╺',
        '╴' => '╸',
        other => other,
    }
}

/// The three painted rows of a large-digit display, with the source grapheme
/// each painted grapheme belongs to.
pub(crate) struct DigitsLayout {
    pub(crate) text: String,
    /// `(display byte offset, source byte offset)` for every display grapheme
    /// that belongs to a source grapheme, in display order. Gaps have none.
    pub(crate) sources: Vec<(usize, usize)>,
}

impl DigitsLayout {
    /// Map a display byte offset to its source grapheme.
    pub(crate) fn source(&self, display: usize) -> Option<usize> {
        let index = self
            .sources
            .binary_search_by_key(&display, |&(offset, _)| offset)
            .ok()?;
        Some(self.sources[index].1)
    }
}

/// Lay out `source` as three rows. Each supported grapheme uses its large
/// form, other graphemes are painted literally on the bottom row with blank
/// cells above, and one blank column separates neighbors. Every row has the
/// same display width.
pub(crate) fn digits_layout(source: &str, heavy_strokes: bool) -> DigitsLayout {
    let mut rows: [Vec<(String, Option<usize>)>; 3] = Default::default();
    let mut first = true;
    for (offset, grapheme, width) in crate::text_width::rendered(source) {
        if width == 0 {
            continue;
        }
        if !first {
            for row in &mut rows {
                row.push((" ".to_owned(), None));
            }
        }
        first = false;
        match light_glyph(grapheme) {
            Some(glyph) => {
                for (row, cells) in rows.iter_mut().zip(glyph) {
                    for ch in cells.chars() {
                        let ch = if heavy_strokes { heavy(ch) } else { ch };
                        row.push((ch.to_string(), Some(offset)));
                    }
                }
            }
            None => {
                for row in &mut rows[..2] {
                    for _ in 0..width {
                        row.push((" ".to_owned(), Some(offset)));
                    }
                }
                rows[2].push((grapheme.to_owned(), Some(offset)));
            }
        }
    }
    let mut text = String::new();
    let mut sources = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        for (cell, source) in row {
            if let Some(source) = source {
                sources.push((text.len(), source));
            }
            text.push_str(&cell);
        }
    }
    DigitsLayout { text, sources }
}

/// Whether `text` can be shown as formatted digits: every grapheme must
/// occupy at least one cell, so control characters are rejected.
pub(crate) fn valid_digits_text(text: &str) -> bool {
    use unicode_segmentation::UnicodeSegmentation;
    text.graphemes(true).all(|grapheme| {
        !grapheme.chars().any(char::is_control)
            && crate::text_width::rendered(grapheme).all(|(_, _, width)| width > 0)
    })
}

impl Session {
    /// Replace the text of a mounted digits display, switching it to the
    /// formatted string mode. Returns whether the displayed text changed.
    /// The component keeps its identity; layout is invalidated only when the
    /// measured width changes.
    pub fn set_digits(&mut self, key: Key, text: impl Into<String>) -> Result<bool, Error> {
        self.ensure_open()?;
        let text = text.into();
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let Kind::Chrome(chrome @ (Chrome::Digits(_) | Chrome::FormattedDigits(_))) =
            &mut node.kind
        else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if !valid_digits_text(&text) {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        let previous = match chrome {
            Chrome::Digits(value) => value.to_string(),
            Chrome::FormattedDigits(previous) => std::mem::take(previous),
            _ => unreachable!(),
        };
        let was_formatted = matches!(chrome, Chrome::FormattedDigits(_));
        let width = |text: &str| crate::render::text_columns(&digits_layout(text, false).text);
        let relayout = width(&previous) != width(&text);
        let changed = !was_formatted || previous != text;
        *chrome = Chrome::FormattedDigits(text);
        if relayout {
            self.invalidate(Invalidation::Layout);
        } else if changed {
            self.invalidate(Invalidation::Paint);
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_keeps_rows_aligned_with_wide_literals() {
        let layout = digits_layout("+7界", false);
        let rows: Vec<_> = layout.text.split('\n').collect();
        assert_eq!(rows, [" ╷  ╶─┐   ", "╶┼╴   │   ", " ╵    ╵ 界"]);
        assert_eq!(layout.source(0), Some(0));
        assert_eq!(layout.source(rows[0].len() + 1), Some(0));
    }

    #[test]
    fn heavy_strokes_replace_light_box_glyphs() {
        let layout = digits_layout("1", true);
        assert_eq!(layout.text, " ╻ \n ┃ \n ╹ ");
    }

    #[test]
    fn control_characters_are_rejected() {
        assert!(valid_digits_text("0012.5%"));
        assert!(valid_digits_text(""));
        assert!(!valid_digits_text("1\n2"));
        assert!(!valid_digits_text("\t"));
    }
}
