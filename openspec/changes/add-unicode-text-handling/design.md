# Design: Unicode text handling

This design covers the text half of Milestone 10. Accessibility (the
screen-reader mode, the semantic tree and ARIA) is a separate change. Line
numbers refer to `main` at 0.5.0 (commit 94d8461) and will drift; the
function names are the stable reference.

## Inventory of text handling today

Every place that measures, wraps, truncates, slices, edits, selects or
hit-tests text, grouped so each group maps to a work package (A to E, see
tasks.md). "Cluster" means a UAX #29 extended grapheme cluster;
`width()` is `unicode_width::UnicodeWidthStr::width` (default profile,
ambiguous = narrow) unless noted.

### 1. Shared measurement in `termite-render` (alloc-only) — package A

| Site | What it does | Gap |
| --- | --- | --- |
| `rich_text.rs:673` `rendered_graphemes` | The one iterator most of the code base measures with: `grapheme_indices(true)`, tabs to 8-column stops, CR/LF as zero-width hard breaks, `width()` per cluster | No width profile; U+2028/U+2029/U+0085 are not hard breaks; no ASCII fast path |
| `rich_text.rs:699` `display_symbol` | Shows a cluster containing a `Cc` as U+FFFD | U+FFFD is ambiguous-width, so it must be 1 under every profile |
| `rich_text.rs:323` `count_rows`, `:459` `lines`, `:502` `place_line`, `:579` `flow_lines`, `:661` `trim_line_start` | Row counting, word wrap, alignment, justify, clip/fold/ellipsis; segments the concatenation of all spans, so a cluster may span spans | Wrap opportunities are only whitespace (`:573` `breakable_space`): Thai and CJK lines break at arbitrary clusters; no bidi reordering |
| `buffer.rs:175` `put_glyph`, `:240` `put`, `:280` `replace_cells` | Writes one cluster into cells; rejects a symbol whose `width()` differs from the given width or that is not exactly one cluster | The width check must use the active profile, not `width()` |
| `big_text.rs:90`, `:177`, `:187` | Validates and lays out big-text glyphs by cluster, picking glyphs by first `char` | Fine; re-point to the shared module |
| `visual.rs:99`, `:149`-`:166`; `sparkline.rs:103` | Single-`char` symbols must be `UnicodeWidthChar` width 1; gauge labels truncated by byte (`spans[index].span.text.truncate(end)`, `end` is a cluster boundary from layout) | Fine; use the shared narrow-symbol check |
| `markup.rs:13`, `:131` | Escaping and parsing by `char` (syntax only) | None |
| `clock.rs:84`, `:284` | Time-zone name validation, format parsing by `char` | None |

### 2. Retained painter, layout and widgets (`crates/termite/src`) — package A

