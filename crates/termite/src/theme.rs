use std::collections::BTreeMap;

use crate::{Color, Error, Session, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub text: Style,
    pub button: Style,
    pub focused_button: Style,
    pub disabled_button: Style,
}

impl Default for Theme {
    fn default() -> Self {
        let text = Style {
            foreground: Color::White,
            ..Style::default()
        };
        Self {
            text,
            button: text,
            focused_button: Style {
                foreground: Color::Cyan,
                bold: true,
                ..text
            },
            disabled_button: Style::default(),
        }
    }
}

/// The appearance used by stylesheet theme selectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeAppearance {
    Light,
    Dark,
}

/// Semantic colors and default widget styles applied together when a theme is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePalette {
    pub appearance: ThemeAppearance,
    pub styles: Theme,
    pub tokens: BTreeMap<String, Color>,
}

impl ThemePalette {
    pub fn built_in(appearance: ThemeAppearance) -> Self {
        let [
            background,
            surface,
            panel,
            boost,
            foreground,
            primary,
            secondary,
            accent,
            success,
            warning,
            error,
            muted,
        ] = match appearance {
            ThemeAppearance::Dark => [
                0x151a22, 0x202834, 0x283547, 0x36465c, 0xe6edf5, 0x81b6ff, 0x93a7cc, 0x61d6cf,
                0x81d697, 0xf2c36e, 0xff8f92, 0x9aa8b8,
            ],
            ThemeAppearance::Light => [
                0xf5f7fa, 0xffffff, 0xe5ebf3, 0xdbe5f1, 0x202934, 0x174f9b, 0x395582, 0x00796b,
                0x20713b, 0x8c5700, 0xab253c, 0x5f6c7c,
            ],
        }
        .map(|rgb: u32| Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
        let text = Style {
            foreground,
            background,
            bold: false,
        };
        let button = Style {
            background: panel,
            ..text
        };
        let styles = Theme {
            text,
            button,
            focused_button: Style {
                foreground: accent,
                bold: true,
                ..button
            },
            disabled_button: Style {
                foreground: muted,
                ..button
            },
        };
        let tokens = BTreeMap::from([
            ("background".to_owned(), background),
            ("surface".to_owned(), surface),
            ("panel".to_owned(), panel),
            ("boost".to_owned(), boost),
            ("foreground".to_owned(), foreground),
            ("primary".to_owned(), primary),
            ("secondary".to_owned(), secondary),
            ("accent".to_owned(), accent),
            ("success".to_owned(), success),
            ("warning".to_owned(), warning),
            ("error".to_owned(), error),
            ("muted".to_owned(), muted),
        ]);
        Self {
            appearance,
            styles,
            tokens,
        }
    }
}

/// Current styles and resolved tokens, before terminal color quantization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeState {
    pub name: Option<String>,
    pub appearance: Option<ThemeAppearance>,
    pub styles: Theme,
    pub tokens: BTreeMap<String, Color>,
}

pub(crate) fn built_in_themes() -> BTreeMap<String, ThemePalette> {
    BTreeMap::from([
        (
            "dark".to_owned(),
            ThemePalette::built_in(ThemeAppearance::Dark),
        ),
        (
            "light".to_owned(),
            ThemePalette::built_in(ThemeAppearance::Light),
        ),
    ])
}

impl Session {
    /// Register or replace a custom palette. Replacing the selected palette updates the frame.
    pub fn register_theme(&mut self, name: &str, palette: ThemePalette) -> Result<(), Error> {
        self.ensure_open()?;
        if matches!(name, "dark" | "light")
            || !crate::stylesheet::is_identifier(name)
            || !palette
                .tokens
                .keys()
                .all(|name| crate::stylesheet::is_identifier(name))
        {
            return Err(Error::InvalidTheme);
        }
        if self.theme_name.as_deref() == Some(name) {
            self.apply_palette(&palette);
        }
        self.themes.insert(name.to_owned(), palette);
        Ok(())
    }

    /// Select any registered palette. Explicit session color tokens override its token values.
    pub fn switch_theme(&mut self, name: &str) -> Result<(), Error> {
        self.ensure_open()?;
        let palette = self.themes.get(name).ok_or(Error::InvalidTheme)?.clone();
        self.apply_palette(&palette);
        self.theme_name = Some(name.to_owned());
        Ok(())
    }

    pub fn theme_names(&self) -> Result<Vec<&str>, Error> {
        self.ensure_open()?;
        Ok(self.themes.keys().map(String::as_str).collect())
    }

    pub fn theme_state(&self) -> Result<ThemeState, Error> {
        self.ensure_open()?;
        Ok(ThemeState {
            name: self.theme_name.clone(),
            appearance: self.styles.appearance,
            styles: self.theme,
            tokens: self.styles.effective_tokens(),
        })
    }

    fn apply_palette(&mut self, palette: &ThemePalette) {
        self.theme = palette.styles;
        self.styles.appearance = Some(palette.appearance);
        self.styles.palette_tokens.clone_from(&palette.tokens);
        self.invalidate(self.styles.state_invalidation());
    }
}
