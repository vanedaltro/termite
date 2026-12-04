//! Readable text diffs and side-by-side HTML reports for snapshot text.

use std::fmt::Write;

use super::format::{ParsedCell, ParsedSnapshot, parse, parse_color};

/// Rows listed in a text diff before the rest are summarized.
const DIFF_ROW_LIMIT: usize = 24;
/// Style changes listed per row before the rest are summarized.
const STYLE_CHANGE_LIMIT: usize = 4;

/// The result of comparing an expected snapshot with an actual one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotComparison {
    /// Whether the two snapshots are byte-identical.
    pub equal: bool,
    /// Cells whose symbol or style differs, counting cells outside the
    /// smaller grid when the sizes differ. Zero when either side cannot be
    /// decoded and the texts still differ.
    pub differing_cells: usize,
    /// A readable description of the differences, empty when equal.
    pub diff: String,
}

/// Compare two snapshot texts and describe how they differ.
pub fn compare_snapshots(expected: &str, actual: &str) -> SnapshotComparison {
    if expected == actual {
        return SnapshotComparison {
            equal: true,
            differing_cells: 0,
            diff: String::new(),
        };
    }
    match (parse(expected), parse(actual)) {
        (Ok(expected), Ok(actual)) => {
            let (diff, differing_cells) = grid_diff(&expected, &actual);
            SnapshotComparison {
                equal: false,
                differing_cells,
                diff,
            }
        }
        (expected_parse, actual_parse) => {
            let mut diff = String::new();
            for (side, result) in [("expected", expected_parse), ("actual", actual_parse)] {
                if let Err(error) = result {
                    writeln!(diff, "the {side} snapshot cannot be decoded: {error}")
                        .expect("String write");
                }
            }
            diff.push_str(&line_diff(expected, actual));
            SnapshotComparison {
                equal: false,
                differing_cells: 0,
                diff,
            }
        }
    }
}

fn cells_differ(expected: Option<&ParsedCell>, actual: Option<&ParsedCell>) -> bool {
    match (expected, actual) {
        (Some(expected), Some(actual)) => {
            expected.symbol != actual.symbol || expected.spec != actual.spec
        }
        (None, None) => false,
        _ => true,
    }
}

fn grid_diff(expected: &ParsedSnapshot, actual: &ParsedSnapshot) -> (String, usize) {
    let columns = expected.columns.max(actual.columns);
    let rows = expected.rows.max(actual.rows);
    let mut changed_rows = Vec::new();
    let mut differing = 0;
    for row in 0..rows {
        let columns: Vec<usize> = (0..columns)
            .filter(|&column| cells_differ(expected.cell(column, row), actual.cell(column, row)))
            .collect();
        if !columns.is_empty() {
            differing += columns.len();
            changed_rows.push((row, columns));
        }
    }
    let mut out = String::new();
    write!(
        out,
        "{differing} cell{} differ{} in {} row{}",
        plural(differing),
        if differing == 1 { "s" } else { "" },
        changed_rows.len(),
        plural(changed_rows.len())
    )
    .expect("String write");
    if (expected.columns, expected.rows) != (actual.columns, actual.rows) {
        write!(
            out,
            "; the size changed from {}x{} to {}x{}",
            expected.columns, expected.rows, actual.columns, actual.rows
        )
        .expect("String write");
    }
    out.push('\n');
    for (row, columns) in changed_rows.iter().take(DIFF_ROW_LIMIT) {
        writeln!(out, "@@ row {row} @@").expect("String write");
        let expected_text = expected.text_rows.get(*row);
        let actual_text = actual.text_rows.get(*row);
        if expected_text != actual_text {
            for (sign, text) in [("-", expected_text), ("+", actual_text)] {
                match text {
                    Some(text) => writeln!(out, "{sign} |{text}|"),
                    None => writeln!(out, "{sign} (no row)"),
                }
                .expect("String write");
            }
        } else if let Some(text) = expected_text {
            writeln!(out, "  |{text}|").expect("String write");
        }
        let mut marker = String::from("   ");
        for column in 0..=columns.last().copied().unwrap_or(0) {
            marker.push(if columns.contains(&column) { '^' } else { ' ' });
        }
        writeln!(out, "{marker}").expect("String write");
        let changes = style_changes(expected, actual, *row, columns);
        for change in changes.iter().take(STYLE_CHANGE_LIMIT) {
            writeln!(out, "  {change}").expect("String write");
        }
        if changes.len() > STYLE_CHANGE_LIMIT {
            writeln!(
                out,
                "  ... and {} more style changes",
                changes.len() - STYLE_CHANGE_LIMIT
            )
            .expect("String write");
        }
    }
    if changed_rows.len() > DIFF_ROW_LIMIT {
        writeln!(
            out,
            "... and {} more changed rows",
            changed_rows.len() - DIFF_ROW_LIMIT
        )
        .expect("String write");
    }
    (out, differing)
}

