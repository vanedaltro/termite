//! Markdown widget parts on static `markdown` text nodes.

use termite::{Color, RenderedFrame, Session, Size, Theme, document};

const SOURCE: &str = r"*em* **st** `cd` ~~x~~\n\n| H | I |\n|---|---|\n| a | b |\n";

const ALL_PARTS: &str = "#md { markdown-emphasis-color: #ff0000; markdown-strong-color: #0000ff; \
     markdown-code-background: #ffff00; markdown-strike-style: not strike; \
     markdown-table-header-color: #00ff00; markdown-table-line-color: #ff00ff; }";

fn execute(session: &mut Session, request: &str) -> serde_json::Value {
    document::execute(session, request).unwrap()
}

fn mount(columns: u16, rows: u16, source: &str) -> Session {
    let mut session = Session::headless(Size::new(columns, rows), Theme::default()).unwrap();
    execute(
        &mut session,
        &format!(
            r#"{{"op":"submit","root":{{"kind":"column","key":1,"children":[{{"kind":"markdown","id":"md","key":2,"source":"{source}"}}]}}}}"#
        ),
    );
    session
}

fn row(frame: &RenderedFrame, y: u16) -> String {
    (0..frame.size().columns)
        .map(|x| frame.cell(x, y).unwrap().symbol().to_string())
        .collect()
}

fn foreground(frame: &RenderedFrame, x: u16, y: u16) -> Color {
    frame.cell(x, y).unwrap().style().foreground
}

fn background(frame: &RenderedFrame, x: u16, y: u16) -> Color {
    frame.cell(x, y).unwrap().style().background
}

