//! Structural widgets shared by application shells.

use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use crate::{
    ActionId, Error, Invalidation, Key, KeyBinding, KeySymbol, RichText, Session, Shortcut,
    TextOverflow, TextSpan, TextStyle, TextTarget, ViewError, view::Kind,
};

/// Initial height and pointer behavior for a session header.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HeaderOptions {
    pub tall: bool,
    pub expand_on_click: bool,
}

/// A visible action at the start of a session header.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderAction {
    pub label: String,
    pub action: ActionId,
}

impl HeaderAction {
    pub(crate) fn valid(&self) -> bool {
        !self.label.trim().is_empty() && !self.label.chars().any(char::is_control)
    }
}

/// Presentation options for a footer that displays key bindings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FooterOptions {
    pub animated_scroll: bool,
}

/// Density and alias options for footer hints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FooterPresentation {
    pub compact: bool,
    pub deduplicate_actions: bool,
}

/// A shared description for consecutive, visible footer actions.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FooterGroup {
    pub label: String,
    pub actions: Vec<ActionId>,
    #[serde(default)]
    pub compact: bool,
}

/// A shortcut pinned to the footer as a command palette entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FooterPalette {
    pub shortcut: Shortcut,
    pub label: Option<String>,
    pub key_display: Option<String>,
}

impl FooterPalette {
    fn display(&self, hint: &KeyHint) -> RichText {
        let chord = self
            .key_display
            .as_deref()
            .unwrap_or(&hint.text[..hint.chord_len]);
        let label = self.label.as_deref().unwrap_or_else(|| {
            hint.text[hint.chord_len + 1..]
                .lines()
                .next()
                .filter(|label| !label.is_empty())
                .unwrap_or("palette")
        });
        let mut spans = vec![hint.mark(TextSpan::plain(chord).styled(TextStyle {
            bold: Some(true),
            ..TextStyle::default()
        }))];
        if !label.is_empty() {
            spans.push(hint.mark(TextSpan::plain(format!(" {label}"))));
        }
        one_line(spans)
    }

    fn valid(&self) -> bool {
        self.label
            .iter()
            .chain(self.key_display.iter())
            .all(|text| !text.chars().any(char::is_control))
            && self
                .key_display
                .as_ref()
                .is_none_or(|text| !text.trim().is_empty())
    }
}

