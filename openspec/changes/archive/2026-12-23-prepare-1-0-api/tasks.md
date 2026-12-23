# Tasks

The findings (API-xx) and decisions (D-n) are in [design.md](design.md).
Each task names its work package in brackets. Tasks in different packages
touch different files and can be implemented in parallel. Inside a section,
the order is only a suggestion.

Work packages:

- **[RS-T] Rust types:** `crates/termite/src`, `crates/termite-render/src`.
- **[RS-P] Rust packaging:** `Cargo.toml` files, `syntax_profile.rs`,
  `text_width.rs`.
- **[RS-A] Rust API consolidation:** `Session` methods, names, errors.
- **[PROTO] Protocol and C ABI:** `document.rs`, `crates/termite-ffi`,
  protocol docs.
- **[PY] Python:** `bindings/python`.
- **[GO] Go:** `bindings/go`.
- **[CL] C, C++ and Lua:** `bindings/c`, `bindings/cpp`, `bindings/lua`,
  `packaging/luarocks`.
- **[CI] Tooling:** `.github/workflows`, `tests/`, `justfile`.
- **[DOC] Policy:** `docs/stability.md`, `CONTRIBUTING.md`.

## 0. Decisions

- [x] 0.1 Record an answer to each of decisions D-1 to D-30 in design.md,
  and change the tasks below that depend on an answer.

## 1. Breaking changes (must land before the release candidate)

- [x] 1.1 [RS-T] API-01: apply `#[non_exhaustive]` to the error, event,
  outcome, kind and mode enums, and to the `*Options`, `*Presentation`,
  `*Capabilities` and chart structs. Add constructors and setters, and
  rewrite the doctests and examples that use functional record update.
  Done in 0.6 for the types listed in API-01. The setters follow the
  `with_<field>` convention of API-15; output records
  (`TransportCapabilities`, `TimerInfo`, `WorkerInfo`, `DevtoolsNode`)
  have no setters. Other public-field structs (for example
  `HeaderTitleStyles` and `TabStrip`) wait for the allowlist check (3.9).
- [x] 1.2 [RS-T] API-02: apply `#[non_exhaustive]` to the `termite-tui`
  input types (`KeySymbol`, `PointerButton`, `PointerKind`,
  `InteractionInput`, `Modifiers`, `InputModes`) and to `CellStyle`.
  Update the `widget_api` stability section. Also `PageResponse` with a
  `Cow<'static, str>` message; `widget_api::CONTRACT_VERSION` is 2.
- [x] 1.3 [RS-T] API-02: apply `#[non_exhaustive]` and builders to the
  `termite-render` enums and option structs, make the `Cell` fields
  private, and delete the struct-literal advice at `rich_text.rs:119-121`.
- [x] 1.4 [RS-T] API-03: change the array consts to slices (`NAMED_FEATURES`,
  `LEGACY_FEATURES`, `Backend::ALL`, `BUILT_IN_THEMES`,
  `ClusterClass::UNCERTAIN`, `Deficiency::ALL`).
- [x] 1.5 [RS-P] API-04: move `TerminalIdentity`, `FallbackRow`,
  `FALLBACK_TABLE` and `fallback_row` into `crates/termite/src/text_width.rs`.
  Pin `termite-render` exactly, and teach `just version-check` the pin.
  The row is public as `WidthFallbackRow` through
  `TerminalInfo::fallback_row`; the identity and table are private.
- [x] 1.6 [RS-A] API-16: give the `Error` wrapper variants a context
  `Display`, add `DocumentError::source`, and use opaque `Unsupported` and
  syntax payloads. The syntax payload is `SyntaxProblem`; protocol replies
  keep their text.
- [x] 1.7 [PROTO] API-05: reject unknown keys on operations that take no
  fields, on scene nodes and on the kinds of the legacy `input` operation.
  Add `tests/fixtures/unknown-fields.ndjson`, and fix every binding that
  sends a stray key. Scheduled for 0.7 (D-12). 0.6 groundwork done: ABI
  1.149 logs ignored keys of no-field operations and `input` kinds as a
  `protocol` inspector event, and the protocol page documents the rule.
- [x] 1.8 [PROTO] API-22: rename `RadioMode::Legacy` and
  `SelectValuePolicy::Legacy` to descriptive names, keeping `legacy` as a
  serde alias. Per D-15, report the defaults in `widget_state`.
  Done in ABI 1.149: `commit_on_move` and `sticky`, with the
  `choice-mode-names` replay.
- [x] 1.9 [PY] API-06: add `__all__` to `termite_tui`, `testing`,
  `authoring` and `capture`, plus the test that compares each module's
  `dir()` with its `__all__`.
