//! Grapheme clusters, terminal cell widths and width profiles.
//!
//! This module is the one place that segments text into extended grapheme
//! clusters (UAX #29) and decides how many terminal cells each cluster
//! occupies. Everything that measures, wraps, paints or hit-tests text goes
//! through it, so a [`WidthProfile`] changes every measurement at once.
//!
//! The default profile reproduces `unicode-width` per cluster with East Asian
//! ambiguous characters narrow, which is what Termite has always drawn.
//! Other profiles describe terminals that disagree: a `grapheme` base (the
//! rule terminals use in DEC mode 2027), a `codepoints` base (terminals that
//! add per-code-point widths), ambiguous characters as wide, and a width
//! override per [`ClusterClass`].
//!
//! With the `std` feature a thread can set an active profile for a scope
//! ([`with_profile`]); rich text layout, [`crate::CellBuffer`] and
//! [`crate::replace_cells`] measure with [`active_profile`], which is the
//! default profile outside such a scope and always in `no_std` builds.

use core::fmt;

use unicode_segmentation::{GraphemeIndices, UnicodeSegmentation};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The tab stop rich text, labels and tables expand tabs to.
pub const TAB_STOP: usize = 8;

/// How a cluster's width is derived when no class override applies.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum WidthBase {
    /// `unicode-width` applied to the whole cluster (Termite's default).
    #[default]
    Unicode,
    /// The width of the cluster's first scalar; VS16 makes it 2 and VS15
    /// makes it 1 (the Terminal Unicode Core rule of DEC mode 2027).
    Grapheme,
    /// The sum of per-scalar widths, as a terminal without cluster support
    /// draws it (a ZWJ family of four is 8 cells).
    Codepoints,
}

/// The width of East Asian ambiguous characters such as `±`, `°` and `①`.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AmbiguousWidth {
    /// One cell (the Unicode recommendation outside East Asian contexts).
    #[default]
    Narrow,
    /// Two cells (`unicode-width`'s `width_cjk`).
    Wide,
}

/// The kinds of cluster terminals are known to draw with different widths.
///
/// Classification looks only at the cluster's scalars. ASCII never reaches
/// the classifier. Every class except [`ClusterClass::Other`] is
/// "uncertain": the terminal writer re-synchronises the cursor after it when
/// re-synchronisation is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClusterClass {
    /// A text-presentation base with VS16 (`❤️`).
    EmojiVs16,
    /// An emoji-presentation base with VS15 (`⌚︎`).
    EmojiVs15,
    /// An emoji ZWJ sequence (`👨‍👩‍👧`).
    EmojiZwj,
    /// An emoji with a skin-tone modifier (`👍🏽`).
    EmojiModifier,
    /// A regional indicator pair (`🇯🇵`).
    Flag,
    /// A regional indicator without a partner (`🇦`).
    LoneRegional,
    /// A keycap sequence (`1️⃣`).
    Keycap,
    /// An emoji tag sequence (subdivision flags).
    EmojiTag,
    /// Conjoining Hangul jamo (`한` as L V T).
    HangulJamo,
    /// A cluster with an Indic spacing mark (`कि`).
    IndicSpacing,
    /// A cluster joined by a virama (`क्ष`).
    IndicConjunct,
    /// A cluster with an East Asian ambiguous scalar (`±`).
    Ambiguous,
    /// Anything else, including ASCII.
    Other,
}

impl ClusterClass {
    /// Every class that can carry an override, in a stable order.
    pub const UNCERTAIN: &[Self] = &[
        Self::EmojiVs16,
        Self::EmojiVs15,
        Self::EmojiZwj,
        Self::EmojiModifier,
        Self::Flag,
        Self::LoneRegional,
        Self::Keycap,
        Self::EmojiTag,
        Self::HangulJamo,
        Self::IndicSpacing,
        Self::IndicConjunct,
        Self::Ambiguous,
    ];

    /// The protocol name, such as `emoji_vs16`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::EmojiVs16 => "emoji_vs16",
            Self::EmojiVs15 => "emoji_vs15",
            Self::EmojiZwj => "emoji_zwj",
            Self::EmojiModifier => "emoji_modifier",
            Self::Flag => "flag",
            Self::LoneRegional => "lone_regional",
            Self::Keycap => "keycap",
            Self::EmojiTag => "emoji_tag",
            Self::HangulJamo => "hangul_jamo",
            Self::IndicSpacing => "indic_spacing",
            Self::IndicConjunct => "indic_conjunct",
            Self::Ambiguous => "ambiguous",
            Self::Other => "other",
        }
    }

    /// The class with a protocol name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::UNCERTAIN
            .iter()
            .copied()
            .chain([Self::Other])
            .find(|class| class.name() == name)
    }

    /// The cluster the width probe writes to measure this class.
    pub const fn probe_cluster(self) -> &'static str {
        match self {
            Self::EmojiVs16 => "\u{2764}\u{fe0f}",
            Self::EmojiVs15 => "\u{231a}\u{fe0e}",
            Self::EmojiZwj => "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            Self::EmojiModifier => "\u{1f44d}\u{1f3fd}",
            Self::Flag => "\u{1f1ef}\u{1f1f5}",
            Self::LoneRegional => "\u{1f1e6}",
            Self::Keycap => "1\u{fe0f}\u{20e3}",
            Self::EmojiTag => "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
            Self::HangulJamo => "\u{1112}\u{1161}\u{11ab}",
            Self::IndicSpacing => "\u{915}\u{93f}",
            Self::IndicConjunct => "\u{915}\u{94d}\u{937}",
            Self::Ambiguous => "\u{b1}",
            Self::Other => "a",
        }
    }

    const fn index(self) -> Option<usize> {
        match self {
            Self::EmojiVs16 => Some(0),
            Self::EmojiVs15 => Some(1),
            Self::EmojiZwj => Some(2),
            Self::EmojiModifier => Some(3),
            Self::Flag => Some(4),
            Self::LoneRegional => Some(5),
            Self::Keycap => Some(6),
            Self::EmojiTag => Some(7),
            Self::HangulJamo => Some(8),
            Self::IndicSpacing => Some(9),
            Self::IndicConjunct => Some(10),
            Self::Ambiguous => Some(11),
            Self::Other => None,
        }
    }
}

