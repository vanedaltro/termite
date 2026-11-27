use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{Error, Key, Node, Size, view::Kind};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    size: Size,
    cells: Vec<Cell>,
}

impl Frame {
    pub fn size(&self) -> Size {
        self.size
    }

    /// Encode the frame in the little-endian Termite ABI 1 snapshot format.
    pub fn snapshot_bytes(&self) -> Vec<u8> {
        let mut output = Vec::with_capacity(4 + self.cells.len() * 16);
        output.extend(self.size.columns.to_le_bytes());
        output.extend(self.size.rows.to_le_bytes());
        for cell in &self.cells {
            output.extend(cell.width.to_le_bytes());
            output.extend(encode_color(cell.style.foreground).to_le_bytes());
            output.extend(encode_color(cell.style.background).to_le_bytes());
            output.push(u8::from(cell.style.bold));
            output.extend((cell.symbol.len() as u32).to_le_bytes());
            output.extend(cell.symbol.as_bytes());
        }
        output
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn cell(&self, column: u16, row: u16) -> Option<&Cell> {
        if column >= self.size.columns || row >= self.size.rows {
            return None;
        }
        self.cells.get(self.index(column, row))
    }

    fn index(&self, column: u16, row: u16) -> usize {
        usize::from(row) * usize::from(self.size.columns) + usize::from(column)
    }

    fn write_text(&mut self, area: Area, text: &str, style: Style) {
        let mut column = area.x;
        let end = area.x + area.width;
        for grapheme in text.graphemes(true) {
            if grapheme.contains(['\r', '\n']) {
                break;
            }
            let symbol = if grapheme.chars().any(char::is_control) {
                "�"
            } else {
                grapheme
            };
            let Ok(width) = u16::try_from(symbol.width()) else {
                break;
            };
            if width == 0 {
                continue;
            }
            if width > end - column {
                break;
            }
            let start = self.index(column, area.y);
            self.cells[start] = Cell {
                symbol: symbol.into(),
                style,
                width,
            };
            for cell in &mut self.cells[start + 1..start + usize::from(width)] {
                *cell = Cell {
                    symbol: String::new(),
                    style,
                    width: 0,
                };
            }
            column += width;
        }
    }
}

#[derive(Clone, Copy)]
struct Area {
    x: u16,
    y: u16,
    width: u16,
    height: u16,
}

pub(crate) fn draw(
    size: Size,
    theme: Theme,
    root: Option<&Node>,
    focus: Option<Key>,
) -> Result<Frame, Error> {
    let mut frame = Frame {
        size,
        cells: vec![Cell::default(); size.cell_count()?],
    };
    if let Some(root) = root {
        let area = Area {
            x: 0,
            y: 0,
            width: size.columns,
            height: size.rows,
        };
        paint(root, area, theme, focus, &mut frame);
    }
    Ok(frame)
}

fn paint(node: &Node, area: Area, theme: Theme, focus: Option<Key>, frame: &mut Frame) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    match &node.kind {
        Kind::Row(children) if !children.is_empty() => {
            let child_count = children.len();
            let width = usize::from(area.width);
            let mut x = area.x;
            for (index, child) in children.iter().take(width).enumerate() {
                let width = width / child_count + usize::from(index < width % child_count);
                let width = width as u16;
                paint(child, Area { x, width, ..area }, theme, focus, frame);
                x += width;
            }
        }
        Kind::Column(children) => {
            let mut y = area.y;
            let end = area.y + area.height;
            for child in children {
                if y == end {
                    break;
                }
                let height = child.desired_rows().min(end - y);
                paint(child, Area { y, height, ..area }, theme, focus, frame);
                y += height;
            }
        }
        Kind::Label(text) => frame.write_text(area, text, node.style.unwrap_or(theme.text)),
        Kind::Button { text, enabled, .. } => {
            let style = if !enabled {
                theme.disabled_button
            } else if Some(node.key) == focus {
                theme.focused_button
            } else {
                node.style.unwrap_or(theme.button)
            };
            frame.write_text(area, text, style);
        }
        Kind::Row(_) => {}
    }
}

fn encode_color(color: Color) -> u32 {
    match color {
        Color::Default => 0,
        Color::White => 1,
        Color::Cyan => 2,
        Color::Indexed(index) => 0x100 | u32::from(index),
        Color::Rgb(red, green, blue) => u32::from_be_bytes([1, red, green, blue]),
    }
}
