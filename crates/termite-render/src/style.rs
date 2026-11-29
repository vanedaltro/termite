use alloc::string::String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Color {
    #[default]
    Default,
    White,
    Cyan,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub bold: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Blink {
    #[default]
    None,
    Slow,
    Rapid,
}

/// Resolved attributes for a complete terminal glyph. Bold remains in `Style`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextAttributes {
    pub dim: bool,
    pub italic: bool,
    pub overline: bool,
    pub underline: Underline,
    pub underline_color: Color,
    pub blink: Blink,
    pub reverse: bool,
    pub hidden: bool,
    pub strike: bool,
}

/// Colors, bold, and additional attributes for logical cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AttributedStyle {
    pub style: Style,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Empty for a continuation column of a wide glyph.
    pub symbol: String,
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
