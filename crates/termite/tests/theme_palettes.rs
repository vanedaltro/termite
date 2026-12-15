use serde_json::json;
use termite::{Error, Session, Size, Theme, ThemeAppearance, ThemePalette, document::execute};

#[test]
fn serialized_theme_can_be_registered_and_selected_again() {
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    session.switch_theme("dark").unwrap();
    let mut snapshot = execute(&mut session, r#"{"op":"theme_state"}"#).unwrap();
    let register = json!({
        "op": "register_theme",
        "name": "dark-copy",
        "appearance": snapshot["appearance"],
        "styles": snapshot["styles"],
        "tokens": snapshot["tokens"],
    });
    execute(&mut session, &register.to_string()).unwrap();

    session.switch_theme("dark-copy").unwrap();
    snapshot["name"] = json!("dark-copy");
    assert_eq!(
        execute(&mut session, r#"{"op":"theme_state"}"#).unwrap(),
        snapshot
    );
}

#[test]
fn invalid_theme_operations_leave_the_selected_palette_intact() {
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    session.switch_theme("dark").unwrap();
    let before = session.theme_state().unwrap();
    let mut palette = ThemePalette::built_in(ThemeAppearance::Light);
    assert!(matches!(
        session.register_theme("dark", palette.clone()),
        Err(Error::InvalidTheme)
    ));
    palette
        .tokens
        .insert("space in token".into(), termite::Color::BrightWhite);
    assert!(matches!(
        session.register_theme("example", palette),
        Err(Error::InvalidTheme)
    ));
    assert!(matches!(
        session.switch_theme("missing"),
        Err(Error::InvalidTheme)
    ));
    assert_eq!(session.theme_state().unwrap(), before);
    assert_eq!(session.theme_names().unwrap(), ["dark", "light"]);
}

fn rgb_code(color: termite::Color) -> u32 {
    let termite::Color::Rgb(red, green, blue) = color else {
        panic!("built-in palettes use RGB colors");
    };
    0x0100_0000 | u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
}

fn palette_cell(session: &mut Session) -> (termite::Color, termite::Color) {
    let frame = session.draw().unwrap();
    let cell = frame.cell(0, 0).unwrap();
    (cell.style().foreground, cell.style().background)
}

#[test]
fn switching_themes_replaces_every_fallback_token() {
    use termite::{Color, Node};

    let dark = ThemePalette::built_in(ThemeAppearance::Dark);
    let light = ThemePalette::built_in(ThemeAppearance::Light);
    let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
    // What an application layer does when it selects no theme: register the
    // dark palette's colors so `$panel` and friends resolve.
    for (name, color) in &dark.tokens {
        let request = json!({
            "op": "token", "name": name, "color": rgb_code(*color),
            "fallback": true,
        });
        assert_eq!(
            execute(&mut session, &request.to_string()).unwrap(),
            json!(null)
        );
    }
    session
        .set_fallback_color_token("brand", Color::Rgb(1, 2, 3))
        .unwrap();
    session
        .set_color_token("pinned", Color::Rgb(9, 9, 9))
        .unwrap();
    session
        .submit(Node::label(1, "panel").with_id("cell"))
        .unwrap();
    session
        .set_stylesheet("#cell { color: $boost; background: $panel; }")
        .unwrap();
    let state = session.theme_state().unwrap();
    assert_eq!(state.name, None);
    for (name, color) in &dark.tokens {
        assert_eq!(
            state.tokens.get(name),
            Some(color),
            "{name} before switching"
        );
    }
    assert_eq!(
        palette_cell(&mut session),
        (dark.tokens["boost"], dark.tokens["panel"])
    );

    session.switch_theme("light").unwrap();
    let state = session.theme_state().unwrap();
    for (name, color) in &light.tokens {
        assert_eq!(
            state.tokens.get(name),
            Some(color),
            "{name} after switching to light"
        );
    }
    assert_eq!(
        state.tokens["brand"],
        Color::Rgb(1, 2, 3),
        "fallbacks the palette lacks stay"
    );
    assert_eq!(
        state.tokens["pinned"],
        Color::Rgb(9, 9, 9),
        "explicit tokens still win"
    );
    assert_eq!(
        palette_cell(&mut session),
        (light.tokens["boost"], light.tokens["panel"])
    );

    session.switch_theme("dark").unwrap();
    assert_eq!(
        palette_cell(&mut session),
        (dark.tokens["boost"], dark.tokens["panel"])
    );
    // An explicit token for the same name overrides the palette and the fallback.
    session
        .set_color_token("panel", Color::Rgb(7, 7, 7))
        .unwrap();
    session.switch_theme("light").unwrap();
    assert_eq!(palette_cell(&mut session).1, Color::Rgb(7, 7, 7));
}

#[test]
fn fallback_tokens_resolve_like_explicit_tokens_without_a_palette() {
    use termite::{Color, Node};

    let mut frames = Vec::new();
    for fallback in [false, true] {
        let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
        let request = json!({
            "op": "token", "name": "panel", "color": 0x0128_3547, "fallback": fallback,
        });
        execute(&mut session, &request.to_string()).unwrap();
        session
            .submit(Node::label(1, "panel").with_id("cell"))
            .unwrap();
        session
            .set_stylesheet("#cell { background: $panel; }")
            .unwrap();
        assert_eq!(palette_cell(&mut session).1, Color::Rgb(0x28, 0x35, 0x47));
        frames.push(session.draw().unwrap());
    }
    assert_eq!(frames[0], frames[1]);
}
