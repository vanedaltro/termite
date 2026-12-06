# Design: fuzzing, real-terminal checks and a local CI preflight

## Context

Termite's input surfaces are the JSON scene protocol (`termite::document`),
the C ABI (`termite_ffi`), stylesheets, terminal input, Markdown, syntax
highlighting and image decoding. All of them are reachable from a headless
session, which makes them cheap to fuzz in process. The live terminal
checks so far run against a recording PTY; CI runners have no graphical
terminals, but tmux, GNU Screen and xterm.js run headlessly.

## Decisions

### A separate fuzz workspace

`fuzz/` declares its own `[workspace]` and the root workspace lists it in
`exclude`. `cargo build`, `cargo test`, `cargo deny`, the dependency-profile
check and the published crates never see `libfuzzer-sys` or `arbitrary`, and
the root `Cargo.lock` is untouched. `fuzz/Cargo.lock` started as a copy of
the root lock, so shared dependencies resolve to the same versions.

The fuzz crate depends on `termite-tui` with `syntax` (to reach the
Tree-sitter grammars) and on `termite-tui-ffi` without default features, so
`devtools` (a local HTTP server) is not compiled in.

### Fuzz the public paths the bindings use

Each target goes through the public API: `document::execute` on a headless
session for anything a foreign language can send, the `extern "C"` calls for
the ABI, and the Rust API where it accepts values JSON cannot carry (NaN and
the infinities in chart data). Fixtures are embedded at build time
(`build.rs`), parsed once per process, and used both as templates (chart
values, stylesheet and input scenes) and as seeds.

The harness never catches a panic. `libfuzzer-sys` aborts on the first one,
including inside the C ABI's `catch_unwind` boundary, and `ffi_ops`
additionally fails if any call returns `TERMITE_PANIC`.

### Harness limits, not library limits

Some inputs only cost time or reach outside the process. The harness sets
every `timeout_ms` to 0 (a headless poll sleeps otherwise), clamps headless
sizes and resizes to 240x120, caps requests and events per execution, skips
`watch_stylesheet` and `devtools_start`, and opens only headless sessions
through the ABI. These limits are listed in `docs/fuzzing.md`; any other
failure is fixed in the library.

### Terminal input decoding

Native sessions decode bytes with Crossterm, whose parser is private. The
`input_decode` target decodes the same sequence families with a small
decoder in the harness (`fuzz/src/xterm.rs`) and fuzzes Termite's handling
of every decoded event, through both the interaction poll (Rust and Python
layers) and the legacy poll (C ABI). Every event the decoder produces is one
Crossterm can deliver, so a failure belongs to Termite. Fuzzing Crossterm's
own parser is left to Crossterm.

### CI budget

The nightly workflow runs each target for five minutes in a matrix and keeps
the corpus in the Actions cache, minimized with `cargo fuzz cmin` after a
clean run. Pull requests build every target and run each for 30 seconds
(about four minutes after the build), in parallel with the longer consumer
jobs. The nightly toolchain and cargo-fuzz version are pinned.

### Real terminals

- **tmux** gives the most signal headlessly: `send-keys` delivers keys,
  `paste-buffer -p` sends a bracketed paste only when the application
  enabled it, `resize-window` resizes the pane (the application sees
  `SIGWINCH`), `capture-pane` returns the rendered screen, and format
  variables expose tmux's own parse of the modes Termite set
  (`alternate_on`, `mouse_sgr_flag`, `mouse_any_flag`, ...), before and after
  exit. Mouse reports are injected as SGR sequences, since a detached tmux
  has no client to click.
- **GNU Screen** is cheap to add for the quick start and the gallery
  (`stuff` and `hardcopy`).
- **xterm.js** is a complete VT emulator. A Python bridge runs the example
  in a PTY and speaks JSON lines with the Node script, which writes the
  output into an xterm.js terminal in Chromium, returns xterm.js's replies,
  clicks with Chromium's mouse (xterm.js encodes the report) and resizes
  both sides. It reuses the Playwright setup of the browser checks.

Every wait polls a condition with a 30-second deadline.

### Local preflight

`tests/preflight.sh` runs named steps and prints a summary. The C step uses
the CI flags plus `-pedantic`, compiles the C headers as C++17 and the C++
wrapper as C++20 (the wrapper needs `std::span`). With zig installed it also
compiles against glibc and MinGW-w64 headers: strict C11 on glibc hides
`nanosleep` without `_POSIX_C_SOURCE`, which macOS headers never do. The Rust
step runs clippy (the CI pin) and `cargo check` (the minimum Rust version) for
the three targets; test and example targets compile C dev-dependencies, so
they are included when a C compiler for the target exists (MinGW, or zig
through a small wrapper) and otherwise reduced to libraries and binaries. The
`syntax` feature is left out of these cross runs. `go vet` cross-compiles the
cgo package through zig. The sleep lint inspects only lines added since
`origin/main` in test files and accepts an `allow-sleep` marker for
deliberate pauses, such as the interval of a polling loop.

## Risks

- A new nightly can break the fuzz build: the toolchain is pinned and bumped
  deliberately.
- The 30-second pull-request smoke run can find a new bug unrelated to the
  pull request. That is a real bug; the reproducing input is uploaded.
- tmux and Screen versions differ between macOS and Ubuntu; the checks only
  use long-standing commands and formats.