| Site | What it does | Gap |
| --- | --- | --- |
| `render.rs:997` `write_text`, `:5006` `paint_selectable_label` | Paint plain text cluster by cluster and record selection glyphs | Profile; bidi visual order (package C) |
| `render.rs:5979` `text_columns`, `:6022` | Width of the widest line; used by layout everywhere (labels, tables, panes, chrome, choice, select menus, devtools) | Profile; U+2028 breaks |
| `render.rs:545` `selection_glyphs`, `:575`, `:1256`, `:1276` | Selection glyph list; link URL validation; border-merge reads single-`char` box symbols | Selection order under bidi (C) |
| `render.rs:3422`, `:3505` | Drawing-canvas text extents | Profile |
| `label.rs:14`, `:59`, `:72` | Line splitting, trailing-space trim by byte (`trim_end` is boundary-safe), label width via `text_columns` | None beyond profile |
| `table.rs:425`-`:467`, `:1431` `pad`, `:1436` | Column auto-width; cell padding and truncation by cluster | Profile; RTL cell alignment (C) |
| `log_view.rs:600`-`:616`, `:645` | Log row slicing by byte ranges from layout; JSON key scan by `char` | None beyond profile |
| `panel.rs:35`, `:190` `printable_line` | Inline panel reads the cursor row with `crossterm::cursor::position()` (the only CPR use today); prints lines truncated by cluster width | The CPR path is where the width probe starts |
| `panes.rs:116`, `:188`, `:257`, `:394`; `chrome.rs:33`, `:266`, `:323`, `:872`, `:886` | Divider symbols, titles and key-table columns measured with `text_columns` | Profile |
| `choice.rs:716` | Type-ahead ranks a match by `chars().count()` before it | Should count clusters (B) |
| `choice.rs:1350`, `:1368` `fit_columns`, `:1371`; `select_menu.rs:158` | Item and menu width and truncation by cluster | Profile |
| `structural.rs:85`, `:174`, `:223`, `:256` | Big-digit layout and validation by cluster | Profile |
| `devtools.rs:895` | Inspector label width | Profile |
| `stylesheet.rs:4450` | Parses `text-overflow` | (adds `direction`, C; `text-wrap` UAX #14 option, A) |
| `stylesheet.rs:4564`, `:4648` | `hatch`/fill glyphs must be one cluster of width 1 and no control | Profile-aware narrow check |

### 3. Charts and plots — package A

| Site | What it does | Gap |
| --- | --- | --- |
| `cell_plot.rs:137`-`:150`, `:266` | Label widths `width().min(2)` per cluster | The `min(2)` clamp hides profile widths; use the shared width |
| `chart_presentation.rs:999` `str_width`, `:1194`, `:1201`, `:1378`, `:1404`; `chart_presentation/pie.rs:552`; `box_plot.rs:167` | Same clamp; legends and labels laid out by cluster | Same |
| `chart_interaction.rs:1089` | Tooltip width with the clamp | Same |
| `chart_axes.rs:118`, `:160`, `:621` | Tick label formatting by `char`; tick spacing by `width()` | Profile |
| `chart.rs:168`, `:401`-`:408`; `chart_bars.rs:786`; `raster.rs:96`; `drawing.rs:145` | Markers must be one `char` of width 1; chart labels replace wide `char`s with `?` | Labels should keep clusters and use the shared width |

### 4. Editing, selection and validation — package B

| Site | What it does | Gap |
| --- | --- | --- |
| `editor.rs:157`-`:290` | Value with byte-offset `cursor` and `anchor` (`Snapshot`); `selection()` | Storage stays logical bytes |
| `editor.rs:661` `insert`, `:665` `replace` (`:710` rechecks the boundary after insertion merges clusters) | Insertion and replacement | Composition (D) |
| `editor.rs:771` `key`, `:956` `shortcut` | Character insertion, Backspace/Delete by cluster, Ctrl+A/C/X/Z/Y; Alt and Meta are ignored | No word movement or word deletion (Ctrl/Alt+Left/Right, Ctrl+Backspace/Delete) |
| `editor.rs:932` `delete_range`, `:985` `move_cursor`, `:1008` `move_vertical`, `:2120` `previous_boundary`, `:2127` `next_boundary`, `:2134` `boundary_at_or_after`, `:2141` `line_bounds` | Left/Right by cluster, Up/Down by display column with a preferred column | Visual movement in RTL lines (C) |
| `editor.rs:1037` `caret_cells`, `:1070` `cursor_line_rows`, `:1100` `scroll_limits`, `:1121` `aligned_width` | Caret column and width, scroll limits | Profile; preedit width (D); bidi column (C) |
| `editor.rs:1159` `matching_brackets` | Bracket search by `char` | Mirrored brackets in RTL runs (C) |
| `editor.rs:1198`-`:1510` `display*`, `display_tabbed`, `paint_tabbed_row`, `:1762` `editor_display_glyph`, `:1770` `editor_surface_text` | Field and document painting by cluster, tab expansion (`tab_width`, default 4), placeholder, completion suffix | Preedit overlay (D); visual order (C) |
| `editor.rs:1780`-`:1990` `EditorLayout` | Soft-wrap rows by cluster and width | Profile; UAX #14 breaks (A, option) |
| `editor.rs:1983` `hit_unwrapped`, `:2022` `glyph_width`, `:2035` `line_cells`, `:2065` `display_columns`, `:2071` `offset_at_column` | Pointer hits and column mapping | Profile; visual→logical map (C) |
| `editor.rs:326` `template_display`, `:330` `template_caret`, `:857` `group_boundaries`, `:887` `clear_group`; `input_template.rs:27`-`:240` | Input templates count and index clusters; slots match one cluster | None beyond profile |
| `selection.rs:120`-`:140` `snap`, `grapheme_end`, `grapheme_index` | Text selection snaps to clusters and reports in visual reading order | Bidi reading order (C) |
| `field_validation.rs:221` | `length` validator counts clusters | Consistent |
| `field_restriction.rs:105` | Maximum length counts clusters | Consistent |
| `reactive.rs:169` | Reactive `Text { min_length, max_length }` counts `chars()` | Inconsistent with validators: count clusters (B) |
| `field_completion.rs:75`, `:85` | Completion suffix must start on a cluster boundary; case folding per cluster | None |
| `palette.rs:315` | Fuzzy matching on lowercased `char`s | Match on clusters so a combining mark never matches alone (B) |
| `syntax.rs:221`, `authoring.rs:191`, `:355` | Lexer, diagnostic line/column, XML escape by `char` | Diagnostic columns should be cluster columns (B, low priority) |

### 5. Terminal output and input — probe, packages A and D

| Site | What it does | Gap |
| --- | --- | --- |
| `backend_output.rs:75` `draw_ansi`, `:98` | Writes changed cells, assuming the cursor advanced by `cell.width` (`position = Some((x + cell.width, y))`) | A terminal that disagrees shifts the rest of the row; needs re-synchronisation |
| `backend_output.rs:333` `draw_termwiz`, `:388`-`:391` | Same assumption for termwiz | Same |
| `terminal.rs:495`-`:535` | Hyperlink runs written cell by cell with the same assumption | Same |
| `terminal.rs:600`-`:617` `acquire_input` | Pushes Kitty flags `DISAMBIGUATE_ESCAPE_CODES`, `REPORT_EVENT_TYPES`, `REPORT_ALL_KEYS_AS_ESCAPE_CODES` when key phases are requested | Without `REPORT_ASSOCIATED_TEXT` (flag 16, not exposed by crossterm 0.29) a key reports its base-layout code, so AltGr and dead-key text can be wrong |
| `terminal.rs:690`-`:765` `key_symbol` | Maps crossterm events; `KeyCode::Char` to `KeySymbol::Character(char)`; paste to `Paste` | IME commits arrive as one `Character` per scalar (works, through the `:710` merge) |
| `terminal.rs:414`-`:467` `draw`, `lib.rs:451`, `:585`, `:1730`; `viewport.rs:273` `set_cursor` | The terminal cursor is shown only at a position the application sets; the retained session never sets it from the focused editor, so it stays hidden and wherever the last write left it | Terminal IMEs draw preedit and the candidate window at the terminal cursor (D) |
| `input.rs:49` `KeySymbol`, `:106` `InteractionInput` | `Character(char)`, `Paste { text }`; no committed-text or composition input | D, E |

### 6. Immediate mode and the Ratatui adapter — package A

| Site | What it does |
| --- | --- |
| `immediate/buffer.rs:231`, `:346`-`:350` | `with_lines` width; `set_stringn` by cluster through `put_glyph` |
| `immediate/widgets.rs:475` `buffer_width` | Widget text width |
| `termite-ratatui-compat/src/lib.rs` | Delegates cell writes to the buffer (no own measurement) |

### 7. Browser and WebAssembly transports — packages D and E

| Site | What it does | Gap |
| --- | --- | --- |
| `browser/app.js:33` `position`, `:41`-`:74` `render` | One absolutely positioned span per cell sized `width × cellWidth` | Robust to font width; each span holds one cluster, so the browser never reorders or shapes across cells |
| `browser/app.js:183`-`:193` `keyEvent`, `:218`-`:219` | Forwards `keydown`/`keyup` only when `[...event.key].length === 1` | IME (`Process`, `isComposing`), dead-key results, multi-scalar keys and `beforeinput` text (emoji picker, dictation) are dropped |
| `browser/app.js:245`-`:249` | Paste with a 130 kB limit | None |
| `browser/index.html:11` | `#screen` is a focusable `div`, so no IME is attached | Needs a hidden `textarea` at the caret |
| `site/demo/termite-web.js:76`; `termite-web/src/lib.rs:99` | The WebAssembly demos load the same `app.js` | Inherit the fix |

### 8. Protocol, C ABI and bindings — package E

| Site | What it does |
| --- | --- |
| `document.rs:272` `Input`, `:285` `InjectInteraction`, `:856` `SceneInput` | JSON input injection (`InteractionInput` with `deny_unknown_fields`) |
| `document.rs:5047` | Editor `widget_state`: `value`, `cursor`, selection as UTF-8 byte offsets (documented in `docs/dashboard-protocol.md`) |
| `termite-ffi/src/lib.rs:153` | ABI 1.137; `termite_capabilities` (`:158`) has every bit up to 62 in use, so new features are discovered by name (`feature_capabilities`) |
| `termite-ffi/src/lib.rs:315` `termite_inject`; `termite.h:175`-`:183` | Inject takes a kind and a size only (no text); snapshot cells carry width and UTF-8 symbol |
| `bindings/python/termite_tui/testing.py:220`, `:273`; `app/_pilot.py:67` | Pilot `type` sends one key per code point |
| `bindings/go/tui/events.go:177`-`:189` | Key names from `{"character": ...}` |

### 9. Test utilities

`testing/format.rs:84`, `:220` `parse`, `:252`-`:279` (snapshot text parse,
`width().max(1)` per cluster), `testing/pilot.rs:84` (types one key per
`char`), `testing/diff.rs:387` (escaping). These follow the profile used to
render the snapshot; snapshots stay in the default profile.

## Segmentation

**Decision: keep `unicode-segmentation`** (1.13.3 in `Cargo.lock`, Unicode
17, UAX #29 including the Unicode 15.1 Indic conjunct rule GB9c, `no_std`
without `alloc`, MIT OR Apache-2.0, already a dependency of both crates).

| Option | UAX #29 | `no_std`/alloc | Licence | Notes |
| --- | --- | --- | --- | --- |
| `unicode-segmentation` | Unicode 17, GB9c | `no_std`, no alloc | MIT/Apache-2.0 | In use; fast table lookup; word and sentence boundaries included (word movement) |
| `icu_segmenter` (ICU4X 2.x) | Current | `no_std` + alloc | Unicode-3.0 (allowed by `deny.toml`) | Adds UAX #14 line breaking with dictionary/LSTM models for Thai, Lao, Khmer, Burmese and CJK; data is large (hundreds of kB to MBs) and the API needs a data provider |
| `finl_unicode` | Grapheme clusters | `no_std` | MIT/Apache-2.0 | Already in the lockfile through optional termwiz; no word boundaries |
| `bstr` graphemes | Regex DFA based | alloc | MIT/Apache-2.0 | Heavier, byte-string API |

One module, `termite_render::text`, becomes the only place that iterates
clusters. It exposes `clusters(text) -> impl Iterator<(offset, &str)>`,
`cluster_width(cluster, &WidthProfile)`, `rendered_clusters(text, profile,
tab_stop)` (today's `rendered_graphemes` with a profile; the old name stays
as a default-profile wrapper) and word boundaries (`unicode-segmentation`'s
`split_word_bound_indices`) for package B. Everything in the inventory
moves to it, which removes the `min(2)` clamps and the single-`char`
checks in charts.

**ASCII fast path.** A run of printable ASCII bytes is a run of one-cell
clusters unless the next byte starts a combining sequence. The iterator
scans bytes and emits ASCII clusters directly while the following byte is
also ASCII (or the end), and drops into the segmenter one scalar before the
first non-ASCII byte. CR LF stays one cluster. This is the path the
benchmark gates.

**Line breaking.** Wrapping today breaks only at whitespace. U+2028,
U+2029 and U+0085 become hard breaks everywhere `\n` is (they are drawn as
glyphs today; the corpus entry `crlf-and-line-separators` covers them).
UAX #14 opportunities (between CJK ideographs, after ZWSP U+200B, never at
U+2060 or NBSP) are an opt-in `text-wrap: anywhere-uax14`-style mode
through `unicode-linebreak` (Apache-2.0, `no_std`); Thai/Lao/Khmer word
breaking needs a dictionary and is out of scope (open question 4).