impl fmt::Display for ClusterClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// The width a profile gives every cluster of one class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClassWidth {
    /// A fixed number of cells (at most [`ClassWidth::MAX_CELLS`]).
    Cells(u8),
    /// The sum of the cluster's per-scalar widths.
    Codepoints,
}

impl ClassWidth {
    /// The widest fixed override.
    pub const MAX_CELLS: u8 = 8;
}

const NO_OVERRIDE: u8 = u8::MAX;
const CODEPOINTS_OVERRIDE: u8 = u8::MAX - 1;

/// How many cells each grapheme cluster occupies.
///
/// A small `Copy` value shared by the renderer, the editor, the terminal
/// writer and the protocol. [`WidthProfile::default`] is Termite's default
/// output.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidthProfile {
    /// The width table to start from.
    pub base: WidthBase,
    /// The width of East Asian ambiguous characters.
    pub ambiguous: AmbiguousWidth,
    overrides: [u8; 12],
}

impl Default for WidthProfile {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl fmt::Debug for WidthProfile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = formatter.debug_struct("WidthProfile");
        debug.field("base", &self.base);
        debug.field("ambiguous", &self.ambiguous);
        for (class, width) in self.overrides() {
            debug.field(class.name(), &width);
        }
        debug.finish()
    }
}

impl WidthProfile {
    /// `unicode` base, ambiguous narrow, no overrides.
    pub const DEFAULT: Self = Self {
        base: WidthBase::Unicode,
        ambiguous: AmbiguousWidth::Narrow,
        overrides: [NO_OVERRIDE; 12],
    };

    /// A profile with a base and no overrides.
    pub const fn new(base: WidthBase, ambiguous: AmbiguousWidth) -> Self {
        Self {
            base,
            ambiguous,
            overrides: [NO_OVERRIDE; 12],
        }
    }

    /// Whether this is the default profile, which measures exactly as
    /// `unicode-width` does per cluster.
    pub fn is_default(&self) -> bool {
        *self == Self::DEFAULT
    }

    /// The same profile with one class override; `None` removes it. Fixed
    /// widths are clamped to [`ClassWidth::MAX_CELLS`]. [`ClusterClass::Other`]
    /// takes no override.
    #[must_use]
    pub fn with_override(mut self, class: ClusterClass, width: Option<ClassWidth>) -> Self {
        if let Some(index) = class.index() {
            self.overrides[index] = match width {
                None => NO_OVERRIDE,
                Some(ClassWidth::Codepoints) => CODEPOINTS_OVERRIDE,
                Some(ClassWidth::Cells(cells)) => cells.min(ClassWidth::MAX_CELLS),
            };
        }
        self
    }

    /// The override for a class, if any.
    pub fn override_for(&self, class: ClusterClass) -> Option<ClassWidth> {
        match self.overrides[class.index()?] {
            NO_OVERRIDE => None,
            CODEPOINTS_OVERRIDE => Some(ClassWidth::Codepoints),
            cells => Some(ClassWidth::Cells(cells)),
        }
    }

    /// Every override, in [`ClusterClass::UNCERTAIN`] order.
    pub fn overrides(&self) -> impl Iterator<Item = (ClusterClass, ClassWidth)> + '_ {
        ClusterClass::UNCERTAIN
            .iter()
            .copied()
            .filter_map(|class| Some((class, self.override_for(class)?)))
    }

    /// The same profile without overrides.
    #[must_use]
    pub const fn without_overrides(mut self) -> Self {
        self.overrides = [NO_OVERRIDE; 12];
        self
    }
}

// ─── Active profile ─────────────────────────────────────────────────────────

#[cfg(feature = "std")]
std::thread_local! {
    static ACTIVE: core::cell::Cell<WidthProfile> = const { core::cell::Cell::new(WidthProfile::DEFAULT) };
}

/// The profile measurements on this thread use: the one set by the
/// innermost [`with_profile`] scope, otherwise the default profile.
#[inline]
pub fn active_profile() -> WidthProfile {
    #[cfg(feature = "std")]
    {
        ACTIVE.with(core::cell::Cell::get)
    }
    #[cfg(not(feature = "std"))]
    {
        WidthProfile::DEFAULT
    }
}

/// Run `scope` with `profile` active on this thread, restoring the previous
/// profile afterwards (also when `scope` panics).
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn with_profile<T>(profile: WidthProfile, scope: impl FnOnce() -> T) -> T {
    struct Restore(WidthProfile);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.with(|active| active.set(self.0));
        }
    }
    let _restore = Restore(ACTIVE.with(|active| active.replace(profile)));
    scope()
}

