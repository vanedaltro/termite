use alloc::string::String;

/// A terminal color.
///
/// The sixteen named colors are the terminal's ANSI palette entries 0 to 15,
/// so the terminal theme decides how they look. [`Color::BrightWhite`] and
/// [`Color::BrightCyan`] are the colors that 0.6 called `White` and `Cyan`.
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Color {
    /// The terminal's default color.
    #[default]
    Default,
    /// ANSI black (palette entry 0).
    Black,
    /// ANSI red (palette entry 1).
    Red,
    /// ANSI green (palette entry 2).
    Green,
    /// ANSI yellow (palette entry 3).
    Yellow,
    /// ANSI blue (palette entry 4).
    Blue,
    /// ANSI magenta (palette entry 5).
    Magenta,
    /// ANSI cyan (palette entry 6).
    Cyan,
    /// ANSI white, usually drawn light grey (palette entry 7).
    White,
    /// ANSI bright black, usually drawn dark grey (palette entry 8).
    BrightBlack,
    /// ANSI bright red (palette entry 9).
    BrightRed,
    /// ANSI bright green (palette entry 10).
    BrightGreen,
    /// ANSI bright yellow (palette entry 11).
    BrightYellow,
    /// ANSI bright blue (palette entry 12).
    BrightBlue,
    /// ANSI bright magenta (palette entry 13).
    BrightMagenta,
    /// ANSI bright cyan (palette entry 14).
    BrightCyan,
    /// ANSI bright white (palette entry 15).
    BrightWhite,
    /// An entry of the 256-color palette.
    Indexed(u8),
    /// A 24-bit color: red, green and blue.
    Rgb(u8, u8, u8),
}

/// The named colors in palette order.
const NAMED: [Color; 16] = [
    Color::Black,
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::White,
    Color::BrightBlack,
    Color::BrightRed,
    Color::BrightGreen,
    Color::BrightYellow,
    Color::BrightBlue,
    Color::BrightMagenta,
    Color::BrightCyan,
    Color::BrightWhite,
];

/// The resolved colors and weight of a cell.
///
/// New fields may be added in a minor release, so build a style from
/// [`Style::new`] (or `Default`) and the `with_*` setters rather than a
/// struct literal:
///
/// ```
/// use termite_render::{Color, Style};
///
/// let heading = Style::new().with_foreground(Color::BrightCyan).with_bold(true);
/// assert!(heading.bold && heading.background == Color::Default);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Style {
    /// The text color.
    pub foreground: Color,
    /// The background color.
    pub background: Color,
    /// Whether the text is bold.
    pub bold: bool,
}

impl Style {
    /// The terminal's default colors, not bold: the same as `Style::default()`.
    pub const fn new() -> Self {
        Self {
            foreground: Color::Default,
            background: Color::Default,
            bold: false,
        }
    }

    /// The same style with the text color `color`.
    #[must_use]
    pub const fn with_foreground(mut self, color: Color) -> Self {
        self.foreground = color;
        self
    }

    /// The same style with the background `color`.
    #[must_use]
    pub const fn with_background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    /// The same style, bold or not.
    #[must_use]
    pub const fn with_bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }
}

/// An underline style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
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
#[non_exhaustive]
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
///
/// New attributes may be added in a minor release, so build the value from
/// [`TextAttributes::NONE`] (or `Default`) and the `with_*` setters rather
/// than a struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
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
///
/// New attributes may be added in a minor release, so build the value from
/// [`TextAttributeOverrides::NONE`], [`TextAttributeOverrides::CLEAR`] or
/// `Default` and the `with_*` setters rather than a struct literal. Each
/// setter overrides its attribute; assign the public field to set `None`.
///
/// ```
/// use termite_render::{TextAttributeOverrides, TextAttributes, Underline};
///
/// let emphasis = TextAttributeOverrides::NONE.with_italic(true).with_underline(Underline::Single);
/// let applied = emphasis.apply(TextAttributes::NONE.with_dim(true));
/// assert!(applied.dim && applied.italic && applied.underline == Underline::Single);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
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

