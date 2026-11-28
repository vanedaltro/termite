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
        .insert("space in token".into(), termite::Color::White);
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
