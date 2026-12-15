//! The stable text encoding of a frame used by snapshot files.
//!
//! ```text
//! termite snapshot v1 8x2
//! -- text
//! |Hi      |
//! |        |
//! -- styles
//! |AABBBBBB|
//! |BBBBBBBB|
//! -- legend
//! A fg=#67e8c0 bg=default bold
//! B fg=default bg=default
//! ```
//!
//! Every row of the text and styles sections is wrapped in `|` so trailing
//! spaces survive editors. A wide glyph is written once and its continuation
//! column adds nothing to the text row, so rows line up in a monospace font.
//! The styles section has exactly one style letter per column, and the legend
//! names each letter's colors and attributes. Letters are assigned in order of
//! first appearance in row-major order, so the same frame always produces the
//! same bytes.

use std::{collections::HashMap, fmt::Write};

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{Blink, Cell, Color, RenderedFrame, TextAttributes, Underline};

/// The first line of every version 1 snapshot, before the size.
pub(crate) const HEADER: &str = "termite snapshot v1";

impl RenderedFrame {
    /// Encode the frame as the stable, line-oriented text used by snapshot files.
    ///
    /// The encoding records each cell's symbol, colors and text attributes. See
    /// the testing guide for the format.
    pub fn snapshot_text(&self) -> String {
        let size = self.size();
        let mut text = String::new();
        let mut styles = String::new();
        let mut legend: Vec<String> = Vec::new();
        let mut ids: HashMap<String, char> = HashMap::new();
        for row in 0..size.rows {
            text.push('|');
            styles.push('|');
            for column in 0..size.columns {
                let cell = self.cell(column, row).expect("frame bounds");
                let attributes = self.text_attributes(column, row).expect("frame bounds");
                push_symbol(&mut text, cell);
                let spec = style_spec(cell, attributes);
                let id = *ids.entry(spec).or_insert_with_key(|spec| {
                    let id = style_id(legend.len());
                    legend.push(format!("{id} {spec}"));
                    id
                });
                styles.push(id);
            }
            text.push_str("|\n");
            styles.push_str("|\n");
        }
        let mut output = format!("{HEADER} {}x{}\n-- text\n", size.columns, size.rows);
        output.push_str(&text);
        output.push_str("-- styles\n");
        output.push_str(&styles);
        output.push_str("-- legend\n");
        for line in legend {
            output.push_str(&line);
            output.push('\n');
        }
        output
    }
}

fn push_symbol(output: &mut String, cell: &Cell) {
    if cell.width() == 0 {
        return;
    }
    if cell.symbol().is_empty() {
        output.push('\u{2400}');
        return;
    }
    for ch in cell.symbol().chars() {
        output.push(match ch {
            // Control characters become their visible Control Pictures.
            '\u{0}'..='\u{1f}' => char::from_u32(0x2400 + u32::from(ch)).expect("control picture"),
            '\u{7f}' => '\u{2421}',
            other => other,
        });
    }
}

/// The legend text for a cell: colors first, then attributes in a fixed order.
pub(crate) fn style_spec(cell: &Cell, attributes: TextAttributes) -> String {
    let mut spec = format!(
        "fg={} bg={}",
        color_name(cell.style().foreground),
        color_name(cell.style().background)
    );
    let flags = [
        (cell.style().bold, "bold"),
        (attributes.dim, "dim"),
        (attributes.italic, "italic"),
        (attributes.underline == Underline::Single, "underline"),
        (
            attributes.underline == Underline::Double,
            "double-underline",
        ),
        (attributes.overline, "overline"),
        (attributes.strike, "strike"),
        (attributes.reverse, "reverse"),
        (attributes.hidden, "hidden"),
        (attributes.blink == Blink::Slow, "blink"),
        (attributes.blink == Blink::Rapid, "rapid-blink"),
    ];
    for (enabled, name) in flags {
        if enabled {
            spec.push(' ');
            spec.push_str(name);
        }
    }
    if attributes.underline_color != Color::Default {
        write!(
            spec,
            " underline-color={}",
            color_name(attributes.underline_color)
        )
        .expect("String write");
    }
    spec
}

fn color_name(color: Color) -> String {
    match color {
        Color::Default => "default".into(),
        Color::BrightWhite => "white".into(),
        Color::BrightCyan => "cyan".into(),
        Color::Indexed(index) => format!("idx({index})"),
        Color::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
        // The other named colors print as the palette entry they are.
        named => named
            .ansi_index()
            .map_or_else(|| "default".into(), |index| format!("idx({index})")),
    }
}

/// Resolve a legend color name to display RGB, or `None` for the terminal default.
pub(crate) fn parse_color(name: &str) -> Option<[u8; 3]> {
    match name {
        "default" => None,
        "white" => Color::BrightWhite.rgb(),
        "cyan" => Color::BrightCyan.rgb(),
        _ => {
            if let Some(index) = name
                .strip_prefix("idx(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                return index
                    .parse()
                    .ok()
                    .and_then(|index| Color::Indexed(index).rgb());
            }
            let hex = name.strip_prefix('#').filter(|hex| hex.len() == 6)?;
            let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
            Some([channel(0)?, channel(2)?, channel(4)?])
        }
    }
}