// ─── Clusters ───────────────────────────────────────────────────────────────

/// Iterate extended grapheme clusters as `(byte offset, cluster)`.
///
/// The same clusters as `unicode-segmentation`'s `grapheme_indices(true)`,
/// with a fast path for runs of ASCII: an ASCII byte followed by another
/// ASCII byte (or the end) is a cluster by itself, except CR LF.
pub fn clusters(text: &str) -> Clusters<'_> {
    Clusters {
        text,
        position: 0,
        segmenter: None,
    }
}

/// The iterator [`clusters`] returns.
#[derive(Clone)]
pub struct Clusters<'a> {
    text: &'a str,
    position: usize,
    segmenter: Option<(usize, GraphemeIndices<'a>)>,
}

impl fmt::Debug for Clusters<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Clusters")
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

impl<'a> Iterator for Clusters<'a> {
    type Item = (usize, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.text.as_bytes();
        if let Some((base, segmenter)) = &mut self.segmenter {
            if let Some((offset, cluster)) = segmenter.next() {
                let start = *base + offset;
                let end = start + cluster.len();
                self.position = end;
                // Leave the segmenter where two ASCII bytes follow: no rule
                // joins them to what came before.
                if bytes.get(end).is_none_or(|byte| byte.is_ascii())
                    && bytes.get(end + 1).is_none_or(|byte| byte.is_ascii())
                {
                    self.segmenter = None;
                }
                return Some((start, cluster));
            }
            self.segmenter = None;
            self.position = bytes.len();
            return None;
        }
        let position = self.position;
        let &byte = bytes.get(position)?;
        if byte.is_ascii() {
            let next = bytes.get(position + 1).copied();
            let length = if byte == b'\r' && next == Some(b'\n') {
                Some(2)
            } else if next.is_none_or(|next| next.is_ascii()) {
                Some(1)
            } else {
                None
            };
            if let Some(length) = length {
                self.position = position + length;
                return Some((position, &self.text[position..position + length]));
            }
        }
        self.segmenter = Some((position, self.text[position..].grapheme_indices(true)));
        self.next()
    }
}

/// Iterate word boundaries (UAX #29) as `(byte offset, segment)`: words,
/// runs of spaces and single punctuation marks, as
/// `split_word_bound_indices` does.
pub fn word_bounds(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_word_bound_indices()
}

/// Where word-wrapped text may end a line.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LineBreaks {
    /// After a run of breakable spaces (Termite's word wrap). A word wider
    /// than the line is split between clusters.
    #[default]
    Spaces,
    /// At the line-break opportunities of the Unicode Line Breaking
    /// Algorithm (UAX #14, through `unicode-linebreak`): between CJK
    /// ideographs and kana, after U+200B ZERO WIDTH SPACE, U+00AD SOFT
    /// HYPHEN and hyphens, never before closing punctuation or at U+2060
    /// WORD JOINER and no-break spaces. Thai, Lao, Khmer and Burmese need a
    /// dictionary to find word boundaries, which UAX #14 does not have, so
    /// their words break only at spaces and opportunities around them.
    Unicode,
}

/// The UAX #14 line-break opportunities of `text`, as ascending byte
/// offsets of the character after each break.
///
/// Mandatory breaks (after a line feed or another hard break) are included,
/// the end of the text is not. Every offset is a scalar boundary; callers
/// that work on clusters keep the offsets that start a cluster.
pub fn line_break_opportunities(text: &str) -> impl Iterator<Item = usize> + '_ {
    unicode_linebreak::linebreaks(text)
        .map(|(offset, _)| offset)
        .filter(move |&offset| offset < text.len())
}

/// Whether a cluster ends a line: LF, CR LF, NEL (U+0085), LINE SEPARATOR
/// (U+2028) or PARAGRAPH SEPARATOR (U+2029).
pub fn is_hard_break(cluster: &str) -> bool {
    matches!(cluster, "\n" | "\r\n" | "\u{85}" | "\u{2028}" | "\u{2029}")
}

/// The symbol a cluster is drawn with: a cluster with a control character
/// is drawn as U+FFFD, so control characters never reach the terminal.
pub fn display_symbol(cluster: &str) -> &str {
    if cluster.chars().any(char::is_control) {
        "\u{fffd}"
    } else {
        cluster
    }
}

// ─── Widths ─────────────────────────────────────────────────────────────────

/// The cells a cluster occupies under a profile.
///
/// A cluster with a control character is drawn as U+FFFD and is one cell in
/// every profile (U+FFFD is ambiguous, but Termite keeps it narrow). Hard
/// breaks and tabs are measured by [`rendered_clusters`], not here.
pub fn cluster_width(cluster: &str, profile: &WidthProfile) -> usize {
    if cluster.len() == 1 {
        // ASCII: printable characters and U+FFFD for controls are one cell.
        return 1;
    }
    if cluster.chars().any(char::is_control) {
        return 1;
    }
    if profile.is_default() {
        return cluster.width();
    }
    let class = classify(cluster);
    match profile.override_for(class) {
        Some(ClassWidth::Cells(cells)) => usize::from(cells),
        Some(ClassWidth::Codepoints) => codepoints_width(cluster, profile.ambiguous),
        None => base_width(cluster, profile.base, profile.ambiguous),
    }
}

