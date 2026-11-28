/// Border glyph families shared by decorations that draw along widget edges.
#[derive(Clone, Copy)]
pub(crate) enum LineKind {
    Ascii,
    Blank,
    Block,
    Dashed,
    Double,
    Heavy,
    HorizontalKey,
    Inner,
    Outer,
    Panel,
    Round,
    Solid,
    Tall,
    Thick,
    VerticalKey,
    Wide,
}

impl LineKind {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "ascii" => Self::Ascii,
            "blank" => Self::Blank,
            "block" => Self::Block,
            "dashed" => Self::Dashed,
            "double" => Self::Double,
            "heavy" => Self::Heavy,
            "hkey" => Self::HorizontalKey,
            "inner" => Self::Inner,
            "outer" => Self::Outer,
            "panel" => Self::Panel,
            "round" => Self::Round,
            "solid" => Self::Solid,
            "tall" => Self::Tall,
            "thick" => Self::Thick,
            "vkey" => Self::VerticalKey,
            "wide" | "tab" => Self::Wide,
            _ => return None,
        })
    }

    pub(crate) fn glyphs(self) -> EdgeGlyphs {
        let [
            top_left,
            top,
            top_right,
            left,
            right,
            bottom_left,
            bottom,
            bottom_right,
        ] = match self {
            Self::Ascii => ["+", "-", "+", "|", "|", "+", "-", "+"],
            Self::Blank => [" "; 8],
            Self::Block => ["▄", "▄", "▄", "█", "█", "▀", "▀", "▀"],
            Self::Dashed => ["┏", "╍", "┓", "╏", "╏", "┗", "╍", "┛"],
            Self::Double => ["╔", "═", "╗", "║", "║", "╚", "═", "╝"],
            Self::Heavy => ["┏", "━", "┓", "┃", "┃", "┗", "━", "┛"],
            Self::HorizontalKey => ["▔", "▔", "▔", " ", " ", "▁", "▁", "▁"],
            Self::Inner => ["▗", "▄", "▖", "▐", "▌", "▝", "▀", "▘"],
            Self::Outer => ["▛", "▀", "▜", "▌", "▐", "▙", "▄", "▟"],
            Self::Panel => ["▊", "█", "▎", "▊", "▎", "▊", "▁", "▎"],
            Self::Round => ["╭", "─", "╮", "│", "│", "╰", "─", "╯"],
            Self::Solid => ["┌", "─", "┐", "│", "│", "└", "─", "┘"],
            Self::Tall => ["▊", "▔", "▎", "▊", "▎", "▊", "▁", "▎"],
            Self::Thick => ["█", "▀", "█", "█", "█", "█", "▄", "█"],
            Self::VerticalKey => ["▏", " ", "▕", "▏", "▕", "▏", " ", "▕"],
            Self::Wide => ["▁", "▁", "▁", "▎", "▊", "▔", "▔", "▔"],
        };
        EdgeGlyphs {
            top_left,
            top,
            top_right,
            left,
            right,
            bottom_left,
            bottom,
            bottom_right,
        }
    }
}

pub(crate) struct EdgeGlyphs {
    pub(crate) top_left: &'static str,
    pub(crate) top: &'static str,
    pub(crate) top_right: &'static str,
    pub(crate) left: &'static str,
    pub(crate) right: &'static str,
    pub(crate) bottom_left: &'static str,
    pub(crate) bottom: &'static str,
    pub(crate) bottom_right: &'static str,
}
