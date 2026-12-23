# Changelog

All notable changes to Termite are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). The C ABI has its own version,
reported by `termite_abi_version()`; a new ABI minor version only adds
operations, so clients built against an older 1.x ABI keep working.

## [Unreleased]

### Fixed

- The release workflow uploads the Lua rock only after the GitHub release
  exists, and a re-run accepts a rock that is already published with the same
  contents.

## [1.0.0] - 2026-12-23

The first stable release. The public API of every language is the one of the
release candidates, and from here it follows the
[stability policy](docs/stability.md): a 1.x release adds API and never
breaks it. The C ABI stays at 1.150. Coming from 0.7, read the
1.0.0-rc.1 and 1.0.0-rc.2 sections too: the only API removed is two Rust
aliases deprecated in 0.7.

### Changed

- The patch policy for 1.x is set: the latest 1.x minor line gets bug and
  security fixes, and 0.7 gets no more patches (`SECURITY.md`,
  `docs/stability.md`).
- The Python package is marked `Production/Stable` on PyPI.

### Known issues

- Highlighting SQL that repeats an open `$$` tag can leak 1 KB in the
  `tree-sitter-sequel` grammar, which has no fixed release yet. The fuzz jobs
  ignore that one leak (`fuzz/lsan.supp`).

### Fixed

- The release workflow uploads the Lua rock: it installs the JSON library
  `luarocks upload` needs. The 1.0.0rc2 rock was uploaded by hand.
- The release workflow waits and tries again when the registry refuses to
  serve an Alpine image.

## [1.0.0-rc.2] - 2026-12-22

The second release candidate for 1.0. It fixes one bug in the browser
transport, whose version 1 is frozen from 1.0; the public API of every
language is the same as in 1.0.0-rc.1, and the C ABI stays at 1.150. The
Python package and the Lua rock are `1.0.0rc2`.

### Added

- CI compiles the code samples in the guides and READMEs against the
  current API in Rust, Go, C, C++ and Python, and checks the syntax of the
  Lua, JSON and TOML ones (`just doc-samples`).
- The Lua rock is on luarocks.org, from 0.7.0: `luarocks install termite-tui
  VERSION TERMITE_DIR=<prefix>`. Name the version, because LuaRocks also
  picks release candidates.

### Changed

- CI no longer pulls images from Docker Hub, which refused anonymous pulls
  (401, then 429) and failed the 1.0.0-rc.1 release and the `package` and
  `ratatui-compat` jobs. The release workflow's Alpine and `python:alpine`
  containers come from Amazon ECR Public's mirror of the Docker official
  images (`public.ecr.aws/docker/library/…`), and `cargo-deny` runs from
  its prebuilt binary instead of the Docker-based action.

### Fixed

- The browser transport's `refresh` and `disconnect` messages now reject
  keys they do not define, like every other version 1 message, with
  `400 invalid browser message`. They used to ignore extra keys. The
  bundled page never sent any, so it is unaffected.

## [1.0.0-rc.1] - 2026-12-16

The first release candidate for 1.0. The API is the one 1.0.0 will ship:
from here, a candidate changes only to fix bugs, and the API drift checks
must show no difference before 1.0.0 is published. The two Rust aliases
deprecated in 0.7 are removed. The Python package is `1.0.0rc1`, which pip
installs only when asked for a prerelease (`pip install --pre termite-tui`
or `termite-tui==1.0.0rc1`). The C ABI stays at 1.150.

### Changed

- The release workflow publishes a release candidate: a `vX.Y.Z-rc.N` tag
  creates a GitHub prerelease (so the latest release stays the last stable
  one), and Python and LuaRocks get the version spelled `X.Y.ZrcN`, as PEP
  440 normalizes it and as LuaRocks requires. `tests/verify_versions.py`
  accepts that spelling for the Python package.

### Removed

- Rust: the two aliases deprecated in 0.7, as the deprecation policy allows
  for 1.0.0-rc.1. Use `termite::accessibility::Role` for
  `widget_api::Role`, and `ImmediateTerminal::next_event` for
  `next_event_async`.

## [0.7.0] - 2026-12-15

Removes everything deprecated in 0.6 and makes the remaining breaking
changes planned for 1.0, so 1.0.0-rc.1 can follow without further breaks.
`Color` names the sixteen ANSI colors with standard numbering, and
**`Color::White` and `Color::Cyan` now mean ANSI 7 and 6** (use
`BrightWhite` and `BrightCyan` for the 0.6 output). `termite-render` types
that may grow are `#[non_exhaustive]` with constructors, `Cell` and
`Theme` are opaque, the scene protocol rejects unknown request keys, Lua
`parent` indexes are 1-based, and the Python package requires Python 3.11.
The C ABI stays at 1.150. Every breaking change is listed under Changed or
Removed with its migration.

### Changed

- **`Color::White` and `Color::Cyan` changed meaning (Rust, D-7).** `Color`
  now names all sixteen ANSI palette entries with the standard numbering,
  `Color::Black` (0) to `Color::BrightWhite` (15), and is
  `#[non_exhaustive]`. **`Color::White` is now ANSI 7 (usually light grey)
  and `Color::Cyan` is ANSI 6**; in 0.6 they meant palette entries 15 and
  14. Code that relied on the old meaning compiles unchanged but draws a
  dimmer color: rename `Color::White` to `Color::BrightWhite` and
  `Color::Cyan` to `Color::BrightCyan` to keep the 0.6 output. Termite's
  own defaults (the default theme, focus, progress and gauge accents) use
  the bright names, so their output is unchanged. `Color::ansi(index)` and
  `Color::ansi_index()` convert between the names and palette entries. A
  `match` on `Color` needs a wildcard arm. The scene protocol keeps color
  codes 1 and 2 for `BrightWhite` and `BrightCyan`; the other named colors
  travel as their palette index (`0x100 | index`).
- `termite-render` types that may grow are `#[non_exhaustive]` (API-02,
  D-8), with constructors and `with_*` setters in place of struct
  literals:
  - structs: `Style` (`Style::new`), `TextStyle` (`TextStyle::new`),
    `TextAttributes` (`TextAttributes::NONE`), `TextAttributeOverrides`
    (`TextAttributeOverrides::NONE`), `TextFlow` (`TextFlow::new`),
    `RichText` (`RichText::new`, `RichText::plain` and the new
    `with_align`, `with_overflow`, `with_scroll_x`, `with_scroll_y` and
    `with_rows`), `Progress` (`Progress::new`), `BigText`, `ImageLayout`
    (`ImageLayout::new`) and `Bidi` (`with_reorder`, `with_direction`).
    The fields stay public for reading and assignment.
    `TextStyle::over` and `TextAttributeOverrides::over` lay one set of
    overrides over another;
  - enums: `Color`, `Underline`, `Blink`, `ClusterClass`, `ImageCellMode`,
    `ProgressKind`, `BigTextFont`, `SparklineSummary`, `TextTarget`,
    `TextOverflow`, `WallTimeError` and `ClockFormatError`.

  Migration: `TextStyle { foreground: Some(color), ..TextStyle::default() }`
  becomes `TextStyle::new().with_foreground(color)`, and
  `Style { foreground, background, bold }` becomes
  `Style::new().with_foreground(foreground).with_background(background).with_bold(bold)`.
- `Cell` fields are private (API-02, D-8). Read a cell with `symbol()`,
  `style()` and `width()`, build one with `Cell::new(symbol, style, width)`
  and change one with `set_symbol`, `set_style` and `style_mut`.
- `termite::Theme` is opaque (API-18, D-6): its fields are private. Build
  it with `Theme::new(text, button, focused_button, disabled_button)`,
  `Theme::default()` or `Theme::built_in(name)` and the `with_*` setters,
  and read it with `text()`, `button()`, `focused_button()` and
  `disabled_button()`.
- `text::cluster_width`, `text::str_width`, `text::is_narrow_symbol` and
  `text::is_narrow_char` take `WidthProfile` by value (API-33):
  `str_width(text, &profile)` becomes `str_width(text, profile)`.
- The `serde` and `serde_json` requirements of the Rust crates now start at
  `serde` 1.0.220 and `serde_json` 1.0.145, releases Termite is verified to
  build with, instead of `1`. A new CI job builds `termite-tui` and
  `termite-render` at the MSRV, Rust 1.88, with every direct dependency at
  its lower bound, so the requirements stay honest.
- CI re-runs, up to attempt 3, the failed jobs of a workflow run when no
  runner ever started them (zero completed steps). Real failures are never
  re-run; CONTRIBUTING.md ("CI retries") has the rules.
- Python: `termite-tui` needs Python 3.11 or later (`requires-python =
  ">=3.11"`, API-29, D-30). Python 3.9 and 3.10 are past their upstream end
  of life, and pip no longer installs the package on them, so the 0.6
  `FutureWarning` on import is gone. The package lists one classifier per
  tested version, 3.11 to 3.15, and CI tests the wheel with 3.11, 3.13,
  3.14 and 3.15 (3.11 and 3.13 on Windows). The cookbook starters ask for
  Python 3.11 in their inline metadata.
- **Breaking (Lua):** the `parent` field of a `session:submit` node is the
  1-based Lua index of its parent node in the submitted array (D-26), so
  `parent = 1` names the first node. Add 1 to every 0.6 `parent` value. A
  `parent` of 0, or one that is not an integer, raises a Lua error string;
  the 0.6 one-time `warn` notice is gone. `examples/lua`, the README and
  the Lua tests use the new indexing (API-25).
- **Breaking (Rust):** one accessibility role (API-14). A custom widget's
  `widget_api::Accessibility::role` is now the single
  `termite::accessibility::Role`, so a widget can report any WAI-ARIA role,
  and `widget_api::CONTRACT_VERSION` is 3. The widget role enum is gone:
  `Generic` is `Role::Group` (the default) and `Chart` is `Role::Figure`;
  the other eight keep their names. The scene protocol is unchanged: a
  `custom` node's `accessibility.role` still takes `generic`, `button`,
  `slider`, `progress_bar`, `meter`, `chart`, `list`, `table`, `image` or
  `text`, and the accessibility tree reports the same roles and role
  descriptions as before. Migration: import `termite::accessibility::Role`
  and replace `Role::Generic` with `Role::Group` and `Role::Chart` with
  `Role::Figure`.
- **Breaking (Rust):** `ImmediateTerminal::next_event` is the asynchronous
  read that was `next_event_async` in 0.6, matching `Session::next_event`
  (API-13, D-1). The blocking read with a timeout is `poll_event`, its name
  since 0.6. Migration: `next_event(timeout)` becomes `poll_event(timeout)`
  and `next_event_async().await` becomes `next_event().await`.

### Deprecated

- Rust: `widget_api::Role`, now an alias of `termite::accessibility::Role`,
  and `ImmediateTerminal::next_event_async`, the old name of `next_event`.
  Both may be removed in 1.0.0-rc.1.

### Removed

- Rust: every API deprecated in 0.6 (task 2.14). Each line names the
  replacement.
  - The basic event model: `Input`, `Session::inject` and `Session::poll`.
    Use `InteractionInput` with `Session::inject_interaction`, and
    `Session::poll_interaction` (its `outcome` is the old `Event`) or
    `Session::next_event`. The C `termite_inject` and `termite_poll` and
    the scene protocol's `input` and `poll` requests keep the basic model
    for the life of ABI 1.
  - `Session::headless_with_input` and `Session::live_with_input`: use
    `Session::open` with `SessionOptions::headless(size).with_input(modes)`
    or `SessionOptions::new().with_input(modes)`.
  - `Session::schedule_timer_with_options`, `schedule_timer_with_policy`
    and `schedule_timer_named`: use `schedule_timer_with` with
    `TimerOptions::with_missed_ticks` and `TimerOptions::with_name`.
  - `Session::spawn_worker_with_options`, `spawn_worker_with_context` and
    `spawn_worker_with_notifications`: use `spawn_worker_with` with
    `WorkerOptions::with_notify`.
  - `Session::write_log_with_scroll` and `write_log_with_options`: use
    `write_log_with` and `WriteLogOptions`.
  - `Session::scroll_to_forced` and `reveal_component_forced`: use
    `scroll_to_with` and `reveal_component_with` with
    `ScrollOptions::default().forced()`.
  - `Node::styled`, `identified`, `class`, `maximizable` and `focusable`:
    use `with_style`, `with_id`, `with_class`, `with_maximizable` and
    `with_focusable`.
  - `Node::with_accessibility` on custom nodes: use
    `Node::with_accessible(Accessible::from(accessibility))`.
  - The lowercase `accessibility::Role` constants (`Alertdialog`,
    `Contentinfo`, `Radiogroup`, `Combobox`, `Listbox`, `Option`,
    `Listitem`, `Treeitem`, `Columnheader`, `Rowheader`, `Gridcell`,
    `Tablist`, `Tabpanel`, `Textbox`, `Searchbox`, `Progressbar`, `Img` and
    `Menuitem`): use the CamelCase variants, such as `Role::AlertDialog`,
    `Role::ListOption` and `Role::Image`.
  - `termite::Frame`: use `RenderedFrame`.
  - The root `termite::Direction` re-export: use `TextDirection`.
  - `SyntaxLanguage` and `Session::register_syntax_language`: use
    `Session::register_syntax_grammar` with the grammar's
    `SyntaxLanguageFn` (its `LANGUAGE` constant).
  - `ImmediateTerminal::next_event(timeout)`: use `poll_event(timeout)`.
- The deprecated root `termite_render::rendered_graphemes` (use
  `text::rendered_clusters(text, profile, text::TAB_STOP)`) and the root
  `termite_render::display_symbol` (use `text::display_symbol`), and the
  deprecated `termite_render::bidi::Direction` alias (use `TextDirection`).
- The `legacy` wire value of `radio_mode` and `value_policy`, deprecated in
  0.6. Use `commit_on_move` and `sticky`.
- The scene protocol rejects every request key it does not define (API-05,
  D-12). Operations that take no fields (such as `{"op":"draw","extra":1}`
  or `theme_names`), the kinds of the legacy `input` operation that take no
  fields, and scene nodes now fail with a syntax error on an extra key
  instead of ignoring it, so a misspelled node field such as `"toltip"`
  fails the `submit`. Termite 0.6 logged these keys as `protocol` inspector
  events (ABI 1.149); 0.7 no longer records that event, though the kind
  stays valid in `devtools_events` filters. The shared fixture
  `tests/fixtures/unknown-fields.ndjson` replays the rejected requests
  through every language.
- **Breaking (C++):** the `termite::Session(bool, uint16_t, uint16_t)`
  constructor, deprecated in 0.6: use `Session::live()` or
  `Session::headless(columns, rows)` (API-25).
- **Breaking (C++):** `termite::authoring::group(key, vertical, nodes)`,
  deprecated in 0.6: use `row` or `column` (API-28).
