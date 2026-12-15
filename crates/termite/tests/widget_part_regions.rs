use termite::{Color, Error, RenderedFrame, Session, Size, Theme, document};

fn execute(session: &mut Session, request: &str) {
    document::execute(session, request).unwrap();
}

fn key(session: &mut Session, key: &str) {
    execute(
        session,
        &format!(
            r#"{{"op":"inject_interaction","input":{{"kind":"key","key":"{key}","phase":"press"}}}}"#
        ),
    );
    execute(session, r#"{"op":"poll_interaction","timeout_ms":0}"#);
}

fn row(frame: &RenderedFrame, y: u16, width: u16) -> String {
    (0..width)
        .map(|x| frame.cell(x, y).unwrap().symbol().to_string())
        .collect()
}

#[test]
fn new_part_declarations_reject_translucent_automatic_and_unknown_values() {
    let mut session = Session::headless(Size::new(10, 4), Theme::default()).unwrap();
    for css in [
        "#t { tree-guide-color: auto; }",
        "#t { tree-extension-background: #ff0000 40%; }",
        "#t { table-header-cursor-color: var(--accent) 50%; }",
        "#t { markdown-code-style: shiny; }",
        "#t { option-separator-colour: red; }",
        "#t { slider-background: auto 20%; }",
        "#t { suggestion-style: italic not; }",
    ] {
        assert!(
            matches!(session.set_stylesheet(css), Err(Error::InvalidStyle(_))),
            "{css}"
        );
    }
    for css in [
        "#t { tree-guide-color: red; tree-hidden-style: dim; }",
        "#t { table-fixed-hover-background: #102030; markdown-table-line-color: #123456; }",
        "#t { option-separator-style: not bold; slider-color: initial; suggestion-color: blue; }",
    ] {
        session.set_stylesheet(css).unwrap();
    }
}

#[test]
fn option_separators_are_rejected_outside_option_lists_with_labels_or_selected() {
    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    for (control, items, selected) in [
        ("checkbox", r#"[{"key":2,"separator":true}]"#, "[]"),
        (
            "select",
            r#"[{"key":1,"label":"A"},{"key":2,"separator":true}]"#,
            "[]",
        ),
        (
            "radio",
            r#"[{"key":1,"label":"A"},{"key":2,"separator":true}]"#,
            "[1]",
        ),
        (
            "options",
            r#"[{"key":1,"label":"A"},{"key":2,"label":"Rule","separator":true}]"#,
            "[]",
        ),
        (
            "multi_select",
            r#"[{"key":1,"label":"A"},{"key":2,"separator":true}]"#,
            "[2]",
        ),
        (
            "list",
            r#"[{"key":1,"children":[{"kind":"label","key":3,"text":"A"}]},{"key":2,"separator":true}]"#,
            "[]",
        ),
    ] {
        let submit = format!(
            r#"{{"op":"submit","root":{{"kind":"choice","key":5,"control":"{control}","items":{items},"selected":{selected}}}}}"#
        );
        assert!(
            document::execute(&mut session, &submit).is_err(),
            "{control} {items} {selected}"
        );
    }
    // A structured list without the separator item mounts.
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"choice","key":5,"control":"list","items":[{"key":1,"children":[{"kind":"label","key":3,"text":"A"}]},{"key":2,"label":"B"}]}}"#,
    );
    // The same list without the rejected detail mounts.
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"choice","key":5,"control":"multi_select","rows":3,"items":[{"key":1,"label":"A"},{"key":2,"separator":true}],"selected":[1]}}"#,
    );
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 1, 12), "─".repeat(12));
}

#[test]
fn tree_guides_and_directory_parts_keep_row_text_in_place() {
    let mut session = Session::headless(Size::new(16, 5), Theme::default()).unwrap();
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"tree","id":"t","key":1,"rows":5,"entries":[{"key":11,"label":"root","children":{"branch":[{"key":12,"label":"A","children":{"branch":[{"key":13,"label":"a.txt"}]}},{"key":14,"label":"B"}]}}]}}"#,
    );
    execute(&mut session, r#"{"op":"focus","key":1}"#);
    for name in ["right", "down", "right"] {
        key(&mut session, name);
    }
    let plain = session.draw().unwrap();
    session
        .set_stylesheet("#t { tree-guide-color: #ff0000; tree-extension-color: #00ff00; }")
        .unwrap();
    let styled = session.draw().unwrap();
    assert_eq!(row(&plain, 2, 16), "    · a.txt     ");
    assert_eq!(row(&styled, 1, 16), "├─▾ A           ");
    assert_eq!(row(&styled, 2, 16), "│ └─· a.txt     ");
    assert_eq!(row(&styled, 3, 16), "└─· B           ");
    // Guides replace indentation cell for cell, so markers and labels stay put.
    for y in 0..5 {
        for x in 0..16 {
            let (before, after) = (plain.cell(x, y).unwrap(), styled.cell(x, y).unwrap());
            if before.symbol() != " " {
                assert_eq!(before.symbol(), after.symbol(), "{x},{y}");
            }
        }
    }
    assert_eq!(
        styled.cell(0, 1).unwrap().style().foreground,
        Color::Rgb(255, 0, 0)
    );
    // A plain tree is not a directory listing, so its extension keeps the row paint.
    assert_eq!(
        styled.cell(7, 2).unwrap().style().foreground,
        plain.cell(7, 2).unwrap().style().foreground
    );
    session.set_stylesheet("").unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}

