//! Bidirectional text (UAX #9) for display lines.
//!
//! Text is stored and wrapped in logical order. After wrapping, each display
//! line is reordered into visual order with rules L1 to L4: [`BidiText`]
//! resolves the embedding levels of a whole text once (with `unicode-bidi`),
//! and [`BidiText::line`] returns the visual order of one line's clusters,
//! so a cluster is always moved whole. Clusters in right-to-left runs show
//! their mirrored glyph ([`mirror`], rule L4).
//!
//! Reordering is opt-in: a [`Bidi`] context with `reorder` off (the
//! default, [`Bidi::OFF`]) lays out every text exactly as before. With it
//! on, text without right-to-left characters or explicit directional
//! controls ([`needs_bidi`]) still skips the algorithm unless the paragraph
//! direction is [`TextDirection::Rtl`].
//!
//! With the `std` feature a thread can set an active context for a scope
//! ([`with_bidi`]); rich text layout uses [`active_bidi`], which is
//! [`Bidi::OFF`] outside such a scope and always in `no_std` builds, where
//! [`crate::RichText::layout_with_bidi`] takes the context explicitly.

use alloc::{string::String, vec::Vec};
use core::ops::Range;

use unicode_bidi::{BidiClass, BidiInfo, Level, ParagraphInfo};

use crate::bidi_mirroring::MIRRORS;

/// The paragraph direction of a text: the `direction` style property.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TextDirection {
    /// The first strong character decides (rules P2 and P3), left to right
    /// when there is none.
    #[default]
    Auto,
    /// Left to right.
    Ltr,
    /// Right to left.
    Rtl,
}

impl TextDirection {
    /// The stylesheet and protocol name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }

    /// The direction with a stylesheet or protocol name.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Auto, Self::Ltr, Self::Rtl]
            .into_iter()
            .find(|direction| direction.name() == name)
    }
}

/// How text layout treats bidirectional text.
///
/// New fields may be added in a minor release, so build the value with
/// [`Bidi::new`], [`Bidi::OFF`] and the `with_*` setters rather than a
/// struct literal.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Bidi {
    /// Reorder display lines into visual order.
    pub reorder: bool,
    /// The paragraph direction. An explicit [`TextDirection::Rtl`] resolves
    /// `start` and `end` alignment to the right even without reordering.
    pub direction: TextDirection,
}

impl Bidi {
    /// No reordering and the automatic direction: plain left-to-right layout.
    pub const OFF: Self = Self {
        reorder: false,
        direction: TextDirection::Auto,
    };

    /// A context that reorders when `reorder` is set, with paragraph direction `direction`.
    pub const fn new(reorder: bool, direction: TextDirection) -> Self {
        Self { reorder, direction }
    }

    /// The same context, reordering display lines into visual order or not.
    #[must_use]
    pub const fn with_reorder(mut self, value: bool) -> Self {
        self.reorder = value;
        self
    }

    /// The same context with the paragraph direction `value`.
    #[must_use]
    pub const fn with_direction(mut self, value: TextDirection) -> Self {
        self.direction = value;
        self
    }

    /// Whether laying out `text` in this context can differ from plain
    /// left-to-right layout.
    pub fn affects(&self, text: &str) -> bool {
        self.direction == TextDirection::Rtl || (self.reorder && needs_bidi(text))
    }
}

// ─── Active context ─────────────────────────────────────────────────────────

#[cfg(feature = "std")]
std::thread_local! {
    static ACTIVE: core::cell::Cell<Bidi> = const { core::cell::Cell::new(Bidi::OFF) };
}

/// The bidi context layout on this thread uses: the one set by the innermost
/// [`with_bidi`] scope, otherwise [`Bidi::OFF`].
#[inline]
pub fn active_bidi() -> Bidi {
    #[cfg(feature = "std")]
    {
        ACTIVE.with(core::cell::Cell::get)
    }
    #[cfg(not(feature = "std"))]
    {
        Bidi::OFF
    }
}

/// Run `scope` with `bidi` active on this thread, restoring the previous
/// context afterwards (also when `scope` panics).
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn with_bidi<T>(bidi: Bidi, scope: impl FnOnce() -> T) -> T {
    struct Restore(Bidi);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.with(|active| active.set(self.0));
        }
    }
    let _restore = Restore(ACTIVE.with(|active| active.replace(bidi)));
    scope()
}

