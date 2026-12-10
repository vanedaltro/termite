//! The session text width: which [`WidthProfile`] layout and painting use,
//! where it came from (an explicit profile, the fallback table, the width
//! probe) and whether the terminal writer re-synchronises the cursor after
//! clusters of uncertain width.
//!
//! The default setting measures exactly as Termite always has and writes
//! the same bytes. Everything else is opt-in: [`Session::set_text_width`],
//! the `text_width` protocol request and, for live sessions, the
//! `TERMITE_TEXT_WIDTH` environment variable.

use std::time::Duration;

use crate::{
    Error, Session,
    text::{self, AmbiguousWidth, ClassWidth, ClusterClass, WidthBase, WidthProfile},
};

/// Rendered clusters of `text` under the active width profile, with tabs to
/// 8-column stops (see [`text::rendered_clusters`]).
pub(crate) fn rendered(text: &str) -> impl Iterator<Item = (usize, &str, usize)> {
    text::rendered_clusters(text, text::active_profile(), text::TAB_STOP)
}

/// The cells of one cluster under the active width profile.
pub(crate) fn cluster_cells(cluster: &str) -> usize {
    text::cluster_width(cluster, &text::active_profile())
}

/// The environment variable a live session reads its text width from.
pub const TEXT_WIDTH_ENV: &str = "TERMITE_TEXT_WIDTH";

/// The default deadline for all width probe replies.
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_millis(100);

/// The base of a [`TextWidth`] setting.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextWidthBase {
    /// `unicode-width` per cluster (the default).
    #[default]
    Unicode,
    /// The first scalar's width, VS16 2 and VS15 1 (DEC mode 2027).
    Grapheme,
    /// The sum of per-scalar widths.
    Codepoints,
    /// The fallback table's row for the terminal (`TERM_PROGRAM`, `TERM`,
    /// `VTE_VERSION`, `WT_SESSION` and, after a probe, XTVERSION).
    Fallback,
}

impl TextWidthBase {
    /// The protocol name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unicode => "unicode",
            Self::Grapheme => "grapheme",
            Self::Codepoints => "codepoints",
            Self::Fallback => "fallback",
        }
    }

    /// The base with a protocol name.
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Unicode,
            Self::Grapheme,
            Self::Codepoints,
            Self::Fallback,
        ]
        .into_iter()
        .find(|base| base.name() == name)
    }
}

/// How a session measures text: a base, the ambiguous width, explicit
/// class overrides, the width probe and cursor re-synchronisation.
///
/// The effective profile is the base (or the fallback row), then the
/// ambiguous width, then the probe's measurements, then `overrides`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWidth {
    /// The width table to start from.
    pub base: TextWidthBase,
    /// The width of East Asian ambiguous characters.
    pub ambiguous: AmbiguousWidth,
    /// Widths per cluster class, applied last.
    pub overrides: Vec<(ClusterClass, ClassWidth)>,
    /// Measure the terminal before using the profile (live Crossterm
    /// sessions on Unix; elsewhere the probe reports why it did not run).
    pub probe: bool,
    /// The one deadline for every probe reply.
    pub probe_timeout: Duration,
    /// Re-synchronise the cursor after clusters of uncertain width. `None`
    /// turns it on for every setting except the default one.
    pub resync: Option<bool>,
}

impl Default for TextWidth {
    fn default() -> Self {
        Self {
            base: TextWidthBase::Unicode,
            ambiguous: AmbiguousWidth::Narrow,
            overrides: Vec::new(),
            probe: false,
            probe_timeout: DEFAULT_PROBE_TIMEOUT,
            resync: None,
        }
    }
}

impl TextWidth {
    /// The fallback table row for the terminal.
    pub fn fallback() -> Self {
        Self {
            base: TextWidthBase::Fallback,
            ..Self::default()
        }
    }

    /// Probe the terminal, keeping the fallback row for classes the probe
    /// could not measure.
    pub fn probe() -> Self {
        Self {
            base: TextWidthBase::Fallback,
            probe: true,
            ..Self::default()
        }
    }

