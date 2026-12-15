//! Candlestick and box plot datasets of the chart presentation.

use serde_json::{Value, json};
use termite::{
    BoxStats, Candle, CandleDirection, ChartAxis, ChartBox, ChartBoxData, ChartDataset,
    ChartDatasetKind, ChartLegend, ChartLegendLimit, ChartLegendPosition, ChartOrientation,
    ChartPresentation, Color, ColorPolicy, Error, NoColorPreference, Node, RichText, Session, Size,
    Theme, ViewError, document,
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
                .map(|column| frame.cell(column, row).unwrap().symbol())
                .collect()
        })
        .collect()
}

fn submit(session: &mut Session, presentation: Value) -> Result<Value, String> {
    let request =
        json!({"op": "submit", "root": {"kind": "chart", "key": 1, "presentation": presentation}});
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn widget_state(session: &mut Session) -> Value {
    document::execute(
        session,
        &json!({"op": "widget_state", "key": 1}).to_string(),
    )
    .unwrap()
}

fn foreground(session: &mut Session, column: u16, row: u16) -> Color {
    session
        .draw()
        .unwrap()
        .cell(column, row)
        .unwrap()
        .style()
        .foreground
}

/// A rising, a falling and a doji candle on a 7 by 6 plot, one value per row.
fn candles() -> Value {
    json!({
        "rows": 6,
        "x": {"min": 0, "max": 2},
        "y": {"min": 0, "max": 5},
        "legend": null,
        "datasets": [{"kind": "candlestick", "candles": [
            {"x": 0, "open": 1, "high": 4, "low": 0, "close": 3},
            {"x": 1, "open": 4, "high": 5, "low": 1, "close": 2},
            {"x": 2, "open": 2, "high": 4, "low": 0, "close": 2},
        ]}],
    })
}

const CANDLES: [&str; 6] = [
    "   │   ", //
    "│  █  │", //
    "║  █  │", //
    "║  █  ┼", //
    "║  │  │", //
    "│     │",
];

#[test]
fn candles_draw_hollow_rising_filled_falling_and_doji_bodies() {
    let mut session = session(7, 6);
    submit(&mut session, candles()).unwrap();
    assert_eq!(screen(&mut session), CANDLES);
    // Rising candles default to green, falling candles to red.
    assert_eq!(foreground(&mut session, 0, 2), Color::Indexed(2));
    assert_eq!(foreground(&mut session, 3, 2), Color::Indexed(1));
    assert_eq!(foreground(&mut session, 6, 3), Color::Indexed(2));
    // The summary fields sit beside the plot, axes and point counts.
    let state = widget_state(&mut session);
    assert_eq!(state["kind"], "chart");
    let dataset = &state["datasets"][0];
    for (field, value) in [
        ("kind", json!("candlestick")),
        ("candles", json!(3)),
        ("rising", json!(1)),
        ("falling", json!(1)),
        ("doji", json!(1)),
        ("points", json!(0)),
    ] {
        assert_eq!(dataset[field], value, "{field}");
    }
}

#[test]
fn rust_builders_match_the_scene() {
    let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
        .without_legend()
        .with_dataset(ChartDataset::candlestick([
            Candle::new(0.0, 1.0, 4.0, 0.0, 3.0),
            Candle::new(1.0, 4.0, 5.0, 1.0, 2.0),
            Candle::new(2.0, 2.0, 4.0, 0.0, 2.0),
        ]));
    assert_eq!(
        chart.datasets[0]
            .candles
            .iter()
            .map(Candle::direction)
            .collect::<Vec<_>>(),
        [
            CandleDirection::Rising,
            CandleDirection::Falling,
            CandleDirection::Doji
        ]
    );
    let mut session = session(7, 6);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    assert_eq!(screen(&mut session), CANDLES);
}

#[test]
fn bodies_stay_distinct_without_color() {
    let mut session = session(7, 6);
    session
        .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
        .unwrap();
    submit(&mut session, candles()).unwrap();
    assert_eq!(screen(&mut session), CANDLES);
    assert_eq!(foreground(&mut session, 0, 2), Color::Default);
}

#[test]
fn doji_ticks_join_only_the_wicks_they_have() {
    let mut session = session(4, 3);
    submit(
        &mut session,
        json!({
            "rows": 3, "x": {"min": 0, "max": 3}, "y": {"min": 0, "max": 2}, "legend": null,
            "datasets": [{"kind": "candlestick", "candles": [
                {"x": 0, "open": 1, "high": 2, "low": 0, "close": 1},
                {"x": 1, "open": 2, "high": 2, "low": 0, "close": 2},
                {"x": 2, "open": 0, "high": 2, "low": 0, "close": 0},
                {"x": 3, "open": 1, "high": 1, "low": 1, "close": 1},
            ]}],
        }),
    )
    .unwrap();
    assert_eq!(screen(&mut session), ["│┬│ ", "┼││─", "││┴ "]);
}

#[test]
fn volumes_draw_eighth_bars_under_the_candles() {
    let mut session = session(4, 8);
    submit(
        &mut session,
        json!({
            "rows": 8, "x": {"min": 0, "max": 3}, "y": {"min": 0, "max": 100}, "legend": null,
            "datasets": [{"kind": "candlestick", "candles": [
                {"x": 0, "open": 90, "high": 100, "low": 80, "close": 95, "volume": 8},
                {"x": 1, "open": 95, "high": 100, "low": 80, "close": 85, "volume": 3},
                {"x": 2, "open": 90, "high": 95, "low": 85, "close": 90, "volume": 0.01},
                {"x": 3, "open": 90, "high": 95, "low": 85, "close": 90},
            ]}],
        }),
    )
    .unwrap();
    let rows = screen(&mut session);
    // The band is a quarter of the plot: two rows, sixteen eighths at the peak.
    assert_eq!(rows[6], "█   ");
    assert_eq!(rows[7], "█▆▁ ");
    let frame = session.draw().unwrap();
    let peak = frame.cell(0, 7).unwrap();
    assert_eq!(peak.style().foreground, Color::Indexed(2));
    assert!(frame.text_attributes(0, 7).unwrap().dim);
    assert_eq!(
        frame.cell(1, 7).unwrap().style().foreground,
        Color::Indexed(1)
    );
    // Three of eight is six of the band's sixteen eighths.
    assert_eq!(frame.cell(1, 6).unwrap().symbol(), " ");
}

#[test]
fn stylesheet_parts_restyle_candles_and_volumes() {
    let mut session = session(7, 6);
    session
        .set_stylesheet(
            "Chart { candle-rising-color: #00ff00; candle-falling-color: #ff0000; \
             candle-falling-style: bold; }",
        )
        .unwrap();
    submit(&mut session, candles()).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 2).unwrap().style().foreground,
        Color::Rgb(0, 255, 0)
    );
    let falling = frame.cell(3, 2).unwrap();
    assert_eq!(falling.style().foreground, Color::Rgb(255, 0, 0));
    assert!(falling.style().bold);
    assert_eq!(screen(&mut session), CANDLES);
}

