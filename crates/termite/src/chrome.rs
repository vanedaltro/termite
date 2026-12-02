//! Structural widgets shared by application shells.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU16,
    time::Duration,
};

use crate::{
    ActionId, AttributedRichText, AttributedTextSpan, ClockFormat, Error, Invalidation, Key,
    KeyBinding, KeySymbol, RichText, Session, Shortcut, TextAttributeOverrides, TextOverflow,
    TextSpan, TextStyle, TextTarget, ViewError, WallTime, structural::digits_layout, view::Kind,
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

/// Colors, weight and inline attributes laid over a header or footer run.
///
/// Unset fields keep the run's default presentation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChromeTextStyle {
    pub style: TextStyle,
    pub attributes: TextAttributeOverrides,
}

impl ChromeTextStyle {
    pub fn new(style: TextStyle) -> Self {
        Self {
            style,
            ..Self::default()
        }
    }

    pub fn with_attributes(mut self, attributes: TextAttributeOverrides) -> Self {
        self.attributes = attributes;
        self
    }

    fn over(self, base: TextStyle) -> TextStyle {
        TextStyle {
            foreground: self.style.foreground.or(base.foreground),
            background: self.style.background.or(base.background),
            bold: self.style.bold.or(base.bold),
        }
    }
}

/// Opt-in styles for the resolved header title and subtitle.
///
/// The text is still the literal session or screen value. The separator in
/// front of the subtitle takes the subtitle colors but not its inline attributes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeaderTitleStyles {
    pub title: ChromeTextStyle,
    pub subtitle: ChromeTextStyle,
}

/// Style and horizontal padding for the shortcut or description of a footer hint.
///
/// Padding cells take the run's colors and pointer target but not its inline attributes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FooterRunStyle {
    pub text: ChromeTextStyle,
    pub padding_left: u16,
    pub padding_right: u16,
}

impl FooterRunStyle {
    pub fn new(text: ChromeTextStyle) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }

    pub fn with_padding(mut self, left: u16, right: u16) -> Self {
        self.padding_left = left;
        self.padding_right = right;
        self
    }

    fn push(
        self,
        spans: &mut Vec<AttributedTextSpan>,
        text: &str,
        base: TextStyle,
        target: Option<TextTarget>,
    ) {
        let style = self.text.over(base);
        let padding = |columns: u16| TextSpan {
            text: " ".repeat(usize::from(columns)),
            style,
            target: target.clone(),
        };
        if self.padding_left > 0 {
            spans.push(padding(self.padding_left).into());
        }
        spans.push(AttributedTextSpan {
            span: TextSpan {
                text: text.to_owned(),
                style,
                target: target.clone(),
            },
            attributes: self.text.attributes,
        });
        if self.padding_right > 0 {
            spans.push(padding(self.padding_right).into());
        }
    }
}

/// Opt-in, independent presentation for footer shortcuts and their descriptions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FooterHintStyles {
    pub key: FooterRunStyle,
    pub description: FooterRunStyle,
}

/// A right-hand header slot that displays wall time or stays blank.
///
/// The slot is reserved at its width before the title is measured, so a blank
/// slot leaves the title and leading action with the same bounds as a clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderClock {
    pub format: ClockFormat,
    pub width: NonZeroU16,
    pub show: bool,
}

impl Default for HeaderClock {
    /// A ten-column slot showing `%X`.
    fn default() -> Self {
        Self {
            format: ClockFormat::default(),
            width: Self::DEFAULT_WIDTH,
            show: true,
        }
    }
}

impl HeaderClock {
    pub const DEFAULT_WIDTH: NonZeroU16 = NonZeroU16::new(10).expect("nonzero");