impl TextAttributes {
    /// No attribute set: the same as `TextAttributes::default()`.
    pub const NONE: Self = Self {
        dim: false,
        italic: false,
        overline: false,
        underline: Underline::None,
        underline_color: Color::Default,
        blink: Blink::None,
        reverse: false,
        hidden: false,
        strike: false,
    };

    /// The same attributes, dim or not.
    #[must_use]
    pub const fn with_dim(mut self, value: bool) -> Self {
        self.dim = value;
        self
    }

    /// The same attributes, italic or not.
    #[must_use]
    pub const fn with_italic(mut self, value: bool) -> Self {
        self.italic = value;
        self
    }

    /// The same attributes, with a line above the text or not.
    #[must_use]
    pub const fn with_overline(mut self, value: bool) -> Self {
        self.overline = value;
        self
    }

    /// The same attributes, with the underline style `value`.
    #[must_use]
    pub const fn with_underline(mut self, value: Underline) -> Self {
        self.underline = value;
        self
    }

    /// The same attributes, with the underline color `value`.
    #[must_use]
    pub const fn with_underline_color(mut self, value: Color) -> Self {
        self.underline_color = value;
        self
    }

    /// The same attributes, with the blink rate `value`.
    #[must_use]
    pub const fn with_blink(mut self, value: Blink) -> Self {
        self.blink = value;
        self
    }

    /// The same attributes, with swapped foreground and background or not.
    #[must_use]
    pub const fn with_reverse(mut self, value: bool) -> Self {
        self.reverse = value;
        self
    }

    /// The same attributes, invisible or not.
    #[must_use]
    pub const fn with_hidden(mut self, value: bool) -> Self {
        self.hidden = value;
        self
    }

    /// The same attributes, with a line through the text or not.
    #[must_use]
    pub const fn with_strike(mut self, value: bool) -> Self {
        self.strike = value;
        self
    }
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
    /// No override: every attribute inherits. The same as
    /// `TextAttributeOverrides::default()`.
    pub const NONE: Self = Self {
        dim: None,
        italic: None,
        overline: None,
        underline: None,
        underline_color: None,
        blink: None,
        reverse: None,
        hidden: None,
        strike: None,
    };

    /// The same overrides, dim or not.
    #[must_use]
    pub const fn with_dim(mut self, value: bool) -> Self {
        self.dim = Some(value);
        self
    }

    /// The same overrides, italic or not.
    #[must_use]
    pub const fn with_italic(mut self, value: bool) -> Self {
        self.italic = Some(value);
        self
    }

    /// The same overrides, with a line above the text or not.
    #[must_use]
    pub const fn with_overline(mut self, value: bool) -> Self {
        self.overline = Some(value);
        self
    }

    /// The same overrides, with the underline style `value`.
    #[must_use]
    pub const fn with_underline(mut self, value: Underline) -> Self {
        self.underline = Some(value);
        self
    }

    /// The same overrides, with the underline color `value`.
    #[must_use]
    pub const fn with_underline_color(mut self, value: Color) -> Self {
        self.underline_color = Some(value);
        self
    }

    /// The same overrides, with the blink rate `value`.
    #[must_use]
    pub const fn with_blink(mut self, value: Blink) -> Self {
        self.blink = Some(value);
        self
    }

    /// The same overrides, with swapped foreground and background or not.
    #[must_use]
    pub const fn with_reverse(mut self, value: bool) -> Self {
        self.reverse = Some(value);
        self
    }

    /// The same overrides, invisible or not.
    #[must_use]
    pub const fn with_hidden(mut self, value: bool) -> Self {
        self.hidden = Some(value);
        self
    }

    /// The same overrides, with a line through the text or not.
    #[must_use]
    pub const fn with_strike(mut self, value: bool) -> Self {
        self.strike = Some(value);
        self
    }

