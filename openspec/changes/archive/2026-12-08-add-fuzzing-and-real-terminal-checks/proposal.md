# Add fuzzing, real-terminal checks and a local CI preflight

## Why

The H track (hardening) asks for fuzzing, checks in real terminals and fewer
surprises in CI. Termite parses a lot of input it does not control: scene
documents from six languages, stylesheets, terminal input, Markdown, source
code, image files and C ABI calls, but no fuzzer has ever run on them. Every
live check drives a bare pseudo-terminal that records bytes, so nothing
confirms that a real terminal emulator or multiplexer understands what
Termite writes, or that its mouse reports, pastes and resizes reach the
application. And the last three milestones each lost a CI round to failures a
developer could not see locally: a C test that strict `-std=c11` on glibc
rejected, a Windows console test, and a timing test with a fixed sleep that
flaked on a loaded runner.

## What Changes

- A `fuzz/` crate in the cargo-fuzz layout, its own workspace excluded from
  the root workspace and every release profile, with eight targets: scene
  documents and operation sequences, chart datasets with extreme values,
  stylesheets, terminal input decoding (keys, Kitty keyboard protocol, SGR
  and X10 mouse, bracketed paste), Markdown, syntax highlighting (lexical,
  regular-expression rules and Tree-sitter queries), image decoding and the
  C ABI through arbitrary call sequences. Seed corpora come from the replay
  fixtures (`fuzz/seed_corpus.py`).
- CI: a nightly `Fuzz` workflow (cron and manual dispatch) runs each target
  for five minutes with a cached, minimized corpus and uploads crash inputs;
  the pull-request workflow builds every target and runs each for 30 seconds.
- Real terminals: `tests/verify_real_terminals.py` drives the quick start,
  the gallery, the image fallback and the system monitor in tmux (keys,
  bracketed paste, SGR clicks, resize, and tmux's view of the terminal
  modes) and GNU Screen, and `tests/verify_xterm_js.cjs` runs them in
  xterm.js in Chromium, fed by a PTY, with real clicks and resizes. A
  `real-terminals` CI job on Ubuntu runs all three.
- `docs/terminal-compatibility.md`: the automated checks, a manual release
  checklist for Windows Terminal, Kitty, iTerm2, WezTerm and Alacritty, and a
  results table, linked from the support matrix.
- `just preflight` (`tests/preflight.sh`): strict C11 and C++ compiles with
  `-pedantic` (also against glibc and MinGW headers through zig), clippy and
  check for the Windows MSVC, Windows GNU and Linux targets, mypy `--strict`,
  `go vet` for Windows and Linux, a lint against fixed sleeps added to tests
  (`tests/lint_fixed_sleeps.py`) and OpenSpec validation. Documented in
  CONTRIBUTING.md.

No library behaviour changes: the fuzzers found no crash, panic or hang in
the library during the local runs recorded in `docs/fuzzing.md`. Existing
fixtures replay byte-identically, existing screenshots are unchanged, the C
ABI is unchanged and the root `Cargo.lock` gains nothing.

## Impact

- Specs: new `release-hardening` capability.
- Code: `fuzz/` (new, outside the workspace), `Cargo.toml` (`exclude`),
  `tests/verify_real_terminals.py`, `tests/verify_xterm_js.cjs`,
  `tests/preflight.sh`, `tests/lint_fixed_sleeps.py`, `justfile`,
  `.github/workflows/foundation.yml`, `.github/workflows/fuzz.yml`.
- Docs: `docs/fuzzing.md`, `docs/terminal-compatibility.md`, support matrix,
  CONTRIBUTING.md, README, changelog, roadmap.
