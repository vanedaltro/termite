//! Categorical bar charts and histograms: grouped, stacked and 100% stacked
//! bars, both orientations, eighth-block ends, no-color patterns, histogram
//! binning, widget state, stylesheet parts and the scene protocol.

use serde_json::{Value, json};
use termite::{
    BarChart, BarLayout, BarOrientation, BarSeries, Color, ColorDepth, ColorPolicy, Error,
    Histogram, HistogramBins, MAX_HISTOGRAM_BINS, NoColorPreference, Node, PlotContext, Session,
    Size, TextStyle, Theme, ViewError, document,
};

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn screen(session: &mut Session) -> Vec<String> {
    let frame = session.draw().unwrap();
    let size = frame.size();
    (0..size.rows)
        .map(|row| {
            (0..size.columns)
                .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
                .collect()
        })
        .collect()
}

fn render(node: Node, columns: u16, rows: u16) -> Vec<String> {
    let mut session = session(columns, rows);
    session.submit(node).unwrap();
    screen(&mut session)
}

fn render_no_color(node: Node, columns: u16, rows: u16) -> Vec<String> {
    let mut session = session(columns, rows);
    session
        .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
        .unwrap();
    session.submit(node).unwrap();
    screen(&mut session)
}

fn foreground(session: &mut Session, column: u16, row: u16) -> Color {
    session
        .draw()
        .unwrap()
        .cell(column, row)
        .unwrap()
        .style
        .foreground
}

fn background(session: &mut Session, column: u16, row: u16) -> Color {
    session
        .draw()
        .unwrap()
        .cell(column, row)
        .unwrap()
        .style
        .background
}

fn run(session: &mut Session, request: Value) -> Result<Value, String> {
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn quarters() -> BarChart {
    BarChart::new(8)
        .with_categories(["Q1", "Q2", "Q3"])
        .with_series(BarSeries::new([3.0, 5.5, 2.25]).with_name("cpu"))
        .with_series(BarSeries::new([1.0, 2.0, 4.0]).with_name("mem"))
}

fn quarters_scene(layout: &str) -> Value {
    json!({"kind": "bar_chart", "key": 1, "rows": 8, "layout": layout,
    "categories": ["Q1", "Q2", "Q3"],
    "series": [
        {"name": "cpu", "values": [3, 5.5, 2.25]},
        {"name": "mem", "values": [1, 2, 4]},
    ]})
}

#[test]
fn grouped_bars_place_series_side_by_side_with_eighth_block_tops() {
    let expected = [
        "5.5┤       ███          ",
        "   │       ███       ▅▅▅",
        "   │▆▆▆    ███       ███",
        "   │███    ███▇▇▇ ██████",
        "  0┤███▇▇▇ ██████ ██████",
        "   └────────────────────",
        "      Q1     Q2     Q3  ",
        "█ cpu  █ mem            ",
    ];
    assert_eq!(render(Node::bar_chart(1, quarters()), 24, 8), expected);
    // The scene protocol builds the same chart.
    let mut scene = session(24, 8);
    run(
        &mut scene,
        json!({"op": "submit", "root": quarters_scene("grouped")}),
    )
    .unwrap();
    assert_eq!(screen(&mut scene), expected);
    // Each series keeps its palette color, in the legend too.
    assert_eq!(foreground(&mut scene, 4, 4), Color::Indexed(6));
    assert_eq!(foreground(&mut scene, 7, 4), Color::Indexed(5));
    assert_eq!(foreground(&mut scene, 0, 7), Color::Indexed(6));
    assert_eq!(foreground(&mut scene, 7, 7), Color::Indexed(5));
}

#[test]
fn stacked_bars_share_a_cell_with_foreground_and_background_colors() {
    let expected = [
        "7.5┤       ██████ ▁▁▁▁▁▁",
        "   │       ▅▅▅▅▅▅ ██████",
        "   │▅▅▅▅▅▅ ██████ ██████",
        "   │██████ ██████ ▄▄▄▄▄▄",
        "  0┤██████ ██████ ██████",
        "   └────────────────────",
        "      Q1     Q2     Q3  ",
        "█ cpu  █ mem            ",
    ];
    let mut session = session(24, 8);
    run(
        &mut session,
        json!({"op": "submit", "root": quarters_scene("stacked")}),
    )
    .unwrap();
    assert_eq!(screen(&mut session), expected);
    // Q3: cpu fills half of the second cell and mem the rest of it.
    assert_eq!(foreground(&mut session, 18, 3), Color::Indexed(6));
    assert_eq!(background(&mut session, 18, 3), Color::Indexed(5));
    // Q1: mem ends five eighths into the third cell over the default background.
    assert_eq!(foreground(&mut session, 4, 2), Color::Indexed(5));
    assert_eq!(background(&mut session, 4, 2), Color::Default);
    assert_eq!(
        render(
            Node::bar_chart(1, quarters().with_layout(BarLayout::Stacked)),
            24,
            8
        ),
        expected
    );
}

#[test]
fn percent_bars_fill_each_category_to_one_hundred() {
    let mut session = session(24, 8);
    run(
        &mut session,
        json!({"op": "submit", "root": quarters_scene("percent")}),
    )
    .unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "100┤██████ ██████ ██████",
            "   │▆▆▆▆▆▆ ▅▅▅▅▅▅ ██████",
            "   │██████ ██████ ██████",
            "   │██████ ██████ ▆▆▆▆▆▆",
            "  0┤██████ ██████ ██████",
            "   └────────────────────",
            "      Q1     Q2     Q3  ",
            "█ cpu  █ mem            ",
        ]
    );
    let state = run(&mut session, json!({"op": "widget_state", "key": 1})).unwrap();
    assert_eq!(
        state,
        json!({"kind": "bar_chart", "layout": "percent", "orientation": "vertical",
            "categories": 3, "series": 2, "range": [0.0, 100.0]})
    );
}