- [x] 1.10 [PY] API-08: add the `Literal` aliases, `SessionOptions`
  (`TypedDict`) and `SupportsRuntime` (Protocol), and use them in the
  signatures.
  Done in 0.6: `Severity`, `ButtonVariant`, `InputType`, `Orientation`,
  `UpdateMode`, `ComposePhase`, `SessionOptions` and `SupportsRuntime`.
- [x] 1.11 [PY] API-23: `testing.Pilot.advance(seconds)`, Textual key names
  in `press(*keys)`, one `bounds` default and the docstring fix at
  `_app.py:871`.
  Done in 0.6 on `testing.SessionPilot`. The deprecated `testing.Pilot`
  keeps its millisecond `advance` until 0.7. `bounds` defaults to `False`
  everywhere.
- [x] 1.12 [PY] API-07: make `Log.line_count` read-only and rename
  `reactive.stored` to `_stored`.
- [x] 1.13 [GO] API-17 and API-24: typed `Error` constants with names; the
  wrong codes at `session.go:201,355` become `ErrUnsupported`. Add
  `NodeKind`, `InputKind` and `EventKind`, and
  `Poll(timeout time.Duration)`.
- [x] 1.14 [GO] API-24: replace `DefaultTokens` and `Roles` with functions
  that return copies, and make `NewComputed` return `*Computed[T]`.
- [x] 1.15 [GO] API-08: `NotifyOption` and `AnnounceOption` over
  unexported config structs, plus the `Severity` and `ButtonVariant`
  constants.
- [x] 1.16 [GO] API-07: move the parity helpers to `internal/parity`, and
  unexport `UpdateMode`, `RewriteTypeSelectors` and the `termite-install`
  helpers.
- [x] 1.17 [GO] API-23: `tui.WithSize(int, int)` and a consistent `Node` ID
  getter. (`Node.GetID`; `IDValue` is deprecated until 0.7.)
- [x] 1.18 [CL] API-25: make the C++ `Session(bool, ...)` constructor
  `explicit`, add `live()` and `headless()`, and make the move assignment
  `noexcept`.
  The `bool` constructor is also `[[deprecated]]` until 0.7 (2.12 and
  the deprecation plan).
- [x] 1.19 [CL] API-17: Lua raises `{status, message}` error tables and
  exports the status constants. C++ reports "feature missing" and an ABI
  mismatch as `TERMITE_UNSUPPORTED`.
  Also `termite::status_name` and the `Termite error 3 (wrong thread)`
  message text in both. Argument errors stay Lua error strings.
- [x] 1.20 [CL] API-25: make the Lua `parent` field 1-based (D-26) and give
  `open` optional sizes. Update `examples/lua` and `tests/lua`.
  0.6: `open` (and `inject`) take optional sizes, and the 0-based `parent`
  carried a deprecation notice. 0.7: `parent` is the 1-based Lua index
  (0 or a non-integer is a Lua error string), the `warn` notice is gone,
  and `examples/lua`, the README, `tests/lua/session.lua`,
  `tests/verify-lua.sh` and docs/stability.md use the new indexing.
- [x] 1.21 [CL] API-28: one rule for empty strings and key 0 in the
  accessibility helpers, and `std::optional` fields in C++.
  Done for C, C++ and Lua: absent means derived, an empty string is
  sent, and a key of 0 is absent. The Python and Go helpers are checked
  against the rule in their packages.
- [x] 1.22 [RS-T] API-18: implement the `Theme`, `Color` and style-model
  choices from D-6, D-7 and D-8.
- [x] 1.23 [RS-P] API-20: add an optional `serde` feature to
  `termite-render` and make its derives consistent. On by default in 0.6,
  so it is additive.
- [x] 1.24 [RS-P] API-11: replace the exact pins with caret requirements,
  and add a minimal-versions build at MSRV. The caret requirements (`~0.26`
  for tree-sitter) landed in 0.6; 0.7 adds the `minimal-versions` CI job
  (`-Z direct-minimal-versions`, then Rust 1.88 builds of `termite-tui` and
  `termite-render`) and raises the `serde` and `serde_json` lower bounds
  (1.0.220, 1.0.145) to releases that build.
- [x] 1.25 [PY] API-29 (D-30 as revised): set `requires-python >= 3.11`,
  test 3.11 to 3.15 in CI, and add the classifiers. 0.6 groundwork done:
  3.14 and 3.15 in CI, and a `FutureWarning` on import under 3.9 and 3.10.
  Done in 0.7: `requires-python = ">=3.11"`, classifiers 3.11 to 3.15,
  mypy at 3.11, the `FutureWarning` and its test removed; the
  `python-wheel` job tests 3.11, 3.13, 3.14 and 3.15, the `windows` job and
  the release wheel jobs start at 3.11 (the manylinux and musllinux loops
  skip older CPythons), and the cookbook starters ask for 3.11.
