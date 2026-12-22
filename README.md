# Termite

Termite is a Rust terminal UI runtime with C, C++, Python, Go, and Lua bindings. Build interactive dashboards, forms, editors, and data browsers from the same runtime. [Development roadmap](openspec/roadmap.md)

**Website:** [vanedaltro.github.io/termite](https://vanedaltro.github.io/termite/) has the
gallery, quick starts for all six languages, a step-by-step
[tutorial](https://vanedaltro.github.io/termite/tutorial.html), rendered guides, the
[API reference](https://vanedaltro.github.io/termite/api/index.html) for Rust (the crates are also
on [docs.rs](https://docs.rs/termite-tui)),
[Python](https://vanedaltro.github.io/termite/api/python/index.html),
[Go](https://vanedaltro.github.io/termite/api/go/index.html),
[C](https://vanedaltro.github.io/termite/api/c/index.html) and
[C++](https://vanedaltro.github.io/termite/api/cpp/index.html), and a
[search](https://vanedaltro.github.io/termite/search.html) over all of it.

## Quick start

A view is a tree of keyed nodes. Submit it to a session, draw, and poll for
events. This counter is [`crates/termite/examples/quickstart.rs`](crates/termite/examples/quickstart.rs):

<!-- snippet: crates/termite/examples/quickstart.rs -->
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
        let routed = session.poll_interaction(Duration::from_millis(250))?;
        match routed.map(|routed| routed.outcome) {
            Some(Event::Action(1)) => count -= 1,
            Some(Event::Action(2)) => count += 1,
            Some(Event::Quit) => break,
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
same counter runs in every binding. Build the shared library once with
`cargo build --locked -p termite-tui-ffi`, then run a command below from
the repository root.

<details>
<summary>Python</summary>

<!-- snippet: examples/python/quickstart.py -->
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

```sh
TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
    python3 examples/python/quickstart.py
```

The [`termite_tui`](bindings/python) package loads the library named by
`TERMITE_LIBRARY` (use `libtermite_ffi.so` on Linux and `termite_ffi.dll` on Windows).
Install the released package with `pip install termite-tui`, whose wheels
bundle the library; `just wheel` builds such a wheel locally. To install it
from a source archive, see the
[Python installation guide](docs/install.md#python).

</details>

<details>
<summary>Go</summary>

<!-- snippet: bindings/go/examples/quickstart/main.go -->
```go
package main

import (
	"fmt"
	"os"
	"time"

	"github.com/vanedaltro/termite/bindings/go"
)

func view(count int64) []termite.Node {
	return []termite.Node{
		{Key: 1, Kind: termite.Column, Parent: termite.Root},
		{Key: 2, Kind: termite.Label, Parent: 0, Text: fmt.Sprintf("Count: %d", count)},
		{Key: 3, Kind: termite.Row, Parent: 0},
		{Key: 4, Kind: termite.Button, Parent: 2, Text: "[-]", Action: 1},
		{Key: 5, Kind: termite.Button, Parent: 2, Text: "[+]", Action: 2},
	}
}

func run(session *termite.Session) error {
	var count int64
	if err := session.Submit(view(count)); err != nil {
		return err
	}
	for {
		if err := session.Draw(); err != nil {
			return err
		}
		event, err := session.Poll(250 * time.Millisecond)
		if err != nil || event.Kind == termite.Quit {
			return err
		}
		if event.Kind == termite.Action {
			count += map[uint64]int64{1: -1, 2: 1}[event.Action]
			if err := session.Submit(view(count)); err != nil {
				return err
			}
		}
	}
}

func main() {
	session, err := termite.OpenLive()
	if err == nil {
		err = run(session)
		if closeErr := session.Close(); err == nil {
			err = closeErr
		}
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
```

```sh
(cd bindings/go && CGO_CFLAGS="-I$PWD/../../crates/termite-ffi/include" \
    CGO_LDFLAGS="-L$PWD/../../target/debug -Wl,-rpath,$PWD/../../target/debug" \
    go run ./examples/quickstart)
```

The [Go module](bindings/go) uses cgo, so a C compiler is required.
Its `termite-install` command downloads and verifies the matching prebuilt
library and prints the cgo settings; Homebrew, vcpkg and LuaRocks packages
cover C, C++ and Lua ([prebuilt packages](docs/install.md#prebuilt-packages)).
To install it from a source archive, see the
[Go installation guide](docs/install.md#go).

</details>

<details>
<summary>C++</summary>

<!-- snippet: examples/cpp/quickstart.cpp -->
```cpp
#include "termite.hpp"

#include <array>
#include <iostream>
#include <string>
#include <string_view>

using namespace std::chrono_literals;

static TermiteNode node(uint32_t kind, uint64_t key, uint32_t parent,
                        std::string_view text = {}, uint64_t action = 0) {
    return {key, action, reinterpret_cast<const uint8_t *>(text.data()),
            static_cast<uint32_t>(text.size()), parent, kind, 0, {}};
}

static void submit(termite::Session &session, int64_t count) {
    auto label = "Count: " + std::to_string(count);
    std::array nodes{
        node(TERMITE_COLUMN, 1, UINT32_MAX), node(TERMITE_LABEL, 2, 0, label),
        node(TERMITE_ROW, 3, 0), node(TERMITE_BUTTON, 4, 2, "[-]", 1),
        node(TERMITE_BUTTON, 5, 2, "[+]", 2),
    };
    session.submit(nodes);
}

int main() try {
    auto session = termite::Session::live();
    int64_t count = 0;
    submit(session, count);
    while (true) {
        session.draw();
        auto event = session.poll(250ms);
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_ACTION) {
            count += event.action == 2 ? 1 : -1;
            submit(session, count);
        }
    }
    session.close();
    return 0;
} catch (const termite::Error &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
```

```sh
c++ -std=c++20 -I crates/termite-ffi/include -I bindings/cpp examples/cpp/quickstart.cpp \
    -L target/debug -ltermite_ffi "-Wl,-rpath,$PWD/target/debug" -o target/debug/cpp-quickstart \
    && target/debug/cpp-quickstart
```

[`termite.hpp`](bindings/cpp/termite.hpp) wraps the C API in an RAII
session that throws `termite::Error`.
To install it from a source archive, see the
[C++ installation guide](docs/install.md#c-and-c).

</details>

<details>
<summary>Lua</summary>

<!-- snippet: examples/lua/quickstart.lua -->
```lua
local termite = require("termite")
local session <close> = termite.open(false)
local count = 0

local function submit()
    -- parent is the 1-based index of the parent node in this array.
    session:submit({
        {key = 1, kind = termite.COLUMN},
        {key = 2, kind = termite.LABEL, parent = 1, text = "Count: " .. count},
        {key = 3, kind = termite.ROW, parent = 1},
        {key = 4, kind = termite.BUTTON, parent = 3, text = "[-]", action = 1},
        {key = 5, kind = termite.BUTTON, parent = 3, text = "[+]", action = 2},
    })
end

submit()
while true do
    session:draw()
    local event, action = session:poll(250)
    if event == termite.QUIT then break end
    if event == termite.ACTION then -- a button was pressed
        if action == 1 then count = count - 1 end
        if action == 2 then count = count + 1 end
        submit()
    end
end
```

```sh
cc -std=c11 -shared -fPIC -I crates/termite-ffi/include $(pkg-config --cflags "${LUA_PKG_CONFIG:-lua5.4}") \
    bindings/lua/termite.c $(pkg-config --libs "${LUA_PKG_CONFIG:-lua5.4}") -L target/debug -ltermite_ffi \
    "-Wl,-rpath,$PWD/target/debug" -o target/debug/termite.so \
    && LUA_CPATH='target/debug/?.so' "${LUA:-lua5.4}" examples/lua/quickstart.lua
```

The `termite` module is [a C extension](bindings/lua/termite.c) for Lua 5.4 and 5.5,
published as the `termite-tui` rock.
With Homebrew Lua, set `LUA` and `LUA_PKG_CONFIG` as the guide describes.
To install it from a source archive, see the
[Lua installation guide](docs/install.md#lua).

</details>

<details>
<summary>C</summary>

<!-- snippet: examples/c/quickstart.c -->
```c
#include "termite.h"

#include <stdio.h>

static TermiteStatus submit(TermiteHandle session, long long count) {
    char label[32];
    int length = snprintf(label, sizeof label, "Count: %lld", count);
    TermiteNode nodes[] = {
        {.key = 1, .parent = UINT32_MAX, .kind = TERMITE_COLUMN},
        {.key = 2, .parent = 0, .kind = TERMITE_LABEL,
         .text = (const uint8_t *)label, .text_length = (uint32_t)length},
        {.key = 3, .parent = 0, .kind = TERMITE_ROW},
        {.key = 4, .parent = 2, .kind = TERMITE_BUTTON, .action = 1,
         .text = (const uint8_t *)"[-]", .text_length = 3},
        {.key = 5, .parent = 2, .kind = TERMITE_BUTTON, .action = 2,
         .text = (const uint8_t *)"[+]", .text_length = 3},
    };
    return termite_submit(session, nodes, 5);
}

int main(void) {
    TermiteHandle session;
    if (termite_abi_version() >> 16 != 1 || termite_open(0, 0, 0, &session) != TERMITE_OK)
        return 1;
    long long count = 0;
    TermiteStatus status = submit(session, count);
    while (status == TERMITE_OK) {
        TermiteEvent event;
        if ((status = termite_draw(session)) != TERMITE_OK) break;
        if ((status = termite_poll(session, 250, &event)) != TERMITE_OK) break;
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_ACTION) {
            count += event.action == 2 ? 1 : -1;
            status = submit(session, count);
        }
    }
    TermiteStatus closed = termite_close(session);
    if (status == TERMITE_OK) status = closed;
    if (status != TERMITE_OK) fprintf(stderr, "Termite error %d\n", (int)status);
    return status == TERMITE_OK ? 0 : 1;
}
```

```sh
cc -std=c11 -I crates/termite-ffi/include examples/c/quickstart.c \
    -L target/debug -ltermite_ffi "-Wl,-rpath,$PWD/target/debug" -o target/debug/c-quickstart \
    && target/debug/c-quickstart
```

[`termite.h`](crates/termite-ffi/include/termite.h) is the stable C ABI
that every binding builds on.
To install it from a source archive, see the
[C installation guide](docs/install.md#c-and-c).

</details>

Each snippet is the file it names, kept in sync by
[`tests/verify_readme_snippets.py`](tests/verify_readme_snippets.py). The
full counters add a headless replay mode:
[C](examples/c/counter.c), [C++](examples/cpp/counter.cpp),
[Python](examples/python/counter.py), [Lua](examples/lua/counter.lua),
and [Go](bindings/go/examples/counter/main.go). The
[installation guide](docs/install.md) builds and runs each of them.

## Python apps with `termite_tui.app`

An idiomatic Python layer (since 0.4.0) sits on top of the same runtime:
compose widget classes, style them with stylesheets, react to typed
messages and let `run()` own the loop. Reactive changes reach the runtime as
keyed updates, so incrementing this counter repaints one cell.

<!-- snippet: examples/python/app_counter.py -->
```python
from termite_tui.app import App, ComposeResult, on, reactive
from termite_tui.widgets import Button, Label, Horizontal, Vertical, Footer


class Counter(App):
    CSS = "#value { color: $accent; }"          # Termite stylesheet syntax, also CSS_PATH
    BINDINGS = [("q", "quit", "Quit"), ("+", "increment", "Add")]
    count = reactive(0)

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label("0", id="value")
            with Horizontal():
                yield Button("-", id="dec")
                yield Button("+", id="inc")
        yield Footer()

    def watch_count(self, value: int) -> None:
        self.query_one("#value", Label).update(str(value))

    @on(Button.Pressed, "#inc")
    def action_increment(self) -> None:
        self.count += 1

    @on(Button.Pressed, "#dec")
    def decrement(self) -> None:
        self.count -= 1


if __name__ == "__main__":
    Counter().run()
```

```sh
TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
    python3 examples/python/app_counter.py
```

The [Python application guide](docs/python-apps.md) covers widgets, CSS,
reactive attributes, messages, bindings, screens, timers and headless
testing. `run()` drives the app with asyncio, so handlers can be
`async def` (each widget has its own message pump, so one awaiting handler
holds back only its own widget), `@work` runs async and thread workers with cancellation and
progress, `await push_screen_wait()` returns a modal's result, and
`async with app.run_test() as pilot` tests it all;
[`app_weather.py`](examples/python/app_weather.py) cancels stale lookups as
you type. [`examples/python/app_todo.py`](examples/python/app_todo.py) ports
the hand-written [`todo.py`](examples/python/todo.py) and draws the same
frames cell for cell, as the counter does with
[`counter_scene.py`](examples/python/counter_scene.py).
[`app_stopwatch.py`](examples/python/app_stopwatch.py) and
[`app_markdown_browser.py`](examples/python/app_markdown_browser.py) are
fresh takes on Textual's stopwatch tutorial and Markdown browser; the guide
compares their line counts with Textual's. Run any of them with
`just python-app app_stopwatch`. The low-level `Session` API stays available.

## Go apps with `tui/ui`

Go has the same model in the [`ui` package](docs/go.md)
(`github.com/vanedaltro/termite/bindings/go/tui/ui`): widget types with
string ids and classes composed by `Compose` methods, generic
`Reactive[T]` values that send keyed updates, typed messages that bubble to
`On[ButtonPressed]("#save", ...)` handlers, screens and modals with
`PushScreenWait`, bindings and actions, session-clock timers, goroutine
workers cancelled through their context, and a `tuitest.RunTest` pilot. Its
ports of the [counter](bindings/go/examples/ui_counter/main.go),
[to-do list](bindings/go/examples/ui_todo/main.go) and
[stopwatch](bindings/go/examples/ui_stopwatch/main.go) draw every frame of a
shared input script exactly as the Python apps do. The lighter `tui` package
underneath offers a node builder and an event channel, and
[`live_chart`](bindings/go/examples/live_chart/main.go) streams samples from
a producer goroutine.

To start a real app, copy a [cookbook starter](docs/cookbook.md): a log
viewer, a form wizard and a monitoring dashboard, as single-file
[Python apps](cookbook/python/README.md) for `pipx run` and as
[Go modules](cookbook/go/README.md) for `go run`, each with a headless test.

## What's new

**1.0.0: the first stable release.** From here the public API of every language follows semantic versioning: a 1.x release adds to it and never breaks it ([stability policy](docs/stability.md)). The API is the one of the release candidates, and the C ABI stays at 1.150. Upgrading from 0.7 needs a change only if you use the two deprecated Rust aliases removed in 1.0.0-rc.1. See the [changelog](CHANGELOG.md).

**1.0.0-rc.2: the second release candidate.** It fixes one bug: the browser transport's `refresh` and `disconnect` messages now reject unknown keys, like the other messages. The API is unchanged from 1.0.0-rc.1. See the [changelog](CHANGELOG.md).

**1.0.0-rc.1: the first release candidate.** The API is the one 1.0.0 will ship; a candidate changes only to fix bugs. It removes the two Rust aliases deprecated in 0.7 (`widget_api::Role` and `ImmediateTerminal::next_event_async`). See the [changelog](CHANGELOG.md).

**0.7.0: the last breaking release before 1.0.** Everything deprecated in 0.6 is removed, `Color` names the sixteen ANSI colors (`Color::White` and `Color::Cyan` now mean ANSI 7 and 6), `termite-render` types are opaque or `#[non_exhaustive]`, the scene protocol rejects unknown keys, Lua `parent` is 1-based and Python needs 3.11. Each change is listed with its migration in the [changelog](CHANGELOG.md).

**0.6.0: ready for 1.0.** The API is prepared for the 1.0 freeze: growable Rust types are `#[non_exhaustive]`, every language has a defined public surface checked in CI, errors carry details in every language, and deprecated APIs warned before 0.7 removed them. Upgrading from 0.5 needs small changes, each listed with its migration in the [changelog](CHANGELOG.md). New [cookbook starters](docs/cookbook.md) in Rust, Python and Go, and the website has API references for every language with search. See the [stability policy](docs/stability.md) for the road to 1.0.

**Milestone 10 (0.5.0): text handling and accessibility.** Width profiles, bidirectional text, line breaking, word movement, the screen-reader mode and the new palettes are opt-in.

- Unicode text: grapheme clusters everywhere text is measured, wrapped or edited, width profiles with a terminal probe and fallback table, cluster-aware editing with opt-in word movement, and opt-in UAX #14 line breaking ([text handling guide](docs/text-handling.md)).
- Bidirectional text: opt-in reordering of Arabic, Hebrew and Persian lines, a `direction` property and visual caret movement ([bidi](docs/text-handling.md#bidirectional-text)).
- Input methods: inline preedit in fields and editors, from the Kitty keyboard protocol in terminals and from the browser's input method in the browser and WebAssembly page ([input methods](docs/text-handling.md#input-methods)).
- Accessibility: a semantic tree, a terminal screen-reader mode, an ARIA mirror in the browser and WebAssembly painter, high-contrast and colourblind palettes, contrast checks and full reduced-motion coverage, in all six languages ([accessibility guide](docs/accessibility.md)). The manual screen-reader audit is still pending.

**Milestone 9 (0.5.0): immediate mode and third-party widgets.**

- [Immediate mode in Rust](#immediate-mode-in-rust): `ImmediateTerminal::draw(|frame| ...)` with a cell `Buffer`, `Layout` constraints and immediate widgets, plus a [Ratatui porting guide](docs/porting-from-ratatui.md).
- A semver-stable [widget contract](#third-party-widgets), a `cargo generate` template and two example widget crates; Python, Go and C publish widgets as scene-protocol `custom` nodes (ABI 1.138).
- [Benchmarks](#benchmarks) against Ratatui and Textual, with a 15% regression gate on every pull request.

**Hardening and distribution (0.5.0).**

- Prebuilt C libraries and wheels for Linux Arm64 and musl, Intel macOS and Windows on Arm, each with a pkg-config file.
- A Homebrew formula, a vcpkg overlay port and a LuaRocks rockspec attached to each release, and `termite-install` for Go ([prebuilt packages](docs/install.md#prebuilt-packages)).
- Eight cargo-fuzz targets ([fuzzing guide](docs/fuzzing.md)), checks in tmux, GNU Screen and xterm.js on every push ([terminal compatibility](docs/terminal-compatibility.md)), and `just preflight`.

**Milestone 8 (0.4.0): idiomatic Python, Go and async runtimes.**

- [`termite_tui.app`](#python-apps-with-termite_tuiapp): Textual-style Python apps with widgets, stylesheets, reactive attributes, workers and `run_test` pilots.
- The [Go `ui` package](#go-apps-with-tuiui) with the same model.
- A [wakeable event loop](#drive-it-from-async-code-and-other-threads) with an OS wait handle and a `tokio` feature.

**Milestone 7 (0.3.0): dashboard plots, Windows and Intel macOS.**

- Histograms, stacked and grouped bars, heatmaps, candlesticks, box plots, pie charts, axes, annotations, crosshair, zoom and pan, and big text.
- Native Windows support and a universal2 macOS wheel.

Milestone 6 covered the terminal UI feature catalog of Textual 8.2.8; the
[support matrix](docs/support-matrix.md) links each feature to its checks.
The [roadmap](openspec/roadmap.md) lists what comes next: the 1.0
stability work in Milestone 11.

## Screenshot gallery

These captures show frames rendered by Termite's bundled examples.

### Example apps

These standalone examples show complete application layouts built only from public APIs. Each one runs interactively in a terminal and exports a fixed frame with `--svg`, so the captures below are the same on every run. [Run the example apps](#run-the-example-apps)

#### Tool launcher

A Braille drawing beside styled header text with underlined links, a row of recently used tools with large Digits indices, two bordered recommendation cards with right-aligned tags and wrapped descriptions that mix bold and colored spans, and an item grid whose column count follows the terminal width. The body scrolls with its own scrollbar, and the footer lists the key bindings with grouped hints. Every card is a focusable container, so arrow keys, Tab or a click focus a card, the focused card scrolls into view, and Enter or Space launches it.

![Termite tool launcher with a ringed-planet Braille emblem, three recent tools with large indices, two recommended tools and a grid of instrument cards](docs/screenshots/app-launcher.png)

#### Request console

A floating method select, a URL field, a gradient progress bar and a Send button above a collection tree with colored method prefixes. The request panel holds tabs with an animated tab track, a header table with alternating row colors, and a key field whose completion provider fills both the dimmed inline completion and a suggestion list below it. The response panel shows a read-only, line-numbered JSON document with lexical colors and a highlighted cursor line, a status row with a checkbox and a second select, and a styled border title and subtitle. No request is sent; the response is fixed text.

![Termite request console with a collection tree, a header table, a key field with suggestions, and a line-numbered JSON response](docs/screenshots/app-requests.png)

#### System monitor

A btop-style showcase that uses the chart features together over a seeded simulation driven by the session clock: a big-digit clock and CPU, memory and network headlines, an interactive CPU history with a crosshair tooltip, zoom and pan, a dashed 90% alert line and the load average on a second Y axis, a live network chart that each second's sample is appended to, a per-core heatmap over time, stacked memory bars, a latency histogram, per-endpoint box plots and a process table. Breakpoint classes collapse panels on narrow or short terminals, `--no-color` shows the pattern fallbacks, and the same code runs in the website's WebAssembly playground. A Python port in [`examples/python/monitor.py`](examples/python/monitor.py) drives the same dashboard through the scene protocol. Run it with `just app system_monitor`.

![Termite system monitor with a big-digit clock and CPU, memory and network headlines, an interactive CPU chart with a crosshair tooltip and a 90% alert line, a live network chart, a per-core heatmap, stacked memory bars, a latency histogram, box plots and a process table](docs/screenshots/app-system-monitor.png)

#### Database monitor

Five bordered stat panels with colored values, a one-row sparkline with per-sample colors, tabs with a tab track, four Braille line charts with tick-labelled time and value axes and overlay legends, and a job table with styled cells. The data comes from fixed formulas and a seeded generator.

![Termite database monitor with five stat panels, a load strip, four Braille time-series charts and a job table](docs/screenshots/app-monitor.png)

#### Bars, histogram and heatmaps

A service report with grouped requests by region, a stacked error budget whose negative values stack downward, a 100% horizontal traffic mix, a latency histogram, an hourly load heatmap and a half-block deploy calendar. Bar ends use eighth blocks. `--no-color` shows the fallback: fill patterns for bar series and shade glyphs for the heatmaps.

![Termite service report with grouped and stacked bar charts, a horizontal percent bar chart, a latency histogram, an hourly load heatmap and a deploy calendar](docs/screenshots/app-plots.png)

#### Live metrics

A big-digit clock and load headline above a chart whose X axis follows the newest sample with elapsed-time labels, and a rolling two-row sparkline. Each tick appends one point per series with `append_chart_points` instead of resubmitting the scene, so only the chart's changed cells reach the terminal. `--svg` exports a fixed frame.

![Termite live metrics with a big-digit clock and load percentage above a following Braille chart and a rolling sparkline](docs/screenshots/app-live.png)

#### SLO board

Two Braille charts with dashed SLO threshold lines, shaded warning bands, a dotted deploy marker and time-of-day ticks. Latency uses a logarithmic axis with SI tick labels and minor ticks; availability shares its chart with request rates on a logarithmic second Y axis, tagged `(L)` and `(R)` in the legend. Run it with `just app chart_axes`.

![Termite SLO board with a logarithmic latency chart crossed by a dashed 300 ms SLO line and a dotted deploy marker, and an availability chart with a 99.9% SLO line and a request rate on a right-hand log axis](docs/screenshots/app-chart-axes.png)

#### Calculator

A working calculator: a right-aligned Digits display above a stylesheet-styled grid of buttons, with a double-width zero and colored function and operator keys. It accepts mouse clicks and the keyboard (digits, `.`, `+ - * /`, `=` or Enter, `c`, `n` for +/-, `%` and Backspace).

![Termite calculator showing 355 ÷ 113 = 3.14159292035 above a grid of purple, dark and orange buttons](docs/screenshots/app-calculator.png)

#### Image viewer

An inline image fitted into a bordered panel. Kitty, iTerm2 and Sixel terminals show the real image; other terminals show half-block, quadrant or Braille cells, and `f` and `c` cycle the fit and the cell fallback. `cargo run --example image_viewer photo.png` opens a PNG or JPEG. The capture embeds the image over its cells, as SVG export does.

![Termite image viewer showing a dusk landscape with a sun over mountains and a lake in a rounded border](docs/screenshots/app-image-viewer.png)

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

### Array 07 split workspace

A station list beside an observation log and a console in resizable split panes. Drag a divider, or focus the split and use the arrow keys, Home and End; Enter or a double click on a divider collapses the station list. Pane limits keep each side readable, styled dividers show hover and focus, and the sizes scale with the terminal and survive keyed updates. The same `split` node reaches all six language APIs.

![Termite workspace with a station list beside an observation log and a console, separated by a highlighted vertical divider and a horizontal divider](docs/screenshots/showcase-split.png)

### Array 07 latency explorer

A p50 and p99 latency chart you can explore: hover or use the arrow keys to move a crosshair that snaps to the nearest sample and shows every series in a tooltip, zoom with the wheel or `+` and `-`, drag to pan, and press `0` to reset. Ticks follow the zoomed window, the readout follows the chart's events, and the chart keeps its view when the app resubmits it. The same `interactive` chart option reaches all six language APIs.

![Termite latency chart zoomed to 40 to 100 seconds with a vertical crosshair on a p99 burst, a tooltip listing p50, p99 and an alert, and a readout panel](docs/screenshots/showcase-explore.png)

### Array 07 relay market

Hourly candlesticks with hollow rising and filled falling bodies over dim volume bars, box plots of station latency computed from raw samples with Tukey whiskers and outliers, and a Braille donut whose two smallest slices merge into "Other". The candlestick and box plot are chart presentation datasets and the donut is a `pie` node, so all three reach the six language APIs; without color the pie switches to a distinct pattern per slice.

![Termite relay market with hourly candlesticks over volume bars, four latency box plots with outliers, and a donut chart with a legend of percentages](docs/screenshots/showcase-markets.png)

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

## Development tasks

The [`justfile`](justfile) collects the common commands. Install
[just](https://github.com/casey/just) (`brew install just` or
`cargo install just`), then run `just` to list every recipe:

```sh
just build            # build the workspace
just test             # run every Rust test
just snapshot-bindings # run the Python and Go snapshot tests
just replay           # replay all shared fixtures natively
just bench            # run the criterion frame benchmarks
just verify           # format check, tests, replay, specs, README snippets and docs references
just ci               # everything CI runs, including all six installed APIs
just gallery          # run the widget gallery
just app monitor      # run an example app: launcher, requests, monitor, system_monitor, calculator
just showcase editor  # run a showcase scene: notes, signals, controls, editor, split, explore, markets
just quickstart go    # run the quick start in rust, python, go, c, cpp or lua
just debug gallery    # run an example with full backtraces
just screenshots      # re-render the README screenshots
just site-serve       # build the website and serve it at http://localhost:8000/termite/
just wasm             # build the WebAssembly demos that site-serve then includes
```

Test your own app headless with snapshot assertions and a pilot that presses
keys, types and clicks: `assert_snapshot!(session, "name")` in Rust and
`termite_tui.testing.assert_snapshot` in Python store reviewable `.snap` files
and fail with a cell diff and a side-by-side HTML report. The
[testing guide](docs/testing.md) explains the format and update modes.

The website's source is in [`site/`](site): `just site` (or `python3 site/build.py`)
builds it into `_site/`, pulling every code sample from the example files and
failing on a missing file or a broken internal link. It also generates the
Python, Go, C and C++ API references from the docstrings, doc comments and
headers (the Go one only when a Go toolchain is found), and a search index
for the search box on every page; `just site-check` verifies both.

Set `GO`, `LUA`, `LUA_PKG_CONFIG` or `NODE_PATH` to point the recipes at
other toolchains; `just consumers` finds Homebrew's `lua@5.4` by itself.

## Run the example apps

```sh
cargo run --locked -p termite-tui --example launcher
cargo run --locked -p termite-tui --example requests
cargo run --locked -p termite-tui --example monitor
cargo run --locked -p termite-tui --example system_monitor
cargo run --locked -p termite-tui --example calculator
```

Press Escape to exit any app; `q` also exits the launcher, monitor and
calculator. In the request console, Right accepts the key field's completion.
The collection tree starts with its folders open; Left closes the folder under
the cursor and Right opens it again. Add `--svg` to export a fixed
frame to standard output: 120 × 40 for the launcher and request console,
150 × 52 for the monitor, 120 × 44 for the system monitor and 78 × 29 for
the calculator. In the system monitor, Tab focuses the CPU chart (arrows move
its crosshair, `+` and `-` zoom, `h` and `l` pan, `0` resets), `s` sorts the
processes, Space pauses and `?` lists the keys.

## Run the Array 07 showcase

```sh
cargo run --locked -p termite-tui --example showcase -- notes
cargo run --locked -p termite-tui --example showcase -- signals
cargo run --locked -p termite-tui --example showcase -- controls
cargo run --locked -p termite-tui --example showcase -- editor
cargo run --locked -p termite-tui --example showcase -- split
cargo run --locked -p termite-tui --example showcase -- explore
cargo run --locked -p termite-tui --example showcase -- markets
```

In the field notes scene, use the mouse wheel to scroll and press `a` to
append a sample entry. In the control deck, press Enter to open the station
list, type to jump to a station, and hover the uplink status line for its
tooltip. In the editor, Tab moves between the document and fields, and Right
accepts a command completion. In the split workspace, drag a divider, or use
the arrow keys, Home and End while the split has focus, and press Enter or
double-click the divider to collapse the station list. Press Escape to exit any scene. Add `--svg`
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

## Run in the browser with WebAssembly

The runtime also compiles for `wasm32-unknown-unknown`. With the `web`
feature, `termite::browser::BrowserPage` answers the browser transport's
packets inside the page, so the same page painter shows a session that runs
entirely in the browser, with no server. The
[playground](https://vanedaltro.github.io/termite/playground.html) runs the
system monitor, the calculator, the quick-start counter and the tutorial
to-do list this way.
Try them locally:

```sh
just wasm         # build crates/termite-web for wasm32-unknown-unknown
just site-serve   # then open http://localhost:8000/termite/playground.html
```

[WebAssembly guide](docs/webassembly.md)

## Inspect a running app

Run any Termite application with `TERMITE_DEVTOOLS=1` to start the live
inspector. Press F12 in the terminal to outline and name the component under
the mouse. When the `devtools` feature is built in (the C library includes
it), open the inspector URL in a browser to browse the component tree, see
which stylesheet rules style a component, follow the event log and frame
timings, and edit the stylesheet while the app runs. The inspector listens
only on 127.0.0.1 behind a random token and stays off unless you turn it on.
[Live inspector guide](docs/devtools.md)

## Drive it from async code and other threads

A session can wake up for other threads and other event loops. Any thread
can wake a blocked poll or post a tagged message (with an optional JSON or
text payload) back to the UI thread, `next_deadline` says how long a loop
may sleep, and an opt-in wait handle (a file descriptor on Unix, an event
`HANDLE` on Windows) lets asyncio, epoll or `WaitForMultipleObjects` wait on
the session next to their own sources. Rust gets an executor-agnostic
`next_event` future and event stream, and the `tokio` feature adds
`AsyncSession`, whose spawned tasks post their results to the UI loop:

```sh
just async-dashboard   # Tokio tasks time real HTTP requests to a loopback server in a live chart
```

C, C++, Python, Go and Lua wrap the same calls.
[Async and event-loop guide](docs/async.md)

## Immediate mode in Rust

Rust applications can also own their loop and redraw every frame, as in
Ratatui: `ImmediateTerminal::draw(|frame| ...)` hands over a `Frame` with a
cell `Buffer`, `Layout` constraints and immediate widgets, and Termite
still diffs the cells and writes only what changed. Retained nodes draw
into a frame region, and `Node::immediate` puts an immediate region in a
retained view.

```sh
just immediate-demo   # tabs, gauges, a sparkline, a list and a chart, redrawn every frame
```

[Immediate-mode guide](docs/immediate-mode.md) ·
[Porting from Ratatui](docs/porting-from-ratatui.md)

## Cookbook starters

Six starter apps to copy with `cargo generate`, each a small, commented
immediate-mode program with snapshot tests and CI: a log viewer, a form
wizard, a file manager, a chat client, a monitoring dashboard and a
read-only git client. The log viewer, form wizard and dashboard also come
as [Python](cookbook/python/README.md) and [Go](cookbook/go/README.md)
starters for `pipx run` and `go run`.

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/file-manager --name my-files
```

[Cookbook guide](docs/cookbook.md)

## Benchmarks

`criterion` benchmarks in [`crates/termite-bench`](crates/termite-bench) measure
frame time, heap allocations and bytes written to the terminal per frame for
full redraws, label updates, 100,000-row tables and logs, live chart pushes,
large stylesheets and scenes sent as JSON. CI compares every pull request with
its base branch and fails on a regression beyond 15%. A separate harness in
[`benchmarks/compare`](benchmarks/compare) drives the same small apps written
for Ratatui, Termite and Textual through a pseudo-terminal:

```sh
just bench            # the criterion suite
just bench-report     # frame time, allocations and terminal bytes per scenario
just bench-compare    # Ratatui, Termite (Rust and Python) and Textual side by side
```

The [benchmarks page](docs/benchmarks.md) has the method, the machine and
versions, the results, and where Termite is slower.

## Third-party widgets

A widget crate implements one trait, `termite::widget_api::CustomWidget`,
and the same widget draws in an immediate frame and mounts in a retained
view, with focus, events, stylesheet parts and state classes. Start from
the `cargo generate` template in `templates/termite-widget` and name the
crate `termite-widget-<name>`. Python, Go and C applications publish
widgets as scene-protocol `custom` nodes painted with drawing commands
(`termite_tui.widgets.CustomWidget` in Python, `ui.CustomWidget` in Go).

```sh
cargo run -p termite-widget-knob --example knob_mixer    # a rotary gauge crate
cargo run -p termite-widget-gantt --example gantt_plan   # a timeline crate
```

[Writing widgets](docs/writing-widgets.md)

## Verify the language bindings

The [source installation guide](docs/install.md) shows how to use a
chosen Termite revision from a separate project in each language.

```sh
cargo test --locked --workspace --all-targets
tests/verify-consumers.sh
# Verify a committed source archive using independent installs.
tests/verify-consumers.sh --installed HEAD
```

The conformance script needs Rust, C11 and C++20 compilers, Python 3.11+ with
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

The examples also run in real terminal software on every push: tmux, GNU
Screen and xterm.js in Chromium (`just real-terminals`). Graphical terminals
follow a [manual release checklist](docs/terminal-compatibility.md). Eight
[fuzz targets](docs/fuzzing.md) cover the scene protocol, stylesheets,
terminal input, Markdown, syntax highlighting, images, chart values and the
C ABI, and `just preflight` runs locally the checks that used to fail only in
CI.

The native API is in `crates/termite`. The foreign ABI and snapshot format are documented in [termite.h](crates/termite-ffi/include/termite.h). All bindings use the same ABI and require explicit or scoped session close. The C++, Python and Lua session APIs must run on their opening OS thread. The Go binding owns a dedicated thread.

Termite owns its terminal cell diffs and output adapters. It uses Crossterm for terminal I/O and supports optional Termina, Termion, and Termwiz profiles. The rendering crates use unicode-segmentation and unicode-width to measure text, and unicode-bidi and unicode-linebreak for bidirectional reordering and line breaking. Cargo metadata records dependency licenses.

The workspace's dependency graph contains no Ratatui crate: the optional `termite-ratatui-compat` adapter and the benchmark harness sit outside it. Milestone 6 verified the complete terminal UI feature catalog of Textual 8.2.8. The [support matrix](docs/support-matrix.md) links verified behavior to its checks and records platform coverage. The [OpenSpec release plan](openspec/changes/archive/2026-12-02-specify-upstream-feature-parity/proposal.md) tracks acceptance.

## License

Termite is licensed under either of the [Apache License, Version
2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option. The
bundled syntax highlighting queries come from Textual and keep their MIT
notice in
[`crates/termite/src/syntax_queries/NOTICE`](crates/termite/src/syntax_queries/NOTICE).

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in Termite by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions. See [CONTRIBUTING.md](CONTRIBUTING.md) to get started.
