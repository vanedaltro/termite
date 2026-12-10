//! Mounted widget models and typed, session-owned interaction outcomes.

use std::num::NonZeroU16;

use serde::Serialize;

use crate::{
    Calendar, CalendarDate, Chart, MarkdownView, Table, TablePosition, calendar::CALENDAR_COLUMNS,
};

pub(crate) const EDITOR_SELECTION: TextStyle = TextStyle {
    foreground: None,
    background: Some(crate::Color::Indexed(4)),
    bold: Some(true),
};

use crate::{
    AttributedRichText, AttributedTextSpan, Choice, EditEvent, Editor, Error, InteractionInput,
    Invalidation, Key, KeyPhase, KeySymbol, LogScroll, LogView, LogWidth, Node, PointerButton,
    PointerKind, Rect, RenderedFrame, RichText, Session, Size, TextSpan, TextStyle, TextTarget,
    Tree, TreeEntry, ViewError, WriteLogOptions,
    editor::{EditorCaret, EditorLayout, ScrollAnchor},
    log_view::LogWrite,
    view::Kind,
};

pub(crate) struct ScrollMovement {
    pub before: (usize, usize),
    pub after: (usize, usize),
}

impl ScrollMovement {
    pub(crate) fn outcome(&self) -> WidgetOutcome {
        WidgetOutcome::Scrolled {
            x: u16::try_from(self.after.0).unwrap_or(u16::MAX),
            y: u16::try_from(self.after.1).unwrap_or(u16::MAX),
        }
    }
}

/// A multi-line [`Editor`] with its visible height and scroll offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorWidget {
    /// The edited text, caret and selection.
    pub editor: Editor,
    /// The visible height in rows; at least 1.
    pub rows: u16,
    /// The horizontal scroll offset in cells.
    pub scroll_x: u16,
    /// The vertical scroll offset in rows.
    pub scroll_y: u16,
}

impl EditorWidget {
    /// Wrap `editor` in a widget `rows` tall (at least 1), scrolled so the caret is visible.
    pub fn new(editor: Editor, rows: u16) -> Self {
        let rows = rows.max(1);
        let (_, row, _) = editor.caret_cells();
        let scroll_y = row.saturating_sub(rows - 1);
        Self {
            editor,
            rows,
            scroll_x: 0,
            scroll_y,
        }
    }

    /// Display an unwrapped editor and the scroll offset it was painted at.
    pub(crate) fn display(
        &self,
        caret: EditorCaret,
        bounds: Rect,
        parts: Option<&crate::parts::WidgetParts>,
        syntax: Option<crate::syntax_profile::SyntaxPaint>,
    ) -> (AttributedRichText, (u16, u16)) {
        let rows = bounds.height.min(self.rows);
        let composed = self.editor.with_preedit();
        let editor = composed.as_ref().unwrap_or(&self.editor);
        let scroll = self.scroll_for(editor, bounds.width, rows);
        let text = editor.display_for_widget(
            EDITOR_SELECTION,
            parts,
            scroll,
            bounds.width,
            rows,
            caret,
            syntax,
        );
        (text, scroll)
    }

    fn reveal_caret(&mut self, columns: u16, rows: u16) {
        self.editor.scroll_anchor = ScrollAnchor::Caret;
        (self.scroll_x, self.scroll_y) = self.unwrapped_scroll(columns, rows.min(self.rows));
    }

    pub(crate) fn wrapped_scroll(&self, layout: &EditorLayout, rows: u16) -> u16 {
        self.wrapped_scroll_at(layout, self.editor.cursor(), rows)
    }

    /// The wrapped scroll that keeps `cursor` of a layout visible.
    pub(crate) fn wrapped_scroll_at(&self, layout: &EditorLayout, cursor: usize, rows: u16) -> u16 {
        if self.editor.scroll_anchor != ScrollAnchor::Manual {
            reveal_axis(layout.caret_row(cursor), self.scroll_y, rows)
        } else {
            self.scroll_y.min(layout.row_count().saturating_sub(rows))
        }
    }

    pub(crate) fn unwrapped_scroll(&self, columns: u16, rows: u16) -> (u16, u16) {
        self.scroll_for(&self.editor, columns, rows)
    }

    /// The unwrapped scroll for `editor`, this widget's editor or its
    /// composition paint copy.
    pub(crate) fn scroll_for(&self, editor: &Editor, columns: u16, rows: u16) -> (u16, u16) {
        let (mut x, mut y) = (self.scroll_x, self.scroll_y);
        if editor.scroll_anchor == ScrollAnchor::Caret {
            let (column, row, width) = editor.caret_cells_in(columns);
            let first = column.saturating_sub(columns.saturating_sub(width));
            x = x.clamp(first, column);
            y = reveal_axis(row, y, rows);
        }
        if (x, y) != (0, 0) {
            let (max_x, max_y) = editor.scroll_limits(columns, rows);
            x = x.min(max_x);
            y = y.min(max_y);
        }
        (x, y)
    }

    fn scroll_wheel(
        &mut self,
        x: i8,
        y: i8,
        bounds: Rect,
        wrapped: Option<WrappedEditor>,
    ) -> ScrollMovement {
        let ((before_x, before_y), (max_x, max_y)) = if let Some(viewport) = wrapped {
            let layout = EditorLayout::new(&self.editor, bounds.width);
            let max_y = layout.row_count().saturating_sub(viewport.rows);
            ((0, viewport.scroll), (0, max_y))
        } else {
            (
                (self.scroll_x, self.scroll_y),
                self.editor.scroll_limits(bounds.width, bounds.height),
            )
        };
        let next_x = before_x.saturating_add_signed(i16::from(x)).min(max_x);
        let next_y = before_y.saturating_add_signed(i16::from(y)).min(max_y);
        if (next_x, next_y) != (before_x, before_y) {
            self.scroll_x = next_x;
            self.scroll_y = next_y;
            self.editor.scroll_anchor = ScrollAnchor::Manual;
        }
        ScrollMovement {
            before: (usize::from(before_x), usize::from(before_y)),
            after: (usize::from(next_x), usize::from(next_y)),
        }
    }