/// The width of a cluster from a base rule alone, ignoring overrides.
pub fn base_width(cluster: &str, base: WidthBase, ambiguous: AmbiguousWidth) -> usize {
    match base {
        WidthBase::Unicode => match ambiguous {
            AmbiguousWidth::Narrow => cluster.width(),
            AmbiguousWidth::Wide => cluster.width_cjk(),
        },
        WidthBase::Grapheme => grapheme_width(cluster, ambiguous),
        WidthBase::Codepoints => codepoints_width(cluster, ambiguous),
    }
}

fn char_width(character: char, ambiguous: AmbiguousWidth) -> usize {
    match ambiguous {
        AmbiguousWidth::Narrow => character.width(),
        AmbiguousWidth::Wide => character.width_cjk(),
    }
    .unwrap_or(0)
}

/// Per-code-point widths as a terminal without cluster support adds them:
/// `unicode-width` per scalar, except that such terminals (like `wcwidth`)
/// give conjoining Hangul vowels and trailing consonants, emoji tag
/// characters and the soft hyphen one cell each.
fn codepoints_width(cluster: &str, ambiguous: AmbiguousWidth) -> usize {
    cluster
        .chars()
        .map(|character| match character {
            '\u{ad}'
            | '\u{1160}'..='\u{11ff}'
            | '\u{d7b0}'..='\u{d7ff}'
            | '\u{e0020}'..='\u{e007f}' => 1,
            character => char_width(character, ambiguous),
        })
        .sum()
}

fn grapheme_width(cluster: &str, ambiguous: AmbiguousWidth) -> usize {
    let Some(first) = cluster.chars().next() else {
        return 0;
    };
    if cluster.contains('\u{fe0f}') {
        return 2;
    }
    if cluster.contains('\u{fe0e}') {
        return 1;
    }
    if is_regional_indicator(first)
        && cluster
            .chars()
            .filter(|c| is_regional_indicator(*c))
            .count()
            == 2
    {
        return 2;
    }
    match char_width(first, ambiguous) {
        0 => base_width(cluster, WidthBase::Unicode, ambiguous),
        width => width,
    }
}

/// The width of a string as the sum of its cluster widths (no tab expansion
/// and no line breaks).
pub fn str_width(text: &str, profile: &WidthProfile) -> usize {
    if text.is_ascii() {
        return text.len();
    }
    clusters(text)
        .map(|(_, cluster)| cluster_width(cluster, profile))
        .sum()
}

/// Whether a symbol is exactly one printable cluster one cell wide, as
/// markers, fills and hatches must be.
pub fn is_narrow_symbol(symbol: &str, profile: &WidthProfile) -> bool {
    let mut parts = clusters(symbol);
    matches!((parts.next(), parts.next()), (Some((_, cluster)), None)
        if !cluster.chars().any(char::is_control) && cluster_width(cluster, profile) == 1)
}

/// Whether a single character is printable and one cell wide.
pub fn is_narrow_char(character: char, profile: &WidthProfile) -> bool {
    let mut buffer = [0; 4];
    is_narrow_symbol(character.encode_utf8(&mut buffer), profile)
}

/// Iterate rendered glyphs as `(source byte offset, symbol, cell width)`.
///
/// Each tab expands to spaces up to the next multiple of `tab_stop` (counted
/// from the last hard break), all sharing the tab's offset. Hard breaks
/// ([`is_hard_break`]) yield `"\n"` with width zero. Clusters with control
/// characters yield U+FFFD.
pub fn rendered_clusters(
    text: &str,
    profile: WidthProfile,
    tab_stop: usize,
) -> impl Iterator<Item = (usize, &str, usize)> {
    let tab_stop = tab_stop.max(1);
    let mut column = 0usize;
    clusters(text).flat_map(move |(offset, cluster)| {
        let (symbol, width, count) = if let [byte] = cluster.as_bytes() {
            match byte {
                b'\n' => {
                    column = 0;
                    ("\n", 0, 1)
                }
                b'\t' => {
                    let spaces = tab_stop - column % tab_stop;
                    column += spaces;
                    (" ", 1, spaces)
                }
                byte if byte.is_ascii_control() => {
                    column += 1;
                    ("\u{fffd}", 1, 1)
                }
                _ => {
                    column += 1;
                    (cluster, 1, 1)
                }
            }
        } else if is_hard_break(cluster) {
            column = 0;
            ("\n", 0, 1)
        } else {
            let symbol = display_symbol(cluster);
            let width = cluster_width(cluster, &profile);
            column += width;
            (symbol, width, 1)
        };
        core::iter::repeat_n((offset, symbol, width), count)
    })
}

/// The widest line of `text` in cells, with tabs expanded to [`TAB_STOP`].
pub fn max_line_width(text: &str, profile: WidthProfile) -> usize {
    let mut widest = 0;
    let mut line = 0;
    for (_, symbol, width) in rendered_clusters(text, profile, TAB_STOP) {
        if symbol == "\n" && width == 0 {
            widest = widest.max(line);
            line = 0;
        } else {
            line += width;
        }
    }
    widest.max(line)
}

// ─── Classification ─────────────────────────────────────────────────────────

