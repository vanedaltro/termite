//! Widgets drawn per frame, and Termite's data widgets as immediate widgets.

use super::{Buffer, CellStyle, ImmediateWidget, Margin, StatefulImmediateWidget};
use crate::{
    AttributedRichText, AttributedStyle, AttributedTextSpan, BarChart, BigText, ChartPresentation,
    Heatmap, Histogram, LineGauge, PieChart, Rect, RichText, Sparkline, TextAttributeOverrides,
    TextSpan, TextStyle,
};

/// The line set a [`Block`] border is drawn with. The names and glyphs
/// match the stylesheet's `border` values of the same name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BorderType {
    /// `┌─┐` (stylesheet `solid`).
    #[default]
    Plain,
    /// `╭─╮` (stylesheet `round`).
    Rounded,
    /// `╔═╗` (stylesheet `double`).
    Double,
    /// `┏━┓` (stylesheet `heavy`).
    Thick,
}

impl BorderType {
    /// Corners top-left, top-right, bottom-left, bottom-right, then the
    /// horizontal and vertical lines.
    const fn glyphs(self) -> [&'static str; 6] {
        match self {
            Self::Plain => ["┌", "┐", "└", "┘", "─", "│"],
            Self::Rounded => ["╭", "╮", "╰", "╯", "─", "│"],
            Self::Double => ["╔", "╗", "╚", "╝", "═", "║"],
            Self::Thick => ["┏", "┓", "┗", "┛", "━", "┃"],
        }
    }
}

/// A frame around other widgets: an optional border with a title, inner
/// padding and a style for the whole area.
///
/// The border and title are drawn the way a retained node with the same
/// stylesheet `border` and border title draws them: the title sits one
/// column in from the corner with a space on each side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Block {
    border: Option<BorderType>,
    border_style: CellStyle,
    title: Option<AttributedRichText>,
    title_style: CellStyle,
    padding: Margin,
    style: CellStyle,
}

impl Block {
    /// A block with no border, padding or style.
    pub fn new() -> Self {
        Self::default()
    }

    /// A block with a plain border.
    pub fn bordered() -> Self {
        Self::new().border(BorderType::Plain)
    }

    /// Draw a border of this type.
    pub fn border(mut self, border: BorderType) -> Self {
        self.border = Some(border);
        self
    }

    /// Set the border's style.
    pub fn border_style(mut self, style: impl Into<CellStyle>) -> Self {
        self.border_style = style.into();
        self
    }

    /// A title in the top border. It needs a border to show.
    pub fn title(mut self, title: impl Into<AttributedRichText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A plain-text title.
    pub fn title_text(self, title: impl Into<String>) -> Self {
        self.title(RichText::plain(title))
    }

    /// The style of the title and the spaces around it.
    pub fn title_style(mut self, style: impl Into<CellStyle>) -> Self {
        self.title_style = style.into();
        self
    }

    /// Empty columns and rows inside the border.
    pub fn padding(mut self, horizontal: u16, vertical: u16) -> Self {
        self.padding = Margin::new(horizontal, vertical);
        self
    }

    /// A style patched over the whole area before anything is drawn.
    pub fn style(mut self, style: impl Into<CellStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// The area left for content inside the border and padding.
    pub fn inner(&self, area: Rect) -> Rect {
        let border = u16::from(self.border.is_some());
        area.inner(border, border)
            .inner(self.padding.horizontal, self.padding.vertical)
    }
}

impl ImmediateWidget for &Block {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area());
        if area.empty() {
            return;
        }
        buffer.set_style(area, self.style);
        let Some(border) = self.border else {
            return;
        };
        let [
            top_left,
            top_right,
            bottom_left,
            bottom_right,
            horizontal,
            vertical,
        ] = border.glyphs();
        let (left, top) = (area.x, area.y);
        let (right, bottom) = (area.right() - 1, area.bottom() - 1);
        for x in left..=right {
            buffer.set_string(x, top, horizontal, self.border_style);
            buffer.set_string(x, bottom, horizontal, self.border_style);
        }
        for y in top..=bottom {
            buffer.set_string(left, y, vertical, self.border_style);
            buffer.set_string(right, y, vertical, self.border_style);
        }
        if area.width >= 2 && area.height >= 2 {
            buffer.set_string(left, top, top_left, self.border_style);
            buffer.set_string(right, top, top_right, self.border_style);
            buffer.set_string(left, bottom, bottom_left, self.border_style);
            buffer.set_string(right, bottom, bottom_right, self.border_style);
        }
        if let Some(title) = &self.title
            && area.width > 2
        {
            let mut spans = vec![AttributedTextSpan::from(TextSpan::plain(" "))];
            spans.extend(title.clone().into_spans());
            spans.push(TextSpan::plain(" ").into());
            let line = AttributedRichText::new(spans);
            let slot = Rect::new(left + 1, top, area.width - 2, 1);
            let base = self
                .title_style
                .apply(self.border_style.apply(AttributedStyle::default()));
            buffer.set_attributed_text(
                slot,
                &line.with_flow(crate::TextAlign::Start, crate::TextOverflow::Clip),
                base,
            );
        }
    }
}