    fn wrapped_input(
        &mut self,
        input: &InteractionInput,
        bounds: Rect,
        viewport: WrappedEditor,
    ) -> Option<WidgetOutcome> {
        if matches!(input, InteractionInput::Key { key: KeySymbol::Tab, modifiers, .. } if modifiers.shift)
        {
            return None;
        }
        let layout = EditorLayout::new(&self.editor, bounds.width);
        let event = match input {
            InteractionInput::Key {
                key:
                    key @ (KeySymbol::Up
                    | KeySymbol::Down
                    | KeySymbol::Home
                    | KeySymbol::End
                    | KeySymbol::PageUp
                    | KeySymbol::PageDown),
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if !modifiers.control
                && !modifiers.super_key
                && !modifiers.alt
                && !modifiers.meta
                && !modifiers.hyper =>
            {
                layout.move_cursor(&mut self.editor, key, modifiers.shift, viewport.rows);
                EditEvent::Selection
            }
            _ => self.editor.handle_input(input),
        };
        if event == EditEvent::Ignored {
            return None;
        }
        if matches!(
            event,
            EditEvent::Selection | EditEvent::Changed | EditEvent::Cut(_)
        ) {
            self.editor.scroll_anchor = ScrollAnchor::Caret;
            self.scroll_x = 0;
            self.scroll_y = self.wrapped_scroll(
                &EditorLayout::new(&self.editor, bounds.width),
                viewport.rows,
            );
        }
        Some(WidgetOutcome::Edit { event })
    }

    fn select_pointer(
        &mut self,
        geometry: crate::Geometry,
        wrapped: Option<WrappedEditor>,
        cell: (i32, i32),
        extend: bool,
    ) -> bool {
        let bounds = geometry.bounds;
        let rows = bounds.height.min(self.rows);
        let clip = geometry.clip.intersection(Rect {
            height: rows,
            ..bounds
        });
        if clip.empty() {
            return false;
        }
        let (column, row) = cell;
        let pan = |value, first, end, previous: u16, max| {
            let delta = i16::from(value >= end) - i16::from(value < first);
            previous.saturating_add_signed(delta).min(max)
        };
        let x = (column.clamp(clip.x, clip.right() - 1) - bounds.x) as usize;
        let y = (row.clamp(clip.y, clip.bottom() - 1) - bounds.y) as usize;
        let previous_scroll = (self.scroll_x, self.scroll_y);
        let position = if let Some(viewport) = wrapped {
            let layout = EditorLayout::new(&self.editor, bounds.width);
            self.scroll_x = 0;
            self.scroll_y = pan(
                row,
                clip.y,
                clip.bottom(),
                viewport.scroll,
                layout.row_count().saturating_sub(rows),
            );
            layout
                .hit(&self.editor, y + usize::from(self.scroll_y), x)
                .unwrap_or_else(|| self.editor.value().len())
        } else {
            let (max_x, max_y) = self.editor.scroll_limits(bounds.width, rows);
            self.scroll_x = pan(column, clip.x, clip.right(), self.scroll_x, max_x);
            self.scroll_y = pan(row, clip.y, clip.bottom(), self.scroll_y, max_y);
            self.editor.hit_unwrapped_in(
                y + usize::from(self.scroll_y),
                x + usize::from(self.scroll_x),
                bounds.width,
            )
        };
        let previous = (self.editor.cursor(), self.editor.selection());
        self.editor.move_to(position, extend);
        self.editor.scroll_anchor = ScrollAnchor::Manual;
        previous != (self.editor.cursor(), self.editor.selection())
            || previous_scroll != (self.scroll_x, self.scroll_y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WrappedEditor {
    pub scroll: u16,
    pub rows: u16,
}

fn reveal_axis(caret: u16, offset: u16, extent: u16) -> u16 {
    offset
        .min(caret)
        .max(caret.saturating_sub(extent.saturating_sub(1)))
}

/// A stateful built-in widget that a [`Node`](crate::Node) can mount.
///
/// The runtime keeps a mounted widget's state across views, handles its input
/// and reports changes as [`WidgetEvent`]s from [`Session::poll_widget`].
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Widget {
    /// A multi-line text editor.
    Editor(Box<EditorWidget>),
    /// A list, options list, radio group, check list or select.
    Choice(Choice),
    /// A tree of expandable items.
    Tree(Box<Tree>),
    /// A table with a cursor and selection.
    Table(Box<Table>),
    /// A month calendar.
    Calendar(Calendar),
    /// A line or scatter chart.
    Chart(Box<Chart>),
    /// An opt-in interactive chart presentation (ABI 1.133).
    InteractiveChart(Box<crate::InteractiveChart>),
    /// A scrollable Markdown document.
    Markdown(Box<MarkdownView>),
    /// A scrollable, append-only log.
    Log {
        /// The log's entries and scroll state.
        view: Box<LogView>,
        /// The visible height in rows; at least 1.
        rows: u16,
    },
}

impl Widget {
    /// A multi-line editor `rows` tall. See [`EditorWidget::new`].
    ///
    /// ```
    /// use termite::{EditMode, Editor, Node, Widget};
    ///
    /// let node = Node::widget(1, Widget::editor(Editor::new(EditMode::Document, "fn main() {}\n"), 5));
    /// # let _ = node;
    /// ```
    pub fn editor(editor: Editor, rows: u16) -> Self {
        Self::Editor(Box::new(EditorWidget::new(editor, rows)))
    }

    /// A tree widget.
    ///
    /// ```
    /// use termite::{Node, Tree, TreeChildren, TreeEntry, Widget};
    ///
    /// let entry = TreeEntry { key: 2, label: "README.md".into(), children: TreeChildren::Leaf };
    /// let node = Node::widget(1, Widget::tree(Tree::new(vec![entry], 4)));
    /// # let _ = node;
    /// ```
    pub fn tree(tree: Tree) -> Self {
        Self::Tree(Box::new(tree))
    }

    /// A table widget.
    ///
    /// ```
    /// use termite::{Node, Table, TableColumn, TableOptions, TableRow, Widget};
    ///
    /// let columns = vec![TableColumn { key: 1, header: "Name".into(), width: 8, footer: None }];
    /// let rows = vec![TableRow::new(1, [(1, "Ada".to_string())])];
    /// let node = Node::widget(1, Widget::table(Table::new(columns, rows, TableOptions::default())));
    /// # let _ = node;
    /// ```
    pub fn table(table: Table) -> Self {
        Self::Table(Box::new(table))
    }

    /// A Markdown document widget.
    ///
    /// ```
    /// use termite::{MarkdownDocument, MarkdownView, Node, Widget};
    ///
    /// let document = MarkdownDocument::parse("# Notes\n\nSome *text*.");
    /// let node = Node::widget(1, Widget::markdown(MarkdownView::new(document, 6)));
    /// # let _ = node;
    /// ```
    pub fn markdown(view: MarkdownView) -> Self {
        Self::Markdown(Box::new(view))
    }

    /// A line or scatter chart widget.
    ///
    /// ```
    /// use termite::{Chart, ChartRange, Node, Widget};
    ///
    /// let chart = Chart {
    ///     x: ChartRange { min: 0, max: 10 },
    ///     y: ChartRange { min: 0, max: 10 },
    ///     rows: 6,
    ///     legend: false,
    ///     x_label: None,
    ///     y_label: None,
    ///     series: Vec::new(),
    /// };
    /// let node = Node::widget(1, Widget::chart(chart));
    /// # let _ = node;
    /// ```
    pub fn chart(chart: Chart) -> Self {
        Self::Chart(Box::new(chart))
    }

    /// A chart presentation with a crosshair, tooltip, zoom and pan.
    ///
    /// ```
    /// use termite::{ChartAxis, ChartInteraction, ChartPresentation, Node, Widget};
    ///
    /// let chart = ChartPresentation::new(8, ChartAxis::new(0.0, 10.0), ChartAxis::new(0.0, 1.0));
    /// let node = Node::widget(1, Widget::interactive_chart(chart, ChartInteraction::new()));
    /// # let _ = node;
    /// ```
    pub fn interactive_chart(
        chart: crate::ChartPresentation,
        interaction: crate::ChartInteraction,
    ) -> Self {
        Self::InteractiveChart(Box::new(crate::InteractiveChart::new(chart, interaction)))
    }

    /// A log widget `rows` tall (at least 1).
    ///
    /// ```
    /// use termite::{LogView, Node, Widget};
    ///
    /// let mut log = LogView::new(1000, true);
    /// log.append_plain("listening on :8080");
    /// let node = Node::widget(1, Widget::log(log, 10));
    /// # let _ = node;
    /// ```
    pub fn log(view: LogView, rows: u16) -> Self {
        Self::Log {
            view: Box::new(view),
            rows: rows.max(1),
        }
    }

    pub(crate) fn rows(&self) -> u16 {
        match self {
            Self::Editor(widget) => widget.rows,
            Self::Choice(widget) => widget.rows(),
            Self::Tree(tree) => tree.rows,
            Self::Table(table) => table.height(),
            Self::Calendar(calendar) => calendar.rows(),
            Self::Chart(chart) => chart.rows,
            Self::InteractiveChart(chart) => chart.rows(),
            Self::Markdown(view) => view.rows(),
            Self::Log { rows, .. } => *rows,
        }
    }

    pub(crate) fn intrinsic_columns(&self) -> u16 {
        match self {
            Self::Choice(widget) => widget.intrinsic_columns(),
            Self::Tree(tree) => tree.intrinsic_columns(),
            Self::Table(table) => table.intrinsic_columns(),
            Self::Calendar(_) => CALENDAR_COLUMNS,
            Self::Markdown(view) => view.intrinsic_columns(),
            Self::Log { view, .. } => view.intrinsic_columns(),
            Self::Editor(_) | Self::Chart(_) | Self::InteractiveChart(_) => 0,
        }
    }

    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::Editor(_) => true,
            Self::Log { .. } => true,
            Self::Choice(widget) => widget.valid(),
            Self::Tree(tree) => tree.rows > 0 && tree.valid(),
            Self::Table(table) => table.valid(),
            Self::Calendar(_) => true,
            Self::Chart(chart) => chart.valid(),
            Self::InteractiveChart(chart) => chart.valid(),
            Self::Markdown(_) => true,
        }
    }

    pub(crate) fn focusable(&self) -> bool {
        match self {
            Self::Choice(widget) => widget.enabled(),
            Self::Tree(tree) => tree.cursor().is_some(),
            Self::Table(table) => table.focusable(),
            _ => self.supports_focus(),
        }
    }

    pub(crate) fn supports_focus(&self) -> bool {
        matches!(
            self,
            Self::Editor(_)
                | Self::Choice(_)
                | Self::Tree(_)
                | Self::Table(_)
                | Self::Calendar(_)
                | Self::InteractiveChart(_)
                | Self::Markdown(_)
        )
    }

    pub(crate) fn accepts_text(&self) -> bool {
        matches!(self, Self::Editor(_))
    }

    pub(crate) fn retain(&mut self, old: &Self) {
        match (self, old) {
            (Self::Editor(new), Self::Editor(old)) => {
                new.editor.retain_state(&old.editor);
                if new.editor.mode() == old.editor.mode() {
                    new.scroll_x = old.scroll_x;
                    new.scroll_y = old.scroll_y;
                }
            }
            (Self::Choice(new), Self::Choice(old)) => new.retain(old),
            (Self::Tree(new), Self::Tree(old)) => new.retain(old),
            (Self::Table(new), Self::Table(old)) => new.retain(old),
            (Self::Calendar(new), Self::Calendar(old)) => new.retain(old),
            (Self::InteractiveChart(new), Self::InteractiveChart(old)) => new.retain(old),
            (Self::Markdown(new), Self::Markdown(old)) => new.retain(old),
            (Self::Log { view: new, .. }, Self::Log { view: old, .. }) => new.retain(old),
            _ => {}
        }
    }

    pub(crate) fn display(
        &self,
        caret: EditorCaret,
        bounds: Rect,
    ) -> (RichText, Option<(u16, u16)>) {
        let focused = caret.focused;
        let text = match self {
            Self::Editor(widget) => {
                let (text, scroll) = widget.display(caret, bounds, None, None);
                return (text.into_text(), Some(scroll));
            }
            Self::Choice(widget) => widget.display(focused, bounds.height, bounds.width),
            Self::Tree(tree) => tree.display(focused, bounds.height),
            Self::Table(table) => table.display(focused, bounds, None, None).into_text(),
            Self::Calendar(calendar) => calendar.display(focused),
            Self::Chart(chart) => chart.display(bounds.width, bounds.height),
            Self::InteractiveChart(chart) => chart
                .display(bounds.width, bounds.height, focused, None)
                .into_text(),
            Self::Markdown(view) => view.display(focused, view.scroll()).into_text(),
            Self::Log { view, rows } => view.display((*rows).min(bounds.height)),
        };
        (text, None)
    }

    fn wheel(
        &mut self,
        x: i8,
        y: i8,
        bounds: Rect,
        wrapped: Option<WrappedEditor>,
        markdown: Option<crate::markdown::MarkdownViewport>,
    ) -> Option<ScrollMovement> {
        Some(match self {
            Self::Editor(editor) => editor.scroll_wheel(x, y, bounds, wrapped),
            Self::Choice(choice) => choice.wheel(y, bounds.height)?,
            Self::Tree(tree) => tree.wheel(y, bounds.height),
            Self::Table(table) => table.wheel(x, y, bounds),
            Self::Markdown(view) => view.wheel(y, markdown?),
            Self::Log { view, rows } => {
                view.scroll_wheel(x, y, bounds.width, (*rows).min(bounds.height))
            }
            _ => return None,
        })
    }

    fn input(
        &mut self,
        input: &InteractionInput,
        bounds: Rect,
        ticket: u64,
        now: std::time::Duration,
    ) -> Option<WidgetOutcome> {
        match self {
            Self::Editor(widget) => {
                if matches!(input, InteractionInput::Key { key: KeySymbol::Tab, modifiers, .. } if modifiers.shift)
                {
                    return None;
                }
                match widget.editor.handle_input(input) {
                    EditEvent::Ignored => None,
                    event => {
                        widget.reveal_caret(bounds.width, bounds.height);
                        Some(WidgetOutcome::Edit { event })
                    }
                }
            }
            Self::Calendar(calendar) => {
                let (date, activated) = match input {
                    InteractionInput::Key { key, modifiers, .. }
                        if *modifiers == crate::Modifiers::default() =>
                    {
                        calendar.key(key)?
                    }
                    InteractionInput::Pointer {
                        column,
                        row,
                        pointer: PointerKind::Down(PointerButton::Left),
                        ..
                    } => {
                        let x = u16::try_from(i32::from(*column) - bounds.x).ok()?;
                        let y = u16::try_from(i32::from(*row) - bounds.y).ok()?;
                        (calendar.click(x, y)?, false)
                    }
                    _ => return None,
                };
                Some(WidgetOutcome::DateSelected { date, activated })
            }
            Self::Markdown(_) => None,
            Self::Chart(_) | Self::InteractiveChart(_) => None,
            Self::Table(table) => match input {
                InteractionInput::Key { key, modifiers, .. }
                    if *modifiers == crate::Modifiers::default() =>
                {
                    table.key(key, bounds)
                }
                InteractionInput::Pointer {
                    column,
                    row,
                    pointer: PointerKind::Down(PointerButton::Left),
                    ..
                } => {
                    let x = u16::try_from(i32::from(*column) - bounds.x).ok()?;
                    let y = u16::try_from(i32::from(*row) - bounds.y).ok()?;
                    table.click(x, y, bounds)
                }
                _ => None,
            },
            Self::Tree(tree) => match input {
                InteractionInput::Key { key, modifiers, .. } => {
                    tree.key(key, *modifiers, ticket, bounds.height)
                }
                InteractionInput::Pointer {
                    row,
                    pointer: PointerKind::Down(PointerButton::Left),
                    ..
                } => tree.click(
                    u16::try_from(i32::from(*row) - bounds.y).ok()?,
                    bounds.height,
                ),
                _ => None,
            },
            Self::Log { .. } => None,
            Self::Choice(widget) => {
                let hit_row = match input {
                    InteractionInput::Pointer { row, .. } => {
                        u16::try_from(i32::from(*row) - bounds.y).ok()
                    }
                    _ => None,
                };
                widget.input(input, hit_row, bounds.height, now)
            }
        }
    }
}

/// What a mounted widget reported after an input or an API call.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum WidgetOutcome {
    /// An editor or field changed its text, caret or selection.
    Edit {
        /// What the edit did.
        event: EditEvent,
    },
    /// A field ran its validation.
    FieldValidation {
        /// What started the validation.
        trigger: crate::ValidationTrigger,
        /// Whether every rule passed.
        valid: bool,
        /// The rules that failed.
        failures: Vec<crate::ValidationFailure>,
    },
    /// The widget scrolled.
    Scrolled {
        /// The new horizontal offset in cells.
        x: u16,
        /// The new vertical offset in rows.
        y: u16,
    },
    /// A deferred log write failed.
    LogWriteFailed {
        /// The error message.
        message: String,
    },
    /// A choice's cursor moved.
    Cursor {
        /// The item under the cursor, or `None` when the choice has no enabled items.
        item: Option<Key>,
    },
    /// A choice changed its selection.
    Chosen {
        /// The item that was chosen or toggled.
        item: Key,
        /// Every selected item after the change.
        selected: Vec<Key>,
    },
    /// A clearable select committed its clear row and now has no value.
    SelectCleared {},
    /// An item was activated, by Enter or a click on a list, options list or tree.
    Activated {
        /// The activated item.
        item: Key,
    },
    /// Keyboard focus moved to a link or other text target in a Markdown view.
    TextFocused {
        /// The focused target.
        target: TextTarget,
    },
    /// A Markdown view jumped to a heading.
    MarkdownHeading {
        /// The heading's index in the document.
        heading: usize,
        /// The resulting vertical scroll offset in rows.
        scroll: u16,
    },
    /// A link or other text target was activated.
    TextActivated {
        /// The activated target.
        target: TextTarget,
    },
    /// A pane container switched its active pane.
    PaneChanged {
        /// The active pane's key, or `None` when no pane is active.
        pane: Option<Key>,
    },
    /// A split's panes were resized, collapsed or expanded. `sizes` are the
    /// pane sizes in cells along the split axis.
    SplitResized {
        /// The size of each pane in cells along the split axis.
        sizes: Vec<u16>,
        /// Whether each pane is collapsed.
        collapsed: Vec<bool>,
    },
    /// A calendar moved its selected date.
    DateSelected {
        /// The selected date.
        date: CalendarDate,
        /// `true` when Enter confirmed the date.
        activated: bool,
    },
    /// An input for a scene-protocol custom widget, whose application
    /// handles it and redraws the widget (ABI 1.138).
    CustomEvent {
        /// The input event for the application to handle.
        event: crate::widget_api::CustomEvent,
    },
    /// A message a Rust custom widget emitted while handling an input.
    CustomMessage {
        /// The message the widget emitted.
        message: String,
    },
    /// An interactive chart's crosshair moved to a data point, or was
    /// cleared with `null` (ABI 1.133).
    ChartCursor {
        /// The point under the crosshair, or `None` when cleared.
        cursor: Option<crate::ChartCursor>,
    },
    /// An interactive chart's view changed by zoom or pan (ABI 1.133).
    ChartView {
        /// The visible data ranges.
        view: crate::ChartView,
        /// Whether the view is zoomed in from the full data range.
        zoomed: bool,
    },
    /// A table moved its cursor or selection.
    TableSelected {
        /// The selected cell or row.
        position: TablePosition,
        /// `true` when Enter, or a click on the cell already under the cursor when the table activates on such clicks, activated the selection.
        activated: bool,
    },
    /// A table's row label was clicked.
    TableRowLabelSelected {
        /// The row's key.
        row: Key,
    },
    /// A table's column header was clicked.
    TableHeaderSelected {
        /// The column's key.
        column: Key,
        /// The column's index among the table's columns.
        index: usize,
        /// The column's header text.
        label: String,
    },
    /// A tree item was expanded or collapsed.
    TreeExpanded {
        /// The item.
        item: Key,
        /// Whether the item is now expanded.
        expanded: bool,
    },
    /// A tree expanded a directory item whose children have not been read.
    ///
    /// The application reads `path` and answers with the same `ticket`.
    DirectoryRequested {
        /// The directory item.
        item: Key,
        /// The directory to read.
        path: String,
        /// The ticket that identifies this request.
        ticket: u64,
    },
    /// A captured write delivered to an output subscriber.
    Output {
        /// Which stream was written.
        stream: crate::OutputStream,
        /// The captured text.
        text: String,
    },
}

/// An outcome from a mounted widget, delivered by [`Session::poll_widget`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetEvent {
    /// The widget's component key.
    pub key: Key,
    /// The mount generation of the component that reported it, so an event from an earlier mount of the same key can be told apart.
    pub generation: u64,
    /// What happened.
    pub outcome: WidgetOutcome,
}

