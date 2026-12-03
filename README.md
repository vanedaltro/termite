# Termite

Termite is a Rust terminal UI runtime with C, C++, Python, Go, and Lua bindings. Build interactive dashboards, forms, editors, and data browsers from the same runtime. [Development roadmap](openspec/roadmap.md)

## Screenshot gallery

These captures show frames rendered by Termite's bundled examples.

### Array 07 field notes

A scrollable observation log with content-sized cards, wrapped text, and a retained scroll position as entries are appended. The stream layout uses the shared runtime available to all six language APIs.

![Termite field log with timestamped observation cards and an independent scrollbar](docs/screenshots/showcase-notes.png)

### Array 07 signal monitor

A two-series chart and a custom trace share the dashboard's 2 × 4 Braille subcell renderer. The chart includes axes and a legend. The example runs in a live terminal and exports the same logical frame as SVG.

![Termite signal dashboard with three metrics, a two-series Braille chart, and a custom Braille trace](docs/screenshots/showcase-signals.png)

[Run the Array 07 showcase](#run-the-array-07-showcase)

### Dashboard

Dock and grid layout, a keyboard-controlled theme switch, a background worker, and custom drawing. [Run the dashboard](#run-the-native-dashboard)

![Termite dashboard showing a theme button, timer, worker result, progress cells, and docked footer](docs/screenshots/dashboard.png)

### Interactive workspace

An editable field and keyboard shortcuts for the command palette, named screens, and help. [Run the workspace](#run-the-interactive-workspace)

![Termite workspace showing an editable field, Commands, Secondary, and Help buttons, and keyboard shortcuts](docs/screenshots/workspace.png)

### Rich content

Gallery **F1** shows styled markup, Markdown, logs, and structured values. [Run the gallery](#run-the-widget-gallery)

![Termite widget gallery showing styled markup, Markdown headings, a log, and structured session data](docs/screenshots/gallery-content.png)

### Editors

Gallery **F2** shows an input field, a syntax-highlighted Rust document, and collapsible read-only JSON.

![Termite widget gallery with a field, a line-numbered Rust editor, and read-only JSON](docs/screenshots/gallery-editors.png)

### Controls and data

Gallery **F3** shows checkboxes, radio buttons, a select control, a directory tree, and a data table.

![Termite widget gallery showing choices, directory entries, and a table with ID and Widget columns](docs/screenshots/gallery-controls.png)

### Visualizations

Gallery **F4** shows a chart, calendar, progress bar, sparkline, and custom cell drawing.

![Termite widget gallery with a line and scatter chart next to a February calendar, above progress and custom drawing](docs/screenshots/gallery-visuals.png)

## Run the Array 07 showcase

```sh
cargo run --locked -p termite-tui --example showcase -- notes
cargo run --locked -p termite-tui --example showcase -- signals
```

In the field notes scene, use the mouse wheel to scroll and press `a` to
append a sample entry. Press Escape to exit either scene. Add `--svg`
after either scene name to export a
94 × 24 logical frame to standard output.

## Run the foundation counter

```sh
cargo run --locked -p termite-tui --example counter
cargo run --locked -p termite-tui --example counter -- --headless
```

Tab and Shift+Tab select buttons, Enter activates them, and Escape or Ctrl+C exits. Headless mode replays a fixed sequence and prints semantic events and encoded styled frames.

## Run the native dashboard

```sh
cargo run --locked -p termite-tui --example dashboard
cargo run --locked -p termite-tui --example dashboard -- --headless
```

The dashboard exercises dock and grid layout, scrolling regions, custom drawing, owner-scoped updates, and a CSS-style accent switch. This dashboard implements [Milestone 2](openspec/changes/archive/2026-11-27-build-runtime-layout-and-styles/proposal.md).

## Run the interactive workspace

```sh
cargo run --locked -p termite-tui --example workspace
```

Use Ctrl+K for the command palette, Ctrl+H for keyboard help, and Escape to dismiss or exit. The [workspace protocol](docs/workspace-protocol.md) covers input reporting, scoped shortcuts, screens, and commands.

## Run the widget gallery

```sh
cargo run --locked -p termite-tui --example gallery
```

Use F1–F5 to switch between content, editors, controls, visuals, and motion.
Tab moves to a control and Escape exits. The gallery includes fields,
a syntax-highlighted editor, Markdown links, charts, a calendar, and
clock-driven transitions. Pass `-- --hyperlinks` to emit OSC 8 links
on terminals that support them. The [document protocol](docs/dashboard-protocol.md#content-choice-controls-and-motion)
covers capability discovery and use from all five foreign bindings.

## Run additional transport profiles

Use the `transport` example to try fixed and inline terminal viewports.
The optional `browser` feature runs the same session in Chromium, and
`termite-render` supports native Rust targets with an allocator.
[Terminal options and authoring](docs/transport-protocol.md) · [Browser transport](docs/browser-transport.md) · [Alloc-only rendering](docs/alloc-rendering.md)

## Verify the language bindings

The [source installation guide](docs/install.md) shows how to use a
chosen Termite revision from a separate project in each language.

```sh
cargo test --locked --workspace --all-targets
tests/verify-consumers.sh
# Verify a committed source archive using independent installs.
tests/verify-consumers.sh --installed HEAD
```

The conformance script needs Rust, C11 and C++20 compilers, Python 3.9+ with
`venv`, Go with cgo, pkg-config, and the Lua 5.4 interpreter and development
headers. It runs the counter in headless and live modes, compares the
[dashboard](docs/dashboard-protocol.md), [workspace](docs/workspace-protocol.md),
and [gallery](tests/fixtures/gallery-content.ndjson) replays across all six APIs,
and checks live terminal cleanup.

The `--installed` mode takes a commit or tag, defaulting to `HEAD`. It builds
from the committed source archive with separate source, build, install, and
consumer directories. Rust uses an independent Cargo project, C and C++
link through the install prefix, Python loads from a clean virtual
environment, Go builds an independent module with cgo, and Lua loads the
native module and authoring helper from installed search paths. The runner
removes the Cargo build directory before starting the replays. It also
rebuilds the ABI 1.0 foreign-language counters against their historical
headers and bindings and runs them with the candidate library. Use a clone
that includes the [ABI 1.0 foundation commit](https://github.com/vanedaltro/termite/tree/8a1fe877226a322fd0f538199b5d2c310c087dcc).

Set `GO`, `LUA`, `LUA_PKG_CONFIG`, `CC`, `CXX`, or `PYTHON` to select tools.
On macOS with Homebrew Lua 5.4, set `LUA` to the interpreter in that formula's
`bin` directory, `LUA_PKG_CONFIG=lua`, and `PKG_CONFIG_PATH` to its
`lib/pkgconfig` directory.

The native API is in `crates/termite`. The foreign ABI and snapshot format are documented in [termite.h](crates/termite-ffi/include/termite.h). All bindings use the same ABI and require explicit or scoped session close. The C++, Python and Lua session APIs must run on their opening OS thread. The Go binding owns a dedicated thread.

Termite owns its terminal cell diffs and output adapters. It uses Crossterm for terminal I/O and supports optional Termina, Termion, and Termwiz profiles. The rendering crates use unicode-segmentation and unicode-width to measure text. Cargo metadata records dependency licenses.

Milestone 6 requires a Ratatui-free dependency graph and verification of the complete terminal UI feature catalog of Textual 8.2.8. The [support matrix](docs/support-matrix.md) links verified behavior to its checks and records platform coverage. The [OpenSpec release plan](openspec/changes/archive/2026-12-02-specify-upstream-feature-parity/proposal.md) tracks acceptance.
