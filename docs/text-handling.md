# Text handling

Termite measures text in **grapheme clusters** (UAX #29 extended grapheme
clusters): an emoji ZWJ sequence, a flag, a letter with combining marks or a
Devanagari conjunct is one unit that is never split, wrapped through or
partly painted. Each cluster occupies a number of terminal **cells**, and
terminals do not all agree on that number. This guide covers how Termite
decides cell widths, how to adapt them to the terminal in front of the user,
how lines break, how editing, right-to-left text and input methods work, and
what stays the same unless you opt in.

## At a glance

Everything that changes what is drawn or written to the terminal is opt-in.
Without any of these settings, frames and terminal bytes are the same as in
earlier versions.

| Feature | Default | Turn it on |
| --- | --- | --- |
| [Width profiles](#width-profiles) | `unicode` base, ambiguous narrow | Rust `Session::set_text_width`, the `text_width` request, `TERMITE_TEXT_WIDTH` |
| [Fallback table](#the-fallback-table) and [width probe](#the-width-probe) | Off | `TextWidth::fallback()` and `TextWidth::probe()`, `"profile": "fallback"` and `"probe": true`, `TERMITE_TEXT_WIDTH=fallback` or `probe` |
| [Cursor re-synchronisation](#cursor-re-synchronisation) | On with any width setting other than the default | `resync` in the same setting |
| [Line breaking](#line-breaking) at Unicode opportunities | Off: wrapped text breaks after spaces | The stylesheet value `text-wrap: unicode` |
| [Word movement](#editing) in fields and editors | Off | Rust `Editor::word_movement`, scene `options.word_movement` |
| [Bidirectional text](#bidirectional-text) | Off: logical order | Rust `Session::set_bidi`, the `set_bidi` request, `TERMITE_BIDI` |
| Caret movement on right-to-left lines | Visual | `caret_movement: logical` |
| [Terminal caret following](#input-methods) for input methods | Off | Rust `Session::set_terminal_caret`, the `set_terminal_caret` request |
| [Committed text and composition](#input-methods) | Accepted from every transport | The `text` and `compose` inputs |

Clusters, the line separators and the grapheme-aware editing rules apply
always; they do not change what ASCII text draws.

## The default

Without any setting, a cluster is as wide as
[`unicode-width`](https://crates.io/crates/unicode-width) says for the whole
cluster, East Asian ambiguous characters (`±`, `°`, `①`, box drawing) are one
cell, a tab expands to the next multiple of 8 columns, and a cluster with a
control character is drawn as U+FFFD (one cell). LF, CR LF, NEL (U+0085),
LINE SEPARATOR (U+2028) and PARAGRAPH SEPARATOR (U+2029) end a line.

This is what Termite has always drawn, apart from the line separators, which
earlier versions drew as glyphs. Frames, snapshots and the bytes written to
the terminal are unchanged by everything below until you turn it on.

## Width profiles

A **width profile** (`termite::text::WidthProfile`, shared by every widget,
the painter and the terminal writer) has three parts:

- **base**: `unicode` (the default), `grapheme` (the width of the cluster's
  first scalar, 2 with VS16 and 1 with VS15, the rule terminals use in DEC
  mode 2027), or `codepoints` (the sum of per-code-point widths, as terminals
  without cluster support draw text: a family emoji is 6 or 8 cells).
- **ambiguous**: `narrow` (default) or `wide`, for East Asian ambiguous
  characters. Termite never picks `wide` from the locale; set it explicitly.
  Termite's own single-cell glyphs (borders, markers, gauges) stay one cell.
- **overrides**: a width per **cluster class**, applied last.

The cluster classes are the cases terminals disagree on:

| Class | Example | What it is |
| --- | --- | --- |
| `emoji_vs16` | ❤️ | A text-presentation symbol with VS16 |
| `emoji_vs15` | ⌚︎ | An emoji-presentation symbol with VS15 |
| `emoji_zwj` | 👨‍👩‍👧 | An emoji ZWJ sequence |
| `emoji_modifier` | 👍🏽 | An emoji with a skin-tone modifier |
| `flag` | 🇯🇵 | A regional indicator pair |
| `lone_regional` | 🇦 | A regional indicator without a partner |
| `keycap` | 1️⃣ | A keycap sequence |
| `emoji_tag` | 🏴󠁧󠁢󠁳󠁣󠁴󠁿 | An emoji tag sequence (subdivision flags) |
| `hangul_jamo` | 한 (as L V T) | Conjoining Hangul jamo |
| `indic_spacing` | कि | A cluster with an Indic spacing mark |
| `indic_conjunct` | क्ष | A cluster joined by a virama |
| `ambiguous` | ± | A cluster with an East Asian ambiguous character |

An override is a fixed number of cells (0 to 8) or `codepoints`.

## Choosing a profile

From Rust:

```rust
use termite::{TextWidth, TextWidthBase, text::{AmbiguousWidth, ClassWidth, ClusterClass}};

let mut setting = TextWidth {
    base: TextWidthBase::Unicode,
    ambiguous: AmbiguousWidth::Wide,
    ..TextWidth::default()
};
setting.set_override(ClusterClass::EmojiVs16, ClassWidth::Cells(1))?;
let state = session.set_text_width(setting)?;
println!("{:?}", state.profile);
```

`TextWidth::fallback()` uses the fallback table row for the terminal and
`TextWidth::probe()` measures the terminal first. `Session::text_width_state`
reports the effective profile and where it came from.

From every language, through the document protocol:

```json
{"op": "text_width", "profile": "fallback", "ambiguous": "wide",
 "overrides": {"emoji_vs16": 1, "emoji_zwj": "codepoints"}}
```

`profile` is `unicode`, `grapheme`, `codepoints` or `fallback`; every field is
optional and the request replaces the whole setting (`{"op": "text_width"}`
returns to the default). The reply, also returned by
`{"op": "text_width_state"}`, is described in the
[document protocol](dashboard-protocol.md#text-width).

For a live session, users can choose without code changes through the
`TERMITE_TEXT_WIDTH` environment variable: comma-separated items such as
`probe`, `fallback`, `grapheme`, `codepoints`, `ambiguous=wide`,
`resync=off`, `timeout=250` (milliseconds) or `emoji_vs16=1`. An invalid
value is ignored as a whole. Headless sessions ignore the variable, so tests
do not depend on the environment.

A profile is checked where it matters: a stylesheet `hatch` or fill glyph
must be one cell under the active profile when the stylesheet is applied.

## The fallback table

With `profile: fallback` (or `TERMITE_TEXT_WIDTH=fallback`), Termite picks a
row by the terminal's identity: the XTVERSION reply when a probe asked for
it, then `TERM_PROGRAM`, `WT_SESSION`, `VTE_VERSION` and `TERM`. Headless and
browser sessions have no terminal and use the `unknown` row.

| Row | Matches | Profile | Source |
| --- | --- | --- | --- |
| `modern` | Kitty, WezTerm, Ghostty, foot, Contour | default; `grapheme` base when the probe finds DEC mode 2027 | Design, not measured yet |
| `iterm2` | iTerm2 | default | Design, not measured yet |
| `windows_terminal` | Windows Terminal | default | Design, not measured yet |
| `vte` | GNOME Terminal, Tilix | `emoji_vs16` 1, `emoji_zwj` per code point | Design, not measured yet |
| `tmux` | tmux | `emoji_vs15` 2, `indic_spacing` 1 | Measured, tmux 3.8 |
| `screen` | GNU Screen | `emoji_vs16` 1, `emoji_zwj` 3, `keycap` 1, `emoji_tag` 7 | Measured, GNU Screen 4.00.03 |
| `xterm_js` | xterm.js, the VS Code terminal | `emoji_vs16` 1, `emoji_zwj` 3, `keycap` 1, `emoji_tag` 1 | Measured, xterm.js 5.5.0 |
| `unknown` | xterm, the Linux console, conhost, anything else | `emoji_vs16` 1; `emoji_zwj`, `emoji_modifier`, `emoji_tag` and `hangul_jamo` per code point | Design |

The table is data in `termite_render::text`, not API: a measurement in
another terminal changes a row without an API change. The
[support matrix](support-matrix.md) lists the runs behind each row.

## The width probe

`TextWidth::probe()`, `{"op": "text_width", "probe": true}` or
`TERMITE_TEXT_WIDTH=probe` measures the terminal before the profile is used.
On a live Crossterm session on Unix, Termite writes, in one write:

1. a DECRQM query for DEC mode 2027, a request to switch it on and a second
   DECRQM query;
2. for every class, its sample cluster at column 1 of the session's first row
   followed by a cursor position request (DSR 6);
3. an XTVERSION query, then it erases the row, restores the cursor and sends
   DSR 5 as an end marker.

The replies are read with one deadline (`probe_timeout`, 100 ms by default,
up to 5 s), so a remote terminal costs one round trip. Each class's width is
the reported column minus one. A missing or malformed reply leaves that class
on the fallback row, and a timeout leaves every unmeasured class there. When
the terminal confirms mode 2027, the session uses the `grapheme` base and
switches the mode off again on close (and on suspend, on again on resume);
otherwise the request is undone right after the probe. Call
`set_text_width` before the first draw: the probe runs at once and the next
frame repaints the screen.

The probe does not run in headless and browser sessions, under the termion,
termina and termwiz backends, or on Windows; the reply's `probe.skipped`
says why, and the fallback row applies.

The `text_probe` example prints what a terminal measured next to its
fallback row and the default:

```sh
cargo run -p termite-tui --example text_probe
cargo run -p termite-tui --example text_probe -- --json --report probe.json
```

## Cursor re-synchronisation

When a terminal draws a cluster narrower or wider than Termite expects, every
later cell on the row lands in the wrong column. With any setting other than
the default, the terminal writer writes each cluster of an uncertain class
as: erase its cells (ECH), write the cluster, move to the column after its
cells (CHA). A narrower cluster leaves blanks instead of stale cells and a
wider one is overwritten by the next cell; the rest of the row stays aligned.
That costs at most 12 bytes per uncertain cluster. ASCII and other clusters
are written exactly as before. The fullscreen and inline writers, the termwiz
writer and the hyperlink writer all do this. `resync: false` (or
`resync=off`) turns it off; `resync: true` turns it on with the default
profile.

## Line breaking

Wrapped text (`text-wrap: wrap`, and widgets that wrap by default) ends
a line after a run of spaces, and splits a word that is wider than
the line between two clusters. Scripts without spaces between words, such
as Chinese and Japanese, are therefore split wherever the width runs out,
and a fullwidth comma or a closing bracket can start a line.

`text-wrap: unicode` breaks lines at the line-break opportunities of the
Unicode Line Breaking Algorithm ([UAX #14](https://www.unicode.org/reports/tr14/),
Unicode 15.0, through
[`unicode-linebreak`](https://crates.io/crates/unicode-linebreak)):

- between CJK ideographs, kana and Hangul syllables, but never before
  closing punctuation (`，`, `。`, `！`, `」`) or small kana and the
  prolonged sound mark (`ー`), and never after an opening bracket;
- after spaces, unless closing punctuation follows (`ab cd !` at six
  columns wraps as `ab` / `cd !` rather than `ab cd` / `!`);
- after U+200B ZERO WIDTH SPACE, U+00AD SOFT HYPHEN and hyphens;
- never at U+2060 WORD JOINER or a no-break space (U+00A0, U+202F).

```css
#notes, .chat-message { text-wrap: unicode; }
```

| Text at 8 columns | `wrap` | `unicode` |
| --- | --- | --- |
| `中文测试，你好！` | `中文测试` / `，你好！` | `中文测` / `试，你` / `好！` |
| `co` SHY `op` WJ `era` ZWSP `te` (corpus line `soft-hyphen-and-wj`) | `cooperat` / `e` | `coopera` / `te` |

The soft hyphen, the word joiner and the zero width space are zero cells
wide and not drawn, so a break after a soft hyphen shows no hyphen. A segment wider than
the line is still split between clusters, and when no opportunity comes
before the overflow, the last run of spaces is used rather than a split
inside a word. Lines are broken in logical order, before
[bidirectional reordering](#bidirectional-text).

The value applies to labels, button captions, rich text, markup and
Markdown views. Fields and editors soft-wrap after spaces; for them
`unicode` turns soft wrap on like `wrap`. Table cells keep space wrapping.
The scene protocol advertises the value as `unicode_line_breaks` (ABI
1.147); an older library reports it as an invalid style declaration. In
Rust and in `no_std` builds of `termite-render`, set
`TextFlow::line_breaks` to `LineBreaks::Unicode`; `text::line_break_opportunities`
lists the opportunities of a string.

**Thai, Lao, Khmer and Burmese** write words without spaces, and finding
their word boundaries needs a dictionary or a trained model. UAX #14
leaves those scripts (line-break class SA) to such a segmenter and
`unicode-linebreak` has none, so under `unicode` their words still break
only at spaces and at the surrounding opportunities, exactly as with
`wrap`; a phrase wider than the line is split between clusters. Text that
marks its word boundaries with U+200B breaks there under `unicode`. A
dictionary segmenter (ICU4X) is not part of this release.

## Editing

Fields and editors keep their value as UTF-8 with byte offsets, and every
caret position is a cluster boundary: Left and Right step one cluster,
Backspace and Delete remove one cluster, and a click lands on the boundary
before the cluster under it. They measure with the session's width
profile, the same one the painter uses, so the caret column and width,
horizontal scrolling, soft-wrap rows, pointer hits, the column Up and Down
keep, and the caret of a template field all agree with the cells on
screen.

Word movement is opt-in per editor, because the keys it takes were free for
application bindings before. With `Editor::word_movement` (scene
`options.word_movement: true`):

| Keys | Does |
| --- | --- |
| Ctrl+Left, Alt+Left, Alt+B | Move to the previous word start |
| Ctrl+Right, Alt+Right, Alt+F | Move to the next word end |
| The same with Shift | Extend the selection |
| Ctrl+Backspace, Alt+Backspace | Delete to the previous word start |
| Ctrl+Delete, Alt+Delete, Alt+D | Delete to the next word end |

Alt+B, Alt+F and Alt+D are what macOS terminals send for Option+Left,
Option+Right and Option+Delete. Words are UAX #29 word segments that hold a
letter, a digit or a symbol such as an emoji; spaces, punctuation and
invisible format characters are skipped. UAX #29 has no dictionary, so
Chinese, Japanese and Thai text moves one cluster at a time while Latin
words and numbers inside it stay whole. Movement crosses line breaks in
documents. A masked field moves and deletes to the start or end of the
value, so it reveals no word structure, and a template field keeps its
group keys (Ctrl+Left/Right between groups, Ctrl+W and Ctrl/Alt+Backspace
to clear a group).

Lengths count clusters everywhere: field `length` validators and
restrictions, the reactive `Text` rule, select type-ahead (which ranks the
match with the fewest clusters before it) and command palette fuzzy
matching (which compares whole clusters, so a combining mark never matches
alone). Stylesheet diagnostics report cluster columns.

An editor's `widget_state` reports `cursor_grapheme`,
`selection_graphemes` and `cursor_column` next to the byte offsets, and the
Rust and Python test pilots type a cluster of several characters (an emoji
sequence, a letter with combining marks) as one `text` input, as a terminal
or input method delivers it.

## Bidirectional text

Hebrew, Arabic, Persian and other right-to-left scripts are stored, edited
and copied in **logical order** (the order they are typed). Shown on a
terminal, each line has to be put in **visual order**: right-to-left runs
reversed, numbers and Latin runs kept left to right, brackets mirrored.
Termite does this with the Unicode bidirectional algorithm (UAX #9, through
[`unicode-bidi`](https://crates.io/crates/unicode-bidi)) when you opt in.

### Turning it on

Reordering is off by default, so frames and terminal output stay as before:
every cell holds the clusters in logical order and any reordering is left to
the terminal. Turn it on per session:

| Setting | Effect |
| --- | --- |
| `off` (default) | Logical order. No control sequence is written. |
| `on` | Reorder every line with right-to-left text. A live terminal is asked for explicit bidi mode (`CSI 8 l`, BDSM reset), so a terminal that implements the Terminal BiDi proposal does not reorder a second time; `CSI 8 h` is written back on suspend and close. |
| `auto` | Like `on`, except in Konsole (`KONSOLE_VERSION` is set), which reorders by its own setting and ignores BDSM; there Termite paints logical order. |

Rust: `Session::set_bidi(BidiMode::On)` and `Session::bidi_state()`. Scene
protocol: `{"op":"set_bidi","mode":"on"}` and `{"op":"bidi"}` (ABI 1.145,
feature name `bidi_text`). Live sessions also read `TERMITE_BIDI` (`off`,
`on` or `auto`; an invalid value is ignored).

### What is reordered

- Labels, buttons and rich text: text is wrapped in logical order, then each
  display line is reordered (rules L1 to L4). Clusters move whole, so
  combining marks stay on their letter; a cluster in a right-to-left run
  shows its mirrored glyph (`(` as `)`, `«` as `»`). Termite does not shape
  Arabic: the terminal draws each letter in its own cell.
- Table cells: each cell is its own paragraph, reordered and aligned on its
  own, so columns never swap.
- Fields and editors: each line (each display row with soft wrap) is shown
  in visual order; see below.
- Other widgets (lists, trees, logs, charts, Markdown) keep logical order.

Text without right-to-left characters (bidi classes R, AL, AN) or explicit
directional controls skips the algorithm and is laid out exactly as before,
also while reordering is on.

### Paragraph direction

The `direction` stylesheet property sets the paragraph direction: `auto`
(the default) takes it from the first strong character of each paragraph
(rules P2 and P3) and falls back to left to right; `ltr` and `rtl` set it.
Like CSS, it is inherited, so `#form { direction: rtl; }` applies to every
label and field inside `#form`. In a right-to-left paragraph `text-align:
start` and `end` swap sides, so a Hebrew label is aligned to the right edge,
and a clipped line keeps its logical start (its right end) visible with the
ellipsis on the left. An explicit `rtl` aligns this way even with reordering
off; `auto` changes nothing until reordering is on.

### Fields and editors

The value, the cursor and selection offsets, undo, the clipboard and
`widget_state` stay logical. While reordering is on:

- A right-to-left line is aligned to the right edge. Its end-of-line caret
  cell sits on the left, where the next typed letter appears; in an empty
  field with `direction: rtl` the caret and placeholder sit at the right.
- The caret at an offset is drawn on the cell of the cluster that starts
  there (or on the end-of-line cell), so every offset has exactly one cell.
- Left and Right move one cell left or right on screen on lines with
  right-to-left text (the convention of GTK, Cocoa and Windows edit
  controls); at the edge of a line they continue to the adjacent line. The
  editor option `caret_movement: logical` (Rust `Editor::caret_movement =
  CaretMovement::Logical`) keeps logical movement. Lines without
  right-to-left text always move logically.
- Backspace and Delete remove the logically previous and next cluster;
  Home and End go to the logical start and end of the line.
- A selection is one logical range; on a mixed line it is painted as
  several segments. A click lands on the offset whose caret cell is nearest.
- Screen text selection over labels highlights the cells of the logical
  range and copies the logical text.

Masked fields, template fields and documents with literal tabs keep
logical order. In a soft-wrapped editor Left and Right follow the order of
the whole line.

### Terminals

| Terminal | Bidi of its own | With Termite reordering |
| --- | --- | --- |
| GNOME Terminal and other VTE 0.58+ terminals | Implicit reordering when the user enables BiDi; honours BDSM | `on` or `auto`: explicit mode stops the terminal's own pass |
| mlterm | Reorders; implements the Terminal BiDi proposal | `on` or `auto` |
| Konsole | Reorders by its "Bi-Directional text rendering" setting; no control sequence | `auto` paints logical order and lets Konsole reorder; with that setting off, use `on` |
| xterm, Kitty, WezTerm, Ghostty, foot, Alacritty, iTerm2, Windows Terminal, tmux, GNU Screen, xterm.js | None | `on` or `auto`; the BDSM sequences are ignored |

The rows come from each terminal's documented behaviour and have not been
measured on a desktop yet. `off` is right for single-line labels in a
terminal that reorders by itself, but multi-column layouts (tables, side by
side panes) only stay correct when Termite reorders.

### No standard library

`termite_render::bidi` is alloc-only. `RichText::layout_with_bidi`,
`AttributedRichText::layout_with_bidi` and `CellBuffer::paint_with_bidi`
take a `Bidi` context explicitly; with the `std` feature, `bidi::with_bidi`
sets it for a scope, which the session uses.

## Per-language notes

Settings that matter for each script, in the order you would reach for
them. Every setting here is opt-in.

| Script | What to know |
| --- | --- |
| Latin, Greek, Cyrillic, Vietnamese | Combining marks stay with their letter in either normalization form. Nothing needs turning on. |
| Chinese | Use `text-wrap: unicode` for paragraphs, so lines break between ideographs and not before `，` or `。`. Users whose terminals draw East Asian ambiguous characters (`±`, `°`, `①`, `“”`) wide set `ambiguous=wide` in `TERMITE_TEXT_WIDTH`; Termite never guesses it from the locale. Word movement steps one cluster at a time. |
| Japanese | As Chinese. Half-width katakana with a voiced mark (`ｶﾞ`) is one cluster, two cells wide. Input methods need `terminal_caret: follow` on terminals, so the candidate window opens at the caret. |
| Korean | Precomposed syllables are one wide cluster; conjoining jamo (L V T) are joined into one, and terminals that draw them per code point have the `hangul_jamo` class override. `text-wrap: unicode` breaks between syllables (as CSS `word-break: normal` does); keep `wrap` to break only at spaces. |
| Thai, Lao, Khmer, Burmese | Clusters keep vowel and tone marks with their consonant. Lines break at spaces or U+200B only (see [line breaking](#line-breaking)); word movement steps one cluster at a time. |
| Devanagari and other Indic scripts | Conjuncts (क्ष) and spacing vowel signs (कि) are one cluster; terminals disagree on their width, which the `indic_conjunct` and `indic_spacing` classes cover. |
| Arabic, Hebrew, Persian | Turn on [bidirectional text](#bidirectional-text). Arabic is not shaped by Termite: the terminal and font join the letters. Persian ZWNJ stays inside its cluster. |
| Emoji | ZWJ sequences, flags, keycaps and skin tones are one cluster. Terminals disagree most here; use `TERMITE_TEXT_WIDTH=probe` (or `fallback`) so cursor re-synchronisation keeps the rest of the row aligned. |

From Python, Go, C, C++ and Lua the session settings are scene protocol
requests sent through the binding's runtime call: `Session.runtime` in
Python, `Session.Runtime` in Go, `termite_runtime` in C, `runtime` on the
C++ `termite::Session` and `session:runtime` in Lua. For example, in
Python:

```python
session.runtime('{"op": "text_width", "profile": "fallback", "ambiguous": "wide"}')
session.runtime('{"op": "set_bidi", "mode": "on"}')
```

Stylesheet values such as `text-wrap: unicode` and `direction: rtl` go in
any stylesheet: a Python widget's `CSS` or `DEFAULT_CSS`, Go's
`WithStylesheet` or `App.SetStylesheet`, or the `stylesheet` request.
Composition helpers are listed under [input methods](#input-methods).

## Measuring a terminal

The fallback table rows for the graphical terminals still come from the
design. To measure one, run the `text_probe` example in it and record the
result in the checklist in
[terminal compatibility](terminal-compatibility.md#text-width-measurements);
a measured row then changes the table without an API change.

## The corpus

[`tests/fixtures/text-corpus`](../tests/fixtures/text-corpus/README.md) holds
41 mixed-script samples (Latin with combining marks, Vietnamese, Devanagari,
Thai, Arabic, Hebrew, Chinese, Japanese, Korean, emoji sequences, joiners,
tabs and controls) with their expected clusters and widths. The Rust tests
check segmentation, both ambiguous widths, the `codepoints` base against
per-code-point `wcwidth`, label painting and wrapping at every width, and the
[`text-corpus` replay](../tests/fixtures/text-corpus.ndjson) draws every
line in a label, and the lines without control characters in a field,
through C, C++, Python, Go and Lua.
[`bidi-expected.json`](../tests/fixtures/text-corpus/bidi-expected.json)
holds the visual order of the seven lines with right-to-left text, which
the [bidi tests](../crates/termite/tests/bidi_text.rs) check in a label, a
field and the alloc-only renderer. The
[line-break tests](../crates/termite/tests/line_breaks.rs) wrap the
Chinese, Japanese, Korean, Thai and U+200B lines with both values, and the
corpus wrapping test runs every line at every width under `unicode` too.

## Input methods

Input methods (Japanese, Chinese and Korean IMEs, dead keys, the emoji
picker, dictation) reach a session in two forms: **committed text**, the
`text` input, and a **composition**, the `compose` input with `start`,
`update`, `commit` and `cancel` steps. While a composition is open, the
focused field or editor shows the uncommitted **preedit** at its caret,
underlined and styled by the `preedit` stylesheet part, and its value,
undo history and events do not change until the commit. The
[workspace protocol](workspace-protocol.md#committed-text-and-composition)
describes both inputs.

The preedit is measured with the active width profile, like the text around
it, so the caret inside it, the field's scrolling and the soft wrap of a
document agree with the painted cells under every profile. A field scrolls
to keep the preedit caret visible.

What each transport does:

- **Terminals.** The terminal runs the input method and draws its preedit
  and candidate window itself, at the terminal cursor; only committed text
  reaches Termite. Turn on `terminal_caret: follow`
  (`Session::set_terminal_caret`) so the hidden terminal cursor sits on the
  focused caret and the input method draws in the right place. With key
  phases on Unix, Kitty-protocol terminals report the text a key types
  (flag 16), so dead keys, AltGr and multi-scalar keys arrive as typed.
- **Browser and WebAssembly.** Frames report the focused caret cell as
  `caret`. The bundled page keeps a visually hidden `textarea` on that cell
  and moves the keyboard focus to it while a field or editor is focused,
  so the browser attaches its input method there. `compositionstart`,
  `compositionupdate` and `compositionend` become `compose` steps (the
  textarea's selection inside the composition becomes the preedit caret),
  `beforeinput` text outside a composition (`insertText`,
  `insertReplacementText`) becomes `text`, and keys that belong to the
  input method (`isComposing`, `Process`, `Dead`) are not forwarded. A key
  whose `key` value is several scalars (a flag, an emoji with a modifier)
  is sent as `text`.
- **Embedding hosts and tests** send `text` and `compose` inputs
  themselves, with `inject_interaction` or the binding helpers (Python
  `SessionPilot.compose` and the app pilot's `compose`, Go `tui.Compose`, C `termite_document_compose`, C++
  `termite::authoring::compose`, Lua `termite_authoring.compose`), and read
  the preedit from `widget_state` and the caret cell from `frame_state`.
