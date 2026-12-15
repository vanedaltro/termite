//! Stylesheet parts for tab, tree and table cursors.

use serde_json::Value;
use termite::{Color, RenderedFrame, Session, Size, Theme, document};

const RED: Color = Color::Rgb(255, 0, 0);
const GREEN: Color = Color::Rgb(0, 255, 0);
const BLUE: Color = Color::Rgb(0, 0, 255);

fn execute(session: &mut Session, request: &str) {
    document::execute(session, request).unwrap();
}

fn row(frame: &RenderedFrame, y: u16) -> String {
    (0..frame.size().columns)
        .map(|x| frame.cell(x, y).unwrap().symbol().to_string())
        .collect()
}

/// Tabs with a track on top, a tree and a table below, none of them focused.
fn session() -> Session {
    let mut session = Session::headless(Size::new(20, 10), Theme::default()).unwrap();
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[
            {"kind":"panes","id":"tabs","key":2,"mode":"tabs","tab_strip":{"track":{"duration_ms":0}},
             "items":[{"label":"Alpha","node":{"kind":"label","key":21,"text":"alpha"}},
                      {"label":"Beta","node":{"kind":"label","key":22,"text":"beta"}}]},
            {"kind":"tree","id":"tree","key":3,"rows":2,"entries":[{"key":31,"label":"A"},{"key":32,"label":"B"}]},
            {"kind":"table","id":"grid","key":4,"columns":[{"key":1,"header":"H","width":3},{"key":2,"header":"I","width":3}],
             "rows":[{"key":41,"cells":{"1":"a1","2":"b1"}},{"key":42,"cells":{"1":"a2","2":"b2"}}],
             "options":{"height":3,"selection":"row"},"show_cursor":true}]}}"#,
    );
    session
}

/// The text attributes of a cell in the last drawn frame.
fn attributes(session: &mut Session, column: u16, row: u16) -> Value {
    document::execute(
        session,
        &format!(r#"{{"op":"inspect_cell","column":{column},"row":{row},"attributes":true}}"#),
    )
    .unwrap()["attributes"]
        .clone()
}

fn focus(session: &mut Session, key: u64) {
    execute(session, &format!(r#"{{"op":"focus","key":{key}}}"#));
}

// Rows: 0 tab labels, 1 tab track, 2 tab content, 3-4 tree, 5-7 table.
const TRACK: u16 = 1;
const TREE: u16 = 3;
const TABLE: u16 = 6;

#[test]
fn defaults_paint_as_before_with_and_without_unrelated_parts() {
    let mut session = session();
    let mut frames = Vec::new();
    for key in [2, 3, 4] {
        focus(&mut session, key);
        frames.push(session.draw().unwrap());
    }
    let tabs = &frames[0];
    assert_eq!(row(tabs, 0), " Alpha  Beta        ");
    let active = tabs.cell(1, 0).unwrap().style();
    assert_eq!(
        (active.foreground, active.background),
        (Color::BrightCyan, Color::Indexed(4))
    );
    assert!(active.bold);
    assert_eq!(
        tabs.cell(8, 0).unwrap().style().foreground,
        frames[1].cell(8, 0).unwrap().style().foreground
    );
    // Unfocused, the active tab keeps its color without the focus background.
    let unfocused = frames[1].cell(1, 0).unwrap().style();
    assert_eq!(unfocused.foreground, Color::BrightCyan);
    assert_ne!(unfocused.background, Color::Indexed(4));
    assert_eq!(
        tabs.cell(0, TRACK).unwrap().style().foreground,
        Color::Indexed(8)
    );
    assert_eq!(
        tabs.cell(1, TRACK).unwrap().style().foreground,
        Color::BrightCyan
    );
    let tree = frames[1].cell(2, TREE).unwrap().style();
    assert_eq!(tree.foreground, Color::BrightCyan);
    assert!(tree.bold);
    let table = frames[2].cell(1, TABLE).unwrap().style();
    assert_eq!(table.foreground, Color::BrightCyan);
    assert!(table.bold);

    // Parts declared on these widgets for other regions leave the cursors alone.
    session
        .set_stylesheet(
            "#tabs, #tree, #grid { caret-color: #ff0000; table-header-hover-color: #ff0000; }",
        )
        .unwrap();
    for (key, plain) in [2, 3, 4].into_iter().zip(&frames) {
        focus(&mut session, key);
        assert_eq!(&session.draw().unwrap(), plain, "{key}");
    }
}

#[test]
fn tab_active_part_layers_over_the_active_tab_and_follows_owner_focus() {
    let mut session = session();
    session
        .set_stylesheet(
            "#tabs { tab-active-color: #ff0000; tab-active-style: underline; } \
             #tabs:focus { tab-active-background: #0000ff; }",
        )
        .unwrap();
    focus(&mut session, 3);
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), " Alpha  Beta        ");
    let unfocused = frame.cell(1, 0).unwrap();
    assert_eq!(unfocused.style().foreground, RED);
    assert_ne!(unfocused.style().background, BLUE);
    assert!(
        unfocused.style().bold,
        "unset fields keep the default paint"
    );
    assert_eq!(attributes(&mut session, 1, 0)["underline"], "single");
    // The padding cell belongs to the tab caption and takes the part too.
    assert_eq!(frame.cell(0, 0).unwrap().style().foreground, RED);
    // Inactive tabs keep their paint.
    assert_ne!(frame.cell(8, 0).unwrap().style().foreground, RED);

    focus(&mut session, 2);
    let frame = session.draw().unwrap();
    let focused = frame.cell(1, 0).unwrap().style();
    assert_eq!((focused.foreground, focused.background), (RED, BLUE));

    // Switching tabs moves the part with the active tab.
    session.set_active_pane(2, Some(22)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(8, 0).unwrap().style().foreground, RED);
    assert_ne!(frame.cell(1, 0).unwrap().style().foreground, RED);
}

#[test]
fn tab_track_and_indicator_parts_paint_the_track_row() {
    let mut session = session();
    let plain = session.draw().unwrap();
    session
        .set_stylesheet("#tabs { tab-track-color: #00ff00; tab-indicator-color: #ff0000; tab-indicator-style: bold; }")
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, TRACK), row(&plain, TRACK));
    for x in [0, 6, 7, 19] {
        assert_eq!(
            frame.cell(x, TRACK).unwrap().style().foreground,
            GREEN,
            "{x}"
        );
    }
    for x in 1..6 {
        let style = frame.cell(x, TRACK).unwrap().style();
        assert_eq!(style.foreground, RED, "{x}");
        assert!(style.bold);
    }
    // Only the indicator part: the track keeps its default color.
    session
        .set_stylesheet("#tabs { tab-indicator-color: #ff0000; }")
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, TRACK).unwrap().style().foreground,
        Color::Indexed(8)
    );
    assert_eq!(frame.cell(1, TRACK).unwrap().style().foreground, RED);
}

