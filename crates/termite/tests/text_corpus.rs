//! The mixed-script corpus (`tests/fixtures/text-corpus`) against the shared
//! text module: clusters, widths in both ambiguous modes, the `codepoints`
//! base against per-code-point `wcwidth`, label painting width and wrapping
//! at every width (space and UAX #14 line breaks).

use serde_json::Value;
use termite::{
    Node, RichText, Session, Size, TextAlign, TextFlow, TextOverflow, TextWidth, Theme,
    text::{self, AmbiguousWidth, LineBreaks, TAB_STOP, WidthBase, WidthProfile},
};

struct Entry {
    id: String,
    text: String,
    /// (byte offset, cluster, default width, ambiguous-wide width)
    clusters: Vec<(usize, String, usize, usize)>,
    width: usize,
    width_ambiguous_wide: usize,
    wcwidth_sum: Option<usize>,
}

fn corpus() -> Vec<Entry> {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/text-corpus"
    );
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{root}/manifest.json")).unwrap())
            .unwrap();
    let entries: Vec<Entry> = manifest["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let text = entry["text"].as_str().unwrap().to_owned();
            if let Some(file) = entry["file"].as_str() {
                let lines = std::fs::read_to_string(format!("{root}/{file}")).unwrap();
                let line = entry["line"].as_u64().unwrap() as usize;
                assert_eq!(lines.split('\n').nth(line - 1), Some(text.as_str()));
            }
            let clusters = entry["graphemes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|grapheme| {
                    let width = grapheme["width"].as_u64().unwrap() as usize;
                    (
                        grapheme["bytes"][0].as_u64().unwrap() as usize,
                        grapheme["text"].as_str().unwrap().to_owned(),
                        width,
                        grapheme["width_ambiguous_wide"]
                            .as_u64()
                            .map_or(width, |wide| wide as usize),
                    )
                })
                .collect();
            Entry {
                id: entry["id"].as_str().unwrap().to_owned(),
                text,
                clusters,
                width: entry["width"].as_u64().unwrap() as usize,
                width_ambiguous_wide: entry["width_ambiguous_wide"].as_u64().unwrap() as usize,
                wcwidth_sum: entry["wcwidth_sum"].as_u64().map(|sum| sum as usize),
            }
        })
        .collect();
    assert_eq!(entries.len(), 41);
    entries
}

const WIDE: WidthProfile = WidthProfile::new(WidthBase::Unicode, AmbiguousWidth::Wide);

/// Rendered width per source offset (tabs expand to several glyphs).
fn rendered_widths(text: &str, profile: WidthProfile) -> Vec<(usize, usize)> {
    let mut widths: Vec<(usize, usize)> = Vec::new();
    for (offset, _, width) in text::rendered_clusters(text, profile, TAB_STOP) {
        match widths.last_mut() {
            Some((last, total)) if *last == offset => *total += width,
            _ => widths.push((offset, width)),
        }
    }
    widths
}

#[test]
fn clusters_match_the_manifest() {
    for entry in corpus() {
        let clusters: Vec<_> = text::clusters(&entry.text)
            .map(|(offset, cluster)| (offset, cluster.to_owned()))
            .collect();
        let expected: Vec<_> = entry
            .clusters
            .iter()
            .map(|(offset, cluster, ..)| (*offset, cluster.clone()))
            .collect();
        assert_eq!(clusters, expected, "{}", entry.id);
    }
}

#[test]
fn widths_match_in_both_ambiguous_modes() {
    for entry in corpus() {
        for (profile, pick, total) in [
            (
                WidthProfile::DEFAULT,
                (|c: &(usize, String, usize, usize)| c.2) as fn(&_) -> usize,
                entry.width,
            ),
            (WIDE, |c| c.3, entry.width_ambiguous_wide),
        ] {
            let expected: Vec<_> = entry
                .clusters
                .iter()
                .map(|cluster| (cluster.0, pick(cluster)))
                .collect();
            assert_eq!(
                rendered_widths(&entry.text, profile),
                expected,
                "{} {profile:?}",
                entry.id
            );
            let sum: usize = text::rendered_clusters(&entry.text, profile, TAB_STOP)
                .map(|(_, _, width)| width)
                .sum();
            assert_eq!(sum, total, "{}", entry.id);
        }
    }
}

#[test]
fn the_codepoints_base_matches_per_code_point_wcwidth() {
    let codepoints = WidthProfile::new(WidthBase::Codepoints, AmbiguousWidth::Narrow);
    let mut compared = 0;
    for entry in corpus() {
        let Some(expected) = entry.wcwidth_sum else {
            continue;
        };
        let width: usize = text::clusters(&entry.text)
            .map(|(_, cluster)| text::cluster_width(cluster, codepoints))
            .sum();
        assert_eq!(width, expected, "{}", entry.id);
        compared += 1;
    }
    assert!(compared >= 30, "{compared}");
}