const FOOTER_SCROLL_DURATION: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FooterMotion {
    pub from: u16,
    pub to: u16,
    pub started: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Footer {
    pub options: FooterOptions,
    pub presentation: FooterPresentation,
    pub groups: Vec<FooterGroup>,
    pub palette: Option<FooterPalette>,
    pub motion: Option<FooterMotion>,
}

impl Footer {
    pub(crate) fn display(&self, hints: &[KeyHint]) -> (RichText, Option<RichText>) {
        let pinned = self.palette.as_ref().and_then(|palette| {
            hints
                .iter()
                .find(|hint| hint.shortcut == palette.shortcut)
                .map(|hint| (palette, hint))
        });
        let text = footer_text(
            hints,
            self.presentation,
            &self.groups,
            pinned.map(|(_, hint)| hint.action),
        );
        (text, pinned.map(|(palette, hint)| palette.display(hint)))
    }

    pub(crate) fn valid(&self) -> bool {
        let mut actions = HashSet::new();
        self.groups.iter().all(|group| {
            group.actions.len() >= 2
                && !group.label.trim().is_empty()
                && !group.label.chars().any(char::is_control)
                && group.actions.iter().all(|&action| actions.insert(action))
        }) && self.palette.as_ref().is_none_or(FooterPalette::valid)
    }

    pub(crate) fn advance(&mut self, current: &mut u16, now: Duration, reduced: bool) -> bool {
        let Some(motion) = self.motion else {
            return false;
        };
        let elapsed = now.saturating_sub(motion.started);
        let next = if reduced || elapsed >= FOOTER_SCROLL_DURATION {
            self.motion = None;
            motion.to
        } else {
            let fraction = elapsed.as_secs_f64() / FOOTER_SCROLL_DURATION.as_secs_f64();
            let eased = crate::Easing::EaseOut.apply(fraction);
            let distance = f64::from(motion.to) - f64::from(motion.from);
            (f64::from(motion.from) + distance * eased).round() as u16
        };
        std::mem::replace(current, next) != next
    }

    pub(crate) fn clamp_motion(&mut self, max: u16, current: u16, now: Duration) {
        if let Some(motion) = self.motion
            && (motion.from > max || motion.to > max)
        {
            let to = motion.to.min(max);
            self.motion = (current != to).then_some(FooterMotion {
                from: current,
                to,
                started: now,
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Header {
    pub options: HeaderOptions,
    pub tall: bool,
    pub action: Option<HeaderAction>,
}

impl Header {
    pub(crate) fn rows(&self) -> u16 {
        if self.tall { 3 } else { 1 }
    }

    pub(crate) fn display(&self, title: &str, subtitle: &str) -> RichText {
        let mut text = Chrome::Header.display(0, title, subtitle, &[]);
        if let Some(action) = &self.action {
            let icon = TextSpan::plain(&action.label).targeted(TextTarget::Action(action.action));
            if !title.is_empty() || !subtitle.is_empty() {
                text.spans.insert(0, TextSpan::plain(" "));
            }
            text.spans.insert(0, icon);
        }
        text
    }
}

impl Session {
    /// Read the mounted header's current height mode.
    pub fn header_tall(&self, key: Key) -> Result<bool, Error> {
        self.ensure_open()?;
        match self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .map(|node| &node.kind)
        {
            Some(Kind::Header(header)) => Ok(header.tall),
            Some(_) => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
            None => Err(Error::InvalidView(ViewError::UnknownComponent(key))),
        }
    }

    /// Set the header height mode, returning whether its layout changed.
    pub fn set_header_tall(&mut self, key: Key, tall: bool) -> Result<bool, Error> {
        self.ensure_open()?;
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let Kind::Header(header) = &mut node.kind else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if header.tall == tall {
            return Ok(false);
        }
        header.tall = tall;
        self.invalidate(Invalidation::Layout);
        Ok(true)
    }
}

pub(crate) struct KeyHint {
    text: String,
    chord_len: usize,
    action: ActionId,
    shortcut: Shortcut,
    /// False for a listed-unavailable winner: it is shown dimmed and never
    /// carries a dispatch target.
    available: bool,
}

impl KeyHint {
    pub(crate) fn new(binding: &KeyBinding, available: bool) -> Self {
        let chord = chord_label(&binding.shortcut);
        Self {
            text: format!("{chord} {}", binding.label),
            chord_len: chord.len(),
            action: binding.action,
            shortcut: binding.shortcut.clone(),
            available,
        }
    }

    /// Applies the hint's dispatch target, or the unavailable styling.
    fn mark(&self, span: TextSpan) -> TextSpan {
        if self.available {
            span.targeted(TextTarget::Action(self.action))
        } else {
            let style = TextStyle {
                foreground: Some(crate::Color::Indexed(8)),
                ..span.style
            };
            span.styled(style)
        }
    }

    pub(crate) fn visible(&self) -> bool {
        self.text.len() > self.chord_len + 1
    }
}

/// Built-in chrome components. New presentations may be added, so matches
/// outside this crate need a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Chrome {
    Header,
    Footer,
    KeyPanel {
        rows: u16,
    },
    HelpPanel {
        rows: u16,
    },
    /// A key panel, or a help panel when `help` is set, that groups the active
    /// bindings into a scrollable table with namespace headings.
    BindingTable {
        rows: u16,
        help: bool,
    },
    Separator,
    Placeholder(String),
    Digits(i64),
    Welcome {
        title: String,
        subtitle: String,
    },
}

impl Chrome {
    pub(crate) fn rows(&self) -> u16 {
        match self {
            Self::KeyPanel { rows }
            | Self::HelpPanel { rows }
            | Self::BindingTable { rows, .. } => *rows,
            Self::Digits(_) => 3,
            Self::Welcome { .. } => 2,
            _ => 1,
        }
    }

    pub(crate) fn display(
        &self,
        width: u16,
        title: &str,
        subtitle: &str,
        hints: &[KeyHint],
    ) -> RichText {
        let bold = TextStyle {
            bold: Some(true),
            ..TextStyle::default()
        };
        let spans = match self {
            Self::Header => {
                let mut spans = vec![TextSpan::plain(title).styled(bold)];
                if !subtitle.is_empty() {
                    spans.push(TextSpan::plain(format!(" — {subtitle}")).styled(TextStyle {
                        bold: Some(false),
                        ..TextStyle::default()
                    }));
                }
                spans
            }
            Self::Footer => return footer_text(hints, FooterPresentation::default(), &[], None),
            Self::KeyPanel { .. } | Self::HelpPanel { .. } | Self::BindingTable { .. } => {
                let lines: Vec<_> = hints
                    .iter()
                    .filter(|hint| hint.visible())
                    .map(|hint| hint.text.as_str())
                    .collect();
                vec![TextSpan::plain(lines.join("\n"))]
            }
            Self::Separator => vec![TextSpan::plain("─".repeat(usize::from(width)))],
            Self::Placeholder(text) => vec![TextSpan::plain(text).styled(TextStyle {
                foreground: Some(crate::Color::Indexed(8)),
                ..TextStyle::default()
            })],
            Self::Digits(value) => vec![TextSpan::plain(digits(*value)).styled(bold)],
            Self::Welcome { title, subtitle } => vec![
                TextSpan::plain(title).styled(bold),
                TextSpan::plain("\n"),
                TextSpan::plain(subtitle),
            ],
        };
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(self.rows()),
            ..RichText::default()
        }
    }
}

/// The compact chord text used by key hints and binding tables.
pub(crate) fn chord_label(shortcut: &Shortcut) -> String {
    let modifiers = shortcut.modifiers;
    let mut chord = String::new();
    for (enabled, prefix) in [
        (modifiers.control, "Ctrl+"),
        (modifiers.alt, "Alt+"),
        (modifiers.shift, "Shift+"),
        (modifiers.super_key, "Super+"),
        (modifiers.hyper, "Hyper+"),
        (modifiers.meta, "Meta+"),
    ] {
        if enabled {
            chord.push_str(prefix);
        }
    }
    match &shortcut.key {
        KeySymbol::Character(' ') => chord.push_str("Space"),
        KeySymbol::Character(ch) => chord.push(*ch),
        KeySymbol::Function(number) => chord.push_str(&format!("F{number}")),
        other => chord.push_str(&format!("{other:?}")),
    }
    chord
}

fn footer_text(
    hints: &[KeyHint],
    presentation: FooterPresentation,
    groups: &[FooterGroup],
    pinned_action: Option<ActionId>,
) -> RichText {
    let groups_by_action: HashMap<_, _> = groups
        .iter()
        .enumerate()
        .flat_map(|(index, group)| group.actions.iter().map(move |&action| (action, index)))
        .collect();
    let group_index = |hint: &KeyHint| groups_by_action.get(&hint.action).copied();
    let mut seen = HashSet::new();
    let hints: Vec<_> = hints
        .iter()
        .filter(|hint| hint.visible() && Some(hint.action) != pinned_action)
        .filter(|hint| {
            let deduplicate = presentation.deduplicate_actions || group_index(hint).is_some();
            !deduplicate || seen.insert(hint.action)
        })
        .collect();
    let mut spans = Vec::new();
    let gap = if presentation.compact { " " } else { "  " };
    let bold = TextStyle {
        bold: Some(true),
        ..TextStyle::default()
    };
    for run in hints.chunk_by(|left, right| {
        group_index(left).is_some_and(|index| Some(index) == group_index(right))
    }) {
        if !spans.is_empty() {
            spans.push(TextSpan::plain(gap));
        }
        let hint = run[0];
        if let Some(index) = group_index(hint).filter(|_| run.len() > 1) {
            let group = &groups[index];
            let key_gap = if group.compact { " " } else { "  " };
            for (index, hint) in run.iter().enumerate() {
                if index > 0 {
                    spans.push(TextSpan::plain(key_gap));
                }
                spans.push(hint.mark(TextSpan::plain(&hint.text[..hint.chord_len]).styled(bold)));
            }
            spans.push(TextSpan::plain(format!(" {}", group.label)));
            continue;
        }
        let (chord, label) = hint.text.split_at(hint.chord_len);
        let label = label.lines().next().unwrap_or("");
        if presentation.compact {
            spans.push(hint.mark(TextSpan::plain(chord).styled(bold)));
            spans.push(hint.mark(TextSpan::plain(label)));
        } else {
            spans.push(hint.mark(TextSpan::plain(format!("{chord}{label}"))));
        }
    }
    one_line(spans)
}

fn one_line(spans: Vec<TextSpan>) -> RichText {
    RichText {
        spans,
        overflow: TextOverflow::Clip,
        rows: Some(1),
        ..RichText::default()
    }
}

fn digits(value: i64) -> String {
    const GLYPHS: [[&str; 3]; 11] = [
        ["┌─┐", "│ │", "└─┘"],
        [" ╷ ", " │ ", " ╵ "],
        ["╶─┐", "┌─┘", "└─╴"],
        ["╶─┐", " ─┤", "╶─┘"],
        ["╷ ╷", "└─┤", "  ╵"],
        ["┌─╴", "└─┐", "╶─┘"],
        ["┌─╴", "├─┐", "└─┘"],
        ["╶─┐", "  │", "  ╵"],
        ["┌─┐", "├─┤", "└─┘"],
        ["┌─┐", "└─┤", "╶─┘"],
        ["   ", "───", "   "],
    ];
    let source = value.to_string();
    let lines: Vec<String> = (0..3)
        .map(|row| {
            source
                .bytes()
                .map(|byte| {
                    let index = if byte == b'-' {
                        10
                    } else {
                        usize::from(byte - b'0')
                    };
                    GLYPHS[index][row]
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    lines.join("\n")
}

/// Laid-out binding-table glyphs with their inline attributes.
pub(crate) type TableGlyphs = Vec<(crate::TextGlyph<'static>, crate::TextAttributeOverrides)>;

fn table_keys(row: &crate::BindingTableRow) -> String {
    row.keys.join(" ")
}

/// Unavailable rows are dimmed, as upstream draws disabled bindings.
fn unavailable_dim(row: &crate::BindingTableRow) -> crate::TextAttributeOverrides {
    crate::TextAttributeOverrides {
        dim: (!row.available).then_some(true),
        ..crate::TextAttributeOverrides::default()
    }
}

fn table_description(row: &crate::BindingTableRow) -> crate::AttributedRichText {
    let mut spans = row.description.clone().into_spans();
    if !row.available {
        for span in &mut spans {
            span.attributes.dim = Some(true);
        }
    }
    if let Some(tooltip) = &row.tooltip {
        let described = spans.iter().any(|span| !span.span.text.is_empty());
        spans.push(crate::AttributedTextSpan {
            span: TextSpan::plain(if described {
                format!(" {tooltip}")
            } else {
                tooltip.clone()
            }),
            attributes: crate::TextAttributeOverrides {
                dim: Some(true),
                ..crate::TextAttributeOverrides::default()
            },
        });
    }
    crate::AttributedRichText::new(spans).with_wrap_trim(true)
}

fn table_key_columns(sections: &[crate::BindingTableSection]) -> u16 {
    sections
        .iter()
        .flat_map(|section| &section.rows)
        .map(|row| crate::render::text_columns(&table_keys(row)))
        .max()
        .unwrap_or(0)
}

/// The single-line width of a binding table, used for intrinsic sizing.
pub(crate) fn binding_table_columns(sections: &[crate::BindingTableSection]) -> u16 {
    let keys = table_key_columns(sections);
    sections
        .iter()
        .flat_map(|section| {
            let heading = section
                .heading
                .as_deref()
                .map_or(0, crate::render::text_columns);
            section
                .rows
                .iter()
                .map(move |row| {
                    let description = table_description(row);
                    keys.saturating_add(1)
                        .saturating_add(crate::render::span_columns(&description.as_text().spans))
                })
                .chain(std::iter::once(heading))
        })
        .max()
        .unwrap_or(0)
}

/// Lay out namespace headings, a chord column and wrapped descriptions.
///
/// Rows are relative to the first table row and are not clipped vertically.
pub(crate) fn binding_table_layout(
    sections: &[crate::BindingTableSection],
    width: u16,
) -> (TableGlyphs, u16) {
    let owned = |(glyph, attributes): (crate::TextGlyph<'_>, crate::TextAttributeOverrides),
                 column: u16,
                 row: u16| {
        (
            crate::TextGlyph {
                column: glyph.column + column,
                row: glyph.row + row,
                text: glyph.text,
                width: glyph.width,
                style: glyph.style,
                target: None,
            },
            attributes,
        )
    };
    let keys = table_key_columns(sections).min(width);
    let description_width = width.saturating_sub(keys.saturating_add(1));
    let mut glyphs = Vec::new();
    let mut row = 0u16;
    for section in sections {
        if let Some(heading) = &section.heading {
            let heading = crate::AttributedRichText::from(RichText::new(vec![
                TextSpan::plain(heading.clone()).styled(TextStyle {
                    bold: Some(true),
                    ..TextStyle::default()
                }),
            ]))
            .with_wrap_trim(true);
            let laid_out = heading.layout(width, u16::MAX, None);
            let rows = laid_out.last().map_or(1, |glyph| glyph.0.row + 1);
            glyphs.extend(laid_out.into_iter().map(|glyph| owned(glyph, 0, row)));
            row = row.saturating_add(rows);
        }
        for entry in &section.rows {
            let chord = crate::AttributedRichText::new(vec![crate::AttributedTextSpan {
                span: TextSpan::plain(table_keys(entry)),
                attributes: unavailable_dim(entry),
            }])
            .with_flow(crate::TextAlign::Start, TextOverflow::Clip);
            glyphs.extend(
                chord
                    .layout(keys, 1, None)
                    .into_iter()
                    .map(|glyph| owned(glyph, 0, row)),
            );
            let mut rows = 1;
            if description_width > 0 {
                let description = table_description(entry);
                let laid_out = description.layout(description_width, u16::MAX, None);
                rows = laid_out.last().map_or(1, |glyph| glyph.0.row + 1);
                glyphs.extend(
                    laid_out
                        .into_iter()
                        .map(|glyph| owned(glyph, keys + 1, row)),
                );
            }
            row = row.saturating_add(rows);
        }
    }
    (glyphs, row)
}
