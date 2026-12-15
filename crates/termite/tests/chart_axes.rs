use serde_json::{Value, json};
use termite::{
    ChartAlignment, ChartAnnotation, ChartAxis, ChartAxisSide, ChartDataset, ChartDatasetKind,
    ChartLegend, ChartLegendLimit, ChartLegendPosition, ChartLineStyle, ChartNumberFormat,
    ChartPresentation, ChartScale, ChartTickFormat, ChartTicks, Node, RichText, Session, Size,
    Theme, document,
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

fn render(chart: ChartPresentation, columns: u16, rows: u16) -> Vec<String> {
    let mut session = session(columns, rows);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    screen(&mut session)
}

fn submit(session: &mut Session, presentation: Value) -> Result<Value, String> {
    let request =
        json!({"op": "submit", "root": {"kind": "chart", "key": 1, "presentation": presentation}});
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn si() -> ChartTicks {
    ChartTicks::new(ChartTickFormat::new(ChartNumberFormat::Si))
}

fn log_chart() -> ChartPresentation {
    ChartPresentation::new(
        8,
        ChartAxis::new(0.0, 4.0),
        ChartAxis::new(1.0, 1000.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(si()),
    )
    .without_legend()
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Line,
        [
            (0.0, 1.0),
            (1.0, 10.0),
            (2.0, 100.0),
            (3.0, 0.0),
            (4.0, 1000.0),
        ],
    ))
}

fn annotated_chart() -> ChartPresentation {
    ChartPresentation::new(
        8,
        ChartAxis::new(0.0, 10.0).with_value_ticks(ChartTicks::default()),
        ChartAxis::new(0.0, 1.0).with_value_ticks(ChartTicks::new(ChartTickFormat::new(
            ChartNumberFormat::Percent,
        ))),
    )
    .without_legend()
    .with_annotation(
        ChartAnnotation::horizontal_line(0.75)
            .with_label(RichText::plain("SLO"))
            .with_line(ChartLineStyle::Dashed),
    )
    .with_annotation(ChartAnnotation::horizontal_band(0.0, 0.25).with_label(RichText::plain("low")))
    .with_annotation(
        ChartAnnotation::vertical_line(5.0)
            .with_label(RichText::plain("dep"))
            .with_label_position(ChartAlignment::Start)
            .with_line(ChartLineStyle::Dotted),
    )
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Line,
        [(0.0, 0.1), (10.0, 0.9)],
    ))
}

fn dual_axis_chart() -> ChartPresentation {
    ChartPresentation::new(
        8,
        ChartAxis::new(0.0, 4.0),
        ChartAxis::new(0.0, 100.0).with_ticks([RichText::plain("0"), RichText::plain("100")]),
    )
    .with_y2(
        ChartAxis::new(1.0, 1e3)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(si().with_minor(true))
            .with_title(RichText::plain("req")),
    )
    .with_legend(
        ChartLegend::new(ChartLegendPosition::Top)
            .with_width(ChartLegendLimit::Uncapped)
            .with_height(ChartLegendLimit::Uncapped),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, [(0.0, 0.0), (4.0, 100.0)])
            .with_name(RichText::plain("cpu")),
    )
    .with_dataset(
        ChartDataset::new(
            ChartDatasetKind::Scatter,
            [(0.0, 1e3), (3.0, 30.0), (4.0, 1.0)],
        )
        .with_name(RichText::plain("rps"))
        .with_axis(ChartAxisSide::Right),
    )
}

fn annotated_scene() -> Value {
    json!({
        "rows": 8,
        "legend": null,
        "x": {"min": 0, "max": 10, "value_ticks": {"format": {}}},
        "y": {"min": 0, "max": 1, "value_ticks": {"format": {"number": "percent"}}},
        "annotations": [
            {"kind": "horizontal_line", "value": 0.75, "label": "SLO", "line": "dashed"},
            {"kind": "horizontal_band", "from": 0, "to": 0.25, "label": "low"},
            {"kind": "vertical_line", "value": 5, "label": "dep", "label_position": "start", "line": "dotted"},
        ],
        "datasets": [{"kind": "line", "points": [{"x": 0, "y": 0.1}, {"x": 10, "y": 0.9}]}],
    })
}

