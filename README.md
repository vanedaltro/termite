# Termite

Termite is a Rust terminal UI runtime with C, C++, Python, Go, and Lua bindings. Build interactive dashboards, forms, editors, and data browsers from the same runtime. [Development roadmap](openspec/roadmap.md)

## Quick start

A view is a tree of keyed nodes. Submit it to a session, draw, and poll for
events. This counter is [`crates/termite/examples/quickstart.rs`](crates/termite/examples/quickstart.rs):

```rust
use std::time::Duration;
use termite::{Error, Event, Node, Session, Theme};

fn view(count: i64) -> Node {
    let buttons = vec![Node::button(4, "[-]", 1), Node::button(5, "[+]", 2)];
    let label = Node::label(2, format!("Count: {count}"));
    Node::column(1, vec![label, Node::row(3, buttons)])
}

fn main() -> Result<(), Error> {
    let mut session = Session::live(Theme::default())?;
    let mut count = 0;
    session.submit(view(count))?;
    loop {
        session.draw()?;
        match session.poll(Duration::from_millis(250))? {
            Event::Action(1) => count -= 1,
            Event::Action(2) => count += 1,
            Event::Quit => break,
            _ => continue,
        }
        session.submit(view(count))?;
    }
    session.close()
}
```

```sh
cargo run --locked -p termite-tui --example quickstart
```