const ZWJ: char = '\u{200d}';
const VS15: char = '\u{fe0e}';
const VS16: char = '\u{fe0f}';
const KEYCAP: char = '\u{20e3}';

fn is_regional_indicator(character: char) -> bool {
    matches!(character, '\u{1f1e6}'..='\u{1f1ff}')
}

fn is_skin_tone(character: char) -> bool {
    matches!(character, '\u{1f3fb}'..='\u{1f3ff}')
}

fn is_tag(character: char) -> bool {
    matches!(character, '\u{e0020}'..='\u{e007f}')
}

fn is_conjoining_jamo(character: char) -> bool {
    matches!(
        character,
        '\u{1100}'..='\u{11ff}' | '\u{a960}'..='\u{a97f}' | '\u{d7b0}'..='\u{d7ff}'
    )
}

/// Viramas of the Brahmic scripts from Devanagari to Sinhala, which join
/// conjuncts (UAX #29 rule GB9c and its forerunners).
fn is_virama(character: char) -> bool {
    matches!(
        character,
        '\u{94d}'
            | '\u{9cd}'
            | '\u{a4d}'
            | '\u{acd}'
            | '\u{b4d}'
            | '\u{bcd}'
            | '\u{c4d}'
            | '\u{ccd}'
            | '\u{d4d}'
            | '\u{dca}'
            | '\u{1039}'
            | '\u{17d2}'
    )
}

/// Spacing combining marks (General_Category Mc) of the Brahmic scripts
/// from Devanagari to Sinhala, plus Myanmar and Khmer.
fn is_spacing_mark(character: char) -> bool {
    matches!(
        character,
        '\u{903}'
            | '\u{93b}'
            | '\u{93e}'..='\u{940}'
            | '\u{949}'..='\u{94c}'
            | '\u{94e}'..='\u{94f}'
            | '\u{982}'..='\u{983}'
            | '\u{9be}'..='\u{9c0}'
            | '\u{9c7}'..='\u{9c8}'
            | '\u{9cb}'..='\u{9cc}'
            | '\u{9d7}'
            | '\u{a03}'
            | '\u{a3e}'..='\u{a40}'
            | '\u{a83}'
            | '\u{abe}'..='\u{ac0}'
            | '\u{ac9}'
            | '\u{acb}'..='\u{acc}'
            | '\u{b02}'..='\u{b03}'
            | '\u{b3e}'
            | '\u{b40}'
            | '\u{b47}'..='\u{b48}'
            | '\u{b4b}'..='\u{b4c}'
            | '\u{b57}'
            | '\u{bbe}'..='\u{bbf}'
            | '\u{bc1}'..='\u{bc2}'
            | '\u{bc6}'..='\u{bc8}'
            | '\u{bca}'..='\u{bcc}'
            | '\u{bd7}'
            | '\u{c01}'..='\u{c03}'
            | '\u{c41}'..='\u{c44}'
            | '\u{c82}'..='\u{c83}'
            | '\u{cbe}'
            | '\u{cc0}'..='\u{cc4}'
            | '\u{cc7}'..='\u{cc8}'
            | '\u{cca}'..='\u{ccb}'
            | '\u{cd5}'..='\u{cd6}'
            | '\u{cf3}'
            | '\u{d02}'..='\u{d03}'
            | '\u{d3e}'..='\u{d40}'
            | '\u{d46}'..='\u{d48}'
            | '\u{d4a}'..='\u{d4c}'
            | '\u{d57}'
            | '\u{d82}'..='\u{d83}'
            | '\u{dcf}'..='\u{dd1}'
            | '\u{dd8}'..='\u{ddf}'
            | '\u{df2}'..='\u{df3}'
            | '\u{102b}'..='\u{102c}'
            | '\u{1031}'
            | '\u{1038}'
            | '\u{103b}'..='\u{103c}'
            | '\u{17b6}'
            | '\u{17be}'..='\u{17c5}'
            | '\u{17c7}'..='\u{17c8}'
    )
}

fn is_ambiguous(character: char) -> bool {
    !character.is_ascii() && character.width() != character.width_cjk()
}

/// Classify a cluster for width overrides and cursor re-synchronisation.
pub fn classify(cluster: &str) -> ClusterClass {
    if cluster.is_ascii() {
        return ClusterClass::Other;
    }
    let mut zwj = false;
    let mut vs15 = false;
    let mut vs16 = false;
    let mut keycap = false;
    let mut regional = 0;
    let mut skin = false;
    let mut tag = false;
    let mut jamo = false;
    let mut virama_joined = false;
    let mut spacing = false;
    let mut ambiguous = false;
    let mut previous_virama = false;
    for character in cluster.chars() {
        if previous_virama && character != ZWJ {
            virama_joined = true;
        }
        previous_virama = is_virama(character);
        match character {
            ZWJ => zwj = true,
            VS15 => vs15 = true,
            VS16 => vs16 = true,
            KEYCAP => keycap = true,
            character if is_regional_indicator(character) => regional += 1,
            character if is_skin_tone(character) => skin = true,
            character if is_tag(character) => tag = true,
            character if is_conjoining_jamo(character) => jamo = true,
            character if is_spacing_mark(character) => spacing = true,
            character if is_ambiguous(character) => ambiguous = true,
            _ => {}
        }
    }
    if tag {
        ClusterClass::EmojiTag
    } else if zwj && cluster.chars().any(is_pictographic) {
        ClusterClass::EmojiZwj
    } else if keycap {
        ClusterClass::Keycap
    } else if regional >= 2 {
        ClusterClass::Flag
    } else if regional == 1 {
        ClusterClass::LoneRegional
    } else if skin {
        ClusterClass::EmojiModifier
    } else if vs16 {
        ClusterClass::EmojiVs16
    } else if vs15 {
        ClusterClass::EmojiVs15
    } else if jamo {
        ClusterClass::HangulJamo
    } else if virama_joined {
        ClusterClass::IndicConjunct
    } else if spacing {
        ClusterClass::IndicSpacing
    } else if ambiguous {
        ClusterClass::Ambiguous
    } else {
        ClusterClass::Other
    }
}

