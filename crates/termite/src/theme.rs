use std::collections::BTreeMap;

use crate::{Color, Error, Session, Style, stylesheet::PaintColor};

/// The base styles of text and buttons, which every session constructor
/// takes.
///
/// Build one with [`Theme::default`], [`Theme::built_in`] or [`Theme::new`]
/// and the `with_*` setters, and read it with the accessors. The public
/// fields become private in 0.7 (the 1.0 API keeps `Theme` opaque), so new
/// code should not name them.
///
/// ```
/// use termite::{Color, Style, Theme};
///
/// let dark = Theme::built_in("dark").expect("a built-in palette");
/// let cyan = Style { foreground: Color::Cyan, ..Style::default() };
/// let custom = Theme::default().with_focused_button(cyan);
/// assert_eq!(custom.focused_button().foreground, Color::Cyan);
/// assert_ne!(dark, custom);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Plain text.
    pub text: Style,
    /// A button.
    pub button: Style,
    /// The focused button.
    pub focused_button: Style,
    /// A disabled button.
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

impl Theme {
    /// A theme from its four base styles.
    pub const fn new(
        text: Style,
        button: Style,
        focused_button: Style,
        disabled_button: Style,
    ) -> Self {
        Self {
            text,
            button,
            focused_button,
            disabled_button,
        }
    }

    /// The base styles of a built-in palette such as `"dark"` or
    /// `"high-contrast-light"` (see [`BUILT_IN_THEMES`]), or `None` for
    /// another name.
    pub fn built_in(name: &str) -> Option<Self> {
        built_in_themes().remove(name).map(|palette| palette.styles)
    }

    /// The style of plain text.
    pub const fn text(&self) -> Style {
        self.text
    }

    /// The style of a button.
    pub const fn button(&self) -> Style {
        self.button
    }

    /// The style of the focused button.
    pub const fn focused_button(&self) -> Style {
        self.focused_button
    }

    /// The style of a disabled button.
    pub const fn disabled_button(&self) -> Style {
        self.disabled_button
    }

    /// The same theme with plain text in `style`.
    pub const fn with_text(mut self, style: Style) -> Self {
        self.text = style;
        self
    }

    /// The same theme with buttons in `style`.
    pub const fn with_button(mut self, style: Style) -> Self {
        self.button = style;
        self
    }

    /// The same theme with the focused button in `style`.
    pub const fn with_focused_button(mut self, style: Style) -> Self {
        self.focused_button = style;
        self
    }

    /// The same theme with disabled buttons in `style`.
    pub const fn with_disabled_button(mut self, style: Style) -> Self {
        self.disabled_button = style;
        self
    }
}

/// The appearance used by stylesheet theme selectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeAppearance {
    /// A light background with dark text.
    Light,
    /// A dark background with light text.
    Dark,
}

/// Semantic colors and default widget styles applied together when a theme is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePalette {
    /// Whether the palette is light or dark.
    pub appearance: ThemeAppearance,
    /// The base styles.
    pub styles: Theme,
    /// The color tokens, by name.
    pub tokens: BTreeMap<String, Color>,
}

/// The names of the built-in palettes. All of them are reserved: a custom
/// palette cannot be registered under one of these names.
pub const BUILT_IN_THEMES: &[&str] = &[
    "dark",
    "light",
    "high-contrast-dark",
    "high-contrast-light",
    "colorblind-dark",
    "colorblind-light",
];

impl ThemePalette {
    /// The default `dark` or `light` palette.
    pub fn built_in(appearance: ThemeAppearance) -> Self {
        Self::from_rgb(
            appearance,
            match appearance {
                ThemeAppearance::Dark => [
                    0x151a22, 0x202834, 0x283547, 0x36465c, 0xe6edf5, 0x81b6ff, 0x93a7cc, 0x61d6cf,
                    0x81d697, 0xf2c36e, 0xff8f92, 0x9aa8b8,
                ],
                ThemeAppearance::Light => [
                    0xf5f7fa, 0xffffff, 0xe5ebf3, 0xdbe5f1, 0x202934, 0x174f9b, 0x395582, 0x00796b,
                    0x20713b, 0x8c5700, 0xab253c, 0x5f6c7c,
                ],
            },
        )
    }