// ─── Prefilter and mirroring ────────────────────────────────────────────────

/// Whether `text` contains a right-to-left character (bidi class R or AL),
/// an Arabic number (AN) or an explicit directional control, the only text
/// the bidi algorithm can reorder.
///
/// ASCII text is rejected without decoding, and only scalars in the blocks
/// that hold such characters are looked up.
pub fn needs_bidi(text: &str) -> bool {
    !text.is_ascii() && text.chars().any(is_strong_rtl_or_explicit)
}

fn is_strong_rtl_or_explicit(character: char) -> bool {
    let candidate = matches!(
        u32::from(character),
        0x0590..=0x08FF
            | 0x200F
            | 0x202A..=0x202E
            | 0x2066..=0x2069
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFE
            | 0x10800..=0x10FFF
            | 0x1E800..=0x1EFFF
    );
    candidate
        && matches!(
            unicode_bidi::bidi_class(character),
            BidiClass::R
                | BidiClass::AL
                | BidiClass::AN
                | BidiClass::LRE
                | BidiClass::LRO
                | BidiClass::RLE
                | BidiClass::RLO
                | BidiClass::PDF
                | BidiClass::LRI
                | BidiClass::RLI
                | BidiClass::FSI
                | BidiClass::PDI
        )
}

/// The glyph that mirrors `character` in a right-to-left run
/// (`Bidi_Mirroring_Glyph`, rule L4), such as `)` for `(`.
pub fn mirror(character: char) -> Option<char> {
    MIRRORS
        .binary_search_by_key(&character, |&(from, _)| from)
        .ok()
        .map(|index| MIRRORS[index].1)
}

/// `cluster` with its first character mirrored, when it has a mirror.
pub fn mirror_cluster(cluster: &str) -> Option<String> {
    let mut characters = cluster.chars();
    let mirrored = mirror(characters.next()?)?;
    let mut text = String::with_capacity(cluster.len());
    text.push(mirrored);
    text.push_str(characters.as_str());
    Some(text)
}

// ─── Levels and visual order ────────────────────────────────────────────────

/// The resolved bidi levels of a text, computed once for all its lines.
///
/// Hard breaks that are paragraph separators (LF, CR, NEL, U+2029) start a
/// new paragraph, so with [`TextDirection::Auto`] each paragraph takes its own
/// direction from its first strong character.
pub struct BidiText<'text> {
    info: Option<BidiInfo<'text>>,
    direction: TextDirection,
}

impl core::fmt::Debug for BidiText<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("BidiText")
            .field("reorders", &self.reorders())
            .field("direction", &self.direction)
            .finish()
    }
}

impl<'text> BidiText<'text> {
    /// Resolve `text` in the context `bidi`. Without `reorder`, or for text
    /// that [`needs_bidi`] rejects in a paragraph that is not explicitly
    /// right to left, nothing is computed and every line keeps its order.
    pub fn new(text: &'text str, bidi: Bidi) -> Self {
        let run = bidi.reorder && (bidi.direction == TextDirection::Rtl || needs_bidi(text));
        let level = match bidi.direction {
            TextDirection::Auto => None,
            TextDirection::Ltr => Some(Level::ltr()),
            TextDirection::Rtl => Some(Level::rtl()),
        };
        Self {
            info: run.then(|| BidiInfo::new(text, level)),
            direction: bidi.direction,
        }
    }

    /// Whether lines of this text may be reordered.
    pub fn reorders(&self) -> bool {
        self.info.is_some()
    }

    /// Whether the paragraph holding the byte `offset` runs right to left.
    pub fn is_rtl(&self, offset: usize) -> bool {
        match &self.info {
            Some(info) => paragraph(info, offset)
                .map_or(self.direction == TextDirection::Rtl, |para| {
                    para.level.is_rtl()
                }),
            None => self.direction == TextDirection::Rtl,
        }
    }

