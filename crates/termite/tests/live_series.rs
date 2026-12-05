//! Live time series: rolling chart datasets and sparklines.

use std::time::Instant;

use serde_json::{Value, json};
use termite::{
    ChartAxis, ChartDataset, ChartDatasetKind, ChartLive, ChartPresentation, ChartTimeLabels,
    Error, Node, RichText, SeriesAppend, Session, Size, Sparkline, SparklineSample, Theme,
    ViewError, document,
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

fn execute(session: &mut Session, request: Value) -> Result<Value, String> {
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

/// A 14 by 6 line chart whose X axis follows the newest point.
fn live_scene() -> Value {
    json!({
        "rows": 6,
        "x": {"min": 0, "max": 10},
        "y": {"min": 0, "max": 4, "ticks": ["0", "4"]},
        "legend": null,
        "live": {"capacity": 50, "follow": true, "time_labels": "elapsed", "tick_count": 2},
        "datasets": [{"name": "cpu", "kind": "line", "points": []}],
    })
}

fn live_builder() -> ChartPresentation {
    ChartPresentation::new(
        6,
        ChartAxis::new(0.0, 10.0),
        ChartAxis::new(0.0, 4.0).with_ticks([RichText::plain("0"), RichText::plain("4")]),
    )
    .without_legend()
    .with_live(
        ChartLive::default()
            .with_capacity(50)
            .following()
            .with_time_labels(ChartTimeLabels::Elapsed, 2),
    )
    .with_dataset(ChartDataset::new(ChartDatasetKind::Line, []).with_name(RichText::plain("cpu")))
}

fn submit_live(session: &mut Session) {
    execute(
        session,
        json!({"op": "submit", "root": {"kind": "chart", "key": 1, "presentation": live_scene()}}),
    )
    .unwrap();
}

fn append(session: &mut Session, dataset: Value, points: &[(f64, f64)]) -> Result<Value, String> {
    let points: Vec<_> = points
        .iter()
        .map(|(x, y)| json!({"x": x, "y": y}))
        .collect();
    execute(
        session,
        json!({"op": "append_chart_points", "key": 1, "dataset": dataset, "points": points}),
    )
}

#[test]
fn appended_points_slide_the_axis_and_elapsed_labels() {
    let mut scene = session(14, 6);
    submit_live(&mut scene);
    let mut rust = session(14, 6);
    rust.submit(Node::chart_presentation(1, live_builder()))
        .unwrap();
    // Before any point the declared range shows with generated labels.
    assert_eq!(
        screen(&mut scene),
        [
            "4│            ",
            " │            ",
            " │            ",
            "0│            ",
            " └────────────",
            "  -10s     now",
        ]
    );
    let points = [(0.0, 0.0), (5.0, 4.0), (10.0, 0.0)];
    assert_eq!(
        append(&mut scene, json!("cpu"), &points).unwrap(),
        json!({"length": 3, "dropped": 0})
    );
    assert_eq!(
        rust.append_chart_points(1, "cpu", &points).unwrap(),
        SeriesAppend {
            length: 3,
            dropped: 0
        }
    );
    let expected = [
        "4│     ··     ",
        " │   ··  ··   ",
        " │ ··      ·· ",
        "0│·          ·",
        " └────────────",
        "  -10s     now",
    ];
    assert_eq!(screen(&mut scene), expected);
    assert_eq!(screen(&mut rust), expected);
    // Five seconds later the peak moves halfway to the left edge.
    append(&mut scene, json!(0), &[(15.0, 4.0)]).unwrap();
    assert_eq!(
        screen(&mut scene),
        [
            "4│·          ·",
            " │ ··      ·· ",
            " │   ··  ··   ",
            "0│     ··     ",
            " └────────────",
            "  -10s     now",
        ]
    );
    // The state also carries the plot and axes of ABI 1.134.
    let state = execute(&mut scene, json!({"op": "widget_state", "key": 1})).unwrap();
    assert_eq!(state["kind"], json!("chart"));
    assert_eq!(state["x"], json!([5.0, 15.0]));
    assert_eq!(
        state["datasets"],
        json!([{"kind": "line", "points": 4, "newest": [15.0, 4.0]}])
    );
    assert_eq!(state["axes"]["x"]["min"], json!(5.0));
}

#[test]
fn clock_labels_follow_local_seconds() {
    let mut session = session(24, 4);
    let chart = ChartPresentation::new(4, ChartAxis::new(0.0, 60.0), ChartAxis::new(0.0, 1.0))
        .without_legend()
        .with_live(
            ChartLive::default()
                .following()
                .with_time_labels(ChartTimeLabels::Clock, 2),
        )
        .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, []));
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    // 12:34:56 local time, as Unix seconds plus a UTC offset.
    let now = 1_700_000_000.0 - 1_700_000_000.0 % 86_400.0 + 45_296.0;
    session
        .append_chart_points(1, 0usize, &[(now, 0.5)])
        .unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "                        ",
            "                       ●",
            "────────────────────────",
            "12:33:56        12:34:56",
        ]
    );
}

