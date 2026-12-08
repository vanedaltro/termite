# Add frame benchmarks, a regression gate and a Ratatui and Textual comparison

## Why

The H track promises `criterion` benchmarks, a published comparison with
Ratatui and Textual, and a CI gate that fails on benchmark regressions
(roadmap, "Hardening and distribution"). Termite has none of these yet: no
one can say what a frame costs, how much a frame allocates, how many bytes a
change writes to the terminal, or whether a change made any of that worse.
Claims about performance against the two upstream frameworks need a method
anyone can rerun, and the results should say plainly where Termite is slower.

## What Changes

- Add `termite::testing::terminal_update(previous, frame)`, which returns the
  bytes the default fullscreen adapter writes to replace one frame with the
  next (cell diff, cursor moves, style changes). It reuses the live adapter's
  own code, so the benchmarks count real terminal output without a terminal.
- Add the `termite-bench` crate (`publish = false`, in the workspace) with
  eleven scenarios: a full redraw of the system monitor and of the widget
  gallery at 120x40 and 300x100, one label update, scrolling a 100,000-row
  table and a 100,000-line log, pushing 1 and 1,000 points into a
  10,000-point live chart, swapping a 500-rule stylesheet over 200 labels,
  and submitting a dashboard scene as protocol JSON. A `criterion` suite
  (`cargo bench -p termite-bench`) times them; a counting global allocator
  and `terminal_update` give allocations and terminal bytes per frame, which
  the `frame-report` binary prints with the median frame time.
- Add a `Performance` workflow. On every pull request it builds the
  benchmarks of the change and of the base branch, runs three interleaved
  rounds on the same runner, and fails when a gated benchmark's median
  slowdown is above 15% and every round is more than 7.5% slower
  (`tests/verify_benchmarks.py`). Six stable scenarios are gated; the rest
  are reported.
- Add `benchmarks/compare/`: the same three small apps (a dashboard with a
  table, a sparkline chart and labels; a 10,000-line log; a counter) written
  for Ratatui, Termite in Rust, Termite's Python app layer and Textual, and
  one runner that drives each through a pseudo-terminal and measures the time
  from key to last byte, bytes written per frame and peak memory. The Ratatui
  and Termite apps are separate Cargo projects with their own lockfiles,
  excluded from the workspace, so Ratatui never enters Termite's dependency
  graph. The comparison runs on demand (`workflow_dispatch`), not per pull
  request.
- Publish the method, machine details, exact versions and results in
  `docs/benchmarks.md`, including where Termite is slower and why.

Nothing changes for applications: no ABI, protocol or default-output change,
and existing fixtures and screenshots are untouched. Two examples expose one
item each to the benchmark crate (`gallery::view`, `system_monitor::UPTIME`).

## Impact

- Specs: `developer-tools`.
- Code: `crates/termite/src/testing/terminal_bytes.rs`, `crates/termite-bench`,
  `benchmarks/compare`, `tests/verify_benchmarks.py`,
  `.github/workflows/perf.yml`, `justfile`, workspace `Cargo.toml` (member and
  exclude), `Cargo.lock` (criterion as a dev-dependency of the bench crate).
- Docs: `docs/benchmarks.md`, `docs/testing.md`, support matrix, README,
  changelog, roadmap, site.
