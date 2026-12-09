# Tasks

Five work packages. Each can be implemented on its own branch; the
dependency notes say what must merge first. Within a package, tasks are in
order. "Inventory §n" refers to the inventory in design.md.

```
0 (done in this change: corpus + verifier)
├── A  segmentation and width core ──┬── B  editing, selection, cursor
│                                    ├── C  bidirectional text
│                                    └── E  bindings, protocol, browser (A-part)
└── D  input-method composition (D.1-D.4 need nothing; D.5+ need A.2)
E finishes after B, C and D (it exposes their settings and inputs)
```

Parallel plan: start A and D.1 to D.4 at once. When A.2 (the shared module)
merges, start B, C and the rest of D. E.1 to E.3 can start with A; E.4 to
E.7 follow the package whose feature they expose.

## 0. Corpus (this change)

- [x] 0.1 Add the mixed-script corpus: 12 UTF-8 files and `manifest.json` with clusters, byte ranges, widths (default and ambiguous-wide), whole-string and `wcwidth` comparisons, sources, and terminal disagreement notes. [Corpus](../../../../tests/fixtures/text-corpus/README.md)
- [x] 0.2 Add the generator and the `unicode-width` 0.2.3 port it uses, with the port's self-test against the crate's own assertions. [Generator](../../../../tests/fixtures/text-corpus/tools/generate.py)
- [x] 0.3 Add `tests/verify_text_corpus.cjs` (files, byte ranges, sums, ICU clusters) to the OpenSpec CI job and `just corpus`. [Verifier](../../../../tests/verify_text_corpus.cjs)

## A. Segmentation and width core

Depends on: nothing. Blocks: B, C, D.5 and later, E.1.