#[test]
fn capacity_and_window_bound_the_retained_points() {
    let mut session = session(20, 6);
    let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 10.0), ChartAxis::new(0.0, 1.0))
        .with_live(ChartLive::default().with_capacity(4))
        .with_dataset(ChartDataset::new(ChartDatasetKind::Line, []))
        .with_dataset(ChartDataset::new(ChartDatasetKind::Line, []));
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    let points: Vec<_> = (0..6).map(|x| (f64::from(x), 0.5)).collect();
    assert_eq!(
        session.append_chart_points(1, 0usize, &points).unwrap(),
        SeriesAppend {
            length: 4,
            dropped: 2
        }
    );
    let chart = session.chart_presentation(1).unwrap();
    assert_eq!(chart.datasets[0].points[0], (2.0, 0.5));
    assert!(chart.datasets[1].points.is_empty());

    // A window keeps one point before its start so lines reach the edge.
    let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 10.0), ChartAxis::new(0.0, 1.0))
        .with_live(ChartLive::default().with_window(3.0))
        .with_dataset(ChartDataset::new(ChartDatasetKind::Line, []));
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    let appended = session.append_chart_points(1, 0usize, &points).unwrap();
    assert_eq!(
        appended,
        SeriesAppend {
            length: 5,
            dropped: 1
        }
    );
    let appended = session
        .append_chart_points(1, 0usize, &[(9.0, 0.0)])
        .unwrap();
    assert_eq!(appended.length, 2);
    assert_eq!(
        session.chart_presentation(1).unwrap().datasets[0].points,
        [(5.0, 0.5), (9.0, 0.0)]
    );
}