- [x] 1.26 [GO] API-29: raise `go` to 1.24 and add `nocgo.go`.

## 2. Deprecations (start in 0.6; remove in 0.7 or keep through 1.x)

- [x] 2.1 [RS-A] API-12: collapse the `schedule_timer*`, `spawn_worker*`,
  `write_log*`, `scroll_to*`, `reveal_component*`, `poll_runtime*` and
  `headless*`/`live*` chains into one short form and one `_with(options)`
  form each, and deprecate the rest. `poll_runtime` and
  `poll_runtime_with_timer_tick` already are one short and one detailed
  form; the sessions keep `headless`, `live` and `open`, with
  `SessionOptions::headless`. Worker results stay `Result<u64, String>`
  (D-4), documented on `spawn_worker` and in stability.md.
- [x] 2.2 [RS-A] API-13: `ImmediateTerminal::poll_event` and `next_event`.
  Deprecate or move the basic `Input`/`Event` model, per D-1. `Input`,
  `Session::inject` and `Session::poll` are deprecated; `Event` stays as
  `RoutedInput::outcome`. `ImmediateTerminal::next_event(timeout)` is
  deprecated for `poll_event`; 0.7 gives the name to the async read.
  Done in 0.7: `ImmediateTerminal::next_event` is the async read and
  `next_event_async` is its deprecated old name; `Input`, `inject` and
  `poll` are gone from the Rust API (the C ABI keeps them through hidden
  `LegacyInput`, `inject_legacy` and `poll_legacy`).
- [x] 2.3 [RS-A] API-14: a single `Role` with CamelCase variants,
  `From<widget_api::Accessibility> for Accessible`, `RenderedFrame` and
  `TextDirection`, each with a deprecated alias. Partial in 0.6: CamelCase
  accessibility roles with deprecated constants, the `From` impl (and
  `with_accessibility` deprecated), `RenderedFrame` and `TextDirection`
  landed. Folding `widget_api::Role` into it waits for 0.7: its scene
  protocol names (`progress_bar`, `generic`, `chart`) differ from the ARIA
  names. Done in 0.7: `widget_api::Accessibility::role` is the single
  `accessibility::Role` (contract version 3); the scene names map through
  a custom serde module (`generic` is `Group`, `chart` is `Figure`), so the
  wire format and the accessibility tree are unchanged; `widget_api::Role`
  is a deprecated alias; the lowercase role constants are removed.
- [x] 2.4 [RS-A] API-15: add the `with_*` builders on `Node` and deprecate
  `identified`, `styled`, `class`, `focusable` and `maximizable`. Write the
  naming convention in CONTRIBUTING.md.
- [x] 2.5 [RS-P] API-10: make `register_syntax_grammar` take
  `SyntaxLanguageFn`, deprecate `SyntaxLanguage`, and wrap `regex::Error`.
- [x] 2.6 [RS-A] API-07: expose devtools only under `termite::devtools`,
  mark `running_servers` `#[doc(hidden)]`, and give each item one
  canonical path. `eta_text`, `format_plot_value` and `display_value` are
  private (`LogView::display_value` is public); `AccessibilityOptions` and
  `TextDirection` keep a deliberate `#[doc(no_inline)]` root path.
- [x] 2.7 [RS-A] API-33: deprecate the root `rendered_graphemes` and the
  root `display_symbol`, and take `WidthProfile` by value.
  Partial in 0.6: both root helpers are deprecated. Taking `WidthProfile`
  by value in `cluster_width`, `str_width`, `is_narrow_symbol` and
  `is_narrow_char` is a signature change, so it waits for 0.7 with the
  other `termite-render` changes (the Rust cookbook starters build on 0.5
  and 0.6 alike). Done in 0.7: the four helpers take `WidthProfile` by
  value, and the root helpers and `bidi::Direction` are removed.
- [x] 2.8 [PY] API-07: serve the drivers, `RuntimeSession` and
  `rewrite_type_selectors` through a warning `__getattr__`.
- [x] 2.9 [PY] API-23 and API-26: add `SessionPilot` (old name deprecated),
  deprecate the `millis=` and flag keywords, and add `InputKind` (with
  `Input` deprecated).
- [x] 2.10 [PY] [GO] API-30: deprecate `ScrollView` in both bindings.
  Python part done in 0.6 (`widgets.ScrollView` warns); Go part done in
  0.6 (`ui.ScrollView` and `NewScrollView` are deprecated).
