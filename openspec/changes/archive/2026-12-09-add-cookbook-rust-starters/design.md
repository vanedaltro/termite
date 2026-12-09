# Design: Rust cookbook starters

## One shape for every starter

Every starter is an immediate-mode app split the same way. `App` holds all
state; `App::update(Option<ImmediateEvent>) -> Flow` applies one event and
`App::draw(&mut Frame)` paints the whole screen from the state. Neither
touches the terminal. `run(&mut ImmediateTerminal, &mut App)` is the loop:
draw, `next_event(timeout)`, update. A timed-out wait reaches `update` as
`None`, which is where periodic work happens (the log viewer polls its
file, the dashboard takes a sample). `main.rs` only parses arguments,
opens a live terminal, runs the loop and closes the terminal before
reporting an error.

Immediate mode was chosen over the retained API because the whole app is
then ordinary Rust that a reader can follow top to bottom, the state is
plain data the tests can inspect, and the same code paints in a headless
terminal. The dashboard still uses Termite's data widgets (`LineGauge`,
`Sparkline`, `ChartPresentation`), and the other starters use `Block`,
`List`, `Tabs`, `Paragraph` and `Clear`.

## Tests drive the real loop step

Tests open `ImmediateTerminal::headless`, queue input with `inject` and
drain it with `next_event(Duration::ZERO)` into `App::update`, which is
exactly what `run` does, then draw and compare with `assert_snapshot!`.
Nothing waits a fixed time:

- the log viewer appends to its file and calls `update(None)`;
- the file manager and git client build scratch trees and repositories
  with fixed contents; the repository also fixes names, emails and dates
  and ignores global and system git configuration (`GIT_CONFIG_GLOBAL`,
  `GIT_CONFIG_NOSYSTEM`, `LC_ALL=C`), so commit hashes are stable;
- the chat client's `App` talks to a `Transport` trait, so most tests use
  an in-process mock and post the server's replies with
  `ImmediateTerminal::post`; one test uses the real loopback server and
  waits on `next_event` with a deadline;
- the dashboard's `Simulated` source depends only on the sample number.

Paths in titles are shown relative to the start directory with `/`
separators, so snapshots match on Windows too.

## Template placeholders

Only `Cargo.toml` (`{{project-name}}`) and the README carry placeholders.
The library has a fixed name per starter (`[lib] name = "log_viewer"`), so
`main.rs` and the tests `use log_viewer::...` whatever the project is
called, and the sources stay plain Rust that `rustfmt` can format in the
repository. The generated workflow keeps `${{ matrix.os }}` inside
`{% raw %}` markers, as the widget template does.

## Safety in the starters

The file manager never deletes or replaces without a confirmation whose
only accepting key is `y`; deleting removes files and empty directories
only, copying handles files only, and new directory names must be a
single plain path component. The git client runs only `status`, `log`,
`diff` and `show` with `GIT_OPTIONAL_LOCKS=0`, and pins output-format
settings on the command line so its parsers do not depend on the user's
configuration. The chat client binds its server to `127.0.0.1` only.

## Checking out of tree

`tests/verify_cookbook.py` mirrors `tests/verify_widget_template.py`: it
copies each starter outside the repository, expands the placeholders,
drops `cargo-generate.toml`, points `termite-tui` at `crates/termite`,
copies the workspace lockfile and runs format, Clippy and tests with
`CI=true`, so a missing or changed snapshot fails. All starters share one
target directory, so the `cookbook` CI job compiles Termite once. The job
runs on Ubuntu with Rust 1.88 (the MSRV), like the widget-template job;
each starter's own workflow covers Linux, macOS and Windows after it is
generated. `--record` records snapshots back into the starters for review.