    /// The `high-contrast-dark` or `high-contrast-light` palette. Every text
    /// token reaches WCAG AAA (7:1) on `background`, `surface` and `panel`.
    pub fn high_contrast(appearance: ThemeAppearance) -> Self {
        Self::from_rgb(
            appearance,
            match appearance {
                ThemeAppearance::Dark => [
                    0x000000, 0x000000, 0x1a1a1a, 0x2e2e2e, 0xffffff, 0x9cd0ff, 0xe0e0ff, 0xffff00,
                    0x7dff9e, 0xffd75f, 0xffa8a8, 0xd0d0d0,
                ],
                ThemeAppearance::Light => [
                    0xffffff, 0xffffff, 0xf0f0f0, 0xe0e0e0, 0x000000, 0x003b8e, 0x2b2b6b, 0x6b00a8,
                    0x00562b, 0x6b3e00, 0x9e0016, 0x3d3d3d,
                ],
            },
        )
    }

    /// The `colorblind-dark` or `colorblind-light` palette. Every text token
    /// reaches WCAG AA (4.5:1) on `background`, `surface` and `panel`, and
    /// `success`, `warning` and `error` are blue, yellow and reddish purple, so
    /// they stay apart under protanopia, deuteranopia and tritanopia.
    pub fn colorblind(appearance: ThemeAppearance) -> Self {
        Self::from_rgb(
            appearance,
            match appearance {
                ThemeAppearance::Dark => [
                    0x151a22, 0x202834, 0x283547, 0x36465c, 0xe6edf5, 0x9cc3ff, 0xa9b8d4, 0xffb000,
                    0x5cc8ff, 0xf0e442, 0xff8fc8, 0xa3afbd,
                ],
                ThemeAppearance::Light => [
                    0xf5f7fa, 0xffffff, 0xe5ebf3, 0xdbe5f1, 0x202934, 0x1d4f91, 0x3b5683, 0x8a4f00,
                    0x0060a8, 0x6b5b00, 0xa8326e, 0x58646f,
                ],
            },
        )
    }