## Width

### Profiles

`WidthProfile` is a small `Copy` struct shared by the renderer, the editor,
the terminal writer and the protocol:

- `base`: `unicode` (default: `unicode-width` per cluster, today's output),
  `grapheme` (the Terminal Unicode Core rule used by terminals in DEC mode
  2027: the width of a cluster is the width of its first scalar, VS16 makes
  it 2 and VS15 makes it 1), or `codepoints` (a terminal without cluster
  support: the sum of per-scalar widths, so a ZWJ family is 8 cells).
- `ambiguous`: `narrow` (default) or `wide` (`width_cjk`). U+FFFD from
  `display_symbol` stays narrow in both.
- `overrides`: a width per cluster class, filled by the probe or by the
  application.

Cluster classes (cheap to classify from the scalars; ASCII never reaches
the classifier): `emoji_vs16` (text-default base + VS16), `emoji_vs15`
(emoji-default base + VS15), `emoji_zwj` (ZWJ sequence), `emoji_modifier`
(base + skin tone), `flag` (regional indicator pair), `lone_regional`,
`keycap`, `emoji_tag` (tag sequence), `hangul_jamo` (conjoining L V T),
`indic_spacing` (a cluster with a spacing mark `Mc`), `indic_conjunct`
(a cluster joined by a virama, GB9c), `ambiguous` (an East Asian ambiguous
scalar), and `other`. A class without an override uses the base rule.

The cell model already supports any cluster width (`Cell.width` is `u16`
with zero-width continuation cells), so no frame format changes.

### Terminal width probe

Opt-in at first (`TERMITE_TEXT_WIDTH=probe`, a session option, and the
protocol setting in package E). On open, before the first frame:

1. In the alternate screen (fullscreen) or on the panel's own row
   (inline), hide the cursor, and for each class write: CUP to column 1 of
   a scratch row, one test cluster, then DSR 6 (`ESC [ 6 n`). All probes go
   out in one write; the replies (`ESC [ row ; col R`) are read with one
   deadline (100 ms, configurable), so a remote terminal costs one round
   trip. The measured width is `col - 1`.
2. Query DEC mode 2027 with DECRQM (`ESC [ ? 2027 $ p`). When the terminal
   reports it as supported, enable it (`ESC [ ? 2027 h`, restored on close)
   and use the `grapheme` base; the per-class probes then confirm it.
3. Erase the scratch row, restore the cursor and record the results as
   overrides.

Test clusters: `❤️` (emoji_vs16), `⌚︎` (emoji_vs15), `👨‍👩‍👧` (emoji_zwj),
`👍🏽` (emoji_modifier), `🇯🇵` (flag), `🇦` (lone_regional), `1️⃣` (keycap),
`🏴󠁧󠁢󠁳󠁣󠁴󠁿` (emoji_tag), `한` as conjoining jamo (hangul_jamo), `कि`
(indic_spacing), `क्ष` (indic_conjunct), `±` (ambiguous).

Replies are read from the raw input stream before the event reader starts
(crossterm's `cursor::position()` handles one reply per call and would
cost one round trip per class). A missing or malformed reply, or a
timeout, leaves that class on the fallback. The probe never runs when
stdout is not a terminal, in headless sessions, or under the termion and
termwiz backends (fallback table only).

### Fallback table

Used when the probe is off, times out or cannot run. Keys come from
`TERM_PROGRAM`, `TERM`, `VTE_VERSION`, `WT_SESSION` and, when the terminal
answers it, XTVERSION (`ESC [ > 0 q`). The table is data in
`termite_render::text` (not API), so corrections need no API change, and
the support matrix publishes it. Initial rows (to be confirmed by the
support-matrix run of the probe, task A.9):

| Terminal | Base | Overrides | Ambiguous |
| --- | --- | --- | --- |
| Kitty, WezTerm, Ghostty, foot, Contour | `grapheme` when mode 2027 is on, else `unicode` | none | narrow |
| iTerm2 | `unicode` | none | per profile setting (unknown: narrow) |
| Windows Terminal | `unicode` | none | narrow |
| VTE (GNOME Terminal, Tilix) | `unicode` | `emoji_vs16=1`, `emoji_zwj` as codepoints | narrow (`cjk-ambiguous-width` unknown) |
| xterm, Linux console, conhost, unknown | `unicode` | `emoji_vs16=1`, `emoji_zwj`/`emoji_modifier`/`emoji_tag` as codepoints, `hangul_jamo` as codepoints | narrow |
| tmux, screen (inner terminal unknown) | `unicode` | as unknown | narrow |

The default stays `unicode` with no overrides until the probe has run
through the matrix; the table applies only when the application or the
user opts in (open question 1).

### Re-synchronising the terminal cursor

Whatever the profile, a cluster whose class is not `other` (and every
ambiguous scalar) is written as: erase its cells with spaces, return to its
first column, write the cluster, then move to the column after its cells
with CHA (`ESC [ n G`). If the terminal draws it narrower, the remaining
cells are blank instead of stale; if wider, the overflow is overwritten by
the next cell; either way the rest of the row stays aligned. ASCII and
`other` clusters keep today's byte stream exactly, so existing fixtures and
the `terminal_update` byte counts for ASCII frames do not change. The
termwiz writer and the hyperlink writer get the same treatment.

## Bidirectional text

**Decision: `unicode-bidi`** (0.3.18, servo, UAX #9 for Unicode 16, `no_std`
with `alloc` when built with `default-features = false, features =
["hardcoded-data"]`, MIT OR Apache-2.0, small). ICU4X provides bidi class
data (`icu_properties`) that `unicode-bidi` can consume through its
`BidiDataSource` trait, but no complete algorithm of its own, so it is not
an alternative. Mirroring (rule L4) needs `BidiMirroring.txt`, which
`unicode-bidi` does not carry: a generated table of about 400 pairs in
`termite_render::text`.

Model:

- **Storage is logical.** Values, byte offsets, selections, undo, the
  clipboard, `widget_state` and semantic events stay in logical order.
- **Paragraph direction** comes from the `direction` style property
  (`ltr`, `rtl`, `auto`; default `auto` = rules P2/P3 on the first strong
  character, LTR when there is none). Empty fields use the declared
  direction for the placeholder and caret.
- **Layout first, reorder second.** Wrapping measures in logical order
  (widths do not depend on order), then each display line is reordered
  with rules L1 to L4 (`visual_runs` per line), mirrored characters are
  substituted in RTL runs, and alignment `start`/`end` resolve against the
  paragraph direction. Text without any R, AL or AN character and without
  explicit embedding controls skips all of this (a byte-range prefilter
  on UTF-8 lead bytes `0xD6`-`0xDF`, `0xE2 0x80 0x8E`-`0xAF`, `0xE2 0x81
  0xA6`-`0xA9`, `0xEF 0xAD`-`0xBB`, and the four-byte RTL blocks), so LTR
  text keeps today's output and cost.
- **Clusters never split.** Reordering moves whole clusters; combining marks
  stay on their base.
- **Shaping.** Termite does not shape Arabic; terminals draw isolated
  forms. Optional presentation-form shaping is open question 5.

Caret and selection rules for fields and editors:

- Left and Right move **visually** on lines that contain RTL text (the
  convention of GTK, Cocoa and Windows edit controls) and logically
  otherwise (identical on pure LTR lines). An editor option
  `caret_movement: logical` keeps logical movement everywhere.
- Backspace deletes the logically previous cluster, Delete the logically
  next; word movement (package B) uses logical word boundaries.
- At a direction boundary one logical offset has two visual positions; the
  caret is drawn at the position belonging to the run whose level matches
  the paragraph direction (no split caret, a terminal has one cell).
- A selection is one logical range and may paint as several visual
  segments. Text selection (`selection.rs`) returns plain text in logical
  order.
- Pointer hits map a visual column to the cluster under it and place the
  caret on the boundary nearer the click in visual terms, then convert to
  the logical offset.
- Home and End go to the logical start and end of the display line.

**Terminals that do their own bidi.** Termite positions every cell, so a
terminal that also reorders would reverse already reordered text. The
Terminal BiDi proposal (implemented by VTE 0.58+ and mlterm) uses the
ECMA-48 mode BDSM: implicit mode (the terminal reorders) is the set state
and the default, and `ESC [ 8 l` selects explicit mode, in which the
terminal does not reorder. Termite sends `ESC [ 8 l` whenever it reorders
text and restores `ESC [ 8 h` on close;
terminals without the proposal ignore it. Konsole and some others reorder
by a user setting with no control sequence and cannot be detected (a cursor
position report is logical). The `bidi` session setting (`on`, `off`,
`auto`) and `TERMITE_BIDI` cover them: `off` paints logical order and
leaves reordering to the terminal (correct for single-line labels, wrong
for multi-column layouts). `auto` sends BDSM and reorders. The support
matrix lists the behaviour per terminal.

The browser transport draws one cluster per positioned span, so the
browser never reorders across cells; spans of RTL clusters get `dir="rtl"`
so a cluster with a mark renders correctly.

## Input-method composition

### What each transport can see

- **Terminals.** The emulator runs the IME: it draws the preedit text and
  the candidate window itself, at the terminal cursor, and sends only the
  committed text, as UTF-8 (with the Kitty protocol, committed text is
  still sent as text, not as key events). No terminal protocol reports
  preedit to the application. Termite's job is to put the terminal cursor
  at the caret and to accept committed text correctly.
- **Browser and WebAssembly.** The page sees `compositionstart`,
  `compositionupdate` (with the preedit string) and `compositionend`, plus
  `beforeinput`/`input` for committed text (`insertText`,
  `insertCompositionText`, `insertReplacementText`), but only on an element
  that accepts text input.
- **Embedding hosts** (a GUI host through the C ABI, tests) can see
  composition from their platform and need a way to pass it in.

### Session model

- New interaction inputs (protocol and Rust): `text { text }` for committed
  text not tied to a key (multi-scalar keys, IME commits, dictation, emoji
  picker), and `compose { phase: start | update | commit | cancel, text,
  caret }` where `caret` is a byte offset into the preedit `text`.
  **ABI-affecting (additive):** new `kind` values in the JSON interaction
  input; old libraries reject them, so clients check the `input_composition`
  and `text_input` feature names first.
- The focused field or editor keeps a `preedit` (text and caret) outside
  its value. Paint inserts it at the caret with the underline attribute and
  a `preedit` widget part (stylesheet), puts the caret at the preedit caret,
  and scrolls to keep it visible. Widths use the active profile. The value,
  undo history, validation and `changed` events do not see the preedit.
- `commit` replaces the selection with the text as one undo step and one
  `changed` event; `cancel` (also Escape, focus loss, or the widget being
  unmounted) drops the preedit. Key events other than Escape that arrive
  while a preedit exists are ignored by the editor (browsers deliver
  `keydown` with `isComposing` during composition). The session consumes
  them, so key bindings and focus traversal do not act on them either.
- Masked fields show the preedit as mask characters; templates accept only
  a commit that fits the slot (as typed text today).
- `widget_state` adds `preedit` (`text`, `caret`) when present.

### Terminal transport

- After each frame, when a field or editor has focus and the transport
  allows it, the session moves the terminal cursor to the caret cell
  (`caret_cells`), keeping it hidden unless the application asked for the
  hardware caret (`set_cursor` keeps priority). This makes Kitty, WezTerm,
  iTerm2, VTE, Windows Terminal and others draw their preedit and candidate
  window at the caret. Setting: `terminal_caret: follow | off`, default
  `off` (decided, open question 6). The paint records the focused caret
  cell in the frame (inside the clip, after the alignment offset and the
  scroll), and the live draw moves the cursor there after the hyperlinks.
- Committed text: crossterm delivers it as one `KeyCode::Char` per scalar,
  which the editor already merges into clusters (`editor.rs:710`). When key
  phases are on, Termite also requests Kitty flag 16 (report associated
  text) and maps the associated text of a press to `text`, so AltGr and
  dead-key results are right with `REPORT_ALL_KEYS_AS_ESCAPE_CODES`.
  crossterm 0.29 does not expose flag 16 or parse its field, so Termite
  parses CSI u itself (decided, open question 7): on Unix, while key phases
  are on, the live terminal reads the input bytes itself (`kitty_input.rs`)
  and waits on the input, the resize pipe and the wake notifier as the
  Crossterm path does. Associated text of one scalar becomes that
  character key (so bindings still match), longer text one `text` input;
  plain UTF-8 between reports stays one key per scalar, as Crossterm
  reported it. The other reports (SGR mouse, bracketed paste, focus,
  functional keys) decode with Crossterm's mappings. Windows consoles do
  not use the Kitty protocol and keep Crossterm's reader.

### Browser transport

- A visually hidden `textarea` (`aria-hidden` until the accessibility change
  maps the semantic tree) is positioned over the caret cell, which frames
  report in a new optional `caret` field (`column`, `row`, `width`;
  protocol-additive). Focus moves to it when an editor is focused.
- `compositionstart/update/end` map to `compose` inputs; `beforeinput`
  `insertText` (outside composition) maps to `text`; the textarea is
  cleared after each event. `keydown` with `isComposing`, `key ===
  "Process"` or `key === "Dead"` is not forwarded; keys with a multi-scalar
  `key` are sent as `text`.
- Paste keeps its current path and limit.

## Protocol and C ABI impact (all additive)

| Addition | Where | ABI |
| --- | --- | --- |
| `text_width` setting (`profile`, `ambiguous`, `overrides`, `probe`) and `text_width_state` reply (base, overrides, probe results, terminal identity) | Document/workspace protocol, `Session` | Minor bump; feature names `text_width_profiles`, `text_width_probe` |
| `direction` style property; `bidi` session setting; editor option `caret_movement` | Stylesheet, protocol | Minor bump; feature `bidi_text` |
| `text` and `compose` interaction inputs | Interaction JSON (`InjectInteraction`, workspace input, browser and WebAssembly packets) | Minor bump; features `text_input`, `input_composition` |
| Editor `widget_state`: `cursor_grapheme`, `selection_graphemes`, `cursor_column`, `preedit` beside the byte offsets | Protocol reply | Same bump |
| Frame `caret` (`column`, `row`, `width`) | Browser and WebAssembly frame JSON, `frame_state` reply | Same bump; the binary `termite_snapshot` layout is unchanged |
| `preedit` widget part | Stylesheet | Same bump |

No new C functions are required: text and composition go through the JSON
request path because `termite_inject` carries only a kind and a size. No
capability bits are added (bits 0 to 62 are all in use); discovery is by
feature name. Python, Go, C++ and Lua get thin wrappers (`Pilot.type`
gains `compose()` and sends multi-scalar clusters as `text`; Go
`tui.Text`/`tui.Compose` events; `termite.hpp` helpers).

## Performance budget

- Pure ASCII text (labels, tables, logs, the editor): no measurable
  regression; the existing gated benchmarks (`label_update`, `full_redraw_*`,
  `table_scroll_100k`, `log_scroll_100k`) must stay within the 15% gate,
  and a new gated `text_ascii_wrap` benchmark measures `rendered_clusters`
  on 64 KiB of ASCII prose before and after.
- Mixed scripts: at most 1.3 times today's per-cluster cost for cluster
  classification and profile lookup (`text_mixed_wrap` over the corpus
  lines, reported, not gated).
- Bidi: zero cost for text without RTL characters (prefilter); a reordered
  line at most 2 times the cost of laying it out (`text_bidi_label`,
  reported).
- Terminal output: identical bytes for ASCII and `other` clusters; at most
  12 extra bytes per uncertain cluster (`terminal_update` scenario with
  emoji).
- Probe: off by default; when on, one write and one deadline (100 ms
  default) at startup.
- Editor: inserting 1,000 ASCII characters one key at a time and 1,000 CJK
  characters (`editor_type_ascii`, `editor_type_cjk`) reported per key.

The benchmarks join `crates/termite-bench/benches/frames.rs` (or a new
`benches/text.rs` in the same crate) and `frame-report`.

## Test plan

- **Corpus.** `tests/fixtures/text-corpus/` (added in this change): 41
  entries in 12 UTF-8 files plus `manifest.json` with expected clusters
  (byte ranges), widths in the default and ambiguous-wide profiles, the
  whole-string `unicode-width` value where it differs, the per-code-point
  `wcwidth` sum, the Unicode source of each value and a flag plus notes
  where terminals disagree. `tests/verify_text_corpus.cjs` checks the files
  against the manifest and ICU in CI. Coverage: Latin with combining marks,
  Vietnamese, Devanagari, Thai, Arabic, Hebrew with numbers, Chinese,
  Japanese kana/kanji and halfwidth katakana, Korean syllables and jamo,
  emoji ZWJ, skin tones, flags, keycaps, VS15/VS16, joiners and
  default-ignorables, tabs and controls.
- **Rust (package A).** For every entry: `clusters` equals `graphemes`,
  `rendered_clusters` widths equal `width` (default profile) and
  `width_ambiguous_wide` (`ambiguous: wide`), a label paints exactly
  `width` cells, wrapping at every width from 1 to `width` never splits a
  cluster or a wide cell, and the `codepoints` profile equals `wcwidth_sum`
  where it is not null.
- **Editing (B).** For every entry: Right from offset 0 visits exactly the
  cluster boundaries; Backspace from the end removes one cluster per press;
  click at each column lands on a boundary; word movement over the Latin,
  CJK and Thai lines (Thai: cluster-level fallback without a dictionary).
- **Bidi (C).** The Arabic and Hebrew entries render in the expected visual
  order (expected cell strings written next to the corpus as
  `bidi-expected.json`), numbers stay LTR, the caret walks visually, the
  selection copies logical text, and LTR-only corpus lines produce
  byte-identical frames to today.
- **IME (D).** Scripted `compose` sequences (Japanese kana to kanji, Korean
  jamo composition, Chinese pinyin) in Rust, the replay fixtures and
  Playwright with synthetic `CompositionEvent`s in Chromium; preedit never
  reaches the value until commit; the terminal cursor sits on the caret in
  a pseudo-terminal test.
- **Six languages (E).** A replay fixture renders every corpus line in a
  label and an editor and checks cells and `widget_state`; C, C++, Python,
  Go and Lua replay it through the shared verifier
  (`tests/verify_workspace.py`), which is the roadmap exit criterion.
- **Terminals.** The probe tool prints a per-terminal table (task A.9);
  results go into the fallback table and the support matrix.

## Open questions

1. Should the width probe and the fallback table be on by default in 0.6.0,
   or stay opt-in until the matrix covers the common terminals?
   **Decision:** opt-in in 0.6.0 (a session option, the `text_width`
   request and `TERMITE_TEXT_WIDTH`); the default output is unchanged.
2. Should `ambiguous: wide` be chosen automatically from the locale
   (`LANG=ja_JP.*`, `zh_*`, `ko_*`), or only by explicit setting? Terminals
   differ, so automatic choice can be wrong both ways.
   **Decision:** only by explicit setting, never from the locale.
3. Is the `codepoints` base worth supporting, or is "unicode + overrides +
   cursor re-synchronisation" enough for legacy terminals?
   **Decision:** keep the `codepoints` base.
4. UAX #14 line breaking: adopt `unicode-linebreak` as an opt-in wrap mode
   now, or wait for a dictionary-capable segmenter (ICU4X) for Thai, Lao,
   Khmer and Burmese?
   **Decision:** `unicode-linebreak` only as an opt-in wrap mode, optional
   in the first wave. Applied in task A.11: `text-wrap: unicode`; see the
   implementation notes (task A.11).
5. Arabic shaping with presentation forms (as some terminal apps do) or
   leave glyph shaping to the terminal and font?
   **Decision:** no presentation-form shaping; shaping stays with the
   terminal.
6. Should the terminal cursor follow the caret by default (it changes the
   cursor-position bytes every frame for focused editors), or be opt-in?
   **Decided:** opt-in. `terminal_caret` defaults to `off`, which keeps
   terminal output unchanged; `follow` turns it on.
7. Kitty flag 16 (associated text): contribute support to crossterm or
   parse CSI u ourselves?
   **Decided:** parse CSI u ourselves, with no crossterm fork.
8. Default caret movement in RTL lines: visual (platform convention,
   proposed) or logical (simpler, matches some terminal editors)?
   **Decision:** visual by default.

## Implementation notes (package A)

What the first implementation settled where the design above left room:

- **Threading the profile.** `termite-render` gains an opt-in `std`
  feature with a per-thread active profile (`text::with_profile`,
  `text::active_profile`); without it the active profile is always the
  default, and explicit-profile functions (`rendered_clusters`,
  `cluster_width`, `str_width`) remain. The `termite` crate enables it and
  scopes the session's profile around painting, document requests, input
  routing, stylesheet application and immediate frames, so rich text,
  `CellBuffer::put_glyph` and `replace_cells` follow the session without
  new parameters on their public signatures. `replace_cells` accepts a
  glyph whose width matches the active profile or the default profile, so
  Termite's own single-cell glyphs (borders, markers) stay one cell when
  ambiguous characters are wide.
- **Re-synchronisation is part of the opt-in.** It is on for every
  setting except the default (`resync` overrides it), so the default
  setting writes the same bytes. Cells are erased with ECH (`CSI n X`),
  which keeps the cursor in place, instead of spaces and a second move:
  at most 12 extra bytes per uncertain cluster.
- **One round trip for mode 2027.** The probe sends DECRQM, `CSI ? 2027 h`
  and DECRQM again before the per-class measurements, so the measurements
  already run in the mode, and ends with DSR 5 as a marker. Without a
  confirmed switch from reset to set, the session sends `CSI ? 2027 l`
  right after the probe.
- **`codepoints` follows `wcwidth`.** Per-scalar widths come from
  `unicode-width`, except conjoining Hangul vowels and trailing consonants,
  emoji tag characters and U+00AD, which count one cell as `wcwidth` gives
  them; the corpus `wcwidth_sum` values then match.
- **U+FFFD stays narrow.** The corpus manifest's ambiguous-wide widths for
  control clusters are 1, and NEL, U+2028 and U+2029 are hard breaks of
  width 0 (the generator and manifest were updated accordingly).
- **Fallback rows.** The `tmux and screen` row is split into measured
  `tmux` (tmux 3.8), `screen` (GNU Screen 4.00.03) and a new `xterm_js`
  row (xterm.js 5.5.0, also matched by `TERM_PROGRAM=vscode`). The
  graphical-terminal rows are still the design's.
- **Legacy chart labels.** The legacy `Chart` raster stores one `char` per
  cell, so its labels keep replacing characters that are not one cell
  (now under the active profile) with `?`; chart presentations, cell plots,
  pies, box plots and tooltips lay out whole clusters with their full
  width.

## Implementation notes (package B)

- **Word movement is opt-in.** The editor option `word_movement`
  (`Editor::word_movement`, scene `options.word_movement`) turns on
  Ctrl/Alt+Left/Right, Ctrl/Alt+Backspace/Delete and the readline Alt+B,
  Alt+F and Alt+D that macOS terminals send for Option. Off by default,
  because the existing `input-template-groups` replay pins these keys as
  unclaimed in plain fields (applications may bind them) and every existing
  fixture must replay unchanged. Turning it on by default later is a
  fixture update and a changelog entry, nothing more.
- **What a word is.** A UAX #29 word segment (`text::word_bounds`) that
  holds a letter, a digit or a symbol (emoji count, so Ctrl+Backspace
  removes a whole emoji cluster); spaces, punctuation and invisible format
  characters are skipped. Segmentation runs per line, so a keypress costs
  one line, not the document. Left stops at the previous word start (or the
  line start), Right at the next word end (or the line end), crossing line
  breaks. Masked fields move and delete to the line ends so they reveal no
  word structure.
- **One measurement.** The editor's `glyph_width`, the template caret and
  hit test, scroll limits and the paint checks use
  `text::cluster_width`/`str_width` with the active profile; the session
  already scopes the profile around paint, input routing and document
  requests. The template caret now sums cluster widths rather than taking
  the whole-string `unicode-width` value, matching what is painted.
- **`cursor_column`** is the caret's column on its source line in cells
  (tabs expanded, mask glyphs, the template display), without the gutter
  and ignoring soft wrap, so it is the same with and without wrapping.
- **Python segmentation.** The Python pilot needs clusters without a
  dependency, so `termite_tui.testing.clusters` approximates UAX #29 with
  `unicodedata` (extend and spacing marks, joiners, variation selectors,
  emoji modifiers and ZWJ sequences, flags, Hangul syllable types, Indic
  conjuncts, CR LF) and is checked against every corpus line. Where it
  differs from the runtime, the editor still merges what it receives into
  the same value.

## Implementation notes (package D.5, D.6, E.4, E.7)

- **One measurement for the editor.** Rather than measuring the preedit
  separately, the editor's cell width helpers (`glyph_width` for clusters
  and masks, the template display width, the soft-wrap layout) read the
  active width profile. The preedit paint copy, the caret cell, scroll
  limits, soft-wrap rows and column hits then all agree with the painter
  under every profile. Package B landed the same helpers first
  (`cluster_cells`, `text_cells`, summing cluster widths), so the
  integration kept B's versions; existing frames and replays are
  unchanged.
