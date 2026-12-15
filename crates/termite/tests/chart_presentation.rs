use serde_json::{Value, json};
use termite::{
    AttributedRichText, ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind, ChartLegend,
    ChartLegendLimit, ChartLegendPosition, ChartPresentation, Color, Error, MarkerMode, Node,
    RichText, Session, Size, TextSpan, TextStyle, Theme, ViewError, document,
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

fn submit(session: &mut Session, presentation: Value) -> Result<Value, String> {
    let request =
        json!({"op": "submit", "root": {"kind": "chart", "key": 1, "presentation": presentation}});
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn scene() -> Value {
    json!({
        "rows": 6,
        "x": {"min": 0, "max": 4, "ticks": ["0", "4"]},
        "y": {"min": 0, "max": 2, "ticks": ["0", "2"]},
        "legend": {"position": "top_left", "width": "uncapped", "height": "uncapped"},
        "datasets": [
            {"name": "up", "kind": "line", "points": [{"x": 0, "y": 0}, {"x": 4, "y": 2}]},
            {"kind": "scatter", "points": [{"x": 4, "y": 0}]},
        ],
    })
}

fn builder_scene() -> ChartPresentation {
    ChartPresentation::new(
        6,
        ChartAxis::new(0.0, 4.0).with_ticks([RichText::plain("0"), RichText::plain("4")]),
        ChartAxis::new(0.0, 2.0).with_ticks([RichText::plain("0"), RichText::plain("2")]),
    )
    .with_legend(
        ChartLegend::new(ChartLegendPosition::TopLeft)
            .with_width(ChartLegendLimit::Uncapped)
            .with_height(ChartLegendLimit::Uncapped),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, [(0.0, 0.0), (4.0, 2.0)])
            .with_name(RichText::plain("up")),
    )
    .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, [(4.0, 0.0)]))
}

#[test]
fn rust_builders_match_the_shared_scene() {
    let mut scene_session = session(12, 6);
    submit(&mut scene_session, scene()).unwrap();
    let mut rust_session = session(12, 6);
    rust_session
        .submit(Node::chart_presentation(1, builder_scene()))
        .unwrap();
    let expected = screen(&mut scene_session);
    assert_eq!(screen(&mut rust_session), expected);
    assert_eq!(
        expected,
        [
            "2│┌────┐  ··",
            " ││· up│··  ",
            " │└────┘    ",
            "0│··       ●",
            " └──────────",
            "  0        4",
        ]
    );
}

#[test]
fn invalid_presentations_leave_the_previous_scene() {
    let mut session = session(12, 6);
    submit(&mut session, scene()).unwrap();
    let before = screen(&mut session);
    let mut invalid = Vec::new();
    for (path, value) in [
        ("/x/max", json!(0)),
        ("/y/min", json!(3)),
        ("/rows", json!(0)),
        ("/legend/width", json!({"fraction": 1.5})),
        ("/legend/height", json!({"fraction": -0.5})),
        ("/datasets/0/marker", json!({"custom": "界"})),
        ("/datasets/0/name", json!("a\nb")),
        ("/x/ticks/0", json!("\t")),
        ("/y/title", json!([{"text": "\u{7}"}])),
        ("/datasets/1/kind", json!("pie")),
        ("/legend/position", json!("center")),
        ("/x/alignment", json!("justify")),
    ] {
        let mut scene = scene();
        let (parent, key) = path.rsplit_once('/').unwrap();
        match scene.pointer_mut(parent).unwrap() {
            Value::Object(object) => {
                object.insert(key.to_owned(), value);
            }
            Value::Array(array) => array[key.parse::<usize>().unwrap()] = value,
            _ => unreachable!(),
        }
        invalid.push((path, scene));
    }
    for (path, scene) in invalid {
        assert!(submit(&mut session, scene).is_err(), "{path} was accepted");
        assert_eq!(screen(&mut session), before, "{path} changed the scene");
    }
    // A presentation cannot be combined with the legacy chart or its marker list.
    let legacy =
        json!({"x": {"min": 0, "max": 1}, "y": {"min": 0, "max": 1}, "rows": 2, "series": []});
    for root in [
        json!({"kind": "chart", "key": 1, "chart": legacy, "presentation": scene()}),
        json!({"kind": "chart", "key": 1, "presentation": scene(), "marker_modes": ["braille"]}),
        json!({"kind": "chart", "key": 1}),
    ] {
        let request = json!({"op": "submit", "root": root});
        assert!(document::execute(&mut session, &request.to_string()).is_err());
        assert_eq!(screen(&mut session), before);
    }
}