fn frame_log_width(frame: &RenderedFrame, key: Key) -> Option<NonZeroU16> {
    frame
        .widget_geometry(key)
        .and_then(|geometry| NonZeroU16::new(geometry.bounds.width))
}

fn allocated_log_rows(frame: &RenderedFrame, key: Key, rows: u16) -> u16 {
    frame
        .content_geometry(key)
        .map_or(rows, |geometry| rows.min(geometry.bounds.height))
}

impl Session {
    fn log_viewport_rows(&mut self, key: Key) -> Result<u16, Error> {
        let Some(Widget::Log { rows, .. }) = self.widget(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let rows = *rows;
        let now = self.scheduler.now();
        if self.dirty == Invalidation::Layout
            || self.motion_layout_changed(now)
            || self.frame.is_none()
        {
            // Resolve new bounds without recursively flushing a deferred batch.
            // The next frame refresh still needs to check for ready writes.
            self.paint_frame_at(now)?;
            self.invalidate(Invalidation::Paint);
        }
        Ok(allocated_log_rows(
            self.frame.as_ref().expect("frame prepared"),
            key,
            rows,
        ))
    }

    /// Read a widget on the active view.
    pub fn widget(&self, key: Key) -> Option<&Widget> {
        match &self.root.as_ref()?.find(key)?.kind {
            Kind::Widget(widget) | Kind::MarkedChart { widget, .. } => Some(widget),
            _ => None,
        }
    }

    pub(crate) fn queue_widget(&mut self, key: Key, outcome: WidgetOutcome) {
        if let Some(owner) = self.component(key) {
            let event = WidgetEvent {
                key,
                generation: owner.id.generation,
                outcome,
            };
            if self.devtools.is_some() {
                self.record_devtools_widget(&event);
            }
            self.widget_events.push_back(event);
        }
    }

    pub(crate) fn field_validation_event(
        &self,
        key: Key,
        trigger: crate::ValidationTrigger,
    ) -> Option<WidgetEvent> {
        let owner = self.component(key)?;
        let failures = self.widget_value(key).ok()?.validation_on(trigger)?;
        Some(WidgetEvent {
            key,
            generation: owner.id.generation,
            outcome: WidgetOutcome::FieldValidation {
                trigger,
                valid: failures.is_empty(),
                failures,
            },
        })
    }

    pub(crate) fn queue_field_validation(&mut self, key: Key, trigger: crate::ValidationTrigger) {
        if let Some(event) = self.field_validation_event(key, trigger) {
            self.note_field_validation(&event);
            if self.devtools.is_some() {
                self.record_devtools_widget(&event);
            }
            self.widget_events.push_back(event);
        }
    }

    /// Read the next widget event, oldest first, or `None` when there is none.
    pub fn poll_widget(&mut self) -> Result<Option<WidgetEvent>, Error> {
        self.ensure_open()?;
        self.deliver_output_events();
        Ok(self.widget_events.pop_front())
    }

    /// The editor of the mounted editor or field `key`.
    ///
    /// Fails with [`Error::InvalidView`] when `key` is not an editor or field.
    pub fn widget_value(&self, key: Key) -> Result<&Editor, Error> {
        match self.widget(key) {
            Some(Widget::Editor(widget)) => Ok(&widget.editor),
            _ => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
        }
    }

    /// Set the session clipboard that cut, copy and paste use; `None` clears it.
    pub fn set_clipboard(&mut self, value: Option<String>) -> Result<(), Error> {
        self.ensure_open()?;
        self.clipboard = value;
        Ok(())
    }

    /// The session clipboard's text, if it holds any.
    pub fn clipboard(&self) -> Result<Option<&str>, Error> {
        self.ensure_open()?;
        Ok(self.clipboard.as_deref())
    }

    /// Scroll the Markdown view `key` to heading `heading` and return its new vertical scroll offset.
    ///
    /// Queues a [`WidgetOutcome::MarkdownHeading`].
    pub fn jump_markdown(&mut self, key: Key, heading: usize) -> Result<u16, Error> {
        self.ensure_open()?;
        self.refresh_stylesheet();
        let frame = self.refresh_frame()?;
        let (columns, flow) = frame.markdown_viewports.get(&key).map_or_else(
            || {
                (
                    frame
                        .content_geometry(key)
                        .map_or(0, |item| item.bounds.width),
                    None,
                )
            },
            |layout| (layout.columns, layout.flow),
        );
        let Some(Widget::Markdown(view)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if !view.jump(heading, columns, flow) {
            return Err(Error::InvalidView(ViewError::InvalidTextTarget));
        }
        let scroll = view.scroll();
        self.queue_widget(key, WidgetOutcome::MarkdownHeading { heading, scroll });
        self.invalidate(Invalidation::Paint);
        Ok(scroll)
    }

    /// Append a fragment to the mounted Markdown viewer and parse its source as one document.
    ///
    /// Returns the number of leading source bytes whose rendered blocks were kept.
    /// A finished stream rejects further fragments.
    pub fn append_markdown(&mut self, key: Key, fragment: &str) -> Result<usize, Error> {
        self.ensure_open()?;
        let Some(Widget::Markdown(view)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let retained = view
            .append(fragment)
            .ok_or(Error::InvalidView(ViewError::InvalidWidget(key)))?;
        self.invalidate_widget_width();
        Ok(retained)
    }

    /// Mark the mounted Markdown viewer's stream complete. Returns whether it changed.
    pub fn finish_markdown(&mut self, key: Key) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(Widget::Markdown(view)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        Ok(view.finish())
    }

    pub(crate) fn sync_markdown_viewports(&mut self) {
        let viewports = self
            .frame
            .as_ref()
            .map(|frame| frame.markdown_viewports.clone());
        if let Some(viewports) = viewports {
            for (&key, viewport) in viewports.iter() {
                if let Some(Widget::Markdown(view)) = self.widget_mut(key) {
                    view.sync_scroll(viewport.scroll);
                }
            }
        }
    }

    pub(crate) fn sync_editor_scrolls(&mut self) {
        let Some(frame) = &self.frame else {
            return;
        };
        let wrapped = frame.wrapped_editors.clone();
        let unwrapped = frame.unwrapped_editor_scrolls.clone();
        for (key, (x, y)) in wrapped
            .iter()
            .map(|(&key, viewport)| (key, (0, viewport.scroll)))
            .chain(unwrapped.iter().map(|(&key, &scroll)| (key, scroll)))
        {
            if let Some(Widget::Editor(editor)) = self.widget_mut(key) {
                editor.scroll_x = x;
                editor.scroll_y = y;
            }
        }
    }

    /// Complete a pending directory request on the active screen.
    pub fn finish_directory(
        &mut self,
        key: Key,
        ticket: u64,
        result: Result<Vec<TreeEntry>, String>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(Widget::Tree(tree)) = self.widget_mut(key) else {
            return Ok(false);
        };
        let accepted = tree
            .finish(ticket, result)
            .map_err(|()| Error::InvalidView(ViewError::InvalidWidget(key)))?;
        if accepted {
            self.invalidate_widget_width();
        }
        Ok(accepted)
    }

    /// Append one styled entry to the log `key`.
    pub fn append_log(&mut self, key: Key, spans: Vec<TextSpan>) -> Result<(), Error> {
        self.append_log_entries(key, [spans], None)
    }

    /// Append a batch of styled entries with an optional vertical scroll override.
    pub fn append_log_entries(
        &mut self,
        key: Key,
        entries: impl IntoIterator<Item = Vec<TextSpan>>,
        scroll_end: impl Into<LogScroll>,
    ) -> Result<(), Error> {
        self.append_attributed_log_entries(
            key,
            entries
                .into_iter()
                .map(|entry| entry.into_iter().map(Into::into).collect()),
            scroll_end,
        )
    }

    /// Append entries with inline attribute overrides and optional scroll behavior.
    pub fn append_attributed_log_entries(
        &mut self,
        key: Key,
        entries: impl IntoIterator<Item = Vec<AttributedTextSpan>>,
        scroll_end: impl Into<LogScroll>,
    ) -> Result<(), Error> {
        let scroll_end = scroll_end.into();
        let log = self.log_mut(key)?;
        if !log.retains_writes() {
            return Ok(());
        }
        if !log.pending.is_empty() {
            let entries: Vec<_> = entries.into_iter().collect();
            if !entries.is_empty() {
                log.pending
                    .push_back((LogWrite::Entries(entries), scroll_end));
            }
            return Ok(());
        }
        self.commit_log_entries(key, entries, scroll_end)
    }

    fn commit_log_entries(
        &mut self,
        key: Key,
        entries: impl IntoIterator<Item = Vec<AttributedTextSpan>>,
        scroll_end: LogScroll,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let Some(Widget::Log { view, rows }) = self.widget(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let viewport_rows =
            if scroll_end.scroll_end.is_some() || scroll_end.animate || view.is_animating() {
                self.log_viewport_rows(key)?
            } else {
                *rows
            };
        let now = self.scheduler.now();
        let reduced = self.timeline.reduced_motion;
        let view = self.log_mut(key)?;
        view.append_entries_at(entries, scroll_end, viewport_rows, now, reduced);
        let animating = view.is_animating();
        self.has_widget_motion |= animating;
        self.invalidate_widget_width();
        Ok(())
    }

    pub(crate) fn advance_widget_motion(&mut self, now: std::time::Duration, sample_logs: bool) {
        fn advance(
            node: &mut Node,
            frame: Option<&RenderedFrame>,
            now: std::time::Duration,
            reduced: bool,
            changed: &mut bool,
            animating: &mut bool,
        ) {
            match &mut node.kind {
                Kind::Widget(Widget::Log { view, rows }) if view.is_animating() => {
                    if let Some(frame) = frame {
                        let rows = allocated_log_rows(frame, node.key, *rows);
                        *changed |= view.advance_motion(now, rows, reduced);
                    }
                    *animating |= view.is_animating();
                }
                Kind::Widget(Widget::Table(table)) => {
                    *changed |= table.advance_motion(now, reduced);
                    *animating |= table.is_animating();
                }
                Kind::Footer(footer) => {
                    *changed |= footer.advance(&mut node.flow_scroll.0, now, reduced);
                    *animating |= footer.motion.is_some();
                }
                Kind::Panes(panes) => {
                    *changed |= panes.advance_track(now, reduced);
                    *animating |= panes.track_motion.is_some();
                }
                _ => {}
            }
            node.visit_children_mut(|child| {
                advance(child, frame, now, reduced, changed, animating)
            });
        }

        let mut changed = false;
        self.has_widget_motion = false;
        if let Some(root) = &mut self.root {
            advance(
                root,
                self.frame.as_ref().filter(|_| sample_logs),
                now,
                self.timeline.reduced_motion,
                &mut changed,
                &mut self.has_widget_motion,
            );
        }
        if changed {
            self.invalidate(Invalidation::Paint);
        }
    }

    /// Write plain or marked-up text using the mounted log's formatting options.
    /// A supplied width requests wrapping, even if `wrap` is false.
    pub fn write_log(
        &mut self,
        key: Key,
        source: &str,
        wrap: bool,
        width: Option<NonZeroU16>,
    ) -> Result<(), Error> {
        let width = LogWidth {
            width,
            ..LogWidth::default()
        };
        self.write_log_formatted(key, source, wrap, width, LogScroll::default())
    }

    /// Write text with every option: wrapping, the width controls and the
    /// scroll behavior.
    ///
    /// ```
    /// use termite::{LogScroll, LogView, Node, Session, Size, Theme, Widget, WriteLogOptions};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(20, 3), Theme::default())?;
    /// session.submit(Node::widget(1, Widget::log(LogView::new(100, true), 3)))?;
    /// let options = WriteLogOptions::new()
    ///     .with_wrap(true)
    ///     .with_scroll(LogScroll { scroll_end: Some(true), animate: false });
    /// session.write_log_with(1, "[b]ready[/b]", options)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn write_log_with(
        &mut self,
        key: Key,
        source: &str,
        options: WriteLogOptions,
    ) -> Result<(), Error> {
        self.write_log_formatted(key, source, options.wrap, options.width, options.scroll)
    }

    /// Format a text write and optionally override its vertical scroll behavior.
    #[deprecated(since = "0.6.0", note = "use `write_log_with`")]
    pub fn write_log_with_scroll(
        &mut self,
        key: Key,
        source: &str,
        wrap: bool,
        width: Option<NonZeroU16>,
        scroll_end: Option<bool>,
    ) -> Result<(), Error> {
        let width = LogWidth {
            width,
            ..LogWidth::default()
        };
        self.write_log_formatted(key, source, wrap, width, scroll_end.into())
    }

    /// Format and append text with optional width and vertical scroll controls.
    #[deprecated(since = "0.6.0", note = "use `write_log_with`")]
    pub fn write_log_with_options(
        &mut self,
        key: Key,
        source: &str,
        wrap: bool,
        width: LogWidth,
        scroll_end: impl Into<LogScroll>,
    ) -> Result<(), Error> {
        self.write_log_formatted(key, source, wrap, width, scroll_end.into())
    }

    fn write_log_formatted(
        &mut self,
        key: Key,
        source: &str,
        wrap: bool,
        width: LogWidth,
        scroll_end: LogScroll,
    ) -> Result<(), Error> {
        let spans = self
            .log_mut(key)?
            .format_attributed_text(source)
            .map_err(Error::InvalidMarkup)?;
        if wrap || width.negotiates(None) || width.width.is_some() {
            self.append_wrapped_attributed_log(key, spans, width, scroll_end)
        } else {
            self.append_attributed_log_entries(key, [spans], scroll_end)
        }
    }

    /// Wrap a styled entry at the supplied width or the log's current content width.
    pub fn append_wrapped_log(
        &mut self,
        key: Key,
        spans: Vec<TextSpan>,
        width: Option<NonZeroU16>,
    ) -> Result<(), Error> {
        self.append_wrapped_log_with_scroll(key, spans, width, None)
    }

    /// Append wrapped spans with an optional vertical scroll override.
    pub fn append_wrapped_log_with_scroll(
        &mut self,
        key: Key,
        spans: Vec<TextSpan>,
        width: Option<NonZeroU16>,
        scroll_end: Option<bool>,
    ) -> Result<(), Error> {
        self.append_wrapped_log_with_options(
            key,
            spans,
            LogWidth {
                width,
                ..LogWidth::default()
            },
            scroll_end,
        )
    }

    /// Negotiate the width of styled spans and retain the wrapped entry.
    pub fn append_wrapped_log_with_options(
        &mut self,
        key: Key,
        spans: Vec<TextSpan>,
        options: LogWidth,
        scroll_end: impl Into<LogScroll>,
    ) -> Result<(), Error> {
        self.append_wrapped_attributed_log(
            key,
            spans.into_iter().map(Into::into).collect(),
            options,
            scroll_end,
        )
    }

    /// Wrap an attributed entry at a negotiated width before retention.
    pub fn append_wrapped_attributed_log(
        &mut self,
        key: Key,
        spans: Vec<AttributedTextSpan>,
        options: LogWidth,
        scroll_end: impl Into<LogScroll>,
    ) -> Result<(), Error> {
        let minimum = self.log_mut(key)?.min_width();
        self.submit_log_write(
            key,
            LogWrite::Wrapped(spans, options, minimum),
            scroll_end.into(),
        )
    }

    /// Append a rendered frame as one log entry.
    pub fn append_log_frame(&mut self, key: Key, frame: &RenderedFrame) -> Result<(), Error> {
        self.append_attributed_log_entries(key, crate::log_view::frame_spans(frame), None)
    }

    /// Render a standalone view at the given size and append its styled snapshot.
    /// If width is omitted, use the mounted log's current content width.
    pub fn append_log_node(
        &mut self,
        key: Key,
        node: Node,
        width: Option<NonZeroU16>,
        rows: NonZeroU16,
    ) -> Result<(), Error> {
        self.append_log_node_with_scroll(key, node, width, rows, None)
    }

    /// Append an isolated view snapshot with an optional vertical scroll override.
    pub fn append_log_node_with_scroll(
        &mut self,
        key: Key,
        node: Node,
        width: Option<NonZeroU16>,
        rows: NonZeroU16,
        scroll_end: Option<bool>,
    ) -> Result<(), Error> {
        self.append_log_node_with_options(
            key,
            node,
            LogWidth {
                width,
                ..LogWidth::default()
            },
            rows,
            scroll_end,
        )
    }

    /// Negotiate the width of a standalone view and retain its rendered snapshot.
    pub fn append_log_node_with_options(
        &mut self,
        key: Key,
        node: Node,
        options: LogWidth,
        rows: NonZeroU16,
        scroll_end: impl Into<LogScroll>,
    ) -> Result<(), Error> {
        let minimum = self.log_mut(key)?.min_width();
        if let Some(width) = options.width {
            crate::cell_count(Size::new(width.get(), rows.get()))?;
        }
        self.submit_log_write(
            key,
            LogWrite::Node(node, options, minimum, rows),
            scroll_end.into(),
        )
    }

    fn submit_log_write(
        &mut self,
        key: Key,
        write: LogWrite,
        scroll_end: LogScroll,
    ) -> Result<(), Error> {
        let viewport = if write.needs_viewport() {
            frame_log_width(self.inspect_frame()?, key)
        } else {
            None
        };
        let log = self.log_mut(key)?;
        if !log.pending.is_empty() || (viewport.is_none() && write.needs_viewport()) {
            if let LogWrite::Node(node, ..) = &write {
                node.validate().map_err(Error::InvalidView)?;
            }
            if log.retains_writes() {
                log.pending.push_back((write, scroll_end));
            }
            return Ok(());
        }
        self.finish_log_write(key, write, viewport, scroll_end)
    }

    fn finish_log_write(
        &mut self,
        key: Key,
        write: LogWrite,
        viewport: Option<NonZeroU16>,
        scroll_end: LogScroll,
    ) -> Result<(), Error> {
        match write {
            LogWrite::Entries(entries) => self.commit_log_entries(key, entries, scroll_end),
            LogWrite::Wrapped(spans, options, minimum) => {
                let width = options.width.unwrap_or_else(|| {
                    let viewport = viewport.expect("ready log write has a viewport");
                    if options.negotiates(minimum) {
                        options.resolve(
                            viewport,
                            crate::log_view::attributed_span_columns(&spans),
                            minimum,
                        )
                    } else {
                        viewport
                    }
                });
                let spans = AttributedRichText::new(spans).word_wrapped_spans(width);
                self.commit_log_entries(key, [spans], scroll_end)
            }
            LogWrite::Node(node, options, minimum, rows) => {
                let width = options
                    .width
                    .or(viewport)
                    .expect("ready log write has a width");
                let frame = self.render_log_node(node, options, minimum, rows, width)?;
                self.commit_log_entries(key, crate::log_view::frame_spans(&frame), scroll_end)
            }
        }
    }

    fn render_log_node(
        &mut self,
        node: Node,
        options: LogWidth,
        minimum: Option<NonZeroU16>,
        rows: NonZeroU16,
        viewport: NonZeroU16,
    ) -> Result<RenderedFrame, Error> {
        self.refresh_stylesheet();
        let mut snapshot = Session::headless(Size::new(viewport.get(), 1), self.theme)?;
        snapshot.styles = self.styles.clone();
        snapshot.submit(node)?;
        let width = if options.width.is_none() && options.negotiates(minimum) {
            let wall_time = crate::WallTime::EPOCH;
            let preferred = crate::render::measure_node_columns(
                Size::new(viewport.get(), rows.get()),
                snapshot.theme,
                &snapshot.styles,
                snapshot.root.as_ref().expect("view was submitted"),
                crate::render::Details {
                    title: "",
                    subtitle: "",
                    hints: &[],
                    binding_table: &[],
                    contextual_help: None,
                    selectors: snapshot.selector_context(),
                    hover_cell: None,
                    table_hover: false,
                    scroll_pointer: snapshot.routing.scroll_pointer,
                    timeline: &snapshot.timeline,
                    now: std::time::Duration::ZERO,
                    stream_cache: None,
                    syntax: None,
                    maximized: None,
                    loading: None,
                    wall_time: &wall_time,
                },
            );
            options.resolve(viewport, preferred, minimum)
        } else {
            viewport
        };
        let size = Size::new(width.get(), rows.get());
        crate::cell_count(size)?;
        snapshot.size = size;
        snapshot.invalidate(Invalidation::Layout);
        snapshot.draw()
    }

    pub(crate) fn flush_log_writes(&mut self) -> Result<(), Error> {
        fn collect(node: &Node, frame: &RenderedFrame, ready: &mut Vec<(Key, NonZeroU16)>) {
            if let Kind::Widget(Widget::Log { view, .. }) = &node.kind
                && !view.pending.is_empty()
                && let Some(width) = frame_log_width(frame, node.key)
            {
                ready.push((node.key, width));
            }
            node.visit_displayed_children(|child| collect(child, frame, ready));
        }

        loop {
            let mut ready = Vec::new();
            if let (Some(root), Some(frame)) = (&self.root, &self.frame) {
                collect(root, frame, &mut ready);
            }
            if ready.is_empty() {
                return Ok(());
            }
            for (key, width) in ready {
                let pending = std::mem::take(&mut self.log_mut(key)?.pending);
                for (write, scroll_end) in pending {
                    if let Err(error) = self.finish_log_write(key, write, Some(width), scroll_end) {
                        self.queue_widget(
                            key,
                            WidgetOutcome::LogWriteFailed {
                                message: error.detail(),
                            },
                        );
                    }
                }
            }
            self.paint_frame_cache()?;
        }
    }

    /// Append each string in the batch as its own retained entry.
    pub fn append_log_lines(
        &mut self,
        key: Key,
        lines: impl IntoIterator<Item = String>,
    ) -> Result<(), Error> {
        self.append_log_entries(
            key,
            lines.into_iter().map(|line| vec![TextSpan::plain(line)]),
            None,
        )
    }

    /// Append a structured value to a mounted log.
    pub fn append_log_value(&mut self, key: Key, value: &serde_json::Value) -> Result<(), Error> {
        self.append_log(key, crate::display_value(value).spans)
    }

    /// Clear the history and reset the scroll origin of a mounted log.
    pub fn clear_log(&mut self, key: Key) -> Result<(), Error> {
        self.log_mut(key)?.clear();
        self.invalidate_widget_width();
        Ok(())
    }

    fn log_mut(&mut self, key: Key) -> Result<&mut LogView, Error> {
        self.ensure_open()?;
        let Some(Widget::Log { view, .. }) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        Ok(view)
    }
    /// Check or uncheck one item of a standalone radio or radio set. With a
    /// `generation`, an update for an earlier mount of `key` changes nothing.
    /// A committed change queues a `chosen` widget event.
    pub fn set_radio_value(
        &mut self,
        key: Key,
        item: Key,
        value: bool,
        generation: Option<u64>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        let mounted = self.component(key).map(|owner| owner.id.generation);
        let Some(Widget::Choice(choice)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if generation.is_some() && generation != mounted {
            return Ok(false);
        }
        let outcome = choice
            .set_radio_value(item, value)
            .map_err(|()| Error::InvalidView(ViewError::InvalidWidget(key)))?;
        let Some(outcome) = outcome else {
            return Ok(false);
        };
        self.invalidate(Invalidation::Paint);
        self.queue_widget(key, outcome);
        Ok(true)
    }

    /// Sort a mounted table by column keys and reveal its retained selection.
    pub fn sort_table(&mut self, key: Key, columns: &[crate::TableSort]) -> Result<bool, Error> {
        self.ensure_open()?;
        if !matches!(self.widget(key), Some(Widget::Table(_))) {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        }
        let bounds = self
            .inspect_frame()?
            .widget_geometry(key)
            .map(|geometry| geometry.bounds);
        let Some(Widget::Table(table)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let changed = table
            .sort_rows(columns)
            .ok_or(Error::InvalidView(ViewError::InvalidWidget(key)))?;
        if changed {
            if let Some(bounds) = bounds {
                table.reveal_selection(bounds);
            }
            self.invalidate(Invalidation::Paint);
        }
        Ok(changed)
    }

    /// Move a mounted table cursor by row and column keys. An omitted key
    /// preserves that coordinate. Reveal scrolls the visible selection into view.
    pub fn move_table_cursor(
        &mut self,
        key: Key,
        position: crate::TablePosition,
        reveal: bool,
    ) -> Result<bool, Error> {
        self.move_table_cursor_with_reveal(key, position, reveal, false)
    }

    /// Move a mounted cursor and animate its reveal on the session clock.
    pub fn move_table_cursor_animated(
        &mut self,
        key: Key,
        position: crate::TablePosition,
    ) -> Result<bool, Error> {
        self.move_table_cursor_with_reveal(key, position, true, true)
    }

    fn move_table_cursor_with_reveal(
        &mut self,
        key: Key,
        position: crate::TablePosition,
        reveal: bool,
        animate: bool,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(Widget::Table(table)) = self.widget(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let bounds = if reveal || table.has_reveal() {
            self.inspect_frame()?
                .widget_geometry(key)
                .map(|geometry| geometry.bounds)
        } else {
            None
        };
        let animate_at = (animate && !self.timeline.reduced_motion).then(|| self.scheduler.now());
        let Some(Widget::Table(table)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let before = table.selection();
        let changed = table
            .move_cursor(position, bounds, reveal, animate_at)
            .ok_or(Error::InvalidView(ViewError::InvalidWidget(key)))?;
        let position = table.selection();
        self.has_widget_motion |= table.is_animating();
        if changed {
            self.invalidate(Invalidation::Paint);
        }
        if before != position {
            self.queue_widget(
                key,
                WidgetOutcome::TableSelected {
                    position,
                    activated: false,
                },
            );
        }
        Ok(changed)
    }

    fn invalidate_widget_width(&mut self) {
        self.invalidate(if self.styles.uses_overflow {
            Invalidation::Layout
        } else {
            Invalidation::Paint
        });
    }

    /// Scroll the log `key` to column `x` and row `y`. The row is clamped so the last page stays full.
    pub fn scroll_log(&mut self, key: Key, x: u16, y: usize) -> Result<(), Error> {
        self.ensure_open()?;
        let rows = self.log_viewport_rows(key)?;
        self.log_mut(key)?.scroll_to(x, y, rows);
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    /// Apply the editor `key`'s suggestion at `index` as one edit.
    pub fn apply_editor_suggestion(&mut self, key: Key, index: usize) -> Result<EditEvent, Error> {
        self.ensure_open()?;
        let geometry = self.refresh_frame()?.widget_geometry(key);
        let Some(Widget::Editor(widget)) = self.widget_mut(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        let event = widget.editor.apply_suggestion(index);
        self.report_suggestion_edit(key, event, geometry)
    }

    /// Accept a suggestion menu candidate as one edit. The menu closes unless
    /// the field's restriction rejected the candidate.
    pub(crate) fn accept_field_menu_candidate(
        &mut self,
        key: Key,
        candidate: &str,
    ) -> Result<EditEvent, Error> {
        let geometry = self.refresh_frame()?.widget_geometry(key);
        let Some(Widget::Editor(widget)) = self.widget_mut(key) else {
            return Ok(EditEvent::Ignored);
        };
        let event = widget.editor.accept_menu_candidate(candidate);
        if event != EditEvent::Restricted {
            widget.editor.close_suggestion_menu();
        }
        self.invalidate(Invalidation::Paint);
        self.report_suggestion_edit(key, event, geometry)
    }

    /// Reveal the caret and report an applied suggestion like a typed edit.
    fn report_suggestion_edit(
        &mut self,
        key: Key,
        event: EditEvent,
        geometry: Option<crate::Geometry>,
    ) -> Result<EditEvent, Error> {
        if event == EditEvent::Changed
            && let Some(geometry) = geometry
            && let Some(Widget::Editor(widget)) = self.widget_mut(key)
        {
            widget.reveal_caret(geometry.bounds.width, geometry.bounds.height);
        }
        if event != EditEvent::Ignored {
            self.queue_widget(
                key,
                WidgetOutcome::Edit {
                    event: event.clone(),
                },
            );
            if event == EditEvent::Changed {
                self.queue_field_validation(key, crate::ValidationTrigger::Changed);
            }
            self.invalidate(Invalidation::Paint);
        }
        if event == EditEvent::Restricted {
            self.restricted_bell(key)?;
        }
        Ok(event)
    }

    /// Ring the bell for a rejected edit when the field's restriction asks for it.
    /// An unavailable bell, such as on a headless session, is not an error.
    fn restricted_bell(&mut self, key: Key) -> Result<(), Error> {
        let bell = matches!(
            self.widget(key),
            Some(Widget::Editor(widget))
                if widget.editor.restriction().is_some_and(|restriction| restriction.bell)
        );
        if bell {
            self.bell()?;
        }
        Ok(())
    }

    /// Inspect the current value of a mounted field without submitting it.
    pub fn validate_field(&self, key: Key) -> Result<Vec<crate::ValidationFailure>, Error> {
        self.ensure_open()?;
        let Some(Widget::Editor(widget)) = self.widget(key) else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if widget.editor.mode() != crate::EditMode::Field {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        }
        Ok(widget.editor.validation_failures().collect())
    }

    /// Snapshot the pending custom validators for an active mounted field.
    pub fn begin_field_validation(
        &self,
        key: Key,
    ) -> Result<Option<crate::FieldValidationRequest>, Error> {
        self.ensure_open()?;
        let editor = self.widget_value(key)?;
        if editor.mode() != crate::EditMode::Field {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        }
        let generation = self.task_owner(key)?.generation;
        Ok(editor.host_validation_request(generation))
    }

    /// Publish all custom results for a matching field revision. Stale tickets return false.
    pub fn finish_field_validation(
        &mut self,
        key: Key,
        ticket: crate::FieldValidationTicket,
        results: Vec<crate::FieldValidationResult>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        if self
            .component(key)
            .is_none_or(|component| component.id.generation != ticket.generation)
        {
            return Ok(false);
        }
        let Some(Widget::Editor(widget)) = self.widget_mut(key) else {
            return Ok(false);
        };
        if widget.editor.mode() != crate::EditMode::Field {
            return Ok(false);
        }
        widget
            .editor
            .finish_host_validation(ticket.revision, results)
            .map_err(|()| Error::InvalidView(ViewError::InvalidWidget(key)))
    }

    /// Snapshot the outstanding completion request for a mounted field's current value.
    ///
    /// Each value revision has at most one request. Repeating the call returns the
    /// same ticket until the host finishes it or the value changes.
    pub fn begin_field_completion(
        &self,
        key: Key,
    ) -> Result<Option<crate::FieldCompletionRequest>, Error> {
        self.ensure_open()?;
        let editor = self.widget_value(key)?;
        if editor.completion().is_none() {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        }
        let generation = self.task_owner(key)?.generation;
        Ok(editor.completion_request(generation))
    }

    /// Publish the host's completion for a pending ticket. `None` reports no
    /// completion. Tickets from an earlier mount, provider or value revision return false.
    pub fn finish_field_completion(
        &mut self,
        key: Key,
        ticket: crate::FieldCompletionTicket,
        completion: Option<String>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        if self
            .component(key)
            .is_none_or(|component| component.id.generation != ticket.generation)
        {
            return Ok(false);
        }
        let Some(Widget::Editor(widget)) = self.widget_mut(key) else {
            return Ok(false);
        };
        let accepted = widget
            .editor
            .finish_completion(ticket, completion)
            .map_err(|()| Error::InvalidView(ViewError::InvalidWidget(key)))?;
        if accepted {
            self.invalidate(Invalidation::Paint);
        }
        Ok(accepted)
    }

    pub(crate) fn widget_mut(&mut self, key: Key) -> Option<&mut Widget> {
        match &mut self.root.as_mut()?.find_mut(key)?.kind {
            Kind::Widget(widget) => Some(widget),
            _ => None,
        }
    }

    pub(crate) fn dismiss_select(&mut self, key: Key) {
        let invalidation = match self.widget_mut(key) {
            Some(Widget::Choice(choice)) => choice.dismiss().then_some(Invalidation::Layout),
            Some(Widget::Editor(widget)) => widget
                .editor
                .close_suggestion_menu()
                .then_some(Invalidation::Paint),
            _ => None,
        };
        if let Some(invalidation) = invalidation {
            self.invalidate(invalidation);
        }
    }

    pub(crate) fn route_text_target(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        if !self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .is_some_and(crate::Node::has_text_targets)
        {
            return Ok(false);
        }
        let target = match input {
            InteractionInput::Pointer {
                column,
                row,
                pointer: PointerKind::Down(PointerButton::Left),
                ..
            } => self
                .refresh_frame()?
                .text_target(*column, *row)
                .filter(|(owner, _)| *owner == key)
                .map(|(_, target)| target.clone()),
            InteractionInput::Key {
                key: KeySymbol::Enter,
                phase: KeyPhase::Press,
                modifiers,
            } if *modifiers == crate::Modifiers::default() => {
                self.refresh_frame()?.first_text_target(key).cloned()
            }
            _ => None,
        };
        let Some(target) = target else {
            return Ok(false);
        };
        self.set_focus(Some(key));
        self.queue_widget(key, WidgetOutcome::TextActivated { target });
        Ok(true)
    }

    /// Apply a composition step to the editor at `key`. Start, update and
    /// cancel change only the preedit paint and report no outcome; a commit
    /// drops the preedit and inserts its text like committed text, as one
    /// undo step and one `changed` outcome.
    fn route_compose(
        &mut self,
        key: Key,
        phase: crate::ComposePhase,
        text: &str,
        caret: Option<usize>,
    ) -> Result<bool, Error> {
        let Some(Widget::Editor(widget)) = self.widget_mut(key) else {
            return Ok(false);
        };
        if phase == crate::ComposePhase::Commit {
            self.cancel_preedit(key);
            if text.is_empty() {
                return Ok(true);
            }
            return self.route_widget(key, &InteractionInput::Text { text: text.into() });
        }
        if widget.editor.compose(phase, text, caret) == EditEvent::Selection {
            widget.editor.scroll_anchor = ScrollAnchor::Caret;
            self.restart_caret_blink();
            self.invalidate(Invalidation::Paint);
        }
        Ok(true)
    }

    /// Route `input` to a mounted widget, in the bidi context its field or
    /// editor last painted in.
    pub(crate) fn route_widget(
        &mut self,
        key: Key,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let bidi = self
            .frame
            .as_ref()
            .and_then(|frame| frame.editor_bidi.get(&key).copied())
            .unwrap_or(crate::bidi::Bidi::OFF);
        crate::bidi::with_bidi(bidi, || self.route_widget_logical(key, input))
    }

    fn route_widget_logical(&mut self, key: Key, input: &InteractionInput) -> Result<bool, Error> {
        let Some(widget) = self.widget(key) else {
            return Ok(false);
        };
        let focusable = widget.focusable();
        let is_editor = matches!(widget, Widget::Editor(_));
        if !focusable && !matches!(widget, Widget::Log { .. }) {
            return Ok(false);
        }
        if matches!(
            input,
            InteractionInput::Key {
                phase: KeyPhase::Release,
                ..
            }
        ) {
            return Ok(false);
        }
        if let InteractionInput::Compose { phase, text, caret } = input {
            return Ok(is_editor && self.route_compose(key, *phase, text, *caret)?);
        }
        // Like Textual, typing, pasting and pressing or releasing a pointer
        // button over an editor restart the caret blink in its visible phase.
        if is_editor
            && matches!(
                input,
                InteractionInput::Key { .. }
                    | InteractionInput::Paste { .. }
                    | InteractionInput::Text { .. }
                    | InteractionInput::Pointer {
                        pointer: PointerKind::Down(_) | PointerKind::Up(_),
                        ..
                    }
            )
        {
            self.restart_caret_blink();
        }
        let editor_captured = self
            .routing
            .editor_capture
            .is_some_and(|owner| owner.key == key);
        if let Some(handled) = self.route_select_menu(key, input)? {
            return Ok(handled);
        }
        let frame = self.refresh_frame()?;
        if let InteractionInput::Pointer { column, row, .. } = input
            && !editor_captured
            && frame.pointer_hits_inset(key, *column, *row)
        {
            return Ok(false);
        }
        let geometry = frame.widget_geometry(key);
        if let InteractionInput::Pointer {
            column,
            row,
            pointer: PointerKind::Down(PointerButton::Left),
            ..
        } = input
            && !editor_captured
            && geometry.is_some_and(|geometry| {
                !geometry.clip.contains(i32::from(*column), i32::from(*row))
            })
        {
            return Ok(false);
        }
        let bounds = geometry.map_or(Rect::default(), |item| item.bounds);
        if matches!(self.widget(key), Some(Widget::InteractiveChart(_))) {
            return self.route_chart(key, input, bounds);
        }
        let frame = self.refresh_frame()?;
        let markdown = frame.markdown_viewports.get(&key).map(|viewport| {
            let links = if matches!(
                input,
                InteractionInput::Key {
                    key: KeySymbol::Left | KeySymbol::Right | KeySymbol::Enter,
                    ..
                }
            ) {
                frame.visible_text_targets(key)
            } else {
                Vec::new()
            };
            (*viewport, links)
        });
        let wrapped_editor = frame.wrapped_editors.get(&key).copied();
        if let InteractionInput::Pointer {
            column,
            row,
            pointer: PointerKind::Wheel { x, y },
            modifiers,
        } = *input
            && let Some(movement) = self.widget_mut(key).and_then(|widget| {
                widget.wheel(
                    x,
                    y,
                    bounds,
                    wrapped_editor,
                    markdown.as_ref().map(|(viewport, _)| *viewport),
                )
            })
        {
            if movement.before != movement.after {
                self.queue_widget(key, movement.outcome());
            }
            self.invalidate(Invalidation::Paint);
            let x = if movement.before.0 == movement.after.0 {
                x
            } else {
                0
            };
            let y = if movement.before.1 == movement.after.1 {
                y
            } else {
                0
            };
            if (x, y) != (0, 0) {
                self.route_scroll(
                    key,
                    &InteractionInput::Pointer {
                        column,
                        row,
                        pointer: PointerKind::Wheel { x, y },
                        modifiers,
                    },
                )?;
            }
            return Ok(true);
        }
        if let Some(geometry) = geometry
            && let Some(handled) = self.route_editor_pointer(key, input, geometry, wrapped_editor)
        {
            return Ok(handled);
        }
        if focusable
            && matches!(
                input,
                InteractionInput::Pointer {
                    pointer: PointerKind::Down(PointerButton::Left),
                    ..
                }
            )
        {
            self.set_focus(Some(key));
        }
        let paste = self.clipboard.as_ref().filter(|_| {
            self.widget(key).is_some_and(Widget::accepts_text)
                && matches!(input, InteractionInput::Key { key: KeySymbol::Character('v' | 'V'), modifiers, .. }
                    if (modifiers.control || modifiers.super_key) && !modifiers.alt)
        }).map(|value| InteractionInput::Paste { text: value.clone() });
        let input = paste.as_ref().unwrap_or(input);
        let ticket = self.next_directory_ticket;
        let now = self.scheduler.now();
        let widget = self.widget_mut(key).expect("widget was checked");
        if let (
            Widget::Tree(tree),
            InteractionInput::Key {
                key: KeySymbol::Character(' '),
                modifiers,
                ..
            },
        ) = (&mut *widget, input)
            && *modifiers
                == (crate::Modifiers {
                    shift: true,
                    ..crate::Modifiers::default()
                })
        {
            let outcomes = tree.toggle_siblings(ticket, bounds.height);
            if outcomes.is_empty() {
                return Ok(false);
            }
            let requested = outcomes
                .iter()
                .filter(|outcome| matches!(outcome, WidgetOutcome::DirectoryRequested { .. }))
                .count();
            self.next_directory_ticket = ticket
                .checked_add(requested as u64)
                .expect("directory tickets exhausted");
            for outcome in outcomes {
                self.queue_widget(key, outcome);
            }
            self.invalidate_widget_width();
            return Ok(true);
        }
        let before = widget.rows();
        let outcome = match (&mut *widget, markdown, wrapped_editor) {
            (Widget::Markdown(view), Some((viewport, links)), _) => {
                view.input(input, viewport, &links)
            }
            (Widget::Editor(editor), _, Some(viewport)) => {
                editor.wrapped_input(input, bounds, viewport)
            }
            (widget, _, _) => widget.input(input, bounds, ticket, now),
        };
        let Some(outcome) = outcome else {
            if matches!(widget, Widget::Choice(choice) if choice.consumes_key(input)) {
                self.invalidate(Invalidation::Paint);
                return Ok(true);
            }
            return Ok(false);
        };
        let rows_changed = widget.rows() != before;
        if let (
            Widget::Editor(editor),
            WidgetOutcome::Edit {
                event: EditEvent::Changed | EditEvent::Cut(_),
            },
        ) = (&mut *widget, &outcome)
        {
            editor.editor.reopen_suggestion_menu();
        }
        let tree_width_changed = matches!(
            outcome,
            WidgetOutcome::TreeExpanded { .. } | WidgetOutcome::DirectoryRequested { .. }
        );
        if let WidgetOutcome::Edit {
            event: EditEvent::Copied(value) | EditEvent::Cut(value),
        } = &outcome
            && !value.is_empty()
        {
            self.clipboard = Some(value.clone());
        }
        if matches!(outcome, WidgetOutcome::DirectoryRequested { .. }) {
            self.next_directory_ticket =
                ticket.checked_add(1).expect("directory tickets exhausted");
        }
        let validation = match &outcome {
            WidgetOutcome::Edit {
                event: EditEvent::Changed | EditEvent::Cut(_),
            } => Some(crate::ValidationTrigger::Changed),
            WidgetOutcome::Edit {
                event: EditEvent::Submitted(_),
            } => Some(crate::ValidationTrigger::Submitted),
            WidgetOutcome::Edit {
                event: EditEvent::ValidationError(_),
            } if matches!(
                input,
                InteractionInput::Key {
                    key: KeySymbol::Enter,
                    ..
                }
            ) =>
            {
                Some(crate::ValidationTrigger::Submitted)
            }
            _ => None,
        };
        let restricted = matches!(
            outcome,
            WidgetOutcome::Edit {
                event: EditEvent::Restricted
            }
        );
        self.queue_widget(key, outcome);
        if let Some(trigger) = validation {
            self.queue_field_validation(key, trigger);
        }
        if restricted {
            self.restricted_bell(key)?;
        }
        if rows_changed {
            self.invalidate(Invalidation::Layout);
        } else if tree_width_changed {
            self.invalidate_widget_width();
        } else {
            self.invalidate(Invalidation::Paint);
        }
        Ok(true)
    }

    fn route_editor_pointer(
        &mut self,
        key: Key,
        input: &InteractionInput,
        geometry: crate::Geometry,
        wrapped: Option<WrappedEditor>,
    ) -> Option<bool> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers,
        } = *input
        else {
            return None;
        };
        let id = self.component(key)?.id;
        let Some(Widget::Editor(editor)) = self.widget(key) else {
            return None;
        };
        let captured = self.routing.editor_capture == Some(id);
        let cell = (i32::from(column), i32::from(row));
        let clip = geometry.clip.intersection(Rect {
            height: geometry.bounds.height.min(editor.rows),
            ..geometry.bounds
        });
        let down = pointer == PointerKind::Down(PointerButton::Left);
        let up = pointer == PointerKind::Up(PointerButton::Left);
        if down && clip.contains(cell.0, cell.1) {
            self.set_focus(Some(key));
            if self.routing.capture_owner().is_none_or(|owner| owner == id) {
                self.routing.editor_capture = Some(id);
            }
        } else if !captured || !(up || pointer == PointerKind::Drag(PointerButton::Left)) {
            return None;
        }
        if up {
            self.routing.editor_capture = None;
        }
        let Some(Widget::Editor(editor)) = self.widget_mut(key) else {
            return Some(false);
        };
        // Release ends capture even if the pointer was outside or the view became clipped.
        let changed = (!up || clip.contains(cell.0, cell.1))
            && editor.select_pointer(geometry, wrapped, cell, !down || modifiers.shift);
        if changed || down {
            self.queue_widget(
                key,
                WidgetOutcome::Edit {
                    event: EditEvent::Selection,
                },
            );
            self.invalidate(Invalidation::Paint);
        }
        Some(true)
    }
}