#[test]
fn candles_clip_to_the_plot_and_skip_outside_positions() {
    let mut session = session(3, 3);
    submit(
        &mut session,
        json!({
            "rows": 3, "x": {"min": 0, "max": 2}, "y": {"min": 0, "max": 2}, "legend": null,
            "datasets": [{"kind": "candlestick", "candles": [
                {"x": 0, "open": -1e300, "high": 1e300, "low": -1e308, "close": 1e299},
                {"x": 1, "open": 5, "high": 6, "low": 4, "close": 4.5},
                {"x": 2, "open": -5, "high": -4, "low": -6, "close": -4.5},
                {"x": 9, "open": 1, "high": 2, "low": 0, "close": 2},
            ]}],
        }),
    )
    .unwrap();
    assert_eq!(screen(&mut session), ["║  ", "║  ", "║  "]);
}

#[test]
fn empty_and_tiny_candle_charts_render_without_data() {
    for (columns, rows) in [(1, 1), (2, 1), (1, 3), (12, 4)] {
        let mut session = session(columns, rows);
        submit(
            &mut session,
            json!({"rows": rows, "x": {"min": 0, "max": 1}, "y": {"min": 0, "max": 1},
                   "legend": null, "datasets": [{"kind": "candlestick"}]}),
        )
        .unwrap();
        assert!(screen(&mut session).iter().all(|row| row.trim().is_empty()));
        let mut chart = candles();
        chart["rows"] = json!(rows);
        submit(&mut session, chart).unwrap();
        let painted = screen(&mut session);
        assert_eq!(painted.len(), usize::from(rows));
    }
}