impl ImmediateWidget for Block {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        (&self).render(area, buffer);
    }
}

/// Wrapped rich text inside an optional [`Block`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paragraph {
    text: AttributedRichText,
    style: CellStyle,
    block: Option<Block>,
}

impl Paragraph {
    /// A paragraph of `text` with no style or block.
    pub fn new(text: impl Into<AttributedRichText>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// A paragraph of plain text.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(RichText::plain(text))
    }

    /// The style unstyled spans are drawn with.
    pub fn style(mut self, style: impl Into<CellStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Draw the paragraph inside `block`.
    pub fn block(mut self, block: Block) -> Self {
        self.block = Some(block);
        self
    }
}

impl ImmediateWidget for &Paragraph {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let inner = match &self.block {
            Some(block) => {
                block.render(area, buffer);
                block.inner(area)
            }
            None => area,
        };
        buffer.set_style(inner, self.style);
        let base = self.style.apply(AttributedStyle::default());
        buffer.set_attributed_text(inner, &self.text, base);
    }
}

impl ImmediateWidget for Paragraph {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        (&self).render(area, buffer);
    }
}

/// A one-row tab bar: each title padded by a space on both sides, with a
/// divider between titles and the selected title highlighted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs {
    titles: Vec<String>,
    selected: Option<usize>,
    style: CellStyle,
    highlight_style: CellStyle,
    divider: String,
}

impl Tabs {
    /// A tab bar of `titles` with none selected, a reversed highlight and `│` dividers.
    pub fn new<T: Into<String>>(titles: impl IntoIterator<Item = T>) -> Self {
        Self {
            titles: titles.into_iter().map(Into::into).collect(),
            selected: Some(0),
            style: CellStyle::new(),
            highlight_style: CellStyle::new().reversed(),
            divider: "│".into(),
        }
    }

    /// Highlight the tab at `index`, or none.
    pub fn select(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Set the style of the tab bar.
    pub fn style(mut self, style: impl Into<CellStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Set the selected tab's style.
    pub fn highlight_style(mut self, style: impl Into<CellStyle>) -> Self {
        self.highlight_style = style.into();
        self
    }

    /// Set the text between tabs.
    pub fn divider(mut self, divider: impl Into<String>) -> Self {
        self.divider = divider.into();
        self
    }

    /// The tab bar as one line of rich text.
    pub fn line(&self) -> AttributedRichText {
        let mut spans = Vec::new();
        for (index, title) in self.titles.iter().enumerate() {
            if index > 0 {
                spans.push(styled_span(self.divider.clone(), self.style));
            }
            let style = if Some(index) == self.selected {
                self.style.patch(self.highlight_style)
            } else {
                self.style
            };
            spans.push(styled_span(format!(" {title} "), style));
        }
        AttributedRichText::new(spans).with_flow(crate::TextAlign::Start, crate::TextOverflow::Clip)
    }
}

fn styled_span(text: String, style: CellStyle) -> AttributedTextSpan {
    AttributedTextSpan {
        span: TextSpan::plain(text).styled(style.text_style()),
        attributes: style.attributes,
    }
}

impl ImmediateWidget for &Tabs {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let row = Rect::new(area.x, area.y, area.width, area.height.min(1));
        buffer.set_attributed_text(row, &self.line(), AttributedStyle::default());
    }
}

impl ImmediateWidget for Tabs {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        (&self).render(area, buffer);
    }
}