    /// A built-in palette by name: one of [`BUILT_IN_THEMES`].
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "dark" => Self::built_in(ThemeAppearance::Dark),
            "light" => Self::built_in(ThemeAppearance::Light),
            "high-contrast-dark" => Self::high_contrast(ThemeAppearance::Dark),
            "high-contrast-light" => Self::high_contrast(ThemeAppearance::Light),
            "colorblind-dark" => Self::colorblind(ThemeAppearance::Dark),
            "colorblind-light" => Self::colorblind(ThemeAppearance::Light),
            _ => return None,
        })
    }

    /// The twelve base tokens in the order `background`, `surface`, `panel`,
    /// `boost`, `foreground`, `primary`, `secondary`, `accent`, `success`,
    /// `warning`, `error` and `muted`, as `0xRRGGBB`.
    fn from_rgb(appearance: ThemeAppearance, colors: [u32; 12]) -> Self {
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
        ] = colors.map(|rgb: u32| Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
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

const SHADE_BASES: [&str; 13] = [
    "primary",
    "secondary",
    "foreground",
    "background",
    "primary-background",
    "secondary-background",
    "surface",
    "panel",
    "boost",
    "accent",
    "success",
    "warning",
    "error",
];
const MUTED_BASES: [&str; 6] = [
    "primary",
    "secondary",
    "accent",
    "success",
    "warning",
    "error",
];
const LIGHTNESS_STEP: f64 = 7.5;

pub(crate) fn derive_tokens(
    tokens: &mut BTreeMap<String, Color>,
    appearance: Option<ThemeAppearance>,
) {
    let background = tokens.get("background").copied();
    let dark = appearance == Some(ThemeAppearance::Dark);
    let mut dark_backgrounds = [None; 2];
    for (index, name) in ["primary", "secondary"].into_iter().enumerate() {
        let Some(&color) = tokens.get(name) else {
            continue;
        };
        let key = format!("{name}-background");
        if tokens.contains_key(&key) {
            continue;
        }
        let dark_background = background
            .filter(|_| dark)
            .map(|background| blend(background, color, 0.15));
        let base = dark_background.map_or(color, |color| blend(color, Color::White, 0.15));
        tokens.insert(key, base);
        dark_backgrounds[index] = dark_background;
    }

    for name in SHADE_BASES {
        let Some(&base) = tokens.get(name) else {
            continue;
        };
        let dark_base = match name {
            "primary-background" => dark_backgrounds[0],
            "secondary-background" => dark_backgrounds[1],
            _ => None,
        };
        for (direction, sign) in [("darken", -1.0), ("lighten", 1.0)] {
            for step in 1..=3 {
                let delta = sign * f64::from(step) * LIGHTNESS_STEP;
                tokens
                    .entry(format!("{name}-{direction}-{step}"))
                    .or_insert_with(|| {
                        dark_base.map_or_else(
                            || change_lightness(base, delta),
                            |color| blend(color, Color::White, 0.15 + delta / 100.0),
                        )
                    });
            }
        }
    }

    if let Some(background) = background {
        for name in MUTED_BASES {
            if let Some(&base) = tokens.get(name) {
                tokens
                    .entry(format!("{name}-muted"))
                    .or_insert_with(|| blend(base, background, 0.7));
            }
        }
    }
    if appearance.is_some() {
        derive_widget_colors(tokens);
    }
}

fn derive_widget_colors(tokens: &mut BTreeMap<String, Color>) {
    for (name, source) in [
        ("block-cursor-background", "primary"),
        ("block-cursor-blurred-foreground", "foreground"),
        ("border", "primary"),
        ("scrollbar-active", "primary"),
        ("scrollbar-background", "background-darken-1"),
        ("scrollbar-corner-color", "scrollbar-background"),
        ("scrollbar-background-hover", "scrollbar-background"),
        ("scrollbar-background-active", "scrollbar-background"),
        ("link-background-hover", "primary"),
        ("footer-foreground", "foreground"),
        ("footer-background", "panel"),
        ("footer-key-foreground", "accent"),
        ("footer-description-foreground", "foreground"),
        ("input-cursor-background", "foreground"),
        ("input-cursor-foreground", "background"),
        ("input-selection-foreground", "foreground"),
        ("markdown-h1-color", "primary"),
        ("markdown-h2-color", "primary"),
        ("markdown-h3-color", "primary"),
        ("markdown-h4-color", "foreground"),
        ("markdown-h5-color", "foreground"),
        ("button-foreground", "foreground"),
    ] {
        if let Some(&color) = tokens.get(source) {
            tokens.entry(name.to_owned()).or_insert(color);
        }
    }
    if let Some(&surface) = tokens.get("surface") {
        for (name, delta) in [("border-blurred", -2.5), ("surface-active", 6.0)] {
            tokens
                .entry(name.to_owned())
                .or_insert_with(|| change_lightness(surface, delta));
        }
    }
    if let (Some(&background), Some(&primary)) =
        (tokens.get("background-darken-1"), tokens.get("primary"))
    {
        for (name, amount) in [("scrollbar", 0.4), ("scrollbar-hover", 0.5)] {
            tokens
                .entry(name.to_owned())
                .or_insert_with(|| blend(background, primary, amount));
        }
    }
}

pub(crate) fn derive_paint_tokens(
    tokens: &BTreeMap<String, Color>,
) -> BTreeMap<&'static str, PaintColor> {
    let mut paints = BTreeMap::new();
    let foreground = tokens.get("foreground").copied();
    let terminal_foreground = matches!(foreground, Some(Color::Default | Color::Indexed(_)));
    for (name, opacity) in [("text", 222), ("text-muted", 153), ("text-disabled", 97)] {
        let paint = if terminal_foreground {
            Color::Default.into()
        } else {
            PaintColor::automatic(foreground.unwrap_or(Color::White), opacity)
        };
        paints.insert(name, paint);
    }

    for (name, source, opacity) in [
        ("foreground-muted", "foreground", 153),
        ("foreground-disabled", "foreground", 97),
        ("block-cursor-blurred-background", "primary", 77),
        ("block-hover-background", "boost", 26),
        ("input-selection-background", "primary-lighten-1", 102),
        ("screen-selection-background", "primary", 128),
    ] {
        if let Some(&color) = tokens.get(source) {
            paints.insert(name, PaintColor::from(color).with_opacity(opacity));
        }
    }

    for (name, source) in [
        ("block-cursor-foreground", "text"),
        ("link-color", "text"),
        ("link-color-hover", "text"),
        ("button-color-foreground", "text"),
        ("markdown-h6-color", "foreground-muted"),
    ] {
        if let Some(paint) = tokens
            .get(source)
            .copied()
            .map(PaintColor::from)
            .or_else(|| paints.get(source).copied())
        {
            paints.insert(name, paint);
        }
    }
    for name in [
        "link-background",
        "footer-key-background",
        "footer-description-background",
        "footer-item-background",
        "markdown-h1-background",
        "markdown-h2-background",
        "markdown-h3-background",
        "markdown-h4-background",
        "markdown-h5-background",
        "markdown-h6-background",
        "ansi-background",
        "ansi-foreground",
        "screen-selection-foreground",
    ] {
        paints.insert(name, PaintColor::from(Color::Default).with_opacity(0));
    }
    paints
}