    /// The visual order of one display line, given the byte ranges of its
    /// clusters in logical order. The clusters must lie in one paragraph
    /// and must not include the hard break that ends it.
    pub fn line(&self, clusters: &[Range<usize>]) -> VisualLine {
        let Some(info) = &self.info else {
            return VisualLine::identity(clusters.len());
        };
        let Some(para) = clusters
            .first()
            .and_then(|first| paragraph(info, first.start))
        else {
            return VisualLine::identity(clusters.len());
        };
        let mut levels: Vec<Level> = clusters
            .iter()
            .map(|cluster| {
                info.levels
                    .get(cluster.start)
                    .copied()
                    .unwrap_or(para.level)
            })
            .collect();
        // Rule L1: segment separators, and whitespace before them or at the
        // end of the line, take the paragraph level.
        let mut trailing = true;
        for (index, cluster) in clusters.iter().enumerate().rev() {
            let class = info
                .original_classes
                .get(cluster.start)
                .copied()
                .unwrap_or(BidiClass::L);
            match class {
                BidiClass::S | BidiClass::B => {
                    levels[index] = para.level;
                    trailing = true;
                }
                BidiClass::WS
                | BidiClass::FSI
                | BidiClass::LRI
                | BidiClass::RLI
                | BidiClass::PDI
                | BidiClass::BN
                | BidiClass::LRE
                | BidiClass::RLE
                | BidiClass::LRO
                | BidiClass::RLO
                | BidiClass::PDF
                    if trailing =>
                {
                    levels[index] = para.level;
                }
                _ => trailing = false,
            }
        }
        let order = if levels.iter().all(|level| level.is_ltr()) {
            (0..levels.len()).collect()
        } else {
            BidiInfo::reorder_visual(&levels)
        };
        VisualLine {
            order,
            rtl: levels.iter().map(Level::is_rtl).collect(),
        }
    }
}

fn paragraph<'a>(info: &'a BidiInfo<'_>, offset: usize) -> Option<&'a ParagraphInfo> {
    info.paragraphs
        .iter()
        .find(|para| para.range.contains(&offset))
        .or_else(|| info.paragraphs.last())
}

/// The visual order of the clusters of one display line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualLine {
    order: Vec<usize>,
    rtl: Vec<bool>,
}

impl VisualLine {
    /// A line shown in logical order.
    pub fn identity(clusters: usize) -> Self {
        Self {
            order: (0..clusters).collect(),
            rtl: alloc::vec![false; clusters],
        }
    }

