//! Keyed content containers with an optional navigable header.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize;

use crate::{
    AttributedRichText, AttributedTextSpan, Color, Error, InteractionInput, Invalidation, Key,
    KeyPhase, KeySymbol, Modifiers, Node, PointerButton, PointerKind, RenderedFrame, Session,
    TextAlign, TextAttributeOverrides, TextOverflow, TextSpan, TextStyle, Underline, ViewError,
    WidgetOutcome, label,
    parts::{Part, PartStyle, WidgetParts},
    view::Kind,
};

/// How a panes node shows its panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaneMode {
    /// A tab strip above the active pane.
    Tabs,
    /// Only the active pane, with no strip.
    Switcher,
    /// Sections that expand and collapse.
    Collapsible,
}

/// One pane of a panes node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    /// The pane's label.
    pub label: String,
    /// The pane's content.
    pub node: Node,
}

/// Additional presentation for the single-row tab strip.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TabStrip {
    /// Text drawn between tabs.
    pub divider: Option<String>,
    /// The underline of the active tab.
    pub active_underline: Underline,
}

/// Longest accepted tab indicator transition.
const MAX_TRACK_DURATION_MS: u32 = 60_000;

/// An indicator row beneath the tab labels that follows the active tab.
///
/// Enabling a track also scrolls the label row horizontally so that the
/// active tab is centered whenever the strip is wider than its viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TabTrack {
    /// Length of the indicator transition on the session clock. Zero moves it immediately.
    pub duration_ms: u32,
    /// The indicator's easing curve.
    pub easing: crate::Easing,
}

impl Default for TabTrack {
    fn default() -> Self {
        Self {
            duration_ms: 300,
            easing: crate::Easing::EaseInOut,
        }
    }
}

impl TabTrack {
    /// A track whose indicator moves over `duration_ms` milliseconds.
    pub fn with_duration_ms(mut self, duration_ms: u32) -> Self {
        self.duration_ms = duration_ms;
        self
    }

    /// Set the indicator's easing curve.
    pub fn with_easing(mut self, easing: crate::Easing) -> Self {
        self.easing = easing;
        self
    }

    fn duration(self) -> Duration {
        Duration::from_millis(u64::from(self.duration_ms))
    }
}

/// An indicator transition, from the range displayed when it started towards the active label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrackMotion {
    from: (usize, usize),
    started: Duration,
}

/// Columns of one tab in the unscrolled strip.
struct TabRange {
    key: Key,
    /// The padded title, which receives pointer selection.
    title: (usize, usize),
    /// The label inside the padding, which the indicator covers.
    label: (usize, usize),
}

/// Leading symbols for the closed and open states of a collapsible pane.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CollapsibleSymbols {
    /// The symbol before a collapsed pane's title.
    pub collapsed: String,
    /// The symbol before an expanded pane's title.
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
    pub(crate) tab_track: Option<TabTrack>,
    pub(crate) track_motion: Option<TrackMotion>,
    pub(crate) collapsible_symbols: Option<CollapsibleSymbols>,
    pub(crate) allow_empty_selection: bool,
    pub(crate) styled_labels: BTreeMap<Key, AttributedRichText>,
}