#[test]
fn invalid_candles_are_rejected() {
    let mut session = session(7, 6);
    submit(&mut session, candles()).unwrap();
    for (path, value) in [
        ("/datasets/0/candles/0/low", json!(2)),
        ("/datasets/0/candles/0/high", json!(2)),
        ("/datasets/0/candles/0/volume", json!(-1)),
        ("/datasets/0/points", json!([{"x": 0, "y": 0}])),
        (
            "/datasets/0/boxes",
            json!([{"position": 0, "samples": [1]}]),
        ),
        ("/datasets/0/candles/0/open", json!("1")),
    ] {
        let mut scene = candles();
        let (parent, key) = path.rsplit_once('/').unwrap();
        scene
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.to_owned(), value);
        assert!(submit(&mut session, scene).is_err(), "{path} was accepted");
        assert_eq!(screen(&mut session), CANDLES, "{path} changed the scene");
    }
    let mut line = candles();
    line["datasets"][0]["kind"] = json!("line");
    assert!(submit(&mut session, line).is_err());
    for value in [f64::NAN, f64::INFINITY] {
        for field in 0..5 {
            let mut candle = Candle::new(0.0, 1.0, 4.0, 0.0, 3.0);
            *[
                &mut candle.x,
                &mut candle.open,
                &mut candle.high,
                &mut candle.low,
                &mut candle.close,
            ][field] = value;
            let chart =
                ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
                    .with_dataset(ChartDataset::candlestick([candle]));
            assert!(matches!(
                session.submit(Node::chart_presentation(1, chart)),
                Err(Error::InvalidView(ViewError::InvalidWidget(1)))
            ));
        }
        let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
            .with_dataset(ChartDataset::candlestick([Candle::new(
                0.0, 1.0, 4.0, 0.0, 3.0,
            )
            .with_volume(value)]));
        assert!(session.submit(Node::chart_presentation(1, chart)).is_err());
    }
    assert_eq!(screen(&mut session), CANDLES);
}