/// Characters of the emoji and symbol blocks that take part in emoji ZWJ
/// sequences (a superset approximation of Extended_Pictographic).
fn is_pictographic(character: char) -> bool {
    matches!(
        character,
        '\u{a9}'
            | '\u{ae}'
            | '\u{203c}'
            | '\u{2049}'
            | '\u{2122}'
            | '\u{2139}'
            | '\u{2194}'..='\u{21aa}'
            | '\u{2300}'..='\u{23ff}'
            | '\u{24c2}'
            | '\u{25aa}'..='\u{25fe}'
            | '\u{2600}'..='\u{27bf}'
            | '\u{2934}'..='\u{2935}'
            | '\u{2b05}'..='\u{2b55}'
            | '\u{3030}'
            | '\u{303d}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1f000}'..='\u{1faff}'
    )
}

// ─── Fallback table ─────────────────────────────────────────────────────────

/// What a session knows about the terminal it writes to. Every field is
/// optional; the fallback table matches on whichever are present.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TerminalIdentity<'a> {
    /// `TERM_PROGRAM`.
    pub term_program: Option<&'a str>,
    /// `TERM`.
    pub term: Option<&'a str>,
    /// `VTE_VERSION` is set.
    pub vte: bool,
    /// `WT_SESSION` is set.
    pub windows_terminal: bool,
    /// The XTVERSION reply (`ESC P > | text ESC \`), when the terminal answered.
    pub xtversion: Option<&'a str>,
}

/// One row of the fallback table.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackRow {
    /// The row's name, as `text_width_state` reports it.
    pub name: &'static str,
    /// The profile to use without mode 2027.
    pub profile: WidthProfile,
    /// Whether the terminal uses grapheme widths when DEC mode 2027 is on.
    pub mode_2027: bool,
}

/// The default profile with fixed class overrides, indexed as
/// [`ClusterClass::UNCERTAIN`] (a `const` stand-in for `with_override`).
const fn overridden<const N: usize>(overrides: [(usize, u8); N]) -> WidthProfile {
    let mut profile = WidthProfile::DEFAULT;
    let mut index = 0;
    while index < N {
        profile.overrides[overrides[index].0] = overrides[index].1;
        index += 1;
    }
    profile
}

// Class indexes in `ClusterClass::UNCERTAIN` order.
const AT_VS16: usize = 0;
const AT_VS15: usize = 1;
const AT_ZWJ_SEQUENCE: usize = 2;
const AT_MODIFIER: usize = 3;
const AT_KEYCAP_SEQUENCE: usize = 6;
const AT_TAG_SEQUENCE: usize = 7;
const AT_JAMO: usize = 8;
const AT_SPACING: usize = 9;
const CODEPOINTS: u8 = CODEPOINTS_OVERRIDE;

/// The fallback rows. Data, not API: rows change when a support-matrix run
/// of the `text_probe` example measures a terminal (docs/support-matrix.md
/// lists each row's source).
#[doc(hidden)]
pub const FALLBACK_TABLE: [FallbackRow; 8] = [
    // Kitty, WezTerm, Ghostty, foot, Contour (design; not measured yet).
    FallbackRow {
        name: "modern",
        profile: WidthProfile::DEFAULT,
        mode_2027: true,
    },
    // iTerm2 (design; not measured yet).
    FallbackRow {
        name: "iterm2",
        profile: WidthProfile::DEFAULT,
        mode_2027: false,
    },
    // Windows Terminal (design; not measured yet).
    FallbackRow {
        name: "windows_terminal",
        profile: WidthProfile::DEFAULT,
        mode_2027: false,
    },
    // GNOME Terminal, Tilix and other VTE terminals (design; not measured yet).
    FallbackRow {
        name: "vte",
        profile: overridden([(AT_VS16, 1), (AT_ZWJ_SEQUENCE, CODEPOINTS)]),
        mode_2027: false,
    },
    // Measured with tmux 3.8.
    FallbackRow {
        name: "tmux",
        profile: overridden([(AT_VS15, 2), (AT_SPACING, 1)]),
        mode_2027: false,
    },
    // Measured with GNU Screen 4.00.03.
    FallbackRow {
        name: "screen",
        profile: overridden([
            (AT_VS16, 1),
            (AT_ZWJ_SEQUENCE, 3),
            (AT_KEYCAP_SEQUENCE, 1),
            (AT_TAG_SEQUENCE, 7),
        ]),
        mode_2027: false,
    },
    // Measured with xterm.js 5.5.0 (also the VS Code terminal).
    FallbackRow {
        name: "xterm_js",
        profile: overridden([
            (AT_VS16, 1),
            (AT_ZWJ_SEQUENCE, 3),
            (AT_KEYCAP_SEQUENCE, 1),
            (AT_TAG_SEQUENCE, 1),
        ]),
        mode_2027: false,
    },
    // xterm, the Linux console, conhost and anything unrecognised (design).
    FallbackRow {
        name: "unknown",
        profile: overridden([
            (AT_VS16, 1),
            (AT_ZWJ_SEQUENCE, CODEPOINTS),
            (AT_MODIFIER, CODEPOINTS),
            (AT_TAG_SEQUENCE, CODEPOINTS),
            (AT_JAMO, CODEPOINTS),
        ]),
        mode_2027: false,
    },
];