const ANNOTATED: [&str; 8] = [
    "100%┤         ┊dep      ",
    "    │╌╌╌╌╌╌╌╌╌┊╌╌╌ SLO ·",
    "50% ┤         ┊  ····   ",
    "    │       ·····       ",
    "    │░░░····░░┊░░░ low ░",
    "0%  ┤···░░░░░░┊░░░░░░░░░",
    "    └┬───┬──┬───┬──┬───┬",
    "     0   2  4   6  8  10",
];

#[test]
fn log_axis_places_powers_and_skips_non_positive_samples() {
    // The sample at y = 0 cannot sit on a log axis, so the line is split there
    // instead of dropping to the bottom, and the lone last sample is a point.
    assert_eq!(
        render(log_chart(), 16, 8),
        [
            "1k ┤           ·",
            "   │            ",
            "100┤      ·     ",
            "   │     ·      ",
            "   │    ·       ",
            "10 ┤   ·        ",
            "   │ ··         ",
            "1  ┤·           ",
        ]
    );
}

#[test]
fn annotations_draw_lines_bands_and_labels() {
    assert_eq!(render(annotated_chart(), 24, 8), ANNOTATED);
}

#[test]
fn scene_annotations_match_the_rust_builders() {
    let mut session = session(24, 8);
    submit(&mut session, annotated_scene()).unwrap();
    assert_eq!(screen(&mut session), ANNOTATED);
}

#[test]
fn second_axis_has_its_own_scale_ticks_title_and_legend_tags() {
    assert_eq!(
        render(dual_axis_chart(), 30, 8),
        [
            "100│●    ┌─────────┐   req┝1k ",
            "   │     │· cpu (L)│ ···  ├   ",
            "   │     │● rps (R)│·     ┝100",
            "   │     └─────────┘      ├   ",
            "   │        ···     ●     ├   ",
            "   │     ···              ┝10 ",
            "   │  ···                 ├   ",
            "0  │··                   ●┝1  ",
        ]
    );
    // The same scene through the protocol.
    let mut session = session(30, 8);
    submit(
        &mut session,
        json!({
            "rows": 8,
            "x": {"min": 0, "max": 4},
            "y": {"min": 0, "max": 100, "ticks": ["0", "100"]},
            "y2": {"min": 1, "max": 1000, "scale": "log10", "title": "req",
                   "value_ticks": {"format": {"number": "si"}, "minor": true}},
            "legend": {"position": "top", "width": "uncapped", "height": "uncapped"},
            "datasets": [
                {"name": "cpu", "kind": "line", "points": [{"x": 0, "y": 0}, {"x": 4, "y": 100}]},
                {"name": "rps", "kind": "scatter", "y_axis": "right",
                 "points": [{"x": 0, "y": 1000}, {"x": 3, "y": 30}, {"x": 4, "y": 1}]},
            ],
        }),
    )
    .unwrap();
    assert_eq!(screen(&mut session), render(dual_axis_chart(), 30, 8));
}

#[test]
fn widget_state_reports_scales_ticks_and_annotations() {
    let mut session = session(24, 8);
    submit(&mut session, annotated_scene()).unwrap();
    let state = document::execute(&mut session, r#"{"op":"widget_state","key":1}"#).unwrap();
    assert_eq!(state["kind"], "chart");
    assert_eq!(state["presentation"], true);
    assert_eq!(
        state["plot"],
        json!({"x": 5, "y": 0, "width": 19, "height": 6})
    );
    assert_eq!(state["axes"]["y"]["scale"], "linear");
    assert_eq!(
        state["axes"]["y"]["ticks"],
        json!([
            {"value": 0.0, "label": "0%", "offset": 5},
            {"value": 0.5, "label": "50%", "offset": 2},
            {"value": 1.0, "label": "100%", "offset": 0},
        ])
    );
    let x: Vec<_> = state["axes"]["x"]["ticks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tick| {
            (
                tick["label"].as_str().unwrap().to_owned(),
                tick["offset"].as_i64().unwrap(),
            )
        })
        .collect();
    let labels = ["0", "2", "4", "6", "8", "10"].map(str::to_owned);
    assert_eq!(
        x,
        labels
            .into_iter()
            .zip([5, 9, 12, 16, 19, 23])
            .collect::<Vec<_>>()
    );
    assert!(state["axes"].get("y2").is_none());
    assert_eq!(
        state["annotations"],
        json!([
            {"kind": "horizontal_line", "visible": true, "row": 1},
            {"kind": "horizontal_band", "visible": true, "rows": [4, 5]},
            {"kind": "vertical_line", "visible": true, "column": 14},
        ])
    );
}