    /// Whether this setting measures and writes exactly as the default.
    pub fn is_default(&self) -> bool {
        self.base == TextWidthBase::Unicode
            && self.ambiguous == AmbiguousWidth::Narrow
            && self.overrides.is_empty()
            && !self.probe
            && self.resync != Some(true)
    }

    /// Parse a `TERMITE_TEXT_WIDTH` value: comma-separated items, each a
    /// base (`unicode`, `grapheme`, `codepoints`, `fallback`), `probe`
    /// (probe, with the fallback row for what it cannot measure),
    /// `default`, `ambiguous=narrow|wide`, `resync=on|off`,
    /// `timeout=<milliseconds>` or `<class>=<cells>|codepoints`.
    ///
    /// ```
    /// use termite::{TextWidth, TextWidthBase, text::{AmbiguousWidth, ClassWidth, ClusterClass}};
    ///
    /// let setting = TextWidth::parse("probe,ambiguous=wide,emoji_vs16=1").unwrap();
    /// assert!(setting.probe);
    /// assert_eq!(setting.base, TextWidthBase::Fallback);
    /// assert_eq!(setting.ambiguous, AmbiguousWidth::Wide);
    /// assert_eq!(setting.overrides, [(ClusterClass::EmojiVs16, ClassWidth::Cells(1))]);
    /// assert!(TextWidth::parse("sideways").is_err());
    /// ```
    pub fn parse(value: &str) -> Result<Self, String> {
        let mut setting = Self::default();
        for item in value
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            let (name, argument) = match item.split_once('=') {
                Some((name, argument)) => (name.trim(), Some(argument.trim())),
                None => (item, None),
            };
            match (name, argument) {
                ("default", None) => setting = Self::default(),
                ("probe", None) => {
                    setting.probe = true;
                    setting.base = TextWidthBase::Fallback;
                }
                (base, None) if TextWidthBase::from_name(base).is_some() => {
                    setting.base = TextWidthBase::from_name(base).expect("checked");
                }
                ("ambiguous", Some("narrow")) => setting.ambiguous = AmbiguousWidth::Narrow,
                ("ambiguous", Some("wide")) => setting.ambiguous = AmbiguousWidth::Wide,
                ("resync", Some("on")) => setting.resync = Some(true),
                ("resync", Some("off")) => setting.resync = Some(false),
                ("timeout", Some(millis)) => {
                    let millis = millis
                        .parse::<u64>()
                        .ok()
                        .filter(|millis| (1..=5000).contains(millis))
                        .ok_or_else(|| format!("timeout must be 1 to 5000 ms, not {millis:?}"))?;
                    setting.probe_timeout = Duration::from_millis(millis);
                }
                (class, Some(width)) if ClusterClass::from_name(class).is_some() => {
                    let class = ClusterClass::from_name(class).expect("checked");
                    let width = parse_class_width(width)?;
                    setting.set_override(class, width)?;
                }
                _ => return Err(format!("unknown {TEXT_WIDTH_ENV} item {item:?}")),
            }
        }
        Ok(setting)
    }

    /// Set or replace one class override. [`ClusterClass::Other`] takes none.
    pub fn set_override(&mut self, class: ClusterClass, width: ClassWidth) -> Result<(), String> {
        if class == ClusterClass::Other {
            return Err("the other class takes no override".into());
        }
        if let ClassWidth::Cells(cells) = width
            && cells > ClassWidth::MAX_CELLS
        {
            return Err(format!(
                "{class} override must be 0 to {} cells",
                ClassWidth::MAX_CELLS
            ));
        }
        self.overrides.retain(|(existing, _)| *existing != class);
        self.overrides.push((class, width));
        self.overrides.sort_by_key(|(class, _)| *class);
        Ok(())
    }
}

fn parse_class_width(width: &str) -> Result<ClassWidth, String> {
    if width == "codepoints" {
        return Ok(ClassWidth::Codepoints);
    }
    width
        .parse::<u8>()
        .ok()
        .filter(|cells| *cells <= ClassWidth::MAX_CELLS)
        .map(ClassWidth::Cells)
        .ok_or_else(|| {
            format!(
                "a class width is 0 to {} or codepoints, not {width:?}",
                ClassWidth::MAX_CELLS
            )
        })
}