/// Group consecutive columns whose style changed the same way.
fn style_changes(
    expected: &ParsedSnapshot,
    actual: &ParsedSnapshot,
    row: usize,
    columns: &[usize],
) -> Vec<String> {
    let spec = |snapshot: &ParsedSnapshot, column| {
        snapshot
            .cell(column, row)
            .map_or("(none)", |cell| cell.spec.as_str())
            .to_owned()
    };
    let mut runs: Vec<(usize, usize, String, String)> = Vec::new();
    for &column in columns {
        let (before, after) = (spec(expected, column), spec(actual, column));
        if before == after {
            continue;
        }
        match runs.last_mut() {
            Some((_, end, run_before, run_after))
                if *end + 1 == column && *run_before == before && *run_after == after =>
            {
                *end = column;
            }
            _ => runs.push((column, column, before, after)),
        }
    }
    runs.into_iter()
        .map(|(start, end, before, after)| {
            let place = if start == end {
                format!("column {start}")
            } else {
                format!("columns {start}-{end}")
            };
            format!("style at {place}: {before} -> {after}")
        })
        .collect()
}

fn line_diff(expected: &str, actual: &str) -> String {
    let expected: Vec<_> = expected.lines().collect();
    let actual: Vec<_> = actual.lines().collect();
    let mut out = String::new();
    for line in 0..expected.len().max(actual.len()) {
        let (before, after) = (expected.get(line), actual.get(line));
        if before != after {
            writeln!(out, "@@ line {} @@", line + 1).expect("String write");
            if let Some(before) = before {
                writeln!(out, "- {before}").expect("String write");
            }
            if let Some(after) = after {
                writeln!(out, "+ {after}").expect("String write");
            }
        }
    }
    out
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// Render a self-contained HTML page with the expected and actual grids side
/// by side, differing cells outlined, followed by the text diff.
pub fn snapshot_report(name: &str, expected: &str, actual: &str) -> String {
    let comparison = compare_snapshots(expected, actual);
    let parsed = (parse(expected).ok(), parse(actual).ok());
    let mut html = String::from(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Snapshot ",
    );
    escape(&mut html, name);
    html.push_str("</title>\n<style>\n");
    html.push_str(REPORT_CSS);
    html.push_str("</style>\n</head>\n<body>\n<h1>Snapshot <code>");
    escape(&mut html, name);
    html.push_str("</code></h1>\n<p class=\"summary\">");
    if comparison.equal {
        html.push_str("The snapshots match.");
    } else {
        escape(
            &mut html,
            comparison
                .diff
                .lines()
                .next()
                .unwrap_or("The snapshots differ."),
        );
    }
    html.push_str("</p>\n<div class=\"sides\">\n");
    for (title, own, other) in [
        ("Expected", parsed.0.as_ref(), parsed.1.as_ref()),
        ("Actual", parsed.1.as_ref(), parsed.0.as_ref()),
    ] {
        html.push_str("<figure>\n<figcaption>");
        html.push_str(title);
        html.push_str("</figcaption>\n<pre class=\"grid\">");
        match own {
            Some(own) => grid_html(&mut html, own, other),
            None => html.push_str("(not a version 1 snapshot)"),
        }
        html.push_str("</pre>\n</figure>\n");
    }
    html.push_str("</div>\n<h2>Text diff</h2>\n<pre class=\"diff\">");
    escape(&mut html, &comparison.diff);
    html.push_str("</pre>\n</body>\n</html>\n");
    html
}

const REPORT_CSS: &str = "\
body { margin: 24px; background: #f6f7f9; color: #1d2433; font: 14px/1.4 system-ui, sans-serif; }
h1 { font-size: 20px; } h2 { font-size: 16px; margin-top: 24px; }
.summary { font-weight: 600; }
.sides { display: flex; flex-wrap: wrap; gap: 24px; align-items: flex-start; }
figure { margin: 0; } figcaption { font-weight: 600; margin-bottom: 6px; }
pre { font: 14px/16px ui-monospace, Menlo, Consolas, monospace; margin: 0; }
.grid { background: #000000; color: #ffffff; padding: 4px; display: inline-block; }
.grid span { white-space: pre; }
.grid .d { outline: 2px solid #ff2d55; outline-offset: -1px; }
.diff { background: #ffffff; border: 1px solid #d0d5dd; padding: 12px; overflow-x: auto; }
";

/// Write one row per line, merging neighboring cells with the same style and
/// difference state into one span.
fn grid_html(html: &mut String, own: &ParsedSnapshot, other: Option<&ParsedSnapshot>) {
    for row in 0..own.rows {
        let mut runs: Vec<(bool, String, String)> = Vec::new();
        for column in 0..own.columns {
            let Some(cell) = own.cell(column, row) else {
                continue;
            };
            if cell.width == 0 {
                continue;
            }
            let differs = other.is_some_and(|other| {
                (column..column + cell.width)
                    .any(|column| cells_differ(own.cell(column, row), other.cell(column, row)))
            });
            // Each differing cell keeps its own outline.
            match runs.last_mut() {
                Some((run_differs, spec, text))
                    if !differs && !*run_differs && *spec == cell.spec =>
                {
                    text.push_str(&cell.symbol);
                }
                _ => runs.push((differs, cell.spec.clone(), cell.symbol.clone())),
            }
        }
        for (differs, spec, text) in runs {
            html.push_str("<span");
            if differs {
                html.push_str(" class=\"d\"");
            }
            let style = cell_css(&spec);
            if !style.is_empty() {
                html.push_str(" style=\"");
                html.push_str(&style);
                html.push('"');
            }
            html.push('>');
            escape(html, &text);
            html.push_str("</span>");
        }
        html.push('\n');
    }
}

fn cell_css(spec: &str) -> String {
    let mut foreground = None;
    let mut background = None;
    let mut underline_color = None;
    let (mut bold, mut dim, mut italic, mut reverse, mut hidden) =
        (false, false, false, false, false);
    let mut lines = Vec::new();
    for token in spec.split(' ') {
        match token.split_once('=') {
            Some(("fg", color)) => foreground = parse_color(color),
            Some(("bg", color)) => background = parse_color(color),
            Some(("underline-color", color)) => underline_color = parse_color(color),
            _ => match token {
                "bold" => bold = true,
                "dim" => dim = true,
                "italic" => italic = true,
                "reverse" => reverse = true,
                "hidden" => hidden = true,
                "underline" => lines.push("underline"),
                "double-underline" => lines.push("underline double"),
                "overline" => lines.push("overline"),
                "strike" => lines.push("line-through"),
                _ => {}
            },
        }
    }
    let mut fg = foreground.unwrap_or([255; 3]);
    let mut bg = background.unwrap_or([0; 3]);
    let painted_background = background.is_some() || reverse;
    if reverse {
        std::mem::swap(&mut fg, &mut bg);
    }
    let mut css = String::new();
    if foreground.is_some() || reverse {
        write!(css, "color:{};", hex(fg)).expect("String write");
    }
    if painted_background {
        write!(css, "background:{};", hex(bg)).expect("String write");
    }
    if bold {
        css.push_str("font-weight:bold;");
    }
    if dim {
        css.push_str("opacity:0.65;");
    }
    if italic {
        css.push_str("font-style:italic;");
    }
    if hidden {
        css.push_str("visibility:hidden;");
    }
    if !lines.is_empty() {
        let double = lines.iter().any(|line| line.ends_with("double"));
        let names: Vec<_> = lines
            .iter()
            .map(|line| line.trim_end_matches(" double"))
            .collect();
        write!(css, "text-decoration-line:{};", names.join(" ")).expect("String write");
        if double {
            css.push_str("text-decoration-style:double;");
        }
        if let Some(color) = underline_color {
            write!(css, "text-decoration-color:{};", hex(color)).expect("String write");
        }
    }
    css
}

fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn escape(output: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            other => output.push(other),
        }
    }
}