fn row(name: &str) -> FallbackRow {
    FALLBACK_TABLE
        .into_iter()
        .find(|row| row.name == name)
        .unwrap_or(FALLBACK_TABLE[FALLBACK_TABLE.len() - 1])
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// The fallback row for a terminal. XTVERSION wins over the environment
/// (it names the terminal that answers, also through SSH), then
/// `TERM_PROGRAM`, `WT_SESSION`, `VTE_VERSION` and `TERM`.
#[doc(hidden)]
pub fn fallback_row(identity: &TerminalIdentity<'_>) -> FallbackRow {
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

#[cfg(test)]
mod tests {
    use alloc::{string::String, vec::Vec};

    use super::*;

    fn segmented(text: &str) -> Vec<(usize, &str)> {
        text.grapheme_indices(true).collect()
    }

    #[test]
    fn line_break_opportunities_follow_uax14() {
        let breaks = |text: &str| line_break_opportunities(text).collect::<Vec<_>>();
        // After spaces, not before them, and not at the end of the text.
        assert_eq!(breaks("ab cd"), [3]);
        // Between ideographs, but not before fullwidth closing punctuation.
        assert_eq!(breaks("中文，好"), [3, 9]);
        // After U+200B; never at U+2060 or a no-break space.
        assert_eq!(breaks("a\u{200b}b"), [4]);
        assert_eq!(breaks("a\u{2060}b c\u{a0}d"), [6]);
        // Thai has no opportunities without a dictionary.
        assert_eq!(breaks("สวัสดีครับ"), []);
        // A line feed is a mandatory break.
        assert_eq!(breaks("a\nb"), [2]);
        assert_eq!(LineBreaks::default(), LineBreaks::Spaces);
    }

    #[test]
    fn clusters_equal_the_segmenter_on_mixed_text() {
        let samples = [
            "",
            "a",
            "ab",
            "\r\n",
            "a\r\nb\rc\n",
            "e\u{301}",
            "ae\u{301}x",
            "a\u{200d}b",
            "1\u{fe0f}\u{20e3}#",
            "\u{1f1ef}\u{1f1f5}\u{1f1fa}a\u{1f1e6}\u{1f1e7}\u{1f1e8}",
            "x\u{600}1y",
            "\u{915}\u{94d}\u{937}a\u{93f}",
            "Z\u{351}\u{36b}\u{343}\u{36a}\u{302}o\u{317}\u{347}",
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} done \u{2705}!",
            "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}",
            "tab\tthen\u{2028}line",
        ];
        for sample in samples {
            assert_eq!(
                clusters(sample).collect::<Vec<_>>(),
                segmented(sample),
                "{sample:?}"
            );
        }
        // Every pair of a small alphabet that mixes ASCII with joiners,
        // marks, prepend characters and regional indicators.
        let alphabet = [
            "a",
            "\r",
            "\n",
            " ",
            "\u{301}",
            "\u{200d}",
            "\u{fe0f}",
            "\u{600}",
            "\u{1f1e6}",
            "\u{1f468}",
            "\u{94d}",
            "\u{915}",
            "\u{1100}",
            "\u{1161}",
            "\u{e0067}",
        ];
        let mut text = String::new();
        for first in alphabet {
            for second in alphabet {
                for third in alphabet {
                    text.clear();
                    text.push_str(first);
                    text.push_str(second);
                    text.push_str(third);
                    text.push('x');
                    assert_eq!(
                        clusters(&text).collect::<Vec<_>>(),
                        segmented(&text),
                        "{text:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_default_profile_is_unicode_width_per_cluster() {
        let profile = WidthProfile::DEFAULT;
        for text in [
            "a",
            "中",
            "e\u{301}",
            "\u{1f468}\u{200d}\u{1f469}",
            "\u{b1}",
            "\u{2764}\u{fe0f}",
        ] {
            assert_eq!(cluster_width(text, &profile), text.width(), "{text}");
        }
        assert_eq!(
            cluster_width(
                "\u{b1}",
                &WidthProfile::new(WidthBase::Unicode, AmbiguousWidth::Wide)
            ),
            2
        );
        // Controls are drawn as U+FFFD, narrow under every profile.
        for profile in [
            WidthProfile::DEFAULT,
            WidthProfile::new(WidthBase::Codepoints, AmbiguousWidth::Wide),
        ] {
            assert_eq!(cluster_width("\u{1b}", &profile), 1);
            assert_eq!(cluster_width("\u{85}", &profile), 1);
        }
    }

    #[test]
    fn bases_and_overrides_change_uncertain_clusters_only() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        let codepoints = WidthProfile::new(WidthBase::Codepoints, AmbiguousWidth::Narrow);
        assert_eq!(cluster_width(family, &codepoints), 8);
        assert_eq!(cluster_width("中", &codepoints), 2);
        let grapheme = WidthProfile::new(WidthBase::Grapheme, AmbiguousWidth::Narrow);
        assert_eq!(cluster_width("\u{2764}\u{fe0f}", &grapheme), 2);
        assert_eq!(cluster_width("\u{231a}\u{fe0e}", &grapheme), 1);
        assert_eq!(cluster_width("\u{1f1ef}\u{1f1f5}", &grapheme), 2);
        assert_eq!(cluster_width(family, &grapheme), 2);
        let narrow_vs16 = WidthProfile::DEFAULT
            .with_override(ClusterClass::EmojiVs16, Some(ClassWidth::Cells(1)))
            .with_override(ClusterClass::EmojiZwj, Some(ClassWidth::Codepoints));
        assert!(!narrow_vs16.is_default());
        assert_eq!(cluster_width("\u{2764}\u{fe0f}", &narrow_vs16), 1);
        assert_eq!(cluster_width(family, &narrow_vs16), 8);
        assert_eq!(cluster_width("中", &narrow_vs16), 2);
        assert_eq!(
            narrow_vs16.overrides().collect::<Vec<_>>(),
            [
                (ClusterClass::EmojiVs16, ClassWidth::Cells(1)),
                (ClusterClass::EmojiZwj, ClassWidth::Codepoints)
            ]
        );
        assert_eq!(
            narrow_vs16
                .with_override(ClusterClass::EmojiVs16, None)
                .with_override(ClusterClass::EmojiZwj, None),
            WidthProfile::DEFAULT
        );
        assert_eq!(
            WidthProfile::DEFAULT.with_override(ClusterClass::Other, Some(ClassWidth::Cells(3))),
            WidthProfile::DEFAULT
        );
    }

    #[test]
    fn every_probe_cluster_is_one_cluster_of_its_class() {
        for class in ClusterClass::UNCERTAIN
            .iter()
            .copied()
            .chain([ClusterClass::Other])
        {
            let cluster = class.probe_cluster();
            assert_eq!(clusters(cluster).count(), 1, "{class}");
            assert_eq!(classify(cluster), class, "{class}");
            assert_eq!(ClusterClass::from_name(class.name()), Some(class));
        }
        assert_eq!(ClusterClass::from_name("nope"), None);
        assert_eq!(classify("中"), ClusterClass::Other);
        assert_eq!(classify("e\u{301}"), ClusterClass::Other);
        assert_eq!(classify("a\u{200d}"), ClusterClass::Other);
    }

    #[test]
    fn rendered_clusters_expand_tabs_and_break_on_every_line_separator() {
        let rendered: Vec<_> =
            rendered_clusters("a\tb\u{2028}c\u{85}\td\r\n\u{1b}", WidthProfile::DEFAULT, 4)
                .collect();
        assert_eq!(
            rendered,
            [
                (0, "a", 1),
                (1, " ", 1),
                (1, " ", 1),
                (1, " ", 1),
                (2, "b", 1),
                (3, "\n", 0),
                (6, "c", 1),
                (7, "\n", 0),
                (9, " ", 1),
                (9, " ", 1),
                (9, " ", 1),
                (9, " ", 1),
                (10, "d", 1),
                (11, "\n", 0),
                (13, "\u{fffd}", 1),
            ]
        );
        assert_eq!(
            max_line_width("ab\u{2029}abcd\nx", WidthProfile::DEFAULT),
            4
        );
        assert_eq!(
            str_width(
                "中a\u{b1}",
                &WidthProfile::new(WidthBase::Unicode, AmbiguousWidth::Wide)
            ),
            5
        );
    }

    #[test]
    fn narrow_symbols_are_one_printable_cell() {
        let profile = WidthProfile::DEFAULT;
        assert!(is_narrow_symbol("x", &profile));
        assert!(is_narrow_symbol("e\u{301}", &profile));
        assert!(is_narrow_symbol("\u{b1}", &profile));
        assert!(!is_narrow_symbol(
            "\u{b1}",
            &WidthProfile::new(WidthBase::Unicode, AmbiguousWidth::Wide)
        ));
        assert!(!is_narrow_symbol("中", &profile));
        assert!(!is_narrow_symbol("ab", &profile));
        assert!(!is_narrow_symbol("", &profile));
        assert!(!is_narrow_symbol("\t", &profile));
        assert!(is_narrow_char('•', &profile));
        assert!(!is_narrow_char('\u{7f}', &profile));
    }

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
                .map(|class| cluster_width(class.probe_cluster(), &row.profile))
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

    #[cfg(feature = "std")]
    #[test]
    fn a_scope_sets_the_active_profile_and_restores_it() {
        let wide = WidthProfile::new(WidthBase::Unicode, AmbiguousWidth::Wide);
        assert!(active_profile().is_default());
        let inner = with_profile(wide, || {
            let nested = with_profile(WidthProfile::DEFAULT, active_profile);
            (active_profile(), nested)
        });
        assert_eq!(inner, (wide, WidthProfile::DEFAULT));
        assert!(active_profile().is_default());
        let panicked = std::panic::catch_unwind(|| with_profile(wide, || panic!("scope")));
        assert!(panicked.is_err());
        assert!(active_profile().is_default());
    }
}