#[test]
fn invalid_axes_and_annotations_are_rejected() {
    let mut session = session(24, 8);
    submit(&mut session, annotated_scene()).unwrap();
    let before = screen(&mut session);
    for (path, value) in [
        ("/y/scale", json!("log10")),
        ("/y/scale", json!("log3")),
        ("/x/value_ticks/format/decimals", json!(10)),
        ("/x/value_ticks/format/number", json!("roman")),
        ("/x/value_ticks/format/suffix", json!("\n")),
        ("/x/value_ticks/minor", json!("yes")),
        ("/x/ticks", json!(["a"])),
        ("/datasets/0/y_axis", json!("right")),
        ("/datasets/0/y_axis", json!("middle")),
        ("/annotations/0/y_axis", json!("right")),
        ("/annotations/0/value", Value::Null),
        ("/annotations/0/from", json!(1)),
        ("/annotations/1/value", json!(0.5)),
        ("/annotations/1/to", Value::Null),
        ("/annotations/0/line", json!("wavy")),
        ("/annotations/0/kind", json!("diagonal_line")),
        ("/annotations/0/label", json!("a\tb")),
        ("/annotations/0/color", json!(1)),
    ] {
        let mut scene = annotated_scene();
        let (parent, key) = path.rsplit_once('/').unwrap();
        let object = scene.pointer_mut(parent).unwrap().as_object_mut().unwrap();
        if value.is_null() {
            object.remove(key);
        } else {
            object.insert(key.to_owned(), value);
        }
        assert!(submit(&mut session, scene).is_err(), "{path} was accepted");
        assert_eq!(screen(&mut session), before, "{path} changed the scene");
    }
    // A vertical mark has no second axis, even when the chart has one.
    let mut scene = annotated_scene();
    scene["y2"] = json!({"min": 0, "max": 1});
    scene["annotations"][2]["y_axis"] = json!("right");
    assert!(submit(&mut session, scene).is_err());
    // Rust values that the protocol cannot carry are rejected too.
    for chart in [
        annotated_chart().with_annotation(ChartAnnotation::horizontal_line(f64::NAN)),
        annotated_chart().with_annotation(ChartAnnotation::vertical_band(0.0, f64::INFINITY)),
        annotated_chart()
            .with_y2(ChartAxis::new(0.0, 1.0).with_value_ticks(si().with_values([f64::NAN]))),
        annotated_chart().with_y2(ChartAxis::new(-1.0, 1.0).with_scale(ChartScale::Log2)),
    ] {
        assert!(session.submit(Node::chart_presentation(1, chart)).is_err());
        assert_eq!(screen(&mut session), before);
    }
}

#[test]
fn annotations_outside_the_axis_are_hidden_and_bands_are_clipped() {
    let chart = ChartPresentation::new(4, ChartAxis::new(0.0, 4.0), ChartAxis::new(0.0, 3.0))
        .without_legend()
        .with_annotation(ChartAnnotation::horizontal_line(5.0).with_label(RichText::plain("x")))
        .with_annotation(ChartAnnotation::vertical_line(-1.0))
        .with_annotation(ChartAnnotation::horizontal_band(2.0, 9.0))
        .with_annotation(ChartAnnotation::vertical_band(3.0, 3.0));
    assert_eq!(
        render(chart, 5, 4),
        [
            "░░░░░", // Band from 2 up to the clipped top.
            "░░░░░",
            "   ░ ", // A one-value vertical band is one column wide.
            "   ░ ",
        ]
    );
}

