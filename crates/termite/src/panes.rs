//! Keyed content containers with an optional navigable header.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, Error, Frame, InteractionInput, Invalidation,
    Key, KeyPhase, KeySymbol, Modifiers, Node, PointerButton, PointerKind, Session, TextAlign,
    TextAttributeOverrides, TextOverflow, TextSpan, TextStyle, Underline, ViewError, WidgetOutcome,
    label, view::Kind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaneMode {
    Tabs,
    Switcher,
    Collapsible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    pub label: String,
    pub node: Node,
}

/// Additional presentation for the single-row tab strip.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TabStrip {
    pub divider: Option<String>,
    pub active_underline: Underline,
}

/// Leading symbols for the closed and open states of a collapsible pane.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CollapsibleSymbols {
    pub collapsed: String,
    pub expanded: String,
}

impl Default for CollapsibleSymbols {
    fn default() -> Self {
        Self {
            collapsed: "▸".into(),
            expanded: "▾".into(),
        }
    }
}

impl CollapsibleSymbols {
    fn valid(&self) -> bool {
        [&self.collapsed, &self.expanded].into_iter().all(|symbol| {
            !symbol.chars().any(char::is_control)
                && (symbol.is_empty() || crate::render::text_columns(symbol) > 0)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Panes {
    pub mode: PaneMode,
    pub items: Vec<Pane>,
    pub active: Option<Key>,
    pub(crate) tab_strip: TabStrip,
    pub(crate) collapsible_symbols: Option<CollapsibleSymbols>,
    pub(crate) allow_empty_selection: bool,
    pub(crate) styled_labels: BTreeMap<Key, AttributedRichText>,
}

/// The header column under a cell, for any of the pane's visible header rows.
pub(crate) fn pane_header_column(
    frame: &Frame,
    header_rows: impl FnOnce(u16) -> u16,
    key: Key,
    column: u16,
    row: u16,
) -> Option<u16> {
    if frame.pointer_hits_inset(key, column, row) {
        return None;
    }
    let geometry = frame.widget_geometry(key)?;
    let offset = i32::from(row) - geometry.bounds.y;
    if !(0..i32::from(header_rows(geometry.bounds.width))).contains(&offset)
        || !geometry.clip.contains(i32::from(column), i32::from(row))
    {
        return None;
    }
    u16::try_from(i32::from(column) - geometry.bounds.x).ok()
}

impl Panes {
    pub fn new(mode: PaneMode, items: Vec<Pane>, active: Option<Key>) -> Self {
        let active = if mode != PaneMode::Collapsible {
            active.or_else(|| items.first().map(|pane| pane.node.key))
        } else {
            active
        };
        Self {
            mode,
            items,
            active,
            tab_strip: TabStrip::default(),
            collapsible_symbols: None,
            allow_empty_selection: false,
            styled_labels: BTreeMap::new(),
        }
    }

    pub fn valid(&self) -> bool {
        (!self.items.is_empty() || self.allow_empty_selection)
            && (!self.allow_empty_selection || self.mode == PaneMode::Switcher)
            && (self.mode != PaneMode::Collapsible || self.items.len() == 1)
            && self.can_select(self.active)
            && self
                .collapsible_symbols
                .as_ref()
                .is_none_or(|symbols| self.mode == PaneMode::Collapsible && symbols.valid())
            && self.tab_strip.divider.as_ref().is_none_or(|divider| {
                !divider.chars().any(char::is_control) && crate::render::text_columns(divider) > 0
            })
            && (self.styled_labels.is_empty() || self.has_header())
            && self.styled_labels.iter().all(|(key, text)| {
                self.items.iter().any(|pane| pane.node.key == *key) && label::valid(text)
            })
    }

    /// Rows reserved for the header at a content width. A styled collapsible
    /// title wraps; every other header keeps one row.
    pub(crate) fn header_rows(&self, width: u16) -> u16 {
        if !self.has_header() {
            return 0;
        }
        wrapped_header_rows(self.wrapped_header().as_ref(), width)
    }

    /// The wrapping title of a styled collapsible pane.
    pub(crate) fn wrapped_header(&self) -> Option<AttributedRichText> {
        (self.mode == PaneMode::Collapsible
            && self
                .items
                .first()
                .is_some_and(|pane| self.styled_labels.contains_key(&pane.node.key)))
        .then(|| self.header(false))
    }

    pub fn can_select(&self, key: Option<Key>) -> bool {
        match key {
            Some(key) => self.items.iter().any(|pane| pane.node.key == key),
            None => self.mode == PaneMode::Collapsible || self.allow_empty_selection,
        }
    }

    pub fn child(&self) -> Option<&Node> {
        let key = self.active?;
        self.items
            .iter()
            .find(|pane| pane.node.key == key)
            .map(|pane| &pane.node)
    }

    pub fn has_header(&self) -> bool {
        self.mode != PaneMode::Switcher
    }

    pub fn retain(&mut self, previous: &Self) {
        if self.mode == previous.mode && self.can_select(previous.active) {
            self.active = previous.active;
        }
    }

    pub fn key(&self, key: &KeySymbol) -> Option<Option<Key>> {
        if self.mode == PaneMode::Collapsible {
            return matches!(key, KeySymbol::Enter | KeySymbol::Character(' '))
                .then(|| self.toggle());
        }
        if self.mode == PaneMode::Tabs {
            let current = self
                .items
                .iter()
                .position(|pane| Some(pane.node.key) == self.active)?;
            let length = self.items.len();
            let index = match key {
                KeySymbol::Left => current.checked_sub(1).unwrap_or(length - 1),
                KeySymbol::Right => (current + 1) % length,
                KeySymbol::Home => 0,
                KeySymbol::End => length - 1,
                _ => return None,
            };
            return Some(Some(self.items[index].node.key));
        }
        None
    }

    pub fn click(&self, x: u16) -> Option<Option<Key>> {
        if self.mode == PaneMode::Collapsible {
            return Some(self.toggle());
        }
        let mut end = 0;
        let divider = self
            .tab_strip
            .divider
            .as_deref()
            .map_or(0, crate::render::text_columns);
        for (index, pane) in self.items.iter().enumerate() {
            if index != 0 {
                end += usize::from(divider);
                if usize::from(x) < end {
                    return None;
                }
            }
            end += usize::from(self.caption_columns(pane));
            if usize::from(x) < end && self.mode == PaneMode::Tabs {
                return Some(Some(pane.node.key));
            }
        }
        None
    }

    /// Width of a tab slot, including its padding.
    fn caption_columns(&self, pane: &Pane) -> u16 {
        match self.styled_labels.get(&pane.node.key) {
            Some(text) => label::lines(text)
                .iter()
                .map(|line| label::columns(line))
                .max()
                .unwrap_or(0)
                .saturating_add(2),
            None => crate::render::text_columns(&title(pane)),
        }
    }

    fn toggle(&self) -> Option<Key> {
        if self.active.is_some() {
            None
        } else {
            self.items.first().map(|pane| pane.node.key)
        }
    }

    pub fn header(&self, focused: bool) -> AttributedRichText {
        let spans = match self.mode {
            PaneMode::Tabs => (self.tab_spans(focused), false),
            PaneMode::Collapsible => self
                .items
                .first()
                .map(|pane| {
                    let expanded = self.active.is_some();
                    let symbol = match (&self.collapsible_symbols, expanded) {
                        (Some(symbols), true) => &symbols.expanded,
                        (Some(symbols), false) => &symbols.collapsed,
                        (None, true) => "▾",
                        (None, false) => "▸",
                    };
                    let style = TextStyle {
                        foreground: focused.then_some(Color::Cyan),
                        bold: focused.then_some(true),
                        ..TextStyle::default()
                    };
                    if let Some(text) = self.styled_labels.get(&pane.node.key) {
                        let mut spans = Vec::new();
                        if !symbol.is_empty() {
                            spans.push(label::plain(format!("{symbol} "), style));
                        }
                        spans.extend(label::with_state(text.clone().into_spans(), style));
                        return (spans, true);
                    }
                    let label = clean_label(pane);
                    let title = if symbol.is_empty() {
                        label.to_owned()
                    } else {
                        format!("{symbol} {label}")
                    };
                    (vec![label::plain(title, style)], false)
                })
                .unwrap_or_default(),
            PaneMode::Switcher => (Vec::new(), false),
        };
        let (spans, wrapped) = spans;
        if wrapped {
            return AttributedRichText::new(spans)
                .with_flow(TextAlign::Start, TextOverflow::Wrap)
                .with_wrap_trim(true);
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(1))
    }

    fn tab_spans(&self, focused: bool) -> Vec<AttributedTextSpan> {
        let mut spans = Vec::new();
        for (index, pane) in self.items.iter().enumerate() {
            if index != 0
                && let Some(divider) = &self.tab_strip.divider
            {
                spans.push(TextSpan::plain(divider).into());
            }
            let active = Some(pane.node.key) == self.active;
            let style = TextStyle {
                foreground: active.then_some(Color::Cyan),
                background: (active && focused).then_some(Color::Indexed(4)),
                bold: active.then_some(true),
            };
            if let Some(text) = self.styled_labels.get(&pane.node.key) {
                let line = label::first_line(text, false);
                let padding = usize::from(
                    self.caption_columns(pane)
                        .saturating_sub(label::columns(&line))
                        .saturating_sub(1),
                );
                let underline = (active && self.tab_strip.active_underline != Underline::None)
                    .then_some(self.tab_strip.active_underline);
                spans.push(label::plain(" ", style));
                spans.extend(label::with_state(line, style).into_iter().map(|mut span| {
                    if let Some(underline) = underline {
                        span.attributes.underline = Some(underline);
                    }
                    span
                }));
                spans.push(label::plain(" ".repeat(padding), style));
            } else if active && self.tab_strip.active_underline != Underline::None {
                spans.push(TextSpan::plain(" ").styled(style).into());
                spans.push(AttributedTextSpan {
                    span: TextSpan::plain(clean_label(pane)).styled(style),
                    attributes: TextAttributeOverrides {
                        underline: Some(self.tab_strip.active_underline),
                        ..TextAttributeOverrides::default()
                    },
                });
                spans.push(TextSpan::plain(" ").styled(style).into());
            } else {
                spans.push(TextSpan::plain(title(pane)).styled(style).into());
            }
        }
        spans
    }
}

pub(crate) fn wrapped_header_rows(header: Option<&AttributedRichText>, width: u16) -> u16 {
    header.map_or(1, |text| text.total_rows(width, None).max(1))
}

fn clean_label(pane: &Pane) -> &str {
    pane.label.split(['\r', '\n']).next().unwrap_or_default()
}

fn title(pane: &Pane) -> String {
    format!(" {} ", clean_label(pane))
}

impl Session {
    pub fn active_pane(&self, key: Key) -> Result<Option<Key>, Error> {
        self.ensure_open()?;
        Ok(self.panes_at(key)?.active)
    }

    pub fn set_active_pane(&mut self, key: Key, active: Option<Key>) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(node) = self.root.as_mut().and_then(|root| root.find_mut(key)) else {
            return Err(Error::InvalidView(ViewError::UnknownComponent(key)));
        };
        let Kind::Panes(panes) = &mut node.kind else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if !panes.can_select(active) {
            return Err(Error::InvalidView(ViewError::InvalidWidget(key)));
        }
        if panes.active == active {
            return Ok(false);
        }
        panes.active = active;
        self.reconcile_focus();
        self.invalidate(Invalidation::Layout);
        self.queue_widget(key, WidgetOutcome::PaneChanged { pane: active });
        Ok(true)
    }

    pub(crate) fn route_pane(&mut self, key: Key, input: &InteractionInput) -> Result<bool, Error> {
        let Ok(panes) = self.panes_at(key) else {
            return Ok(false);
        };
        if !panes.has_header() {
            return Ok(false);
        }
        let selection = match input {
            InteractionInput::Key {
                key,
                phase: KeyPhase::Press | KeyPhase::Repeat,
                modifiers,
            } if *modifiers == Modifiers::default() => panes.key(key),
            InteractionInput::Pointer {
                column,
                row,
                pointer: PointerKind::Down(PointerButton::Left),
                ..
            } => {
                let header = panes.wrapped_header();
                let frame = self.refresh_frame()?;
                let rows = |width| wrapped_header_rows(header.as_ref(), width);
                let Some(x) = pane_header_column(frame, rows, key, *column, *row) else {
                    return Ok(false);
                };
                self.set_focus(Some(key));
                self.panes_at(key)?.click(x)
            }
            _ => None,
        };
        if let Some(active) = selection {
            self.set_active_pane(key, active)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn panes_at(&self, key: Key) -> Result<&Panes, Error> {
        let node = self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        match &node.kind {
            Kind::Panes(panes) => Ok(panes),
            _ => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
        }
    }
}