    /// Lay these overrides over `under`: each attribute these overrides leave
    /// `None` takes `under`'s value.
    #[must_use]
    pub fn over(self, under: TextAttributeOverrides) -> TextAttributeOverrides {
        Self {
            dim: self.dim.or(under.dim),
            italic: self.italic.or(under.italic),
            overline: self.overline.or(under.overline),
            underline: self.underline.or(under.underline),
            underline_color: self.underline_color.or(under.underline_color),
            blink: self.blink.or(under.blink),
            reverse: self.reverse.or(under.reverse),
            hidden: self.hidden.or(under.hidden),
            strike: self.strike.or(under.strike),
        }
    }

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
///
/// The fields are private so the cell can grow (attributes, hyperlinks)
/// without breaking callers; read it with [`Cell::symbol`], [`Cell::style`]
/// and [`Cell::width`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Empty for a continuation column of a wide glyph.
    pub(crate) symbol: String,
    /// The colors and weight.
    pub(crate) style: Style,
    /// Zero for a continuation. Otherwise the number of occupied columns.
    pub(crate) width: u16,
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

impl Cell {
    /// A cell drawing `symbol` over `width` columns in `style`. A width of
    /// zero with an empty symbol is the continuation column of a wide glyph.
    pub fn new(symbol: impl Into<String>, style: Style, width: u16) -> Self {
        Self {
            symbol: symbol.into(),
            style,
            width,
        }
    }

    /// The grapheme drawn in the cell; empty for a continuation column of a
    /// wide glyph.
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// The colors and weight.
    pub const fn style(&self) -> Style {
        self.style
    }

    /// The occupied columns: zero for a continuation, otherwise the glyph's
    /// width.
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// Draw `symbol` over `width` columns, keeping the style. The cell
    /// reuses its allocation.
    pub fn set_symbol(&mut self, symbol: &str, width: u16) {
        self.symbol.clear();
        self.symbol.push_str(symbol);
        self.width = width;
    }

    /// Replace the style.
    pub fn set_style(&mut self, style: Style) {
        self.style = style;
    }

    /// The style, to change in place.
    pub fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Color {
    /// The named color for ANSI palette entry `index` (0 to 15), or `None`
    /// for a larger index.
    pub const fn ansi(index: u8) -> Option<Self> {
        if index < 16 {
            Some(NAMED[index as usize])
        } else {
            None
        }
    }

    /// The ANSI palette entry (0 to 15) of a named color, or `None` for
    /// [`Color::Default`], [`Color::Indexed`] and [`Color::Rgb`].
    pub const fn ansi_index(self) -> Option<u8> {
        Some(match self {
            Self::Black => 0,
            Self::Red => 1,
            Self::Green => 2,
            Self::Yellow => 3,
            Self::Blue => 4,
            Self::Magenta => 5,
            Self::Cyan => 6,
            Self::White => 7,
            Self::BrightBlack => 8,
            Self::BrightRed => 9,
            Self::BrightGreen => 10,
            Self::BrightYellow => 11,
            Self::BrightBlue => 12,
            Self::BrightMagenta => 13,
            Self::BrightCyan => 14,
            Self::BrightWhite => 15,
            Self::Default | Self::Indexed(_) | Self::Rgb(..) => return None,
        })
    }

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
        if let Some(index) = self.ansi_index() {
            return Some(BASIC[usize::from(index)]);
        }
        Some(match self {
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
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_colors_round_trip_through_their_palette_index() {
        for index in 0..16 {
            let color = Color::ansi(index).expect("a named color");
            assert_eq!(color.ansi_index(), Some(index));
            assert_eq!(color.rgb(), Color::Indexed(index).rgb());
        }
        assert_eq!(Color::ansi(16), None);
        assert_eq!(Color::BrightWhite.rgb(), Some([255, 255, 255]));
        assert_eq!(Color::BrightCyan.rgb(), Some([0, 255, 255]));
        assert_eq!(Color::Default.ansi_index(), None);
    }

    #[test]
    fn builders_match_the_defaults() {
        assert_eq!(Style::new(), Style::default());
        assert_eq!(TextAttributes::NONE, TextAttributes::default());
        assert_eq!(
            TextAttributeOverrides::NONE,
            TextAttributeOverrides::default()
        );
        let cell = Cell::new("a", Style::new().with_bold(true), 1);
        assert_eq!(
            (cell.symbol(), cell.width(), cell.style().bold),
            ("a", 1, true)
        );
    }
}