- [x] A.1 Add benchmarks first, so the baseline exists: `text_ascii_wrap` (64 KiB ASCII prose through `rendered_graphemes` and label wrap at 80 columns, gated in `tests/verify_benchmarks.py`), `text_mixed_wrap` (corpus lines repeated), `editor_type_ascii`, `editor_type_cjk`, and a `terminal_update` scenario with emoji, in `crates/termite-bench`.
- [x] A.2 Add `termite_render::text` (alloc-only): `clusters`, `cluster_width`, `rendered_clusters` with a tab stop, word boundaries, the ASCII fast path, U+2028/U+2029/U+0085 as hard breaks, and `WidthProfile` (`unicode`/`grapheme`/`codepoints` base, `ambiguous`, per-class overrides, cluster classifier). Keep `rendered_graphemes` and `display_symbol` as default-profile wrappers.
- [x] A.3 Add the Rust corpus test: parse `manifest.json`, check clusters, widths in both ambiguous modes, the `codepoints` base against `wcwidth_sum`, label painting width, and wrapping at every width without splitting a cluster or a wide cell.
- [x] A.4 Thread the profile through `CellBuffer` (`put_glyph`, `replace_cells`), `RichText` layout and the retained painter; move every site in inventory §1, §2 and §6 to the shared module.
- [x] A.5 Replace the chart `min(2)` clamps and single-`char` label checks (inventory §3) with shared widths; keep marker glyphs single-cell.
- [x] A.6 Make the stylesheet glyph checks (`hatch`, fills) profile-aware; keep the default profile's results identical.
- [x] A.7 Re-synchronise the terminal cursor after uncertain clusters in `draw_ansi`, `draw_termwiz` and the hyperlink writer (blank, write, CHA), with byte-level tests that ASCII output is unchanged.
- [x] A.8 Add the width probe (crossterm backend): batched CUP + cluster + DSR 6, one deadline, DECRQM 2027 and enabling mode 2027, XTVERSION identity, raw-input reading before the event reader, restore on close; pseudo-terminal tests with scripted replies, a timeout and garbage replies.
- A.9 Add a `text-probe` example that prints the measured class widths and the fallback row in use; run it in the terminals of the support matrix and fill the fallback table and `docs/support-matrix.md`. Not done: moved to the manual release checklist in [docs/terminal-compatibility.md](../../../../docs/terminal-compatibility.md#text-width-measurements) (pending). (Partly done: the example exists and measured tmux 3.8, GNU Screen 4.00.03 and xterm.js 5.5.0, whose rows are in the table; Kitty, WezTerm, Ghostty, foot, Contour, iTerm2, Windows Terminal and VTE still need a run on a desktop. The steps and an empty results table for those runs are in [terminal compatibility](../../../../docs/terminal-compatibility.md#text-width-measurements).)
- [x] A.10 Add the fallback table keyed by terminal identity, the `TERMITE_TEXT_WIDTH` environment setting and the Rust session option; document both.
- [x] A.11 Optional (open question 4): UAX #14 wrap mode with `unicode-linebreak`, behind a `text-wrap` value; corpus checks for CJK and ZWSP lines. `text-wrap: unicode` (`unicode-linebreak` 0.1.5 in `termite-render`, alloc-only; `text::LineBreaks`, `text::line_break_opportunities`, `TextFlow::line_breaks`), feature name `unicode_line_breaks` (ABI 1.147); `cargo deny`, the thumbv7em and WebAssembly builds pass and the ratatui-compat, fuzz and benchmark lockfiles carry the crate. [Tests](../../../../crates/termite/tests/line_breaks.rs) for the Chinese, Japanese, Korean, Thai and U+200B corpus lines, the corpus wrapping test under `unicode`, and the [line-break replay](../../../../tests/fixtures/line-breaks.ndjson). Thai, Lao, Khmer and Burmese need a dictionary segmenter and break only at spaces and U+200B (decision 4).
- [x] A.12 Confirm with the Performance workflow that the gated benchmarks are within the gate and record the text benchmarks in `docs/benchmarks.md`. (Confirmed locally with the workflow's procedure: three interleaved rounds against a baseline binary with the text benchmarks, `tests/verify_benchmarks.py`; the Performance workflow repeats it on the pull request.)

## B. Editing, selection and cursor

Depends on: A.2 (A.4 for paint). Blocks: E.5.

- [x] B.1 Word movement and deletion in fields and editors: Ctrl+Left/Right (Alt on macOS terminals that send it), Ctrl+Backspace/Delete, with Shift extending; UAX #29 word boundaries; templates keep their group rules. Opt-in per editor (`Editor::word_movement`, scene `options.word_movement`), because the `input-template-groups` replay pins Ctrl+Left and Alt+Backspace as unclaimed in plain fields; Alt+B/F/D are accepted too. [Tests](../../../../crates/termite/tests/text_editing.rs)
- [x] B.2 Count clusters for the reactive `Text` length rule (`reactive.rs`), choice type-ahead ranking and palette fuzzy matching; cluster columns in authoring diagnostics. `fuzzy_match` offsets stay character positions and cover every character of a matched cluster.
- [x] B.3 Use the active width profile for `caret_cells`, scroll limits, soft-wrap rows, `hit_unwrapped`, `offset_at_column` and the template caret. The preedit paint copy (D.2) measures through the same functions, so its widths follow the profile too.
- [x] B.4 Corpus editing tests: Right visits exactly the manifest boundaries, Backspace removes one cluster, each column hit lands on a boundary, Up/Down keep the preferred column across wide and combining lines, word movement on Latin and CJK lines. Column hits run in both ambiguous widths; Thai word movement is checked too.
- [x] B.5 Pilot helpers: Rust and Python `type` send a multi-scalar cluster as one `text` input once E.2 lands (until then, one key per scalar as today). Python segments with `termite_tui.testing.clusters` (standard library only, checked against every corpus line); clusters with control characters are still pressed as keys.

## C. Bidirectional text

Depends on: A.2, A.4. Blocks: E.6.

- [x] C.1 Add `unicode-bidi` (`default-features = false, features = ["hardcoded-data"]`) to `termite-render`, the mirroring table, and the RTL prefilter; check `cargo deny` and the alloc-only build. `termite_render::bidi` ([module](../../../../crates/termite-render/src/bidi.rs)) with the Unicode 15.0 `Bidi_Mirroring_Glyph` pairs; the embedded example paints a right-to-left label.
- [x] C.2 Reorder display lines after wrapping in `RichText` layout and the retained painter; resolve `start`/`end` alignment against the paragraph direction; keep LTR output byte-identical. Opt-in through the session `bidi` setting (off by default, see the implementation notes); every left-to-right corpus line paints identical frames with it on.
- [x] C.3 Add the `direction` style property (`ltr`, `rtl`, `auto`) for labels, rich text, buttons, table cells, fields and editors. Inherited, as in CSS.
- [x] C.4 Editor and field caret rules: visual Left/Right on RTL lines, `caret_movement: logical`, caret placement at direction boundaries, multi-segment selection paint, visual-to-logical pointer hits, Home/End. [Tests](../../../../crates/termite/tests/bidi_text.rs)
- [x] C.5 Text selection over bidi lines: visual highlight, logical copy.
- [x] C.6 BDSM explicit mode while reordering, the `bidi` session setting and `TERMITE_BIDI`; restore on close. [PTY check](../../../../tests/verify_transport.py) (`--bidi`)
- [x] C.7 Bidi expectations next to the corpus (`bidi-expected.json`) and tests for the Arabic and Hebrew entries; matrix rows for VTE, Konsole, mlterm and the default terminals. [Expectations](../../../../tests/fixtures/text-corpus/bidi-expected.json) (the seven corpus lines with right-to-left text, Persian included); the terminal rows are in the [text handling guide](../../../../docs/text-handling.md#bidirectional-text) and the support matrix, from documented behaviour (not measured on a desktop yet).

## D. Input-method composition

D.1 to D.4 depend on nothing; D.5 and later depend on A.2. Blocks: E.7.

- [x] D.1 Add `InteractionInput::Text` and `InteractionInput::Compose` (start, update with text and caret, commit, cancel) with serde shapes; route them to the focused widget. [Tests](../../../../crates/termite/tests/input_composition.rs)
- [x] D.2 Editor preedit state: paint at the caret with the underline attribute and the `preedit` part, caret inside the preedit, commit as one undo step and one `changed`, cancel on Escape, blur and unmount; masked fields and templates. Paint, scroll and the terminal caret read `Editor::with_preedit`, a paint copy measured with the existing width functions, so D.5 changes the measurement in one place.
- [x] D.3 Terminal caret following: after each frame, move the hidden terminal cursor to the focused editor's caret unless the application set a cursor; `terminal_caret` setting; pseudo-terminal test. Opt-in (`follow`; the default `off` keeps output unchanged, open question 6). [PTY check](../../../../tests/verify_transport.py)
- [x] D.4 Kitty associated text: request flag 16 with key phases and map associated text to `Text` (crossterm change or CSI-u pre-parser, open question 7); tests with recorded byte streams. Termite's own decoder, [`kitty_input.rs`](../../../../crates/termite/src/kitty_input.rs), reads the terminal on Unix while key phases are on.
- [x] D.5 Preedit widths with the width profile, scrolling to keep the preedit caret visible, soft-wrapped preedit in documents. The editor's cell measurement (`glyph_width`, the template display, the wrapped layout) reads the active profile, so the preedit paint copy, the caret, scroll limits, soft-wrap rows and column hits follow it; the default profile measures as before. [Tests](../../../../crates/termite/tests/input_composition.rs)
- [x] D.6 Browser and WebAssembly: hidden `textarea` at the frame `caret`, `composition*` and `beforeinput` mapping, ignoring `isComposing`/`Process`/`Dead` keys, multi-scalar keys as `text`; Playwright tests with synthetic composition events in `tests/verify_browser.cjs` and the WebAssembly demo. The Chromium check also drives DevTools `Input.imeSetComposition`; the WebAssembly to-do demo adds a composed task in `tests/verify_wasm.cjs`.

## E. Bindings, protocol and browser

E.1 to E.3 start with A; E.4 to E.7 follow the package they expose.

- [x] E.1 Protocol: `text_width` setting and `text_width_state` reply; feature names `text_width_profiles` and `text_width_probe`; bump the ABI minor version (`termite_abi_version`, `tests/verify_capabilities.py` minimum) and document it in `docs/dashboard-protocol.md`. ABI 1.142.
- [x] E.2 Protocol: `text` and `compose` interaction inputs in `InjectInteraction`, workspace input and the browser/WebAssembly packets; feature names `text_input` and `input_composition`; replay fixture. ABI 1.141; [fixture](../../../../tests/fixtures/input-composition.ndjson). The `preedit` part also landed here because D.2 paints with it; E.7 keeps `preedit` in `widget_state` and the binding helpers.
- [x] E.3 Corpus replay fixture: every corpus line in a label and a field, checking cells and `widget_state`; register it in `tests/verify_workspace.py` so C, C++, Python, Go and Lua replay it (the roadmap exit criterion).
- [x] E.4 Frame `caret` field in browser/WebAssembly frames and `frame_state`; binary snapshot layout unchanged. `frame_state` is a new operation (`columns`, `rows`, `cursor`, `caret`); Rust has `Frame::caret`. ABI 1.144, feature name `frame_caret`. [Fixture](../../../../tests/fixtures/input-preedit.ndjson)
- [x] E.5 Editor `widget_state`: `cursor_grapheme`, `selection_graphemes`, `cursor_column` (after B). ABI 1.143 (no new feature name: the fields are additive); [fixture](../../../../tests/fixtures/text-editing.ndjson).
- [x] E.6 `direction` property, `bidi` setting and `caret_movement` option in the protocol (after C). `bidi` and `set_bidi` requests, `options.caret_movement`, the `direction` stylesheet property, feature name `bidi_text` (ABI 1.145); [replay fixture](../../../../tests/fixtures/bidi-text.ndjson).
- [x] E.7 `preedit` in `widget_state` and the `preedit` part (after D); Python (`Pilot.compose`, `Input`/`TextArea` docs), Go (`tui.Text`, `tui.Compose`), C++ helpers, Lua wrappers, typed stubs. Python `Pilot.compose`/`Pilot.text` on the session, `run_test` and `headless` pilots and the typed `Input.preedit`/`TextArea.preedit` (mypy --strict); Go `tui.Compose`, `tui.Text`, `App.Preedit` and tuitest `Pilot.Compose`/`Pilot.Text`; C `termite_document_compose`/`termite_document_text_input`, C++ `termite::authoring::compose`/`text_input`, Lua `termite_authoring.compose`/`text_input`. ABI 1.144.
- [x] E.8 Documentation: a text-handling guide (profiles, probe, fallback table, bidi, IME per transport), registered in `site/build.py`; support-matrix rows; protocol pages; changelog and roadmap when delivered. The [guide](../../../../docs/text-handling.md) adds a settings overview, line breaking, per-language notes and the binding calls; the support matrix has a line-breaking row and points the width row at the other text rows; the document protocol has a line-breaking section and the feature table entry.