fn blend(from: Color, to: Color, amount: f64) -> Color {
    if matches!(from, Color::Indexed(_)) {
        return from;
    }
    let Some(from_rgb) = from.rgb() else {
        return from;
    };
    if matches!(to, Color::Indexed(_)) {
        return to;
    }
    let Some(to_rgb) = to.rgb() else {
        return to;
    };
    let amount = amount.clamp(0.0, 1.0);
    let channel = |index| {
        let start = f64::from(from_rgb[index]);
        (start + (f64::from(to_rgb[index]) - start) * amount) as u8
    };
    Color::Rgb(channel(0), channel(1), channel(2))
}

fn change_lightness(color: Color, delta: f64) -> Color {
    if matches!(color, Color::Indexed(_)) {
        return color;
    }
    let Some(rgb) = color.rgb() else {
        return color;
    };

    // Convert sRGB through XYZ with a D65 white point. A change to L* shifts
    // the three transformed XYZ components equally and preserves a* and b*.
    let [r, g, b] = rgb.map(|value| {
        let value = f64::from(value) / 255.0;
        if value > 0.04045 {
            ((value + 0.055) / 1.055).powf(2.4)
        } else {
            value / 12.92
        }
    });
    let transform = |value: f64| {
        if value > 0.008856 {
            value.cbrt()
        } else {
            7.787 * value + 16.0 / 116.0
        }
    };
    let shift = delta / 116.0;
    let x = transform((r * 0.4124 + g * 0.3576 + b * 0.1805) / 0.95047) + shift;
    let y = transform(r * 0.2126 + g * 0.7152 + b * 0.0722) + shift;
    let z = transform((r * 0.0193 + g * 0.1192 + b * 0.9505) / 1.08883) + shift;
    let inverse = |value: f64| {
        if value > 0.2068930344 {
            value.powi(3)
        } else {
            (value - 16.0 / 116.0) / 7.787
        }
    };
    let [x, y, z] = [0.95047 * inverse(x), inverse(y), 1.08883 * inverse(z)];
    let channel = |value: f64| {
        let srgb = if value > 0.0031308 {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        } else {
            12.92 * value
        };
        (srgb * 255.0) as u8
    };
    Color::Rgb(
        channel(3.2406 * x - 1.5372 * y - 0.4986 * z),
        channel(-0.9689 * x + 1.8758 * y + 0.0415 * z),
        channel(0.0557 * x - 0.2040 * y + 1.0570 * z),
    )
}

/// Current styles and resolved tokens, before terminal color quantization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeState {
    /// The selected palette's name, if one is selected.
    pub name: Option<String>,
    /// The selected palette's appearance.
    pub appearance: Option<ThemeAppearance>,
    /// The current base styles.
    pub styles: Theme,
    /// The resolved color tokens.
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
        if BUILT_IN_THEMES.contains(&name)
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

    /// Select a registered or built-in palette. Explicit session color
    /// tokens override its token values. The accessible built-in palettes
    /// (`high-contrast-dark`, `high-contrast-light`, `colorblind-dark` and
    /// `colorblind-light`) are selectable without registration.
    pub fn switch_theme(&mut self, name: &str) -> Result<(), Error> {
        self.ensure_open()?;
        let palette = self.palette_named(name).ok_or(Error::InvalidTheme)?;
        self.apply_palette(&palette);
        self.theme_name = Some(name.to_owned());
        Ok(())
    }

    /// A registered palette, or a built-in one by name.
    pub(crate) fn palette_named(&self, name: &str) -> Option<ThemePalette> {
        self.themes
            .get(name)
            .cloned()
            .or_else(|| ThemePalette::named(name))
    }

    /// The registered palettes: `dark`, `light` and custom ones. The
    /// accessible built-in palettes in [`BUILT_IN_THEMES`] are selectable
    /// without being listed here.
    pub fn theme_names(&self) -> Result<Vec<&str>, Error> {
        self.ensure_open()?;
        Ok(self.themes.keys().map(String::as_str).collect())
    }

    /// The current styles and resolved color tokens.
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
        self.styles.refresh_tokens();
        self.invalidate(self.styles.state_invalidation());
    }
}