    /// A displayed clock with the given format in the default slot width.
    pub fn new(format: ClockFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    /// A reserved slot that displays nothing.
    pub fn blank() -> Self {
        Self {
            show: false,
            ..Self::default()
        }
    }

    pub fn with_format(mut self, format: ClockFormat) -> Self {
        self.format = format;
        self
    }

    pub fn with_width(mut self, width: NonZeroU16) -> Self {
        self.width = width;
        self
    }

    pub fn shown(mut self, show: bool) -> Self {
        self.show = show;
        self
    }

    /// The text this clock displays at `time`, or `None` for a blank slot.
    pub fn text(&self, time: &WallTime) -> Option<String> {
        self.show.then(|| self.format.format(time))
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
    fn display(&self, hint: &KeyHint, styles: Option<&FooterHintStyles>) -> AttributedRichText {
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
        let target = TextTarget::Action(hint.action);
        if let Some(styles) = styles {
            let mut spans = Vec::new();
            styles
                .key
                .push(&mut spans, chord, BOLD, Some(target.clone()));
            if !label.is_empty() {
                styles
                    .description
                    .push(&mut spans, label, TextStyle::default(), Some(target));
            }
            return attributed_line(spans);
        }
        let mut spans = vec![
            TextSpan::plain(chord)
                .styled(TextStyle {
                    bold: Some(true),
                    ..TextStyle::default()
                })
                .targeted(target.clone()),
        ];
        if !label.is_empty() {
            spans.push(TextSpan::plain(format!(" {label}")).targeted(target));
        }
        one_line(spans).into()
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
    pub hint_styles: Option<FooterHintStyles>,
    pub motion: Option<FooterMotion>,
}

impl Footer {
    pub(crate) fn display(
        &self,
        hints: &[KeyHint],
    ) -> (AttributedRichText, Option<AttributedRichText>) {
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
            self.hint_styles.as_ref(),
        );
        let styles = self.hint_styles.as_ref();
        (
            text,
            pinned.map(|(palette, hint)| palette.display(hint, styles)),
        )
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
    pub styles: Option<HeaderTitleStyles>,
    /// The clock slot as submitted, which decides whether runtime changes persist.
    pub submitted_clock: Option<HeaderClock>,
    pub clock: Option<HeaderClock>,
}

impl Header {
    pub(crate) fn rows(&self) -> u16 {
        if self.tall { 3 } else { 1 }
    }

    /// Columns reserved on the right for the clock slot.
    pub(crate) fn clock_columns(&self) -> u16 {
        self.clock.as_ref().map_or(0, |clock| clock.width.get())
    }

    /// The header line, optionally after a break that moves it to a tall header's middle row.
    pub(crate) fn display(
        &self,
        title: &str,
        subtitle: &str,
        leading_break: bool,
    ) -> AttributedRichText {
        let mut text = Chrome::Header.display(0, title, subtitle, &[]);
        if self.clock.is_some() {
            text.overflow = TextOverflow::Ellipsis;
        }
        let fields = std::mem::take(&mut text.spans);
        let mut spans: Vec<AttributedTextSpan> = Vec::with_capacity(fields.len() + 3);
        if leading_break {
            spans.push(TextSpan::plain("\n").into());
        }
        if let Some(action) = &self.action {
            let icon = TextSpan::plain(&action.label).targeted(TextTarget::Action(action.action));
            spans.push(icon.into());
            if !title.is_empty() || !subtitle.is_empty() {
                spans.push(TextSpan::plain(" ").into());
            }
        }
        // The title is always the first field and the subtitle, when shown, the second.
        let styles = self.styles.map(|styles| [styles.title, styles.subtitle]);
        for (index, mut span) in fields.into_iter().enumerate() {
            let Some(style) = styles.and_then(|styles| styles.get(index).copied()) else {
                spans.push(span.into());
                continue;
            };
            span.style = style.over(span.style);
            // The separator takes the subtitle colors but not its inline attributes.
            if index == 1
                && let Some(subtitle) = span.text.strip_prefix(SUBTITLE_SEPARATOR)
            {
                let text = subtitle.to_owned();
                span.text = SUBTITLE_SEPARATOR.to_owned();
                spans.push(span.clone().into());
                span.text = text;
            }
            spans.push(AttributedTextSpan {
                span,
                attributes: style.attributes,
            });
        }
        AttributedRichText::new(spans)
            .with_flow(text.align, text.overflow)
            .with_viewport(text.scroll_x, text.scroll_y, text.rows)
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

    /// Read the clock slot of a header in the active screen.
    pub fn header_clock(&self, key: Key) -> Result<Option<HeaderClock>, Error> {
        self.ensure_open()?;
        match self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .map(|node| &node.kind)
        {
            Some(Kind::Header(header)) => Ok(header.clock.clone()),
            Some(_) => Err(Error::InvalidView(ViewError::UnsupportedProperty(key))),
            None => Err(Error::InvalidView(ViewError::UnknownComponent(key))),
        }
    }

    /// Replace or remove the clock slot of a header in the active screen,
    /// returning whether it changed. The change lasts until the header unmounts
    /// or a submission supplies a different clock.
    pub fn set_header_clock(
        &mut self,
        key: Key,
        clock: impl Into<Option<HeaderClock>>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        let clock = clock.into();
        let node = self
            .root
            .as_mut()
            .and_then(|root| root.find_mut(key))
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key)))?;
        let Kind::Header(header) = &mut node.kind else {
            return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)));
        };
        if header.clock == clock {
            return Ok(false);
        }
        let slot = |clock: &Option<HeaderClock>| clock.as_ref().map(|clock| clock.width);
        let invalidation = if slot(&header.clock) == slot(&clock) {
            Invalidation::Paint
        } else {
            Invalidation::Layout
        };
        header.clock = clock;
        self.invalidate(invalidation);
        Ok(true)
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
}

