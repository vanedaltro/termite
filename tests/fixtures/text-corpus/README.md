# Mixed-script text corpus

Test data for grapheme segmentation and terminal cell widths, used by the
`add-unicode-text-handling` change (Milestone 10). Each `.txt` file is UTF-8
with one sample per line (split on U+000A only, so U+2028 and U+0085 stay
inside a line). `manifest.json` describes every line:

- `graphemes`: the extended grapheme clusters (UAX #29) with their UTF-8
  byte ranges, which is how Termite addresses text (editor offsets,
  selections and `widget_state` are byte offsets).
- `width`: terminal cells per cluster in Termite's default profile, exactly
  what `termite_render::text::rendered_clusters` yields in
  `WidthProfile::DEFAULT`: `unicode-width` 0.2.3
  (the version in `Cargo.lock`) applied to each cluster, control clusters
  shown as U+FFFD (one cell in every profile), tabs expanded to 8-column
  stops from the start of the line, and LF, CR LF, NEL, U+2028 and U+2029
  as hard breaks of width 0.
- `width_ambiguous_wide`: the same with East Asian ambiguous characters as
  wide (`width_cjk`), the proposed `ambiguous_width: wide` option.
- `whole_string_width`: present when `unicode-width` gives the whole line a
  different width than the sum of its clusters (the Arabic lam-alef
  ligature rule spans two clusters).
- `wcwidth_sum`: cells used by a terminal that adds per-code-point
  `wcwidth` and does not segment clusters; `null` when the line has a C0 or
  C1 control.
- `terminals_disagree` and `terminal_notes`: where real terminals are known
  to draw other widths. These entries are what the width probe measures and
  what the fallback table covers; tests must not assume a terminal agrees.
- `note` and `source`: why the expected values are what they are, and which
  Unicode data file or rule they come from.

The scripts covered are Latin with combining marks, Vietnamese,
Devanagari, Thai, Arabic, Hebrew with numbers, Chinese, Japanese, Korean
syllables and conjoining jamo, emoji ZWJ sequences, skin tones, flags,
keycaps, text and emoji presentation selectors, joiners and
default-ignorable format characters, tabs and control characters. One
entry (`crlf-and-line-separators`) exists only in the manifest because it
contains line breaks.

`bidi-expected.json` gives the visual order (left to right, clusters
whole) of the seven lines with right-to-left text, as Termite paints them
in a label or field while the session reorders bidirectional text. The
bidi tests (`crates/termite/tests/bidi_text.rs`) check it and that it
covers every corpus line with right-to-left text. It is written by hand,
not by `tools/generate.py`.

## Checking and regenerating

`node tests/verify_text_corpus.cjs` checks that the files and the manifest
agree, that the byte ranges tile each line, that the widths add up, and
that the clusters equal those of the running ICU (`Intl.Segmenter`). CI
runs it in the OpenSpec job. Widths are checked by the Rust corpus tests
(`crates/termite/tests/text_corpus.rs`), and `tools/replay_fixture.py`
writes the `text-corpus` replay fixture that every language replays.

`tools/generate.py` rebuilds the files and the manifest from its entry
list. It segments with ICU (Node) and the Python `regex` module and fails
if they disagree, and computes widths with `tools/unicode_width_port.py`, a
line-by-line Python port of `unicode-width` 0.2.3 that reads the crate's
generated tables from the Cargo registry and checks itself against the
crate's own test assertions. Regenerate after a `unicode-width` or
`unicode-segmentation` upgrade:

```sh
cargo fetch
pip install regex wcwidth
python3 tests/fixtures/text-corpus/tools/generate.py
node tests/verify_text_corpus.cjs
```