/// The unscrolled strip column under a pointer on any visible pane header row, including a
/// tab track row.
pub(crate) fn pane_header_column(
    frame: &RenderedFrame,
    key: Key,
    panes: &Panes,
    column: u16,
    row: u16,
) -> Option<u16> {
    if frame.pointer_hits_inset(key, column, row) {
        return None;
    }
    let geometry = frame.widget_geometry(key)?;
    let offset = i32::from(row) - geometry.bounds.y;
    if !(0..i32::from(panes.header_rows(geometry.bounds.width))).contains(&offset)
        || !geometry.clip.contains(i32::from(column), i32::from(row))
    {
        return None;
    }
    let x = u16::try_from(i32::from(column) - geometry.bounds.x).ok()?;
    Some(x.saturating_add(panes.track_scroll(geometry.bounds.width)))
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
            tab_track: None,
            track_motion: None,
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
            && self.tab_track.is_none_or(|track| {
                self.mode == PaneMode::Tabs && track.duration_ms <= MAX_TRACK_DURATION_MS
            })
            && (self.styled_labels.is_empty() || self.has_header())
            && self.styled_labels.iter().all(|(key, text)| {
                self.items.iter().any(|pane| pane.node.key == *key) && label::valid(text)
            })
    }

    /// Rows of the label part of the header at a content width. A styled
    /// collapsible title wraps; every other header label keeps one row.
    pub(crate) fn label_rows(&self, width: u16) -> u16 {
        if !self.has_header() {
            return 0;
        }
        wrapped_header_rows(self.wrapped_header().as_ref(), width)
    }

    /// Rows above the displayed child: the label rows and an optional tab track.
    pub(crate) fn header_rows(&self, width: u16) -> u16 {
        let track = u16::from(self.has_header() && self.tab_track.is_some());
        self.label_rows(width).saturating_add(track)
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
            if self.tab_track.is_some() && previous.tab_track.is_some() {
                self.track_motion = previous.track_motion;
            }
        }
    }

    fn tab_ranges(&self) -> Vec<TabRange> {
        let divider = self
            .tab_strip
            .divider
            .as_deref()
            .map_or(0, crate::render::text_columns);
        let mut end = 0;
        let mut ranges = Vec::with_capacity(self.items.len());
        for (index, pane) in self.items.iter().enumerate() {
            if index != 0 {
                end += usize::from(divider);
            }
            let start = end;
            end += usize::from(self.caption_columns(pane));
            ranges.push(TabRange {
                key: pane.node.key,
                title: (start, end),
                label: (start + 1, end.saturating_sub(1).max(start + 1)),
            });
        }
        ranges
    }

    fn active_range(&self) -> Option<TabRange> {
        let active = self.active?;
        self.tab_ranges()
            .into_iter()
            .find(|range| range.key == active)
    }

    /// The horizontal strip offset that centers the active tab in a track of `width` columns.
    pub(crate) fn track_scroll(&self, width: u16) -> u16 {
        if self.tab_track.is_none() || self.mode != PaneMode::Tabs {
            return 0;
        }
        let ranges = self.tab_ranges();
        let total = ranges.last().map_or(0, |range| range.title.1);
        let width = usize::from(width);
        if total <= width {
            return 0;
        }
        let Some(active) = self
            .active
            .and_then(|key| ranges.iter().find(|range| range.key == key))
        else {
            return 0;
        };
        let center = (active.title.0 + active.title.1) / 2;
        let scroll = center.saturating_sub(width / 2).min(total - width);
        u16::try_from(scroll).unwrap_or(u16::MAX)
    }

    /// The indicator columns in the unscrolled strip at `now`.
    pub(crate) fn indicator(&self, now: Duration, reduced: bool) -> Option<(usize, usize)> {
        let track = self.tab_track?;
        let target = self.active_range()?.label;
        let Some(motion) = self.track_motion.filter(|_| !reduced) else {
            return Some(target);
        };
        let elapsed = now.saturating_sub(motion.started);
        let duration = track.duration();
        if elapsed >= duration {
            return Some(target);
        }
        let eased = track
            .easing
            .apply(elapsed.as_secs_f64() / duration.as_secs_f64());
        let step = |from: usize, to: usize| {
            let (from, to) = (from as f64, to as f64);
            (from + (to - from) * eased).round().max(0.0) as usize
        };
        Some((step(motion.from.0, target.0), step(motion.from.1, target.1)))
    }

    /// Start the indicator transition from the displayed range before `active` is selected.
    fn retarget_track(&mut self, active: Option<Key>, now: Duration, reduced: bool) {
        let Some(track) = self.tab_track else {
            return;
        };
        let from = self.indicator(now, reduced);
        self.track_motion = from
            .filter(|_| !reduced && track.duration_ms > 0 && active.is_some())
            .map(|from| TrackMotion { from, started: now });
    }

    /// Finish an elapsed indicator transition. Returns whether the track must be repainted.
    pub(crate) fn advance_track(&mut self, now: Duration, reduced: bool) -> bool {
        let (Some(track), Some(motion)) = (self.tab_track, self.track_motion) else {
            return false;
        };
        if reduced || now.saturating_sub(motion.started) >= track.duration() {
            self.track_motion = None;
        }
        true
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
        if self.mode != PaneMode::Tabs {
            return None;
        }
        let x = usize::from(x);
        self.tab_ranges()
            .into_iter()
            .find(|range| range.title.0 <= x && x < range.title.1)
            .map(|range| Some(range.key))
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
        self.header_parts(focused, None, false)
    }

    /// The header with stylesheet parts layered over the active tab.
    pub(crate) fn header_parts(
        &self,
        focused: bool,
        parts: Option<&WidgetParts>,
        no_color: bool,
    ) -> AttributedRichText {
        let active = parts.and_then(|parts| parts.get(Part::TabActive));
        let spans = match self.mode {
            PaneMode::Tabs => (self.tab_spans(focused, active, no_color), false),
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

    /// Tab captions, with a `tab-active` part layered over the active tab's
    /// default paint, including its padding and any underline. Without
    /// colour, the focused strip's active tab is shown in reverse video,
    /// since its focus background would be lost.
    fn tab_spans(
        &self,
        focused: bool,
        part: Option<PartStyle>,
        no_color: bool,
    ) -> Vec<AttributedTextSpan> {
        let mut spans = Vec::new();
        for (index, pane) in self.items.iter().enumerate() {
            if index != 0
                && let Some(divider) = &self.tab_strip.divider
            {
                spans.push(TextSpan::plain(divider).into());
            }
            let active = Some(pane.node.key) == self.active;
            let start = spans.len();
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
            if active && part.is_some() {
                let caption = spans.split_off(start);
                spans.extend(PartStyle::paint_over(part, caption));
            }
            if active && focused && no_color {
                for span in &mut spans[start..] {
                    span.attributes.reverse = Some(true);
                }
            }
        }
        spans
    }
}

/// The tab track row: a dim bar with a highlighted run under the indicator columns.
///
/// Cells beside the highlight use half bars, so the highlight reads as a separate segment.
/// The `tab-track` part layers over the bar and the `tab-indicator` part over the highlight.
pub(crate) fn track_bar(
    width: u16,
    indicator: Option<(i64, i64)>,
    parts: Option<&WidgetParts>,
) -> AttributedRichText {
    const BAR: &str = "━";
    let part = |part| parts.and_then(|parts| parts.get(part));
    let track = PartStyle::layer(
        part(Part::TabTrack),
        PartStyle::from(TextStyle {
            foreground: Some(Color::Indexed(8)),
            ..TextStyle::default()
        }),
    );
    let highlight = PartStyle::layer(
        part(Part::TabIndicator),
        PartStyle::from(TextStyle {
            foreground: Some(Color::Cyan),
            ..TextStyle::default()
        }),
    );
    let (start, end) = indicator
        .filter(|(start, end)| start < end)
        .unwrap_or((i64::MIN, i64::MIN));
    let mut spans: Vec<(String, PartStyle)> = Vec::new();
    for x in 0..i64::from(width) {
        let (symbol, style) = if (start..end).contains(&x) {
            (BAR, highlight)
        } else if start != i64::MIN && x + 1 == start {
            ("╸", track)
        } else if start != i64::MIN && x == end {
            ("╺", track)
        } else {
            (BAR, track)
        };
        match spans.last_mut() {
            Some((text, last)) if *last == style => text.push_str(symbol),
            _ => spans.push((symbol.to_owned(), style)),
        }
    }
    AttributedRichText::new(
        spans
            .into_iter()
            .map(|(text, style)| style.span(text))
            .collect(),
    )
    .with_flow(TextAlign::Start, TextOverflow::Clip)
    .with_viewport(0, 0, Some(1))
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
    /// The active pane of the panes node `key`.
    pub fn active_pane(&self, key: Key) -> Result<Option<Key>, Error> {
        self.ensure_open()?;
        Ok(self.panes_at(key)?.active)
    }

    /// Make `active` the active pane of the panes node `key`. Returns whether it changed.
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
        panes.retarget_track(active, self.scheduler.now(), self.timeline.reduced_motion);
        panes.active = active;
        self.has_widget_motion |= panes.track_motion.is_some();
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
                self.refresh_frame()?;
                let frame = self.frame.as_ref().expect("refreshed frame");
                let Some(x) = pane_header_column(frame, key, self.panes_at(key)?, *column, *row)
                else {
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

    /// Show every tab indicator at its destination, as after a resize.
    pub(crate) fn settle_tab_tracks(&mut self) {
        fn settle(node: &mut Node) {
            if let Kind::Panes(panes) = &mut node.kind {
                panes.track_motion = None;
            }
            node.visit_children_mut(settle);
        }
        if let Some(root) = &mut self.root {
            settle(root);
        }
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