- **Breaking (C):** `termite_document_group` in the header-only
  `termite_authoring.h`, deprecated in 0.6: use `termite_document_row` or
  `termite_document_column` (API-28). It was a `static inline` helper, not
  a `termite.h` export, so the C ABI and its version are unchanged.
- Python: the names deprecated in 0.6 (API-07, API-23, API-26, API-30).
  Migrate as follows:
  - `termite_tui.Input`: use `termite_tui.InputKind`.
  - `termite_tui.testing.Pilot`, whose `advance` took milliseconds: use
    `SessionPilot`, whose `advance` takes seconds.
  - `SessionPilot.advance(millis=...)`: pass seconds, as in
    `advance(0.5)`.
  - The `shift`, `control` and `alt` keywords of `SessionPilot.press`:
    write the modifiers in the key name, as in `press("shift+tab")`.
  - `termite_tui.widgets.ScrollView`: use `VerticalScroll`.
  - `termite_tui.app.EventDriver`, `TerminalDriver`, `HeadlessDriver`,
    `ManualDriver`, `RuntimeSession` and `rewrite_type_selectors`: no public
    API takes a driver; `App.run`, `App.run_test` and `App.headless` open
    and drive the session.
- Python: `termite-tui` needs Python 3.11 or later (`requires-python =
  ">=3.11"`, API-29, D-30). Python 3.9 and 3.10 are past their upstream end
  of life, and pip no longer installs the package on them, so the 0.6
  `FutureWarning` on import is gone. The package lists one classifier per
  tested version, 3.11 to 3.15, and CI tests the wheel with 3.11, 3.13,
  3.14 and 3.15 (3.11 and 3.13 on Windows). The cookbook starters ask for
  Python 3.11 in their inline metadata.
- Go: the identifiers deprecated in 0.6 (decisions 20 and 23, API-23 and
  API-30). Migration: `ui.ScrollView` and `ui.NewScrollView` become
  `ui.VerticalScroll` and `ui.NewVerticalScroll` (the `ScrollView` type
  selector goes too; select `VerticalScroll`); `ui.StartHeadless` and
  `*ui.Pilot` become `tuitest.StartHeadless` and `*tuitest.HeadlessPilot`,
  which have the same methods, accessibility helpers included;
  `tuitest.AppPilot.Pilot()` becomes `AppPilot.Headless()`; and
  `tui.Node.IDValue` becomes `Node.GetID`. The module path stays
  `github.com/vanedaltro/termite/bindings/go` (decision 22).

### Fixed

- A syntax profile whose highlight query put a capture behind an unknown
  field name, such as `(pair valum: (string) @s)`, leaked memory in
  tree-sitter's query parser on every rejected definition (found by the
  `scene_document` fuzzer). Termite now rejects an unknown field name
  before compiling the query, with the error tree-sitter reports for it.
  The fuzz workflow symbolizes crash and leak reports, replays the inputs
  in `fuzz/regressions` before fuzzing, and can reproduce one committed
  input on demand.
- A chart presentation with a subnormal axis range, such as `0` to
  `5e-324`, ran out of memory when it drew a line or area dataset (found by
  the `chart_values` fuzzer). Halving the range rounded its span to zero, so
  every position was NaN and the line was split without end. Positions now
  use the exact difference unless it overflows, and splitting a line stops
  after a fixed budget.

## [0.6.0] - 2026-12-10

Prepares the API for 1.0, following the 1.0 API review. Rust enums and
option structs that may grow are `#[non_exhaustive]` with constructors and
setters, each language has a defined public surface checked by API drift
snapshots in CI, and `termite_last_error` reports error details in every
language, at C ABI 1.150. Also new: the cookbook starters in Rust, Python
and Go, generated API references with site search, the timer `continue`
control and fixed radio sets. This release contains breaking changes for
Rust, Python, Go, C++ and Lua, each listed under Changed with its
migration. The APIs listed under Deprecated still work, with warnings,
and are removed in 0.7. Importing the Python package on Python 3.9 or 3.10
warns that 0.7 requires Python 3.11.

### Added

- API drift checks for 1.0 (API-19, API-01): a new `api-drift` CI job
  compares the public API of every language with committed baselines and
  fails with the diff and the command that regenerates it:
  - `cargo public-api` snapshots of `termite-tui` and `termite-render`,
    with default and with all features, under `tests/public-api` (tool
    0.53.0 and the nightly toolchain pinned);
  - the non_exhaustive rule: every public enum, and every public struct
    with a public field, is `#[non_exhaustive]` or listed with its reason
    in `tests/public-api/exhaustive.txt`;
  - `cargo semver-checks check-release` (0.52.0) against the last release
    tag;
  - Python (`__all__` with signatures) and Go (exported declarations)
    surface snapshots, read the way the website's API reference reads them;
  - `crates/termite-ffi/termite.symbols`, the 20 exported C functions,
    compared with `termite.h`, the Rust exports and, in the `consumers`
    job, the built library's symbols.

  `just api-check` runs them locally, `just api-snapshots` regenerates the
  baselines after an intended change, and `just semver` runs
  cargo-semver-checks.
- ABI 1 struct layouts are asserted: compile-time size and offset checks of
  `TermiteNode`, `TermiteStyle` and `TermiteEvent` in
  `crates/termite-ffi/src/wire.rs` and in `tests/c/abi_layout.c`, which the
  `consumers` job builds against the current and the ABI 1.0 `termite.h`,
  and a `ctypes` size test in the Python public API tests.
- `tests/verify_docs.py` checks that every scene protocol operation is
  named in `docs/`, and that the new release-to-ABI table in
  `docs/stability.md` matches the library and the release tags.
- `docs/stability.md` writes down the 1.0 freeze scope for every language,
  the API checks, the C status-code table and its rule, the release-to-ABI
  table, the legacy surface, a "Header-only C and C++" section, the Go
  module path and major-version model (decisions D-21 and D-22) with
  release candidate tags, the Lua surface, the version floor of each
  language, the deprecation schedule to 1.0, the release candidate steps
  and the outcome of decisions D-1 to D-30. `CONTRIBUTING.md` gains the
  matching rules for API changes, new public types, deprecations and
  protocol naming. The protocol page gains a naming rule for operations,
  and `set_headless_input_modes` is documented.

- Rust API consolidation for 1.0 (API-04, API-10, API-12 to API-16, API-33,
  decisions D-1 to D-10):
  - one `_with(options)` form per `Session` operation:
    `Session::schedule_timer_with` (with `TimerOptions::with_missed_ticks`
    and `TimerOptions::with_name`), `Session::spawn_worker_with` (with
    `WorkerOptions::with_notify`) and `Session::write_log_with` with a new
    `WriteLogOptions`;
  - `SessionOptions::headless(size)` for `Session::open`;
  - `InteractionInput::key` and `InteractionInput::key_with`, the short
    way to inject a key press;
  - `ImmediateTerminal::poll_event`, the blocking read;
  - the `with_*` builders `Node::with_id`, `Node::with_style`,
    `Node::with_class`, `Node::with_focusable` and `Node::with_maximizable`;
  - `RenderedFrame` (the frame `Session::draw` returns) and
    `TextDirection` (the bidi paragraph direction);
  - `impl From<widget_api::Accessibility> for accessibility::Accessible`;
  - `TerminalInfo::fallback_row` and `WidthFallbackRow`, the text width
    fallback row a terminal matches;
  - `Theme::new`, `Theme::built_in(name)`, the accessors `text`, `button`,
    `focused_button` and `disabled_button`, and the `with_*` setters;
  - `LogView::display_value`, `TaskId::get`, `TransitionId::new`,
    `TransitionId::get` and `From<u64> for TransitionId`;
  - an optional `serde` feature in `termite-render`, on by default and
    enabled by `termite-tui`; every serde value type derives both
    `Serialize` and `Deserialize`.

  `docs/stability.md` records the rules behind them: one canonical path per
  item, the unstable inspector records, the public dependencies, the serde
  rule, the identifier and worker result shapes, and the lockstep release
  of `termite-render` with an exact pin. CONTRIBUTING.md has the builder
  naming convention.
- Cookbook starters in Rust (Milestone 11): six `cargo generate` templates
  in `cookbook/rust` for a log viewer, a form wizard, a file manager, a
  chat client with a loopback echo server, a monitoring dashboard and a
  read-only git client. Each is a small immediate-mode app on
  `termite-tui` 0.5 with a README, headless snapshot tests that drive it
  with scripted input, and a CI workflow for Linux, macOS and Windows. The
  [cookbook guide](docs/cookbook.md) describes them and is on the website;
  `just cookbook` and a new `cookbook` CI job instantiate every starter out
  of tree and run its format, lint and snapshot tests
  (`tests/verify_cookbook.py`).
- API references for Python, Go, C and C++ on the website (Milestone 11,
  reference). `site/build.py` generates `api/python/`, `api/go/`, `api/c/` and
  `api/cpp/` next to the Rust documentation: Python signatures with type hints
  and docstrings from `inspect`, Go declarations and doc comments from
  `go/doc` (`site/godoc`; without a Go toolchain the build leaves the Go
  reference out with a warning), and the C and C++ headers' functions,
  types, constants and capability bits with their comments. Names in doc comments link to their
  entries.
- Site search: every page has a keyboard-accessible search box (a combobox:
  arrows, Enter, Escape and a `/` shortcut) over a search index of pages,
  guide sections and API symbols built with the site, and `search.html` lists
  every result with language filters. It needs no server and loads nothing
  from other sites.
- `tests/verify_site.py` and `tests/verify_site_search.cjs` (`just
  site-check`, run by the `site` CI job) check the index, the anchors, that
  every public Python, Go, C and C++ item has a doc comment, and the search
  in Chromium.
- Python and Go cookbook starters (Milestone 11): a log viewer, a form
  wizard and a monitoring dashboard in each language. The Python ones are
  single files under `cookbook/python/` with PEP 723 inline metadata
  (`dependencies = ["termite-tui>=0.5"]`) for `pipx run`; the Go ones are
  `go run` modules under `cookbook/go/` on the `ui` layer. Each has a README
  and a headless test (`run_test` or `tuitest.RunTest`), which
  `tests/verify_cookbook_bindings.py` (`just cookbook-bindings`) runs against
  the library built from the checkout on Linux, macOS and Windows. The
  Python starters are part of the `mypy --strict` check and the Go modules
  of the cross-platform `go vet` preflight. Guide:
  [`docs/cookbook.md`](docs/cookbook.md).
- A complete Rust API reference (Milestone 11). Every public item of
  `termite-tui`, `termite-render`, `termite-web` and `termite-tui-ffi` has
  a doc comment, and the crates deny `missing_docs` so it stays that way.
  The `termite-tui` and `termite-render` crate pages have an overview, a
  runnable quick start, a module map and the Cargo features. Every `Node`
  and `Widget` constructor, the widget and chart types and the major APIs
  (`Session` and its event loop, stylesheets, accessibility, text width
  profiles, immediate-mode `Frame` and `Layout`, `widget_api`) carry an
  example that runs as a documentation test. docs.rs builds every feature
  and marks feature- and platform-gated items with the feature they need.
- A `rustdoc` CI job and `just doc-check`: the documentation builds with
  warnings as errors, with every feature and with the default features of
  the published crates, and the documentation examples run.
- A documentation reference check, `tests/verify_docs.py` (`just
  docs-check`, part of `just verify` and the website CI job). It fails when
  README.md, CONTRIBUTING.md, GOVERNANCE.md, SECURITY.md, a page in `docs/`
  or a website page names a `just` recipe, a `TERMITE_*` variable or
  constant, a repository path, a link or heading anchor, or a `cargo run`
  example or package that does not exist, an ABI minor newer than the
  library's, a stale "current" ABI, or a named-feature table that differs
  from the runtime's list.
- The `continue` timer control (C ABI 1.148, feature name `timer_continue`):
  `control_timer` with `control: "continue"` restarts a paused timer with its
  saved deadline moved later by the time it spent paused, so it continues
  the time it had left. `resume` keeps restoring the saved deadline
  unchanged, so after a pause longer than the remaining time its tick is
  due at once. A timer created paused starts its initial delay on
  `continue`, as on `resume`. Rust exposes `TimerControl::Continue`; the
  `timer-continue` replay checks it in all six languages.
- Python API for 1.0 (the `prepare-1-0-api` change). Every public module
  (`termite_tui`, `app`, `widgets`, `testing`, `authoring` and `capture`)
  lists its surface in `__all__`, and `tests/python/test_public_api.py`
  fails when a public name is missing from it. New in `termite_tui`:
  `__version__`; module-level `abi_version()` and `capabilities()`, which
  work before a session opens (the library is now loaded once and reused);
  `Session.call(op, **fields)`, which sends one document operation and
  decodes the reply; `Session.snapshot_attributed()`, which wraps
  `termite_snapshot_attributed` (ABI 1.56); a `Status` enum with every C
  status code; `UnsupportedError`; `TermiteError.op` and
  `TermiteError.message`; `InputKind`; the `SessionOptions` `TypedDict`;
  and the `SupportsRuntime` protocol. `Literal` aliases type the parameters
  with fixed values: `app.Severity`, `widgets.ButtonVariant`, `InputType`
  and `Orientation`, and `testing.UpdateMode` and `ComposePhase`. The
  stability policy now covers the six modules, and any documented `str`
  parameter may be narrowed to a `Literal` in a minor release.
- Python scrolling and table methods: Textual's `scroll_to`,
  `scroll_relative`, `scroll_home`, `scroll_end`, `scroll_visible` and
  `scroll_offset` on widgets, which work on scrolling containers. `Log` has
  the same methods. `DataTable` gains `move_cursor(row=, column=)` and
  `sort(*columns, key=, reverse=)`. `Widget.runtime_key` is the read-only
  key of a mounted widget's node. The repository's tests and the Python
  benchmark app no longer use private attributes.
- Python pilots: `termite_tui.testing.SessionPilot` (the session pilot that
  was named `Pilot`) presses several keys given as Textual names
  (`press("shift+tab")`) and its `advance` takes seconds. The synchronous
  `AppPilot` of `App.headless()` has the asynchronous pilot's method set:
  `hover`, `exit`, `wait_until`, `wait_for_workers`, `click` with a
  `target` and `offset`, `pause(delay)` and grapheme-cluster `type`. Every
  pilot has `resize_terminal` and `accessibility_tree(root=)`.
  `docs/python-apps.md` has a "Differences from Textual" table.
