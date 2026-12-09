//! Session text width: the `text_width` request and `text_width_state`
//! reply, profiles reaching layout and painting, and validation.

use serde_json::{Value, json};
use termite::{
    Node, Session, Size, TextWidth, TextWidthBase, Theme, document,
    text::{AmbiguousWidth, ClassWidth, ClusterClass, WidthBase},
};

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn session(columns: u16) -> Session {
    Session::headless(Size::new(columns, 3), Theme::default()).unwrap()
}

/// The (column, symbol, width) of every cell that starts a glyph on row 0.
fn row(session: &mut Session) -> Vec<(u16, String, u16)> {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .filter_map(|column| {
            let cell = frame.cell(column, 0)?;
            (cell.width > 0 && cell.symbol != " ")
                .then(|| (column, cell.symbol.clone(), cell.width))
        })
        .collect()
}

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";

#[test]
fn the_default_state_is_reported_and_draws_as_before() {
    let mut session = session(20);
    let state = execute(&mut session, json!({"op": "text_width_state"})).unwrap();
    assert_eq!(
        state,
        json!({
            "base": "unicode", "ambiguous": "narrow", "overrides": {}, "default": true,
            "resync": false, "fallback": null, "terminal": null, "probe": null,
            "setting": {"profile": "unicode", "ambiguous": "narrow", "overrides": {},
                        "probe": false, "probe_timeout_ms": 100, "resync": null},
        })
    );
    session
        .submit(Node::label(1, format!("a{FAMILY}b±")))
        .unwrap();
    assert_eq!(
        row(&mut session),
        [
            (0, "a".into(), 1),
            (1, FAMILY.into(), 2),
            (3, "b".into(), 1),
            (4, "±".into(), 1)
        ]
    );
    assert!(session.width_profile().is_default());
}

#[test]
fn a_profile_changes_layout_and_painting_until_it_is_reset() {
    let mut session = session(20);
    session
        .submit(Node::label(1, format!("a{FAMILY}b±")))
        .unwrap();
    row(&mut session);
    let reply = execute(
        &mut session,
        json!({"op": "text_width", "profile": "codepoints", "ambiguous": "wide",
               "overrides": {"flag": 1, "emoji_vs16": "codepoints"}}),
    )
    .unwrap();
    assert_eq!(reply["base"], "codepoints");
    assert_eq!(reply["ambiguous"], "wide");
    assert_eq!(reply["default"], false);
    assert_eq!(reply["resync"], true);
    assert_eq!(
        reply["overrides"],
        json!({"emoji_vs16": "codepoints", "flag": 1})
    );
    assert_eq!(reply["setting"]["profile"], "codepoints");
    // The family takes its per-code-point width and ± is wide.
    assert_eq!(
        row(&mut session),
        [
            (0, "a".into(), 1),
            (1, FAMILY.into(), 6),
            (7, "b".into(), 1),
            (8, "±".into(), 2)
        ]
    );
    assert_eq!(
        execute(&mut session, json!({"op": "text_width_state"})).unwrap(),
        reply
    );
    execute(&mut session, json!({"op": "text_width"})).unwrap();
    assert_eq!(row(&mut session)[1], (1, FAMILY.into(), 2));
}

#[test]
fn headless_sessions_use_the_unknown_row_and_skip_the_probe() {
    let mut session = session(10);
    let reply = execute(
        &mut session,
        json!({"op": "text_width", "profile": "fallback", "probe": true, "probe_timeout_ms": 50}),
    )
    .unwrap();
    assert_eq!(reply["fallback"], "unknown");
    assert_eq!(reply["terminal"], Value::Null);
    assert_eq!(reply["probe"]["ran"], false);
    assert_eq!(reply["probe"]["skipped"], "the session has no terminal");
    assert_eq!(reply["setting"]["probe_timeout_ms"], 50);
    // The unknown row draws VS16 sequences narrow and ZWJ sequences per code point.
    assert_eq!(reply["overrides"]["emoji_vs16"], 1);
    assert_eq!(reply["overrides"]["emoji_zwj"], "codepoints");
    session.submit(Node::label(1, "\u{2764}\u{fe0f}x")).unwrap();
    assert_eq!(
        row(&mut session),
        [(0, "\u{2764}\u{fe0f}".into(), 1), (1, "x".into(), 1)]
    );
}

#[test]
fn invalid_requests_are_rejected_without_changing_the_state() {
    let mut session = session(10);
    for request in [
        json!({"op": "text_width", "profile": "sideways"}),
        json!({"op": "text_width", "ambiguous": "huge"}),
        json!({"op": "text_width", "overrides": {"other": 1}}),
        json!({"op": "text_width", "overrides": {"flag": "half"}}),
        json!({"op": "text_width", "overrides": {"flag": 9}}),
        json!({"op": "text_width", "probe_timeout_ms": 0}),
        json!({"op": "text_width", "probe_timeout_ms": 5001}),
        json!({"op": "text_width", "colour": "red"}),
    ] {
        assert!(execute(&mut session, request.clone()).is_err(), "{request}");
    }
    assert_eq!(
        execute(&mut session, json!({"op": "text_width_state"})).unwrap()["default"],
        true
    );
}