#[test]
fn non_finite_rust_values_are_rejected() {
    let mut session = session(12, 6);
    session
        .submit(Node::chart_presentation(1, builder_scene()))
        .unwrap();
    let before = screen(&mut session);
    let mut cases = Vec::new();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut chart = builder_scene();
        chart.datasets[0].points[1].1 = value;
        cases.push(chart);
        let mut chart = builder_scene();
        chart.x.max = value;
        cases.push(chart);
        let mut chart = builder_scene();
        chart.datasets[1].baseline = value;
        cases.push(chart);
        let mut chart = builder_scene();
        chart.legend = Some(ChartLegend::default().with_width(ChartLegendLimit::Fraction(value)));
        cases.push(chart);
    }
    for chart in cases {
        assert!(matches!(
            session.submit(Node::chart_presentation(1, chart)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
        assert_eq!(screen(&mut session), before);
    }
}

#[test]
fn extreme_samples_keep_their_direction_through_the_plot() {
    // A line from far outside each corner crosses the plot through its center.
    let chart = ChartPresentation::new(5, ChartAxis::new(-1.0, 1.0), ChartAxis::new(-1.0, 1.0))
        .without_legend()
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, [(-1e300, -1e300), (1e300, 1e300)])
                .with_marker(MarkerMode::Custom('x')),
        );
    let mut session = session(5, 5);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    assert_eq!(
        screen(&mut session),
        ["    x", "   x ", "  x  ", " x   ", "x    "]
    );
}

#[test]
fn a_subnormal_axis_span_draws_lines_without_running_out_of_memory() {
    // Halving `0..5e-324` rounds the span to zero. Positions became NaN, no
    // piece of the line ever counted as short, and splitting it allocated
    // until the process ran out of memory (fuzz target `chart_values`).
    let chart = ChartPresentation::new(4, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 5e-324))
        .without_legend()
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Line, [(0.0, 0.0), (1e300, 1.0)])
                .with_marker(MarkerMode::Custom('x')),
        );
    let mut session = session(4, 4);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    // The line leaves the subnormal band within the first column.
    assert_eq!(screen(&mut session), ["x   ", "x   ", "x   ", "x   "]);
}

#[test]
fn legend_visibility_never_moves_the_plot() {
    let wide = ChartPresentation::new(8, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Area, [(0.0, 0.25), (1.0, 0.75)])
                .with_name(RichText::plain("level"))
                .with_marker(MarkerMode::Braille),
        );
    for position in [
        ChartLegendPosition::TopLeft,
        ChartLegendPosition::Top,
        ChartLegendPosition::TopRight,
        ChartLegendPosition::Left,
        ChartLegendPosition::Right,
        ChartLegendPosition::BottomLeft,
        ChartLegendPosition::Bottom,
        ChartLegendPosition::BottomRight,
    ] {
        let shown = wide.clone().with_legend(
            ChartLegend::new(position)
                .with_width(ChartLegendLimit::Uncapped)
                .with_height(ChartLegendLimit::Uncapped),
        );
        let hidden = wide.clone().without_legend();
        let mut session = session(20, 8);
        session.submit(Node::chart_presentation(1, shown)).unwrap();
        let with_legend = screen(&mut session);
        session.submit(Node::chart_presentation(1, hidden)).unwrap();
        let without = screen(&mut session);
        let mut covered = 0;
        for (shown, hidden) in with_legend.iter().zip(&without) {
            for (shown, hidden) in shown.chars().zip(hidden.chars()) {
                if shown != hidden {
                    // Only the overlay box differs; plotted cells elsewhere are identical.
                    assert!("┌┐└┘─│ level⣿".contains(shown), "{position:?}: {shown:?}");
                    covered += 1;
                }
            }
        }
        assert!(covered > 0, "{position:?} legend did not appear");
    }
}