/// What a session knows about its terminal's identity.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TerminalInfo {
    /// `TERM_PROGRAM`, if set.
    pub term_program: Option<String>,
    /// `TERM`, if set.
    pub term: Option<String>,
    /// `VTE_VERSION` is set.
    pub vte: bool,
    /// `WT_SESSION` is set.
    pub windows_terminal: bool,
    /// The terminal's XTVERSION reply, when the probe asked for it.
    pub xtversion: Option<String>,
}

impl TerminalInfo {
    /// Read `TERM_PROGRAM`, `TERM`, `VTE_VERSION` and `WT_SESSION`.
    pub fn from_environment() -> Self {
        let variable = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        Self {
            term_program: variable("TERM_PROGRAM"),
            term: variable("TERM"),
            vte: variable("VTE_VERSION").is_some(),
            windows_terminal: variable("WT_SESSION").is_some(),
            xtversion: None,
        }
    }

    /// The text width fallback table row this terminal matches. XTVERSION
    /// wins over the environment (it names the terminal that answers, also
    /// through SSH), then `TERM_PROGRAM`, `WT_SESSION`, `VTE_VERSION` and
    /// `TERM`; an unrecognised terminal gets the `unknown` row.
    ///
    /// ```
    /// use termite::TerminalInfo;
    ///
    /// let tmux = TerminalInfo { term_program: Some("tmux".into()), ..TerminalInfo::default() };
    /// assert_eq!(tmux.fallback_row().name, "tmux");
    /// assert_eq!(TerminalInfo::default().fallback_row().name, "unknown");
    /// ```
    pub fn fallback_row(&self) -> WidthFallbackRow {
        fallback_row(&self.identity())
    }

    pub(crate) fn identity(&self) -> TerminalIdentity<'_> {
        TerminalIdentity {
            term_program: self.term_program.as_deref(),
            term: self.term.as_deref(),
            vte: self.vte,
            windows_terminal: self.windows_terminal,
            xtversion: self.xtversion.as_deref(),
        }
    }
}

/// The DEC private mode 2027 (grapheme cluster widths) as DECRQM reports it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode2027 {
    /// No reply.
    #[default]
    Unknown,
    /// The terminal does not know the mode.
    NotRecognized,
    /// The mode is set.
    Set,
    /// The mode is reset.
    Reset,
    /// The mode is set and cannot be changed.
    PermanentlySet,
    /// The mode is reset and cannot be changed.
    PermanentlyReset,
}

impl Mode2027 {
    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn from_decrpm(value: u16) -> Self {
        match value {
            0 => Self::NotRecognized,
            1 => Self::Set,
            2 => Self::Reset,
            3 => Self::PermanentlySet,
            4 => Self::PermanentlyReset,
            _ => Self::Unknown,
        }
    }

    /// The protocol name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NotRecognized => "not_recognized",
            Self::Set => "set",
            Self::Reset => "reset",
            Self::PermanentlySet => "permanently_set",
            Self::PermanentlyReset => "permanently_reset",
        }
    }

    /// Whether the terminal measures grapheme clusters in this state.
    pub const fn grapheme_widths(self) -> bool {
        matches!(self, Self::Set | Self::PermanentlySet)
    }
}

/// What the width probe measured.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProbeReport {
    /// Whether probe sequences were written to the terminal.
    pub ran: bool,
    /// Why the probe did not run.
    pub skipped: Option<String>,
    /// The cells the terminal advanced for each class's probe cluster.
    pub widths: Vec<(ClusterClass, u16)>,
    /// Classes without a well-formed reply; they keep the fallback.
    pub missing: Vec<ClusterClass>,
    /// Mode 2027 before the probe.
    pub mode_2027_before: Mode2027,
    /// Mode 2027 after the probe asked for it.
    pub mode_2027: Mode2027,
    /// The probe switched mode 2027 on; the session switches it off on close.
    pub mode_2027_enabled: bool,
    /// The deadline passed before every reply arrived.
    pub timed_out: bool,
}

