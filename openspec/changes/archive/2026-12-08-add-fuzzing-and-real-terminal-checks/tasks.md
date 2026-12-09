## 1. Fuzzing

- [x] 1.1 Add the `fuzz/` crate as its own workspace, excluded from the root workspace, with the fixtures embedded at build time and shared harness helpers (sanitizing, extreme values, rendering). [Fuzz crate](../../../../fuzz/Cargo.toml) · [Harness](../../../../fuzz/src/lib.rs) · [Root workspace](../../../../Cargo.toml)
- [x] 1.2 Add the `scene_document`, `chart_values`, `stylesheet`, `markdown`, `syntax` and `image_decode` targets. [Targets](../../../../fuzz/fuzz_targets)
- [x] 1.3 Add the `input_decode` target and its terminal input decoder (keys, Kitty keyboard protocol, SGR and X10 mouse, bracketed paste, focus and size reports). [Decoder](../../../../fuzz/src/xterm.rs) · [Target](../../../../fuzz/fuzz_targets/input_decode.rs)
- [x] 1.4 Add the `ffi_ops` target over arbitrary C ABI call sequences, failing on `TERMITE_PANIC`. [Target](../../../../fuzz/fuzz_targets/ffi_ops.rs)
- [x] 1.5 Generate deterministic seed corpora from the replay fixtures and test images, and a libFuzzer dictionary of the scene protocol's field names, operations and node kinds. [Seeds](../../../../fuzz/seed_corpus.py)
- [x] 1.6 Run every target locally for at least two minutes and record the results; no crash, panic or hang was found in the library, so no regression test was needed. [Results](../../../../docs/fuzzing.md#results)
- [x] 1.7 Add the nightly fuzz workflow (cron and dispatch, cached and minimized corpus, crash artifacts) and the pull-request smoke job (build, 30 seconds per target). [Nightly](../../../../.github/workflows/fuzz.yml) · [Smoke](../../../../.github/workflows/foundation.yml)

## 2. Real terminals

- [x] 2.1 Drive the quick start, gallery, image fallback and system monitor in tmux: keys, bracketed paste, SGR clicks, resize, screen capture and tmux's mode flags. [Checks](../../../../tests/verify_real_terminals.py)
- [x] 2.2 Drive the quick start and gallery in GNU Screen. [Checks](../../../../tests/verify_real_terminals.py)
- [x] 2.3 Run the four examples in xterm.js in Chromium through a PTY bridge, with typed keys, a paste, a real click and resizes, and check that no image protocol bytes reach a cell terminal. [Checks](../../../../tests/verify_xterm_js.cjs)
- [x] 2.4 Add the `real-terminals` CI job and the `just real-terminals` recipe. [Workflow](../../../../.github/workflows/foundation.yml) · [Justfile](../../../../justfile)
- [x] 2.5 Document the automated checks, the manual checklist for Windows Terminal, Kitty, iTerm2, WezTerm and Alacritty and the results table, and link it from the support matrix. [Terminal compatibility](../../../../docs/terminal-compatibility.md) · [Support matrix](../../../../docs/support-matrix.md)

## 3. Local preflight

- [x] 3.1 Add `tests/preflight.sh` and `just preflight` with the C, Rust targets, mypy, go vet, sleeps and OpenSpec steps and a summary. [Preflight](../../../../tests/preflight.sh)
- [x] 3.2 Add the fixed-sleep lint with a self-test and the `allow-sleep` marker. [Lint](../../../../tests/lint_fixed_sleeps.py)
- [x] 3.3 Prove the C step catches the glibc `nanosleep` failure that CI found and the sleep lint catches an added fixed sleep. [Design](design.md#local-preflight)
- [x] 3.4 Document the preflight in CONTRIBUTING.md. [Contributing](../../../../CONTRIBUTING.md)

## 4. Documentation

- [x] 4.1 Fuzzing guide. [Fuzzing](../../../../docs/fuzzing.md)
- [x] 4.2 README, changelog and roadmap entries. [README](../../../../README.md) · [Changelog](../../../../CHANGELOG.md) · [Roadmap](../../../roadmap.md)