/// The style letter for the `index`th distinct style.
///
/// Letters run through `A`–`Z`, `a`–`z` and `0`–`9`, then the Latin Extended
/// letters U+0100–U+024F, then the Private Use Areas. Each is one column wide
/// and none combines with its neighbor.
pub(crate) fn style_id(index: usize) -> char {
    const ALPHANUMERIC: &[u8; 62] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    const RANGES: [(u32, u32); 4] = [
        (0x0100, 0x024f),
        (0xe000, 0xf8ff),
        (0xf_0000, 0xf_fffd),
        (0x10_0000, 0x10_fffd),
    ];
    if let Some(&byte) = ALPHANUMERIC.get(index) {
        return char::from(byte);
    }
    let mut rest = u32::try_from(index - ALPHANUMERIC.len()).unwrap_or(u32::MAX);
    for (start, end) in RANGES {
        let span = end - start + 1;
        if rest < span {
            return char::from_u32(start + rest).expect("style id range");
        }
        rest -= span;
    }
    '\u{fffd}'
}

/// One decoded snapshot cell: its symbol (empty for a continuation) and legend spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedCell {
    pub symbol: String,
    pub width: usize,
    pub spec: String,
}

/// A decoded version 1 snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedSnapshot {
    pub columns: usize,
    pub rows: usize,
    pub text_rows: Vec<String>,
    pub style_rows: Vec<String>,
    pub cells: Vec<Vec<ParsedCell>>,
}

impl ParsedSnapshot {
    pub fn cell(&self, column: usize, row: usize) -> Option<&ParsedCell> {
        self.cells.get(row)?.get(column)
    }
}

/// Decode snapshot text, or describe why it is not a version 1 snapshot.
pub(crate) fn parse(text: &str) -> Result<ParsedSnapshot, String> {
    let mut lines = text.lines();
    let header = lines.next().ok_or("the snapshot is empty")?;
    let size = header
        .strip_prefix(HEADER)
        .and_then(|rest| rest.strip_prefix(' '))
        .ok_or_else(|| format!("the first line is not `{HEADER} COLUMNSxROWS`"))?;
    let (columns, rows) = size
        .split_once('x')
        .and_then(|(columns, rows)| Some((columns.parse().ok()?, rows.parse().ok()?)))
        .ok_or_else(|| format!("`{size}` is not a COLUMNSxROWS size"))?;
    let mut section = |name: &str| -> Result<Vec<String>, String> {
        if lines.next() != Some(name) {
            return Err(format!("the `{name}` section is missing"));
        }
        (0..rows)
            .map(|row| {
                lines
                    .next()
                    .and_then(|line| line.strip_prefix('|')?.strip_suffix('|'))
                    .map(str::to_owned)
                    .ok_or_else(|| format!("row {row} of `{name}` is not wrapped in `|`"))
            })
            .collect()
    };
    let text_rows = section("-- text")?;
    let style_rows = section("-- styles")?;
    if lines.next() != Some("-- legend") {
        return Err("the `-- legend` section is missing".into());
    }
    let mut legend = HashMap::new();
    for line in lines {
        let mut chars = line.chars();
        let id = chars.next().ok_or("a legend line is empty")?;
        let spec = chars
            .as_str()
            .strip_prefix(' ')
            .ok_or_else(|| format!("legend line `{line}` has no style"))?;
        legend.insert(id, spec.to_owned());
    }
    let mut cells = Vec::with_capacity(rows);
    for (row, (text, styles)) in text_rows.iter().zip(&style_rows).enumerate() {
        let specs: Vec<String> = styles
            .chars()
            .map(|id| {
                legend
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| format!("style `{id}` in row {row} is not in the legend"))
            })
            .collect::<Result<_, _>>()?;
        if specs.len() != columns {
            return Err(format!(
                "row {row} of `-- styles` has {} columns",
                specs.len()
            ));
        }
        let mut symbols: Vec<(String, usize)> = Vec::with_capacity(columns);
        for grapheme in text.graphemes(true) {
            let width = grapheme.width().max(1);
            symbols.push((grapheme.to_owned(), width));
            symbols.extend((1..width).map(|_| (String::new(), 0)));
        }
        symbols.resize(columns, (String::new(), 0));
        cells.push(
            symbols
                .into_iter()
                .zip(specs)
                .map(|((symbol, width), spec)| ParsedCell {
                    symbol,
                    width,
                    spec,
                })
                .collect(),
        );
    }
    Ok(ParsedSnapshot {
        columns,
        rows,
        text_rows,
        style_rows,
        cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_ids_are_distinct_single_column_letters() {
        let mut seen = std::collections::HashSet::new();
        for index in 0..20_000 {
            let id = style_id(index);
            assert!(seen.insert(id), "{index} repeats {id:?}");
            assert_ne!(id, '|');
            assert_ne!(id, ' ');
        }
        assert_eq!(style_id(0), 'A');
        assert_eq!(style_id(61), '9');
        assert_eq!(style_id(62), '\u{100}');
    }

    #[test]
    fn legend_colors_resolve_to_display_rgb() {
        assert_eq!(parse_color("default"), None);
        assert_eq!(parse_color("#0a1020"), Some([10, 16, 32]));
        assert_eq!(parse_color("idx(9)"), Some([255, 0, 0]));
        assert_eq!(parse_color("cyan"), Some([0, 255, 255]));
        assert_eq!(parse_color("#12"), None);
    }

    #[test]
    fn malformed_snapshots_are_described() {
        assert!(parse("").is_err());
        assert!(parse("termite snapshot v2 1x1\n").is_err());
        let error = parse("termite snapshot v1 1x1\n-- text\n|a|\n-- styles\n|B|\n-- legend\nA fg=default bg=default\n")
            .unwrap_err();
        assert!(error.contains("`B`"), "{error}");
    }
}