- **`frame_state`.** No frame-level operation existed, so E.4 adds
  `frame_state` (`columns`, `rows`, the application `cursor`, the focused
  `caret`), read from the inspected frame like `snapshot_text`. The
  browser frame adds `caret` only when present, so frames of sessions
  without a focused field keep their exact JSON. ABI 1.144 adds the
  feature name `frame_caret` for `frame_state`, the frame `caret` and the
  editor `preedit`, as the language-bindings requirement asks every
  addition to be discoverable by name; the `feature-capabilities` replay
  lists it.
- **Browser focus hand-over.** The textarea lives inside `#screen`, after
  the cells (the painter replaces the cells with a range and keeps the
  textarea, so a composition survives repaints), so keys typed into it
  bubble to the screen's existing handlers. The page moves the focus to it
  after a frame with a `caret` when the screen has the focus, and back when
  the caret goes away, never during a composition. Terminal focus reports
  use `focusin`/`focusout` and ignore moves within the screen.
- **Preedit caret in the browser.** `compositionupdate` sends the preedit
  with the caret at its end; when the textarea's selection inside the
  composition is earlier, the following `input` event sends a second
  update with that caret as a UTF-8 byte offset.
- **Bindings.** Python takes the caret as a character index (converted to
  bytes); Go, C, C++ and Lua take the protocol's byte offset. The Python
  `Input.preedit` and `TextArea.preedit` properties read `widget_state`.