#[test]
fn log_annotations_skip_non_positive_values_and_bands_reach_the_minimum() {
    let chart = ChartPresentation::new(
        4,
        ChartAxis::new(0.0, 1.0),
        ChartAxis::new(1.0, 1000.0).with_scale(ChartScale::Log10),
    )
    .without_legend()
    .with_annotation(ChartAnnotation::horizontal_line(0.0).with_label(RichText::plain("zero")))
    .with_annotation(ChartAnnotation::horizontal_line(1000.0).with_line(ChartLineStyle::Dotted))
    .with_annotation(ChartAnnotation::horizontal_band(-5.0, 10.0));
    assert_eq!(render(chart, 4, 4), ["┈┈┈┈", "    ", "░░░░", "░░░░"]);
}

#[test]
fn data_over_a_band_keeps_the_band_background() {
    let band = termite::TextStyle::new().with_background(termite::Color::Indexed(4));
    let chart = ChartPresentation::new(3, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 2.0))
        .without_legend()
        .with_annotation(ChartAnnotation::horizontal_band(0.0, 2.0).with_style(band))
        .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, [(1.0, 1.0)]));
    let mut session = session(3, 3);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    let frame = session.draw().unwrap();
    let point = frame.cell(1, 1).unwrap();
    assert_eq!(point.symbol(), "●");
    assert_eq!(point.style().background, termite::Color::Indexed(4));
    assert_eq!(point.style().foreground, termite::Color::Indexed(6));
    assert_eq!(frame.cell(0, 0).unwrap().symbol(), "░");
}

#[test]
fn stylesheet_parts_paint_thresholds_bands_and_labels() {
    let mut session = session(24, 8);
    session
        .set_stylesheet(
            ".chart { chart-threshold-color: #ff0000; chart-band-background: #0000ff; \
             chart-annotation-color: #00ff00; chart-annotation-style: bold; }",
        )
        .unwrap();
    session
        .submit(Node::chart_presentation(1, annotated_chart()).with_class("chart"))
        .unwrap();
    let frame = session.draw().unwrap();
    let cell = |column, row| frame.cell(column, row).unwrap().clone();
    assert_eq!(cell(6, 1).symbol(), "╌");
    assert_eq!(
        cell(6, 1).style().foreground,
        termite::Color::Rgb(255, 0, 0)
    );
    assert_eq!(cell(5, 4).symbol(), "░");
    assert_eq!(
        cell(5, 4).style().background,
        termite::Color::Rgb(0, 0, 255)
    );
    assert_eq!(cell(19, 1).symbol(), "S");
    assert_eq!(
        cell(19, 1).style().foreground,
        termite::Color::Rgb(0, 255, 0)
    );
    assert!(cell(19, 1).style().bold);
    // Without the parts the same cells keep the default paint.
    let mut plain = self::session(24, 8);
    plain
        .submit(Node::chart_presentation(1, annotated_chart()).with_class("chart"))
        .unwrap();
    let frame = plain.draw().unwrap();
    assert_ne!(
        frame.cell(6, 1).unwrap().style().foreground,
        termite::Color::Rgb(255, 0, 0)
    );
}

#[test]
fn no_color_keeps_every_annotation_readable_by_glyph() {
    let mut session = session(24, 8);
    session
        .set_color_policy(
            termite::ColorPolicy::new().with_no_color(termite::NoColorPreference::Enabled),
        )
        .unwrap();
    session
        .set_stylesheet(".chart { chart-threshold-color: #ff0000; }")
        .unwrap();
    session
        .submit(Node::chart_presentation(1, annotated_chart()).with_class("chart"))
        .unwrap();
    assert_eq!(screen(&mut session), ANNOTATED);
}

#[test]
fn tick_formats_cover_units_decimals_negatives_and_time() {
    let format = ChartTickFormat::new;
    let chart = ChartPresentation::new(
        8,
        ChartAxis::new(0.0, 43200.0)
            .with_value_ticks(ChartTicks::new(format(ChartNumberFormat::TimeOfDay)))
            .with_alignment(ChartAlignment::Center),
        ChartAxis::new(-10.0, 10.0).with_value_ticks(ChartTicks::new(
            format(ChartNumberFormat::Plain).with_suffix("°"),
        )),
    )
    .without_legend();
    assert_eq!(
        render(chart, 24, 8),
        [
            "10° ┤                   ",
            "    │                   ",
            "0°  ┤                   ",
            "    │                   ",
            "    │                   ",
            "-10°┤                   ",
            "    └┬────────┬────────┬",
            "   00:00    06:00  12:00",
        ]
    );
    let fixed = ChartPresentation::new(
        5,
        ChartAxis::new(0.0, 1.0),
        ChartAxis::new(0.0, 1.0).with_value_ticks(
            ChartTicks::new(
                format(ChartNumberFormat::Plain)
                    .with_decimals(2)
                    .with_prefix("$"),
            )
            .with_values([0.0, 0.333, 1.0]),
        ),
    )
    .without_legend();
    assert_eq!(
        render(fixed, 15, 5),
        [
            "$1.00┤         ",
            "     │         ",
            "     │         ",
            "$0.33┤         ",
            "$0.00┤         ",
        ]
    );
}