#[test]
fn invalid_appends_change_nothing() {
    let mut session = session(14, 6);
    submit_live(&mut session);
    append(&mut session, json!("cpu"), &[(1.0, 1.0), (2.0, 2.0)]).unwrap();
    let before = screen(&mut session);
    for (dataset, points) in [
        (json!("gpu"), json!([{"x": 3, "y": 1}])),
        (json!(1), json!([{"x": 3, "y": 1}])),
        // Decreasing X within the batch and before the last point.
        (json!(0), json!([{"x": 4, "y": 1}, {"x": 3, "y": 1}])),
        (json!(0), json!([{"x": 1.5, "y": 1}])),
        (json!(0), json!([{"x": 3, "y": "high"}])),
        (json!(-1), json!([{"x": 3, "y": 1}])),
    ] {
        let request =
            json!({"op": "append_chart_points", "key": 1, "dataset": dataset, "points": points});
        assert!(
            execute(&mut session, request.clone()).is_err(),
            "{request} was accepted"
        );
        assert_eq!(screen(&mut session), before, "{request} changed the chart");
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for point in [(3.0, value), (value, 1.0)] {
            assert!(matches!(
                session.append_chart_points(1, 0usize, &[(4.0, 1.0), point]),
                Err(Error::InvalidView(ViewError::InvalidWidget(1)))
            ));
        }
    }
    assert_eq!(
        session.chart_presentation(1).unwrap().datasets[0].points,
        [(1.0, 1.0), (2.0, 2.0)]
    );
    // An empty append succeeds without a change.
    assert_eq!(
        append(&mut session, json!(0), &[]).unwrap(),
        json!({"length": 2, "dropped": 0})
    );
    assert_eq!(screen(&mut session), before);
    // Other components and the legacy chart reject appends.
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "plain"),
                Node::widget(
                    3,
                    termite::Widget::chart(termite::Chart {
                        x: termite::ChartRange { min: 0, max: 1 },
                        y: termite::ChartRange { min: 0, max: 1 },
                        rows: 3,
                        legend: false,
                        x_label: None,
                        y_label: None,
                        series: Vec::new(),
                    }),
                ),
            ],
        ))
        .unwrap();
    for key in [2, 3] {
        assert!(matches!(
            session.append_chart_points(key, 0usize, &[(0.0, 0.0)]),
            Err(Error::InvalidView(ViewError::UnsupportedProperty(k))) if k == key
        ));
    }
    assert!(matches!(
        session.append_chart_points(9, 0usize, &[(0.0, 0.0)]),
        Err(Error::InvalidView(ViewError::UnknownComponent(9)))
    ));
}

#[test]
fn invalid_live_policies_are_rejected_at_submit() {
    let mut session = session(14, 6);
    for live in [
        json!({"capacity": 0}),
        json!({"window": 0}),
        json!({"window": -1}),
        json!({"tick_count": 1}),
        json!({"time_labels": "weekday"}),
        json!({"unknown": true}),
    ] {
        let mut scene = live_scene();
        scene["live"] = live.clone();
        let request =
            json!({"op": "submit", "root": {"kind": "chart", "key": 1, "presentation": scene}});
        assert!(
            execute(&mut session, request).is_err(),
            "{live} was accepted"
        );
    }
}

#[test]
fn edge_values_and_tiny_areas_render_without_panicking() {
    for (columns, rows) in [(1, 1), (2, 1), (3, 2), (1, 6), (40, 1)] {
        let mut session = session(columns, rows);
        submit_live(&mut session);
        append(
            &mut session,
            json!(0),
            &[(-5.0, -3.0), (0.0, 1e300), (1e300, -1e300)],
        )
        .unwrap();
        let painted = screen(&mut session);
        assert_eq!(painted.len(), usize::from(rows));
    }
    // A single negative point in a negative range sits on the right edge.
    let mut session = session(8, 4);
    let chart = ChartPresentation::new(4, ChartAxis::new(-10.0, -5.0), ChartAxis::new(-2.0, 0.0))
        .without_legend()
        .with_live(ChartLive::default().following())
        .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, []));
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    session
        .append_chart_points(1, 0usize, &[(-20.0, -1.0)])
        .unwrap();
    assert_eq!(
        screen(&mut session),
        ["        ", "        ", "       ●", "        "]
    );
    let chart = session.chart_presentation(1).unwrap().displayed_x_axis();
    assert_eq!((chart.min, chart.max), (-25.0, -20.0));
}