## Implementation notes (package C)

What the bidi implementation settled where the design above left room:

- **Opt-in, like the width probe.** The session `bidi` setting defaults to
  `off`, so every frame, fixture reply and terminal byte is unchanged (the
  corpus replay draws Hebrew and Arabic lines in logical order). `on`
  reorders and requests BDSM explicit mode from a live terminal; `auto` does
  the same except in Konsole (`KONSOLE_VERSION`), which reorders by its own
  setting and ignores BDSM. This follows maintainer decisions 1 and 6
  (opt-in for output changes in 0.6.0); the design's `auto` default can be
  revisited when the terminal rows are measured.
- **Levels once per text, order per line.** `BidiText` resolves the levels
  of the whole text (paragraphs split at B separators) once; each display
  line takes its clusters' levels, applies rule L1 on cluster classes and
  reorders with `reorder_visual`, so wrapping a long paragraph stays linear.
  Mirroring uses the Unicode 15.0 `Bidi_Mirroring_Glyph` pairs (428).
- **Where it applies.** Labels, buttons and rich text reorder through the
  rich text layout in their node's context (`with_bidi`); table cells are
  laid out one paragraph per cell so columns never swap; fields and editors
  build their rows in visual order themselves. Other widgets keep logical
  order, and masked fields, template fields and documents with literal tabs
  too. An explicit `direction: rtl` aligns to the right even with
  reordering off; `auto` changes nothing until reordering is on.
