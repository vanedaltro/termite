## 1. Measurement

- [x] 1.1 Add `testing::terminal_update`, reusing the fullscreen adapter's cell diff and writer, with tests for diffs and resized frames. [Terminal bytes](../../../../crates/termite/src/testing/terminal_bytes.rs)
- [x] 1.2 Add the `termite-bench` crate with the counting allocator, the eleven scenarios and `measure`. [Benchmark crate](../../../../crates/termite-bench/src/lib.rs)
- [x] 1.3 Add the criterion suite and the `frame-report` binary. [Criterion suite](../../../../crates/termite-bench/benches/frames.rs) · [Report](../../../../crates/termite-bench/src/bin/frame_report.rs)
- [x] 1.4 Test that the scenarios measure what they name: coverage, allocation counting, changing frames, label versus redraw bytes, scrolling bytes, rule count, valid scene JSON. [Scenario tests](../../../../crates/termite-bench/tests/scenarios.rs)

## 2. Regression gate

- [x] 2.1 Add the gate script with per-round medians, the 15% threshold, the every-round condition and a self-test. [Gate](../../../../tests/verify_benchmarks.py)
- [x] 2.2 Add the `Performance` workflow: base and change binaries, three interleaved rounds, the gate, the criterion artifact. [Workflow](../../../../.github/workflows/perf.yml)
- [x] 2.3 Check locally that a deliberate slowdown of one gated benchmark fails the gate while the untouched benchmarks pass.

## 3. Cross-framework comparison

- [x] 3.1 Write the dashboard, log and counter apps for Ratatui (own manifest and lockfile), Termite in Rust (own manifest and lockfile), Termite's Python app layer and Textual (pinned requirement). [Ratatui](../../../../benchmarks/compare/ratatui/src/main.rs) · [Termite](../../../../benchmarks/compare/termite/src/main.rs) · [Termite Python](../../../../benchmarks/compare/termite-python/apps.py) · [Textual](../../../../benchmarks/compare/textual/apps.py)
- [x] 3.2 Write the pseudo-terminal runner with query answers, per-step timing, byte counts, peak memory, repeats, machine and version details, and a self-test. [Runner](../../../../benchmarks/compare/run.py)
- [x] 3.3 Exclude `benchmarks` from the workspace and confirm the dependency profile check still passes.
- [x] 3.4 Add the manual comparison job to the workflow.

## 4. Documentation

- [x] 4.1 Write `docs/benchmarks.md` with the method, machine, versions, results and the reasons Termite is slower where it is.
- [x] 4.2 Update the testing guide, support matrix, README, changelog, roadmap, justfile and website guide list.