impl ProbeReport {
    pub(crate) fn skipped(reason: impl Into<String>) -> Self {
        Self {
            skipped: Some(reason.into()),
            ..Self::default()
        }
    }
}

/// The text width a session uses and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWidthState {
    /// The applied setting.
    pub setting: TextWidth,
    /// The effective profile.
    pub profile: WidthProfile,
    /// The fallback row name when the setting uses the fallback table.
    pub fallback: Option<&'static str>,
    /// The terminal identity (absent for headless and browser sessions).
    pub terminal: Option<TerminalInfo>,
    /// The probe's report, when the setting asked for a probe.
    pub probe: Option<ProbeReport>,
    /// Whether the terminal writer re-synchronises the cursor.
    pub resync: bool,
}

impl Default for TextWidthState {
    fn default() -> Self {
        Self {
            setting: TextWidth::default(),
            profile: WidthProfile::DEFAULT,
            fallback: None,
            terminal: None,
            probe: None,
            resync: false,
        }
    }
}

/// Combine a setting, a terminal identity and probe results into a state.
pub(crate) fn resolve(
    setting: TextWidth,
    terminal: Option<TerminalInfo>,
    probe: Option<ProbeReport>,
) -> TextWidthState {
    let mut fallback = None;
    let mut profile = match setting.base {
        TextWidthBase::Unicode => WidthProfile::new(WidthBase::Unicode, setting.ambiguous),
        TextWidthBase::Grapheme => WidthProfile::new(WidthBase::Grapheme, setting.ambiguous),
        TextWidthBase::Codepoints => WidthProfile::new(WidthBase::Codepoints, setting.ambiguous),
        TextWidthBase::Fallback => {
            let identity = terminal
                .as_ref()
                .map(TerminalInfo::identity)
                .unwrap_or_default();
            let row = fallback_row(&identity);
            fallback = Some(row.name);
            let mut profile = row.profile;
            profile.ambiguous = setting.ambiguous;
            let grapheme = probe
                .as_ref()
                .is_some_and(|probe| probe.mode_2027.grapheme_widths());
            if row.mode_2027 && grapheme {
                profile.base = WidthBase::Grapheme;
            }
            profile
        }
    };
    if let Some(probe) = &probe {
        if probe.mode_2027.grapheme_widths() {
            profile.base = WidthBase::Grapheme;
        }
        for &(class, cells) in &probe.widths {
            let cells = u8::try_from(cells)
                .unwrap_or(ClassWidth::MAX_CELLS)
                .min(ClassWidth::MAX_CELLS);
            profile = profile.with_override(class, Some(ClassWidth::Cells(cells)));
        }
    }
    for &(class, width) in &setting.overrides {
        profile = profile.with_override(class, Some(width));
    }
    let resync = setting.resync.unwrap_or(!setting.is_default());
    TextWidthState {
        setting,
        profile,
        fallback,
        terminal,
        probe,
        resync,
    }
}

// ─── Fallback table ─────────────────────────────────────────────────────────
//
// Terminal identification lives here rather than in the alloc-only
// renderer, so `termite-render` exposes no hidden items to this crate.

/// What a session knows about the terminal it writes to, borrowed for the
/// fallback table match. Every field is optional; the table matches on
/// whichever are present.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TerminalIdentity<'a> {
    /// `TERM_PROGRAM`.
    pub(crate) term_program: Option<&'a str>,
    /// `TERM`.
    pub(crate) term: Option<&'a str>,
    /// `VTE_VERSION` is set.
    pub(crate) vte: bool,
    /// `WT_SESSION` is set.
    pub(crate) windows_terminal: bool,
    /// The XTVERSION reply (`ESC P > | text ESC \`), when the terminal answered.
    pub(crate) xtversion: Option<&'a str>,
}

/// One row of the text width fallback table: the profile Termite assumes
/// for a terminal it recognises, as [`TerminalInfo::fallback_row`] reports.
///
/// The rows are data, not API: they change when a support-matrix run of the
/// `text_probe` example measures a terminal. New fields may be added in a
/// minor release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct WidthFallbackRow {
    /// The row's name, as [`TextWidthState::fallback`] reports it.
    pub name: &'static str,
    /// The profile to use without mode 2027.
    pub profile: WidthProfile,
    /// Whether the terminal uses grapheme widths when DEC mode 2027 is on.
    pub mode_2027: bool,
}

