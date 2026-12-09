# Add Unicode text handling: grapheme widths, a terminal width probe, bidi and IME

## Why

Milestone 10 (roadmap, "Text handling and accessibility", 0.6.0) promises
grapheme-cluster segmentation everywhere text is measured, wrapped, edited
or selected; terminal-aware width tables with a probe of the emulator; the
Unicode bidirectional algorithm for labels and inputs; input-method
composition shown inline; and a mixed-script test corpus. Its exit criterion
is that the corpus passes in all six languages.

An audit of the current code (design.md, "Inventory") shows a better
starting point than the roadmap assumes, and sharper gaps:

- Segmentation is already UAX #29 almost everywhere. `termite-render`
  measures through one helper, `rendered_graphemes`, and the editor,
  templates, selection and validation step by grapheme. A few sites still
  count code points (`reactive.rs` text length, choice type-ahead, palette
  matching) or clamp widths to 2 in charts.
- Width is `unicode-width` 0.2 applied per cluster, with no notion of the
  terminal. When the emulator disagrees (VS16 emoji, ZWJ sequences, flags,
  conjoining jamo, Indic conjuncts, East Asian ambiguous characters), the
  ANSI writer assumes the cursor advanced by the computed width, so every
  later cell on the row is shifted until the next full repaint.
- Word wrapping breaks only at spaces, so Thai, Chinese and Japanese lines
  break mid-word or at arbitrary graphemes, and U+2028/U+2029 are drawn as
  glyphs.
- There is no bidi support: Arabic and Hebrew are painted in logical order,
  and arrow keys move logically with no visual rule.
- There is no input-method support. Terminal IMEs commit text that arrives
  as single `Character` keys (which works), but the session never places
  the terminal cursor at the editor caret, so the preedit and candidate
  window appear in the wrong place. The browser transport only forwards
  `keydown` events with a one-code-point `key`, so IME commits, dead-key
  results and the emoji picker are lost there.
- There is no word movement (Ctrl/Alt+Left/Right, Ctrl+Backspace) in the
  editor, which matters more once clusters and scripts mix.

## What Changes

This change designs the work; it is split into five work packages that can
be implemented in parallel (tasks.md):

- **A. Segmentation and width core.** One `termite_render::text` module
  (alloc-only) owns cluster iteration, cluster width and a `WidthProfile`:
  the default table (unicode-width per cluster), an East Asian ambiguous
  option, and per-class overrides for emoji presentation, ZWJ sequences,
  flags, keycaps, conjoining jamo and Indic conjuncts. Every measuring site
  in the inventory moves to it. Hard breaks include U+2028/U+2029. The
  corpus (added now under `tests/fixtures/text-corpus/`) is tested in Rust,
  and a text benchmark with an ASCII fast path joins the gated benchmarks.
- **Terminal width probe.** An opt-in probe prints test clusters at a
  hidden position and reads cursor position reports to learn the emulator's
  widths for each class, with a timeout and a documented fallback table
  keyed by terminal identity. The terminal writer re-synchronises the
  cursor after any cluster whose width is uncertain, so a wrong guess costs
  one cell, not the rest of the row. Grapheme cluster mode (DEC mode 2027)
  is enabled where the terminal reports it.
- **B. Editing, selection and cursor.** Word movement and deletion by UAX
  #29 word boundaries, a consistent grapheme-based text length, and the
  caret, selection and hit-testing on the shared width profile.
- **C. Bidirectional text.** UAX #9 paragraph levels and visual reordering
  (`unicode-bidi`) for labels, rich text, inputs and the editor, with a
  `direction` style (`ltr`, `rtl`, `auto`), logical storage, logical caret
  movement by default and an opt-in visual mode, and a `bidi: off` mode for
  terminals that reorder on their own.
- **D. Input-method composition.** A `compose` input (start, update with
  preedit text and caret, commit, cancel) in the interaction protocol,
  preedit painted inline at the caret in fields and editors, the terminal
  cursor placed at the caret so terminal IMEs position their windows, and
  the browser transport driven by `composition*` and `beforeinput` events
  through a hidden text area.
- **E. Bindings, protocol and browser.** Additive document features and an
  ABI minor bump: width-profile and probe settings, `direction`, the
  `compose` input and a `text` input for committed strings, editor state in
  grapheme and column units next to the existing byte offsets, and the
  same in Python, Go, C, C++ and Lua.

Defaults do not change output for existing applications: the default width
profile equals today's `unicode-width` behaviour, bidi applies only to text
that contains right-to-left characters or an explicit `direction`, and the
probe is opt-in until the corpus and the matrix show it is safe to enable by
default (open question in design.md). Every existing fixture must replay
unchanged.

## Impact

- Specs: new `text-handling` capability; additions to `content-and-editing`,
  `terminal-runtime`, `rendering-and-platforms`, `language-bindings` and
  `developer-tools`.
- Code (by package): A `crates/termite-render/src/{rich_text,buffer}.rs` and
  a new `text.rs`, every site in the inventory, `crates/termite-bench`; probe
  `crates/termite/src/{terminal,backend_output,panel}.rs`; B
  `editor.rs`, `selection.rs`, `input_template.rs`, `reactive.rs`; C
  `termite-render` layout and `render.rs`; D `input.rs`, `terminal.rs`,
  `widget.rs`, `lib.rs`, `browser/app.js`; E `document.rs`,
  `crates/termite-ffi`, `bindings/*`, `docs/*-protocol.md`.
- Dependencies: `unicode-bidi` (MIT OR Apache-2.0, `no_std` + `alloc`) for
  package C; optionally `unicode-linebreak` (Apache-2.0) for UAX #14 line
  breaking (open question). `unicode-segmentation` and `unicode-width` stay.
- Tests and docs: `tests/fixtures/text-corpus/` (added in this change) with
  `tests/verify_text_corpus.cjs` in CI; Rust, Python, Go and C corpus tests
  per package; a text-handling guide, support-matrix rows per terminal, and
  protocol documentation.