impl KeyHint {
    pub(crate) fn visible(&self) -> bool {
        self.text.len() > self.chord_len + 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chrome {
    Header,
    Footer,
    KeyPanel {
        rows: u16,
    },
    HelpPanel {
        rows: u16,
    },
    Separator,
    Placeholder(String),
    Digits(i64),
    Welcome {
        title: String,
        subtitle: String,
    },
    /// An oriented line with a configurable stroke.
    Rule(crate::Rule),
    /// Large digits showing a formatted string, which is retained exactly.
    FormattedDigits(String),
    /// Dots animated on the session clock, or a static label under reduced
    /// motion, centered in the clipped content box.
    LoadingIndicator,
}

impl Chrome {
    pub(crate) fn rows(&self) -> u16 {
        match self {
            Self::KeyPanel { rows } | Self::HelpPanel { rows } => *rows,
            Self::Digits(_) | Self::FormattedDigits(_) => 3,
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
                    spans.push(
                        TextSpan::plain(format!("{SUBTITLE_SEPARATOR}{subtitle}")).styled(
                            TextStyle {
                                bold: Some(false),
                                ..TextStyle::default()
                            },
                        ),
                    );
                }
                spans
            }
            Self::Footer => {
                return footer_text(hints, FooterPresentation::default(), &[], None, None)
                    .into_text();
            }
            Self::KeyPanel { .. } | Self::HelpPanel { .. } => {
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
            Self::Digits(value) => {
                vec![TextSpan::plain(digits_layout(&value.to_string(), false).text).styled(bold)]
            }
            Self::FormattedDigits(text) => vec![TextSpan::plain(digits_layout(text, false).text)],
            Self::Rule(rule) => {
                let length = match rule.orientation {
                    crate::RuleOrientation::Horizontal => usize::from(width),
                    crate::RuleOrientation::Vertical => 1,
                };
                vec![TextSpan::plain(rule.glyph().to_string().repeat(length))]
            }
            Self::Welcome { title, subtitle } => vec![
                TextSpan::plain(title).styled(bold),
                TextSpan::plain("\n"),
                TextSpan::plain(subtitle),
            ],
            // Measured by its widest presentation, the reduced-motion label.
            Self::LoadingIndicator => vec![TextSpan::plain(crate::loading::STATIC_LABEL)],
        };
        RichText {
            spans,
            overflow: TextOverflow::Clip,
            rows: Some(self.rows()),
            ..RichText::default()
        }
    }
}

/// The chord text that key hints display for a shortcut, such as `Ctrl+q`.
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
    let key = match &shortcut.key {
        KeySymbol::Character(' ') => "Space".to_owned(),
        KeySymbol::Character(ch) => ch.to_string(),
        KeySymbol::Function(number) => format!("F{number}"),
        other => format!("{other:?}"),
    };
    chord.push_str(&key);
    chord
}

