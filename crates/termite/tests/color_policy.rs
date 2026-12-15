use serde_json::{Value, json};
use termite::{
    Color, ColorDepth, ColorPolicy, Error, NoColorPreference, Node, PaletteHandling, Session, Size,
    Style, Theme, document,
};

const STYLESHEET: &str = "#hue:nocolor { display: none; } \
    #target:ansi { text-style: italic; } \
    #plain:nocolor { color: #ff8000; }";

fn session() -> Session {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "Red")
                    .with_style(
                        Style::new()
                            .with_foreground(Color::Indexed(1))
                            .with_background(Color::Rgb(0, 255, 0))
                            .with_bold(false),
                    )
                    .with_id("target"),
                Node::button(3, "Hue", 7).with_id("hue"),
                Node::button(4, "Go", 8).with_id("plain"),
            ],
        ))
        .unwrap();
    session.set_stylesheet(STYLESHEET).unwrap();
    session
}

fn run(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

#[test]
fn malformed_policy_requests_preserve_matches_geometry_and_snapshots() {
    let mut session = session();
    run(
        &mut session,
        json!({"op": "color_policy", "palette": "rgb", "no_color": true}),
    )
    .unwrap();
    let state = run(&mut session, json!({"op": "color_policy_state"})).unwrap();
    let matches = session.query_components(":nocolor", None, false).unwrap();
    let frame = session.draw().unwrap();
    let (legacy, attributed, svg) = (
        frame.snapshot_bytes(),
        frame.snapshot_attributed_bytes(),
        frame.snapshot_svg(),
    );
    let geometry = frame.geometry().to_vec();
    assert_eq!(session.focused_key(), Some(4));

    let palette_with = |slot: Value| {
        let mut palette = vec![json!(0x0100_0000); 16];
        palette[3] = slot;
        json!({"op": "color_policy", "palette": "rgb", "ansi_palette": palette})
    };
    let rejected = [
        json!({"op": "color_policy", "palette": "ansi256"}),
        json!({"op": "color_policy", "palette": "native", "no_color": "sometimes"}),
        json!({"op": "color_policy", "no_color": 1}),
        json!({"op": "color_policy", "no_color": null}),
        json!({"op": "color_policy", "palette": "native", "depth": "indexed"}),
        json!({"op": "color_policy", "ansi_palette": vec![json!(0x0100_0000); 15]}),
        json!({"op": "color_policy", "ansi_palette": vec![json!(0x0100_0000); 17]}),
        palette_with(json!(0x103)),
        palette_with(json!(0x0200_0000)),
        palette_with(json!(0)),
        palette_with(json!(1)),
        palette_with(json!("#ff0000")),
        json!({"op": "color_policy_state", "palette": "rgb"}),
    ];
    for request in rejected {
        assert!(run(&mut session, request.clone()).is_err(), "{request}");
        assert_eq!(
            run(&mut session, json!({"op": "color_policy_state"})).unwrap(),
            state
        );
        assert_eq!(
            session.query_components(":nocolor", None, false).unwrap(),
            matches
        );
        let frame = session.draw().unwrap();
        assert_eq!(frame.snapshot_bytes(), legacy, "{request}");
        assert_eq!(frame.snapshot_attributed_bytes(), attributed, "{request}");
        assert_eq!(frame.snapshot_svg(), svg, "{request}");
        assert_eq!(frame.geometry(), geometry.as_slice());
        assert_eq!(session.focused_key(), Some(4));
    }
}

#[test]
fn rust_policy_projects_final_colors_and_selectors() {
    let mut session = session();
    let state = session.color_policy().unwrap();
    assert_eq!(state.policy, ColorPolicy::default());
    assert!(state.ansi && !state.no_color && !state.no_color_preference);

    let mut overrides = [[0; 3]; 16];
    overrides[1] = [244, 0, 95];
    let policy = ColorPolicy::new()
        .with_palette(PaletteHandling::Rgb)
        .with_no_color(NoColorPreference::Enabled)
        .with_ansi_palette(overrides);
    let state = session.set_color_policy(policy).unwrap();
    assert_eq!(state.policy, policy);
    assert!(!state.ansi && state.no_color && state.no_color_preference);
    assert_eq!(
        session
            .query_components("#hue:nocolor", None, false)
            .unwrap(),
        [3]
    );
    assert!(
        session
            .query_components(":ansi", None, false)
            .unwrap()
            .is_empty()
    );

    // The overridden slot reproduces the pinned Textual no-color shades.
    let frame = session.draw().unwrap();
    let cell = frame.cell(0, 0).unwrap();
    assert_eq!(cell.style().foreground, Color::Rgb(59, 59, 59));
    assert_eq!(cell.style().background, Color::Rgb(182, 182, 182));
    assert!(!frame.text_attributes(0, 0).unwrap().italic);
    assert_eq!(frame.hit_test(0, 1), Some(4));
    let svg = frame.snapshot_svg();
    assert!(svg.contains("fill=\"#3b3b3b\"") && svg.contains("fill=\"#b6b6b6\""));

    // Changing only depth keeps the preference and switches to neutral indexed entries.
    session.set_color_depth(ColorDepth::Indexed).unwrap();
    let frame = session.draw().unwrap();
    let cell = frame.cell(0, 0).unwrap();
    assert_eq!(cell.style().foreground, Color::Indexed(237));
    assert_eq!(cell.style().background, Color::Indexed(249));

    session.set_color_depth(ColorDepth::TrueColor).unwrap();
    session
        .set_color_policy(ColorPolicy::new().with_no_color(NoColorPreference::Enabled))
        .unwrap();
    let frame = session.draw().unwrap();
    let cell = frame.cell(0, 0).unwrap();
    assert_eq!(
        (cell.style().foreground, cell.style().background),
        (Color::Default, Color::Default)
    );
    assert!(frame.text_attributes(0, 0).unwrap().italic);

    session.close().unwrap();
    assert!(matches!(
        session.set_color_policy(ColorPolicy::default()),
        Err(Error::Closed)
    ));
    assert!(matches!(session.color_policy(), Err(Error::Closed)));
}

#[test]
fn environment_preference_is_sampled_once_per_update() {
    let mut session = session();
    // SAFETY: this is the only test in this binary that reads or writes NO_COLOR.
    unsafe { std::env::set_var("NO_COLOR", "") };
    let sampled = ColorPolicy::new().with_no_color(NoColorPreference::Environment);
    let state = session.set_color_policy(sampled).unwrap();
    assert!(state.no_color_preference && state.no_color && state.ansi);
    assert_eq!(std::env::var_os("NO_COLOR"), Some("".into()));
    assert_eq!(
        session
            .draw()
            .unwrap()
            .cell(0, 0)
            .unwrap()
            .style()
            .foreground,
        Color::Default
    );

    // Removing the variable leaves the sampled value in place until the next update.
    unsafe { std::env::remove_var("NO_COLOR") };
    session.set_color_depth(ColorDepth::Indexed).unwrap();
    session.set_color_depth(ColorDepth::TrueColor).unwrap();
    assert!(session.color_policy().unwrap().no_color_preference);
    assert_eq!(
        session
            .query_components("#hue:nocolor", None, false)
            .unwrap(),
        [3]
    );

    let reply = document::execute(
        &mut session,
        r#"{"op":"color_policy","palette":"rgb","no_color":"environment"}"#,
    )
    .unwrap();
    assert_eq!(reply["no_color"], "environment");
    assert_eq!(reply["no_color_preference"], false);
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().foreground,
        Color::Rgb(128, 0, 0)
    );
    assert_eq!(frame.hit_test(0, 1), Some(3));

    unsafe { std::env::set_var("NO_COLOR", "1") };
    let reply = document::execute(
        &mut session,
        r#"{"op":"color_policy","palette":"rgb","no_color":"environment"}"#,
    )
    .unwrap();
    assert_eq!(reply["no_color_preference"], true);
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().foreground,
        Color::Rgb(27, 27, 27)
    );
    unsafe { std::env::remove_var("NO_COLOR") };
}