- [x] 2.11 [GO] API-23: forward `ui.Pilot` and `StartHeadless` from
  `tui/tuitest` and deprecate the `ui` copies (D-23).
- [x] 2.12 [CL] API-28: C++ and C `row`/`column`, deprecate `group`, and
  add `initializer_list` overloads.
  The C `termite_document_group` is marked `TERMITE_AUTHORING_DEPRECATED`;
  `table_row` has an `initializer_list` overload too.
- [x] 2.13 [PROTO] API-22: legacy labels in `termite.h`, in the protocol
  docs and on each binding's `submit`, `inject` and `poll` wrappers.
- [x] 2.14 Remove every 0.6 deprecation in 0.7, and list the removals
  under "Removed" in the changelog.
  Rust (`termite-tui`, `termite-tui-ffi`) done: every
  `#[deprecated(since = "0.6.0")]` item is removed and listed, examples,
  tests, cookbook starters, the widget template and docs use the
  replacements. The `termite-render` items (`bidi::Direction`, the root
  `rendered_graphemes` and `display_symbol`) are removed with 2.7.
  C, C++ and Lua done: the C++ `Session(bool, ...)` constructor, C++
  `authoring::group` and the C `termite_document_group` (a header-only
  `static inline` helper, so no ABI step) are removed, with the header
  snapshot regenerated; the Lua 0-based `parent` notice went with 1.20.
  `TERMITE_AUTHORING_DEPRECATED` stays for later deprecations. Rust,
  Python and Go are tracked in their own packages.
  Python part done in 0.7: `Input`, `testing.Pilot`, the `millis=` and
  `shift`/`control`/`alt` keywords of `SessionPilot`, `widgets.ScrollView`
  and the `app` driver and `rewrite_type_selectors` shims are removed; the
  tests check that the names are gone.
  Go part done in 0.7: `ui.ScrollView`/`NewScrollView` (and the
  `ScrollView` type selector), `ui.Pilot`/`ui.StartHeadless` (the
  accessibility helpers live on `tuitest.HeadlessPilot`),
  `tuitest.AppPilot.Pilot()` and `tui.Node.IDValue` are removed; the
  module path is unchanged (D-22) and the Go snapshot is regenerated.

## 3. Additive work

- [x] 3.1 [PROTO] API-17: `termite_last_error` in ABI 1.150 (1.149 went to
  the D-11 names), plus the `error_details` feature name. Bindings fill the
  error detail from it.
- [x] 3.2 [PROTO] API-21: backfill the `NAMED_FEATURES` entries for ABI
  1.64 to 1.140 (D-11), and add the `verify_docs.py` rule.
- [x] 3.3 [PY] API-17 and API-26: `Status` names, `UnsupportedError`,
  `TermiteError.op`, module-level `abi_version()`/`capabilities()`, a
  cached `_load`, `Session.call`, and `__version__`.
- [x] 3.4 [PY] [GO] API-27: `snapshot_attributed`, the Log and Widget
  scroll methods, `DataTable.move_cursor`/`sort`, and
  `Widget.runtime_key`. Move the tests and benchmarks off private
  attributes.
  Python part done in 0.6 (`Session.snapshot_attributed`, the Widget
  and `Log` scroll methods, `DataTable.move_cursor`/`sort`,
  `Widget.runtime_key`; tests and benchmarks moved off `_key`/`_call`). Go
  part done in 0.6 (`Session.SnapshotAttributed`, the widget and `Log`
  scroll methods, `DataTable.MoveCursor` and `Sort`; `Widget.Key` was
  already public).
- [x] 3.5 [GO] API-27: `tui.MinABIMinor`, a typed `ABIMismatchError`, and
  the `OpenHeadless`/`OpenLive` aliases.
- [x] 3.6 [CL] API-27: C++ `snapshot_attributed`,
  `event_loop_features()` and `handle()`; Lua `snapshot_attributed` and
  constants generated from a table; and the export-coverage preflight.
  The coverage check is the `bindings` surface of
  `tests/verify_api_drift.py` (`just preflight bindings` and the
  `api-drift` job), with `tests/public-api/binding-exports.txt` as the
  allowlist; it also snapshots the C authoring, C++ and Lua surfaces.
  `tests/verify_capabilities.py` checks every Lua constant.
- [x] 3.7 [CL] API-29: publish the rock as `termite-tui`, allow Lua
  `< 5.6`, and add a Lua 5.5 CI job.
  The `lua` job runs `tests/verify-lua.sh` with Lua 5.4 and 5.5.1; the
  release dry run builds the rock with both.