#[test]
fn the_candlestick_legend_uses_the_rising_color() {
    let chart = ChartPresentation::new(5, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
        .with_legend(
            ChartLegend::new(ChartLegendPosition::TopLeft)
                .with_width(ChartLegendLimit::Uncapped)
                .with_height(ChartLegendLimit::Uncapped),
        )
        .with_dataset(ChartDataset::candlestick([]).with_name(RichText::plain("BTC")));
    let mut session = session(10, 5);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    assert_eq!(
        &screen(&mut session)[..3],
        ["┌─────┐   ", "│┃ BTC│   ", "└─────┘   "]
    );
    assert_eq!(foreground(&mut session, 1, 1), Color::Indexed(2));
}

// ─── Box plots ──────────────────────────────────────────────────────────────

#[test]
fn samples_use_interpolated_quartiles_and_tukey_whiskers() {
    let stats = BoxStats::from_samples(&[20.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]).unwrap();
    assert_eq!(
        stats,
        BoxStats::new(1.0, 3.0, 5.0, 7.0, 8.0).with_outliers([20.0])
    );
    // Even counts interpolate between the closest ranks.
    let stats = BoxStats::from_samples(&[4.0, 3.0, 2.0, 1.0]).unwrap();
    assert_eq!(stats, BoxStats::new(1.0, 1.75, 2.5, 3.25, 4.0));
    // A whisker never ends inside the box, even when the nearest sample
    // within the fence lies beyond the interpolated quartile.
    let stats = BoxStats::from_samples(&[0.0, 10.0, 10.0, 10.0]).unwrap();
    assert_eq!(
        stats,
        BoxStats::new(7.5, 7.5, 10.0, 10.0, 10.0).with_outliers([0.0])
    );
    // Both fences produce outliers, in ascending order.
    let stats = BoxStats::from_samples(&[50.0, 10.0, 11.0, 12.0, 13.0, 14.0, -30.0, 15.0]).unwrap();
    assert_eq!(stats.outliers, [-30.0, 50.0]);
    assert_eq!((stats.min, stats.max), (10.0, 15.0));
    // One sample collapses every statistic.
    assert_eq!(
        BoxStats::from_samples(&[-2.5]).unwrap(),
        BoxStats::new(-2.5, -2.5, -2.5, -2.5, -2.5)
    );
    // Extreme magnitudes stay finite.
    let stats = BoxStats::from_samples(&[-f64::MAX, f64::MAX]).unwrap();
    assert!(stats.q1.is_finite() && stats.q3.is_finite());
    assert_eq!(stats.median, 0.0);
    for samples in [
        &[][..],
        &[1.0, f64::NAN],
        &[f64::INFINITY],
        &[f64::NEG_INFINITY, 1.0],
    ] {
        assert_eq!(BoxStats::from_samples(samples), None, "{samples:?}");
    }
}

fn boxes() -> Value {
    json!({
        "rows": 12,
        "x": {"min": -0.5, "max": 2.5},
        "y": {"min": 0, "max": 20, "ticks": ["0", "20"]},
        "legend": null,
        "datasets": [{"kind": "box_plot", "boxes": [
            {"position": 0, "label": "a", "min": 2, "q1": 5, "median": 8, "q3": 12, "max": 18,
             "outliers": [19.5]},
            {"position": 1, "label": "bb", "samples": [1, 2, 3, 4, 5, 6, 7, 8, 20]},
            {"position": 2, "label": "ccc", "min": 10, "q1": 10, "median": 11, "q3": 14,
             "max": 14},
        ]}],
    })
}

const BOXES: [&str; 12] = [
    "20│   ○      ○          ",
    "  │  ─┬─                ",
    "  │   │                 ",
    "  │   │           ┌───┐ ",
    "  │ ┌─┴─┐         ╞═══╡ ",
    "  │ ╞═══╡   ─┬─   └───┘ ",
    "  │ │   │  ┌─┴─┐        ",
    "  │ └─┬─┘  ╞═══╡        ",
    "  │  ─┴─   └─┬─┘        ",
    "0 │         ─┴─         ",
    "  └─────────────────────",
    "      a      bb    ccc  ",
];

#[test]
fn vertical_boxes_draw_whiskers_medians_outliers_and_labels() {
    let mut session = session(24, 12);
    submit(&mut session, boxes()).unwrap();
    assert_eq!(screen(&mut session), BOXES);
    let frame = session.draw().unwrap();
    // Boxes use the palette color, and the median is bold.
    let edge = frame.cell(5, 4).unwrap();
    assert_eq!(edge.style().foreground, Color::Indexed(6));
    assert!(!edge.style().bold);
    assert!(frame.cell(6, 5).unwrap().style().bold);
    assert_eq!(
        widget_state(&mut session)["datasets"][0]["boxes"][1],
        json!({"position": 1.0, "label": "bb", "min": 1.0, "q1": 3.0, "median": 5.0,
               "q3": 7.0, "max": 8.0, "outliers": [20.0]})
    );
}

#[test]
fn rust_box_builders_match_the_scene() {
    let chart = ChartPresentation::new(
        12,
        ChartAxis::new(-0.5, 2.5),
        ChartAxis::new(0.0, 20.0).with_ticks([RichText::plain("0"), RichText::plain("20")]),
    )
    .without_legend()
    .with_dataset(ChartDataset::box_plot([
        ChartBox::new(
            0.0,
            BoxStats::new(2.0, 5.0, 8.0, 12.0, 18.0).with_outliers([19.5]),
        )
        .with_label("a"),
        ChartBox::from_samples(1.0, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 20.0])
            .with_label("bb"),
        ChartBox::new(2.0, BoxStats::new(10.0, 10.0, 11.0, 14.0, 14.0)).with_label("ccc"),
    ]));
    assert!(matches!(
        chart.datasets[0].boxes[1].data,
        ChartBoxData::Samples(_)
    ));
    let mut session = session(24, 12);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    assert_eq!(screen(&mut session), BOXES);
}

#[test]
fn narrow_slots_draw_single_column_boxes() {
    let mut session = session(4, 6);
    submit(
        &mut session,
        json!({
            "rows": 6, "x": {"min": 0, "max": 3}, "y": {"min": 0, "max": 5}, "legend": null,
            "datasets": [{"kind": "box_plot", "boxes": [
                {"position": 0, "min": 0, "q1": 1, "median": 2, "q3": 3, "max": 5},
                {"position": 1, "min": 1, "q1": 1, "median": 1, "q3": 1, "max": 1},
                // No spread: both other samples are outliers.
                {"position": 3, "samples": [2, 3, 3, 3, 4]},
            ]}],
        }),
    )
    .unwrap();
    assert_eq!(
        screen(&mut session),
        ["┬   ", "│  ○", "█  ━", "━  ○", "█━  ", "┴   "]
    );
}