#[test]
fn table_and_markdown_parts_change_paint_but_not_text() {
    let mut session = Session::headless(Size::new(14, 6), Theme::default()).unwrap();
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[{"kind":"table","id":"grid","key":2,"columns":[{"key":1,"header":"A","width":3},{"key":2,"header":"B","width":3}],"rows":[{"key":10,"cells":{"1":"A1","2":"B1"}},{"key":20,"cells":{"1":"A2","2":"B2"}}],"options":{"height":3,"pinned_columns":1,"selection":"row"},"show_cursor":true},{"kind":"markdown_viewer","id":"md","key":3,"rows":3,"source":"`x` *y*\n\n| H | I |\n|---|---|\n| a | b |\n"}]}}"#,
    );
    execute(&mut session, r#"{"op":"focus","key":2}"#);
    let plain = session.draw().unwrap();
    session
        .set_stylesheet(
            "#grid { table-header-cursor-color: #ff0000; table-fixed-cursor-background: #0000ff; } \
             #md { markdown-code-color: #00ff00; markdown-table-line-color: #ff00ff; }",
        )
        .unwrap();
    let styled = session.draw().unwrap();
    for y in 0..6 {
        assert_eq!(row(&plain, y, 14), row(&styled, y, 14));
    }
    // Row selection highlights no column header, so the header cursor part stays unused.
    assert_eq!(
        styled.cell(1, 0).unwrap().style().foreground,
        plain.cell(1, 0).unwrap().style().foreground
    );
    // The pinned column cell of the cursor row takes the fixed cursor part.
    assert_eq!(
        styled.cell(0, 1).unwrap().style().background,
        Color::Rgb(0, 0, 255)
    );
    assert_ne!(
        styled.cell(4, 1).unwrap().style().background,
        Color::Rgb(0, 0, 255)
    );
    assert_eq!(row(&styled, 3, 14), "x y           ");
    assert_eq!(
        styled.cell(0, 3).unwrap().style().foreground,
        Color::Rgb(0, 255, 0)
    );
    assert_eq!(styled.cell(2, 4).unwrap().symbol(), "│");
    assert_eq!(
        styled.cell(2, 4).unwrap().style().foreground,
        Color::Rgb(255, 0, 255)
    );
    session.set_stylesheet("").unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}

fn inspect(session: &mut Session, column: u16, row: u16) -> serde_json::Value {
    document::execute(
        session,
        &format!(r#"{{"op":"inspect_cell","column":{column},"row":{row},"attributes":true}}"#),
    )
    .unwrap()
}

#[test]
fn styled_labels_keep_their_spans_under_choice_and_tree_parts() {
    let mut session = Session::headless(Size::new(14, 5), Theme::default()).unwrap();
    execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"column","key":1,"children":[{"kind":"choice","id":"c","key":2,"control":"multi_select","rows":3,"items":[{"key":11,"label":"Alpha","styled_label":{"markup":"[italic]Al[/]pha"}},{"key":12,"separator":true},{"key":13,"label":"Beta"}]},{"kind":"tree","id":"t","key":3,"rows":2,"entries":[{"key":21,"label":"root","styled_label":{"markup":"[underline]ro[/]ot"},"children":{"branch":[{"key":22,"label":"leaf"}]}}]}]}}"#,
    );
    execute(&mut session, r#"{"op":"focus","key":3}"#);
    key(&mut session, "right");
    execute(&mut session, r#"{"op":"focus","key":2}"#);
    let plain = session.draw().unwrap();
    session
        .set_stylesheet(
            "#c { option-highlight-color: #ff0000; indicator-color: #00ff00; \
             option-separator-color: #0000ff; } #t { tree-guide-color: #ff00ff; }",
        )
        .unwrap();
    let styled = session.draw().unwrap();
    assert_eq!(row(&styled, 0, 14), "[ ] Alpha     ");
    assert_eq!(row(&styled, 1, 14), "─".repeat(14));
    assert_eq!(row(&styled, 4, 14), "└─· leaf      ");
    for y in 0..5 {
        if y != 4 {
            assert_eq!(row(&plain, y, 14), row(&styled, y, 14), "{y}");
        }
    }
    // The highlighted row's part color covers the styled label, which keeps its italic run.
    let styled_run = inspect(&mut session, 4, 0);
    assert_eq!(styled_run["symbol"], "A");
    assert_eq!(styled_run["attributes"]["italic"], true);
    let plain_run = inspect(&mut session, 6, 0);
    assert_eq!(plain_run["attributes"]["italic"], false);
    assert_eq!(styled_run["foreground"], plain_run["foreground"]);
    assert_eq!(
        styled.cell(4, 0).unwrap().style().foreground,
        Color::Rgb(255, 0, 0)
    );
    assert_eq!(
        styled.cell(0, 0).unwrap().style().foreground,
        Color::Rgb(0, 255, 0)
    );
    assert_eq!(
        styled.cell(0, 1).unwrap().style().foreground,
        Color::Rgb(0, 0, 255)
    );
    // The tree's styled root label keeps its underline next to the guide part.
    let root = inspect(&mut session, 2, 3);
    assert_eq!(root["symbol"], "r");
    assert_ne!(root["attributes"]["underline"], "none");
    assert_eq!(
        inspect(&mut session, 4, 3)["attributes"]["underline"],
        "none"
    );
    assert_eq!(
        styled.cell(0, 4).unwrap().style().foreground,
        Color::Rgb(255, 0, 255)
    );
}