- [x] 3.8 [CI] API-19: the `semver` job, the `cargo public-api` snapshots,
  the Python and Go surface snapshots, the `wire.rs` and C static
  assertions, the old-header client job, `termite.symbols`, and the
  Python `ctypes.sizeof` test.
  Done in 0.6 as the `api-drift` CI job (`tests/verify_api_drift.py`,
  `just api-check`, `just api-snapshots`, `just semver`). The old-header
  clients are the ABI 1.0 counters that `tests/verify-consumers.sh
  --installed` already ran; the `consumers` job now also builds
  `tests/c/abi_layout.c` against the ABI 1.0 header and checks the built
  library's symbols. The baselines are re-committed from the RC tag (5.3).
- [x] 3.9 [CI] API-01: the `non_exhaustive` allowlist check.
  `tests/public-api/exhaustive.txt`, checked from the Rust snapshots. Its
  "not reviewed yet" group (the remaining `termite-tui` public-field
  structs and enums) is resolved in 0.7, before the RC.

## 4. Documentation

- [x] 4.1 [DOC] API-06: list the Python modules, add the rows for the C
  authoring header, the C++ headers and Lua authoring, add the
  "Header-only C and C++" section, fix `tui/tuitest`, and rewrite the Lua
  paragraph.
- [x] 4.2 [DOC] API-09: the Go module major and import path model, and the
  RC tags.
- [x] 4.3 [DOC] API-10 and API-29: public dependencies, the crate naming,
  the version floors for each language, and the `termite_pkgconfig` tag.
- [x] 4.4 [DOC] API-17, API-21 and API-32: the status-code table and rule,
  the capability-mask freeze, the release-to-ABI table and the header
  comment fixes.
  The release-to-ABI table is checked by `tests/verify_docs.py`. The
  bindings' doc comments link to it when their API-17 work lands.
- [x] 4.5 [DOC] API-22: the "Legacy surface" section, and the protocol
  naming paragraph in `docs/dashboard-protocol.md`. Document
  `set_headless_input_modes`.
  Also `tests/verify_docs.py` fails on an operation no docs page names.
- [x] 4.6 [DOC] API-30: the "Differences from Textual" table in
  `docs/python-apps.md`.
  Done with the Python package in 0.6.
- [x] 4.7 [DOC] Write the 1.0 freeze scope from design.md into
  `docs/stability.md`, and replace the "legacy ABI tests" sentence with
  the real CI job.

## 5. Release candidate

- [x] 5.1 Check the entry conditions: every blocker is done or decided,
  every 0.6 deprecation is removed or kept on purpose, the drift checks
  pass, and `tests/verify_docs.py` passes.
- [x] 5.2 Bump to `1.0.0-rc.1` and run the release workflow dry run. Tag
  `v1.0.0-rc.1` only when the maintainer says so. The Go module tag is
  `bindings/go/v1.0.0-rc.1`.
  Tagged on 647448ee and published on 2026-12-16 (crates.io, PyPI
  `1.0.0rc1`, GitHub prerelease, Go tag).
- [x] 5.3 Commit the drift baselines from the RC tag: the
  `cargo-semver-checks` baseline, the public-api snapshots, the Python and
  Go surface snapshots and `termite.symbols`.
  The snapshots in `tests/public-api` and `termite.symbols` are the ones at
  the tag (the `api-drift` job passed on 647448ee), and the
  `cargo-semver-checks` baseline is the latest `v*` tag
  (`git describe`), so it is `v1.0.0-rc.1` from here.
- [x] 5.4 Hold one release cycle. Any snapshot diff is a release blocker.
  Bug fixes ship as `1.0.0-rc.N` only when the drift checks show no API
  difference.
  `1.0.0-rc.2` carries one fix, the browser transport's `refresh` and
  `disconnect` rejecting unknown keys (#113). The snapshots,
  `termite.symbols` and the headers are identical to `v1.0.0-rc.1`.
  Tagged on 4fda6605 and published on 2026-12-22 (crates.io, PyPI
  `1.0.0rc2`, GitHub prerelease, Go tag, LuaRocks `1.0.0rc2`). The
  maintainer ended the cycle on 2026-12-22, before the manual terminal and
  screen-reader checks.
- [x] 5.5 Publish `1.0.0`. It is the last RC with only the version changed.
  Set the 1.x patch policy in `SECURITY.md` and `docs/stability.md`, and
  archive this change.
  Tagged on 9876ce42 and published on 2026-12-23 (crates.io, PyPI, GitHub
  release, Go tag, LuaRocks).