fn single_line(entry: &Entry) -> bool {
    !entry
        .text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn painted_width(session: &mut Session, text: &str, columns: u16) -> u16 {
    session.submit(Node::label(1, text.to_owned())).unwrap();
    let frame = session.draw().unwrap();
    let mut end = 0;
    let mut column = 0;
    while column < columns {
        let cell = frame.cell(column, 0).unwrap();
        if cell.width() > 0 && cell.symbol() != " " {
            end = column + cell.width();
        }
        column += cell.width().max(1);
    }
    end
}

#[test]
fn labels_paint_exactly_the_manifest_width() {
    let columns = 64;
    let mut session = Session::headless(Size::new(columns, 2), Theme::default()).unwrap();
    let mut wide = Session::headless(Size::new(columns, 2), Theme::default()).unwrap();
    wide.set_text_width(TextWidth {
        ambiguous: AmbiguousWidth::Wide,
        ..TextWidth::default()
    })
    .unwrap();
    let mut painted = 0;
    for entry in corpus().iter().filter(|entry| single_line(entry)) {
        let trailing = entry
            .clusters
            .iter()
            .rev()
            .take_while(|cluster| cluster.1.trim().is_empty())
            .map(|cluster| cluster.2)
            .sum::<usize>();
        assert_eq!(
            usize::from(painted_width(&mut session, &entry.text, columns)),
            entry.width - trailing,
            "{}",
            entry.id
        );
        let trailing_wide = entry
            .clusters
            .iter()
            .rev()
            .take_while(|cluster| cluster.1.trim().is_empty())
            .map(|cluster| cluster.3)
            .sum::<usize>();
        assert_eq!(
            usize::from(painted_width(&mut wide, &entry.text, columns)),
            entry.width_ambiguous_wide - trailing_wide,
            "{} ambiguous wide",
            entry.id
        );
        painted += 1;
    }
    assert!(painted >= 35, "{painted}");
}

#[test]
fn wrapping_at_every_width_never_splits_a_cluster_or_a_wide_cell() {
    for entry in corpus() {
        let boundaries: std::collections::BTreeMap<usize, (&str, usize)> = entry
            .clusters
            .iter()
            .map(|(offset, cluster, width, _)| (*offset, (cluster.as_str(), *width)))
            .collect();
        let text = RichText::plain(entry.text.clone());
        for (word_wrap, line_breaks) in [
            (false, LineBreaks::Spaces),
            (true, LineBreaks::Spaces),
            (true, LineBreaks::Unicode),
        ] {
            let flow = TextFlow::new()
                .with_align(TextAlign::Start)
                .with_overflow(TextOverflow::Wrap)
                .with_word_wrap(word_wrap)
                .with_line_breaks(line_breaks);
            for width in 1..=entry.width.max(1) as u16 {
                let glyphs = text.layout_with_flow(width, 200, flow);
                let mut sources = Vec::new();
                for glyph in &glyphs {
                    assert!(
                        glyph.column + glyph.width <= width,
                        "{} width {width} {line_breaks:?}: {glyph:?}",
                        entry.id
                    );
                    let source = glyph.source.expect("wrapped text has no ellipsis");
                    let (cluster, cells) = boundaries[&source];
                    // Each glyph is a whole cluster (tabs become spaces,
                    // controls U+FFFD).
                    if cluster != "\t" {
                        assert_eq!(
                            glyph.text,
                            text::display_symbol(cluster),
                            "{} width {width}",
                            entry.id
                        );
                        assert_eq!(usize::from(glyph.width), cells, "{}", entry.id);
                    }
                    if sources.last() != Some(&source) {
                        sources.push(source);
                    }
                }
                // Every drawable cluster that fits the width appears, in order.
                let expected: Vec<_> = entry
                    .clusters
                    .iter()
                    .filter(|(_, cluster, cells, _)| {
                        // A tab is drawn as one-cell spaces.
                        let cells = if cluster == "\t" { 1 } else { *cells };
                        cells > 0
                            && cells <= usize::from(width)
                            && !(word_wrap && cluster.trim().is_empty() && cluster != "\u{a0}")
                    })
                    .map(|cluster| cluster.0)
                    .collect();
                if !word_wrap {
                    assert_eq!(sources, expected, "{} width {width}", entry.id);
                } else {
                    // Word wrapping may drop the spaces at a break; every other
                    // cluster stays.
                    let kept: Vec<_> = sources
                        .iter()
                        .copied()
                        .filter(|source| !boundaries[source].0.trim().is_empty())
                        .collect();
                    let wanted: Vec<_> = expected
                        .into_iter()
                        .filter(|source| !boundaries[source].0.trim().is_empty())
                        .collect();
                    assert_eq!(kept, wanted, "{} width {width} {line_breaks:?}", entry.id);
                }
            }
        }
    }
}

#[test]
fn the_line_separators_are_hard_breaks() {
    let entry = corpus()
        .into_iter()
        .find(|entry| entry.id == "crlf-and-line-separators")
        .unwrap();
    let rows: Vec<String> = {
        let text = RichText::plain(entry.text.clone());
        let glyphs = text.layout(20, 10);
        let mut rows = vec![String::new(); 10];
        for glyph in glyphs {
            rows[usize::from(glyph.row)].push_str(&glyph.text);
        }
        rows.into_iter().filter(|row| !row.is_empty()).collect()
    };
    assert_eq!(rows, ["one", "two", "three", "four", "five"]);
}