/// The default profile with fixed class overrides.
fn overridden(overrides: &[(ClusterClass, ClassWidth)]) -> WidthProfile {
    overrides
        .iter()
        .fold(WidthProfile::DEFAULT, |profile, &(class, width)| {
            profile.with_override(class, Some(width))
        })
}

const fn cells(cells: u8) -> ClassWidth {
    ClassWidth::Cells(cells)
}

const CODEPOINTS: ClassWidth = ClassWidth::Codepoints;

/// The fallback rows (docs/support-matrix.md lists each row's source).
fn fallback_table() -> [WidthFallbackRow; 8] {
    let row = |name, profile, mode_2027| WidthFallbackRow {
        name,
        profile,
        mode_2027,
    };
    [
        // Kitty, WezTerm, Ghostty, foot, Contour (design; not measured yet).
        row("modern", WidthProfile::DEFAULT, true),
        // iTerm2 (design; not measured yet).
        row("iterm2", WidthProfile::DEFAULT, false),
        // Windows Terminal (design; not measured yet).
        row("windows_terminal", WidthProfile::DEFAULT, false),
        // GNOME Terminal, Tilix and other VTE terminals (design; not measured yet).
        row(
            "vte",
            overridden(&[
                (ClusterClass::EmojiVs16, cells(1)),
                (ClusterClass::EmojiZwj, CODEPOINTS),
            ]),
            false,
        ),
        // Measured with tmux 3.8.
        row(
            "tmux",
            overridden(&[
                (ClusterClass::EmojiVs15, cells(2)),
                (ClusterClass::IndicSpacing, cells(1)),
            ]),
            false,
        ),
        // Measured with GNU Screen 4.00.03.
        row(
            "screen",
            overridden(&[
                (ClusterClass::EmojiVs16, cells(1)),
                (ClusterClass::EmojiZwj, cells(3)),
                (ClusterClass::Keycap, cells(1)),
                (ClusterClass::EmojiTag, cells(7)),
            ]),
            false,
        ),
        // Measured with xterm.js 5.5.0 (also the VS Code terminal).
        row(
            "xterm_js",
            overridden(&[
                (ClusterClass::EmojiVs16, cells(1)),
                (ClusterClass::EmojiZwj, cells(3)),
                (ClusterClass::Keycap, cells(1)),
                (ClusterClass::EmojiTag, cells(1)),
            ]),
            false,
        ),
        // xterm, the Linux console, conhost and anything unrecognised (design).
        row(
            "unknown",
            overridden(&[
                (ClusterClass::EmojiVs16, cells(1)),
                (ClusterClass::EmojiZwj, CODEPOINTS),
                (ClusterClass::EmojiModifier, CODEPOINTS),
                (ClusterClass::EmojiTag, CODEPOINTS),
                (ClusterClass::HangulJamo, CODEPOINTS),
            ]),
            false,
        ),
    ]
}