pub(crate) fn format_hints(bindings: &[KeyBinding]) -> Vec<KeyHint> {
    let mut output = Vec::new();
    for binding in bindings {
        let chord = chord_label(&binding.shortcut);
        output.push(KeyHint {
            text: format!("{chord} {}", binding.label),
            chord_len: chord.len(),
            action: binding.action,
            shortcut: binding.shortcut.clone(),
        });
    }
    output
}

fn footer_text(
    hints: &[KeyHint],
    presentation: FooterPresentation,
    groups: &[FooterGroup],
    pinned_action: Option<ActionId>,
    styles: Option<&FooterHintStyles>,
) -> AttributedRichText {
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
    let mut spans: Vec<AttributedTextSpan> = Vec::new();
    let gap = if presentation.compact { " " } else { "  " };
    for run in hints.chunk_by(|left, right| {
        group_index(left).is_some_and(|index| Some(index) == group_index(right))
    }) {
        if !spans.is_empty() {
            spans.push(TextSpan::plain(gap).into());
        }
        let hint = run[0];
        if let Some(index) = group_index(hint).filter(|_| run.len() > 1) {
            let group = &groups[index];
            let key_gap = if group.compact { " " } else { "  " };
            for (index, hint) in run.iter().enumerate() {
                if index > 0 {
                    spans.push(TextSpan::plain(key_gap).into());
                }
                let chord = &hint.text[..hint.chord_len];
                let target = TextTarget::Action(hint.action);
                match styles {
                    Some(styles) => styles.key.push(&mut spans, chord, BOLD, Some(target)),
                    None => spans.push(TextSpan::plain(chord).styled(BOLD).targeted(target).into()),
                }
            }
            match styles {
                Some(styles) => {
                    styles
                        .description
                        .push(&mut spans, &group.label, TextStyle::default(), None);
                }
                None => spans.push(TextSpan::plain(format!(" {}", group.label)).into()),
            }
            continue;
        }
        let target = TextTarget::Action(hint.action);
        let (chord, label) = hint.text.split_at(hint.chord_len);
        let label = label.lines().next().unwrap_or("");
        if let Some(styles) = styles {
            let key_style = if presentation.compact {
                BOLD
            } else {
                TextStyle::default()
            };
            styles
                .key
                .push(&mut spans, chord, key_style, Some(target.clone()));
            let description = label.strip_prefix(' ').unwrap_or(label);
            if !description.is_empty() {
                styles.description.push(
                    &mut spans,
                    description,
                    TextStyle::default(),
                    Some(target),
                );
            }
        } else if presentation.compact {
            spans.push(
                TextSpan::plain(chord)
                    .styled(BOLD)
                    .targeted(target.clone())
                    .into(),
            );
            spans.push(TextSpan::plain(label).targeted(target).into());
        } else {
            spans.push(
                TextSpan::plain(format!("{chord}{label}"))
                    .targeted(target)
                    .into(),
            );
        }
    }
    attributed_line(spans)
}

const SUBTITLE_SEPARATOR: &str = " — ";

const BOLD: TextStyle = TextStyle {
    foreground: None,
    background: None,
    bold: Some(true),
};

fn attributed_line(spans: Vec<AttributedTextSpan>) -> AttributedRichText {
    AttributedRichText::new(spans)
        .with_flow(crate::TextAlign::default(), TextOverflow::Clip)
        .with_viewport(0, 0, Some(1))
}

fn one_line(spans: Vec<TextSpan>) -> RichText {
    RichText {
        spans,
        overflow: TextOverflow::Clip,
        rows: Some(1),
        ..RichText::default()
    }
}