    /// Logical cluster indices from left to right.
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Whether the logical cluster `index` lies in a right-to-left run (an
    /// odd embedding level), where it shows its mirrored glyph.
    pub fn is_rtl(&self, index: usize) -> bool {
        self.rtl.get(index).copied().unwrap_or(false)
    }

    /// Whether the line keeps its logical order.
    pub fn is_identity(&self) -> bool {
        self.order
            .iter()
            .enumerate()
            .all(|(at, &index)| at == index)
    }

    /// The visual position of each logical cluster (the inverse of
    /// [`VisualLine::order`]).
    pub fn positions(&self) -> Vec<usize> {
        let mut positions = alloc::vec![0; self.order.len()];
        for (at, &index) in self.order.iter().enumerate() {
            positions[index] = at;
        }
        positions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{string::ToString, vec};

    fn clusters(text: &str) -> Vec<Range<usize>> {
        crate::text::clusters(text)
            .map(|(offset, cluster)| offset..offset + cluster.len())
            .collect()
    }

    fn visual(text: &str, bidi: Bidi) -> String {
        let resolved = BidiText::new(text, bidi);
        let ranges = clusters(text);
        let line = resolved.line(&ranges);
        line.order()
            .iter()
            .map(|&index| {
                let cluster = &text[ranges[index].clone()];
                if line.is_rtl(index) {
                    mirror_cluster(cluster).unwrap_or_else(|| cluster.to_string())
                } else {
                    cluster.to_string()
                }
            })
            .collect()
    }

    const ON: Bidi = Bidi::new(true, TextDirection::Auto);

    #[test]
    fn prefilter_accepts_only_rtl_and_explicit_controls() {
        for text in [
            "",
            "plain ASCII",
            "héllo wörld",
            "日本語",
            "it’s — fine",
            "\u{200e}",
        ] {
            assert!(!needs_bidi(text), "{text}");
        }
        for text in [
            "שלום",
            "مرحبا",
            "٤٢",
            "a\u{202e}b",
            "\u{2067}x\u{2069}",
            "\u{200f}",
            "\u{fb1d}",
            "\u{10900}",
        ] {
            assert!(needs_bidi(text), "{text}");
        }
    }

    #[test]
    fn hebrew_with_numbers_reverses_words_and_keeps_numbers() {
        assert_eq!(
            visual("גרסה 2.5 שוחררה ב-2026", ON),
            "2026-ב הררחוש 2.5 הסרג"
        );
        assert!(BidiText::new("גרסה 2.5", ON).is_rtl(0));
    }

    #[test]
    fn latin_inside_hebrew_stays_left_to_right() {
        assert_eq!(visual("קובץ README.md נשמר", ON), "רמשנ README.md ץבוק");
    }

    #[test]
    fn combining_marks_stay_on_their_base() {
        for text in ["שָׁלוֹם", "مَرْحَبًا"] {
            let reversed: String = crate::text::clusters(text)
                .map(|(_, cluster)| cluster)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            assert_eq!(visual(text, ON), reversed);
        }
    }

    #[test]
    fn brackets_mirror_in_right_to_left_runs() {
        assert_eq!(visual("(שלום)", ON), "(םולש)");
        assert_eq!(
            visual("a (b) c", Bidi::new(true, TextDirection::Rtl)),
            "a (b) c"
        );
        assert_eq!(mirror('('), Some(')'));
        assert_eq!(mirror('«'), Some('»'));
        assert_eq!(mirror('a'), None);
        assert!(MIRRORS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(MIRRORS.iter().all(|&(from, to)| mirror(to) == Some(from)));
    }

    #[test]
    fn trailing_whitespace_takes_the_paragraph_level() {
        // L1: the trailing space of a right-to-left paragraph sits on the
        // left, where the line ends.
        assert_eq!(visual("שלום ", ON), " םולש");
        assert_eq!(visual("abc ", Bidi::new(true, TextDirection::Rtl)), " abc");
    }

    #[test]
    fn left_to_right_text_is_never_reordered() {
        for text in ["hello (world)", "a\tb", "日本語 text"] {
            let resolved = BidiText::new(text, ON);
            assert!(!resolved.reorders());
            assert!(resolved.line(&clusters(text)).is_identity());
            assert!(!resolved.is_rtl(0));
        }
        let off = BidiText::new("שלום", Bidi::OFF);
        assert!(!off.reorders() && !off.is_rtl(0));
        let explicit = BidiText::new("שלום", Bidi::new(false, TextDirection::Rtl));
        assert!(!explicit.reorders() && explicit.is_rtl(0));
    }

    #[test]
    fn paragraphs_take_their_own_direction() {
        let text = "abc\nשלום";
        let resolved = BidiText::new(text, ON);
        assert!(!resolved.is_rtl(0));
        assert!(resolved.is_rtl(4));
        let second = clusters(text)[4..].to_vec();
        assert_eq!(resolved.line(&second).order(), [3, 2, 1, 0]);
    }

    #[test]
    fn positions_invert_the_order() {
        let line = BidiText::new("ab שלום", ON).line(&clusters("ab שלום"));
        assert_eq!(line.order(), [0, 1, 2, 6, 5, 4, 3]);
        assert_eq!(line.positions(), [0, 1, 2, 6, 5, 4, 3]);
        assert_eq!(VisualLine::identity(2).positions(), vec![0, 1]);
    }

    #[test]
    fn direction_names_round_trip() {
        for direction in [TextDirection::Auto, TextDirection::Ltr, TextDirection::Rtl] {
            assert_eq!(TextDirection::from_name(direction.name()), Some(direction));
        }
        assert_eq!(TextDirection::from_name("up"), None);
        assert!(Bidi::new(false, TextDirection::Rtl).affects("abc"));
        assert!(!Bidi::new(false, TextDirection::Auto).affects("שלום"));
        assert!(Bidi::new(true, TextDirection::Auto).affects("שלום"));
        assert!(!Bidi::new(true, TextDirection::Ltr).affects("abc"));
    }
}