#[test]
fn negative_values_stack_downward_from_zero() {
    let chart = BarChart::new(8)
        .with_categories(["a", "b", "c", "d"])
        .with_series(BarSeries::new([3.0, -2.0, 1.5, -0.5]))
        .with_series(BarSeries::new([-1.0, 2.0, 1.0, -3.0]))
        .with_layout(BarLayout::Stacked);
    let mut session = session(20, 8);
    session.submit(Node::bar_chart(1, chart.clone())).unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "   3┤███ ▁▁▁ ▄▄▄    ",
            "    │███ ███ ▅▅▅    ",
            "   0┤███ ███ ███    ",
            "    │███ ███     ▆▆▆",
            "    │    ▀▀▀     ███",
            "-3.5┤            ███",
            "    └───────────────",
            "      a   b   c   d ",
        ]
    );
    // d: the first series' half unit sits above the second series' three.
    assert_eq!(foreground(&mut session, 17, 3), Color::Indexed(5));
    assert_eq!(background(&mut session, 17, 3), Color::Indexed(6));
    assert_eq!(chart.value_range(), (-3.5, 3.0));
    // Horizontally, negative bars grow left and end in a right block.
    assert_eq!(
        render(
            Node::bar_chart(1, chart.with_orientation(BarOrientation::Horizontal)),
            20,
            8
        ),
        [
            "a│      ▕███████████",
            " │                  ",
            "b│    ███████████▎  ",
            " │                  ",
            "c│          ███▉██▋ ",
            " │                  ",
            " └┬─────────┬──────┬",
            "  -3.5      0      3",
        ]
    );
}

#[test]
fn every_eighth_has_its_own_block_in_both_orientations() {
    let eighths: Vec<f64> = (1..=8).map(f64::from).collect();
    let vertical = BarChart::new(1)
        .with_series(BarSeries::new(eighths))
        .with_range(0.0, 8.0)
        .with_group_gap(0)
        .with_axis(false)
        .with_legend(false);
    assert_eq!(
        render(Node::bar_chart(1, vertical.clone()), 8, 1),
        ["▁▂▃▄▅▆▇█"]
    );
    let horizontal = vertical.with_orientation(BarOrientation::Horizontal);
    let horizontal = BarChart {
        rows: 8,
        ..horizontal
    };
    assert_eq!(
        render(Node::bar_chart(1, horizontal), 1, 8),
        ["▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"]
    );
}

