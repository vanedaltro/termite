use alloc::string::String;

/// A terminal color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Color {
    /// The terminal's default color.
    #[default]
    Default,
    /// The named white.
    White,
    /// The named cyan.
    Cyan,
    /// An entry of the 256-color palette.
    Indexed(u8),
    /// A 24-bit color: red, green and blue.
    Rgb(u8, u8, u8),
}

/// The resolved colors and weight of a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// The text color.
    pub foreground: Color,
    /// The background color.
    pub background: Color,
    /// Whether the text is bold.
    pub bold: bool,
}

/// An underline style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Underline {
    /// No underline.
    #[default]
    None,
    /// A single line.
    Single,
    /// A double line.
    Double,
}

/// A blink rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Blink {
    /// No blinking.
    #[default]
    None,
    /// Slow blinking.
    Slow,
    /// Rapid blinking.
    Rapid,
}

/// Resolved attributes for a complete terminal glyph. Bold remains in `Style`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextAttributes {
    /// Dim.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// A line above the text.
    pub overline: bool,
    /// The underline style.
    pub underline: Underline,
    /// The underline color.
    pub underline_color: Color,
    /// The blink rate.
    pub blink: Blink,
    /// Swapped foreground and background.
    pub reverse: bool,
    /// Invisible text.
    pub hidden: bool,
    /// A line through the text.
    pub strike: bool,
}

/// Inline overrides. `None` inherits the corresponding surrounding value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextAttributeOverrides {
    /// Dim.
    pub dim: Option<bool>,
    /// Italic.
    pub italic: Option<bool>,
    /// A line above the text.
    pub overline: Option<bool>,
    /// The underline style.
    pub underline: Option<Underline>,
    /// The underline color.
    pub underline_color: Option<Color>,
    /// The blink rate.
    pub blink: Option<Blink>,
    /// Swapped foreground and background.
    pub reverse: Option<bool>,
    /// Invisible text.
    pub hidden: Option<bool>,
    /// A line through the text.
    pub strike: Option<bool>,
}

impl From<TextAttributes> for TextAttributeOverrides {
    fn from(attributes: TextAttributes) -> Self {
        Self {
            dim: Some(attributes.dim),
            italic: Some(attributes.italic),
            overline: Some(attributes.overline),
            underline: Some(attributes.underline),
            underline_color: Some(attributes.underline_color),
            blink: Some(attributes.blink),
            reverse: Some(attributes.reverse),
            hidden: Some(attributes.hidden),
            strike: Some(attributes.strike),
        }
    }
}

impl TextAttributeOverrides {
    /// Overrides that clear every attribute.
    pub const CLEAR: Self = Self {
        dim: Some(false),
        italic: Some(false),
        overline: Some(false),
        underline: Some(Underline::None),
        underline_color: Some(Color::Default),
        blink: Some(Blink::None),
        reverse: Some(false),
        hidden: Some(false),
        strike: Some(false),
    };

    /// Lay the overrides over `inherited`.
    pub fn apply(self, inherited: TextAttributes) -> TextAttributes {
        TextAttributes {
            dim: self.dim.unwrap_or(inherited.dim),
            italic: self.italic.unwrap_or(inherited.italic),
            overline: self.overline.unwrap_or(inherited.overline),
            underline: self.underline.unwrap_or(inherited.underline),
            underline_color: self.underline_color.unwrap_or(inherited.underline_color),
            blink: self.blink.unwrap_or(inherited.blink),
            reverse: self.reverse.unwrap_or(inherited.reverse),
            hidden: self.hidden.unwrap_or(inherited.hidden),
            strike: self.strike.unwrap_or(inherited.strike),
        }
    }

    /// Set or clear a named attribute using the shared stylesheet and markup vocabulary.
    pub fn set_flag(&mut self, name: &str, enabled: bool) -> bool {
        match name {
            "dim" => self.dim = Some(enabled),
            "italic" | "i" => self.italic = Some(enabled),
            "overline" | "o" => self.overline = Some(enabled),
            "underline" | "u" => {
                self.underline = Some(if enabled {
                    Underline::Single
                } else {
                    Underline::None
                })
            }
            "underline2" | "uu" => {
                self.underline = Some(if enabled {
                    Underline::Double
                } else {
                    Underline::None
                })
            }
            "blink" => self.blink = Some(if enabled { Blink::Slow } else { Blink::None }),
            "rapid-blink" => self.blink = Some(if enabled { Blink::Rapid } else { Blink::None }),
            "reverse" => self.reverse = Some(enabled),
            "hidden" => self.hidden = Some(enabled),
            "strike" => self.strike = Some(enabled),
            _ => return false,
        }
        true
    }
}

/// Colors, bold, and additional attributes for logical cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AttributedStyle {
    /// The colors and weight.
    pub style: Style,
    /// The other attributes.
    pub attributes: TextAttributes,
}

impl From<Style> for AttributedStyle {
    fn from(style: Style) -> Self {
        Self {
            style,
            ..Self::default()
        }
    }
}

/// One terminal cell: a grapheme, its style and its width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Empty for a continuation column of a wide glyph.
    pub symbol: String,
    /// The colors and weight.
    pub style: Style,
    /// Zero for a continuation. Otherwise the number of occupied columns.
    pub width: u16,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            symbol: " ".into(),
            style: Style::default(),
            width: 1,
        }
    }
}

impl Color {
    /// Resolve a color in the fixed xterm palette used by exported frames.
    pub fn rgb(self) -> Option<[u8; 3]> {
        const BASIC: [[u8; 3]; 16] = [
            [0, 0, 0],
            [128, 0, 0],
            [0, 128, 0],
            [128, 128, 0],
            [0, 0, 128],
            [128, 0, 128],
            [0, 128, 128],
            [192, 192, 192],
            [128, 128, 128],
            [255, 0, 0],
            [0, 255, 0],
            [255, 255, 0],
            [0, 0, 255],
            [255, 0, 255],
            [0, 255, 255],
            [255, 255, 255],
        ];
        const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        Some(match self {
            Self::Default => return None,
            Self::White => [255, 255, 255],
            Self::Cyan => [0, 255, 255],
            Self::Rgb(red, green, blue) => [red, green, blue],
            Self::Indexed(index @ 0..=15) => BASIC[usize::from(index)],
            Self::Indexed(index @ 16..=231) => {
                let offset = usize::from(index - 16);
                [
                    LEVELS[offset / 36],
                    LEVELS[offset / 6 % 6],
                    LEVELS[offset % 6],
                ]
            }
            Self::Indexed(index) => [8 + (index - 232) * 10; 3],
        })
    }
}
