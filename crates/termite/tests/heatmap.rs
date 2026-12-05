//! Heatmaps: scale colors, half-block density, printed values, the shade
//! fallback without color, the calendar preset, widget state, stylesheet
//! parts and the scene protocol.

use serde_json::{Value, json};
use termite::{
    Color, ColorDepth, ColorPolicy, Error, GradientStop, HEATMAP_SHADES, Heatmap, HeatmapCells,
    HeatmapShading, NoColorPreference, Node, Session, Size, Theme, ViewError, document,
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

fn no_color(session: &mut Session) {
    session
        .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
        .unwrap();
}

fn style(session: &mut Session, column: u16, row: u16) -> (Color, Color) {
    let frame = session.draw().unwrap();
    let style = frame.cell(column, row).unwrap().style;
    (style.foreground, style.background)
}

fn run(session: &mut Session, request: Value) -> Result<Value, String> {
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn small() -> Heatmap {
    Heatmap::new([
        [Some(0.0), Some(1.0), Some(2.0)],
        [Some(3.0), None, Some(5.0)],
    ])
    .with_row_labels(["r1", "r2"])
    .with_column_labels(["a", "b", "c"])
}

fn small_scene() -> Value {
    json!({"kind": "heatmap", "key": 1, "values": [[0, 1, 2], [3, null, 5]],
        "row_labels": ["r1", "r2"], "column_labels": ["a", "b", "c"]})
}

const LOW: Color = Color::Rgb(0x44, 0x01, 0x54);
const HIGH: Color = Color::Rgb(0xfd, 0xe7, 0x25);

#[test]
fn values_color_their_cells_through_the_default_scale() {
    let mut session = session(24, 5);
    run(&mut session, json!({"op": "submit", "root": small_scene()})).unwrap();
    let expected = [
        "   a b c                ",
        "r1                      ",
        "r2                      ",
        "   0                  5 ",
        "                        ",
    ];
    assert_eq!(screen(&mut session), expected);
    // Two columns per value, colored by background.
    assert_eq!(style(&mut session, 3, 1).1, LOW);
    assert_eq!(style(&mut session, 4, 1).1, LOW);
    assert_eq!(style(&mut session, 5, 1).1, Color::Rgb(54, 58, 106));
    assert_eq!(style(&mut session, 7, 2).1, HIGH);
    // A missing value leaves its cells blank.
    assert_eq!(style(&mut session, 5, 2).1, Color::Default);
    // The color bar runs from the bottom to the top of the scale.
    assert_eq!(style(&mut session, 5, 3).1, LOW);
    assert_eq!(style(&mut session, 20, 3).1, HIGH);
    // The Rust builders draw the same heatmap.
    let mut rust = self::session(24, 5);
    rust.submit(Node::heatmap(1, small())).unwrap();
    assert_eq!(screen(&mut rust), expected);
    assert_eq!(style(&mut rust, 5, 1).1, Color::Rgb(54, 58, 106));
    assert_eq!(
        run(&mut session, json!({"op": "widget_state", "key": 1})).unwrap(),
        json!({"kind": "heatmap", "rows": 2, "columns": 3, "range": [0.0, 5.0],
            "cells": "full", "shading": false})
    );
}

#[test]
fn no_color_sessions_shade_cells_from_space_to_full_block() {
    let mut session = session(24, 5);
    no_color(&mut session);
    session.submit(Node::heatmap(1, small())).unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "   a b c                ",
            "r1   ░░▒▒               ",
            "r2 ▓▓  ██               ",
            "   0    ░░░▒▒▒▓▓▓████ 5 ",
            "                        ",
        ]
    );
    assert_eq!(
        run(&mut session, json!({"op": "widget_state", "key": 1})).unwrap()["shading"],
        json!(true)
    );
    // Monochrome depth shades too.
    let mut monochrome = self::session(24, 5);
    monochrome.set_color_depth(ColorDepth::Monochrome).unwrap();
    monochrome.submit(Node::heatmap(1, small())).unwrap();
    assert_eq!(screen(&mut monochrome)[2], "r2 ▓▓  ██               ");
    assert_eq!(HEATMAP_SHADES, [' ', '░', '▒', '▓', '█']);
}

#[test]
fn always_shading_colors_the_shade_glyphs() {
    let mut session = session(10, 3);
    session
        .submit(Node::heatmap(
            1,
            Heatmap::new([[Some(0.0), Some(10.0)]]).with_shading(HeatmapShading::Always),
        ))
        .unwrap();
    assert_eq!(screen(&mut session)[0], "  ██      ");
    assert_eq!(style(&mut session, 2, 0).0, HIGH);
    // Never keeps colored cells even without color, which the policy then strips.
    let mut plain = self::session(10, 3);
    no_color(&mut plain);
    plain
        .submit(Node::heatmap(
            1,
            Heatmap::new([[Some(0.0), Some(10.0)]]).with_shading(HeatmapShading::Never),
        ))
        .unwrap();
    assert_eq!(screen(&mut plain)[0], "          ");
}

