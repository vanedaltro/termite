//! Chart datasets with extreme values.
//!
//! Two halves:
//! - A chart fixture is replayed with its numbers replaced by values at the
//!   edges of `i64`, `u64` and finite `f64` (what JSON can carry), so every
//!   chart kind the scene protocol offers sees overflowing ranges, huge
//!   points, degenerate axes and empty windows.
//! - The Rust API builds bar charts, histograms, heatmaps and pie charts from
//!   any `f64`, including NaN and the infinities.
#![no_main]

use arbitrary::{Arbitrary, Unstructured};
use libfuzzer_sys::fuzz_target;
use termite::{BarChart, BarSeries, Heatmap, Histogram, HistogramBins, Node, PieChart, PieSlice};
use termite_fuzz::{EXTREME_F64, FIXTURES};

/// Fixtures whose scenes contain charts, plots or numeric gauges.
fn chart_fixtures() -> &'static [&'static [serde_json::Value]] {
    static CHARTS: std::sync::OnceLock<Vec<&'static [serde_json::Value]>> =
        std::sync::OnceLock::new();
    CHARTS.get_or_init(find_chart_fixtures)
}

fn find_chart_fixtures() -> Vec<&'static [serde_json::Value]> {
    const NAMES: &[&str] = &[
        "chart",
        "bar-",
        "heatmap",
        "pie",
        "sparkline",
        "gauge",
        "progress",
        "big-text",
        "digits",
        "calendar",
        "live-series",
    ];
    FIXTURES
        .iter()
        .filter(|(name, _)| NAMES.iter().any(|part| name.contains(part)))
        .map(|(name, _)| termite_fuzz::fixture(name))
        .collect()
}

fn float(input: &mut Unstructured) -> arbitrary::Result<f64> {
    Ok(if input.arbitrary::<bool>()? {
        *input.choose(EXTREME_F64)?
    } else {
        input.arbitrary()?
    })
}

fn floats(input: &mut Unstructured, limit: usize) -> arbitrary::Result<Vec<f64>> {
    let count = input.int_in_range(0..=limit)?;
    (0..count).map(|_| float(input)).collect()
}

fn rust_api(input: &mut Unstructured) -> arbitrary::Result<Option<Node>> {
    let rows = input.int_in_range(0..=40)?;
    Ok(match input.int_in_range(0..=3)? {
        0 => {
            let mut chart = BarChart::new(rows);
            for _ in 0..input.int_in_range(0..=4)? {
                chart.series.push(BarSeries::new(floats(input, 12)?));
            }
            if input.arbitrary()? {
                chart.range = Some((float(input)?, float(input)?));
            }
            chart.bar_width = input.arbitrary()?;
            chart.bar_gap = input.int_in_range(0..=64)?;
            chart.group_gap = input.int_in_range(0..=64)?;
            Some(Node::bar_chart(1, chart))
        }
        1 => {
            let mut histogram = Histogram::new(rows, floats(input, 64)?);
            histogram.bins = match input.int_in_range(0..=2)? {
                0 => HistogramBins::Auto,
                1 => HistogramBins::Count(input.arbitrary()?),
                _ => HistogramBins::Width(float(input)?),
            };
            if input.arbitrary()? {
                histogram.range = Some((float(input)?, float(input)?));
            }
            histogram.cumulative = input.arbitrary()?;
            histogram.bar_width = input.arbitrary()?;
            Some(Node::histogram(1, histogram))
        }
        2 => {
            let grid = (0..input.int_in_range(0..=8)?)
                .map(|_| {
                    (0..input.int_in_range(0..=8)?)
                        .map(|_| {
                            Ok(if input.arbitrary()? {
                                Some(float(input)?)
                            } else {
                                None
                            })
                        })
                        .collect::<arbitrary::Result<Vec<_>>>()
                })
                .collect::<arbitrary::Result<Vec<_>>>()?;
            let mut heatmap = Heatmap::new(grid);
            if input.arbitrary()? {
                heatmap.range = Some((float(input)?, float(input)?));
            }
            heatmap.cell_width = input.int_in_range(0..=300)?;
            heatmap.show_values = input.arbitrary()?;
            heatmap.decimals = input.arbitrary()?;
            heatmap.rows = input.arbitrary()?;
            Some(Node::heatmap(1, heatmap))
        }
        _ => {
            let slices = (0..input.int_in_range(0..=8)?)
                .map(|index| Ok(PieSlice::new(format!("s{index}"), float(input)?)))
                .collect::<arbitrary::Result<Vec<_>>>()?;
            let mut chart = PieChart::new(rows, slices);
            chart.hole = float(input)?;
            chart.start_angle = float(input)?;
            Some(Node::pie_chart(1, chart))
        }
    })
}

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    fixture: u16,
    rate: u8,
    columns: u8,
    rows: u8,
    mutations: &'a [u8],
}

fuzz_target!(|data: &[u8]| {
    let mut input = Unstructured::new(data);
    let Ok(header) = Input::arbitrary(&mut input) else {
        return;
    };
    let fixtures = chart_fixtures();
    let requests = fixtures[usize::from(header.fixture) % fixtures.len()];
    // Small terminals keep each execution fast; the values are the point.
    let (columns, rows) = (u16::from(header.columns % 96), u16::from(header.rows % 40));
    let mut session = termite_fuzz::headless(columns, rows);
    let mut bytes = header.mutations.iter().copied();
    for request in requests.iter().take(termite_fuzz::MAX_REQUESTS) {
        // Snapshots are rendered once at the end; skip the fixture's own.
        if request["op"]
            .as_str()
            .is_some_and(|op| op.starts_with("snapshot"))
        {
            continue;
        }
        let mut request = request.clone();
        termite_fuzz::mutate_numbers(&mut request, &mut bytes, header.rate);
        termite_fuzz::execute(&mut session, request);
    }
    termite_fuzz::render(&mut session);

    if let Ok(Some(node)) = rust_api(&mut input) {
        let mut session = termite_fuzz::headless(columns, rows);
        if session.submit(node).is_ok() {
            termite_fuzz::render(&mut session);
        }
    }
});