#[test]
fn the_rust_setting_applies_layers_in_order() {
    let mut session = session(10);
    let mut setting = TextWidth {
        base: TextWidthBase::Grapheme,
        ambiguous: AmbiguousWidth::Wide,
        ..TextWidth::default()
    };
    setting
        .set_override(ClusterClass::Keycap, ClassWidth::Cells(1))
        .unwrap();
    assert!(
        setting
            .set_override(ClusterClass::Other, ClassWidth::Cells(1))
            .is_err()
    );
    let state = session.set_text_width(setting.clone()).unwrap();
    assert_eq!(state.profile.base, WidthBase::Grapheme);
    assert_eq!(
        state.profile.override_for(ClusterClass::Keycap),
        Some(ClassWidth::Cells(1))
    );
    assert!(state.resync);
    assert_eq!(session.text_width_state().unwrap(), state);
    // Resync can be switched off explicitly, and the default setting is the default state.
    let quiet = session
        .set_text_width(TextWidth {
            resync: Some(false),
            ..setting
        })
        .unwrap();
    assert!(!quiet.resync);
    let state = session.set_text_width(TextWidth::default()).unwrap();
    assert!(state.profile.is_default() && !state.resync);
    session.close().unwrap();
    assert!(session.set_text_width(TextWidth::default()).is_err());
}

#[test]
fn stylesheet_glyphs_must_be_one_cell_in_the_active_profile() {
    let css = "#a { hatch: \"±\" red; }";
    let mut session = session(10);
    session.submit(Node::label(1, "x").identified("a")).unwrap();
    assert!(session.set_stylesheet(css).is_ok());
    session
        .set_text_width(TextWidth {
            ambiguous: AmbiguousWidth::Wide,
            ..TextWidth::default()
        })
        .unwrap();
    assert!(session.set_stylesheet(css).is_err());
    assert!(session.set_stylesheet("#a { hatch: \"x\" red; }").is_ok());
}

#[test]
fn immediate_frames_measure_with_the_session_profile() {
    use termite::immediate::{ImmediateTerminal, Paragraph};
    let mut terminal = ImmediateTerminal::headless(Size::new(10, 1), Theme::default()).unwrap();
    let draw = |terminal: &mut ImmediateTerminal| {
        let frame = terminal
            .draw(|frame| frame.render_widget(Paragraph::plain("±x"), frame.area()))
            .unwrap();
        frame.cell(1, 0).unwrap().symbol.clone()
    };
    assert_eq!(draw(&mut terminal), "x");
    terminal
        .session_mut()
        .set_text_width(TextWidth {
            ambiguous: AmbiguousWidth::Wide,
            ..TextWidth::default()
        })
        .unwrap();
    // ± now covers two cells, so x moves to column 2.
    assert_eq!(draw(&mut terminal), "");
}

#[test]
fn rich_text_wraps_and_paints_with_the_session_profile() {
    let text = termite::RichText {
        align: termite::TextAlign::Justify,
        ..termite::RichText::plain(format!("ab {FAMILY} cd"))
    };
    let mut session = session(5);
    session.submit(Node::rich_text(1, text)).unwrap();
    let rows = |session: &mut Session| -> Vec<String> {
        let frame = session.draw().unwrap();
        (0..3)
            .map(|row| {
                (0..5)
                    .filter_map(|column| frame.cell(column, row))
                    .map(|cell| cell.symbol.clone())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    };
    // The two-cell family fits the first five-column row after "ab ".
    assert_eq!(
        rows(&mut session),
        [format!("ab {FAMILY}").as_str(), "cd", ""]
    );
    session
        .set_text_width(TextWidth {
            base: TextWidthBase::Codepoints,
            ..TextWidth::default()
        })
        .unwrap();
    // Six cells per code point do not fit five columns: the cluster is
    // dropped whole instead of split, and the words wrap around it.
    assert_eq!(rows(&mut session), ["ab", "cd", ""]);
}

#[test]
fn labels_stop_at_every_line_separator_as_at_lf() {
    let mut session = session(8);
    for text in [
        "ab\ncd",
        "ab\u{85}cd",
        "ab\u{2028}cd",
        "ab\u{2029}cd",
        "ab\r\ncd",
    ] {
        session.submit(Node::label(1, text)).unwrap();
        let frame = session.draw().unwrap();
        let rows: Vec<String> = (0..2)
            .map(|row| {
                (0..8)
                    .filter_map(|column| frame.cell(column, row))
                    .map(|cell| cell.symbol.clone())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect();
        // A label paints its first line.
        assert_eq!(rows, ["ab", ""], "{text:?}");
    }
}