- **One cell per caret offset (decision 8 applied).** Left and Right move
  visually by default and `caret_movement: logical` keeps logical movement.
  A terminal caret is a cell, so the caret at an offset is drawn on the cell
  of the cluster that starts there, or on the end-of-row cell, which sits
  after the clusters of a left-to-right row and before (left of) those of a
  right-to-left row. Every offset then has exactly one cell and visual
  movement walks the cells left to right; at a direction boundary the caret
  is therefore drawn on the cell of the following cluster rather than in
  the run matching the paragraph direction, and the spec scenario was
  worded accordingly. At the edge of a row Left and Right step logically to
  the adjacent line. A soft-wrapped editor paints, hit-tests and places the
  caret per display row but moves Left and Right in the order of the whole
  line.
- **Right-to-left rows are right aligned.** Unwrapped rows span the widest
  line plus its caret cell, or the field width when wider; a right-to-left
  row is padded on the left so its clusters end at the right edge. A
  clipped right-to-left line keeps its logical start visible, with an
  ellipsis on the left.
- **No standard library.** `RichText::layout_with_bidi`,
  `AttributedRichText::layout_with_bidi` and `CellBuffer::paint_with_bidi`
  take the context explicitly; `bidi::with_bidi` (feature `std`) sets it
  for a scope.