#[test]
fn an_append_repaints_only_the_chart_region() {
    let mut session = session(20, 9);
    let chart = live_builder();
    session
        .submit(Node::column(
            10,
            vec![
                Node::label(11, "above"),
                Node::chart_presentation(1, chart),
                Node::label(12, "below"),
            ],
        ))
        .unwrap();
    session
        .append_chart_points(1, 0usize, &[(0.0, 1.0), (1.0, 2.0)])
        .unwrap();
    let before = session.draw().unwrap();
    let changes = session
        .append_chart_points(1, "cpu", &[(2.0, 3.0)])
        .unwrap();
    assert_eq!(changes.length, 3);
    let after = session.draw().unwrap();
    assert_eq!(
        before.geometry(),
        after.geometry(),
        "an append never relayouts"
    );
    let chart = after
        .geometry()
        .iter()
        .find(|entry| entry.key == 1)
        .unwrap()
        .bounds;
    let mut changed = 0;
    for row in 0..after.size().rows {
        for column in 0..after.size().columns {
            if before.cell(column, row) != after.cell(column, row) {
                changed += 1;
                assert!(
                    chart.contains(i32::from(column), i32::from(row)),
                    "cell {column},{row} outside the chart changed"
                );
            }
        }
    }
    assert!(changed > 0);
}

#[test]
fn ten_thousand_appends_stay_bounded_and_cheap() {
    let mut session = session(40, 10);
    let chart = ChartPresentation::new(8, ChartAxis::new(0.0, 100.0), ChartAxis::new(0.0, 1.0))
        .with_live(ChartLive::default().with_capacity(200).following())
        .with_dataset(ChartDataset::new(ChartDatasetKind::Line, []));
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    let request = |x: u32| {
        json!({
            "op": "append_chart_points", "key": 1, "dataset": 0,
            "points": [{"x": x, "y": x % 2}],
        })
        .to_string()
    };
    // The payload depends only on the new points, not on the retained ones.
    assert!(request(9_999).len() <= request(0).len() + 4);
    let started = Instant::now();
    for x in 0..10_000 {
        let reply = document::execute(&mut session, &request(x)).unwrap();
        assert!(reply["length"].as_u64().unwrap() <= 200);
        if x % 1_000 == 0 {
            session.draw().unwrap();
        }
    }
    let elapsed = started.elapsed();
    let chart = session.chart_presentation(1).unwrap();
    // The followed span of 100 plus the point just before it.
    assert_eq!(chart.datasets[0].points.len(), 102);
    assert_eq!(chart.datasets[0].points.last(), Some(&(9_999.0, 1.0)));
    // Generous for unoptimized CI builds; resubmitting the chart each time
    // would also parse and diff the whole scene.
    assert!(elapsed.as_secs() < 20, "10k appends took {elapsed:?}");
}

#[test]
fn sparklines_roll_at_their_column_count() {
    let mut session = session(6, 1);
    let plot = Sparkline {
        samples: vec![1.into(), 2.into()],
        columns: 4,
        bounds: Some((0, 8)),
        ..Sparkline::default()
    };
    session.submit(Node::sparkline(1, plot)).unwrap();
    assert_eq!(screen(&mut session), ["▁▂    "]);
    let samples: Vec<SparklineSample> = [3, 4, 5].into_iter().map(Into::into).collect();
    assert_eq!(
        session.append_sparkline_samples(1, &samples, None).unwrap(),
        SeriesAppend {
            length: 4,
            dropped: 1
        }
    );
    assert_eq!(screen(&mut session), ["▂▃▄▅  "]);
    // Absent samples, styled samples and an explicit capacity.
    let reply = execute(
        &mut session,
        json!({"op": "append_sparkline_samples", "key": 1, "capacity": 2,
               "samples": [null, {"value": 8}]}),
    )
    .unwrap();
    assert_eq!(reply, json!({"length": 2, "dropped": 4}));
    assert_eq!(screen(&mut session), ["░█    "]);
    assert!(
        execute(
            &mut session,
            json!({"op": "append_sparkline_samples", "key": 1, "capacity": 0, "samples": [1]}),
        )
        .is_err()
    );
    // A plain integer sparkline is static text and rejects appends.
    execute(
        &mut session,
        json!({"op": "submit", "root": {"kind": "sparkline", "key": 1, "samples": [1], "columns": 4}}),
    )
    .unwrap();
    assert!(matches!(
        session.append_sparkline_samples(1, &samples, None),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(1)))
    ));
}
