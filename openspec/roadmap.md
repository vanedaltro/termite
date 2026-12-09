# Termite development roadmap

Milestones 1–6 are complete; the [adoption roadmap](#adoption-roadmap) lists what comes next. **Milestone 6, the feature-parity release,** removed Ratatui from every Termite dependency profile and verified the documented terminal UI capabilities of Textual 8.2.8 through all six language APIs. The [feature-parity change](changes/archive/2026-12-02-specify-upstream-feature-parity/proposal.md) defines the scope, and its [pinned inventory](changes/archive/2026-12-02-specify-upstream-feature-parity/feature-inventory.md) links each capability to its acceptance cases.

## Delivered milestones

- **Foundation:** All six language APIs run the counter and pass the same styled-frame replay, staged consumer checks, and terminal lifecycle checks. [Foundation tasks](changes/archive/2026-11-27-establish-termite-foundation/tasks.md)
- **Runtime, layout, and styles:** The dashboard combines keyed and reactive updates, timers, workers, grid and dock layout, scrolling, themes, and clipped drawing. The native live dashboard and all six staged replays passed on x86-64 Linux and arm64 macOS. [Dashboard requirements](specs/dashboard-composition/spec.md) · [Dashboard tasks](changes/archive/2026-11-27-build-runtime-layout-and-styles/tasks.md)

- **Input and navigation.** The workspace demonstrates normalized input, capture, scoped shortcuts, screen stacks, modal focus, and command discovery. Linux and macOS passed the same six-language replay and live terminal checks. [Requirements](specs/input-and-navigation/spec.md) · [Milestone tasks](changes/archive/2026-11-27-build-input-and-navigation/tasks.md)

- **Content, widgets, and motion.** The interactive gallery covers editing, collections, visualizations, and animated geometry and colors. ABI 1.3 exposes the same content operations to the foreign bindings. Linux and macOS passed the 191-step replay across all six APIs and the live terminal checks. [Milestone tasks](changes/archive/2026-11-27-build-content-widgets-and-motion/tasks.md) · [Gallery requirements](specs/widget-gallery/spec.md)

- **Transports and authoring tools.** ABI 1.4 adds session options and terminal capabilities. The milestone includes fixed and inline terminal viewports, opt-in fullscreen backends, browser transport, alloc-only Rust, and shared replay, inspection, SVG export, stylesheet diagnostics, and composition. [Milestone tasks](changes/archive/2026-11-27-build-transports-and-authoring-tools/tasks.md) · [Verified profiles](changes/archive/2026-11-27-build-transports-and-authoring-tools/acceptance.md)

- **Feature-parity release.** Termite owns its terminal output, and no release profile resolves a Ratatui package. ABI 1.121 exposes the reconciled Textual 8.2.8 catalog to every binding. Rust, C, C++, Python, Go and Lua pass the same 194 replays with 11,014 replies on hosted Ubuntu and macOS, together with ABI 1.0 clients, live terminal, browser and alloc-only checks. [Support matrix](../docs/support-matrix.md) · [Release audit](changes/archive/2026-12-02-specify-upstream-feature-parity/release-audit.md#milestone-6-release-candidate) · [Release tasks](changes/archive/2026-12-02-specify-upstream-feature-parity/tasks.md)

- **Dashboard plots, Windows and Intel macOS (Milestone 7, 0.3.0).** Histograms, stacked and grouped bars, heatmaps, candlesticks, box plots, pie charts, chart axes and annotations, crosshair, zoom and pan, live series and big text, native Windows and the universal2 macOS wheel. The system-monitor showcase runs in Rust, Python and the WebAssembly playground, and 0.3.0 was published on 2026-12-06 (PRs #28, #30–#35, #37 and #38). [Milestone 7](#milestone-7-dashboard-plots-windows-and-intel-macos-030-delivered)

- **Idiomatic Python and async runtimes (Milestone 8, 0.4.0).** `termite_tui.app` gives Python Textual-style apps with an asyncio loop, workers and `run_test` pilots, checked with `mypy --strict`. The wakeable event loop (ABI 1.136) adds a thread-safe waker, an OS wait handle and a `tokio` feature, and Go has the `tui` layer. The stopwatch, to-do and Markdown browser proof apps and the application-layer website tutorial complete it (PRs #39–#42 and #43). [Milestone 8](#milestone-8-idiomatic-python-and-async-runtimes-040-delivered) · [Python guide](../docs/python-apps.md#example-apps)

- **Text handling and accessibility (Milestone 10, 0.5.0).** Grapheme clusters, width profiles with a probe and fallback table, cluster-aware editing, bidirectional text, input-method composition and UAX #14 line breaking; a semantic tree, a terminal screen-reader mode, a browser and WebAssembly ARIA mirror, accessible palettes, contrast checks and full reduced-motion coverage, in all six languages (ABI 1.139 to 1.147, PRs #59–#68, #70 and the closing documentation PR). Text-width measurements in the graphical terminals and the screen-reader audit remain manual. [Milestone 10](#milestone-10-text-handling-and-accessibility-050-delivered) · [Text guide](../docs/text-handling.md) · [Accessibility guide](../docs/accessibility.md)

## Development milestones

| Milestone | Depends on | Deliverable and completion evidence | OpenSpec work |
| --- | --- | --- | --- |
| Foundation | Foundation review | Interactive counter with matching actions and styled cells across all six languages, plus terminal lifecycle and consumer-install checks | [Foundation tasks](changes/archive/2026-11-27-establish-termite-foundation/tasks.md) |
| Runtime, layout, and styles | Foundation | Resizable dashboard with keyed updates, timers, workers, grid, docks, layers, scroll regions, themes, and custom drawing. Snapshots verify resize, clipping, and style precedence | [Milestone 2 implementation](changes/archive/2026-11-27-build-runtime-layout-and-styles/proposal.md) · [Runtime and compositor](changes/archive/2026-12-02-specify-upstream-feature-parity/tasks.md#2-extend-the-runtime-and-compositor) |
| Input and navigation | Runtime, layout, and styles | Workspace with keyboard and mouse routing, overlays, modal results, and a command palette. Interaction fixtures verify shortcut priority, hit testing, and focus restoration | [Input and navigation spec](specs/input-and-navigation/spec.md) |
| Content, widgets, and motion | Layout, styles, and navigation | Gallery with rich text, Markdown, logs, forms, trees, tables, editors, charts, canvas, calendar, and animation. Catalog checks cover widget behavior and a controlled clock verifies motion | [Gallery requirements](specs/widget-gallery/spec.md) · [Motion requirements](specs/styling-and-motion/spec.md) · [Milestone tasks](changes/archive/2026-11-27-build-content-widgets-and-motion/tasks.md) |
| Transports and authoring tools | Shared frame and input contracts | Inline and fixed viewports, supported terminal backends, browser transport, native Rust alloc-only rendering, inspection, and live stylesheet reload. Verify each with its documented platform or runtime profile | [Rendering and platforms](specs/rendering-and-platforms/spec.md) · [Developer tools](specs/developer-tools/spec.md) · [Verified profiles](changes/archive/2026-11-27-build-transports-and-authoring-tools/acceptance.md) |
| Feature-parity release | Applicable milestones above | Termite-owned terminal rendering with a Ratatui-free Cargo graph. The published support matrix links the complete pinned Textual TUI catalog to passing consumer tests and documents terminal fallbacks and host-specific profiles | [Release tasks](changes/archive/2026-12-02-specify-upstream-feature-parity/tasks.md#milestone-6-execution-order) |

## Adoption roadmap

Milestone 6 matched the features of Textual and Ratatui. The next goal is to make Termite the easier choice for people who already use them. Termite's remaining gaps are mostly about how it feels to use, not about missing widgets:

- **Python:** today's binding is a thin layer over the C interface. It uses integer node keys, an explicit `poll` loop and no async support.
- **Rust:** only the retained runtime is available, with no per-frame drawing.
- **Text:** grapheme clusters, bidirectional text and input-method composition still need to be handled (delivered on `main` by Milestone 10).
- **Ecosystem:** there are no third-party widgets yet.
- **Other gaps:** limited fuzzing and benchmarking, one-command installs only for Rust and Python, and no promise of API stability.

Each milestone below starts as its own OpenSpec change, with a proposal, design, spec deltas and tasks. It finishes with a proof application and the same cross-language replay, consumer, terminal and browser checks used by earlier milestones. Every addition to the C ABI and scene protocol is additive. Existing fixtures must replay byte-identically.

### Order and parallel tracks

| Milestone | Target release | Depends on | Track |
| --- | --- | --- | --- |
| 7. Dashboard plots, Windows and Intel macOS | 0.3.0 | Milestone 6 | Delivered |
| 8. Idiomatic Python and async runtimes | 0.4.0 | 7 | Delivered |
| 9. Rust immediate mode and third-party widgets | 0.5.0 | 7 | Delivered |
| H. Hardening and distribution | Every release | 7 | Continuous; starts now |
| 10. Text handling and accessibility | 0.5.0 (planned for 0.6.0) | 8 and 9 | Delivered |
| 11. Documentation, stability and 1.0 | 1.0.0 | 8–10 and H | Release |

Milestones 8 to 10 are delivered: Milestone 8 shipped in 0.4.0, and Milestones 9 and 10 shipped together in 0.5.0. Milestone 10's manual checks are listed in its section. The H track has no API dependencies, so fuzzing, benchmarks and extra build targets can proceed alongside it.

### Milestone 7: dashboard plots, Windows and Intel macOS (0.3.0, delivered)

- **Scope:**
  - Chart types: histograms, stacked and grouped bars, heatmaps, candlesticks, box plots, pie and donut charts.
  - Axis features: threshold lines and bands, log-scale axes, a second Y axis.
  - Interaction: a crosshair, zoom and pan.
  - Live data: rolling series that accept pushed points.
  - Big-digit text.
  - Native Windows support, and the universal2 macOS wheel.
- **Proof:** a system-monitor showcase in Rust and Python, plus a live WebAssembly demo on the website.
- **Exit (met):** every feature passes CI on Linux, macOS and Windows. 0.3.0 was published to crates.io, PyPI and GitHub Releases on 2026-12-06 (PRs #28, #30–#35, #37 and #38).

### Milestone 8: idiomatic Python and async runtimes (0.4.0, delivered)

- **Python application layer.** A new pure-Python package module, `termite_tui.app`, built on the existing binding:
  - Classes: `App` and `Widget` subclasses with a `compose()` method that yields children, and context managers for containers.
  - Keys: string keys and ids. Integer keys become an internal detail.
  - CSS: inline `CSS` and a `CSS_PATH` setting on the class, plus `classes` and `id` parameters.
  - `reactive` descriptors that re-render the affected subtree. They support `watch_*` and `validate_*` methods and computed values.
  - Events: `@on(Button.Pressed, "#save")` handlers, `on_mount` and `on_unmount`, key `BINDINGS` and actions.
  - Navigation: screens with `push_screen` and `pop_screen` that `await` a modal result.
  - Typed message classes for every widget outcome.
  - A `run()` call that owns the event loop. The low-level `Session` API stays supported underneath.
- **Async.**
  - **Python:** an asyncio-native loop. Handlers can be `async def`. `@work` workers support cancellation, thread workers and progress, and `call_later` and `set_interval` are available. This needs a non-blocking poll (a file descriptor or event handle to wait on) exposed through the C ABI.
  - **Rust:** a `tokio` feature (with an executor-agnostic core) that offers an async `Session::next_event`, spawned tasks that post messages back to the UI, and a `Stream` of input.
- **Go:** a lighter idiomatic layer with functional options, `context.Context` cancellation, channels for events and goroutine-safe message posting.
  - Follow-up after 0.4.0 (unreleased): the `ui` component layer brings Go to parity with the Python layer, with widget types, `Compose` methods, generic `Reactive[T]` values with keyed updates, bubbling typed messages with selector handlers, screens and modals with `PushScreenWait`, bindings and actions, session-clock timers, goroutine workers and a `tuitest.RunTest` pilot. Its counter, to-do and stopwatch ports draw every frame of shared input scripts exactly as the Python apps do. [Go guide](../docs/go.md) · [OpenSpec](changes/archive/2026-12-06-add-go-component-layer/tasks.md)
- **Testing:** `App.run_test()` returns the existing `Pilot`, so handlers and workers can be tested with `await pilot.click("#save")`.
- **Typing:** type hints and a `py.typed` marker, checked with `mypy --strict` in CI.
- **Proof:**
  - Port Textual's tutorial stopwatch app and two gallery apps (todo and markdown browser) to the new layer.
  - Compare line counts with the Textual originals in the docs.
  - The same apps' snapshots must match the scene-protocol versions cell for cell.
- **Exit (met):** delivered on 2026-12-06 in PRs #39 (Python application layer), #40 (wakeable event loop and `tokio` feature), #41 (Go layer), #42 (asyncio, workers and `run_test`) and #43 (proof apps and tutorial). Each was merged after CI passed on Linux, macOS and Windows.
  - Python tutorial: the website's start page and tutorial use only `termite_tui.app`.
  - Async tests: the asyncio, cancellation and worker tests (`tests/python/test_app_async.py`) run on Linux and macOS. On Windows they run with Python 3.9 and 3.13 on the `ProactorEventLoop`, with a thread waiting on the event `HANDLE`. The Go layer's cancellation and posting tests run under the race detector.
  - Tokio: `async_dashboard` streams responses from Tokio tasks into a live chart. In 0.4.0 the services are simulated, with a network-like delay and no real network. After 0.4.0 ([change](changes/archive/2026-12-06-fix-python-runtime-gaps/tasks.md)) the tasks fetch over real TCP: the example starts a small HTTP/1.1 JSON server on `127.0.0.1` and times each request with a hand-written `tokio::net` client, and `--url` fetches an external plain `http://` endpoint instead (no TLS). Its tests run the server and client over loopback in CI.
  - Proof apps: [`app_stopwatch.py`](../examples/python/app_stopwatch.py), [`app_todo.py`](../examples/python/app_todo.py) and [`app_markdown_browser.py`](../examples/python/app_markdown_browser.py) are written fresh. Their line counts are compared with Textual 8.2.8's examples in the [Python guide](../docs/python-apps.md#line-counts). Textual publishes no to-do tutorial, so its theme guide's `todo_app.py` is the closest match.
  - Equivalence: the counter and the to-do list draw the same frames, cell for cell, as the hand-written scene-protocol versions `counter_scene.py` and `todo.py`. The to-do list also matches the Rust tutorial's snapshots. The stopwatch and the Markdown browser are checked against stored snapshots at fixed sizes ([tests](../tests/python/test_app_snapshots.py)).
  - OpenSpec: [Python app layer](changes/archive/2026-12-05-add-python-app-layer/tasks.md) · [Event loop](changes/archive/2026-12-06-add-wakeable-event-loop/tasks.md) · [Asyncio](changes/archive/2026-12-06-add-python-asyncio/tasks.md) · [Go layer](changes/archive/2026-12-06-add-go-app-layer/tasks.md) · [Proof apps](changes/archive/2026-12-06-add-python-proof-apps/tasks.md)

### Milestone 9: Rust immediate mode and third-party widgets (0.5.0, delivered)

- **Immediate mode.** An `ImmediateTerminal` lets the application own its loop: `terminal.draw(|frame| { ... })` each frame.
  - `Frame` provides `area()`, `render_widget(widget, rect)`, `render_stateful_widget` and `set_cursor`, plus layout helpers (constraints and flex) on a `Buffer` of cells.
  - Termite still owns diffing, terminal output and capability fallbacks, so immediate mode gets the same rendering, colour policy, images and browser and WebAssembly output as the retained runtime.
  - Any retained Termite widget can be rendered into a `Frame`, and an immediate-mode region can be embedded in the retained tree.
  - **Delivered:** the `termite::immediate` module. `ImmediateTerminal` draws to a live terminal (fullscreen, inline or fixed, any backend) or headless, and `ImmediateRenderer` presents frames through a session a `BrowserPage` or browser host drives. `Frame` has `area()`, `buffer_mut()`, `render_widget`, `render_stateful_widget`, `set_cursor_position` and `render_node`; `Buffer` keeps wide glyphs whole; `Layout` takes `Length`, `Min`, `Max`, `Percentage`, `Ratio` and `Fill` with flex modes, margins and spacing. Termite's data widgets are immediate widgets, any retained node draws into a frame region through a private headless session, and `Node::immediate` embeds an immediate region in a retained view. Events reuse the session's input decoding, waker, posting and async `next_event`. Retained nodes drawn into a frame use cell rendering, so graphics-protocol images still need a retained view. No ABI change; Rust only. [Guide](../docs/immediate-mode.md) · [OpenSpec](changes/archive/2026-12-08-add-rust-immediate-mode/tasks.md)
- **Widget contract.** A documented, semver-stable `termite_widget` API (traits for rendering, measuring, handling events, state, and stylesheet parts) plus a `cargo generate` template and a naming convention (`termite-widget-*`). Scene-protocol custom widgets let foreign languages publish widgets drawn with the existing drawing commands.
  - **Delivered:** the `termite::widget_api` module (contract version 1, with a stability policy that lists what counts as breaking). `CustomWidget` covers rendering into a `Buffer`, measuring (minimum and preferred size), keys, pointer reports, pastes and focus, state through a shared `WidgetHandle`, state classes, stylesheet parts (`.<type>--<part>` children, or `PartStyles` in immediate mode) and placeholder accessibility metadata. One widget draws in an immediate `Frame` (`render_custom`, `dispatch`) and mounts in the retained tree (`Node::custom_widget`), where the session focuses it, routes its input and repaints it. Scene-protocol `custom` nodes (ABI 1.138) paint with drawing commands and report `custom_event` outcomes; Python subclasses `termite_tui.widgets.CustomWidget` and Go uses `ui.NewCustomWidget`. The template is `templates/termite-widget`. [Guide](../docs/writing-widgets.md) · [OpenSpec](changes/archive/2026-12-08-add-widget-contract/tasks.md)
- **Migration from Ratatui:** a porting guide that maps Ratatui concepts (Buffer, Layout, Widget, StatefulWidget) to Termite, and an optional `ratatui-compat` adapter crate, kept outside the default dependency profile so the Ratatui-free guarantee holds.
  - **Delivered:** the [porting guide](../docs/porting-from-ratatui.md) and `crates/termite-ratatui-compat` (`publish = false`), a separate Cargo workspace with its own lockfile. `TermiteBackend` implements Ratatui's `Backend` over an `ImmediateTerminal`, and `RatatuiWidget` draws Ratatui widgets into Termite frames. `tests/verify_dependency_profiles.py` checks that the crate stays outside the workspace, Termite's lockfile and every release profile; a CI job tests, lints and audits it with `cargo deny`.
- **Proof:**
  - Port a well-known Ratatui demo app, written fresh in the same spirit. **Delivered:** [`immediate_demo`](../crates/termite/examples/immediate_demo.rs) (tabs, gauges, a sparkline, a list, a chart and a retained table), checked in a PTY.
  - Publish two example community widgets from separate crates in the repository. **Delivered:** [`termite-widget-knob`](../crates/widgets/termite-widget-knob) (a rotary gauge) and [`termite-widget-gantt`](../crates/widgets/termite-widget-gantt) (a timeline), unpublished workspace crates whose `knob_mixer` and `gantt_plan` examples draw identical frames in immediate and retained mode at several sizes and states, with snapshots.
- **Exit:**
  - The immediate-mode and retained-mode examples render identical snapshots for the same scene. **Met:** `immediate_demo` and its retained version draw identical frames for every tab at three sizes ([tests](../crates/termite/tests/immediate_mode.rs)).
  - The widget template passes CI as an out-of-tree crate. **Met locally:** [`tests/verify_widget_template.py`](../tests/verify_widget_template.py) (`just widgets`) instantiates the template in a temporary directory outside the repository with its `termite-tui` dependency pointed at the checkout, and runs `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` with `CI=true` against its shipped snapshots; the `widget-template` job in the conformance workflow runs it on every push.

### H track: hardening and distribution (continuous)

- **Fuzzing:**
  - Use `cargo fuzz` targets for the scene JSON parser and differ, the stylesheet parser, terminal input decoding (keys, mouse, paste, and Kitty and SGR sequences), Markdown and syntax highlighting, image decoders, and the C ABI entry points via an arbitrary operation sequence.
  - Run nightly in CI with a seed corpus taken from the replay fixtures.
  - Every crash becomes a regression fixture.
  - Delivered: eight targets in [`fuzz/`](../fuzz) (scene documents, chart values, stylesheets, terminal input, Markdown, syntax highlighting, image decoding and C ABI call sequences), seeded from the fixtures. A [nightly workflow](../.github/workflows/fuzz.yml) runs each for five minutes and pull requests run each for 30 seconds. Terminal input bytes are decoded by a harness decoder, since Crossterm's parser is private. Local runs of two and a half minutes per target found no library crash ([results](../docs/fuzzing.md#results)). [OpenSpec](changes/archive/2026-12-08-add-fuzzing-and-real-terminal-checks/tasks.md)
- **Benchmarks** (delivered by the `add-frame-benchmarks` change):
  - `criterion` benchmarks for full redraws, incremental updates, large tables and logs, and live chart pushes. Delivered in `crates/termite-bench`: eleven scenarios, also covering a 500-rule stylesheet and a scene sent as JSON, with allocations and terminal bytes per frame next to frame time.
  - A published comparison with Ratatui and Textual on equivalent apps, measuring frame time, memory and bytes written to the terminal. Include the method so the results can be reproduced. Delivered in `benchmarks/compare` and [docs/benchmarks.md](../docs/benchmarks.md): a dashboard, a 10,000-line log and a counter for Ratatui 0.30.2, Termite (Rust and Python) and Textual 8.2.8, driven through a pseudo-terminal. It runs by hand, not on every pull request.
  - CI fails when a benchmark regresses beyond a set threshold. Delivered in the `Performance` workflow: three interleaved rounds against the base branch on one runner; six stable benchmarks fail the job beyond 15%.
- **Real terminals:**
  - Scripted checks in tmux, Kitty, WezTerm, Alacritty, iTerm2 and Windows Terminal. Use real terminals where CI runners allow, and otherwise a manual release checklist with recorded results in the support matrix.
  - Real tests for the Kitty and iTerm2 image protocols.
  - Delivered: tmux, GNU Screen and xterm.js in Chromium run the quick start, gallery, image fallback and system monitor in CI. Windows Terminal, Kitty, iTerm2, WezTerm and Alacritty have a manual checklist with a results table in [terminal compatibility](../docs/terminal-compatibility.md); no results are recorded yet. The Kitty and iTerm2 image protocols are still checked only on a recording PTY, not in those terminals.
- **Local preflight:** delivered. `just preflight` runs the strict C and C++ compiles, the Windows and Linux Rust targets, mypy, cross-platform `go vet`, a fixed-sleep lint and OpenSpec before a push ([contributing guide](../CONTRIBUTING.md#catch-ci-only-failures-locally)).
- **Distribution:**
  - Prebuilt libraries and wheels for Linux arm64, musl (x86_64 and arm64) and Windows arm64. *Delivered in the release workflow (not yet in a tagged release): archives for `aarch64-unknown-linux-gnu`, both musl targets (shared and static) and `aarch64-pc-windows-msvc`, plus `x86_64-apple-darwin`; `manylinux_2_28_aarch64`, `musllinux_1_2` and `win_arm64` wheels; each smoke-tested on its own architecture, and every archive carries `termite.pc`.*
  - A Go module that downloads or bundles the prebuilt library. *Delivered: the `termite-install` command downloads the release archive, verifies its SHA-256 and prints the cgo flags; tag releases push `bindings/go/vX.Y.Z`.*
  - A LuaRocks rock. *Delivered: `packaging/luarocks` rockspec, built against the Homebrew library in the dry run; uploaded only with `LUAROCKS_API_KEY` and `PUBLISH_LUAROCKS=true`.*
  - A Homebrew formula and a vcpkg or Conan recipe for C and C++. *Delivered: a Homebrew formula and a vcpkg overlay port, installed from freshly built archives in the dry run and attached to releases; not submitted to homebrew-core or the vcpkg registry. No Conan recipe.*
  - Lua support on Windows. *Delivered: the module builds with MSVC against Lua 5.4 and Windows CI replays every fixture through it; LuaRocks with MSVC is untested.*
- **Runtime gaps found after Milestone 8** ([change](changes/archive/2026-12-06-fix-python-runtime-gaps/tasks.md), PR #45):
  - Python handlers: each node now has its own message pump, as in Textual, so an awaiting `async def` handler holds back only its own widget's later messages while input, other widgets, timers and repaints continue. Per-widget order is kept and unmounting a widget cancels its handler. All existing tests and examples pass under the new model, so there is no serial opt-in.
  - Themes: an app without `THEME` no longer keeps dark `$panel`, `$boost` and other default colours after switching to light. The Python and Go layers register their defaults as fallback tokens (a `fallback` field on the `token` operation, ABI 1.137) that a theme switch replaces. The stopwatch keeps `THEME = "dark"` because it wants the full dark theme (background and widget styles); it no longer needs it as a workaround.
  - Flaky tests: fixed sleeps that waited for asynchronous work were replaced with condition waits with generous deadlines in the Python app tests, the Go `tui` tests, the WebAssembly heartbeat check and the PTY style-transition check. CONTRIBUTING.md now has a section on writing reliable tests.
- **Exit per release:** no open fuzz crashes, no benchmark regressions, and every published artifact installs in a clean container or VM as part of the release dry run.

### Milestone 10: text handling and accessibility (0.5.0, delivered)

**Status:** released in 0.5.0 (it was planned for 0.6.0 and shipped together with Milestone 9). The two OpenSpec changes are archived: [Unicode text handling](changes/archive/2026-12-09-add-unicode-text-handling/tasks.md) and [accessibility](changes/archive/2026-12-09-add-accessibility/tasks.md).

- **Pull requests.**
  - Wave 1: #59 (contrast checker, accessible palettes and reduced motion, accessibility D), #60 (semantic tree and query operations, accessibility A), #61 (text and composition input events, text D.1–D.4), #62 (segmentation and width core, text A).
  - Wave 2: #63 (cluster-aware editing and word movement, text B), #64 (preedit widths and browser input methods, text D.5–D.6, E.4 and E.7), #65 (bidirectional text, text C), #66 (browser and WebAssembly ARIA mirror, accessibility C), #67 (terminal screen-reader mode, accessibility B).
  - Wave 3: #68 (text-handling guide and opt-in UAX #14 line breaking, text A.11 and E.8), #70 (accessibility in the Python, Go, C++ and Lua layers, accessibility E.1–E.3), and the closing pull request "Close Milestone 10: guides, roadmap and archived specs" (accessibility guide and support-matrix rows, E.4–E.6, and the archived changes).
- **What remains manual (pending, not done):**
  - Accessibility B.6: the gallery in screen-reader mode with Orca in GNOME Terminal, NVDA in Windows Terminal and VoiceOver in Terminal.app.
  - Accessibility C.6: the web demos and the gallery over the browser transport with VoiceOver (Safari, Chrome) and NVDA (Firefox, Chrome), including text fields.
  - Both are in the [accessibility manual audit](../docs/accessibility.md#manual-audit), whose results table is empty; no recorded walkthrough exists yet.
  - Text A.9: `text_probe` measurements in Kitty, WezTerm, Ghostty, foot, Contour, iTerm2, Windows Terminal and VTE, in the [text width measurements](../docs/terminal-compatibility.md#text-width-measurements) checklist (tmux, GNU Screen and xterm.js are measured).
- **Defaults that need a maintainer decision later.** These shipped opt-in so that existing output stays unchanged; whether any becomes a default is open:
  - Bidirectional reordering is off by default (`set_bidi`, `TERMITE_BIDI`).
  - Word movement and deletion are opt-in per editor (`options.word_movement`), because an existing replay pins Ctrl+Left and Alt+Backspace as unclaimed in plain fields.
  - The width probe and fallback table are opt-in (`text_width`, `TERMITE_TEXT_WIDTH`), as decided for 0.6.0, until the graphical-terminal measurements of A.9 exist.
  - Also opt-in: terminal caret following (`terminal_caret`), `text-wrap: unicode`, the terminal screen-reader mode and following host preferences in every language.


- **Text:**
  - Grapheme-cluster segmentation everywhere text is measured, wrapped, edited or selected: emoji ZWJ sequences, flags, combining marks.
    - **Delivered, editing (text package B):** fields and editors measure the caret, scrolling, soft-wrap rows, pointer hits, Up/Down columns and template carets with the active width profile; opt-in word movement and deletion (`options.word_movement`, Ctrl/Alt with the arrows, Backspace and Delete, and Alt+B/F/D) on UAX #29 word boundaries; cluster counts in the reactive `Text` rule, type-ahead, fuzzy matching and diagnostic columns; editor `widget_state` `cursor_grapheme`, `selection_graphemes` and `cursor_column` (ABI 1.143) with a six-language replay; corpus editing tests; and Rust and Python pilots that type multi-character clusters as one `text` input. Word movement is opt-in because an existing replay fixture pins Ctrl+Left and Alt+Backspace as unclaimed in plain fields. [Guide](../docs/text-handling.md#editing) · [OpenSpec](changes/archive/2026-12-09-add-unicode-text-handling/tasks.md)
  - Terminal-aware width tables with a probe for the emulator's actual behaviour.
    - **Measurement pending:** the width probe, fallback table and `text_probe` example are delivered (see the segmentation and width core bullet below); the graphical-terminal rows (Kitty, WezTerm, Ghostty, foot, Contour, iTerm2, Windows Terminal, VTE) still need a run on a desktop. The steps and an empty results table are in [terminal compatibility](../docs/terminal-compatibility.md#text-width-measurements) (task A.9 stays open).
  - Bidirectional text (Unicode bidi algorithm) for labels and inputs, and right-to-left layouts where the terminal allows.
    - **Delivered, text package C:** opt-in reordering through `Session::set_bidi`, the `set_bidi` request (ABI 1.145, feature `bidi_text`) and `TERMITE_BIDI`, with explicit bidi mode (BDSM) requested from live terminals and restored on close. Labels, buttons, rich text and table cells reorder each display line after wrapping, with mirrored brackets and `start`/`end` alignment from the inherited `direction` property; fields and editors show visual order with visual Left/Right (or `caret_movement: logical`), multi-segment selection and visual pointer hits; screen selection copies logical text. The corpus's right-to-left lines have expected visual order in `bidi-expected.json`. Off by default, so output is unchanged. Not yet: lists, trees, logs, charts and Markdown keep logical order, and the terminal rows (VTE, Konsole, mlterm) are documented but not measured. [Guide](../docs/text-handling.md#bidirectional-text)
  - Input-method composition (preedit) shown inline in inputs and the editor, through the Kitty keyboard protocol where available.
    - **Delivered:** `text` and `compose` interaction inputs (ABI 1.141, feature names `text_input` and `input_composition`) in Rust and the scene protocol, with a six-language replay fixture; field and editor preedit painted at the caret with an underline and the `preedit` part, committed as one undo step and one `changed` event and cancelled on Escape, blur and unmount; opt-in `terminal_caret` following; Kitty flag 16 associated text decoded by Termite's own CSI u parser on Unix. Preedit, caret, field scrolling and soft wrap measured with the session's width profile; the browser and WebAssembly page attaches the browser input method through a hidden textarea on the frame `caret` (`composition*` and `beforeinput` mapped to `compose` and `text`); `preedit` in `widget_state` and the caret cell in `frame_state` and browser frames (ABI 1.144); Python, Go, C, C++ and Lua composition helpers, with a second six-language replay fixture. [OpenSpec](changes/archive/2026-12-09-add-unicode-text-handling/tasks.md)
  - A test corpus of mixed-script text.
  - **Delivered, line breaking and the guide (text A.11 and E.8):** the opt-in `text-wrap: unicode` stylesheet value (ABI 1.147, feature `unicode_line_breaks`) wraps labels, button captions, rich text, markup and Markdown at UAX #14 opportunities through `unicode-linebreak` (between CJK ideographs, after U+200B, never before closing punctuation or at U+2060), with corpus checks for the CJK and U+200B lines and a six-language replay; Thai, Lao, Khmer and Burmese still break only at spaces and U+200B because they need a dictionary segmenter (maintainer decision 4). The [text handling guide](../docs/text-handling.md) now covers profiles, the probe, the fallback table, bidi, input methods per transport, word movement, line breaking and per-language usage, with support-matrix rows and protocol pages.
  - **Delivered, segmentation and width core:** `termite::text` segments clusters for every measurement (labels, rich text, tables, choices, charts, stylesheet glyph checks, immediate mode, the painter) and treats NEL, U+2028 and U+2029 as hard breaks. Opt-in width profiles (`unicode`, `grapheme` or `codepoints` base, ambiguous width, per-class overrides) through `Session::set_text_width`, the `text_width` request (ABI 1.142) and `TERMITE_TEXT_WIDTH`; a fallback table by terminal identity with rows measured in tmux 3.8, GNU Screen 4.00.03 and xterm.js 5.5.0 (the graphical-terminal rows are still unmeasured); a width probe for live Crossterm sessions on Unix; cursor re-synchronisation after uncertain clusters; the `text_probe` example. The corpus replay is registered for all six language APIs (the native replay passes). The default output is unchanged. Editing by word, composition and bidirectional text are delivered in the bullets above. [Guide](../docs/text-handling.md) · [OpenSpec](changes/archive/2026-12-09-add-unicode-text-handling/tasks.md)
- **Accessibility:**
  - An opt-in screen-reader mode: a linear, semantic text view of the focused screen, live-region announcements for notifications and value changes, and no decorative output. *Delivered (package B, ABI 1.146):* `AccessibilityOptions` in `SessionOptions`, the `accessibility` open option and opt-in `TERMITE_SCREEN_READER` and `TERMITE_ACCESSIBILITY` sampling; a linear transcript instead of painted cells in the fullscreen, fixed and inline viewports (outline on screen changes, focus, change and announcement lines, `Alert:` for assertive ones, forced reduced motion, no alternate screen, positioning, colour or decoration); three rebindable review keys listed in the help panel; `AnnouncementSink`; `screen_reader` and `screen_reader_transcript` for headless sessions; a six-language replay and a pseudo-terminal check of the exact transcript in each viewport. Not yet checked by hand with Orca, NVDA or VoiceOver (task B.6).
  - A semantic tree exported from the component tree (roles, names, states). *Delivered (package A, ABI 1.140):* `termite::accessibility` derives the tree on demand with a built-in mapping for every component, overrides through `Node::with_accessible` and the scene `accessible` field, the `accessibility_tree`, `accessibility_text`, `accessibility_events` and `announce` operations, notification and validation announcements with live-region coalescing, and an Accessibility tab in the browser inspector. The screen-reader mode is delivered above and the ARIA mirror below. *Language layers delivered (package E.1 to E.3, no ABI change):* Python widget keywords and properties (`accessible_name`, `role`, `live`, ...), `App.announce`, `App.reduced_motion` and `run(screen_reader=..., host_preferences=...)`; Go `ui.AccessibleName`, `ui.Role`, `ui.Live` and the other options with setters, `App.Announce`, `App.ReducedMotion` and `WithScreenReader`, `WithReducedMotion` and `WithHostPreferences`; accessibility snapshots and pilot helpers in both; C, C++ and Lua request helpers; and an `accessibility` example naming icon-only buttons in C, C++, Lua, Python and Go, run by the consumer checks. Host preferences stay opt-in (maintainer decision 4). The guide and the support-matrix rows (E.4 and E.5) are delivered by the closing pull request; the manual screen-reader audit (B.6 and C.6) is pending.
  - High-contrast and colourblind-safe themes; the existing reduced-motion support extended to every animation.
    - Delivered on the main branch (accessibility package D, ABI 1.139): the `high-contrast-dark`, `high-contrast-light`, `colorblind-dark` and `colorblind-light` palettes with tests for their WCAG levels and OKLab severity separation; the `termite::contrast` module, `theme_contrast`, the `contrast_audit` frame audit and its inspector overlay; SGR blink kept out of terminal output under reduced motion in every backend, a `reduced_motion` getter, one test per animation in the audit, and a no-colour test for focus, selection and checked state. The default palettes are unchanged; the browser painter following the session flag came with the ARIA package.
  - In the browser and WebAssembly transports, map the semantic tree to ARIA so screen readers work in the web demos. *Delivered on the main branch (accessibility package C, browser frame protocol, no ABI change):* the connect packet's `accessibility` and `preferences`, the tree with a revision only on change, announcements and `reduced_motion` in frame responses, the `preferences` and `accessibility_action` packets, shared by `BrowserHost` and `BrowserPage`; the painter's keyed ARIA mirror over the cells with `role="application"`, `aria-activedescendant` and polite and assertive live regions; its blink following the session flag; Chromium and WebAssembly checks. The manual VoiceOver and NVDA check (C.6) remains open.
- **Proof:** the gallery used with VoiceOver and NVDA on the browser transport and with a terminal screen reader (e.g. Orca); a recorded walkthrough and an audit checklist. *The audit checklist is published in the [accessibility guide](../docs/accessibility.md#manual-audit); the screen-reader runs and the walkthrough are pending (manual).*
- **Exit (met on `main`):** the text corpus replays in all six languages (`text-corpus.ndjson`, registered in `tests/verify_workspace.py`); the [accessibility guide](../docs/accessibility.md) and the [support-matrix rows](../docs/support-matrix.md#assistive-technology) are published, with the manual screen-reader checks marked pending.

### Milestone 11: documentation, stability and 1.0

- **Reference:**
  - The docs.rs pages are complete, with every public item documented and an example on each widget.
  - Generated API references for Python (with type hints), Go, C and C++ on the website.
  - A searchable docs site.
- **Cookbook:** starter templates (`cargo generate`, `pipx run` and `go run` starters) for common apps such as a log viewer, a form wizard, a file manager, a chat client, a monitoring dashboard and a git client.
- **Stability policy:**
  - Semantic versioning for the Rust crates and the Python layer.
  - ABI major version 1 frozen with an additive-only rule.
  - A minimum supported Rust version policy, a deprecation window of at least one minor release, and documented support levels per platform.
- **Community:** contributing and governance docs, a code of conduct, issue templates, "good first issue" labels, GitHub Discussions, a showcase page for apps built with Termite, and release notes highlighting contributors.
- **Exit:** 1.0.0 is published after a release candidate with no API changes for one release cycle; every page on the website and in `docs/` is checked against the released behaviour.

## Review and release checks

- Use the active change's proposal, design, specs, and tasks as the scope for implementation. Run `openspec status --change <name>` to check artifact progress.
- Run `openspec validate --all --strict` when updating the specification. Run the applicable implementation checks and record their results before marking tasks complete.
- Verify new shared behaviors through staged consumer artifacts and compare semantic actions, state, and styled cells across the language APIs. Add terminal, browser, or alloc-only checks where the requirement depends on that profile.
- Archive an implementation change after delivery and verification. Keep the feature-parity inventory active until the release checks establish coverage for the pinned baseline.