#[test]
fn half_blocks_put_two_value_rows_in_each_terminal_row() {
    let heatmap = Heatmap::new([
        vec![Some(0.0), Some(4.0), None],
        vec![Some(4.0), None, Some(4.0)],
        vec![Some(0.0)],
    ])
    .with_cells(HeatmapCells::HalfBlock)
    .with_cell_width(1)
    .with_legend(false);
    let mut session = session(3, 2);
    session.submit(Node::heatmap(1, heatmap.clone())).unwrap();
    assert_eq!(screen(&mut session), ["▀▀▄", "▀  "]);
    assert_eq!(style(&mut session, 0, 0), (LOW, HIGH));
    assert_eq!(style(&mut session, 1, 0), (HIGH, Color::Default));
    assert_eq!(style(&mut session, 2, 0), (HIGH, Color::Default));
    assert_eq!(style(&mut session, 0, 1), (LOW, Color::Default));
    // Without color a pair shades by the mean of its values.
    let mut shaded = self::session(3, 2);
    no_color(&mut shaded);
    shaded.submit(Node::heatmap(1, heatmap)).unwrap();
    assert_eq!(screen(&mut shaded), ["▒██", "   "]);
}

#[test]
fn printed_values_contrast_with_their_cells() {
    let heatmap = Heatmap::new([[Some(0.0), Some(9.5), Some(123.0)]])
        .with_range(0.0, 10.0)
        .with_cell_width(4)
        .with_values_shown(1)
        .with_legend(false);
    let mut session = session(12, 1);
    session.submit(Node::heatmap(1, heatmap)).unwrap();
    // 123.0 does not fit four cells and is left out; it clamps to the top.
    assert_eq!(screen(&mut session), ["0.0 9.5     "]);
    assert_eq!(style(&mut session, 0, 0), (Color::Rgb(255, 255, 255), LOW));
    assert_eq!(style(&mut session, 5, 0).0, Color::Rgb(0, 0, 0));
    assert_eq!(style(&mut session, 9, 0).1, HIGH);
}

#[test]
fn custom_scales_and_ranges_map_values() {
    let mut session = session(8, 2);
    run(
        &mut session,
        json!({"op": "submit", "root": {"kind": "heatmap", "key": 1, "values": [[-5, 5, 50]],
            "scale": [0x01000000, 0x01ffffff], "range": {"min": 0, "max": 10},
            "cell_width": 1, "decimals": 1}}),
    )
    .unwrap();
    assert_eq!(style(&mut session, 0, 0).1, Color::Rgb(0, 0, 0));
    assert_eq!(style(&mut session, 1, 0).1, Color::Rgb(127, 127, 127));
    assert_eq!(style(&mut session, 2, 0).1, Color::Rgb(255, 255, 255));
    assert_eq!(screen(&mut session)[1], "0.0 10.0");
    // Positioned stops follow their positions.
    let heatmap = Heatmap::new([[Some(0.25)]])
        .with_range(0.0, 1.0)
        .with_scale(vec![
            GradientStop::new(0.0, Color::Rgb(0, 0, 0)),
            GradientStop::new(0.25, Color::Rgb(200, 0, 0)),
            GradientStop::new(1.0, Color::Rgb(0, 0, 0)),
        ]);
    let mut session = self::session(4, 2);
    session.submit(Node::heatmap(1, heatmap)).unwrap();
    assert_eq!(style(&mut session, 0, 0).1, Color::Rgb(200, 0, 0));
}

#[test]
fn the_calendar_preset_lays_out_weeks_by_weekday() {
    // Ten days starting on a Wednesday span two weeks.
    let days = (0..10).map(|day| Some(f64::from(day)));
    let heatmap = Heatmap::calendar(2, days).with_cell_width(1);
    assert_eq!(heatmap.dimensions(), (7, 2));
    assert_eq!(heatmap.values[2][0], Some(0.0));
    assert_eq!(heatmap.values[0][1], Some(5.0));
    assert_eq!(heatmap.values[0][0], None);
    let mut session = session(12, 8);
    no_color(&mut session);
    session.submit(Node::heatmap(1, heatmap)).unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "Mon  ▒      ",
            "     ▓      ",
            "Wed  ▓      ",
            "     █      ",
            "Fri ░█      ",
            "    ░       ",
            "    ▒       ",
            "    0  ░▓█ 9",
        ]
    );
    let mut scene = self::session(12, 8);
    no_color(&mut scene);
    run(
        &mut scene,
        json!({"op": "submit", "root": {"kind": "heatmap", "key": 1, "cell_width": 1,
            "calendar": {"first_weekday": 2, "days": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]}}}),
    )
    .unwrap();
    assert_eq!(screen(&mut scene), screen(&mut session));
}