#[test]
fn no_color_sessions_fill_each_series_with_its_own_pattern() {
    let chart = quarters().with_layout(BarLayout::Stacked);
    assert_eq!(
        render_no_color(Node::bar_chart(1, chart.clone()), 24, 8),
        [
            "7.5┤       ░░░░░░       ",
            "   │       ██████ ░░░░░░",
            "   │░░░░░░ ██████ ░░░░░░",
            "   │██████ ██████ ██████",
            "  0┤██████ ██████ ██████",
            "   └────────────────────",
            "      Q1     Q2     Q3  ",
            "█ cpu  ░ mem            ",
        ]
    );
    // Monochrome depth paints the same patterns.
    let mut monochrome = session(24, 8);
    monochrome.set_color_depth(ColorDepth::Monochrome).unwrap();
    monochrome
        .submit(Node::bar_chart(1, chart.clone()))
        .unwrap();
    assert_eq!(screen(&mut monochrome)[7], "█ cpu  ░ mem            ");
    // An explicit fill glyph wins over the pattern.
    let mut filled = chart;
    filled.series[1].fill = Some('#');
    assert_eq!(
        render_no_color(Node::bar_chart(1, filled), 24, 8)[7],
        "█ cpu  # mem            "
    );
    // The paint context is available without a session.
    let text = quarters()
        .display_with(24, 8, PlotContext::new().with_no_color(true))
        .as_text()
        .spans
        .iter()
        .map(|span| span.text.clone())
        .collect::<String>();
    assert!(text.contains("░ mem"), "{text}");
}

#[test]
fn horizontal_bars_label_categories_in_the_gutter() {
    let chart = BarChart::new(6)
        .with_categories(["cpu", "memory"])
        .with_series(BarSeries::new([40.0, 100.0]))
        .with_orientation(BarOrientation::Horizontal);
    assert_eq!(
        render(Node::bar_chart(1, chart), 18, 6),
        [
            "   cpu│████▍      ",
            "      │           ",
            "memory│███████████",
            "      │           ",
            "      └┬─────────┬",
            "       0       100",
        ]
    );
}

#[test]
fn edge_cases_render_without_panicking() {
    // No series: the axes alone.
    assert_eq!(
        render(Node::bar_chart(1, BarChart::new(3)), 6, 3),
        ["1┤    ", "0┤    ", " └────"]
    );
    // All zero values keep a unit range and draw no bars.
    let zeros = BarChart::new(3).with_series(BarSeries::new([0.0, 0.0]));
    assert_eq!(zeros.value_range(), (0.0, 1.0));
    assert_eq!(
        render(Node::bar_chart(1, zeros), 6, 3),
        ["1┤    ", "0┤    ", " └────"]
    );
    // A single value fills its plot.
    let single = BarChart::new(2)
        .with_series(BarSeries::new([7.0]))
        .with_axis(false);
    assert_eq!(render(Node::bar_chart(1, single), 3, 2), ["███", "███"]);
    // A one-cell area shows only the top of a bar.
    let tiny = BarChart::new(1).with_series(BarSeries::new([1.0]));
    assert_eq!(render(Node::bar_chart(1, tiny), 1, 1), ["█"]);
    // Extreme values stay finite in projection.
    let huge = BarChart::new(3)
        .with_series(BarSeries::new([f64::MAX, -f64::MAX, f64::MAX / 2.0]))
        .with_axis(false)
        .with_group_gap(0);
    // The zero baseline snaps to the nearer cell edge, here two cells up.
    assert_eq!(
        render(Node::bar_chart(1, huge), 3, 3),
        ["█ ▂", " █ ", " █ "]
    );
    // More categories than columns clip at the right edge.
    let crowded = BarChart::new(2)
        .with_series(BarSeries::new((1..=40).map(f64::from)))
        .with_axis(false);
    // Values 1, 2 and 3 of 40 round to zero, one and one eighths.
    assert_eq!(
        render(Node::bar_chart(1, crowded), 5, 2),
        ["     ", "  ▁ ▁"]
    );
    // An explicit range clamps bars that leave it.
    let clamped = BarChart::new(2)
        .with_series(BarSeries::new([5.0, -5.0]))
        .with_range(0.0, 2.0)
        .with_axis(false)
        .with_group_gap(0);
    assert_eq!(render(Node::bar_chart(1, clamped), 2, 2), ["█ ", "█ "]);
}