## Implementation notes (task A.11)

- **The value.** `text-wrap: unicode` (rather than a separate property)
  word-wraps like `wrap` and adds UAX #14 opportunities. The stylesheet
  maps it to `TextFlow { word_wrap: true, line_breaks: LineBreaks::Unicode }`;
  `TextFlow` gained the `line_breaks` field and `Default` (a struct-literal
  change recorded in the changelog), so the mode travels with the flow
  through measurement, painting and hit tests without a scoped context.
  The feature name is `unicode_line_breaks` (ABI 1.NEXT).
- **Where opportunities apply.** The opportunities of the whole text are
  computed once per layout (`text::line_break_opportunities`) and a break
  is allowed before a cluster whose start offset is an opportunity; one
  inside a cluster never matches, and one after an undrawn zero-width
  cluster (U+200B, U+00AD) lands on the next drawn cluster. A run of spaces
  is a break only when UAX #14 allows one after it, but stays the fallback
  when no opportunity precedes the overflow ("Bonjour !"), and a segment
  wider than the line is still split between clusters, as with `wrap`.
  Mandatory breaks other than Termite's hard breaks (VT, FF) are treated as
  opportunities, not forced breaks, so hard breaks stay as they are.
- **Scope.** Labels, button captions, rich text, markup and Markdown views.
  Editors keep their own soft wrap after spaces (`unicode` turns soft wrap
  on, like `wrap`); table cells keep space wrapping. Justification still
  stretches spaces only.
- **Dictionary scripts.** `unicode-linebreak` resolves class SA (Thai,
  Lao, Khmer, Burmese) to AL, so those words break only at spaces and
  U+200B; the tests pin that Thai wraps identically under both values.
- **Dependency.** `unicode-linebreak` 0.1.5 (Unicode 15.0, `no_std`, no
  dependencies, Apache-2.0) is a plain dependency of `termite-render`: the
  table is small and the alloc-only build and the thumbv7em and WebAssembly
  builds pass with it.