#[test]
fn stylesheet_parts_paint_labels_legend_and_missing_cells() {
    let mut session = session(24, 5);
    session
        .submit(Node::heatmap(1, small()).identified("map"))
        .unwrap();
    session
        .set_stylesheet(
            "#map { heatmap-label-color: #ff0000; heatmap-legend-color: #00ff00; \
             heatmap-missing-background: #333333; }",
        )
        .unwrap();
    assert_eq!(style(&mut session, 0, 1).0, Color::Rgb(255, 0, 0));
    assert_eq!(style(&mut session, 3, 0).0, Color::Rgb(255, 0, 0));
    assert_eq!(style(&mut session, 3, 3).0, Color::Rgb(0, 255, 0));
    assert_eq!(style(&mut session, 5, 2).1, Color::Rgb(0x33, 0x33, 0x33));
    // Present cells keep the scale.
    assert_eq!(style(&mut session, 7, 2).1, HIGH);
}

#[test]
fn edge_cases_render_without_panicking() {
    let render = |heatmap: Heatmap, columns, rows| {
        let mut session = session(columns, rows);
        session.submit(Node::heatmap(1, heatmap)).unwrap();
        screen(&mut session)
    };
    // No values: only the legend over the unit range.
    let empty = Heatmap::new(Vec::<Vec<Option<f64>>>::new());
    assert_eq!(empty.value_range(), (0.0, 1.0));
    assert_eq!(render(empty, 8, 2), ["0      1", "        "]);
    // One value fills the top of an automatic range that includes zero.
    let single = Heatmap::new([[Some(7.0)]]).with_legend(false);
    assert_eq!(single.value_range(), (0.0, 7.0));
    let mut session = self::session(2, 1);
    session.submit(Node::heatmap(1, single)).unwrap();
    assert_eq!(style(&mut session, 0, 0).1, HIGH);
    // A one-cell area shows the first cell.
    assert_eq!(
        render(
            Heatmap::new([[Some(1.0), Some(2.0)]]).with_cell_width(1),
            1,
            1
        ),
        [" "]
    );
    // Non-finite values are missing.
    let gaps = Heatmap::new([[Some(f64::NAN), Some(f64::INFINITY), Some(1.0)]]);
    assert_eq!(gaps.value_range(), (0.0, 1.0));
    // Extreme values stay finite in normalization.
    let mut session = self::session(4, 1);
    session
        .submit(Node::heatmap(
            1,
            Heatmap::new([[Some(-f64::MAX), Some(f64::MAX)]]).with_cell_width(1),
        ))
        .unwrap();
    assert_eq!(style(&mut session, 0, 0).1, LOW);
    assert_eq!(style(&mut session, 1, 0).1, HIGH);
    // Narrow widths clip columns and drop labels that do not fit.
    let wide = Heatmap::new([vec![Some(1.0); 50]])
        .with_column_labels(["first", "second"])
        .with_legend(false);
    assert_eq!(render(wide, 6, 2)[0], "first ");
    // Short heights give up the legend, then the column labels.
    assert_eq!(
        render(small(), 24, 2),
        ["r1                      ", "r2                      "]
    );
}

#[test]
fn invalid_heatmaps_are_rejected() {
    let reject = |heatmap: Heatmap| {
        let mut session = session(10, 4);
        assert!(matches!(
            session.submit(Node::heatmap(1, heatmap)),
            Err(Error::InvalidView(ViewError::InvalidWidget(1)))
        ));
    };
    reject(Heatmap::new([[Some(1.0)]]).with_cell_width(0));
    reject(Heatmap::new([[Some(1.0)]]).with_range(1.0, 0.0));
    reject(Heatmap::new([[Some(1.0)]]).with_values_shown(7));
    reject(Heatmap::new([[Some(1.0)]]).with_rows(0));
    reject(Heatmap::new([[Some(1.0)]]).with_row_labels(["\u{7}"]));
    reject(Heatmap::new([[Some(1.0)]]).with_scale(vec![GradientStop::new(0.0, Color::Default)]));
    reject(Heatmap::new([[Some(1.0)]]).with_scale(vec![
        GradientStop::new(0.0, Color::Rgb(0, 0, 0)),
        GradientStop::new(0.5, Color::Rgb(0, 0, 0)),
    ]));
    let mut session = session(10, 4);
    for root in [
        json!({"kind": "heatmap", "key": 1}),
        json!({"kind": "heatmap", "key": 1, "values": [[1]], "calendar": {"days": [1]}}),
        json!({"kind": "heatmap", "key": 1, "calendar": {"first_weekday": 7, "days": [1]}}),
        json!({"kind": "heatmap", "key": 1, "values": [[1]], "cells": "quarter"}),
        json!({"kind": "heatmap", "key": 1, "values": [["hot"]]}),
    ] {
        assert!(
            run(&mut session, json!({"op": "submit", "root": root})).is_err(),
            "{root}"
        );
    }
}
