//! Contrast checks: palette reports, accessible palettes, frame audits and
//! the inspector overlay.

use serde_json::{Value, json};
use termite::{
    BUILT_IN_THEMES, Color, ColorDepth, ColorPolicy, DevtoolsOptions, Error, Node, PaletteHandling,
    Session, Size, Theme, ThemeAppearance, ThemePalette,
    contrast::{self, Level},
    document,
};

fn request(session: &mut Session, request: Value) -> Value {
    document::execute(session, &request.to_string())
        .unwrap_or_else(|error| panic!("{request}: {error}"))
}

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn failing_pairs(reply: &Value) -> Vec<(String, String)> {
    reply["pairs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|pair| pair["pass"] == json!(false) && pair.get("exempt").is_none())
        .map(|pair| {
            (
                pair["foreground"].as_str().unwrap().to_owned(),
                pair["background"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn theme_contrast_reports_the_light_palette_failures() {
    let mut session = session(4, 1);
    let reply = request(
        &mut session,
        json!({"op": "theme_contrast", "theme": "light"}),
    );
    assert_eq!(reply["theme"], "light");
    assert_eq!(reply["level"], "aa");
    assert_eq!(reply["pass"], false);
    // 8 text tokens on 3 fills, foreground on boost, and 4 widget styles.
    assert_eq!(reply["pairs"].as_array().unwrap().len(), 8 * 3 + 1 + 4);
    assert_eq!(
        failing_pairs(&reply),
        [
            ("accent".to_owned(), "panel".to_owned()),
            ("muted".to_owned(), "panel".to_owned()),
            (
                "focused_button.foreground".to_owned(),
                "focused_button.background".to_owned()
            ),
        ]
    );
    let accent = reply["pairs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pair| pair["foreground"] == "accent" && pair["background"] == "panel")
        .unwrap();
    assert_eq!(accent["ratio"], 4.44);
    assert_eq!(accent["foreground_color"], 0x0100_796b);
    assert_eq!(accent["background_color"], 0x01e5_ebf3);
    let disabled = reply["pairs"].as_array().unwrap().last().unwrap();
    assert_eq!(disabled["foreground"], "disabled_button.foreground");
    assert_eq!(disabled["exempt"], true);

    // The default dark palette meets AA but not AAA.
    let dark = request(
        &mut session,
        json!({"op": "theme_contrast", "theme": "dark"}),
    );
    assert_eq!(dark["pass"], true);
    let dark = request(
        &mut session,
        json!({"op": "theme_contrast", "theme": "dark", "level": "aaa"}),
    );
    assert_eq!(dark["pass"], false);
    assert_eq!(dark["separation"]["deficiency"], "deuteranopia");
    assert_eq!(dark["separation"]["pair"], json!(["success", "error"]));

    let unknown = document::execute(&mut session, r#"{"op":"theme_contrast","theme":"nope"}"#);
    assert!(unknown.is_err());
    let level = document::execute(
        &mut session,
        r#"{"op":"theme_contrast","theme":"dark","level":"a"}"#,
    );
    assert!(level.is_err());
}

#[test]
fn accessible_palettes_meet_their_levels_through_the_session() {
    let mut session = session(4, 1);
    for (name, level) in [
        ("high-contrast-dark", "aaa"),
        ("high-contrast-light", "aaa"),
        ("colorblind-dark", "aa"),
        ("colorblind-light", "aa"),
    ] {
        let reply = request(
            &mut session,
            json!({"op": "theme_contrast", "theme": name, "level": level}),
        );
        assert_eq!(reply["pass"], true, "{name}: {reply}");
        let separation = reply["separation"]["distance"].as_f64().unwrap();
        if name.starts_with("colorblind") {
            assert!(separation >= contrast::SEVERITY_SEPARATION, "{name}");
        }
    }
}

#[test]
fn accessible_palettes_are_selectable_and_reserved() {
    let mut session = session(8, 1);
    // The registered list keeps its names; the accessible palettes need no
    // registration.
    assert_eq!(session.theme_names().unwrap(), ["dark", "light"]);
    for name in &BUILT_IN_THEMES[2..] {
        session.switch_theme(name).unwrap();
        let state = session.theme_state().unwrap();
        assert_eq!(state.name.as_deref(), Some(*name));
        let palette = ThemePalette::named(name).unwrap();
        assert_eq!(state.tokens["accent"], palette.tokens["accent"]);
        assert_eq!(state.styles, palette.styles);
        assert!(matches!(
            session.register_theme(name, ThemePalette::built_in(ThemeAppearance::Dark)),
            Err(Error::InvalidTheme)
        ));
    }
    session.submit(Node::label(1, "Hi")).unwrap();
    session.switch_theme("high-contrast-light").unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(255, 255, 255)
    );
    assert_eq!(
        frame.cell(0, 0).unwrap().style.foreground,
        Color::Rgb(0, 0, 0)
    );
    assert_eq!(
        request(&mut session, json!({"op": "theme_state"}))["appearance"],
        "light"
    );
    assert!(ThemePalette::named("sepia").is_none());
    assert_eq!(session.theme_names().unwrap(), ["dark", "light"]);
}

#[test]
fn palette_checks_measure_after_quantization_and_native_palettes_are_unknown() {
    let mut session = session(4, 1);
    session.set_color_depth(ColorDepth::Indexed).unwrap();
    let report = session.theme_contrast("light", Level::Aa).unwrap();
    let accent = report
        .pairs
        .iter()
        .find(|pair| pair.foreground == "accent" && pair.background == "panel")
        .unwrap();
    // #00796b quantizes to cube entry 30 (#008787) and #e5ebf3 to 255 - 1
    // levels of the cube: the indexed terminal shows those colours.
    assert!(matches!(accent.foreground_color, Color::Indexed(16..=231)));
    assert!(matches!(accent.background_color, Color::Indexed(16..=231)));
    let expected = contrast::ratio(
        contrast::known_rgb(accent.foreground_color).unwrap(),
        contrast::known_rgb(accent.background_color).unwrap(),
    );
    assert_eq!(accent.ratio, Some((expected * 100.0).round() / 100.0));
    assert_ne!(accent.ratio, Some(4.44));
    session.set_color_depth(ColorDepth::TrueColor).unwrap();

    // A palette with terminal colours cannot be measured natively.
    let mut palette = ThemePalette::built_in(ThemeAppearance::Dark);
    palette.tokens.insert("accent".into(), Color::Indexed(2));
    session.register_theme("ansi", palette).unwrap();
    let report = session.theme_contrast("ansi", Level::Aa).unwrap();
    assert!(!report.pass);
    let unknown: Vec<_> = report
        .pairs
        .iter()
        .filter(|pair| pair.ratio.is_none())
        .map(|pair| (pair.foreground.as_str(), pair.background.as_str()))
        .collect();
    assert_eq!(
        unknown,
        [
            ("accent", "background"),
            ("accent", "surface"),
            ("accent", "panel")
        ]
    );
    assert!(
        report
            .pairs
            .iter()
            .all(|pair| pair.ratio.is_some() || pair.pass.is_none())
    );

    // RGB palette handling resolves it through the export palette.
    session
        .set_color_policy(ColorPolicy::new().with_palette(PaletteHandling::Rgb))
        .unwrap();
    let report = session.theme_contrast("ansi", Level::Aa).unwrap();
    assert!(report.pairs.iter().all(|pair| pair.ratio.is_some()));
    let accent = report
        .pairs
        .iter()
        .find(|pair| pair.foreground == "accent" && pair.background == "background")
        .unwrap();
    assert_eq!(accent.foreground_color, Color::Rgb(0, 128, 0));
}

#[test]
fn contrast_audit_finds_a_low_contrast_label() {
    let mut session = session(20, 4);
    request(
        &mut session,
        json!({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
            {"kind": "label", "key": 2, "id": "dim", "text": "Faint text"},
            {"kind": "label", "key": 3, "id": "ok", "text": "Readable"},
            {"kind": "label", "key": 4, "id": "named", "text": "Named"},
            {"kind": "button", "key": 5, "id": "off", "text": "Off", "action": 1, "disabled": true}]}}),
    );
    request(
        &mut session,
        json!({"op": "stylesheet", "css":
            "#dim { color: #666666; background: #333333; }\n\
             #ok { color: #ffffff; background: #333333; }\n\
             #named { color: ansi_red; background: #333333; }\n\
             #off { color: #444444; background: #333333; }\n"}),
    );
    let reply = request(&mut session, json!({"op": "contrast_audit"}));
    assert_eq!(reply["level"], "aa");
    assert_eq!(reply["pass"], false);
    let findings = reply["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{reply}");
    let finding = &findings[0];
    assert_eq!(finding["key"], 2);
    assert_eq!(finding["rect"], json!([0, 0, 10, 1]));
    assert_eq!(finding["text"], "Faint text");
    assert_eq!(finding["foreground"], 0x0166_6666);
    assert_eq!(finding["background"], 0x0133_3333);
    let ratio = finding["ratio"].as_f64().unwrap();
    assert!(ratio < 4.5, "{ratio}");
    assert_eq!(ratio, 2.2);
    // The named colour depends on the terminal's palette.
    let unknown = reply["unknown"].as_array().unwrap();
    assert_eq!(unknown.len(), 1, "{reply}");
    assert_eq!(unknown[0]["key"], 4);
    assert_eq!(unknown[0]["ratio"], Value::Null);
    assert_eq!(unknown[0]["text"], "Named");

    // Dim text is skipped, the default theme's named white is unknown, and
    // text in the terminal's own default pair is not listed.
    request(
        &mut session,
        json!({"op": "stylesheet", "css":
            "#dim { color: #666666; background: #333333; text-style: dim; }\n\
             #ok { color: #aaaaaa; background: #333333; }\n\
             #named { color: default; }\n"}),
    );
    let reply = request(&mut session, json!({"op": "contrast_audit"}));
    assert_eq!(
        reply,
        json!({"level": "aa", "pass": true, "findings": [], "unknown": []})
    );
    request(
        &mut session,
        json!({"op": "stylesheet", "css": "#ok { color: #aaaaaa; background: #333333; }"}),
    );
    let reply = request(&mut session, json!({"op": "contrast_audit"}));
    let unknown: Vec<_> = reply["unknown"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| (finding["key"].clone(), finding["foreground"].clone()))
        .collect();
    assert_eq!(unknown, [(json!(2), json!(1)), (json!(4), json!(1))]);
    let strict = session.contrast_audit(Level::Aaa).unwrap();
    assert_eq!(strict.findings.len(), 1);
    assert_eq!(strict.findings[0].key, Some(3));
    assert_eq!(strict.findings[0].text, "Readable");
    assert!(strict.findings[0].ratio.unwrap() < 7.0);
}

#[test]
fn contrast_audit_measures_reverse_video_and_quantized_colors() {
    let mut session = session(12, 1);
    session
        .submit(Node::label(1, "Swapped").identified("swap"))
        .unwrap();
    session
        .set_stylesheet("#swap { color: #000000; background: #ffffff; text-style: reverse; }")
        .unwrap();
    assert!(
        session
            .contrast_audit(Level::Aaa)
            .unwrap()
            .findings
            .is_empty()
    );
    session
        .set_stylesheet("#swap { color: #777777; background: #ffffff; }")
        .unwrap();
    let audit = session.contrast_audit(Level::Aa).unwrap();
    assert_eq!(audit.findings.len(), 1);
    assert_eq!(audit.findings[0].ratio, Some(4.48));
    // #777777 quantizes to cube entry 102 (#878787) in an indexed terminal.
    session.set_color_depth(ColorDepth::Indexed).unwrap();
    let audit = session.contrast_audit(Level::Aa).unwrap();
    assert_eq!(audit.findings[0].foreground, Color::Indexed(102));
    assert_eq!(audit.findings[0].background, Color::Indexed(231));
    assert_eq!(audit.findings[0].ratio, Some(3.59));
}

#[test]
fn the_inspector_overlay_marks_contrast_findings() {
    let mut session = session(16, 2);
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "Faint").identified("faint"),
                Node::label(3, "Fine").identified("fine"),
            ],
        ))
        .unwrap();
    session
        .set_stylesheet(
            "#faint { color: #666666; background: #333333; }\n\
             #fine { color: #ffffff; background: #333333; }\n",
        )
        .unwrap();
    assert!(session.set_contrast_overlay(Some(Level::Aa)).is_err());
    session
        .start_devtools(DevtoolsOptions {
            server: false,
            ..DevtoolsOptions::default()
        })
        .unwrap();
    let plain = session.draw().unwrap();
    assert_eq!(
        plain.cell(0, 0).unwrap().style.background,
        Color::Rgb(0x33, 0x33, 0x33)
    );

    let reply = request(
        &mut session,
        json!({"op": "devtools_contrast_overlay", "level": "aa"}),
    );
    assert_eq!(reply, json!({"contrast_overlay": "aa"}));
    assert_eq!(
        request(&mut session, json!({"op": "devtools_status"}))["contrast_overlay"],
        "aa"
    );
    let marked = session.draw().unwrap();
    for column in 0..5 {
        assert_eq!(
            marked.cell(column, 0).unwrap().style.background,
            Color::Indexed(11),
            "column {column}"
        );
    }
    assert_eq!(
        marked.cell(5, 0).unwrap().style.background,
        Color::Rgb(0x33, 0x33, 0x33)
    );
    assert_eq!(
        marked.cell(0, 1).unwrap().style.background,
        Color::Rgb(0x33, 0x33, 0x33)
    );
    assert_eq!(marked.cell(0, 0).unwrap().symbol, "F");
    // The audit reads the session's frame, not the overlay.
    assert_eq!(session.contrast_audit(Level::Aa).unwrap().findings.len(), 1);

    request(
        &mut session,
        json!({"op": "devtools_contrast_overlay", "level": null}),
    );
    let cleared = session.draw().unwrap();
    assert_eq!(
        cleared.cell(0, 0).unwrap().style.background,
        Color::Rgb(0x33, 0x33, 0x33)
    );
    assert_eq!(
        request(&mut session, json!({"op": "devtools_status"}))["contrast_overlay"],
        Value::Null
    );
}