#[test]
fn absent_and_empty_names_are_distinct() {
    let chart = |names: [Option<&str>; 2]| {
        let mut chart =
            ChartPresentation::new(6, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
                .with_legend(
                    ChartLegend::new(ChartLegendPosition::TopLeft)
                        .with_width(ChartLegendLimit::Uncapped)
                        .with_height(ChartLegendLimit::Uncapped),
                );
        for (index, name) in names.into_iter().enumerate() {
            let mut dataset = ChartDataset::new(ChartDatasetKind::Scatter, [(1.0, 0.0)])
                .with_marker(MarkerMode::Custom(['a', 'b'][index]));
            dataset.name = name.map(|name| RichText::plain(name).into());
            chart = chart.with_dataset(dataset);
        }
        chart
    };
    let mut session = session(10, 6);
    session
        .submit(Node::chart_presentation(1, chart([Some("n"), None])))
        .unwrap();
    assert_eq!(
        screen(&mut session)[..3],
        ["┌───┐     ", "│a n│     ", "└───┘     "]
    );
    session
        .submit(Node::chart_presentation(1, chart([Some("n"), Some("")])))
        .unwrap();
    assert_eq!(
        screen(&mut session)[..4],
        ["┌───┐     ", "│a n│     ", "│b  │     ", "└───┘     "]
    );
    // With no named datasets there is no legend at all.
    session
        .submit(Node::chart_presentation(1, chart([None, None])))
        .unwrap();
    assert!(screen(&mut session).iter().all(|row| !row.contains('┌')));
}

#[test]
fn dataset_style_applies_over_each_name_span() {
    let name = AttributedRichText::new(vec![
        TextSpan::plain("b")
            .styled(TextStyle {
                foreground: Some(Color::Indexed(4)),
                bold: Some(false),
                ..TextStyle::default()
            })
            .into(),
        TextSpan::plain("g")
            .styled(TextStyle {
                background: Some(Color::Indexed(2)),
                ..TextStyle::default()
            })
            .into(),
    ]);
    let red = TextStyle {
        foreground: Some(Color::Indexed(1)),
        bold: Some(true),
        ..TextStyle::default()
    };
    let chart = ChartPresentation::new(6, ChartAxis::new(0.0, 1.0), ChartAxis::new(0.0, 1.0))
        .with_legend(
            ChartLegend::new(ChartLegendPosition::TopLeft)
                .with_width(ChartLegendLimit::Cells(6))
                .with_height(ChartLegendLimit::Cells(3)),
        )
        .with_dataset(
            ChartDataset::new(ChartDatasetKind::Scatter, [(1.0, 0.0)])
                .with_name(name)
                .with_style(red),
        );
    let mut session = session(10, 6);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    let frame = session.draw().unwrap();
    let marker = frame.cell(9, 5).unwrap();
    assert_eq!(
        (marker.symbol.as_str(), marker.style.foreground),
        ("●", Color::Indexed(1))
    );
    assert!(marker.style.bold);
    let first = frame.cell(3, 1).unwrap();
    assert_eq!(first.symbol, "b");
    assert_eq!(first.style.foreground, Color::Indexed(1));
    assert!(first.style.bold);
    let second = frame.cell(4, 1).unwrap();
    assert_eq!(second.symbol, "g");
    assert_eq!(second.style.foreground, Color::Indexed(1));
    assert_eq!(second.style.background, Color::Indexed(2));
}

#[test]
fn wide_ticks_keep_their_width_and_give_way_before_the_plot() {
    let chart = ChartPresentation::new(
        4,
        ChartAxis::new(0.0, 1.0)
            .with_ticks([RichText::plain("界"), RichText::plain("終わり")])
            .with_alignment(ChartAlignment::Center),
        ChartAxis::new(0.0, 1.0).with_ticks([RichText::plain("底底底底"), RichText::plain("上")]),
    )
    .without_legend()
    .with_dataset(ChartDataset::new(ChartDatasetKind::Scatter, [(0.0, 0.0)]));
    let mut session = session(20, 4);
    session
        .submit(Node::chart_presentation(1, chart.clone()))
        .unwrap();
    let frame = session.draw().unwrap();
    // The eight-cell label exceeds a third of the width and is suppressed;
    // the two-cell label keeps its width in the six-column gutter.
    assert_eq!(frame.cell(0, 0).unwrap().symbol, "上");
    assert_eq!(frame.cell(0, 0).unwrap().width, 2);
    assert_eq!(frame.cell(0, 1).unwrap().symbol, " ");
    // The last label is pulled inside the right edge.
    let labels: String = (0..20)
        .map(|column| frame.cell(column, 3).unwrap().symbol.as_str())
        .collect();
    assert_eq!(labels, "       界     終わり");
    assert_eq!(frame.cell(19, 3).unwrap().symbol, "");
    // Too narrow for both labels: the overlapping one is suppressed.
    let mut session = self::session(8, 4);
    session.submit(Node::chart_presentation(1, chart)).unwrap();
    let frame = session.draw().unwrap();
    let labels: String = (0..8)
        .map(|column| frame.cell(column, 3).unwrap().symbol.as_str())
        .collect();
    assert_eq!(labels, "   界   ");
    assert_eq!(frame.cell(0, 0).unwrap().symbol, "上");
}