fn pointer(session: &mut Session, column: u16, row: u16) {
    execute(
        session,
        &format!(
            r#"{{"op":"inject_interaction","input":{{"kind":"pointer","column":{column},"row":{row},"pointer":"move"}}}}"#
        ),
    );
    execute(session, r#"{"op":"poll_interaction","timeout_ms":0}"#);
}

fn resize(session: &mut Session, columns: u16, rows: u16) {
    execute(
        session,
        &format!(
            r#"{{"op":"inject_interaction","input":{{"kind":"resize","columns":{columns},"rows":{rows}}}}}"#
        ),
    );
    execute(session, r#"{"op":"poll_interaction","timeout_ms":0}"#);
}

#[test]
fn each_inline_and_table_region_takes_its_part() {
    let mut session = mount(14, 4, SOURCE);
    let plain = session.draw().unwrap();
    session.set_stylesheet(ALL_PARTS).unwrap();
    let styled = session.draw().unwrap();
    for y in 0..4 {
        assert_eq!(row(&plain, y), row(&styled, y));
    }
    assert_eq!(row(&styled, 0), "em st cd x    ");
    assert_eq!(row(&styled, 1), "H │ I         ");
    assert_eq!(row(&styled, 2), "a │ b         ");

    let emphasis = styled.text_attributes(0, 0).unwrap();
    assert_eq!(foreground(&styled, 0, 0), Color::Rgb(255, 0, 0));
    assert!(emphasis.italic);
    assert_eq!(foreground(&styled, 3, 0), Color::Rgb(0, 0, 255));
    assert!(styled.cell(3, 0).unwrap().style().bold);
    assert_eq!(background(&styled, 6, 0), Color::Rgb(255, 255, 0));
    assert_eq!(foreground(&styled, 6, 0), foreground(&plain, 6, 0));
    assert!(plain.text_attributes(9, 0).unwrap().strike);
    assert!(!styled.text_attributes(9, 0).unwrap().strike);
    assert_eq!(foreground(&styled, 0, 1), Color::Rgb(0, 255, 0));
    assert!(styled.cell(0, 1).unwrap().style().bold);
    assert_eq!(foreground(&styled, 2, 1), Color::Rgb(255, 0, 255));
    assert_eq!(foreground(&styled, 2, 2), Color::Rgb(255, 0, 255));
    // Body cells and plain spaces belong to no region.
    assert_eq!(foreground(&styled, 0, 2), foreground(&plain, 0, 2));
    assert_eq!(foreground(&styled, 2, 0), foreground(&plain, 2, 0));
}

#[test]
fn later_parts_layer_over_earlier_ones() {
    let mut session = mount(14, 3, r"***x*** ~~`y`~~\n\n| `h` |\n|---|\n| b |\n");
    session
        .set_stylesheet(
            "#md { markdown-strong-color: #0000ff; markdown-strong-background: #000080; \
             markdown-emphasis-color: #ff0000; markdown-strike-color: #00ff00; \
             markdown-code-color: #ffff00; markdown-table-header-background: #00ffff; }",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(row(&frame, 0), "x y           ");
    // Emphasis is above strong, and strong's unset layers stay underneath.
    assert_eq!(foreground(&frame, 0, 0), Color::Rgb(255, 0, 0));
    assert_eq!(background(&frame, 0, 0), Color::Rgb(0, 0, 128));
    // Code is above strike.
    assert_eq!(foreground(&frame, 2, 0), Color::Rgb(255, 255, 0));
    // The table header is above code.
    assert_eq!(row(&frame, 1), "h             ");
    assert_eq!(foreground(&frame, 0, 1), Color::Rgb(255, 255, 0));
    assert_eq!(background(&frame, 0, 1), Color::Rgb(0, 255, 255));
}

#[test]
fn wrapped_regions_keep_their_parts_across_resize() {
    let mut session = mount(12, 4, r"plain `code span here` end");
    session
        .set_stylesheet("#md { markdown-code-background: #ffff00; }")
        .unwrap();
    let wide = session.draw().unwrap();
    assert_eq!(row(&wide, 0), "plain code s");
    assert_eq!(row(&wide, 1), "pan here end");
    assert_ne!(background(&wide, 5, 0), Color::Rgb(255, 255, 0));
    assert_eq!(background(&wide, 6, 0), Color::Rgb(255, 255, 0));
    assert_eq!(background(&wide, 7, 1), Color::Rgb(255, 255, 0));
    assert_ne!(background(&wide, 9, 1), Color::Rgb(255, 255, 0));

    resize(&mut session, 7, 5);
    let narrow = session.draw().unwrap();
    assert_eq!(row(&narrow, 0), "plain c");
    assert_eq!(row(&narrow, 1), "ode spa");
    assert_eq!(row(&narrow, 2), "n here ");
    assert_eq!(row(&narrow, 3), "end    ");
    assert_eq!(background(&narrow, 6, 0), Color::Rgb(255, 255, 0));
    for x in 0..7 {
        assert_eq!(background(&narrow, x, 1), Color::Rgb(255, 255, 0));
    }
    assert_eq!(background(&narrow, 5, 2), Color::Rgb(255, 255, 0));
    assert_ne!(background(&narrow, 0, 3), Color::Rgb(255, 255, 0));
}

#[test]
fn stylesheet_reload_repaints_and_clearing_restores_the_rendered_styles() {
    let mut session = mount(14, 4, SOURCE);
    let plain = session.draw().unwrap();
    session.set_stylesheet(ALL_PARTS).unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 0, 0),
        Color::Rgb(255, 0, 0)
    );
    session
        .set_stylesheet("#md { markdown-emphasis-color: #00ff00; }")
        .unwrap();
    let reloaded = session.draw().unwrap();
    assert_eq!(foreground(&reloaded, 0, 0), Color::Rgb(0, 255, 0));
    // Parts dropped by the reload fall back to the rendered styles.
    assert_eq!(foreground(&reloaded, 3, 0), foreground(&plain, 3, 0));
    assert_eq!(background(&reloaded, 6, 0), background(&plain, 6, 0));
    session.set_stylesheet("").unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}

#[test]
fn hover_state_and_important_follow_the_viewer_rules() {
    let mut session = mount(14, 4, SOURCE);
    session
        .set_stylesheet(
            "#md { markdown-code-color: #ff0000; } #md:hover { markdown-code-color: #0000ff; }",
        )
        .unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 6, 0),
        Color::Rgb(255, 0, 0)
    );
    pointer(&mut session, 1, 1);
    assert_eq!(
        foreground(&session.draw().unwrap(), 6, 0),
        Color::Rgb(0, 0, 255)
    );
    session
        .set_stylesheet(
            "#md { markdown-code-color: #00ff00 !important; } \
             #md:hover { markdown-code-color: #0000ff; }",
        )
        .unwrap();
    assert_eq!(
        foreground(&session.draw().unwrap(), 6, 0),
        Color::Rgb(0, 255, 0)
    );
    pointer(&mut session, 13, 3);
    pointer(&mut session, 1, 1);
    assert_eq!(
        foreground(&session.draw().unwrap(), 6, 0),
        Color::Rgb(0, 255, 0)
    );
}

#[test]
fn nodes_without_part_declarations_render_as_before() {
    let mut session = mount(14, 4, SOURCE);
    let plain = session.draw().unwrap();
    for css in [
        "#other { markdown-code-color: #ff0000; markdown-strong-color: #00ff00; }",
        "#md { caret-color: #ff0000; tree-guide-color: #00ff00; }",
        "#md { markdown-code-color: initial; }",
    ] {
        session.set_stylesheet(css).unwrap();
        assert_eq!(session.draw().unwrap(), plain, "{css}");
    }
}
