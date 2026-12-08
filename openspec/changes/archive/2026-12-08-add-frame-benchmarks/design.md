# Design: frame benchmarks and the cross-framework comparison

## Counting terminal bytes without a terminal

A live fullscreen session diffs each frame against the previous one
(`backend_output::changed_cells`) and writes the changes with `draw_ansi`.
`testing::terminal_update` calls the same two functions with a `Vec<u8>`
writer, so the count is the code path users run, not a model of it. A
missing previous frame, or one of another size, counts as an erased screen,
as after a resize. The extras a live session may add after the cells
(hyperlinks, images, cursor and pointer shape) are left out; the benchmark
scenes use none of them. The function lives in `testing` because it exists to
measure, and it is compiled out on WebAssembly, which has no terminal adapter.

## A separate benchmark crate

`criterion` and a global allocator do not belong in `termite-tui`'s
dev-dependencies or test binaries, so the suite is its own `publish = false`
crate. It reuses the system monitor and gallery examples through `#[path]`,
as `termite-web` already does, so the redraw benchmarks measure the scenes
people see. `criterion` is used without its default plotting and Rayon
features; it adds only permissively licensed crates to the lockfile, all of
them dev-only.

Each scenario is a `Workload` whose `frame()` changes state the way an app
does and draws. Full redraws resubmit the whole scene and count bytes
against an erased screen; every other scenario counts bytes against the
previous frame. `measure` times frames itself, counts allocations through
`CountingAllocator` (calls and requested bytes, reallocations included) and
reports medians. The criterion bench prints those two measurements before
timing, and `cargo test --all-targets` runs every scenario once because the
bench binary without `--bench` runs in criterion's test mode.

Allocation counters are process-wide atomics. The scenario tests that read
them take a mutex so parallel tests do not count each other's allocations.

## The regression gate

Hosted runners are noisy: two runs of the same commit on a loaded machine
differed by up to 45% locally. A single comparison against a stored JSON from
another runner would fail at random, so the workflow measures both sides on
the same runner in the same job:

1. Build the change's bench binary, then the base branch's in a worktree that
   shares the target directory.
2. Run three rounds of base then change, each saving a named criterion
   baseline (`main-N`, `pr-N`) under `CRITERION_HOME`.
3. `tests/verify_benchmarks.py` reads each benchmark's median estimate per
   round. A gated benchmark fails when the median of its per-round slowdowns
   exceeds 15% and every round is more than 7.5% slower.

Interleaving spreads slow drift over both sides; requiring every round to
agree stops one bad round from failing a pull request, while a real 15%
slowdown shows in all three. A deliberate slowdown of the label update was
caught (+35% to +49% in each round) while every untouched benchmark stayed
within the noise. The gated set is the six scenarios that do the same work
every frame and take about a millisecond or more; the 300x100 redraws, the
chart pushes and the stylesheet swap are reported only. When the base branch
has no benchmarks yet (this change's own pull request) the job measures the
change without a gate.

## The comparison harness

The apps are small and written fresh for each framework from one written
workload, using each framework's idiomatic widgets: Ratatui's `Table`,
`Sparkline` and `Paragraph`; Textual's `DataTable`, `Sparkline`, `Log` and
`Label`; Termite's `Table`, `Sparkline`, `LogView` and labels in Rust and
`DataTable`, `Sparkline`, `Log` and `Label` in Python. Textual has no line
chart, so all four dashboards use a sparkline. The Ratatui and Termite Rust
apps are Cargo projects with an empty `[workspace]` and their own lockfiles,
and the root workspace excludes `benchmarks`, so
`tests/verify_dependency_profiles.py` keeps passing. Textual is pinned in
`requirements.txt` and installed into a virtual environment under the target
directory; nothing downloaded is committed.

The runner (`benchmarks/compare/run.py`) uses `pty.fork`, sets the window
size in the child before `exec`, answers cursor-position and
primary-attribute queries, sends one key per step and reads until the output
has been quiet for 100 ms. A frame's time is from writing the key to the last
byte before that silence, which includes input decoding, the app's update,
rendering and the write, but not the silence itself. Peak memory comes from
`wait4`'s `ru_maxrss`. Each case runs three times and the medians are kept.
This measures what a user waits for and needs no hooks inside any framework;
its limit is resolution, since frames faster than the PTY round trip all
look alike. The criterion suite covers Termite's own internals in finer
detail.