#[test]
fn horizontal_boxes_lie_on_the_y_axis() {
    let mut session = session(24, 9);
    submit(
        &mut session,
        json!({
            "rows": 9,
            "x": {"min": 0, "max": 20, "ticks": ["0", "20"]},
            "y": {"min": -0.5, "max": 1.5},
            "legend": null,
            "datasets": [{"kind": "box_plot", "orientation": "horizontal", "boxes": [
                {"position": 0, "label": "p50", "min": 2, "q1": 5, "median": 8, "q3": 12,
                 "max": 18, "outliers": [19.5]},
                {"position": 1, "label": "p99", "samples": [1, 2, 3, 4, 5, 6, 7, 8, 20]},
            ]}],
        }),
    )
    .unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "   │                    ",
            "   │                    ",
            "p99│ ├─██┃██┤          ○",
            "   │                    ",
            "   │                    ",
            "p50│  ├──███┃███─────┤ ○",
            "   │                    ",
            "   └────────────────────",
            "    0                 20",
        ]
    );
    // With room for three rows per box the box gets edges.
    let mut session = self::session(16, 8);
    submit(
        &mut session,
        json!({
            "rows": 8, "x": {"min": 0, "max": 15}, "y": {"min": 0, "max": 1}, "legend": null,
            "datasets": [{"kind": "box_plot", "orientation": "horizontal", "boxes": [
                {"position": 0.5, "min": 1, "q1": 4, "median": 7, "q3": 10, "max": 14},
            ]}],
        }),
    )
    .unwrap();
    assert_eq!(
        &screen(&mut session)[3..6],
        ["    ┌──╥──┐     ", " ├──┤  ║  ├───┤ ", "    └──╨──┘     ",]
    );
    assert_eq!(
        widget_state(&mut session)["datasets"][0]["orientation"],
        "horizontal"
    );
}

#[test]
fn ticks_take_the_place_of_category_labels() {
    let mut scene = boxes();
    scene["x"]["ticks"] = json!(["L", "R"]);
    let mut session = session(24, 12);
    submit(&mut session, scene).unwrap();
    let rows = screen(&mut session);
    assert_eq!(rows[11], "   L                   R");
}

#[test]
fn stylesheet_parts_restyle_boxes_medians_and_outliers() {
    let mut session = session(24, 12);
    session
        .set_stylesheet(
            "Chart { box-plot-color: #0000ff; box-median-color: #ff0000; \
             box-median-style: not bold; box-outlier-color: #00ff00; }",
        )
        .unwrap();
    submit(&mut session, boxes()).unwrap();
    assert_eq!(screen(&mut session), BOXES);
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(5, 4).unwrap().style().foreground,
        Color::Rgb(0, 0, 255)
    );
    let median = frame.cell(6, 5).unwrap();
    assert_eq!(median.style().foreground, Color::Rgb(255, 0, 0));
    assert!(!median.style().bold);
    assert_eq!(
        frame.cell(6, 0).unwrap().style().foreground,
        Color::Rgb(0, 255, 0)
    );
}

#[test]
fn boxes_clip_and_survive_tiny_areas() {
    let mut scene = boxes();
    scene["y"] = json!({"min": 6, "max": 9});
    let mut session = session(24, 12);
    submit(&mut session, scene).unwrap();
    // Without Y ticks each box widens to seven columns. Only the parts
    // between 6 and 9 remain, and the third box lies wholly above the plot.
    assert_eq!(
        screen(&mut session),
        [
            " │     │                ",
            " │     │                ",
            " │     │                ",
            " ╞═════╡   ─┬─          ",
            " │     │    │           ",
            " │     │    │           ",
            " │     │ ┌──┴──┐        ",
            " │     │ │     │        ",
            " │     │ │     │        ",
            " │     │ │     │        ",
            "────────────────────────",
            "    a       bb    ccc   ",
        ]
    );
    for (columns, rows) in [(1, 1), (3, 2), (2, 12)] {
        let mut scene = boxes();
        scene["rows"] = json!(rows);
        let mut session = self::session(columns, rows);
        submit(&mut session, scene).unwrap();
        assert_eq!(screen(&mut session).len(), usize::from(rows));
    }
}

