//! Pie and donut charts.

use serde_json::{Value, json};
use termite::{
    Color, ColorDepth, ColorPolicy, Error, MarkerMode, NoColorPreference, Node, PieChart, PieFill,
    PieLegendPosition, PieSlice, Session, Size, TextStyle, Theme, ViewError, document,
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

fn submit(session: &mut Session, pie: Value) -> Result<Value, String> {
    let mut root = json!({"kind": "pie", "key": 1});
    root.as_object_mut()
        .unwrap()
        .extend(pie.as_object().unwrap().clone());
    let request = json!({"op": "submit", "root": root});
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn widget_state(session: &mut Session) -> Value {
    document::execute(
        session,
        &json!({"op": "widget_state", "key": 1}).to_string(),
    )
    .unwrap()
}

fn style(session: &mut Session, column: u16, row: u16) -> (String, Color, Color) {
    let frame = session.draw().unwrap();
    let cell = frame.cell(column, row).unwrap();
    (
        cell.symbol.clone(),
        cell.style.foreground,
        cell.style.background,
    )
}

/// Two equal halves in half blocks: the first slice on the right.
fn halves() -> Value {
    json!({
        "rows": 4,
        "marker": "half_block",
        "legend": "none",
        "slices": [{"label": "A", "value": 1}, {"label": "B", "value": 1}],
    })
}

const HALVES: [&str; 4] = ["▄████▄", "██████", "▀████▀", "      "];

#[test]
fn half_block_pies_are_circles_split_clockwise_from_twelve() {
    let mut session = session(8, 4);
    submit(&mut session, halves()).unwrap();
    // The 2:1 cell aspect makes a four-row pie eight columns wide; the
    // remaining width centers it.
    assert_eq!(
        screen(&mut session),
        [" ▄████▄ ", "████████", "████████", " ▀████▀ "]
    );
    let left = style(&mut session, 1, 1);
    let right = style(&mut session, 6, 1);
    assert_eq!(left.1, Color::Indexed(5));
    assert_eq!(right.1, Color::Indexed(6));
    let mut session = self::session(6, 4);
    submit(&mut session, halves()).unwrap();
    assert_eq!(screen(&mut session), HALVES);
    // Six columns limit the diameter to three rows.
    assert_eq!(style(&mut session, 1, 1).1, Color::Indexed(5));
    // Starting at 90 degrees puts the first slice in the bottom half.
    let mut rotated = halves();
    rotated["start_angle"] = json!(90);
    submit(&mut session, rotated).unwrap();
    assert_eq!(screen(&mut session)[0], HALVES[0]);
    assert_eq!(style(&mut session, 2, 0).1, Color::Indexed(5));
    assert_eq!(style(&mut session, 2, 2).1, Color::Indexed(6));
    // A row split between slices uses both half-block colors.
    assert_eq!(
        style(&mut session, 0, 1),
        ("▀".to_owned(), Color::Indexed(5), Color::Indexed(6))
    );
}

#[test]
fn rust_builders_match_the_scene() {
    let pie = PieChart::new(4, [PieSlice::new("A", 1.0), PieSlice::new("B", 1.0)])
        .with_marker(MarkerMode::HalfBlock)
        .with_legend(PieLegendPosition::Hidden);
    let mut session = session(6, 4);
    session.submit(Node::pie_chart(1, pie)).unwrap();
    assert_eq!(screen(&mut session), HALVES);
}

fn usage() -> Value {
    json!({
        "rows": 10,
        "slices": [
            {"label": "CPU", "value": 3},
            {"label": "IO", "value": 2},
            {"label": "Net", "value": 1},
        ],
    })
}

const USAGE: [&str; 10] = [
    "    ⣀⣤⣴⣶⣶⣶⣦⣤⣀                 ",
    "  ⣴⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣦               ",
    "⢀⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⡀             ",
    "⣼⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣧ █ CPU  50.0%",
    "⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿ █ IO   33.3%",
    "⢻⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡟ █ Net  16.7%",
    "⠈⢿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡿⠁             ",
    "  ⠻⢿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡿⠟               ",
    "    ⠉⠛⠻⠿⠿⠿⠟⠛⠉                 ",
    "                              ",
];

#[test]
fn braille_pies_have_a_legend_of_percentages() {
    let mut session = session(30, 10);
    submit(&mut session, usage()).unwrap();
    assert_eq!(screen(&mut session), USAGE);
    // Each legend marker and slice shares the palette color.
    assert_eq!(style(&mut session, 18, 3).1, Color::Indexed(6));
    assert_eq!(style(&mut session, 18, 4).1, Color::Indexed(5));
    assert_eq!(style(&mut session, 18, 5).1, Color::Indexed(3));
    assert_eq!(style(&mut session, 12, 2).1, Color::Indexed(6));
    assert_eq!(style(&mut session, 6, 7).1, Color::Indexed(5));
    assert_eq!(style(&mut session, 5, 1).1, Color::Indexed(3));
    let state = widget_state(&mut session);
    assert_eq!(state["kind"], "pie");
    assert_eq!(state["fill"], "solid");
    assert_eq!(state["total"], 6.0);
    let slices = state["slices"].as_array().unwrap();
    assert_eq!(slices.len(), 3);
    assert_eq!(slices[1]["label"], "IO");
    assert_eq!(slices[1]["value"], 2.0);
    assert!((slices[1]["fraction"].as_f64().unwrap() - 1.0 / 3.0).abs() < 1e-12);
    assert_eq!(slices[1]["merged"], 0);
}

#[test]
fn no_color_switches_auto_fill_to_patterns() {
    for policy in [true, false] {
        let mut session = session(30, 10);
        if policy {
            session
                .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
                .unwrap();
        } else {
            session.set_color_depth(ColorDepth::Monochrome).unwrap();
        }
        submit(&mut session, usage()).unwrap();
        let rows = screen(&mut session);
        assert_ne!(rows, USAGE);
        // Each slice has its own pattern and legend marker.
        assert_eq!(rows[3].chars().skip(18).collect::<String>(), "⣿ CPU  50.0%");
        assert_eq!(rows[4].chars().nth(18), Some('⢕'));
        assert_eq!(rows[5].chars().nth(18), Some('⠭'));
        assert_eq!(rows[4].chars().nth(12), Some('⣿'));
        assert_eq!(rows[4].chars().nth(4), Some('⢕'));
        assert_eq!(rows[1].chars().nth(5), Some('⠭'));
        assert_eq!(widget_state(&mut session)["fill"], "pattern");
    }
    // An explicit solid fill keeps color fills even without color.
    let mut session = session(30, 10);
    session
        .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
        .unwrap();
    let mut solid = usage();
    solid["fill"] = json!("solid");
    submit(&mut session, solid).unwrap();
    assert_eq!(screen(&mut session), USAGE);
}

#[test]
fn patterns_differ_for_six_slices_in_every_subcell_marker() {
    for marker in [
        "braille",
        "octant",
        "sextant",
        "quadrant",
        "half_block",
        "block",
    ] {
        let slices: Vec<_> = (0..6)
            .map(|index| json!({"label": format!("s{index}"), "value": 1}))
            .collect();
        let mut session = session(30, 8);
        submit(
            &mut session,
            json!({"rows": 8, "fill": "pattern", "marker": marker, "slices": slices}),
        )
        .unwrap();
        let rows = screen(&mut session);
        let markers: std::collections::BTreeSet<_> = rows[1..7]
            .iter()
            .map(|row| {
                let column = row.find(" s").map(|byte| row[..byte].chars().count());
                row.chars().nth(column.unwrap() - 1).unwrap()
            })
            .collect();
        assert_eq!(markers.len(), 6, "{marker}: {rows:#?}");
    }
}

#[test]
fn donuts_center_a_label_in_the_hole() {
    let mut session = session(30, 10);
    let mut donut = usage();
    donut["hole"] = json!(0.6);
    donut["center_label"] = json!("6 req");
    submit(&mut session, donut.clone()).unwrap();
    let rows = screen(&mut session);
    assert_eq!(
        rows[4].chars().take(18).collect::<String>(),
        "⣿⣿⣿⡇  6 req  ⢸⣿⣿⣿ "
    );
    assert!(rows[2].contains("⠁") && !rows[3].contains("⣿⣿⣿⣿⣿⣿⣿"));
    let label = session.draw().unwrap().cell(6, 4).unwrap().clone();
    assert_eq!(label.symbol, "6");
    assert!(label.style.bold);
    // A label too wide for the hole is omitted.
    donut["center_label"] = json!("a much longer label");
    submit(&mut session, donut.clone()).unwrap();
    assert!(!screen(&mut session).concat().contains("much"));
    // A pie has no hole for the label.
    donut["hole"] = json!(0);
    donut["center_label"] = json!("6");
    submit(&mut session, donut).unwrap();
    assert_eq!(screen(&mut session), USAGE);
}

#[test]
fn small_slices_merge_into_other() {
    let mut session = session(30, 10);
    let pie = json!({
        "rows": 10, "marker": "half_block", "legend": "bottom", "other_threshold": 0.1,
        "slices": [
            {"label": "CPU", "value": 30}, {"label": "IO", "value": 20},
            {"label": "a", "value": 1}, {"label": "b", "value": 1},
        ],
    });
    submit(&mut session, pie.clone()).unwrap();
    let rows = screen(&mut session);
    assert_eq!(
        &rows[7..],
        [
            "█ CPU    57.7%                ",
            "█ IO     38.5%                ",
            "█ Other   3.8%                ",
        ]
    );
    assert_eq!(style(&mut session, 0, 9).1, Color::Indexed(8));
    let state = widget_state(&mut session);
    assert_eq!(state["slices"][2]["label"], "Other");
    assert_eq!(state["slices"][2]["value"], 2.0);
    assert_eq!(state["slices"][2]["merged"], 2);
    // One small slice keeps its own name, since merging would only rename it.
    let mut single = pie.clone();
    single["slices"][3]["value"] = json!(10);
    single["other_label"] = json!("Rest");
    submit(&mut session, single).unwrap();
    let state = widget_state(&mut session);
    assert_eq!(state["slices"].as_array().unwrap().len(), 4);
    assert_eq!(state["slices"][2]["label"], "a");
    // A custom label names the merged slice.
    let mut renamed = pie;
    renamed["other_label"] = json!("Rest");
    submit(&mut session, renamed).unwrap();
    assert_eq!(widget_state(&mut session)["slices"][2]["label"], "Rest");
}

#[test]
fn legends_move_below_or_hide_when_space_runs_out() {
    // Too narrow for a side legend: it moves below the pie.
    let mut session = session(12, 10);
    submit(&mut session, usage()).unwrap();
    let rows = screen(&mut session);
    assert_eq!(rows[7], "█ CPU  50.0%");
    assert_eq!(rows[9], "█ Net  16.7%");
    // Too short for a legend below: it is hidden.
    let mut short = usage();
    short["rows"] = json!(4);
    let mut session = self::session(12, 4);
    submit(&mut session, short).unwrap();
    assert!(!screen(&mut session).concat().contains('%'));
    // An explicit hidden legend leaves the pie centered.
    let mut hidden = usage();
    hidden["legend"] = json!("none");
    let mut session = self::session(30, 10);
    submit(&mut session, hidden).unwrap();
    let rows = screen(&mut session);
    assert!(!rows.concat().contains('%'));
    assert_eq!(rows[4], "     ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿     ");
}

#[test]
fn stylesheet_parts_restyle_the_center_legend_and_other() {
    let mut session = session(30, 10);
    session
        .set_stylesheet(
            "Chart { pie-center-color: #ff0000; pie-legend-color: #00ff00; \
             pie-other-color: #0000ff; }",
        )
        .unwrap();
    submit(
        &mut session,
        json!({
            "rows": 10, "hole": 0.6, "center_label": "52", "other_threshold": 0.1,
            "slices": [
                {"label": "CPU", "value": 30, "style": {"foreground": 260}},
                {"label": "IO", "value": 20}, {"label": "a", "value": 1}, {"label": "b", "value": 1},
            ],
        }),
    )
    .unwrap();
    let rows = screen(&mut session);
    let center = rows[4]
        .find("52")
        .map(|byte| rows[4][..byte].chars().count())
        .unwrap();
    assert_eq!(
        style(&mut session, center as u16, 4).1,
        Color::Rgb(255, 0, 0)
    );
    // The legend is 14 cells wide, which leaves a 15-column pie.
    assert_eq!(
        rows[3].chars().skip(16).collect::<String>(),
        "█ CPU    57.7%"
    );
    assert_eq!(style(&mut session, 18, 3).1, Color::Rgb(0, 255, 0));
    // The CPU marker keeps its own style, and the merged marker takes pie-other.
    assert_eq!(style(&mut session, 16, 3).1, Color::Indexed(4));
    assert_eq!(style(&mut session, 16, 5).1, Color::Rgb(0, 0, 255));
}

#[test]
fn invalid_pies_are_rejected() {
    let mut session = session(30, 10);
    submit(&mut session, usage()).unwrap();
    for (path, value) in [
        ("/slices/0/value", json!(0)),
        ("/slices/0/value", json!(-1)),
        ("/slices/0/label", json!("a\tb")),
        ("/hole", json!(1)),
        ("/hole", json!(-0.1)),
        ("/rows", json!(0)),
        ("/marker", json!("dot")),
        ("/marker", json!({"custom": "x"})),
        ("/other_threshold", json!(1)),
        ("/cell_aspect", json!(0)),
        ("/legend", json!("left")),
        ("/fill", json!("striped")),
        ("/center_label", json!("\u{7}")),
        ("/slices/0/extra", json!(1)),
    ] {
        let mut pie = usage();
        let (parent, key) = path.rsplit_once('/').unwrap();
        pie.pointer_mut(if parent.is_empty() { "" } else { parent })
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.to_owned(), value.clone());
        assert!(
            submit(&mut session, pie).is_err(),
            "{path}={value} was accepted"
        );
        assert_eq!(screen(&mut session), USAGE, "{path} changed the scene");
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for pie in [
            PieChart::new(10, [PieSlice::new("a", value)]),
            PieChart::new(10, [PieSlice::new("a", 1.0)]).with_start_angle(value),
            PieChart::new(10, [PieSlice::new("a", 1.0)]).with_hole(value),
            PieChart::new(10, [PieSlice::new("a", 1.0)]).with_cell_aspect(value),
            PieChart::new(10, [PieSlice::new("a", 1.0)]).with_other(value, "x"),
        ] {
            assert!(matches!(
                session.submit(Node::pie_chart(1, pie)),
                Err(Error::InvalidView(ViewError::InvalidWidget(1)))
            ));
        }
    }
    assert_eq!(screen(&mut session), USAGE);
}

#[test]
fn edge_cases_render_without_panicking() {
    // No slices: nothing but a donut's label.
    let mut session = session(12, 6);
    submit(
        &mut session,
        json!({"rows": 6, "hole": 0.8, "center_label": "none", "slices": []}),
    )
    .unwrap();
    let rows = screen(&mut session);
    assert_eq!(rows.concat().trim(), "none");
    assert_eq!(widget_state(&mut session)["slices"], json!([]));
    // A single cell still shows the slice under its dots.
    for marker in ["braille", "half_block", "block", "sextant"] {
        let mut session = self::session(1, 1);
        submit(
            &mut session,
            json!({"rows": 1, "marker": marker, "slices": [{"label": "x", "value": 1}]}),
        )
        .unwrap();
        assert_ne!(screen(&mut session), [" "], "{marker}");
    }
    // Huge values keep finite shares, and tiny slices may own no cell.
    let mut session = self::session(30, 10);
    submit(
        &mut session,
        json!({"rows": 10, "slices": [
            {"label": "a", "value": 1e308}, {"label": "b", "value": 1e308},
            {"label": "c", "value": 1e-300},
        ]}),
    )
    .unwrap();
    let state = widget_state(&mut session);
    assert_eq!(state["slices"][0]["fraction"], 0.5);
    assert_eq!(state["slices"][2]["fraction"], 0.0);
    let rows = screen(&mut session);
    assert!(rows[3].ends_with("a  50.0%"), "{rows:#?}");
    // Narrow and wide areas keep the circle and its aspect.
    for (columns, rows) in [(2, 10), (80, 3), (3, 1)] {
        let mut session = self::session(columns, rows);
        let mut pie = usage();
        pie["rows"] = json!(rows);
        submit(&mut session, pie).unwrap();
        assert_eq!(screen(&mut session).len(), usize::from(rows));
    }
}

#[test]
fn slice_styles_and_aspect_options_apply() {
    let pie = PieChart::new(
        4,
        [
            PieSlice::new("A", 1.0).with_style(TextStyle {
                foreground: Some(Color::Indexed(1)),
                ..TextStyle::default()
            }),
            PieSlice::new("B", 1.0),
        ],
    )
    .with_marker(MarkerMode::HalfBlock)
    .with_legend(PieLegendPosition::Hidden)
    .with_fill(PieFill::Solid)
    .with_cell_aspect(1.0);
    let mut session = session(8, 4);
    session.submit(Node::pie_chart(1, pie)).unwrap();
    // Square cells make a four-row pie four columns wide, centered.
    assert_eq!(
        screen(&mut session),
        ["  ▄██▄  ", "  ████  ", "  ████  ", "  ▀██▀  "]
    );
    assert_eq!(style(&mut session, 5, 1).1, Color::Indexed(1));
    assert_eq!(style(&mut session, 2, 1).1, Color::Indexed(5));
}

#[test]
fn snapshots_export_the_pie_as_svg() {
    let mut session = session(30, 10);
    submit(&mut session, usage()).unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    assert!(svg.contains('⣿') && svg.contains('%'));
}

/// The Python binding replays the same scene and compares it with this file.
#[test]
fn the_donut_snapshot_matches_the_stored_file() {
    let donut = PieChart::new(
        10,
        [
            PieSlice::new("CPU", 30.0).with_style(TextStyle {
                foreground: Some(Color::Indexed(4)),
                ..TextStyle::default()
            }),
            PieSlice::new("IO", 20.0),
            PieSlice::new("a", 1.0),
            PieSlice::new("b", 1.0),
        ],
    )
    .with_hole(0.6)
    .with_center_label("52")
    .with_other(0.1, "Other");
    let mut session = session(30, 10);
    session.submit(Node::pie_chart(1, donut)).unwrap();
    termite::assert_snapshot!(session, "pie_chart_donut");
}