Tab moves between the buttons, Enter presses one, and Escape exits. The
same counter in Python, using the [`termite_tui`](bindings/python) package
from the [source installation guide](docs/install.md#python):

```python
from termite_tui import EventKind, Kind, Node, Session


def view(count):
    return [
        Node(1, Kind.COLUMN), Node(2, Kind.LABEL, 0, f"Count: {count}"),
        Node(3, Kind.ROW, 0), Node(4, Kind.BUTTON, 2, "[-]", 1),
        Node(5, Kind.BUTTON, 2, "[+]", 2),
    ]


with Session() as session:
    count = 0
    session.submit(view(count))
    while True:
        session.draw()
        event = session.poll(250)
        if event.kind == EventKind.QUIT:
            break
        if event.kind == EventKind.ACTION:
            count += {1: -1, 2: 1}.get(event.action, 0)
            session.submit(view(count))
```

The full counters, with a headless replay mode, are in
[C](examples/c/counter.c), [C++](examples/cpp/counter.cpp),
[Python](examples/python/counter.py), [Lua](examples/lua/counter.lua),
and [Go](bindings/go/examples/counter/main.go). The
[installation guide](docs/install.md) builds and runs each of them.

## What's new in Milestone 6

Milestone 6 covers the terminal UI feature catalog of Textual 8.2.8. The
[support matrix](docs/support-matrix.md) links each feature to its checks.

- Floating select menus with type-to-search, optional borders and a clearable value.
- Tooltips, timed notification toasts, and loading covers over any component.
- A progress bar with color gradients and separate percentage and ETA slots.
- Large digits, horizontal and vertical rules, and a header clock.
- Field completion from your own provider, accepted with the Right arrow.
- Field restrictions for integers, numbers, patterns and maximum length.
- Cursor-line and matching-bracket highlighting in the editor, plus grammar-based syntax profiles with the optional `syntax` feature.
- Stylesheet transitions, breakpoints, keymaps, fuzzy command search and color policies such as `NO_COLOR`.
- All six APIs pass the same shared replays, and the dependency graph contains no Ratatui.

## Screenshot gallery

These captures show frames rendered by Termite's bundled examples.

### Example apps

Four standalone examples show complete application layouts built only from public APIs. Each one runs interactively in a terminal and exports a fixed frame with `--svg`, so the captures below are the same on every run. [Run the example apps](#run-the-example-apps)

#### Tool launcher

A Braille drawing beside styled header text with underlined links, a row of recently used tools with large Digits indices, two bordered recommendation cards with right-aligned tags and wrapped descriptions that mix bold and colored spans, and an item grid whose column count follows the terminal width. The body scrolls with its own scrollbar, and the footer lists the key bindings with grouped hints. Arrow keys, Tab or a click select a card.

![Termite tool launcher with a ringed-planet Braille emblem, three recent tools with large indices, two recommended tools and a grid of instrument cards](docs/screenshots/app-launcher.png)

#### Request console

A floating method select, a URL field, a gradient progress bar and a Send button above a collection tree with colored method prefixes. The request panel holds tabs with an animated tab track, a header table with alternating row colors, and a key field whose completion provider fills both the dimmed inline completion and a suggestion list below it. The response panel shows a read-only, line-numbered JSON document with lexical colors and a highlighted cursor line, a status row with a checkbox and a second select, and a styled border title and subtitle. No request is sent; the response is fixed text.

![Termite request console with a collection tree, a header table, a key field with suggestions, and a line-numbered JSON response](docs/screenshots/app-requests.png)

#### Database monitor

Five bordered stat panels with colored values, a one-row sparkline with per-sample colors, tabs with a tab track, four Braille line charts with tick-labelled time and value axes and overlay legends, and a job table with styled cells. The data comes from fixed formulas and a seeded generator.

![Termite database monitor with five stat panels, a load strip, four Braille time-series charts and a job table](docs/screenshots/app-monitor.png)

#### Calculator

A working calculator: a right-aligned Digits display above a stylesheet-styled grid of buttons, with a double-width zero and colored function and operator keys. It accepts mouse clicks and the keyboard (digits, `.`, `+ - * /`, `=` or Enter, `c`, `n` for +/-, `%` and Backspace).

![Termite calculator showing 355 ÷ 113 = 3.14159292035 above a grid of purple, dark and orange buttons](docs/screenshots/app-calculator.png)

### Array 07 field notes

A scrollable observation log with content-sized cards, wrapped text, and a retained scroll position as entries are appended. The stream layout uses the shared runtime available to all six language APIs.

![Termite field log with timestamped observation cards and an independent scrollbar](docs/screenshots/showcase-notes.png)

### Array 07 signal monitor

A two-series chart and a custom trace share the dashboard's 2 × 4 Braille subcell renderer. The chart includes axes and a legend. The example runs in a live terminal and exports the same logical frame as SVG.

![Termite signal dashboard with three metrics, a two-series Braille chart, and a custom Braille trace](docs/screenshots/showcase-signals.png)

### Array 07 control deck

An open floating select with type-to-search, a tooltip on the uplink status line, a timed notification toast, and a loading cover over the archive panel. The uplink panel shows a Digits clock, a dashed rule, and a progress bar with a three-color gradient and a percentage slot. The export replays a fixed hover and keypress on the session clock, so it is the same on every run.

![Termite control deck with an open station list, a large digital clock, a gradient progress bar with a tooltip, a loading indicator over the archive panel, and an "Uplink started" toast](docs/screenshots/showcase-controls.png)

### Array 07 calibration editor

A line-numbered Rust document with the built-in Rust lexical colors and highlighted cursor line and matching bracket. The command field shows a completion from the example's provider, and the gain field accepts only integers. The scene needs no optional features.

![Termite editor with highlighted Rust source, a highlighted cursor line and bracket pair, a command field with a dimmed completion, and an integer gain field](docs/screenshots/showcase-editor.png)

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

## Run the example apps

```sh
cargo run --locked -p termite-tui --example launcher
cargo run --locked -p termite-tui --example requests
cargo run --locked -p termite-tui --example monitor
cargo run --locked -p termite-tui --example calculator
```

Press Escape to exit any app; `q` also exits the launcher, monitor and
calculator. In the request console, Right accepts the key field's completion
and Right or a click opens a collection folder. Add `--svg` to export a fixed
frame to standard output: 120 × 40 for the launcher and request console,
150 × 52 for the monitor and 78 × 29 for the calculator.

## Run the Array 07 showcase

```sh
cargo run --locked -p termite-tui --example showcase -- notes
cargo run --locked -p termite-tui --example showcase -- signals
cargo run --locked -p termite-tui --example showcase -- controls
cargo run --locked -p termite-tui --example showcase -- editor
```

In the field notes scene, use the mouse wheel to scroll and press `a` to
append a sample entry. In the control deck, press Enter to open the station
list, type to jump to a station, and hover the uplink status line for its
tooltip. In the editor, Tab moves between the document and fields, and Right
accepts a command completion. Press Escape to exit any scene. Add `--svg`
after a scene name to export a 94 × 24 logical frame to standard output.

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