#[test]
fn minor_ticks_mark_the_rule_between_labelled_powers() {
    let chart = ChartPresentation::new(
        10,
        ChartAxis::new(0.0, 1.0),
        ChartAxis::new(1.0, 100.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(si().with_minor(true)),
    )
    .without_legend();
    assert_eq!(
        render(chart, 9, 10),
        [
            "100┥     ",
            "   ┤     ", // 50 to 90 share three rows.
            "   ┤     ",
            "   ┤     ",
            "10 ┥     ",
            "   ┤     ", // 6 to 9
            "   ┤     ", // 4 and 5
            "   ┤     ", // 3
            "   ┤     ", // 2
            "1  ┥     ",
        ]
    );
}

#[test]
fn tiny_and_extreme_charts_never_panic() {
    let extreme = ChartPresentation::new(
        8,
        ChartAxis::new(-f64::MAX, f64::MAX).with_value_ticks(si()),
        ChartAxis::new(1e-300, 1e300)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(si().with_minor(true)),
    )
    .with_y2(ChartAxis::new(-f64::MAX, f64::MAX).with_value_ticks(ChartTicks::default()))
    .with_annotation(ChartAnnotation::horizontal_line(1.0).with_label(RichText::plain("one")))
    .with_annotation(ChartAnnotation::horizontal_band(
        f64::MIN_POSITIVE,
        f64::MAX,
    ))
    .with_annotation(ChartAnnotation::vertical_line(0.0).with_label(RichText::plain("mid")))
    .with_annotation(
        ChartAnnotation::horizontal_line(0.0)
            .with_axis(ChartAxisSide::Right)
            .with_label(RichText::plain("a label much wider than any plot")),
    )
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Bar,
        [
            (-f64::MAX, f64::MAX),
            (0.0, 0.0),
            (f64::MAX, 1e-300),
            (1.0, -1.0),
        ],
    ))
    .with_dataset(
        ChartDataset::new(
            ChartDatasetKind::Area,
            [(-f64::MAX, -f64::MAX), (f64::MAX, f64::MAX)],
        )
        .with_axis(ChartAxisSide::Right),
    );
    for columns in 1..=12 {
        for rows in 1..=8 {
            let lines = render(extreme.clone(), columns, rows);
            assert_eq!(lines.len(), usize::from(rows));
            let empty = render(
                ChartPresentation::new(8, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
                    .with_annotation(ChartAnnotation::vertical_band(0.0, 1.0)),
                columns,
                rows,
            );
            assert!(empty.iter().all(|line| line.chars().all(|c| c == '░')));
        }
    }
    // The extreme scene keeps its powers apart instead of crowding them.
    let mut session = session(30, 8);
    session
        .submit(Node::chart_presentation(1, extreme))
        .unwrap();
    session.draw().unwrap();
    let state = document::execute(&mut session, r#"{"op":"widget_state","key":1}"#).unwrap();
    let ticks = state["axes"]["y"]["ticks"].as_array().unwrap();
    assert!((2..=4).contains(&ticks.len()), "{ticks:?}");
    assert_eq!(state["axes"]["y"]["scale"], "log10");
}

#[test]
fn single_points_and_empty_charts_with_new_axes() {
    let chart = ChartPresentation::new(
        4,
        ChartAxis::new(0.0, 2.0),
        ChartAxis::new(1.0, 100.0).with_scale(ChartScale::Log10),
    )
    .without_legend()
    .with_dataset(ChartDataset::new(ChartDatasetKind::Line, [(1.0, 10.0)]))
    .with_dataset(ChartDataset::new(ChartDatasetKind::Bar, [(2.0, 100.0)]))
    .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, [(0.0, 0.0)]));
    // The bar grows from the axis minimum because its zero baseline cannot
    // sit on a log axis, and the scatter sample at zero is skipped.
    assert_eq!(render(chart, 5, 4), ["    █", "    █", "  · █", "    █"]);
    let empty = ChartPresentation::new(3, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
        .with_y2(
            ChartAxis::new(0.0, 1.0).with_ticks([RichText::plain("lo"), RichText::plain("hi")]),
        );
    assert_eq!(render(empty, 6, 3), ["   │hi", "   │  ", "   │lo"]);
}

