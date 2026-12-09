use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// A compiled field mask with editable slots and literal separators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputTemplate {
    cells: Vec<Cell>,
    blank: char,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Literal(char),
    Slot { kind: char, case: Case },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    Keep,
    Upper,
    Lower,
}

impl InputTemplate {
    /// Compile a template such as `(999) 999-9999`.
    ///
    /// `A`, `N`, `X`, `9`, `0`, `D`, `#`, `H` and `B` (or lowercase) are editable slots, `>` and `<` upper- or lowercase the slots after them and `!` stops that, `\` makes the next character literal, `;` followed by one character sets the blank shown in empty slots, and every other character is a literal separator.
    pub fn parse(source: &str) -> Result<Self, &'static str> {
        let mut characters = source.chars();
        let mut cells = Vec::new();
        let mut case = Case::Keep;
        let mut blank = ' ';
        while let Some(ch) = characters.next() {
            let cell = match ch {
                ';' => {
                    blank = characters.next().unwrap_or(' ');
                    if characters.next().is_some()
                        || blank.to_string().width() != 1
                        || blank.is_control()
                    {
                        return Err("template blank must be a single one-cell character");
                    }
                    break;
                }
                '\\' => Cell::Literal(characters.next().ok_or("template ends in an escape")?),
                '>' | '<' | '!' => {
                    case = match ch {
                        '>' => Case::Upper,
                        '<' => Case::Lower,
                        _ => Case::Keep,
                    };
                    continue;
                }
                'A' | 'a' | 'N' | 'n' | 'X' | 'x' | '9' | '0' | 'D' | 'd' | '#' | 'H' | 'h'
                | 'B' | 'b' => Cell::Slot { kind: ch, case },
                _ => Cell::Literal(ch),
            };
            if matches!(cell, Cell::Literal(ch) if ch.is_control() || ch.to_string().width() == 0) {
                return Err("template separators must be printable");
            }
            cells.push(cell);
        }
        if !cells.iter().any(|cell| matches!(cell, Cell::Slot { .. })) {
            return Err("template must have at least one editable slot");
        }
        let template = Self { cells, blank };
        if template.display("").graphemes(true).count() != template.cells.len() {
            return Err("template separators and blanks must occupy separate graphemes");
        }
        Ok(template)
    }

    pub(crate) fn complete(&self, value: &str) -> bool {
        let mut value = value.graphemes(true);
        self.cells.iter().all(|cell| {
            let grapheme = value.next();
            !matches!(cell, Cell::Slot { kind, .. } if kind.is_ascii_uppercase() || *kind == '9')
                || grapheme.is_some_and(|text| text != " ")
        })
    }

    pub(crate) fn display(&self, value: &str) -> String {
        self.display_with(value, "")
    }

    /// Format `value` for display, showing the grapheme at the same template
    /// position of `placeholder` in each empty editable slot.
    ///
    /// Slots beyond the placeholder, and placeholder graphemes that cannot
    /// occupy a cell on their own, show the blank marker. When a placeholder
    /// grapheme would join a neighbouring cell into one grapheme, the whole
    /// field falls back to blank markers so every display grapheme keeps
    /// addressing exactly one template position.
    pub(crate) fn display_with(&self, value: &str, placeholder: &str) -> String {
        let mut hints = placeholder.graphemes(true);
        let mut graphemes = value.graphemes(true);
        let mut shown = String::new();
        let mut hinted = false;
        for cell in &self.cells {
            let grapheme = graphemes.next();
            let hint = hints.next();
            match cell {
                Cell::Literal(ch) => shown.push(*ch),
                Cell::Slot { .. } => match grapheme {
                    Some(text) if text != " " => shown.push_str(text),
                    _ => match hint.filter(|hint| placeholder_glyph(hint)) {
                        Some(hint) => {
                            hinted = true;
                            shown.push_str(hint);
                        }
                        None => shown.push(self.blank),
                    },
                },
            }
        }
        if hinted && shown.graphemes(true).count() != self.cells.len() {
            return self.display(value);
        }
        shown
    }

    pub(crate) fn edit(
        &self,
        current: &str,
        range: Range<usize>,
        input: &str,
    ) -> Result<(String, usize), &'static str> {
        let start = current[..range.start].graphemes(true).count();
        let end = start + current[range].graphemes(true).count();
        let mut previous = current.graphemes(true);
        let mut values: Vec<String> = self
            .cells
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                let old = previous.next();
                match cell {
                    Cell::Literal(ch) => ch.to_string(),
                    Cell::Slot { .. } if (start..end).contains(&index) => " ".into(),
                    Cell::Slot { .. } => old.unwrap_or(" ").into(),
                }
            })
            .collect();
        let mut position = start;
        for grapheme in input.graphemes(true) {
            let mut literal_consumed = false;
            while let Some(Cell::Literal(ch)) = self.cells.get(position) {
                position += 1;
                if grapheme.starts_with(*ch) && grapheme.chars().count() == 1 {
                    literal_consumed = true;
                    break;
                }
            }
            if literal_consumed {
                continue;
            }
            let Some(Cell::Slot { kind, case }) = self.cells.get(position) else {
                return Err("input exceeds the template");
            };
            let replacement = if grapheme == " " {
                " ".into()
            } else {
                if !matches_slot(*kind, grapheme) {
                    return Err("input does not match the template slot");
                }
                match case {
                    Case::Keep => grapheme.into(),
                    Case::Upper => grapheme.to_uppercase(),
                    Case::Lower => grapheme.to_lowercase(),
                }
            };
            if replacement.graphemes(true).count() != 1 {
                return Err("case conversion does not fit one template slot");
            }
            values[position] = replacement;
            position += 1;
        }
        let filled = values
            .iter()
            .zip(&self.cells)
            .rposition(|(text, cell)| matches!(cell, Cell::Slot { .. }) && text != " ");
        let Some(filled) = filled else {
            return Ok((String::new(), 0));
        };
        let end = self.next_editable(filled + 1);
        let position = self.next_editable(position).min(end);
        let cursor = values[..position].iter().map(String::len).sum();
        let value: String = values[..end].concat();
        if value.graphemes(true).count() != end
            || self.display(&value).graphemes(true).count() != self.cells.len()
        {
            return Err("input joins adjacent template slots");
        }
        Ok((value, cursor))
    }

    pub(crate) fn editable(&self, index: usize) -> bool {
        matches!(self.cells.get(index), Some(Cell::Slot { .. }))
    }

    pub(crate) fn next_editable(&self, mut index: usize) -> usize {
        while matches!(self.cells.get(index), Some(Cell::Literal(_))) {
            index += 1;
        }
        index
    }

    /// Cell indices that start a run of editable slots.
    pub(crate) fn group_starts(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        (0..self.cells.len())
            .filter(|&index| self.editable(index) && (index == 0 || !self.editable(index - 1)))
    }

    /// The cell after the editable group at or following `index`.
    pub(crate) fn group_end(&self, index: usize) -> usize {
        let mut index = self.next_editable(index);
        while self.editable(index) {
            index += 1;
        }
        index
    }

    pub(crate) fn next_editable_offset(&self, value: &str, offset: usize) -> usize {
        let index = value[..offset].graphemes(true).count();
        value
            .grapheme_indices(true)
            .nth(self.next_editable(index))
            .map_or(value.len(), |(offset, _)| offset)
    }
}

fn placeholder_glyph(grapheme: &str) -> bool {
    grapheme.width() > 0 && !grapheme.chars().any(char::is_control)
}

fn matches_slot(kind: char, grapheme: &str) -> bool {
    if matches!(kind, 'X' | 'x') {
        return grapheme.width() > 0
            && !grapheme
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace());
    }
    let [byte] = grapheme.as_bytes() else {
        return false;
    };
    match kind {
        'A' | 'a' => byte.is_ascii_alphabetic(),
        'N' | 'n' => byte.is_ascii_alphanumeric(),
        '9' | '0' => byte.is_ascii_digit(),
        'D' | 'd' => matches!(byte, b'1'..=b'9'),
        '#' => byte.is_ascii_digit() || matches!(byte, b'+' | b'-'),
        'H' | 'h' => byte.is_ascii_hexdigit(),
        'B' | 'b' => matches!(byte, b'0' | b'1'),
        _ => false,
    }
}
