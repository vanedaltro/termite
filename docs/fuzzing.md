# Fuzzing

Termite parses input it does not control: JSON scene documents from six
languages, stylesheets, terminal input, Markdown, source code for
highlighting, image files and calls through the C ABI. The `fuzz/` crate
feeds each of these random and mutated input through
[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) (libFuzzer). A panic,
crash, hang or runaway allocation is a bug in the library.

## Running the fuzzers

The fuzz crate needs nightly Rust and cargo-fuzz:

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
```

Then:

```sh
just fuzz-seed                    # seed corpora in fuzz/corpus from tests/fixtures
just fuzz scene_document 120      # one target for 120 seconds
just fuzz-all 60                  # every target for 60 seconds each
just fuzz-repro chart_values fuzz/artifacts/chart_values/crash-1234
```

`cargo fuzz` builds in release mode with debug assertions, overflow checks
and AddressSanitizer, so an integer overflow fails as loudly as a panic.
`FUZZ_TOOLCHAIN` picks the nightly (`just fuzz` uses `nightly`; CI pins a
dated one).

`fuzz/` is a workspace of its own. The root workspace excludes it, so
`cargo build`, `cargo test`, `cargo deny` and the release profiles never
build it or see its dependencies (`arbitrary` and `libfuzzer-sys`).

## Targets

| Target | Input | What it exercises |
| --- | --- | --- |
| `scene_document` | Newline-delimited scene-protocol requests | Every operation of `termite::document` against one headless session: submits and their diffs, updates, queries, timers, workers, reactive state, focus, overlays, logs, Markdown streams and snapshots. Seeded with every replay fixture. |
| `chart_values` | A fixture choice, mutation bytes and Rust-API values | Chart, bar, histogram, heatmap, pie, sparkline, gauge, progress, big-text and calendar fixtures replayed with their numbers replaced by the extremes of `i64`, `u64` and finite `f64`. Bar charts, histograms, heatmaps and pie charts are also built through the Rust API from any `f64`, including NaN and the infinities. |
| `stylesheet` | A scene choice and a stylesheet | Parsing, selectors, cascading, variables, transitions and live replacement on the stylesheet fixtures' scenes. |
| `input_decode` | Terminal input bytes | Keys, control bytes, Alt prefixes, CSI and SS3 keys with modifiers, the Kitty keyboard protocol (`CSI … u`, including release and repeat events), SGR and X10 mouse reports, bracketed paste, focus and size reports, routed through interactive fixture scenes by both the interaction poll and the legacy poll. |
| `markdown` | A width byte and Markdown | Whole and streamed parsing in random chunk sizes, heading reveal, the Rust viewer and the scene-protocol viewer. |
| `syntax` | A highlighter choice and text | The lexical Rust and JSON editor highlighting, the `repr`, Rust and JSON log highlighters, regular-expression log rules with a fuzzed pattern, and Tree-sitter profiles for all 15 packaged grammars with fuzzed highlight queries. |
| `image_decode` | An image file | PNG and JPEG decoding, half-block, quadrant and braille fallbacks with every fit and alignment, the Kitty, iTerm2 and Sixel encoders, and the base64 path of the scene protocol. |
| `ffi_ops` | An arbitrary sequence of C ABI calls | `termite_open`, `termite_open_with_options`, `termite_submit` with random node arrays, `termite_runtime` with fixture requests or raw bytes (including invalid UTF-8 and null pointers), `termite_runtime_reply`, `termite_inject`, `termite_poll`, `termite_waker`, `termite_wake`, `termite_post` (also from another thread), `termite_wait_handle`, `termite_next_deadline_ms`, `termite_draw`, the snapshot and `termite_last_error` reads with small buffers and `termite_close`, with open, closed and made-up handles. No call may report `TERMITE_PANIC`. |

### Harness limits

A few inputs are clamped or skipped because they would only make a run slow
or reach outside the process. These limits belong to the harness:

- Every `timeout_ms` is set to 0, so a headless poll never sleeps.
- Headless terminals and resizes are at most 240 columns by 120 rows.
- `watch_stylesheet` (file system) and `devtools_start` (a local socket) are
  skipped, and the targets build without the `devtools` feature.
- At most 96 requests or 512 input events run per execution.
- `ffi_ops` opens only headless sessions; a live one would take over the
  fuzzer's terminal.

Native sessions decode terminal bytes with Crossterm, whose parser is not
public. `input_decode` therefore decodes the same sequence families with its
own decoder (`fuzz/src/xterm.rs`) and fuzzes everything Termite does with the
decoded events. Each event it produces is one Crossterm can deliver, so a
failure is Termite's.

## Corpora

`python3 fuzz/seed_corpus.py` writes deterministic seeds into
`fuzz/corpus/<target>/`: the requests of every replay fixture, their
stylesheets, Markdown, editor and log text, the inline images and the test
images, highlight queries for each grammar and synthetic terminal input
streams. It also writes `fuzz/corpus/scene_document.dict`, a libFuzzer
dictionary of every field name, operation and node kind in the fixtures,
which `just fuzz` and CI pass to `scene_document` so byte mutations keep
producing real field names. Generated corpora and crash artifacts are not
committed (`.gitignore`).

## Continuous fuzzing

- **Pull requests:** the `fuzz-smoke` job of the
  [consumer workflow](../.github/workflows/foundation.yml) builds every target
  and runs each for 30 seconds from the seed corpus.
- **Nightly:** the [fuzz workflow](../.github/workflows/fuzz.yml) runs each
  target for five minutes (`workflow_dispatch` takes another duration),
  keeps the grown and minimized corpus in the Actions cache, and uploads the
  reproducing input of any failure as an artifact. Each job first replays
  the inputs in `fuzz/regressions/<target>/`, and reports are symbolized
  with the runner's `llvm-symbolizer`, so crash and leak stacks name
  functions and lines.
- **Reproducing in CI:** a manual run with `target` and `input` (a committed
  file, relative to the repository root) runs only that input, and
  `minimize` also runs `cargo fuzz tmin` and uploads the result. This is
  how to read a LeakSanitizer report, which macOS arm64 cannot produce:

  ```sh
  gh workflow run fuzz.yml --ref my-branch -f target=scene_document \
      -f input=fuzz/regressions/scene_document/unknown-query-field-with-capture
  ```

## Known third-party leaks

`fuzz/lsan.supp` lists the leaks in dependencies that the CI fuzz jobs
ignore, one function each, with the upstream report; every other leak fails
them. `fuzz/check-known-leaks.sh` runs in `fuzz-smoke` and fails when an
entry is no longer needed. The only entry is the SQL grammar's scanner
(`tree-sitter-sequel` 0.3.13), which can lose 1 KB when highlighted SQL
repeats an open `$$` tag
([upstream issue](https://github.com/derekstride/tree-sitter-sql/issues/376)).

## When a fuzzer finds a bug

1. Reproduce it with `just fuzz-repro <target> <file>`, and minimize it with
   `cd fuzz && cargo +nightly fuzz tmin <target> <file>` if it is large.
2. Fix the library, not the harness. Only a harness limit above may be
   tightened in the harness, and it must be listed there.
3. Add the input to `fuzz/regressions/<target>/`, which every fuzz run
   replays, and a regression test next to the code it broke, or a replay
   fixture when the scene protocol reaches it, so all six languages check
   it.
4. Note the fix in the changelog.

## Results

Local runs on macOS arm64 with `nightly-2026-12-06` and cargo-fuzz 0.13.2,
each target seeded from the fixtures:

| Target | Time | Executions | Findings |
| --- | --- | --- | --- |
| `scene_document` | 2.5 min | 19,822 | None |
| `chart_values` | 2.5 min | 1,877 | None |
| `stylesheet` | 2.5 min | 21,406 | None |
| `input_decode` | 2.5 min | 12,909 | None (one slow-unit report did not reproduce: 241 ms on re-run) |
| `markdown` | 2.5 min | 5,247 | None |
| `syntax` | 2.5 min | 27,061 | None |
| `image_decode` | 2.5 min | 121,651 | None |
| `ffi_ops` | 2.5 min | 83,234 | None |
| `scene_document` with `scene_document.dict` (717 entries) | 2.5 min | 20,801 | None |