/// The selection and scroll position of a [`List`], kept by the
/// application between frames.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListState {
    selected: Option<usize>,
    offset: usize,
}

impl ListState {
    /// Select the item at `selected`, or none.
    pub fn with_selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// The selected item's index, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Select the item at `selected`, or none.
    pub fn select(&mut self, selected: Option<usize>) {
        self.selected = selected;
    }

    /// The index of the first visible item.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Select the next item, wrapping to the first after the last.
    pub fn select_next(&mut self, len: usize) {
        self.selected = (len > 0).then(|| self.selected.map_or(0, |index| (index + 1) % len));
    }

    /// Select the previous item, wrapping to the last before the first.
    pub fn select_previous(&mut self, len: usize) {
        self.selected = (len > 0).then(|| {
            self.selected
                .map_or(len - 1, |index| (index + len - 1) % len)
        });
    }
}

/// A vertical list of rich-text items with a highlighted selection that
/// scrolls to stay visible.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct List {
    items: Vec<AttributedRichText>,
    style: CellStyle,
    highlight_style: CellStyle,
    highlight_symbol: String,
    block: Option<Block>,
}

impl List {
    /// A list of attributed items.
    pub fn new<T: Into<AttributedRichText>>(items: impl IntoIterator<Item = T>) -> Self {
        Self {
            items: items.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// A list of plain-text items.
    pub fn plain<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Self {
        Self::new(items.into_iter().map(|item| RichText::plain(item)))
    }

    /// The number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the list has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Set the style of the list.
    pub fn style(mut self, style: impl Into<CellStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// The style patched over the selected row.
    pub fn highlight_style(mut self, style: impl Into<CellStyle>) -> Self {
        self.highlight_style = style.into();
        self
    }

    /// Drawn before the selected item; other items are indented by its
    /// width.
    pub fn highlight_symbol(mut self, symbol: impl Into<String>) -> Self {
        self.highlight_symbol = symbol.into();
        self
    }

    /// Draw the list inside `block`.
    pub fn block(mut self, block: Block) -> Self {
        self.block = Some(block);
        self
    }
}

impl StatefulImmediateWidget for &List {
    type State = ListState;

    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut ListState) {
        let inner = match &self.block {
            Some(block) => {
                block.render(area, buffer);
                block.inner(area)
            }
            None => area,
        };
        buffer.set_style(inner, self.style);
        if self.items.is_empty() || inner.empty() {
            state.offset = 0;
            return;
        }
        if let Some(selected) = state.selected {
            state.selected = Some(selected.min(self.items.len() - 1));
        }
        let rows = usize::from(inner.height);
        state.offset = state.offset.min(self.items.len().saturating_sub(1));
        if let Some(selected) = state.selected {
            if selected < state.offset {
                state.offset = selected;
            } else if selected >= state.offset + rows {
                state.offset = selected + 1 - rows;
            }
        }
        let symbol_width = buffer_width(&self.highlight_symbol);
        let indent = " ".repeat(symbol_width);
        let base = self.style.apply(AttributedStyle::default());
        for (row, (index, item)) in inner
            .rows()
            .zip(self.items.iter().enumerate().skip(state.offset))
        {
            let selected = state.selected == Some(index);
            let style = if selected {
                buffer.set_style(row, self.highlight_style);
                self.highlight_style.apply(base)
            } else {
                base
            };
            let prefix = if selected {
                &self.highlight_symbol
            } else {
                &indent
            };
            let after = buffer.set_string(row.x, row.y, prefix, CellStyle::from(style));
            let text_area = Rect::new(
                after,
                row.y,
                row.width
                    .saturating_sub(u16::try_from(after - row.x).unwrap_or(u16::MAX)),
                1,
            );
            let line = item
                .clone()
                .with_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
            buffer.set_attributed_text(text_area, &line, style);
        }
    }
}

impl StatefulImmediateWidget for List {
    type State = ListState;

    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut ListState) {
        (&self).render(area, buffer, state);
    }
}

fn buffer_width(text: &str) -> usize {
    crate::text_width::rendered(text)
        .map(|(_, _, width)| width)
        .sum()
}

/// Clears its area to blank, default-styled cells, for example under a
/// popup.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clear;

impl ImmediateWidget for Clear {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        buffer.clear(area);
    }
}