fn row(name: &str) -> WidthFallbackRow {
    let table = fallback_table();
    table
        .into_iter()
        .find(|row| row.name == name)
        .unwrap_or(table[table.len() - 1])
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// The fallback row for a terminal. XTVERSION wins over the environment
/// (it names the terminal that answers, also through SSH), then
/// `TERM_PROGRAM`, `WT_SESSION`, `VTE_VERSION` and `TERM`.
pub(crate) fn fallback_row(identity: &TerminalIdentity<'_>) -> WidthFallbackRow {
    const MODERN: [&str; 6] = [
        "kitty",
        "wezterm",
        "ghostty",
        "foot",
        "contour",
        "xterm-kitty",
    ];
    if let Some(version) = identity.xtversion {
        if MODERN
            .iter()
            .any(|name| starts_with_ignore_case(version, name))
        {
            return row("modern");
        }
        for (prefix, name) in [
            ("iterm2", "iterm2"),
            ("tmux", "tmux"),
            ("screen", "screen"),
            ("vte", "vte"),
            ("xterm.js", "xterm_js"),
            ("xterm", "unknown"),
        ] {
            if starts_with_ignore_case(version, prefix) {
                return row(name);
            }
        }
    }
    if let Some(program) = identity.term_program {
        if program.eq_ignore_ascii_case("iTerm.app") {
            return row("iterm2");
        }
        if ["WezTerm", "ghostty", "kitty", "contour"]
            .iter()
            .any(|name| program.eq_ignore_ascii_case(name))
        {
            return row("modern");
        }
        if program.eq_ignore_ascii_case("tmux") {
            return row("tmux");
        }
        if program.eq_ignore_ascii_case("vscode") {
            return row("xterm_js");
        }
    }
    if identity.windows_terminal {
        return row("windows_terminal");
    }
    if identity.vte {
        return row("vte");
    }
    if let Some(term) = identity.term {
        if ["xterm-kitty", "xterm-ghostty", "foot", "contour", "wezterm"]
            .iter()
            .any(|name| starts_with_ignore_case(term, name))
        {
            return row("modern");
        }
        if starts_with_ignore_case(term, "tmux") {
            return row("tmux");
        }
        if starts_with_ignore_case(term, "screen") {
            return row("screen");
        }
    }
    row("unknown")
}


impl Session {
    /// Apply a text width setting and return the resulting state.
    ///
    /// A live Crossterm session on Unix runs the width probe first when the
    /// setting asks for it: one write and one deadline
    /// ([`TextWidth::probe_timeout`]). Call it before the first draw so the
    /// first frame uses the measured widths. Headless and browser sessions
    /// have no terminal: the fallback base uses the `unknown` row and the
    /// probe reports why it did not run.
    ///
    /// ```
    /// use termite::{Session, Size, TextWidth, Theme, text::AmbiguousWidth};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(20, 1), Theme::default())?;
    /// let setting = TextWidth::parse("ambiguous=wide").expect("a valid setting");
    /// let state = session.set_text_width(setting)?;
    /// assert_eq!(state.profile.ambiguous, AmbiguousWidth::Wide);
    /// assert_eq!(session.width_profile().ambiguous, AmbiguousWidth::Wide);
    /// # Ok(())
    /// # }
    /// ```
    pub fn set_text_width(&mut self, setting: TextWidth) -> Result<TextWidthState, Error> {
        self.ensure_open()?;
        for &(class, width) in &setting.overrides {
            if class == ClusterClass::Other
                || matches!(width, ClassWidth::Cells(cells) if cells > ClassWidth::MAX_CELLS)
            {
                return Err(Error::unsupported("text width override"));
            }
        }
        let (terminal, probe) = self.measure_terminal(&setting)?;
        let state = resolve(setting, terminal, probe);
        if state.profile != self.text_width.profile {
            self.invalidate(crate::Invalidation::Layout);
        }
        self.text_width = state;
        Ok(self.text_width.clone())
    }

    /// The text width the session uses.
    pub fn text_width_state(&self) -> Result<TextWidthState, Error> {
        self.ensure_open()?;
        Ok(self.text_width.clone())
    }

    /// The effective width profile.
    pub fn width_profile(&self) -> WidthProfile {
        self.text_width.profile
    }

    /// Run `scope` with the session's width profile active on this thread.
    /// The session's bidi reordering is scoped with it.
    pub(crate) fn with_text_width<T>(&mut self, scope: impl FnOnce(&mut Self) -> T) -> T {
        let profile = self.text_width.profile;
        let reorders = self.bidi_reorders();
        text::with_profile(profile, || {
            crate::text_bidi::with_session_reorders(reorders, || scope(self))
        })
    }

    /// Apply `TERMITE_TEXT_WIDTH` to a newly opened live session. An invalid
    /// value is ignored, so a typo never stops an application from starting.
    pub(crate) fn apply_text_width_environment(&mut self) -> Result<(), Error> {
        let Some(value) = std::env::var(TEXT_WIDTH_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
        else {
            return Ok(());
        };
        match TextWidth::parse(&value) {
            Ok(setting) if !setting.is_default() => self.set_text_width(setting).map(|_| ()),
            _ => Ok(()),
        }
    }

    fn measure_terminal(
        &mut self,
        setting: &TextWidth,
    ) -> Result<(Option<TerminalInfo>, Option<ProbeReport>), Error> {
        let crate::Mode::Live(terminal) = &mut self.mode else {
            let probe = setting
                .probe
                .then(|| ProbeReport::skipped("the session has no terminal"));
            return Ok((None, probe));
        };
        let mut info = TerminalInfo::from_environment();
        if !setting.probe {
            return Ok((Some(info), None));
        }
        let (report, xtversion) = terminal.probe_text_width(setting.probe_timeout)?;
        if xtversion.is_some() {
            info.xtversion = xtversion;
        }
        Ok((Some(info), Some(report)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fallback_table_matches_identities() {
        let name = |identity: TerminalIdentity<'_>| fallback_row(&identity).name;
        assert_eq!(name(TerminalIdentity::default()), "unknown");
        assert_eq!(
            name(TerminalIdentity {
                xtversion: Some("kitty(0.39.1)"),
                term: Some("xterm-256color"),
                ..Default::default()
            }),
            "modern"
        );
        assert_eq!(
            name(TerminalIdentity {
                xtversion: Some("tmux 3.5a"),
                ..Default::default()
            }),
            "tmux"
        );
        assert_eq!(
            name(TerminalIdentity {
                term_program: Some("iTerm.app"),
                ..Default::default()
            }),
            "iterm2"
        );
        assert_eq!(
            name(TerminalIdentity {
                term_program: Some("WezTerm"),
                ..Default::default()
            }),
            "modern"
        );
        assert_eq!(
            name(TerminalIdentity {
                windows_terminal: true,
                vte: true,
                ..Default::default()
            }),
            "windows_terminal"
        );
        assert_eq!(
            name(TerminalIdentity {
                vte: true,
                term: Some("xterm-256color"),
                ..Default::default()
            }),
            "vte"
        );
        assert_eq!(
            name(TerminalIdentity {
                term: Some("screen-256color"),
                ..Default::default()
            }),
            "screen"
        );
        assert_eq!(
            name(TerminalIdentity {
                term: Some("xterm-ghostty"),
                ..Default::default()
            }),
            "modern"
        );
        let unknown = fallback_row(&TerminalIdentity::default()).profile;
        assert_eq!(
            unknown.override_for(ClusterClass::EmojiVs16),
            Some(ClassWidth::Cells(1))
        );
        assert_eq!(
            unknown.override_for(ClusterClass::HangulJamo),
            Some(ClassWidth::Codepoints)
        );
        assert_eq!(unknown.override_for(ClusterClass::Flag), None);
        assert!(
            fallback_row(&TerminalIdentity {
                term_program: Some("ghostty"),
                ..Default::default()
            })
            .mode_2027
        );
    }

    #[test]
    fn measured_rows_reproduce_their_terminal_runs() {
        // The text_probe results the rows came from, in ClusterClass::UNCERTAIN order.
        let runs: [(&str, TerminalIdentity<'_>, [usize; 12]); 3] = [
            (
                "tmux",
                TerminalIdentity {
                    term_program: Some("tmux"),
                    ..Default::default()
                },
                [2, 2, 2, 2, 2, 1, 2, 2, 2, 1, 2, 1],
            ),
            (
                "screen",
                TerminalIdentity {
                    term: Some("screen"),
                    ..Default::default()
                },
                [1, 1, 3, 2, 2, 1, 1, 7, 2, 2, 2, 1],
            ),
            (
                "xterm_js",
                TerminalIdentity {
                    term_program: Some("vscode"),
                    ..Default::default()
                },
                [1, 1, 3, 2, 2, 1, 1, 1, 2, 2, 2, 1],
            ),
        ];
        for (name, identity, measured) in runs {
            let row = fallback_row(&identity);
            assert_eq!(row.name, name);
            let widths: Vec<_> = ClusterClass::UNCERTAIN
                .iter()
                .map(|class| text::cluster_width(class.probe_cluster(), &row.profile))
                .collect();
            assert_eq!(widths, measured, "{name}");
        }
        assert_eq!(
            fallback_row(&TerminalIdentity {
                xtversion: Some("xterm.js(5.5.0)"),
                ..Default::default()
            })
            .name,
            "xterm_js"
        );
        assert_eq!(
            fallback_row(&TerminalIdentity {
                xtversion: Some("XTerm(390)"),
                ..Default::default()
            })
            .name,
            "unknown"
        );
    }

    #[test]
    fn the_default_setting_is_the_default_profile_without_resync() {
        let state = resolve(TextWidth::default(), None, None);
        assert!(state.profile.is_default());
        assert!(!state.resync);
        assert_eq!(state.fallback, None);
        assert_eq!(state, TextWidthState::default());
        let forced = resolve(
            TextWidth {
                resync: Some(true),
                ..TextWidth::default()
            },
            None,
            None,
        );
        assert!(forced.profile.is_default() && forced.resync);
    }

    #[test]
    fn layers_apply_in_order() {
        let terminal = TerminalInfo {
            term: Some("xterm-256color".into()),
            ..TerminalInfo::default()
        };
        let mut setting = TextWidth::fallback();
        setting.ambiguous = AmbiguousWidth::Wide;
        setting
            .set_override(ClusterClass::Flag, ClassWidth::Cells(1))
            .unwrap();
        let probe = ProbeReport {
            ran: true,
            widths: vec![(ClusterClass::EmojiVs16, 2), (ClusterClass::Flag, 2)],
            ..ProbeReport::default()
        };
        let state = resolve(setting, Some(terminal), Some(probe));
        assert_eq!(state.fallback, Some("unknown"));
        assert!(state.resync);
        let profile = state.profile;
        assert_eq!(profile.ambiguous, AmbiguousWidth::Wide);
        // The probe replaces the fallback row's VS16 width; the explicit
        // override replaces the probe's flag width.
        assert_eq!(
            profile.override_for(ClusterClass::EmojiVs16),
            Some(ClassWidth::Cells(2))
        );
        assert_eq!(
            profile.override_for(ClusterClass::Flag),
            Some(ClassWidth::Cells(1))
        );
        assert_eq!(
            profile.override_for(ClusterClass::HangulJamo),
            Some(ClassWidth::Codepoints)
        );
    }

    #[test]
    fn mode_2027_switches_to_grapheme_widths() {
        let probe = ProbeReport {
            ran: true,
            mode_2027_before: Mode2027::Reset,
            mode_2027: Mode2027::Set,
            mode_2027_enabled: true,
            ..ProbeReport::default()
        };
        let kitty = TerminalInfo {
            xtversion: Some("kitty(0.40.0)".into()),
            ..TerminalInfo::default()
        };
        let state = resolve(TextWidth::probe(), Some(kitty), Some(probe));
        assert_eq!(state.fallback, Some("modern"));
        assert_eq!(state.profile.base, WidthBase::Grapheme);
    }

    #[test]
    fn environment_values_parse_or_fail_whole() {
        assert_eq!(TextWidth::parse("").unwrap(), TextWidth::default());
        assert_eq!(TextWidth::parse("default").unwrap(), TextWidth::default());
        let setting = TextWidth::parse(
            " codepoints , ambiguous=wide, resync=off, timeout=250, emoji_zwj=codepoints, flag=2",
        )
        .unwrap();
        assert_eq!(setting.base, TextWidthBase::Codepoints);
        assert_eq!(setting.ambiguous, AmbiguousWidth::Wide);
        assert_eq!(setting.resync, Some(false));
        assert_eq!(setting.probe_timeout, Duration::from_millis(250));
        assert_eq!(
            setting.overrides,
            [
                (ClusterClass::EmojiZwj, ClassWidth::Codepoints),
                (ClusterClass::Flag, ClassWidth::Cells(2)),
            ]
        );
        for bad in [
            "wide",
            "ambiguous=huge",
            "timeout=0",
            "timeout=x",
            "flag=9",
            "other=1",
            "emoji_vs16",
            "probe=1",
        ] {
            assert!(TextWidth::parse(bad).is_err(), "{bad}");
        }
    }
}