#[test]
fn svg_export_carries_annotations_ticks_and_part_colours() {
    let mut session = session(24, 8);
    session
        .set_stylesheet(".chart { chart-threshold-color: #ff0000; }")
        .unwrap();
    session
        .submit(Node::chart_presentation(1, annotated_chart()).with_class("chart"))
        .unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    // The export writes one text element per cell, in reading order.
    let glyphs: String = svg
        .split("</text>")
        .filter_map(|part| part.rsplit_once('>').map(|(_, glyph)| glyph))
        .collect();
    for text in ["SLO", "low", "dep", "100%", "╌╌╌", "░░░", "┊"] {
        assert!(glyphs.contains(text), "{text} missing from the SVG export");
    }
    assert!(
        svg.contains("#ff0000"),
        "the threshold part colour is missing"
    );
}

#[test]
fn axes_combine_with_live_series_and_interactive_charts() {
    // Generated time labels replace X value ticks instead of invalidating
    // the chart, and the right axis and threshold still paint.
    let live = ChartPresentation::new(
        6,
        ChartAxis::new(0.0, 10.0).with_value_ticks(ChartTicks::default()),
        ChartAxis::new(0.0, 4.0).with_value_ticks(ChartTicks::default()),
    )
    .with_y2(
        ChartAxis::new(1.0, 100.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(si()),
    )
    .without_legend()
    .with_annotation(ChartAnnotation::horizontal_line(2.0).with_line(ChartLineStyle::Dashed))
    .with_live(termite::ChartLive {
        follow: true,
        time_labels: Some(termite::ChartTimeLabels::Elapsed),
        ..termite::ChartLive::default()
    })
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Line,
        [(10.0, 1.0), (20.0, 3.0)],
    ));
    let rows = render(live.clone(), 24, 6);
    assert!(rows.iter().any(|row| row.contains("now")), "{rows:?}");
    assert!(rows.iter().any(|row| row.contains('╌')), "{rows:?}");
    assert!(rows.iter().any(|row| row.contains("├100")), "{rows:?}");
    let mut state_session = session(24, 6);
    state_session
        .submit(Node::chart_presentation(1, live))
        .unwrap();
    state_session.draw().unwrap();
    let state = document::execute(&mut state_session, r#"{"op":"widget_state","key":1}"#).unwrap();
    assert_eq!(state["x"], json!([10.0, 20.0]));
    assert_eq!(state["axes"]["x"]["min"], json!(10.0));
    assert_eq!(state["presentation"], json!(true));

    // A following logarithmic X axis keeps its ratio and stays positive.
    let log_live = ChartPresentation::new(
        6,
        ChartAxis::new(1.0, 100.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(si()),
        ChartAxis::new(0.0, 4.0),
    )
    .without_legend()
    .with_live(termite::ChartLive {
        follow: true,
        ..termite::ChartLive::default()
    })
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Scatter,
        [(5.0, 1.0), (50.0, 3.0)],
    ));
    let axis = log_live.displayed_x_axis();
    assert_eq!((axis.min, axis.max), (0.5, 50.0));
    let rows = render(log_live, 24, 6);
    assert!(rows.iter().any(|row| row.contains("10")), "{rows:?}");

    // An interactive chart reserves the right axis gutter like the plain one.
    let dual = dual_axis_chart();
    let plain = render(dual.clone(), 40, 10);
    let mut interactive = session(40, 10);
    interactive
        .submit(Node::interactive_chart(
            1,
            dual,
            termite::ChartInteraction::default(),
        ))
        .unwrap();
    assert_eq!(screen(&mut interactive), plain);
}