/// Paint text produced by a retained widget's display function, as the
/// retained renderer paints it over an unstyled base.
fn paint_display(buffer: &mut Buffer, area: Rect, text: &AttributedRichText) {
    buffer.set_attributed_text(area, text, AttributedStyle::default());
}

impl ImmediateWidget for &RichText {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        buffer.set_rich_text(area, self, AttributedStyle::default());
    }
}

impl ImmediateWidget for &AttributedRichText {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, self);
    }
}

impl ImmediateWidget for &LineGauge {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, &self.display(area.width));
    }
}

impl ImmediateWidget for &Sparkline {
    /// The plot keeps its own columns and rows, clipped to the area.
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = Rect::new(
            area.x,
            area.y,
            area.width.min(self.columns),
            area.height.min(self.rows),
        );
        paint_display(buffer, area, &self.display(area.width, area.height));
    }
}

impl ImmediateWidget for &ChartPresentation {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, &self.display(area.width, area.height));
    }
}

impl ImmediateWidget for &BarChart {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, &self.display(area.width, area.height));
    }
}

impl ImmediateWidget for &Histogram {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, &self.display(area.width, area.height));
    }
}

impl ImmediateWidget for &Heatmap {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, &self.display(area.width, area.height));
    }
}

impl ImmediateWidget for &PieChart {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        paint_display(buffer, area, &self.display(area.width, area.height, false));
    }
}

impl ImmediateWidget for &BigText {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let text = self.display(
            area.width,
            area.height,
            TextStyle::default(),
            TextAttributeOverrides::default(),
        );
        paint_display(buffer, area, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;

    #[test]
    fn blocks_draw_borders_titles_and_report_their_inner_area() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 12, 4));
        let block = Block::new()
            .border(BorderType::Rounded)
            .title_text("Logs")
            .padding(1, 0);
        (&block).render(buffer.area(), &mut buffer);
        assert_eq!(
            buffer.lines(),
            [
                "╭ Logs ────╮",
                "│          │",
                "│          │",
                "╰──────────╯"
            ]
        );
        assert_eq!(block.inner(buffer.area()), Rect::new(2, 1, 8, 2));
        // A title longer than the border is clipped inside the corners.
        let mut small = Buffer::empty(Rect::new(0, 0, 6, 2));
        Block::bordered()
            .title_text("Overflowing")
            .render(small.area(), &mut small);
        assert_eq!(small.lines(), ["┌ Ove┐", "└────┘"]);
    }

    #[test]
    fn lists_scroll_to_keep_the_selection_visible() {
        let list = List::plain(["one", "two", "three", "four"])
            .highlight_symbol("> ")
            .highlight_style(CellStyle::new().fg(Color::BrightCyan));
        let mut state = ListState::default().with_selected(Some(3));
        let mut buffer = Buffer::empty(Rect::new(0, 0, 8, 2));
        (&list).render(buffer.area(), &mut buffer, &mut state);
        assert_eq!(buffer.lines(), ["  three ", "> four  "]);
        assert_eq!(state.offset(), 2);
        assert_eq!(
            buffer.cell(7, 1).unwrap().style().foreground,
            Color::BrightCyan
        );
        assert_eq!(
            buffer.cell(7, 0).unwrap().style().foreground,
            Color::Default
        );
        state.select_next(list.len());
        assert_eq!(state.selected(), Some(0));
        state.select_previous(list.len());
        assert_eq!(state.selected(), Some(3));
        state.select(Some(0));
        let mut buffer = Buffer::empty(Rect::new(0, 0, 8, 2));
        (&list).render(buffer.area(), &mut buffer, &mut state);
        assert_eq!(buffer.lines(), ["> one   ", "  two   "]);
        assert_eq!(state.offset(), 0);
    }

    #[test]
    fn tabs_highlight_the_selected_title_between_dividers() {
        let tabs = Tabs::new(["A", "Bee"]).select(Some(1));
        let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 1));
        (&tabs).render(buffer.area(), &mut buffer);
        assert_eq!(buffer.lines(), [" A │ Bee  "]);
        assert!(!buffer.text_attributes(1, 0).unwrap().reverse);
        assert!(buffer.text_attributes(5, 0).unwrap().reverse);
    }
}