#[test]
fn tree_cursor_part_styles_only_the_focused_cursor_row() {
    let mut session = session();
    session
        .set_stylesheet(
            "#tree { tree-cursor-color: #ff0000; tree-cursor-style: italic; } \
             #tree:focus { tree-cursor-background: #0000ff; }",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_ne!(frame.cell(2, TREE).unwrap().style().foreground, RED);
    focus(&mut session, 3);
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, TREE), "· A                 ");
    for x in 0..3 {
        let style = frame.cell(x, TREE).unwrap().style();
        assert_eq!((style.foreground, style.background), (RED, BLUE), "{x}");
        assert!(style.bold);
        assert_eq!(attributes(&mut session, x, TREE)["italic"], true);
    }
    assert_ne!(frame.cell(2, TREE + 1).unwrap().style().foreground, RED);
    execute(
        &mut session,
        r#"{"op":"inject_interaction","input":{"kind":"key","key":"down","phase":"press"}}"#,
    );
    execute(&mut session, r#"{"op":"poll_interaction","timeout_ms":0}"#);
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(2, TREE + 1).unwrap().style().foreground, RED);
    assert_ne!(frame.cell(2, TREE).unwrap().style().foreground, RED);
}

#[test]
fn table_cursor_part_overrides_the_cursor_style_under_its_priorities() {
    let mut session = session();
    focus(&mut session, 4);
    let plain = session.draw().unwrap();
    session
        .set_stylesheet(
            "#grid { table-cursor-color: #ff0000; table-cursor-background: #0000ff; \
             table-cursor-style: not bold underline; }",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    for y in 5..8 {
        assert_eq!(row(&frame, y), row(&plain, y));
    }
    for x in 0..8 {
        let style = frame.cell(x, TABLE).unwrap().style();
        assert_eq!((style.foreground, style.background), (RED, BLUE), "{x}");
        assert!(!style.bold);
        assert_eq!(attributes(&mut session, x, TABLE)["underline"], "single");
    }
    assert_eq!(
        frame.cell(1, TABLE + 1).unwrap().style(),
        plain.cell(1, TABLE + 1).unwrap().style()
    );
    // The part applies only while the table shows its cursor.
    focus(&mut session, 3);
    assert_ne!(
        session
            .draw()
            .unwrap()
            .cell(1, TABLE)
            .unwrap()
            .style()
            .foreground,
        RED
    );
}

#[test]
fn stylesheet_reload_repaints_and_clearing_restores_defaults() {
    let mut session = session();
    focus(&mut session, 3);
    let plain = session.draw().unwrap();
    session
        .set_stylesheet("#tree { tree-cursor-color: #ff0000; } #tabs { tab-active-color: #ff0000; tab-track-color: #ff0000; }")
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(2, TREE).unwrap().style().foreground, RED);
    assert_eq!(frame.cell(1, 0).unwrap().style().foreground, RED);
    session
        .set_stylesheet(
            "#tree { tree-cursor-color: #00ff00; } #tabs { tab-indicator-color: #00ff00; }",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(2, TREE).unwrap().style().foreground, GREEN);
    assert_eq!(
        frame.cell(1, 0).unwrap().style().foreground,
        Color::BrightCyan
    );
    assert_eq!(
        frame.cell(0, TRACK).unwrap().style().foreground,
        Color::Indexed(8)
    );
    assert_eq!(frame.cell(1, TRACK).unwrap().style().foreground, GREEN);
    session.set_stylesheet("").unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}

#[test]
fn part_declarations_reject_translucent_and_automatic_colors() {
    let mut session = session();
    for css in [
        "#t { tab-active-color: auto; }",
        "#t { tab-track-background: #ff0000 40%; }",
        "#t { tab-indicator-style: shiny; }",
        "#t { tree-cursor-colour: #ff0000; }",
        "#t { table-cursor-color: auto 20%; }",
    ] {
        assert!(session.set_stylesheet(css).is_err(), "{css}");
    }
}
