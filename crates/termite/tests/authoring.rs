use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};

use termite::{Color, DiagnosticLevel, Node, Session, Size, Theme};

#[test]
fn watched_stylesheets_keep_the_last_valid_style_and_report_the_source_location() {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "termite-style-{}-{}.css",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(path.clone());
    fs::write(&path, "label { color: cyan; }").unwrap();
    let mut session = Session::headless(Size::new(6, 2), Theme::default()).unwrap();
    session.submit(Node::label(5, "abc")).unwrap();
    session.watch_stylesheet(&path).unwrap();
    assert_eq!(
        session.poll_diagnostic().unwrap().unwrap().level,
        DiagnosticLevel::Info
    );

    fs::write(&path, "\nlabel { color: bad; }").unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().foreground,
        Color::BrightCyan
    );
    let invalid = session.poll_diagnostic().unwrap().unwrap();
    assert_eq!(invalid.level, DiagnosticLevel::Error);
    assert_eq!(invalid.source, Some(path.clone()));
    assert_eq!(invalid.line, Some(2));
    assert!(invalid.column.is_some_and(|column| column > 1));
    assert!(session.poll_diagnostic().unwrap().is_none());

    fs::write(&path, "label { color: #c8a0a0; }").unwrap();
    assert_eq!(
        session
            .draw()
            .unwrap()
            .cell(0, 0)
            .unwrap()
            .style()
            .foreground,
        Color::Rgb(200, 160, 160)
    );
    assert_eq!(
        session.poll_diagnostic().unwrap().unwrap().level,
        DiagnosticLevel::Info
    );
    session
        .report_diagnostic(DiagnosticLevel::Info, "rendered", Some(5))
        .unwrap();
    let report = session.poll_diagnostic().unwrap().unwrap();
    assert_eq!(report.key, Some(5));
    assert_eq!(
        report.generation,
        Some(session.component(5).unwrap().id.generation)
    );
}

#[test]
fn svg_escapes_text_and_represents_wide_cells_without_their_continuations() {
    let mut session = Session::headless(Size::new(5, 1), Theme::default()).unwrap();
    session.submit(Node::label(1, "<界&")).unwrap();
    let frame = session.draw().unwrap();
    let svg = frame.snapshot_svg();
    assert!(svg.contains("width=\"40\""));
    assert!(svg.contains("&lt;"));
    assert!(svg.contains("&amp;"));
    assert!(svg.contains("textLength=\"16\" lengthAdjust=\"spacingAndGlyphs\">界"));
    assert!(svg.contains(
        r#"<clipPath id="termite-cell-1-0-16"><rect x="8" y="0" width="16" height="16"/></clipPath>"#
    ));
    assert!(svg.contains(r#"<text clip-path="url(#termite-cell-1-0-16)" x="8" y="13""#));
    assert!(!svg.contains("termite-cell-2-0-"));
    assert_eq!(svg.matches("<text ").count(), 3);
}

#[test]
fn svg_exports_attributed_glyphs_and_keeps_hidden_backgrounds() {
    let mut session = Session::headless(Size::new(4, 2), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "界").with_id("visible"),
                Node::label(3, "hide").with_id("concealed"),
            ],
        ))
        .unwrap();
    session.set_stylesheet(concat!(
        "#visible { color: #ffffff; background: #000000; text-style: italic uu overline strike reverse dim blink; underline-color: cyan; } ",
        "#concealed { background: #123456; text-style: hidden; }",
    )).unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    assert!(svg.contains("fill=\"#595959\" font-family="));
    assert!(svg.contains("font-style=\"italic\" textLength=\"16\""));
    for (row, color) in [
        (13, "#00ffff"),
        (15, "#00ffff"),
        (2, "#595959"),
        (8, "#595959"),
    ] {
        assert!(svg.contains(&format!(
            r#"<rect x="0" y="{row}" width="16" height="1" fill="{color}"/>"#
        )));
    }
    assert!(svg.contains("fill=\"#123456\""));
    assert_eq!(svg.matches("<text ").count(), 1);
}

#[test]
fn document_inspection_requires_an_open_session() {
    let mut session = Session::headless(Size::new(2, 1), Theme::default()).unwrap();
    session.close().unwrap();
    for request in [
        r#"{"op":"inspect"}"#,
        r#"{"op":"inspect_cell","column":0,"row":0}"#,
        r#"{"op":"snapshot_svg"}"#,
        r#"{"op":"snapshot_attributed"}"#,
    ] {
        assert!(matches!(
            termite::document::execute(&mut session, request),
            Err(termite::document::DocumentError::Runtime(
                termite::Error::Closed
            ))
        ));
    }
}

#[test]
fn invalid_editor_tabs_leave_the_previous_scene_mounted() {
    use serde_json::json;
    use termite::document;

    let mut session = Session::headless(Size::new(12, 2), Theme::default()).unwrap();
    let submit = |session: &mut Session, mode, options| {
        document::execute(
            session,
            &json!({
                "op": "submit",
                "root": {
                    "kind": "editor", "mode": mode, "key": 1, "value": "x\tY",
                    "rows": 2, "options": options
                }
            })
            .to_string(),
        )
    };
    submit(
        &mut session,
        "document",
        json!({ "tab_width": 8, "tab_mode": "literal" }),
    )
    .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(8, 0).unwrap().symbol(), "Y");
    let initial = frame.snapshot_svg();

    for (mode, options) in [
        ("document", json!({ "tab_width": 0 })),
        ("document", json!({ "tab_width": 65_536 })),
        ("document", json!({ "tab_mode": "unknown" })),
        ("field", json!({ "tab_width": 4 })),
    ] {
        assert!(submit(&mut session, mode, options).is_err());
        assert_eq!(session.draw().unwrap().snapshot_svg(), initial);
    }
}

#[test]
fn invalid_subcell_marker_scenes_leave_the_previous_scene_mounted() {
    use termite::document::execute;

    let mut session = Session::headless(Size::new(8, 5), Theme::default()).unwrap();
    session.submit(Node::label(1, "Keep")).unwrap();
    let initial = session.draw().unwrap().snapshot_svg();

    for candidate in [
        r#"{"op":"submit","root":{"key":1,"kind":"drawing","columns":8,"rows":5,
            "commands":[{"marker_batch":{"mode":{"custom":"界"},"shapes":[]}}]}}"#,
        r#"{"op":"submit","root":{"key":1,"kind":"drawing","columns":8,"rows":5,
            "commands":[{"marker_batch":{"mode":"braille","shapes":[
            {"geometry":{"shape":"clear","at":{"x":0,"y":0},"width":1,"height":1}}]}}]}}"#,
        r#"{"op":"submit","root":{"key":1,"kind":"chart","marker_modes":["half_block"],
            "chart":{"x":{"min":0,"max":1},"y":{"min":0,"max":1},"rows":5,"series":[]}}}"#,
    ] {
        assert!(execute(&mut session, candidate).is_err());
        assert_eq!(session.draw().unwrap().snapshot_svg(), initial);
    }
}