#[test]
fn invalid_boxes_are_rejected() {
    let mut session = session(24, 12);
    submit(&mut session, boxes()).unwrap();
    for (path, value) in [
        ("/datasets/0/boxes/0/q1", json!(9)),
        ("/datasets/0/boxes/0/max", json!(11)),
        ("/datasets/0/boxes/0/samples", json!([1, 2])),
        ("/datasets/0/boxes/1/samples", json!([])),
        ("/datasets/0/boxes/1/min", json!(0)),
        ("/datasets/0/boxes/0/label", json!("a\nb")),
        ("/datasets/0/boxes/0/extra", json!(1)),
        ("/datasets/0/orientation", json!("diagonal")),
        (
            "/datasets/0/candles",
            json!([{"x": 0, "open": 1, "high": 1, "low": 1, "close": 1}]),
        ),
    ] {
        let mut scene = boxes();
        let (parent, key) = path.rsplit_once('/').unwrap();
        scene
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.to_owned(), value);
        assert!(submit(&mut session, scene).is_err(), "{path} was accepted");
        assert_eq!(screen(&mut session), BOXES, "{path} changed the scene");
    }
    let mut stats = boxes();
    stats["datasets"][0]["boxes"][0]
        .as_object_mut()
        .unwrap()
        .remove("median");
    assert!(submit(&mut session, stats).is_err());
    for value in [f64::NAN, f64::INFINITY] {
        for chart_box in [
            ChartBox::new(value, BoxStats::new(1.0, 2.0, 3.0, 4.0, 5.0)),
            ChartBox::new(0.0, BoxStats::new(1.0, 2.0, value, 4.0, 5.0)),
            ChartBox::new(
                0.0,
                BoxStats::new(1.0, 2.0, 3.0, 4.0, 5.0).with_outliers([value]),
            ),
            ChartBox::from_samples(0.0, [1.0, value]),
        ] {
            let chart =
                ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
                    .with_dataset(
                        ChartDataset::box_plot([chart_box])
                            .with_orientation(ChartOrientation::Horizontal),
                    );
            assert!(matches!(
                session.submit(Node::chart_presentation(1, chart)),
                Err(Error::InvalidView(ViewError::InvalidWidget(1)))
            ));
        }
    }
    let mut points = ChartDataset::box_plot([]);
    points.points.push((0.0, 0.0));
    let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
        .with_dataset(points);
    assert!(session.submit(Node::chart_presentation(1, chart)).is_err());
    assert_eq!(ChartDatasetKind::BoxPlot, ChartDataset::box_plot([]).kind);
    assert_eq!(screen(&mut session), BOXES);
}

#[test]
fn snapshots_export_candles_and_boxes_as_svg() {
    let mut session = session(24, 12);
    submit(&mut session, boxes()).unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    assert!(svg.contains('╞') && svg.contains('═') && svg.contains('○'));
    let mut session = self::session(7, 6);
    submit(&mut session, candles()).unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    assert!(svg.contains('║') && svg.contains('█') && svg.contains('┼'));
}

/// The Python binding replays the same scene and compares it with this file.
#[test]
fn the_candlestick_snapshot_matches_the_stored_file() {
    let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
        .without_legend()
        .with_dataset(ChartDataset::candlestick([
            Candle::new(0.0, 1.0, 4.0, 0.0, 3.0).with_volume(2.0),
            Candle::new(1.0, 4.0, 5.0, 1.0, 2.0).with_volume(4.0),
            Candle::new(2.0, 2.0, 4.0, 0.0, 2.0),
        ]));
    let mut session = session(7, 6);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    termite::assert_snapshot!(session, "chart_candlestick");
}

#[test]
fn candles_follow_a_logarithmic_y_axis_and_stay_on_the_left_axis() {
    let mut session = session(3, 7);
    let scene = |y_axis: &str| {
        json!({
            "rows": 7,
            "x": {"min": 0, "max": 2},
            "y": {"min": 1, "max": 1000, "scale": "log10"},
            "y2": {"min": 0, "max": 1},
            "legend": null,
            "datasets": [{"kind": "candlestick", "y_axis": y_axis, "candles": [
                {"x": 1, "open": 10, "high": 1000, "low": 1, "close": 100},
            ]}],
        })
    };
    submit(&mut session, scene("left")).unwrap();
    // Each decade takes two rows, so the body spans 10 to 100 in the middle.
    assert_eq!(
        screen(&mut session),
        [" │ ", " │ ", " ║ ", " ║ ", " ║ ", " │ ", " │ "]
    );
    // Candles and boxes measure against the left Y axis only.
    assert!(submit(&mut session, scene("right")).is_err());
}