- Constructors and chainable setters for the Rust option and presentation
  structs (1.0 API review, API-01 and API-02): `SessionOptions::new()` with
  `with_backend`, `with_viewport`, `with_input`, `with_scrolling_regions`
  and `with_accessibility`; `TimerOptions::new(delay)` with `with_repeat`,
  `with_ticks` and `with_paused`; `new()` and `with_<field>` setters on
  `WorkerOptions`, `WorkerLaunch`, `TableOptions`, `TooltipOptions`,
  `DevtoolsOptions`, `HeaderOptions`, `FooterOptions`, `FooterPresentation`,
  `CalendarPresentation` and `ScrollOptions` (`with_force`);
  `CellStyle::with_attributes`; `InputModes::NONE` and `with_mouse`,
  `with_paste`, `with_focus` and `with_key_phases`; and `Modifiers::NONE`,
  `SHIFT`, `CONTROL`, `ALT` and `SUPER` with `with_shift`, `with_control`,
  `with_alt`, `with_super_key`, `with_hyper` and `with_meta`.
- Feature names for every user-visible feature since ABI 1.64 (C ABI
  1.149, decision D-11). `feature_capabilities` and
  `termite::document::NAMED_FEATURES` now name 83 more features from ABI 1.64
  to 1.140 and 1.143, such as `keymaps` (1.103), `event_loop` (1.136),
  `contrast_checks` (1.139) and `accessibility_tree` (1.140), each with
  the minor that first shipped it, so a client tests a feature by name
  instead of comparing ABI minors. The protocol page's
  [feature table](docs/dashboard-protocol.md#discover-document-features)
  lists them with what each covers. `tests/verify_docs.py` now fails when
  a page introduces an ABI minor after 1.63 that has no feature name.
- Descriptive names for the default choice modes (C ABI 1.149, feature
  name `choice_mode_names`): `radio_mode: "commit_on_move"` and
  `value_policy: "sticky"`. `widget_state` reports the `radio_mode` of
  every radio and the `value_policy` of every select, including the
  defaults (decision D-15). The `choice-mode-names` replay checks them in
  all six languages.
- The `protocol` live-inspector event (C ABI 1.149, feature name
  `protocol_warnings`): while the inspector runs, a request key that the
  runtime ignores (on an operation or a legacy `input` kind that takes no
  fields) is logged with the operation and the `ignored` keys. Termite 0.7
  rejects those keys (decision D-12), so this finds a client's stray keys
  first. Rust exposes `DevtoolsEventKind::Protocol`.
- Error details (C ABI 1.150, feature name `error_details`, API-17):
  `termite_last_error(handle, output, capacity, required)` copies why the
  last call on a session failed, with the two-pass buffer contract, as
  `{"status","kind","op","message"}`: for example `kind`
  `"invalid_request"`, `op` `"submit"` and serde's message naming the
  unknown node kind. Handle 0 reports the calling thread's last
  `termite_open`, `termite_open_with_options` or `termite_close`. A
  successful call clears the detail; `status`, `kind` and `op` are frozen
  and the message text is not. The protocol page's
  [error details](docs/dashboard-protocol.md#error-details) section lists
  the kinds. Every binding now reports the detail: Python fills
  `TermiteError.message` and the new `TermiteError.details`; Go returns the
  new `*termite.ErrorDetail`, which wraps the `termite.Error` code so
  `errors.Is` and `errors.As` keep working; C++ fills `what()` and the new
  `termite::Error::op` and `termite::Error::detail`; Lua adds the detail to
  the error table's `message` and sets its `op` and `detail` fields. A
  rejected request now reads, for example, `Termite error 1 (invalid
  argument) in submit: unknown variant ...` instead of `Termite error 1`.
- `TERMITE_ABI_MAJOR` and `TERMITE_ABI_MINOR` macros in `termite.h`
  (decision D-29), checked against `termite_abi_version()` by a test and by
  `tests/verify_docs.py`.
- A "What ABI 1 freezes" section in the
  [protocol page](docs/dashboard-protocol.md#what-abi-1-freezes) and a
  matching comment at the top of `termite.h`: the exported functions,
  struct layouts, status codes 0 to 11 (12 to 255 reserved), the complete
  capability mask (bit 63 reserved and always zero), the versioned
  formats, the reply-key rule (replies may gain keys and clients ignore
  unknown ones, decision D-14), the browser transport's frozen version 1
  with the inspector envelope internal to `termite-web` (D-16), and the
  legacy surface table (D-13). The accessibility override rule is written
  down: an absent or `null` field is derived, and an empty string is sent
  as empty text (D-28).
- Go API for 1.0, additions (the `prepare-1-0-api` change, API-17, API-24,
  API-27 and API-29). The low-level `termite` package names every C status
  code as a typed `Error` constant (`ErrInvalidArgument`,
  `ErrInvalidHandle`, `ErrWrongThread`, `ErrBufferTooSmall`,
  `ErrInvalidView`, `ErrTerminalError`, `ErrPanic`, `ErrClosed`,
  `ErrInvalidUTF8`, `ErrUnsupported`, `ErrQueueFull`), so callers use
  `errors.Is`, and `Error()` reads `Termite error 3 (wrong thread)`. It
  wraps `termite_snapshot_attributed` as `Session.SnapshotAttributed`
  (decision 29), and adds `OpenHeadless(columns, rows)` and `OpenLive()`.
  `tui.MinABIMinor` (148) is the oldest library the `tui` and `ui` layers
  accept: `tui.Open` and `ui.Run` fail with a typed `*tui.ABIMismatchError`
  that matches `termite.ErrUnsupported`, instead of failing mid-run.
  `ui.Computed[T]` and the `ui.ReadOnly[T]` interface; the typed
  notification options `ui.WithSeverity` with `ui.Severity` constants
  (`SeverityInformation`, `SeverityWarning`, `SeverityError`); the
  `ui.ButtonVariant` constants (`ButtonDefault`, `ButtonPrimary`,
  `ButtonSuccess`, `ButtonWarning`, `ButtonError`); `tui.Node.GetID`;
  scrolling methods on every widget (`ScrollTo`, `ScrollHome`,
  `ScrollEnd`, `ScrollVisible`) and on `ui.Log` (the same plus
  `ScrollOffset`); `ui.DataTable.MoveCursor` and `Sort`; and
  `tuitest.StartHeadless`, which returns a `*tuitest.HeadlessPilot`
  (decision 23), with `AppPilot.Headless()`. A build with cgo disabled now
  stops with a compiler error that names `CGO_ENABLED=1` (`nocgo.go`).
  `docs/stability.md` records the Go module model (decisions 21 and 22):
  the module major follows the C ABI major and stays v1,
  `github.com/vanedaltro/termite/bindings/go` is the permanent import
  path, release candidates push `bindings/go/vX.Y.Z-rc.N`, and the Go
  version floor rule.

- C++ (API-25, API-27, API-28): `Session::live()` and
  `Session::headless(columns, rows)`, `Session::handle()`,
  `Session::snapshot_attributed()` (`termite_snapshot_attributed`, throwing
  `TERMITE_UNSUPPORTED` without the capability) and
  `Session::event_loop_features()`; `termite::status_name`, which names a
  status code, and an `Error(status, detail)` constructor; the authoring
  helpers `row` and `column`, with `std::initializer_list` overloads for
  them and for `table_row`, so `column(1, {label(2, "a"), label(3, "b")})`
  compiles.
- C authoring header: `termite_document_row` and `termite_document_column`
  (API-28), and the `TERMITE_AUTHORING_DEPRECATED` marker.
- Lua (API-17, API-25, API-27): every constant of `termite.h` under its C
  name without the prefix, generated from one table: the status codes
  (`termite.OK` to `termite.QUEUE_FULL`), node kinds and flags, inputs,
  events and `termite.LOOP_*` bits, next to the existing `termite.CAP_*`;
  `session:snapshot_attributed()`; optional sizes in
  `termite.open(headless[, columns, rows])` and
  `session:inject(kind[, columns, rows])`. Lua 5.5 is supported.
- Binding checks: the `bindings` surface of `tests/verify_api_drift.py`
  (`just api-snapshots bindings`, `just preflight bindings`, and the
  `api-drift` job) snapshots `termite_authoring.h`, `termite.hpp` and
  `termite_authoring.hpp` (`tests/public-api/headers.txt`) and the Lua
  module and `termite_authoring` (`lua.txt`), and lists the `termite.h`
  exports each binding does not wrap (`binding-exports.txt`, now empty:
  Go wraps `termite_snapshot_attributed` too). `tests/verify_capabilities.py`
  compares every Lua constant with the header. A new `lua` CI job runs
  `tests/verify-lua.sh` (`just lua`) with Lua 5.4 and Lua 5.5: the Lua
  tests with the native module, the counter, the `parent` notice and every
  fixture through Lua. The release dry run builds the rock with both.
- `docs/stability.md` defines the C authoring, C++ and Lua surfaces: the
  names each header and module exports, the error shape, the constants,
  the accessibility override rule and the C++20 minimum (D-25).

### Changed

- **Breaking (Go):** the Go API changes planned for 0.6 by the 1.0 API
  review (API-07, API-08, API-17, API-23, API-24, API-29). Migration:
  - `termite.Session.Poll` takes a `time.Duration`: write
    `session.Poll(250 * time.Millisecond)` for `session.Poll(250)`. An
    untyped constant still compiles but now means nanoseconds, which round
    up to a 1 ms poll.
  - `termite.Node.Kind` is a `termite.NodeKind`, `termite.Event.Kind` an
    `EventKind`, and `Session.Inject` takes an `InputKind`. Code that uses
    the constants (`termite.Label`, `termite.Tab`, `termite.Quit`) compiles
    unchanged; a `[]uint32` of input kinds becomes `[]termite.InputKind`.
  - An ABI major other than 1 and `Session.Runtime` on a library without
    the dashboard document capability now report `termite.ErrUnsupported`
    (10) instead of `TERMITE_INVALID_ARGUMENT` (1), as `OpenWithOptions`
    already did.
  - `tui.DefaultTokens` and `tui.Roles` are functions that return copies:
    write `tui.DefaultTokens()["accent"]` and `tui.Roles()`. Change an
    app's colors with `tui.WithToken`.
  - `tui.WithSize` takes `int`s and rejects sizes above 65535, like
    `ui.WithHeadless`.
  - `ui.NewComputed` returns a `*ui.Computed[T]` with `Get` and `Watch`
    but no `Set`, so assigning a computed value is a compile-time error
    instead of a panic. Declare such fields as `*ui.Computed[T]`, or as
    `ui.ReadOnly[T]` to accept either kind.
  - `ui.NotifyOption` and `ui.AnnounceOption` are functions over unexported
    configuration structs, so options can no longer write arbitrary
    protocol fields. `ui.Severity` is now a string type: write
    `ui.WithSeverity(ui.SeverityError)` for `ui.Severity("error")`.
    `ui.Variant` takes a `ui.ButtonVariant`; untyped strings such as
    `ui.Variant("primary")` still compile.
  - Internal helpers left the public API: the parity-script helpers
    `tuitest.Script`, `LoadScript`, `ScriptFrames` and `AssertFrames` moved
    to the module's `internal/parity` package (copy them if you used them),
    and `termitetest.UpdateMode`, `ui.RewriteTypeSelectors` and the
    `termite-install` command's `Config`, `Result`, `Install`, `TargetFor`
    and `ShellExports` are unexported. The command's flags and output are
    unchanged.
  - The Go module requires Go 1.24 (it said 1.22, which CI never built).
- **Breaking (C++):** the `Session(bool, uint16_t, uint16_t)` constructor
  is `explicit`, so `termite::Session s = true;` no longer compiles (it
  opened a terminal), and it is deprecated (see Deprecated). The move
  assignment is `noexcept`: it closes the old session the way the
  destructor does, ignoring errors, instead of throwing. Migration: write
  `auto session = termite::Session::live();` or
  `termite::Session::headless(columns, rows)`, and call `close()` before
  assigning when you need its errors.
- **Breaking (C++):** an ABI major mismatch and `runtime()` on a library
  without dashboard documents throw `termite::Error` with
  `TERMITE_UNSUPPORTED` instead of `TERMITE_INVALID_ARGUMENT`, as in
  Python (API-17). `what()` now reads `Termite error 3 (wrong thread)`,
  with a detail after a colon when there is one; compare `Error::status`,
  not the text.
- **Breaking (C++):** the string fields of
  `termite::authoring::Accessible` are `std::optional<std::string>`
  (D-28, API-28). `std::nullopt` keeps the derived value and an empty
  string is now sent as empty text; before, an empty string was left out.
  Migration: leave a field unset instead of assigning `""`, and read a
  field with `.value_or("")` where code read it as a string. Assignments
  and the `with_*` setters compile unchanged.
- **Breaking (Lua):** a failed call raises an error table
  `{status = code, message = text}` instead of the string
  `Termite error N` (API-17). `tostring(err)` returns the message, so
  printing an error is unchanged. A missing feature and an ABI major
  mismatch raise `termite.UNSUPPORTED`. Migration: compare `err.status`
  with the `termite.*` constants instead of matching the text. Argument
  errors stay ordinary Lua error strings.
- **Breaking (Lua):** `termite_authoring.accessible` leaves out a
  relationship key of 0, like the C and C++ helpers (D-28).
- **Breaking (packaging):** the LuaRocks rock is named `termite-tui`
  (D-27): `luarocks install termite-tui`, built from
  `packaging/luarocks/termite-tui-scm-1.rockspec`, with the release asset
  `termite-tui-VERSION-1.rockspec`. It allows `lua >= 5.4, < 5.6`. The
  installed modules are still `termite` and `termite_authoring`; remove an
  older `termite` rock from the same tree first.
- The Lua examples and quick start use the new constants
  (`termite.COLUMN`, `termite.QUIT`) instead of numbers, and the C and
  C++ examples use `row` and `column`, `Session::live()` and
  `Session::headless()`.

- **Breaking (Rust):** growth-prone `termite-tui` types are
  `#[non_exhaustive]` (1.0 API review, API-01 and API-02), so later
  releases can add variants and fields without a major version:
  - the errors `Error`, `ViewError`, `DocumentError`, `PostError`,
    `ReactiveError`, `ImageError`, `SnapshotError` and `StyleError`, and
    `termite-render`'s `MarkupError`;
  - the events and outcomes `Event`, `Input`, `WidgetOutcome`,
    `RuntimeEvent`, `NavigationEvent`, `FocusEvent`, `MotionEvent`,
    `EditEvent`, `CustomEvent`, `DevtoolsEventKind`, `SnapshotOutcome` and
    `browser::PageResponse`;
  - the kinds and modes `Widget`, `ComponentKind`, `Backend`, `Viewport`,
    `OverlayKind`, `ChoiceKind`, `ScreenKind`, `ChartDatasetKind`,
    `SeriesKind`, `RadioMode`, `SelectValuePolicy` and
    `SelectPresentation`;
  - the input types `KeySymbol`, `PointerButton`, `PointerKind`,
    `InteractionInput`, `Modifiers` and `InputModes`, and
    `immediate::CellStyle`;
  - the option, presentation and capability structs `SessionOptions`,
    `TimerOptions`, `WorkerOptions`, `WorkerLaunch`, `ScrollOptions`,
    `HeaderOptions`, `FooterOptions`, `FooterPresentation`, `TableOptions`,
    `TooltipOptions`, `AccessibilityOptions`, `CalendarPresentation`,
    `DevtoolsOptions`, `TransportCapabilities`, `ChartPresentation`,
    `ChartAxis` and `ChartDataset`;
  - the output records `TimerInfo`, `WorkerInfo` and `DevtoolsNode`.

  Migration: add a wildcard arm (`_ => ...`) to a `match` on one of these
  enums outside the crate, and replace struct literals and functional
  record update with the constructors and setters, for example
  `SessionOptions { backend: Backend::Memory, ..SessionOptions::default() }`
  becomes `SessionOptions::new().with_backend(Backend::Memory)`,
  `Modifiers { control: true, ..Modifiers::default() }` becomes
  `Modifiers::CONTROL`, and
  `TableOptions { height: 8, ..TableOptions::default() }` becomes
  `TableOptions::new().with_height(8)`. Fields stay public for reading.
  `Rect`, `Size`, `Cursor`, `KeyPhase`, `ComposePhase`, `EventResult` and
  `immediate::Margin` are closed and stay exhaustive. Deserialized wire
  shapes, replies and replay fixtures are unchanged.
- **Breaking (Rust):** `widget_api::CONTRACT_VERSION` is 2, because widget
  crates that match `KeySymbol` or `PointerKind` exhaustively or build
  `Modifiers` with a struct literal need the migration above.
- **Breaking (Rust):** the public lists are slices, so a new entry is no
  longer a type change (API-03): `document::NAMED_FEATURES` is
  `&[(&str, u16)]`, and `document::LEGACY_FEATURES`, `BUILT_IN_THEMES`,
  `Backend::ALL`, `contrast::Deficiency::ALL` and
  `text::ClusterClass::UNCERTAIN` are `&[T]`. Migration: iterate with
  `.iter()` (or `for &item in LIST`) instead of by value, and do not name
  an array length.
- **Breaking (Rust):** `browser::PageResponse::Rejected::message` is a
  `Cow<'static, str>` instead of `&'static str`. Migration: use
  `message.as_ref()` or build it with `.into()`.

- **Breaking (Rust):** `Error` and `DocumentError` print a short context
  message for wrapped errors (`invalid view`, `invalid stylesheet or style
  value`, `scene operation failed`, ...) and expose the wrapped error only
  through `source()`, so `anyhow` and `eyre` print each message once
  (API-16). `DocumentError` now implements `source()`.
  `Error::UnsupportedOperation` holds an opaque `Unsupported` (read
  `operation()`) and `Error::InvalidSyntax` an opaque `SyntaxProblem` (read
  `message()`). Migration: print the error with its sources (`{:#}` in
  `anyhow`, or walk `source()`) where you printed `Display` alone, and
  replace `Error::InvalidSyntax(message)` with
  `Error::InvalidSyntax(problem)` and `problem.message()`. Scene protocol
  replies and diagnostics carry the same text as before.
- **Breaking (Rust):** `FieldPattern::new`, `TryFrom<String> for
  FieldPattern`, `LogHighlightRule::new` and
  `DocumentError::InvalidLogHighlight` use a termite `PatternError` instead
  of `regex::Error`, so `regex` is not part of the API (API-10). Migration:
  match `PatternError` and print it as before.
- **Breaking (Rust):** `TaskId` is an opaque newtype instead of a `u64`
  alias (D-2): the session assigns it, and `TaskId::get` reads the number.
  `TransitionId` is a newtype too; the methods that take one
  (`start_transition`, `transition_value`, `cancel_transition`,
  `Node::animated`) accept a `u64`. Migration: compare with
  `ticket.get() == 1`, and build a `MotionEvent` id with
  `TransitionId::new(1)`.
- **Breaking (Rust):** `TimerOptions` gains `missed_ticks` and `name` and is
  no longer `Copy`; `WorkerOptions` gains `notify` (API-12). Migration:
  `.clone()` an options value you reuse.
- **Breaking (Rust):** `Session::register_syntax_grammar` takes the
  grammar's `SyntaxLanguageFn` (its `LANGUAGE` constant) instead of a
  `tree_sitter::Language` (API-10, D-10). Callers that pass
  `LANGUAGE.into()` keep compiling. Migration: pass the `LanguageFn`; the
  deprecated `register_syntax_language` takes a `SyntaxLanguage` until 0.7.
- **Breaking (Rust):** the inspector is reachable only through
  `termite::devtools` (D-3, D-10): the root re-exports of `ComputedStyle`,
  `DevtoolsEvent`, `DevtoolsEventKind`, `DevtoolsNode`, `DevtoolsOptions`,
  `DevtoolsStatus`, `FramePass`, `FrameTiming`, `PaintedCell`,
  `StyleDeclaration`, `StyleRule` and `StyleValue` are gone, its records
  are declared unstable, and `devtools::running_servers` is hidden.
  Migration: import them from `termite::devtools`.
- **Breaking (Rust):** the internal helpers `eta_text`, `format_plot_value`
  and `display_value` are no longer public (API-07). Migration:
  `LogView::display_value` replaces `display_value`.
- **Breaking (Rust):** `TerminalIdentity`, `FallbackRow`, `FALLBACK_TABLE`
  and `fallback_row`, hidden items of `termite-render::text`, moved into
  `termite-tui` (API-04), and `termite-tui` pins `termite-render` exactly
  (D-9); `just version-check` checks the pin. Migration:
  `TerminalInfo::fallback_row` reports the row.
- **Breaking (Rust):** the accessibility `Role` variants are CamelCase
  (API-14): `AlertDialog`, `ContentInfo`, `RadioGroup`, `ComboBox`,
  `ListBox`, `ListOption` (was `Option`, which shadowed
  `std::option::Option`), `ListItem`, `TreeItem`, `ColumnHeader`,
  `RowHeader`, `GridCell`, `TabList`, `TabPanel`, `TextBox`, `SearchBox`,
  `ProgressBar`, `Image` (was `Img`) and `MenuItem`. The old names stay as
  deprecated constants, which still work in patterns, and the wire names
  are unchanged.
- `termite-tui`'s dependencies use caret requirements instead of exact
  `=` pins (API-11), so security patches reach users; `tree-sitter` stays
  on `~0.26`, and `Cargo.lock` with `--locked` keeps CI reproducible. The
  only exact pin left is `termite-render`.
- `termite-render`'s serde derives are behind its new default `serde`
  feature (D-5). Types that only derived `Deserialize` (`Underline`,
  `Blink`, `BigTextFont`, `SparklineDirection`, `SparklineSummary` and
  `ProgressKind`) also derive
  `Serialize`.

- Doc comments for the public Python, Go, C and C++ items that had none,
  including the C status codes, node, input and event kinds, `termite_close`,
  `termite_inject`, `termite_poll` and `termite_draw`. Go's capability
  constants are grouped in one documented block. No behaviour or ABI change.
- Python, breaking: `Session.accessibility_tree()` now leaves out cell
  bounds by default, like the pilots and `testing.accessibility_tree`.
  Migration: pass `bounds=True` where the bounds are read.
- Python, breaking: `Log.line_count` is read-only. Migration: write or
  `clear()` the log instead of assigning the count.
- Python, breaking: `reactive.stored(obj)` is now the private `_stored`. It
  was an implementation detail of the descriptor. Migration: read the
  attribute instead.
- Python, breaking for type-checked code: `App.notify(severity=)`, Button
  `variant`, Input `type`, Split and Rule `orientation`, the snapshot
  `update` modes and `compose(phase)` take `Literal` types, and
  `Session(options=)` takes `SessionOptions`. `mypy --strict` now rejects a
  plain `str` or `Dict[str, Any]` variable there. Migration: annotate the
  variable with the alias, such as `severity: Severity = "error"`.
- Python: errors read `Termite error 3 (wrong thread)`, plus `in OP` when
  `Session.call` sent the operation. A missing feature or an ABI major
  mismatch raises `UnsupportedError` (status 10) instead of a plain
  `RuntimeError`. It is still a `RuntimeError`, so existing handlers catch
  it.
- **Breaking (Rust):** `RadioMode::Legacy` is now `RadioMode::CommitOnMove`
  and `SelectValuePolicy::Legacy` is now `SelectValuePolicy::Sticky`
  (API-22). Both stay the defaults. Migration: rename the variant; on the
  wire, `legacy` is still accepted for both fields until 0.7.
- `widget_state` replies for a default radio now carry
  `"radio_mode": "commit_on_move"`, and every select's reply carries its
  `value_policy`. Replies may gain keys in a minor release, so clients that
  ignore unknown keys need no change.
- The ABI 1.0 basic view is labeled legacy-frozen, not deprecated
  (decision D-13): `termite_submit`, `termite_inject`, `termite_poll` and
  `termite_snapshot` in `termite.h`, and the matching `submit`, `inject`,
  `poll` and `snapshot` wrappers of Python, Go, C++ and Lua, point to their
  replacements. They keep working for the life of ABI 1.

- `termite.h` comments (API-32): `termite_capabilities` describes the mask
  instead of carrying `termite_runtime`'s request rules, `TermiteStyle.bold`
  says that only 0 and 1 are accepted, `termite_close` says that a session
  still open at owner-thread exit is closed then, and `termite_waker` says
  not to rely on the waker id equaling the handle. No declaration changed.
- The protocol page's legacy table names the real replacement for
  `termite_poll`: `poll_interaction`, or
  `poll_interaction_with_pointer_boundaries` for hover enter and leave.

### Deprecated

- Python: `termite_tui.Input`, removed in 0.7. Use `InputKind`, which does
  not clash with `termite_tui.widgets.Input`.
- Python: `termite_tui.testing.Pilot`, removed in 0.7. Use `SessionPilot`,
  whose `advance(seconds)` takes seconds. The deprecated name keeps its
  millisecond `advance`, so existing tests run unchanged. The `shift`,
  `control` and `alt` keywords of `press` (write `"ctrl+a"`) and the
  `millis` keyword of `advance` are deprecated as well.
- Python: `EventDriver`, `TerminalDriver`, `HeadlessDriver`,
  `ManualDriver`, `RuntimeSession` and `rewrite_type_selectors` in
  `termite_tui.app`, removed in 0.7. No public API takes a driver:
  `App.run`, `App.run_test` and `App.headless` choose one.
- Python: `termite_tui.widgets.ScrollView`, removed in 0.7. Use
  `VerticalScroll`. Textual's `ScrollView` is a different widget.
- The wire value `legacy` for `radio_mode` and `value_policy`. Use
  `commit_on_move` and `sticky`; `legacy` is removed in 0.7.
- Unknown request keys on operations and legacy `input` kinds that take
  no fields, and on scene nodes, are still ignored in 0.6 and are rejected
  from 0.7 (decision D-12). The `protocol` inspector event lists the ones
  a client sends.
- Each deprecated Python name still works and raises a
  `DeprecationWarning` that names its replacement.

- Go (decisions 20 and 23, API-23 and API-30), each removed in 0.7:
  `ui.ScrollView` and `ui.NewScrollView` (use `ui.VerticalScroll`; Textual's
  `ScrollView` is a different widget); `ui.StartHeadless` and `ui.Pilot`
  (use `tuitest.StartHeadless` and `*tuitest.HeadlessPilot`, which have the
  same methods); `tuitest.AppPilot.Pilot()` (use `AppPilot.Headless()`);
  and `tui.Node.IDValue` (use `Node.GetID`). The deprecated identifiers
  forward to their replacements and carry `Deprecated:` comments, so
  `staticcheck` and `gopls` flag their uses.
- Python 3.9 and 3.10, which no longer receive security fixes upstream.
  Importing `termite_tui` on them raises a `FutureWarning`; 0.7 requires
  Python 3.11 or later. CI now also tests Python 3.14 and 3.15.

The Rust items below still work in 0.6 with a compiler warning and are
removed in 0.7.

- The basic Rust event model (D-1): `Input`, `Session::inject` and
  `Session::poll`. Use `Session::inject_interaction` with an
  `InteractionInput` (`InteractionInput::key(KeySymbol::Tab)`) and read
  with `Session::poll_interaction`, whose `outcome` is the same `Event`, or
  with `Session::next_event`. The C `termite_inject` and `termite_poll`
  are not deprecated: they stay for the life of ABI 1.
- `ImmediateTerminal::next_event(timeout)`: renamed to `poll_event`. In
  0.7 the name `next_event` moves to the asynchronous read that is
  `next_event_async` today, as on `Session` (API-13).
- The `Session` telescopes (API-12): `schedule_timer_with_options`,
  `schedule_timer_with_policy` and `schedule_timer_named` (use
  `schedule_timer_with`); `spawn_worker_with_options`,
  `spawn_worker_with_context` and `spawn_worker_with_notifications` (use
  `spawn_worker_with`); `write_log_with_scroll` and
  `write_log_with_options` (use `write_log_with`); `scroll_to_forced` and
  `reveal_component_forced` (pass `ScrollOptions::default().forced()` to
  the `_with` forms); `headless_with_input` (use
  `Session::open(SessionOptions::headless(size).with_input(modes), theme)`)
  and `live_with_input` (use
  `Session::open(SessionOptions::new().with_input(modes), theme)`).
- The bare `Node` builders (API-15): `identified`, `styled`, `class`,
  `focusable` and `maximizable`. Use `with_id`, `with_style`, `with_class`,
  `with_focusable` and `with_maximizable`.
- `termite::Frame`, renamed to `RenderedFrame`, and `termite::Direction`
  (`termite_render::bidi::Direction`), renamed to `TextDirection` (API-14).
- The old accessibility `Role` variant names (see Changed).
- `widget_api::Node::with_accessibility`: use
  `Node::with_accessible(Accessible::from(accessibility))`, which works on
  every node (API-14).
- `SyntaxLanguage` and `Session::register_syntax_language`: register the
  grammar's `SyntaxLanguageFn` (API-10).
- `termite_render::rendered_graphemes`, which ignores the active width
  profile (use `text::rendered_clusters`), and the root
  `termite_render::display_symbol` (use `text::display_symbol`) (API-33).

- C++: the `termite::Session(bool, uint16_t, uint16_t)` constructor
  (`[[deprecated]]`): use `Session::live()` or
  `Session::headless(columns, rows)` (API-25).
- C++: `termite::authoring::group(key, vertical, nodes)`: use `row` or
  `column`. C: `termite_document_group`, marked with
  `TERMITE_AUTHORING_DEPRECATED`: use `termite_document_row` or
  `termite_document_column` (API-28).
- Lua: the 0-based `parent` field of `session:submit` nodes (D-26). In 0.7
  `parent` becomes the 1-based Lua index of the parent node, so
  `parent = 1` names the first node. 0.6 has no other spelling: the
  notice is documentation plus a one-time warning that Lua prints when
  warnings are on (`lua -W` or `warn("@on")`).

### Removed

- **Breaking (Rust):** the root re-exports of the inspector records, the
  public `eta_text`, `format_plot_value` and `display_value` helpers, and
  the hidden `termite_render::text` fallback-table items. Changed above
  lists each with its migration.
- Go: the exported internals listed under Changed (the parity-script
  helpers, `termitetest.UpdateMode`, `ui.RewriteTypeSelectors` and the
  `termite-install` helpers) are no longer part of the public API.

### Fixed

- Python's `RadioSet` showed only one option and, with no `value`, could
  not mount: it sent a legacy radio (one row, arrow keys cycle and commit).
  It now uses the runtime's `set` radio mode like Go's: every option has
  its own row, arrow keys move a cursor, and Space, Enter or a click
  presses an option and posts `RadioSet.Changed`. Both the Python and the
  Go `RadioSet` now size the control to one row per option (Go's showed
  only the first row).
- Python's `Timer.resume()` and Go's `Timer.Resume` fired at once after a
  pause longer than the timer's period, because they restored the deadline
  saved at the pause. They now send the `continue` control, so the timer
  continues the time it had left, as in Textual. The log viewer and
  dashboard cookbook starters no longer call `reset()` after resuming.
- The testing guides now say that one `advance` longer than several
  periods of an interval runs its callback once (missed ticks are
  coalesced by default); step one period at a time, or use the `catch_up`
  missed-tick policy on a raw `timer` request, to see each tick.
- The `ImmediateRenderer` documentation linked to `BrowserPage`, which does
  not exist without the `web` feature, so `cargo doc` without features
  reported a broken link.
- The documentation of `Node::with_tooltip` had attached to
  `Node::with_accessible`, which showed both descriptions.
- Documentation checked against the 0.5.0 release (Milestone 11). The
  stability policy states ABI 1.147 as current (it said 1.137), says each
  release pushes the Go module tag `bindings/go/vX.Y.Z` and uploads the
  LuaRocks rockspec, counts Lua among the Windows CI checks, and lists Intel
  macOS, Linux arm64 and musl, and Windows on Arm as release-built tier 2
  platforms. The widget guide no longer calls the screen-reader mode and the
  browser ARIA mirror planned, the graphics roadmap is marked historical, and
  the support matrix is no longer titled as Milestone 6's. The README and
  the website's start page list every showcase scene and the system
  monitor, the README lists the system monitor among the playground demos,
  CONTRIBUTING names the Windows CI job, the guides index says the guides
  follow the main branch, and SECURITY.md lists 0.5.x as the supported
  release line.

## [0.5.0] - 2026-12-09

Adds Rust immediate mode, a stable contract for third-party widgets,
benchmarks, fuzzing, wider prebuilt packages (Linux Arm64 and musl, Intel
macOS, Windows on Arm, Homebrew, vcpkg, LuaRocks and a Go installer), and
Milestone 10: Unicode text handling (width profiles, cluster-aware editing,
bidirectional text, input-method composition, line breaking) and
accessibility (a semantic tree, a terminal screen-reader mode, a browser
ARIA mirror, accessible palettes and contrast checks), at C ABI 1.147.
The new text and accessibility behaviour is opt-in, and clients built
against earlier 1.x ABIs keep working.

### Added

- Wider prebuilt packages (hardening track). The release workflow adds C
  library archives for `aarch64-unknown-linux-gnu`, `x86_64-` and
  `aarch64-unknown-linux-musl` (shared and static libraries),
  `x86_64-apple-darwin` and `aarch64-pc-windows-msvc`, and
  `manylinux_2_28_aarch64`, `musllinux_1_2_x86_64`,
  `musllinux_1_2_aarch64` and `win_arm64` wheels, each smoke-tested on
  its own architecture (fresh Alpine and `python:alpine` containers for
  musl, Rosetta 2 for x86_64 macOS, a Windows 11 Arm runner).
- Every C archive ships a relocatable pkg-config file,
  `lib/pkgconfig/termite.pc`, and the macOS library's install name is now
  `@rpath/libtermite_ffi.dylib` instead of the build path.
- `packaging/`: a Homebrew formula, a vcpkg overlay port and a LuaRocks
  rockspec, rendered with the archive checksums by `packaging/render.py`,
  installed from freshly built archives in the release dry run and
  attached to each GitHub release. None is submitted to a registry; the
  `luarocks` job uploads the rockspec only on a tag release with the
  `LUAROCKS_API_KEY` secret and `PUBLISH_LUAROCKS=true`.
- Go: `go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@vX.Y.Z`
  downloads the matching release archive, verifies its SHA-256 and prints
  the cgo settings; `-tags termite_pkgconfig` takes them from `termite.pc`.
  Tag releases push the Go submodule tag `bindings/go/vX.Y.Z`.
- Lua on Windows: `tests\build-msvc-lua.cmd` builds Lua 5.4 and the Lua
  module with MSVC, and Windows CI runs the Lua counter and replays every
  fixture through Lua.
- `just packaging` and `just archive-check`, and
  `tests/verify_packaging.py`, which CI runs on Linux and macOS.
- `docs/install.md` starts with one-command installs per language and a
  platform table.
- Fuzzing (H track): a `fuzz/` crate with eight cargo-fuzz targets for
  scene documents and operation sequences, chart values at the edges of
  `i64` and `f64` (including NaN through the Rust API), stylesheets,
  terminal input (keys, the Kitty keyboard protocol, SGR and X10 mouse,
  bracketed paste), Markdown, syntax highlighting, image decoding and
  arbitrary C ABI call sequences. Seed corpora come from the replay
  fixtures. A nightly workflow runs each target for five minutes and
  uploads crash inputs, and pull requests run each for 30 seconds. The
  crate is its own workspace, outside the root workspace and the release
  profiles. Guide: `docs/fuzzing.md`; recipes: `just fuzz`, `just fuzz-all`,
  `just fuzz-repro`.
- Real-terminal checks: the quick start, the gallery, the image fallback
  and the system monitor run in tmux (keys, bracketed paste, mouse clicks,
  resizes and tmux's own view of the terminal modes), GNU Screen and
  xterm.js in Chromium on every push (`just real-terminals`).
  `docs/terminal-compatibility.md` adds a manual release checklist and a
  results table for Windows Terminal, Kitty, iTerm2, WezTerm and Alacritty.
- `just preflight` runs locally the checks that used to fail only in CI:
  strict C11 and C++ compiles with `-pedantic` (also against glibc and
  MinGW headers with zig), clippy and check for the Windows MSVC, Windows
  GNU and Linux targets, mypy `--strict`, `go vet` for Windows and Linux, a
  lint against fixed sleeps added to tests, and OpenSpec validation.
- A semver-stable contract for third-party widgets, `termite::widget_api`
  (contract version 1). A widget implements `CustomWidget` (`render`,
  `measure`, `focusable`, `handle_event`, `parts`, `classes` and placeholder
  `accessibility`) once: `Frame::render_custom` and `widget_api::dispatch`
  use it in immediate mode, and `Node::custom_widget` with a `WidgetHandle`
  mounts it in a retained view, which focuses it, routes keys, pointer
  reports, pastes and focus changes to it, repaints it after a consumed
  input and queues its messages as `custom_message` outcomes. Type
  selectors match its type name, `classes()` adds state classes and parts
  are styled as `.<type>--<part>` children. `widget_api::testing` draws a
  widget in both modes and compares them. The module documents what
  counts as a breaking change.
- Scene-protocol custom widgets (ABI 1.138): a `custom` node with a type
  name, a natural size, drawing commands, `can_focus` and accessibility
  metadata, whose inputs are queued as `custom_event` outcomes for the
  application to handle. Python subclasses
  `termite_tui.widgets.CustomWidget` (`render(canvas)` and `on_event`), and
  Go mounts `ui.NewCustomWidget` with a `CustomPainter`. Existing scenes
  replay unchanged.
- A `cargo generate` template for widget crates, `templates/termite-widget`,
  with a sample widget, both-mode snapshot tests, a demo, a README and a CI
  workflow. CI instantiates it out of tree and runs its checks
  (`just widgets`).
- Two example community widgets, `termite-widget-knob` (a rotary gauge) and
  `termite-widget-gantt` (a timeline), as unpublished crates whose
  examples draw identical frames in immediate and retained mode.
- The [writing widgets guide](docs/writing-widgets.md).
- `SessionOptions` implements `Default` (a fullscreen Crossterm session).

### Changed

- The Python app layer types `Widget.render` as a loosely typed callable
  attribute, so `CustomWidget` subclasses can override it as
  `render(self, canvas)` under `mypy --strict`. Text widgets still
  override `render(self) -> str`, and runtime behaviour is unchanged.

### Milestone 10: text handling and accessibility

Unicode text handling and accessibility, delivered at C ABI 1.139 to 1.147
(PRs #59 to #68 and #70). The new modes (width profiles, bidirectional
text, line breaking, word movement, terminal caret following, the
screen-reader mode, the accessible palettes and reduced motion) are
opt-in; the changes that apply without opting in are listed under
Changed. Every existing fixture replays byte-identically. Three manual
checks are pending: measuring text widths in the graphical terminals, and
hearing the terminal screen-reader mode and the browser mirror with real
screen readers.

#### Added: text handling

- Unicode text core (text package A): `termite::text`
  (`termite_render::text`, alloc-only) segments grapheme clusters with an
  ASCII fast path and measures them under a `WidthProfile`: a `unicode`,
  `grapheme` or `codepoints` base, East Asian ambiguous characters narrow
  or wide, and width overrides for twelve cluster classes (VS16 and VS15
  sequences, ZWJ sequences, skin tones, flags, keycaps, tag sequences,
  conjoining jamo, Indic clusters, ambiguous characters). Rich text,
  `CellBuffer`, `replace_cells`, the retained painter, tables, choices,
  charts (no more two-cell clamp), stylesheet `hatch` and fill glyph checks
  and immediate mode all measure through it.
- Opt-in session text width (ABI 1.142): `Session::set_text_width` with
  `TextWidth`, the `text_width` and `text_width_state` requests, the
  `text_width_profiles` and `text_width_probe` feature names, and the
  `TERMITE_TEXT_WIDTH` environment variable for live sessions. A fallback
  table picks a row by terminal identity (XTVERSION, `TERM_PROGRAM`,
  `WT_SESSION`, `VTE_VERSION`, `TERM`), with rows measured in tmux 3.8,
  GNU Screen 4.00.03 and xterm.js 5.5.0. The width probe (live Crossterm
  sessions on Unix) measures every class in one write with one deadline,
  queries and enables DEC mode 2027 and restores it on close. With any
  setting other than the default, the terminal writers re-synchronise the
  cursor after clusters of uncertain width (ECH, the cluster, CHA). The
  default setting draws and writes exactly as before.
- The `text_probe` example prints a terminal's measured widths next to its
  fallback row, and `just text-probe` drives it in a pseudo-terminal.
- The `text-corpus` replay draws every line of the mixed-script corpus in
  a label (and the lines without control characters in a field) through
  all six languages, and Rust tests check the corpus's clusters, widths,
  painting and wrapping.
- Text benchmarks: `text_ascii_wrap` (gated), `text_mixed_wrap`,
  `editor_type_ascii`, `editor_type_cjk` and `emoji_label_update`.
- Opt-in word movement and deletion in fields and editors (text package
  B): with `Editor::word_movement` (scene `options.word_movement`),
  Ctrl or Alt with Left/Right moves to the previous word start or the next
  word end, Shift extends the selection, Ctrl/Alt+Backspace and Delete
  delete to there, and Alt+B, Alt+F and Alt+D (what macOS terminals send
  for Option) do the same. Words follow UAX #29 word boundaries and never
  split a grapheme cluster; Chinese, Japanese and Thai step one cluster at
  a time, masked fields move and delete to the line ends, and template
  fields keep their group keys. Without the option these keys stay free
  for application bindings, as before.
- Editor `widget_state` reports `cursor_grapheme`, `selection_graphemes`
  and `cursor_column` beside the byte offsets (ABI 1.143), and Rust has
  `Editor::cursor_grapheme`, `selection_graphemes` and `cursor_column`.
  The [text-editing replay](tests/fixtures/text-editing.ndjson) checks
  them and word movement in all six languages.
- `termite_tui.testing.clusters` splits text into grapheme clusters with
  the Python standard library (it agrees with every corpus line).
- Committed text and input-method composition (ABI 1.141, text package
  D.1 to D.4 and E.2). `InteractionInput::Text` carries committed text not
  tied to one key and `InteractionInput::Compose` a composition step
  (`start`, `update` with a byte-offset caret, `commit`, `cancel`); both go
  to the focused text recipient, and custom widgets receive
  `WidgetInput::Text`. Fields and editors keep a `Preedit` outside their
  value (`Editor::compose`, `Editor::preedit`), paint it at the caret with
  an underline and the new `preedit` stylesheet part, commit it as one
  undo step and one `changed` event, and drop it on Escape, focus change,
  screen change and unmount; keys wait while it is open. Masked fields
  show mask characters and template fields the slots it would fill. The
  scene protocol accepts `text` and `compose` inputs in
  `inject_interaction` and browser and WebAssembly packets, lists the
  `text_input` and `input_composition` feature names, and replays the
  [composition fixture](tests/fixtures/input-composition.ndjson) in all
  six languages.
- Opt-in terminal caret following: `Session::set_terminal_caret` with
  `TerminalCaret::Follow` (scene `set_terminal_caret`, `terminal_caret`)
  moves the hidden terminal cursor to the focused field or editor caret
  after each draw, so terminal input methods draw their preedit there. The
  default leaves terminal output unchanged.
- Browser input methods and preedit reporting (ABI 1.144, feature name
  `frame_caret`, text package D.5, D.6, E.4 and E.7). A preedit lines
  up with its painted cells under every width profile (see Changed). `widget_state`
  adds `preedit` (`text`, byte-offset `caret`) while a composition is open;
  the new `frame_state` operation and browser and WebAssembly frames report
  the focused caret cell as `caret` (`Frame::caret` in Rust), and the
  binary snapshot layout is unchanged. The bundled browser page (and the
  WebAssembly demos) keeps a hidden `textarea` on that cell and gives it
  the keyboard focus while a field or editor is focused, maps
  `composition*` events to `compose` inputs and `beforeinput` text and
  multi-scalar keys to `text` inputs, and leaves `isComposing`, `Process`
  and `Dead` keys to the input method. Python `Pilot.compose`,
  `Pilot.text` and `Input.preedit`/`TextArea.preedit`, Go `tui.Compose`,
  `tui.Text`, `App.Preedit` and tuitest `Pilot.Compose`/`Pilot.Text`, C
  `termite_document_compose`/`termite_document_text_input`, C++
  `termite::authoring::compose`/`text_input` and Lua
  `termite_authoring.compose`/`text_input` build the inputs. The
  [preedit replay](tests/fixtures/input-preedit.ndjson) runs in all six
  languages.
- Opt-in bidirectional text (ABI 1.145, text package C): `Session::set_bidi`
  with `BidiMode` (`off` by default, `on`, `auto`), the `bidi` and
  `set_bidi` requests, the `bidi_text` feature name and `TERMITE_BIDI` for
  live sessions. Labels, buttons, rich text and table cells are wrapped in
  logical order and each display line is reordered with the Unicode
  bidirectional algorithm (`unicode-bidi`, alloc-only, in the new
  `termite_render::bidi` module with a mirroring table and a prefilter that
  skips text without right-to-left characters); `start` and `end`
  alignment follow the paragraph direction from the new inherited
  `direction` stylesheet property (`auto`, `ltr`, `rtl`). Fields and
  editors show each line in visual order, move Left and Right by screen
  cell on lines with right-to-left text (the `caret_movement` editor option,
  `Editor::caret_movement`, selects logical movement), paint selections as
  several segments and map pointer hits to logical offsets; screen
  selection copies logical text. While reordering, a live terminal is asked
  for explicit bidi mode (`CSI 8 l`), restored on suspend and close.
  `RichText::layout_with_bidi`, `AttributedRichText::layout_with_bidi` and
  `CellBuffer::paint_with_bidi` take the context explicitly in `no_std`
  builds. With reordering off, every frame and terminal byte is unchanged.
- `tests/fixtures/text-corpus/bidi-expected.json`: the expected visual order
  of the corpus lines with right-to-left text, and the `bidi-text` replay.
- Opt-in Unicode line breaking (ABI 1.147, text task A.11): the
  `text-wrap: unicode` stylesheet value, advertised as
  `unicode_line_breaks`, word-wraps labels, button captions, rich text,
  markup and Markdown views at UAX #14 line-break opportunities
  (`unicode-linebreak` 0.1.5, alloc-only, Apache-2.0): between CJK
  ideographs, kana and Hangul syllables, never before closing punctuation,
  after U+200B ZERO WIDTH SPACE and U+00AD SOFT HYPHEN, never at U+2060
  WORD JOINER or no-break spaces. Rust has `text::LineBreaks`,
  `text::line_break_opportunities` and `TextFlow::line_breaks`. Thai, Lao,
  Khmer and Burmese words still break only at spaces and U+200B (UAX #14
  needs a dictionary for them). Without the value, wrapping is unchanged.
  The `line-breaks` replay and Rust tests check the CJK and U+200B corpus
  lines, and the corpus wrapping test runs every line under `unicode`.
- The [text handling guide](docs/text-handling.md) covers every text feature: a settings overview,
  line breaking, per-language notes and how to set each option from
  Python, Go, C, C++ and Lua. `docs/terminal-compatibility.md` has a
  pending checklist and an empty results table for measuring the
  graphical terminals with `text_probe`.

#### Added: accessibility

- A semantic accessibility tree (accessibility package A,
  ABI 1.140). `termite::accessibility` derives WAI-ARIA 1.2 roles, names,
  descriptions, values, states, levels, set positions, live regions,
  relationships and cell bounds from the arranged frame of the active
  screen, with a built-in mapping for every component, choice kind and pane
  mode; layout containers fold away, a modal screen hides the screen
  beneath, tables, trees and structured lists expose only their arranged
  rows, and charts are described instead of drawn. `Node::with_accessible`
  and the scene `accessible` field override the role, name, description,
  value text, live politeness and relationships or hide a node; an unknown
  role or an unmounted relationship is an invalid view. Custom widgets'
  accessibility metadata joins the tree. New operations
  `accessibility_tree`, `accessibility_text` (the linear screen-reader
  rendering), `accessibility_events` (focus, name, value and state changes
  and announcements) and `announce`, with the Rust methods
  `Session::accessibility_tree`, `accessibility_text`,
  `poll_accessibility_event` and `announce`. Notifications and field
  validation failures are announced, live nodes are coalesced to one
  announcement per 500 ms, progress bars report every tenth, and the last
  50 announcements are kept. The tree is derived only while something asks
  for it, so other sessions and every existing fixture are unchanged. The
  browser inspector gains an Accessibility tab.
- Terminal screen-reader mode (accessibility package B,
  ABI 1.146). `AccessibilityOptions` in `SessionOptions` and the
  `accessibility` open option (`screen_reader`, `reduced_motion`,
  `environment`) turn it on; `AccessibilityOptions::from_environment()`
  samples `TERMITE_SCREEN_READER` and `TERMITE_ACCESSIBILITY`
  (`screen-reader`, `reduced-motion`) only when the application asks. In
  the fullscreen, fixed and inline viewports the session then writes a
  linear transcript instead of painting cells: no alternate screen, cursor
  positioning, colour or blink, the cursor after the last line. It holds
  the screen outline on open, push, pop, mode switch and modal, one line
  per focus move and per value or state change of the focused item, and
  announcements with `Alert:` before assertive ones; reduced motion stays
  on. Ctrl+Alt+R, Ctrl+Alt+S and Ctrl+Alt+N reread the focused item, the
  screen and the last ten announcements; they are listed in the help panel
  and rebindable. `AnnouncementSink` and `Session::set_announcement_sink`
  redirect the lines; `screen_reader` and `screen_reader_transcript` (and
  `Session::set_screen_reader`, `review`, `take_screen_reader_lines`) serve
  headless sessions, with the `screen_reader_mode` feature name and the
  [screen-reader replay](tests/fixtures/screen-reader.ndjson). The
  `screen_reader` example and `gallery -- --screen-reader` show it, and
  `just screen-reader` checks the bytes in a pseudo-terminal. The first
  outline waits until the screen has content, so an application that
  measures the screen before mounting still gets the outline of its
  mounted screen.
- Browser and WebAssembly ARIA mirror (accessibility package
  C; browser frame protocol only, no new scene operation). The connect
  packet takes `accessibility: true` and `preferences` (the page's
  `prefers-reduced-motion`, `prefers-contrast` and `forced-colors`); frame
  responses carry the semantic tree with a `revision` only when it
  changed, new `announcements`, and `reduced_motion`; new `preferences`
  and `accessibility_action` packets (`focus`, `activate`, `increment`,
  `decrement`, `expand`, `collapse`, `select`) route through the
  application's dispatch like other input. `BrowserHost` and `BrowserPage`
  share the code, so the WebAssembly demos get it unchanged. The painter
  sets `role="application"` and `aria-activedescendant` on `#screen`, hides
  the painted cells from assistive technology, keeps a keyed, invisible
  mirror of the tree over the cells (a reader's press on a mirror element
  sends an action) and fills polite and assertive live regions. Its blink
  now also stops when the session's reduced-motion flag is on.
  `Session::host_preferences` and `set_host_preferences` record the
  reported preferences without acting on them. The page looks the same.
- Accessible palettes (ABI 1.139): `high-contrast-dark` and
  `high-contrast-light`, where every text token reaches WCAG AAA (7:1) on
  `background`, `surface` and `panel`, and `colorblind-dark` and
  `colorblind-light`, which reach AA (4.5:1) and carry severity by a
  blue / yellow / reddish-purple split that stays at least 0.09 apart in
  OKLab under simulated protanopia, deuteranopia and tritanopia.
  `switch_theme` selects them by name without registration and their names
  are reserved; `theme_names` still lists only registered palettes. Rust:
  `ThemePalette::high_contrast`, `ThemePalette::colorblind`,
  `ThemePalette::named` and `BUILT_IN_THEMES`. The default `dark` and
  `light` palettes are unchanged.
- Contrast checks (ABI 1.139): the `termite::contrast` module with the
  WCAG 2.x luminance and ratio, AA, AAA and the 3:1 non-text threshold,
  OKLab and colour-vision simulation; the `theme_contrast` operation
  (`Session::theme_contrast`), which checks a palette after the session's
  palette handling and colour depth and reports terminal palette colours as
  unknown; the `contrast_audit` operation (`Session::contrast_audit`),
  which lists low-contrast text runs of the arranged frame; and
  `devtools_contrast_overlay` (`Session::set_contrast_overlay`) with a
  Contrast panel in the browser inspector that marks the findings in the
  terminal.
- Reduced motion (ABI 1.139): SGR slow and rapid blink is kept out of the
  terminal output of every backend and viewport while reduced motion is on
  (the frame keeps the attribute), and applications read the state with
  `Session::reduced_motion` or `{"op":"reduced_motion"}` without `enabled`.
  `termite::testing::without_blink` returns the frame a live session writes.
- Accessibility in the language layers (accessibility package
  E.1 to E.3, no ABI change). Python: widget keywords and properties
  `accessible_name`, `accessible_description`, `role`, `live` and
  `accessible_hidden` (checked by mypy --strict), `Widget.accessible` with
  `termite_tui.app.Accessible` (value text, role description and
  relationships to other widgets), `App.announce`, the `App.reduced_motion`
  property, `App.screen_reader`, and `run(screen_reader=...,
  host_preferences=...)` (also on `run_async`, `run_sync`, and
  `screen_reader` on `run_test` and `headless`); the low-level `Session`
  gains `announce`, `accessibility_tree`, `accessibility_text`,
  `accessibility_events`, `reduced_motion`, `screen_reader` and
  `screen_reader_transcript`. Go: `ui.AccessibleName`,
  `ui.AccessibleDescription`, `ui.Role`, `ui.Live`, `ui.AccessibleHidden`
  and `ui.Accessible` with setters, `App.Announce` (`ui.Assertive()`),
  `App.ReducedMotion`, `SetReducedMotion` and `ScreenReader`, and
  `WithScreenReader`, `WithReducedMotion` and `WithHostPreferences` in
  both `ui` and `tui`; `tui.Node.Accessible` and `AccessibleName` and
  typed `tui.App` queries. Host preferences stay opt-in in both layers.
  Python and Go pilots get `accessibility_tree`, `accessibility_text`,
  `accessibility_events`, `accessible`, `screen_reader_transcript` and
  accessibility snapshots (`NAME.a11y.txt` and `NAME.a11y.json`, through
  `termite_tui.testing` and `termitetest.CheckAccessibility`). C:
  `TermiteAccessible`, `termite_document_accessible`,
  `termite_document_button` and request writers for `announce`, the
  accessibility queries, `reduced_motion` and the screen-reader
  operations, wrapped by `termite::authoring` in C++ and
  `termite_authoring` in Lua. An `accessibility` example in C, C++, Lua,
  Python and Go names two icon-only buttons; the consumer checks compare
  it across languages and drive it in a pseudo-terminal.
- The [accessibility guide](docs/accessibility.md) explains how to turn on
  each mode in every language, the role mapping, overrides, the palettes
  and contrast tools and the reduced-motion behaviour, and holds the manual
  screen-reader audit checklist (VoiceOver, NVDA and Orca), whose results
  are pending. The [support matrix](docs/support-matrix.md#assistive-technology)
  lists each reader and host as a pending manual check.

#### Changed

- NEL (U+0085), LINE SEPARATOR (U+2028) and PARAGRAPH SEPARATOR (U+2029)
  end a line wherever LF does, instead of being drawn as U+FFFD or as a
  one-cell glyph. `termite_render::rendered_graphemes` reports every hard
  break, CR LF included, as `"\n"`.
- Text lengths and matching count grapheme clusters everywhere: the
  reactive `Text { min_length, max_length }` rule (it counted code points,
  unlike the field `length` validator), select type-ahead ranking, and
  `fuzzy_match`, which compares whole clusters so a combining mark never
  matches alone; its `offsets` list every character of a matched cluster.
  Stylesheet diagnostics report cluster columns. Text without multi-
  character clusters gives the same results as before.
- Fields and editors measure with the session's width profile: caret
  position and width, scroll limits, soft-wrap rows, pointer hits,
  Up/Down columns and template carets now match what is painted when a
  `text_width` setting is active. The default profile measures exactly as
  before.
- The Rust `Pilot::type_text` and Python `Pilot.type` (session and app
  pilots) send a cluster of several characters, such as an emoji sequence
  or a letter with combining marks, as one `text` input instead of one key
  per character. Single characters are still pressed as keys.
- Live sessions with key phases on Unix request Kitty progressive
  enhancement flag 16 (report associated text) and read the terminal
  input with Termite's own decoder instead of Crossterm's, which drops the
  associated text. A key now reports the character its layout types
  (Shift+a is `A`, AltGr and dead-key results arrive as typed), and keys
  that type several scalars arrive as one `text` input. Mouse, paste,
  focus, resize and other key reports decode as before; Windows keeps
  Crossterm's reader, and sessions without key phases are unchanged.
- `TextFlow` has a new `line_breaks` field and implements `Default`.
  Struct literals add `line_breaks: LineBreaks::Spaces` (the previous
  behaviour) or `..TextFlow::default()`.
- `SessionOptions` has a new `accessibility` field. Struct literals that
  list every field add `..SessionOptions::default()` or
  `accessibility: AccessibilityOptions::default()`; JSON open options are
  unchanged.
- Under the no-colour preference or monochrome depth, the focused tab
  strip's active tab and a focused calendar's selected date are drawn in
  reverse video, because their focus background was lost without colour.
  Output with colour is unchanged.

## [0.4.1] - 2026-12-08

### Security

- Update serde_json to 1.0.157 in the prebuilt C libraries and Python wheels
  (RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659). The most
  relevant one for Termite is RUSTSEC-2026-0650: parsing deeply nested JSON
  from untrusted input could overflow the stack. Rust users of 0.4.0 get the
  fix with `cargo update -p serde_json`. Released from the `release/0.4`
  branch; `main` has the same update from #49.

## [0.4.0] - 2026-12-06

Adds an idiomatic Python application layer with asyncio support, an
idiomatic Go layer, and an embeddable event loop with a Tokio integration
for Rust, at C ABI 1.136. Clients built against earlier 1.x ABIs keep
working.

### Added

- The Go component layer, the `ui` package in `bindings/go/tui/ui`, closes
  the gap with the Python application layer. Widget types with string ids
  and classes (`Label`, `Button`, `Input`, `TextArea`, `Checkbox`,
  `Switch`, `RadioSet`, `Select`, `ListView`, `DataTable`, `Tree`,
  `Markdown`, `Log`, `ProgressBar`, `Sparkline`, the chart family,
  `BigText`, `Digits`, `Tabs`, `TabbedContent`, `Split`, `Header`, `Footer`
  and the containers) are composed by `Compose(*ui.Composer)` methods, and
  your own widgets embed a built-in one. Generic `Reactive[T]` values have
  watchers, validation, computed values and recomposition, and a change
  sends one keyed `update` operation instead of resubmitting the scene.
  Typed messages bubble from the widget to its containers, the screen and
  the app, where `ui.On[ButtonPressed]("#save", fn)` handlers with
  selectors can `Stop` them or `PreventDefault`. Screens and modals return
  results through callbacks or `PushScreenWait(ctx, screen)`; bindings run
  action strings with arguments and the built-in actions; Ctrl+P opens the
  command palette; `SetInterval` and `SetTimer` run on the session clock;
  `RunWorker` starts goroutines whose context is cancelled with their
  owner; `App.Do`, `Worker.Post` and `Exit` are safe from any goroutine;
  and `ui.Run(ctx, app)` waits for every worker before it returns.
  `tuitest.RunTest(t, app, columns, rows)` adds a pilot like Python's
  `run_test`. The new `ui_counter`, `ui_todo` and `ui_stopwatch` examples
  port the Python apps and draw every frame of the shared scripts in
  `tests/parity/` exactly as they do. The `tui` package is unchanged.
  Guide: `docs/go.md`.

- Rust immediate mode, the `termite::immediate` module (Milestone 9). An
  `ImmediateTerminal` lets the application own its loop and redraw every
  frame with `terminal.draw(|frame| ...)`; Termite still diffs the cells,
  writes only the changes and applies the color policy, capability
  fallbacks, snapshots and SVG export. `Frame` offers `area`,
  `buffer_mut`, `render_widget`, `render_stateful_widget`,
  `set_cursor_position` and `render_node` (any retained node drawn into a
  rectangle). `Buffer` keeps wide glyphs whole and takes `CellStyle`
  patches; `Layout` splits areas with `Length`, `Min`, `Max`,
  `Percentage`, `Ratio` and `Fill` constraints, flex modes, margins and
  spacing. `ImmediateWidget` and `StatefulImmediateWidget` are
  implemented by `Block`, `Paragraph`, `Tabs`, `List` (with `ListState`),
  `Clear` and Termite's data widgets (`LineGauge`, `Sparkline`,
  `ChartPresentation`, bar charts, histograms, heatmaps, pie charts, big
  text and rich text). `Node::immediate` embeds an immediate region in a
  retained view, `ImmediateRenderer` presents frames through a session
  another transport drives (a `BrowserPage` for WebAssembly), and
  `next_event`, `next_event_async` and `waker` give immediate apps the
  event loop, posting, Tokio and resize. `termite-render` gained
  `CellBuffer::put_glyph` and `restyle` and `Rect::inner`, `union`,
  `offset`, `intersects`, `area`, `rows` and `columns`. New example
  `immediate_demo` (tabs, gauges, sparkline, list, chart, a retained
  table), whose retained version draws identical frames. Guides:
  `docs/immediate-mode.md` and `docs/porting-from-ratatui.md`. No ABI
  change.
- `crates/termite-ratatui-compat`, an unpublished adapter that implements
  Ratatui's `Backend` over an `ImmediateTerminal` and draws Ratatui
  widgets into Termite frames. It is a separate workspace with its own
  lockfile, so Termite's crates and release profiles stay Ratatui-free;
  `tests/verify_dependency_profiles.py` now checks that boundary too.
- An idiomatic Go layer, the `tui` package in `bindings/go` (Milestone 8).
  `tui.Open` takes functional options (`WithHeadless`, `WithSize`,
  `WithStylesheet`, `WithBinding`, `WithToken`, `WithTheme`, ...), a
  declarative builder (`Label`, `Button`, `Row`, `Column`, `Input`,
  `Table`, `Chart`, ...) describes the scene with string ids while keys
  stay internal and stable, and `App.Run(ctx)` owns the event loop until
  its context is cancelled or the app quits, delivering typed events
  (`ButtonPressed`, `InputChanged`, `KeyPressed`, `Action`, `Resize`,
  `Posted`, `Quit`, ...) on `App.Events()`. `Post`, `Wake` and `Quit` are
  safe from any goroutine through the wakeable event loop, and other calls
  made while `Run` is active are handed to the loop goroutine. Keyed
  helpers (`SetText`, `Update`, `AppendPoints`, `SetBigText`) avoid
  resubmitting the scene, and `tuitest` adds a pilot and snapshot
  assertions on `termitetest`. New examples: `examples/app_counter`, which
  draws the Python counter's frames byte for byte, and the goroutine-fed
  `examples/live_chart`. The low-level `termite` package is unchanged.
  Guide: `docs/go.md`.

- Asyncio for the Python application layer (Milestone 8, second stage).
  `App.run()` is now `asyncio.run(app.run_async())`: the loop waits on the
  session's wait handle (`loop.add_reader` on Unix, a `WaitForSingleObject`
  helper thread on Windows, so the default `ProactorEventLoop` works) and
  sleeps until `next_deadline` instead of polling; `run_sync()` keeps the
  synchronous loop. Handlers, watchers, actions, `on_mount`, `on_unmount`,
  timer and screen callbacks may be `async def`; the message pump awaits
  them in order, holds back later messages (and the rest of a bubbling
  message, so `stop()` after an `await` works) and repaints while they
  await. Exceptions in handlers and workers end the app and are re-raised
  from `run()`. `@work` and `run_worker()` start async workers (tasks) and
  thread workers (`thread=True`) returning a `Worker` with `state`,
  `result`, `error`, `cancel()`, `wait()` and progress (`update()`,
  `advance()`); `exclusive=True` cancels the node's workers in the same
  group, workers are cancelled when their widget unmounts and when the app
  exits, and `Worker.StateChanged` and `Worker.Progress` messages bubble
  from the starting node. `call_from_thread()` now blocks until the
  callback ran on the app's thread and returns its result; it wakes the
  session through its thread-safe waker. `await push_screen_wait(screen)`
  returns the modal result. `async with app.run_test(size=(80, 24)) as
  pilot` runs the real loop headless with `await pilot.press()`,
  `click()`, `pause()`, `advance()` and `wait_for_workers()`, from plain
  asyncio or pytest-asyncio. `mypy --strict` now covers the whole
  `termite_tui` package. New examples: `examples/python/app_weather.py`
  (an exclusive async worker cancelled as you type, checked in a PTY) and
  `examples/python/app_progress.py` (a thread worker with progress).

- An idiomatic Python application layer, `termite_tui.app` and
  `termite_tui.widgets` (Milestone 8, first stage). Subclass `App`, yield
  widgets from `compose()` (containers are context managers), address them
  by string ids and classes, and style them with `CSS`, `CSS_PATH` (reloaded
  with `watch_css=True`) and per-class `DEFAULT_CSS`, where type selectors
  may name Python widget classes. `reactive` and `var` attributes run
  `validate_*`, `watch_*` and `compute_*` methods, and a text change reaches
  the runtime as one keyed `update` instead of a resubmission. Every widget
  outcome is a typed message (`Button.Pressed`, `Input.Submitted`,
  `DataTable.RowSelected`, `Tree.NodeSelected`, `Chart.CursorMoved`, ...)
  that bubbles to `@on(Type, selector)` and `on_<widget>_<message>`
  handlers. `BINDINGS` and `action_*` methods fill the footer and a Ctrl+P
  command palette; screens and modals return results to callbacks; timers
  run on the session clock; `App.run()` owns the loop and `App.headless()`
  drives apps from tests. Forty widgets map onto existing scene nodes.
  The layer is pure Python over `Session.runtime()`, ships `py.typed`, passes
  `mypy --strict` and runs on Python 3.9 and later; the low-level `Session`
  API is unchanged. New examples: `examples/python/app_counter.py` and
  `examples/python/app_todo.py`, a port of `todo.py` that draws the same
  frames cell for cell. Guide: `docs/python-apps.md`.
- An embeddable event loop (ABI 1.136). `Session::waker()` returns a
  cloneable, `Send + Sync` `Waker`: `wake()` ends a blocking `poll` or
  `poll_interaction` from any thread, and `post(tag, payload)` queues a
  message with a 64-bit tag and optional UTF-8 payload that the owner reads
  in per-thread order with `poll_posted()`. Finished worker threads also end
  a blocking poll. `next_deadline()` reports how long a loop may sleep
  (timers, animation frames, toast expiry, tooltip reveal, live clock
  repaints; manual clock for headless sessions), and `wait_handle()` returns
  an opt-in, level-triggered readiness handle, a self-pipe descriptor on
  Unix or a manual-reset event on Windows, watched by a helper thread for
  live terminal input, resizes and deadlines. Nothing changes for loops that
  do not ask for them.
- `Session::next_event()`, an executor-agnostic future over input, posted
  messages, runtime events, wakes and due frames, `Session::events()`, a
  `futures_core::Stream` with the new `futures` feature, and a `tokio`
  feature with `AsyncSession` (`spawn`, `spawn_blocking`, `waker`). The
  `async_dashboard` example streams simulated service latency from Tokio
  tasks into a live chart (`just async-dashboard`).
- The `post`, `poll_posted`, `wake` and `next_deadline` document operations,
  and the C functions `termite_waker`, `termite_wake`, `termite_post`
  (thread-safe), `termite_wait_handle`, `termite_next_deadline_ms` and
  `termite_event_loop_features`, with the `TERMITE_QUEUE_FULL` status. C++
  (`termite::Waker`), Python (`Session.waker/wake/post/poll_posted/
  wait_handle/next_deadline`, `Waker`, `Posted`), Go (`Waker`, `PollPosted`,
  `WaitHandle`, `NextDeadline`) and Lua wrap them. See the
  [async and event-loop guide](docs/async.md).
- Milestone 8 proof apps for the Python application layer:
  `examples/python/app_stopwatch.py` (stopwatches with a timer-driven
  `Digits` display, add, remove and dark-mode bindings) and
  `examples/python/app_markdown_browser.py` (a lazily filled directory tree,
  a Markdown viewer and a table of contents, with files loaded by an async
  worker), written fresh in the spirit of Textual's stopwatch tutorial and
  Markdown browser. `examples/python/counter_scene.py` is the counter written
  by hand against the scene protocol; it and `todo.py` draw the same frames
  as their application-layer versions cell for cell. The Python guide
  compares the apps' line counts with Textual 8.2.8's examples, and
  `just python-app <name>` runs an example.
- `termite_tui.widgets.MarkdownViewer`, a scrolling `markdown_viewer` node
  with link navigation (`MarkdownViewer.LinkClicked`), `headings` and
  `scroll_to_heading()`.
- The website's Python quick start and tutorial use the application layer
  only: the counter on the start page and the to-do list with a headless
  pilot test in the tutorial.
- Fallback color tokens (ABI 1.137): `{"op":"token", ..., "fallback": true}`
  and `Session::set_fallback_color_token` register a token below the
  selected palette, so a theme switch replaces it while explicit tokens
  still win. Replay fixture `theme-fallback-tokens`.
- Frame benchmarks (H track). The unpublished `termite-bench` crate has
  `criterion` benchmarks for full redraws of the system monitor and gallery
  at 120x40 and 300x100, a label update, scrolling a 100,000-row table and a
  100,000-line log, pushing 1 and 1,000 points into a live chart, swapping a
  500-rule stylesheet and submitting a scene as protocol JSON (`just bench`).
  A counting allocator and the new `termite::testing::terminal_update`,
  which returns the bytes the fullscreen adapter writes to replace one frame
  with the next, add allocations and terminal bytes per frame
  (`just bench-report`). A `Performance` workflow compares every pull
  request with its base branch in three interleaved rounds and fails when a
  gated benchmark is more than 15% slower.
- A comparison with Ratatui 0.30.2 and Textual 8.2.8 in `benchmarks/compare`:
  the same dashboard, 10,000-line log and counter for Ratatui, Termite in
  Rust and Python, and Textual, driven through a pseudo-terminal for time
  per frame, bytes written and peak memory (`just bench-compare`, or the
  workflow's manual run). Ratatui builds from its own lockfile outside the
  workspace. Method and results: `docs/benchmarks.md`.

### Changed

- Python `async def` handlers no longer hold up the whole app. Each node
  (the app, every screen and widget) has its own message pump, as in
  Textual: an awaiting handler delays only its own node's later messages,
  actions, timer ticks and `call_later` callbacks, while input, other
  widgets, timers and repaints keep flowing. Per-node order is kept,
  bubbling still waits for an awaited handler, a timer that falls due
  while its node is busy runs once, and removing a widget cancels its
  running handler. `Pilot.wait_until(predicate, timeout=...)` waits for a
  condition in `run_test`. Guide: `docs/async.md`.
- The Tokio `async_dashboard` example measures real network requests: it
  starts a small HTTP/1.1 JSON server on `127.0.0.1` and three tasks time
  requests to it with a hand-written `tokio::net` client. `--url
  http://host[:port]/path` fetches an external plain-HTTP endpoint instead
  (no TLS). `cargo test -p termite-tui --features tokio --example
  async_dashboard` runs its loopback tests, also in CI.

### Fixed

- The Python layer's `toggle_dark` action switches an app without a `THEME`
  to the light theme on the first press; it used to select the dark theme,
  which it was already showing.
- An app without a theme (Python without `THEME`, Go without `WithTheme`)
  kept dark `$panel`, `$boost` and other default colors after switching to
  the light theme, because its defaults were registered as explicit tokens
  that override every palette. They are now fallback tokens.
- Tests that waited for asynchronous work with fixed sleeps now wait for a
  condition with a generous timeout: the Python progress and worker tests,
  the Go `tui` tests that waited for `Run` to start, the WebAssembly
  heartbeat check and the live style-transition check.

## [0.3.0] - 2026-12-05

Adds dashboard plots (bar charts, histograms, heatmaps, candlesticks, box
plots, pie and donut charts, log and secondary axes, annotations, interactive
crosshair, zoom and pan, live series and big-digit text), a system monitor
showcase, native Windows support and a working Intel macOS wheel, at C ABI
1.135. Clients built against earlier 1.x ABIs keep working.

### Added

- A `system_monitor` showcase example: a btop-style dashboard over a seeded
  simulation driven by the session clock that combines big-digit text, an
  interactive CPU chart with a threshold line and a second Y axis, a live
  network chart fed by `append_chart_points`, a per-core heatmap, stacked
  memory bars, a latency histogram and box plots and a process table, with
  breakpoints that collapse panels on small terminals. Snapshot tests pin it
  at a fixed clock, `examples/python/monitor.py` ports it to Python through
  the scene protocol, and it runs in the WebAssembly playground and on the
  landing page's screenshot.
- Bar charts, histograms and heatmaps (ABI 1.131). `bar_chart` draws
  categories with grouped, stacked or 100% stacked series, vertically or
  horizontally; negative values stack downward, bar ends use eighth blocks,
  and a stacked cell shared by two series shows both colors. `histogram`
  bins raw samples by count, width or Sturges' rule into adjacent bars, with
  an optional cumulative mode, and reports its bin edges and counts in
  `widget_state`. `heatmap` colors a grid of values through a sequential
  scale with a color bar legend, optional half-block density, printed
  values and a calendar preset. Without color, bar series switch to fill
  patterns and heatmaps to shade glyphs (` ░▒▓█`). New `bar-axis`,
  `bar-label`, `bar-legend`, `heatmap-label`, `heatmap-legend` and
  `heatmap-missing` widget parts style them. Rust adds `BarChart`,
  `Histogram`, `Heatmap` and `Node::bar_chart`, `Node::histogram` and
  `Node::heatmap`; Python adds `bar_chart`, `histogram` and `heatmap`
  authoring helpers; the new `plots` example shows them together.
- Live time series (ABI 1.132). A chart presentation takes an opt-in `live`
  policy with a per-dataset point `capacity`, an X `window`, a `follow` flag
  that slides the X axis so the newest point sits at the right edge, and
  generated `clock`, `clock_minutes` or `elapsed` tick labels.
  `append_chart_points` and `append_sparkline_samples` add points without
  resubmitting the scene, reply with the retained length and dropped count,
  and invalidate paint only. Rust adds `ChartLive`, `ChartTimeLabels`,
  `ChartDatasetSelector`, `SeriesAppend`, `Session::append_chart_points`,
  `Session::append_sparkline_samples` and the alloc-only
  `Sparkline::push_samples`. `widget_state` reports a chart presentation's
  displayed X range and per-dataset point counts.
- Big-digit text (ABI 1.132): a `big_text` node with a five-row `block` font
  and a four-row `half` font, alignment, a plain-text fallback when the area
  is too small, the `glyph` widget part and `set_big_text`. The layout is in
  the alloc-only renderer (`BigText`, `BigTextFont`), and the embedded
  example draws a big clock.
- A `live` example with a big clock, a load headline, a following chart and a
  rolling sparkline, and a `--live-series` browser demo mode.
- Interactive charts (ABI 1.133). A chart presentation with
  `"interactive": true`, or `Node::interactive_chart` in Rust, gets a
  crosshair that follows the pointer or the arrow keys and snaps to the
  nearest data point, a tooltip with each dataset's value, wheel zoom around
  the pointer, drag to pan or select a range, keyboard zoom, pan and reset,
  and zoom limits. `chart_cursor` and `chart_view` widget events,
  `widget_state` and the new `set_chart_view` operation let apps read the
  cursor and keep several charts on the same window, and keyed updates keep
  the user's view. The `chart-crosshair`, `chart-cursor`, `chart-tooltip`
  and `chart-selection` parts style it. Charts without the option render
  as before. The showcase has a new `explore` scene.

- Windows 10 and 11 support on x86_64 with the MSVC toolchain. Live sessions
  run in Windows Terminal and the console host through Crossterm (fullscreen,
  fixed and inline viewports, raw mode, keys, mouse capture, and resize as a
  console event), and headless sessions work as on Unix. A live session
  needs virtual terminal processing (Windows 10 1809 or later) and fails with
  an I/O error without it. Suspension releases and restores console modes;
  Windows has no job control. Header clocks show the local UTC offset
  without a zone abbreviation. The console reports every key release; a
  session drops them unless it enabled key phases, so keys act once as on
  Unix. Scrolling regions stay Unix-only, and the
  Termina, Termion and Termwiz adapters remain Unix-only.
- The C ABI builds as `termite_ffi.dll` with the `termite_ffi.dll.lib` import
  library. Releases add a `termite-VERSION-x86_64-pc-windows-msvc.zip` (DLL in
  `bin`, import library in `lib`, headers, licenses, README and changelog,
  with a SHA-256 checksum) and a `win_amd64` Python wheel, also uploaded to
  PyPI. The Python binding loads `termite_ffi.dll`, and `build-wheel.sh` runs
  from Git Bash. The Go binding builds with cgo and MinGW-w64; the Lua module
  is not yet built or tested on Windows.
- A `windows` CI job tests the workspace with the Tree-sitter grammars built by
  MSVC, lints for Windows, builds the C and C++ examples with MSVC, replays
  every fixture through Rust, C, C++, Go and Python, drives live sessions in a
  pseudoconsole, and installs the wheel in fresh environments.
- `tests/replay_fixtures.py --consumer NAME=COMMAND` replays the fixtures
  through further dashboard consumers and compares their replies.
- Chart presentations (ABI 1.134) take logarithmic axes (`log10`, `log2`),
  `value_ticks` placed at round or explicit values with `plain`, `si`,
  `percent` and time-of-day labels, fixed decimals, prefixes and suffixes,
  and optional minor ticks; a second Y axis (`y2`) that datasets and
  horizontal annotations bind to with `y_axis: "right"`, tagged `(L)` and
  `(R)` in the legend; and `annotations`: horizontal and vertical threshold
  lines (solid, dashed or dotted) and shaded bands with placed labels such
  as "SLO 99.9%". The new `chart-threshold`, `chart-band` and
  `chart-annotation` stylesheet parts colour them, and glyphs keep them
  readable under `NO_COLOR`. `widget_state` on a presentation reports its
  plot rectangle, resolved ticks and annotation cells. In Rust, see
  `ChartScale`, `ChartTicks`, `ChartTickFormat`, `ChartAnnotation`,
  `ChartMark`, `ChartLineStyle` and `ChartAxisSide`; `ChartAxis`,
  `ChartDataset` and `ChartPresentation` gain public fields for them. The
  `chart_axes` example shows an SLO board.
- Candlestick, box plot and pie charts (ABI 1.135). Chart presentations
  accept `candlestick` datasets (open, high, low and close per X with
  hollow rising and filled falling bodies, doji ticks and optional dim
  volume bars) and `box_plot` datasets (precomputed statistics or raw
  samples summarized with interpolated quartiles and 1.5 IQR whiskers,
  vertical or horizontal, with outlier markers and category labels). The
  new `pie` node draws pie and donut charts with a subcell raster, 2:1 cell
  aspect correction, a start angle, a center label, a legend of
  percentages, merged "Other" slices and distinct fill patterns under
  `NO_COLOR`. Stylesheet parts `candle-rising`, `candle-falling`,
  `candle-volume`, `box-plot`, `box-median`, `box-outlier`, `pie-center`,
  `pie-legend` and `pie-other` restyle them, and `widget_state` reports
  candle directions, box statistics and pie shares. In Rust, use
  `ChartDataset::candlestick`, `ChartDataset::box_plot` and
  `Node::pie_chart`. Candles and boxes follow logarithmic axes and measure
  against the left Y axis. The showcase gains a `markets` scene.

### Changed

- The release C library archives' `include` directory now also holds
  `termite_authoring.h`, which `termite_authoring.hpp` includes.
- `examples/c/dashboard.c` reads lines with `fgets` instead of POSIX
  `getline`, so it builds with MSVC.
- Text files are checked out with LF line endings on every platform
  (`.gitattributes`).
- Rust: `ChartAxis`, `ChartDataset` and `ChartPresentation` have new public
  fields, so code that builds them with struct literals must add the new
  fields.

### Fixed

- The macOS Python wheel is now a real universal2 wheel. The 0.1.0 and 0.2.0
  wheels were tagged universal2 but carried only an arm64 library, so pip
  installed them on Intel Macs, where the library failed to load.
  `build-wheel.sh` now tags macOS wheels by the architectures of the library
  they carry, and `TERMITE_WHEEL_ARCH=universal2` builds and merges both.
  The release checks the x86_64 slice under Rosetta.

## [0.2.0] - 2026-12-04

Adds inline images, snapshot testing, resizable split panes, a live
inspector and a WebAssembly build, at C ABI 1.130. Clients built against
ABI 1.126 keep working.

### Added

- Inline images (ABI 1.129): an opt-in `image` scene node and `Node::image`
  show PNG and JPEG images with `contain`, `cover`, `fill` or `none` fits.
  Live terminals draw them with the Kitty graphics protocol, iTerm2 inline
  images or Sixel, detected from the terminal or forced with `image_options`
  or the node's `protocol`; every other target shows half-block, quadrant or
  Braille cells. Images are withdrawn under overlays, clipped by scroll
  regions, replaced when they move and deleted on suspension. File paths are
  opt-in and confined to one directory. `widget_state` reports the protocol
  and sizes, SVG export embeds the image, and the browser transport shows it
  as an image layer. New `image_viewer` example. New dependencies: `png` and
  `zune-jpeg`.
- A project website for GitHub Pages, built by `site/build.py` from the
  repository's examples, screenshots and guides, with a five-step to-do list
  tutorial (`tutorial_1` to `tutorial_4` examples and `examples/python/todo.py`)
  and the Rust API documentation.
- Snapshot testing for Termite apps (ABI 1.127). `assert_snapshot!` in Rust,
  `termite_tui.testing.assert_snapshot` in Python and
  `termitetest.AssertSnapshot` in Go compare a headless frame with a stored,
  reviewable `.snap` file, fail with a readable cell diff, write the new frame
  and a side-by-side HTML report next to it, and accept changes with
  `TERMITE_UPDATE_SNAPSHOTS=1`. The `snapshot_text` and `snapshot_diff`
  document operations make the files byte-identical across languages. A
  `Pilot` in Rust and Python presses keys, types text, clicks selectors and
  advances the virtual clock. The tutorial and calculator examples use them,
  and `just snapshot-bindings` runs the Python and Go snapshot tests. See
  the [testing guide](docs/testing.md).
- WebAssembly: `termite-tui` compiles for `wasm32-unknown-unknown`, and the
  new `web` feature adds `termite::browser::BrowserPage`, which answers the
  browser transport's packets in-process. The unpublished `termite-web` crate
  compiles the calculator, quick-start counter and to-do examples into a
  module the website runs live on its landing page and new playground, with
  no server. `just wasm` builds it, `just site-serve` includes it, and
  `just wasm-check` drives it in Chromium. No C ABI change.
- An opt-in live inspector (devtools, ABI 1.128). Start it with
  `Session::start_devtools`, the `devtools_start` document operation or
  `TERMITE_DEVTOOLS=1`. A browser inspector served on 127.0.0.1 behind a
  random token shows the component tree, the stylesheet rules that match a
  component with their specificity and winning values, widget state, a
  filterable event log of input, actions, focus changes and widget outcomes,
  and frame timings. Stylesheet edits apply through the watched-file reload
  path. Selecting a component outlines it in the terminal, and F12 toggles a
  terminal inspect mode that names the component under the mouse. The
  `devtools` Cargo feature provides the server, and the C library includes
  it. A session that never starts the inspector is unchanged. See
  [the live inspector guide](docs/devtools.md).
- Resizable split panes (ABI 1.130): a `split` scene node and `Node::split`
  arrange two or more panes horizontally or vertically, nested as needed,
  with draggable one-cell dividers (pointer capture, resize pointer shapes,
  and `splitter-divider`, `splitter-divider-hover` and
  `splitter-divider-active` widget parts), keyboard resizing on the focused
  split, initial sizes and minimum and maximum sizes in cells or fractions,
  collapsible panes, and proportional resizing with the terminal. Sizes are
  kept by keyed resubmission, reported by `widget_state` and `split_resized`
  events, and set with `set_split_sizes` and `set_split_collapsed`. The
  showcase has a new `split` scene.

### Changed

- The browser transport's page script sends packets through a transport the
  page provides, when there is one. `BrowserHost` and its protocol are
  unchanged. Crossterm is now a dependency only on non-WebAssembly targets.
- Dependency updates: tree-sitter 0.26, tree-sitter-powershell 0.26.6,
  termina 0.4, getrandom 0.4 and csscolorparser 0.9.
- The crates' `homepage` is now the project website.

## [0.1.0] - 2026-12-03

The first release. It covers the terminal UI feature catalog of Textual 8.2.8
through one Rust runtime and its C, C++, Python, Go and Lua bindings, at C ABI
1.126.

### Added

- **Runtime, layout and styles:** keyed and reactive updates, timers and
  workers, grid, dock and stream layout, layers and overlays, scroll regions,
  CSS-style stylesheets with transitions, breakpoints and widget parts, themes,
  and custom cell and subcell drawing.
- **Input and navigation:** normalized keyboard, mouse and paste input,
  capture, scoped shortcuts and keymaps, screen stacks, modal focus,
  focusable containers, maximize and restore, a fuzzy command palette and
  help panels.
- **Content and widgets:** styled text and Markdown (including streamed
  Markdown), logs, fields with validation, restrictions, templates,
  completion providers and a suggestion menu, a multiline editor with
  built-in and grammar-based syntax highlighting, buttons, toggles, radio
  sets, floating selects, lists, trees, tables, tabs, tooltips,
  notifications and loading covers.
- **Visualization and motion:** charts with axes and legends, sparklines,
  progress bars with gradients, digits, rules, a calendar, a header clock,
  and clock-driven animation with reduced-motion support.
- **Transports and tools:** fullscreen, fixed and inline terminal viewports,
  opt-in termina, termion and termwiz backends, a browser transport, an
  alloc-only renderer for bare-metal targets, SVG export, inspection, and a
  JSON scene protocol shared by every binding.
- **Python packaging:** the `termite-tui` package on PyPI, as wheels for
  Linux x86_64 (manylinux_2_28) and macOS arm64 that bundle the native
  library; `just wheel` builds one locally.
- **Examples:** a quick-start counter in all six languages, the widget
  gallery, a dashboard, a workspace, showcase scenes, and four example apps
  (launcher, request console, database monitor and calculator).

### Fixed

- The Go binding no longer aborts with "non-Go code set up signal handler
  without SA_ONSTACK flag" when the terminal is resized.

[Unreleased]: https://github.com/vanedaltro/termite/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/vanedaltro/termite/compare/v1.0.0-rc.2...v1.0.0
[1.0.0-rc.2]: https://github.com/vanedaltro/termite/compare/v1.0.0-rc.1...v1.0.0-rc.2
[1.0.0-rc.1]: https://github.com/vanedaltro/termite/compare/v0.7.0...v1.0.0-rc.1
[0.7.0]: https://github.com/vanedaltro/termite/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/vanedaltro/termite/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/vanedaltro/termite/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/vanedaltro/termite/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/vanedaltro/termite/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/vanedaltro/termite/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/vanedaltro/termite/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/vanedaltro/termite/releases/tag/v0.1.0