#[test]
fn invalid_bars_are_rejected() {
    let reject = |chart: BarChart| {
        let mut session = session(10, 4);
        assert!(matches!(
            session.submit(Node::bar_chart(1, chart)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    };
    reject(BarChart::new(4).with_series(BarSeries::new([1.0, f64::NAN])));
    reject(BarChart::new(4).with_series(BarSeries::new([f64::INFINITY])));
    reject(BarChart::new(4).with_range(2.0, 2.0));
    reject(BarChart::new(4).with_range(0.0, f64::INFINITY));
    reject(BarChart::new(4).with_bar_width(0));
    reject(BarChart::new(0));
    reject(BarChart::new(4).with_categories(["a\nb"]));
    reject(BarChart::new(4).with_series(BarSeries::new([1.0]).with_fill('界')));
    let mut session = session(10, 4);
    for root in [
        json!({"kind": "bar_chart", "key": 1, "rows": 4, "range": {"min": 1, "max": 0}}),
        json!({"kind": "bar_chart", "key": 1, "rows": 4, "layout": "sideways"}),
        json!({"kind": "bar_chart", "key": 1, "rows": 4, "series": [{"values": [1], "colour": 3}]}),
        json!({"kind": "histogram", "key": 1, "rows": 4, "bins": 4, "bin_width": 1}),
        json!({"kind": "histogram", "key": 1, "rows": 4, "bins": 0}),
    ] {
        assert!(
            run(&mut session, json!({"op": "submit", "root": root})).is_err(),
            "{root}"
        );
    }
}

#[test]
fn explicit_bar_width_and_gaps_set_the_geometry() {
    let chart = BarChart::new(3)
        .with_series(BarSeries::new([1.0, 2.0]))
        .with_series(BarSeries::new([2.0, 1.0]))
        .with_bar_width(1)
        .with_bar_gap(1)
        .with_group_gap(2)
        .with_axis(false)
        .with_legend(false);
    assert_eq!(
        render(Node::bar_chart(1, chart), 12, 3),
        ["    █  █    ", "  ▄ █  █ ▄  ", "  █ █  █ █  "]
    );
}

#[test]
fn stylesheet_parts_paint_the_axis_labels_and_legend() {
    let mut session = session(24, 8);
    session
        .submit(Node::bar_chart(1, quarters()).identified("bars"))
        .unwrap();
    session
        .set_stylesheet(
            "#bars { bar-axis-color: #ff0000; bar-label-color: #00ff00; \
             bar-legend-color: #0000ff; bar-legend-style: bold; }",
        )
        .unwrap();
    assert_eq!(foreground(&mut session, 3, 0), Color::Rgb(255, 0, 0));
    assert_eq!(foreground(&mut session, 5, 5), Color::Rgb(255, 0, 0));
    assert_eq!(foreground(&mut session, 6, 6), Color::Rgb(0, 255, 0));
    assert_eq!(foreground(&mut session, 2, 7), Color::Rgb(0, 0, 255));
    assert!(session.draw().unwrap().cell(2, 7).unwrap().style.bold);
    // Bars and legend markers keep their series colors.
    assert_eq!(foreground(&mut session, 4, 4), Color::Indexed(6));
    assert_eq!(foreground(&mut session, 0, 7), Color::Indexed(6));
    let svg = session.draw().unwrap().snapshot_svg();
    assert!(svg.contains(">▆<") || svg.contains("▆"), "{svg}");
}

#[test]
fn series_styles_replace_the_palette() {
    let chart = BarChart::new(2)
        .with_series(BarSeries::new([1.0]).with_style(TextStyle {
            foreground: Some(Color::Rgb(1, 2, 3)),
            ..TextStyle::default()
        }))
        .with_axis(false);
    let mut session = session(2, 2);
    session.submit(Node::bar_chart(1, chart)).unwrap();
    assert_eq!(foreground(&mut session, 0, 0), Color::Rgb(1, 2, 3));
}

fn latencies() -> Vec<f64> {
    vec![
        1.0,
        2.0,
        2.5,
        3.0,
        3.1,
        3.2,
        4.0,
        4.5,
        5.0,
        9.0,
        f64::NAN,
        f64::INFINITY,
    ]
}

#[test]
fn histograms_bin_samples_into_adjacent_bars() {
    let histogram = Histogram::new(8, latencies()).with_bins(HistogramBins::Count(4));
    let binning = histogram.binning();
    assert_eq!(binning.edges, [1.0, 3.0, 5.0, 7.0, 9.0]);
    assert_eq!(binning.counts, [3, 5, 1, 1]);
    assert_eq!((binning.skipped, binning.outside), (2, 0));
    let expected = [
        "5┤     ████         ",
        " │     ████         ",
        " │ ▅▅▅▅████         ",
        " │ ████████         ",
        " │ ████████▂▂▂▂▂▂▂▂ ",
        "0┤ ████████████████ ",
        " └──────────────────",
        "   1              9 ",
    ];
    assert_eq!(render(Node::histogram(1, histogram), 20, 8), expected);
    // The scene skips nothing it can carry: JSON has no NaN.
    let mut scene = session(20, 8);
    run(
        &mut scene,
        json!({"op": "submit", "root": {"kind": "histogram", "key": 1, "rows": 8, "bins": 4,
            "samples": [1, 2, 2.5, 3, 3.1, 3.2, 4, 4.5, 5, 9]}}),
    )
    .unwrap();
    assert_eq!(screen(&mut scene), expected);
    assert_eq!(
        run(&mut scene, json!({"op": "widget_state", "key": 1})).unwrap(),
        json!({"kind": "histogram", "edges": [1.0, 3.0, 5.0, 7.0, 9.0], "counts": [3, 5, 1, 1],
            "skipped": 0, "outside": 0, "cumulative": false, "orientation": "vertical"})
    );
}

#[test]
fn cumulative_histograms_show_running_totals() {
    let histogram = Histogram::new(8, latencies())
        .with_bins(HistogramBins::Count(4))
        .with_cumulative(true);
    assert_eq!(histogram.binning().counts, [3, 8, 9, 10]);
    assert_eq!(
        render(Node::histogram(1, histogram), 20, 8),
        [
            "10┤        ▃▃▃▃████ ",
            "  │    ▆▆▆▆████████ ",
            "  │    ████████████ ",
            "  │    ████████████ ",
            "  │▆▆▆▆████████████ ",
            " 0┤████████████████ ",
            "  └─────────────────",
            "   1              9 ",
        ]
    );
}

#[test]
fn histogram_bins_follow_width_range_and_automatic_rules() {
    // Fixed width bins start at the range minimum; the last may pass the maximum.
    let width = Histogram::new(4, [0.0, 0.9, 1.0, 2.5]).with_bins(HistogramBins::Width(1.0));
    let binning = width.binning();
    assert_eq!(binning.edges, [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(binning.counts, [2, 1, 1]);
    // An explicit range excludes and reports the samples outside it.
    let ranged = Histogram::new(4, [-1.0, 0.0, 5.0, 10.0, 11.0])
        .with_bins(HistogramBins::Count(2))
        .with_range(0.0, 10.0);
    let binning = ranged.binning();
    assert_eq!(binning.counts, [1, 2]);
    assert_eq!(binning.outside, 2);
    // Sturges' rule: 8 samples give four bins; the maximum lands in the last.
    let auto = Histogram::new(4, (1..=8).map(f64::from));
    let binning = auto.binning();
    assert_eq!(binning.counts, [2, 2, 2, 2]);
    // One distinct value spans a unit range around it.
    let single = Histogram::new(4, [3.0, 3.0]).with_bins(HistogramBins::Count(1));
    assert_eq!(single.binning().edges, [2.5, 3.5]);
    assert_eq!(single.binning().counts, [2]);
    // No samples: one bin over the unit range.
    let empty = Histogram::new(4, Vec::<f64>::new());
    assert_eq!(empty.binning().edges, [0.0, 1.0]);
    assert_eq!(empty.binning().counts, [0]);
    assert_eq!(
        render(Node::histogram(1, empty), 6, 4),
        ["1┤    ", "0┤    ", " └────", "  0  1"]
    );
    // Values at the extremes of f64 bin without overflowing.
    let extreme = Histogram::new(4, [-f64::MAX, 0.0, f64::MAX]).with_bins(HistogramBins::Count(2));
    assert_eq!(extreme.binning().counts, [1, 2]);
    // Too many bins reject the histogram.
    let mut session = session(8, 4);
    for histogram in [
        Histogram::new(4, [0.0, 1.0]).with_bins(HistogramBins::Width(1e-9)),
        Histogram::new(4, [0.0]).with_bins(HistogramBins::Width(0.0)),
        Histogram::new(4, [0.0]).with_bins(HistogramBins::Count(0)),
        Histogram::new(4, [0.0]).with_bins(HistogramBins::Count(MAX_HISTOGRAM_BINS as u16 + 1)),
        Histogram::new(4, [0.0]).with_range(1.0, 1.0),
    ] {
        assert!(matches!(
            session.submit(Node::histogram(1, histogram)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    }
}

#[test]
fn horizontal_histograms_put_the_edges_in_the_gutter() {
    let histogram = Histogram::new(6, [1.0, 2.0, 2.0, 3.0])
        .with_bins(HistogramBins::Count(2))
        .with_orientation(BarOrientation::Horizontal)
        .with_name("rtt");
    assert_eq!(
        render(Node::histogram(1, histogram), 14, 6),
        [
            "1│████        ",
            "3│████████████",
            " │            ",
            " └┬──────────┬",
            "  0          3",
            "█ rtt         ",
        ]
    );
}
