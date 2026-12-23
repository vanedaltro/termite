# 1.0 API review

## Method

Six reviews read the public surface of 0.6.0 (main, ABI 1.148) against
[docs/stability.md](../../../docs/stability.md):

| Review | Surface | Findings |
| --- | --- | --- |
| RUST | `termite-tui` (`crates/termite`, imported as `termite`), plus the `termite-render` types it re-exports | 14 |
| R | `termite-render`, `termite-web` and Rust packaging: features, publish set, dependencies, `no_std`, MSRV, docs.rs | 11 |
| ABI | C ABI (`crates/termite-ffi`, `termite.h`) and the JSON scene, workspace and transport protocols | 12 |
| PY | Python `termite_tui`: the low-level session, `app`, `widgets`, `testing`, `authoring`, `capture` and packaging | 10 |
| GO | Go module `bindings/go`: `termite`, `termitetest`, `tui`, `tui/ui`, `tui/tuitest`, `cmd/termite-install` | 11 |
| CPP-LUA | `termite.hpp`, `termite_authoring.hpp`, `termite_authoring.h`, the Lua module, the rockspec and the examples | 12 |

We verified each blocker and should-fix finding by reading the cited code:

- `#[non_exhaustive]` occurs 16 times across 8 files in the two Rust
  crates.
- The array consts, `doc(hidden)` items, `=` pins and Session method
  chains were checked against their sources.
- The Error `Display`/`source` pairs and `impl Error for DocumentError {}`
  were read.
- The Python `__all__` lists, pilot signatures and status constants were
  read, as were the Go `Error`, untyped consts, `DefaultTokens`,
  `NotifyOption` and `NewComputed`.
- The C++ constructor, move assignment and error codes were read, as were
  the Lua `check` function and the `parent` handling.
- The rockspec, `go.mod` and the CI Go versions were compared.

We also re-ran the protocol leniency probe against the prebuilt
`target/debug/libtermite_ffi.dylib`, with no build. These requests are all
accepted with status 0:
- `{"op":"draw","extra":1}`;
- `{"op":"theme_names","x":1}`;
- a `label` node with a misspelled `"toltip"`.

`feature_capabilities` with an extra key is rejected with status 1.

**Verification outcome.** No finding was dropped as wrong. Four factual
errors were corrected in the merged text:

1. The C ABI exports **20** functions (`termite.h`). The ABI review said 23
   and the C++/Lua review said 19.
2. R2 cited `color_policy.rs:70-71` for `Color::White`/`Cyan` mapping to
   `Indexed(15)`/`Indexed(14)`. That file does not exist in
   `termite-render`. The two variants map to the ANSI named white and cyan
   (`crates/termite/src/backend_output.rs:460`,
   `crates/termite/src/render.rs:6237`). The finding stands: the named set
   is a historical accident.
3. GO-9 said that Python checks a minimum ABI minor. It does not. Python
   gates individual symbols by minor (`bindings/python/termite_tui/__init__.py:242,250`)
   and rejects only a wrong major (line 241).
4. CPP-LUA-06 counted coverage against 19 functions. Against the 20
   exports, C++ lacks `termite_snapshot_attributed` and
   `termite_event_loop_features`. Lua, Python and Go lack
   `termite_snapshot_attributed`.

CPP-LUA-12, the extra authoring request builders, is purely additive and
does not affect the freeze. It moves to the post-1.0 backlog at the end of
this document. Duplicates across reviews were merged. The 70 reviewer
findings became the 33 below.

**Severity.**
- *Blocker*: the release candidate cannot be cut until the work is done or
  closed by a recorded decision.
- *Should-fix*: it should land before the release candidate. If it does
  not, the current shape is frozen for 1.x.
- *Nice-to-have*: worth doing, but freezing the current shape is
  acceptable.

**Kind.**
- *breaking*: must land in a `0.x` minor before the release candidate.
- *decision*: the maintainer must choose first.
- *deprecate*: deprecate now, remove in a later `0.x` minor or keep
  through 1.x.
- *additive*: can land at any time before the freeze is measured.
- *docs*: documentation only.

Finding numbers group related topics. The blockers are listed first, so
API-19 appears among them, ahead of API-07.

## Summary per surface

- **Rust `termite-tui`.** Well documented (`deny(missing_docs)`). `Node`,
  `Session` and `render::Frame` are opaque, and `widget_api` already
  follows the growth rules. The rest is not ready:
  - The `#[non_exhaustive]` rule is unapplied: `Error`, `Event`, `Widget`,
    `WidgetOutcome`, every `*Options` and the chart types.
  - Array consts change type when they grow.
  - `tree_sitter::Language` from an exact-pinned 0.x crate appears in a
    public signature.
  - Session has 324 methods with telescoping `_with_*` variants.
  - There are five overlapping event paths, and `next_event` has two
    meanings.
  - Some names are duplicated: two `Role`s, two `Frame`s, two `Direction`s.
  - Builder names are mixed.
  - Nothing checks API drift.
- **`termite-render` and packaging.**
  - Freeze-ready: MSRV, `no_std`, docs.rs metadata, publish set and the
    re-export strategy.
  - Not ready:
    - option structs (`TextFlow`, `Progress`, `TextAttributes`) and
      growth enums (`Color`, `Underline`, `ClusterClass`) are exhaustive;
    - `termite-tui` depends on `doc(hidden)` items;
    - 22 dependencies are pinned with `=`;
    - serde is a mandatory public contract;
    - the style model is split five ways.
- **C ABI and protocol.**
  - Freeze-ready: the handle model, the two-pass buffers, the panic
    boundary, the event loop and the transport options v1 format.
  - Not ready:
    - the protocol ignores unknown fields;
    - failures reach bindings as a bare status;
    - feature names are missing for ABI 1.64–1.140;
    - two default enum values are named `legacy`;
    - one operation is undocumented;
    - superseded paths are not labeled;
    - there is no layout or symbol test.
- **Python.**
  - Freeze-ready: the core app model (reactive, messages, workers,
    screens, timers) and the snapshot helpers. `mypy --strict` is clean.
  - Not ready:
    - the public surface is undefined (no `__all__`, `widgets` outside the
      policy);
    - `app.__all__` exports driver internals;
    - `str`-typed enumerations would freeze;
    - three pilots disagree on units and key syntax;
    - errors carry only a number.
- **Go.**
  - Freeze-ready: the event loop, sealed interfaces, workers, screens and
    timers.
  - Not ready:
    - the module major and import path model is undecided;
    - `Error` has no named codes and two calls return wrong codes;
    - kinds are untyped;
    - there are mutable globals;
    - option types expose the wire map;
    - `NewComputed` returns a type whose `Set` panics;
    - test helpers are exported;
    - there is no minimum-ABI check;
    - `go.mod` says 1.22 but CI tests 1.24.
- **C++, C authoring and Lua.**
  - Freeze-ready: the thin RAII wrappers.
  - Not ready:
    - the authoring headers are outside the policy;
    - the C++ `Session(bool)` constructor is implicit;
    - Lua errors are bare strings;
    - Lua lacks constants and its `parent` field is 0-based;
    - error codes are inconsistent;
    - authoring helpers drift across languages;
    - the rock name and supported Lua versions are undecided.

## Findings

Each finding gives its severity and kind, the merged source finding IDs,
where (`file:line`), the problem, the proposal, and the impact on other
languages.

### Blockers

#### API-01 The `#[non_exhaustive]` growth rule is unapplied across `termite-tui`

- **Severity / kind:** blocker / breaking. **Sources:** RUST-01, RUST-09(3), ABI-5(3).
- **Where:**
  - The rule: `docs/stability.md:81-95`.
  - `crates/termite/src/lib.rs`: `:381` (`Error`, 23 variants), `:509`
    (`Input`), `:535` (`Event`).
  - `crates/termite/src/widget.rs`: `:284` (`Widget`), `:642`
    (`WidgetOutcome`).
  - `crates/termite/src/view.rs:138` (`ViewError`) and
    `crates/termite/src/document.rs:36` (`DocumentError`).
  - `crates/termite/src/chart_presentation.rs:46,213,404` (`ChartAxis`,
    `ChartDataset`, `ChartPresentation`).
  - `crates/termite/src/viewport.rs`: `:12` (`Backend`), `:127`
    (`SessionOptions`), `:169` (`TransportCapabilities`).
  - `crates/termite/src/scheduler.rs`: `:16` (`TimerOptions`), `:114`
    (`RuntimeEvent`), `:144` (`WorkerOptions`).
  - `crates/termite/src/table.rs:301` and
    `crates/termite/src/chrome.rs:18,228`.
  - `crates/termite/src/choice.rs:60-82` (`SelectValuePolicy`,
    `RadioMode`).
- **Problem:** The two crates use `#[non_exhaustive]` only 16 times. The
  types that carry it are `SessionEvent`, `ImmediateEvent`, `Chrome`, the
  accessibility types, `widget_api`'s four types and `LineBreaks`. About
  337 public enums and public-field structs lack it.
  - `Error` gains a variant with nearly every feature.
  - The chart types the policy cites as its precedent still have only
    public fields.
  - The `SessionOptions` doctest (`viewport.rs:197-201`) teaches
    `..SessionOptions::default()`. Functional record update is forbidden on
    a foreign `#[non_exhaustive]` struct, so adding the attribute after 1.0
    breaks every caller that followed the docs.
- **Proposal:** In 0.6, apply the rule mechanically:
  - **Errors** get `#[non_exhaustive]`: `Error`, `ViewError`,
    `DocumentError`, `PostError`, `ReactiveError`, `ImageError`,
    `SnapshotError`, `StyleError`, `MarkupError`.
  - **Event and outcome enums** get it: `Event`, `WidgetOutcome`,
    `RuntimeEvent`, `NavigationEvent`, `FocusEvent`, `MotionEvent`,
    `EditEvent`, `CustomEvent`, `DevtoolsEventKind`, `SnapshotOutcome`.
  - **Kind and mode enums** get it: `Widget`, `ComponentKind`, `Backend`,
    `Viewport`, `OverlayKind`, `ChoiceKind`, `ScreenKind`,
    `ChartDatasetKind`, `SeriesKind`, `RadioMode`, `SelectValuePolicy`.
  - **Every `*Options`, `*Presentation` and `*Capabilities` struct, plus
    `ChartAxis` and `ChartDataset`,** gets `#[non_exhaustive]` together
    with `new(..)`/`Default` and chainable setters, for example
    `SessionOptions::new().backend(Backend::Memory).viewport(..)` and
    `TimerOptions::new(delay).repeat(d)`. Rewrite every doctest and example
    that uses functional record update.
  - **Output records** (`TimerInfo`, `WorkerInfo`, `DevtoolsNode`) also
    get it.
  - **Closed types stay exhaustive,** each with a doc line saying so:
    `Rect`, `Size`, `Cursor`, `KeyPhase`, `EventResult`, `ComposePhase`,
    `immediate::Margin`.
  - **A CI check** in the style of `tests/verify_*.py` lists
    `pub enum`/`pub struct` items with public fields that lack the
    attribute and are not on an allowlist.
- **Cross-language:** Rust only, no ABI impact. Go keyed literals and
  Python keyword dataclasses are already additive.

#### API-02 Input, style and render types that `widget_api` exposes are exhaustive and will grow

- **Severity / kind:** blocker / breaking. **Sources:** RUST-02, R1, R2.
- **Where:**
  - `crates/termite/src/input.rs`: `:10` (`InputModes`), `:44`
    (`Modifiers`, public fields), `:62` (`KeySymbol`), `:157`
    (`PointerButton`), `:169` (`PointerKind`), `:190`
    (`InteractionInput`).
  - `crates/termite-render/src/style.rs`: `:5` (`Color`), `:33`
    (`Underline`), `:46` (`Blink`), `:58`/`:81` (`TextAttributes`,
    `TextAttributeOverrides`), `:198` (`Cell`).
  - `crates/termite-render/src/rich_text.rs`: `:14` (`TextStyle`),
    `:118-133` (`TextFlow`, whose doc at `:119-121` recommends struct
    literals with `..TextFlow::default()`), `:146` (`RichText`).
  - `crates/termite-render/src/visual.rs`: `:19` (`ProgressKind`), `:41`
    (`Progress`).
  - `crates/termite-render/src/big_text.rs:21,68`,
    `crates/termite-render/src/image.rs:265,336`,
    `crates/termite-render/src/bidi.rs:64` and
    `crates/termite-render/src/text.rs:65` (`ClusterClass`).
  - `crates/termite/src/immediate/buffer.rs:21` (`CellStyle`),
    `crates/termite/src/browser/mod.rs:229` (`PageResponse`).
- **Problem:** `widget_api/mod.rs:64-80` tells widget crates that only its
  four types grow. Yet `WidgetInput` carries `KeySymbol`, `Modifiers` and
  `PointerKind`, which widget authors match on. Growth is predictable:
  - back and forward buttons;
  - `caps_lock`/`num_lock` modifiers from kitty;
  - curly, dotted and dashed underline;
  - the other ANSI named colors;
  - new cluster classes;
  - sextant image cells.

  `TextFlow` has already grown once (c7f25163). Each addition after 1.0
  would be a major release and a `CONTRACT_VERSION` bump.
- **Proposal:** In 0.6 (or 0.7 for `termite-render`):
  - **Enums** get `#[non_exhaustive]`: `KeySymbol`, `PointerButton`,
    `PointerKind`, `InteractionInput`, `Color`, `Underline`, `Blink`,
    `ClusterClass`, `ImageCellMode`, `ProgressKind`, `BigTextFont`,
    `SparklineSummary`, `TextTarget`, `TextOverflow`, `WallTimeError`,
    `ClockFormatError`, `PageResponse`.
  - **Structs** get `#[non_exhaustive]` with constructors or builders:
    `Modifiers`, `InputModes`, `TextAttributes`,
    `TextAttributeOverrides`, `CellStyle`, `TextFlow`, `RichText`,
    `TextStyle`, `Progress`, `BigText`, `ImageLayout`, `Bidi`. They keep
    their existing consts (`Modifiers::NONE`, `InputModes::ALL`).
  - **`Cell`** gets private fields with `symbol()`, `style()` and `width()`
    accessors.
  - **`PageResponse::Rejected.message`** becomes `Cow<'static, str>`.
  - **Documentation:**
    - Delete the struct-literal advice at `rich_text.rs:119-121`.
    - Rewrite the examples at `crates/termite-render/src/lib.rs:16` and
      `visual.rs:36`.
    - List these types as growable in the `widget_api` stability section.
  - **Plain-data types stay exhaustive:** `Rect`, `Size`, `FitRect`,
    `ImageCell`, `SparklineSample`, `LineGaugeSegment`.

  The `Color` variant set is decided in API-18.
- **Cross-language:** Wire names in the protocol already grow additively,
  so this aligns Rust with them. There is no binding change.

#### API-03 Fixed-length array types in public consts

- **Severity / kind:** blocker / breaking. **Sources:** RUST-03, R2.
- **Where:**
  - `crates/termite/src/document.rs`: `:4268` (`LEGACY_FEATURES: [&str; 63]`),
    `:4339` (`NAMED_FEATURES: [(&str, u16); 10]`).
  - `crates/termite/src/viewport.rs:27` (`Backend::ALL: [Self; 5]`).
  - `crates/termite/src/theme.rs:60` (`BUILT_IN_THEMES: [&str; 6]`).
  - `crates/termite-render/src/text.rs`: `:96` (`ClusterClass::UNCERTAIN: [Self; 12]`),
    `:895` (`FALLBACK_TABLE: [FallbackRow; 8]`).
  - `crates/termite/src/contrast.rs:130` (`Deficiency::ALL: [Self; 3]`).
- **Problem:** The length is part of the type. `NAMED_FEATURES` gained an
  entry at almost every ABI minor from 1.141 to 1.148. After 1.0, every
  new named feature, theme, backend or cluster class would break callers
  who name the type or destructure the array.
- **Proposal:** Change each one to a `&'static [T]` slice, for example
  `pub const NAMED_FEATURES: &[(&str, u16)] = &[..]`. Use a slice for
  `LEGACY_FEATURES` too, for uniformity, even though it is frozen by ABI 1.
  Keep the arrays that are fixed by definition (`HEATMAP_SHADES`,
  `immediate::HALF_BLOCKS`). `FALLBACK_TABLE` moves under API-04.
- **Cross-language:** None. The binding feature lists are queried at run
  time.

#### API-04 `termite-tui` depends on `#[doc(hidden)]` `termite-render` items under a caret requirement

- **Severity / kind:** blocker / decision. **Sources:** R3.
- **Where:**
  - `crates/termite-render/src/text.rs:841,857,894,977`:
    `TerminalIdentity`, `FallbackRow`, `FALLBACK_TABLE` and
    `fallback_row`, all `#[doc(hidden)] pub`.
  - Used at `crates/termite/src/text_width.rs:16,264,400`.
  - `crates/termite/Cargo.toml:81` requires
    `termite-render = { .., version = "0.6.0" }`.
  - `docs/stability.md:78-79` exempts hidden items from compatibility.
- **Problem:** The policy allows termite-render 1.1 to change hidden items.
  A `cargo update` can then pair termite-render 1.1 with termite-tui 1.0,
  and the build fails.
- **Proposal:** Move the four items into `crates/termite/src/text_width.rs`.
  Terminal identification does not belong in the alloc-only renderer.
  Pin `termite-render = "=X.Y.Z"` from `termite-tui`, kept in lockstep by
  `just version-check`. Add a sentence to `docs/stability.md:17-18`: the
  two crates release in lockstep, and `termite-tui` pins `termite-render`
  exactly.
- **Cross-language:** None.

#### API-05 The scene protocol ignores unknown fields on about 73 operations and on every node

- **Severity / kind:** blocker / breaking. **Sources:** ABI-1.
- **Where:**
  - `crates/termite/src/document.rs`: `:70-75` (`Request` is internally
    tagged with `deny_unknown_fields`, but unit variants such as
    `ThemeNames` at `:107` ignore extra keys); `:2472` (`#[serde(flatten)]`
    into `SceneLayout` at `:2602`, which has no `deny_unknown_fields`).
  - `docs/stability.md:192-194`.
- **Problem:** The policy says extra fields are rejected. Re-probed in this
  review, these are all accepted with status 0:
  - `{"op":"draw","extra":1}`;
  - `{"op":"theme_names","x":1}`;
  - a label with `"toltip"`.

  The legacy `input` op ignores extra keys in its unit kinds. Once 1.0
  freezes this leniency, rejecting the keys becomes a major change.
- **Proposal:** In 0.7, listed under "Changed":
  1. Turn every unit variant into an empty struct variant (`ThemeNames {}`).
     Alternatively, add a pre-pass in `execute()` (`document.rs:4387`) that
     rejects keys other than `op` for operations that take no fields.
  2. Replace the `flatten` on `SceneNode`: deserialize to a map, remove the
     shared keys, then deserialize the rest into `SceneLayout` with
     `deny_unknown_fields`.
  3. Do the same for the unit kinds of the `input` op.
  4. Add `tests/fixtures/unknown-fields.ndjson` with negative cases that
     every language replays.
- **Cross-language:** The fix is in one place, the runtime. Bindings that
  send a stray key (the Python app layer, the Go `ui` layer) must be fixed
  in the same pull request. The full replay and cookbook suites find them.

#### API-06 The public surface of Python and of the C, C++ and Lua helpers is undefined

- **Severity / kind:** blocker / docs. **Sources:** PY-01, CPP-LUA-01, GO-8 (path).
- **Where:**
  - `docs/stability.md:99-101` (Python), `:21-22` (rows),
    `:121` (`tuitest` should be `tui/tuitest`), `:127-131` (Lua).
  - `bindings/python/termite_tui/__init__.py:1-14` (no `__all__`), and the
    same for `testing.py`, `authoring.py` and `capture.py`.
  - `bindings/c/termite_authoring.h:11-21,176-187`,
    `bindings/cpp/termite_authoring.hpp` and
    `bindings/lua/termite_authoring.lua`.
- **Problem:**
  - **Python.** The policy covers only `termite_tui` and
    `termite_tui.app`. That leaves out `termite_tui.widgets` (every widget)
    and `testing`, which the docs tell users to import. Because there is no
    `__all__`, the current wording freezes `ct`, `json`, `os`, `Any` and
    the other imports.
  - **C, C++ and Lua authoring.** The authoring headers and module ship in
    archives, vcpkg and the rockspec, but no row covers them. Nothing says
    that C++ compatibility is source-level only, what the C++ minimum is,
    or whether `TermiteAccessible` may grow.
  - **Lua.** It does not wrap the ABI one-to-one: it lacks
    `termite_snapshot_attributed`.
- **Proposal:**
  - **Python.**
    - Add explicit `__all__` to `termite_tui`, `testing`, `authoring` and
      `capture`.
    - Reword `stability.md:99`: "the names in `__all__` of `termite_tui`,
      `termite_tui.app`, `termite_tui.widgets`, `termite_tui.testing`,
      `termite_tui.authoring` and `termite_tui.capture`, with their type
      hints. Underscore names and modules are private."
    - Add a test that fails when a module's public `dir()` differs from its
      `__all__`.
  - **C, C++ and Lua authoring.**
    - Add rows to the "What is versioned" table for `termite_authoring.h`,
      the C++ headers and `termite_authoring.lua`.
    - Add a "Header-only C and C++" section:
      - `Termite*`/`termite_document_*` names are reserved, so `termite.h`
        never reuses them;
      - authoring structs only grow at the end and are zero-initialised or
        built with designated initialisers;
      - C++ compatibility is source-level, with no ABI promise for inline
        code;
      - the C++ standard minimum (decision 25).
  - **Lua.** Rewrite the Lua paragraph to list what is wrapped.
  - **Go.** Fix `tui/tuitest` at `:121`.
- **Cross-language:** Go already scopes its contract by package list. This
  brings Python, C, C++ and Lua to the same level.

#### API-08 Enumeration-like parameters are plain strings, and the policy forbids narrowing them later

- **Severity / kind:** blocker / decision. **Sources:** PY-04, GO-5.
- **Where:**
  - The policy: `docs/stability.md:107-109`.
  - Python `str` parameters:
    - `bindings/python/termite_tui/app/_app.py:1782` (`notify` severity);
    - `widgets/_controls.py:101,166` (Button `variant`, Input `type`);
    - `widgets/_data.py:49` and `widgets/_containers.py:86`
      (`orientation`);
    - `testing.py:139,213,405` and `app/_pilot.py:83,192` (update modes);
    - `authoring.py:75` (`font`, `align`).
  - Python `Session(options: Dict[str, Any])` at `__init__.py:327`.
  - Go: `bindings/go/tui/ui/app.go:1226-1245`
    (`NotifyOption func(map[string]any)`, `Severity(string)`),
    `bindings/go/tui/ui/accessibility.go:150-158` (`AnnounceOption`) and
    `bindings/go/tui/ui/widgets_controls.go:110-116` (`Variant(string)`).
- **Problem:** Narrowing `str` to `Literal` after 1.0 is a breaking change
  under the policy. In Go, the option types expose the wire map, so users
  can inject arbitrary protocol fields and the implementation can never
  stop using a map. Strings with a closed set of values are unchecked in
  both languages.
- **Proposal:**
  - **Python.** Use exported `Literal` aliases now for the common cases:
    `Severity`, `ButtonVariant`, `InputType`, `Orientation`, `UpdateMode`,
    `ComposePhase`. Add `SessionOptions(TypedDict, total=False)` and a
    `SupportsRuntime` Protocol for snapshot `source`. Also add the
    catch-all sentence to stability.md: documented `str` parameters may be
    narrowed to `Literal` in a minor, and `Dict[str, Any]` replies follow
    the protocol rules.
  - **Go.**
    - `type NotifyOption func(*notifyConfig)` and
      `type AnnounceOption func(*announceConfig)` over unexported structs.
    - `type Severity string` with the constants `SeverityInformation`,
      `SeverityWarning` and `SeverityError`, and a `WithSeverity` option.
    - `ButtonVariant` constants.
- **Cross-language:** Rust uses non-exhaustive enums (API-01). This writes
  down the Python and Go analogue.

#### API-09 Go module major version and import path

- **Severity / kind:** blocker / decision. **Sources:** GO-1.
- **Where:** `docs/stability.md:20,117-125`,
  `.github/workflows/release.yml:590-597`, `bindings/go/go.mod:1`.
- **Problem:** The Go module is tagged in lockstep with the crates. Go
  semantic import versioning then forces a `/v2` import path on every Go
  user at any Rust 2.0, even when the Go API did not change. The module
  path is a personal GitHub path, and after v1 it is permanent: the proxy
  and checksum database keep it. No documented rule covers RC tags such as
  `bindings/go/v1.0.0-rc.1`.
- **Proposal:** Record one model under "### Go" (decision 21). Recommended:
  the Go major follows the C ABI major, which is frozen at 1, and the Go
  module moves to `/v2` only for a breaking Go API change. Decide on a
  vanity path before the first v1 tag (decision 22). State that RCs push
  `bindings/go/vX.Y.Z-rc.N`, and check that `release.yml:596` does so.
- **Cross-language:** Only Go encodes the major in the import path.

#### API-19 No API drift check exists, so the release candidate gate cannot be verified

- **Severity / kind:** blocker / additive. **Sources:** RUST-11, R8, ABI-9.
- **Where:**
  - `.github/workflows/foundation.yml` and `release.yml`: no
    `cargo-semver-checks` or `cargo public-api` job.
  - `docs/stability.md:149-150` cites "legacy ABI tests" that do not
    exist.
  - `crates/termite-ffi` has no `tests/` directory, and
    `crates/termite-ffi/src/wire.rs:7-50` has no size or offset
    assertions.
  - `openspec/roadmap.md` Milestone 11.
- **Problem:** "No API changes for one release cycle" cannot be checked.
  Reviewers cannot see a lost trait impl, a lost auto trait or a changed
  signature in a 450-name crate root. Nothing builds an old `termite.h`
  client against the new library, and nothing asserts struct layout or
  the exported symbol set.
- **Proposal:**
  1. Add a `semver` CI job running
     `cargo semver-checks check-release -p termite-tui -p termite-render --baseline-rev <last tag>`.
  2. Commit `cargo public-api` snapshots, with and without
     `--all-features`, under `tests/public-api/`. A diff is a reviewed
     change, and during the RC cycle it is a release blocker.
  3. Add Python and Go surface snapshots: the `__all__` and signature dump
     from `site/build.py`'s inspect, and `go doc -all` output.
  4. Add `const _: () = assert!(size_of::<TermiteNode>() == ..)` and
     `offset_of!` checks in `wire.rs`, plus `_Static_assert`s in
     `tests/c/abi_layout.c`.
  5. Add a job that compiles `tests/c` and `examples/c` against the
     `termite.h` from `v0.1.0` and runs them against the current library.
  6. Commit `crates/termite-ffi/termite.symbols` and fail CI when an export
     is lost or changed.
  7. Add a Python test that asserts the `ctypes.sizeof` of `_Node`,
     `_Style` and `_Event`.

  Fix `stability.md:150` to name the real job.
- **Cross-language:** Covers all six languages.

### Should-fix

#### API-07 Internal helpers are exported, so 1.0 would freeze them

- **Severity / kind:** should-fix / breaking. **Sources:** PY-02, PY-10, GO-7, RUST-12.
- **Where:**
  - Python:
    - `bindings/python/termite_tui/app/__init__.py:38-39,52-61`
      (`EventDriver`, `HeadlessDriver`, `ManualDriver`,
      `TerminalDriver`, `RuntimeSession`, `rewrite_type_selectors` in
      `__all__`, while `_make_driver`/`_run_async_with` at
      `app/_app.py:469,509` are private);
    - `app/_reactive.py:48-60` (`stored`), `app/_app.py:159-161` (the
      `Timer` constructor), `widgets/_data.py:223` (writable
      `Log.line_count`).
  - Go:
    - `bindings/go/tui/tuitest/script.go:25,39` (`LoadScript`,
      `ScriptFrames`, `Script`, `AssertFrames`);
    - `bindings/go/termitetest/snapshot.go:76` (`UpdateMode`) and
      `bindings/go/tui/ui/selector.go:191` (`RewriteTypeSelectors`);
    - `bindings/go/cmd/termite-install/main.go:48-70` (exported names in
      package `main`).
  - Rust: `crates/termite/src/devtools.rs:344` (`running_servers`), the
    root re-exports of devtools records and the duplicate paths at
    `crates/termite/src/lib.rs:228,247,351-364`.
- **Problem:** No public API accepts a Python driver, yet the drivers are
  exported. The Go parity helpers exist only for the repository's own
  parity scripts. Inspector records with public fields will change with
  the inspector. Every name reachable at two paths freezes both.
- **Proposal:**
  - **Python.** In 0.6, drop the drivers, `RuntimeSession` and
    `rewrite_type_selectors` from `__all__` and serve them through a
    module `__getattr__` that warns (`DeprecationWarning`). Rename `stored`
    to `_stored`. Make `Log.line_count` a read-only property. Document
    `Timer` as created by `set_interval`/`set_timer` only.
  - **Go.** Move the parity helpers to `bindings/go/internal/parity`, and
    unexport `UpdateMode`, `RewriteTypeSelectors` and the `termite-install`
    helpers.
  - **Rust.**
    - Expose devtools only under `termite::devtools` and declare its
      records unstable in stability.md.
    - Make `running_servers` `#[doc(hidden)]`.
    - Keep one canonical path per item, with `#[doc(no_inline)]` where a
      second path is kept on purpose.
    - Move `eta_text`, `format_plot_value` and `display_value` under their
      modules, or behind a `#[doc(hidden)] __ffi` module.
- **Cross-language:** Python and Go would otherwise be the only bindings
  that freeze driver and test internals.

#### API-10 The `syntax` feature exposes tree-sitter 0.x types; public dependencies are unlisted

- **Severity / kind:** should-fix / breaking. **Sources:** RUST-04, R4, RUST-09(5).
- **Where:**
  - `crates/termite/src/syntax_profile.rs`: `:823`
    (`pub use tree_sitter::Language as SyntaxLanguage`), `:827`
    (`SyntaxLanguageFn`), `:850-855` (`register_syntax_grammar(.., language: SyntaxLanguage)`).
  - `crates/termite/Cargo.toml:64` (`tree-sitter = "=0.26.13"`).
  - Other third-party types in signatures: `field_validation.rs:47` and
    `syntax.rs:60` (`regex::Error`), `widget.rs:1484` (`serde_json::Value`),
    `event_loop.rs:891` (`futures_core::Stream`), `tokio_session.rs:51,62`.
- **Problem:** Every tree-sitter minor is breaking, so after 1.0 the
  grammar engine could not move without a termite major. The 1.x
  dependencies whose types appear in the API (serde, serde_json, regex,
  tokio) and futures-core 0.3 are not recorded as part of the contract.
- **Proposal:**
  - Make `register_syntax_grammar` take `SyntaxLanguageFn` only (the
    `tree-sitter-language` shim), convert it internally, and deprecate
    `SyntaxLanguage` in 0.6. Its removal is planned for 0.7.
  - Wrap `regex::Error` in a termite `PatternError`.
  - Add a "Public dependencies" list to stability.md:
    - serde 1;
    - serde_json 1;
    - tokio 1 (`tokio` feature);
    - futures-core 0.3 (`futures` feature);
    - tree-sitter-language 0.1 (`syntax` feature).

    A major bump of any of them requires a termite major.
- **Cross-language:** None. The C ABI already takes a function pointer.

#### API-11 22 exact `=` dependency pins in the published manifest

- **Severity / kind:** should-fix / decision. **Sources:** R6.
- **Where:** `crates/termite/Cargo.toml:61-80`: `getrandom =0.4.3`,
  `tiny_http =0.12.0`, `streaming-iterator`, `tree-sitter`,
  `tree-sitter-language` and 16 grammar crates. Dev-dependencies at
  `:115-117`.
- **Problem:** A library with exact pins fails to resolve next to other
  crates that pin differently, and `getrandom` is in most dependency
  graphs. Security patches also cannot reach users. Reproducibility
  already comes from `Cargo.lock` and `--locked`.
- **Proposal:** Use caret requirements. Use `~0.26.13` for tree-sitter
  only, if the grammar catalog needs it. Keep `--locked` in CI. Add a
  `minimal-versions` and latest-compatible build at MSRV 1.88.
- **Cross-language:** None. The C library and wheels build from the
  lockfile.

#### API-12 Telescoping, FFI-shaped `Session` methods

- **Severity / kind:** should-fix / deprecate. **Sources:** RUST-05, RUST-14.
- **Where:**
  - `crates/termite/src/lib.rs`: `:1049,1068,1078,1089` (four
    `schedule_timer*`), `:1116,1133,1143,1153` (four `spawn_worker*`;
    `_with_notifications` adds a bare `notify: bool`), `:1261,1273`
    (`poll_runtime*`), `:676-697` (`headless*`, `live*`).
  - `crates/termite/src/widget.rs:1155,1166,1187` (`write_log*`).
  - `crates/termite/src/scroll.rs:457,462,468,623,628,638`.
  - `crates/termite/src/routing.rs:553,561`.
- **Problem:** Each new parameter became a new method name instead of a
  field on the options struct that already exists. After 1.0, every future
  parameter adds another `_with_x` method. Worker closures are fixed to
  `Result<u64, String>`, the C ABI's result shape.
- **Proposal:**
  - Once API-01 makes the options non-exhaustive, fold the parameters into
    them: `TimerOptions` gains `missed_ticks` and `name`, `WorkerOptions`
    gains `notify`, and `WriteLogOptions` and `ScrollOptions` cover the
    rest.
  - Keep one short form and one `_with(options)` form per operation, plus
    `headless(size, theme)` and `open(options, theme)`.
  - Deprecate the rest with `#[deprecated(since = "0.6.0")]` and remove
    them in 0.7.
  - Decide whether a generic `spawn_task<T>` replaces the `u64` worker
    result (decision 4), or document the `u64` shape as a status by design.
- **Cross-language:** The C ABI keeps its additive functions. Python and
  Go already use keyword arguments and option structs.

#### API-13 Overlapping event models, and `next_event` means two things

- **Severity / kind:** should-fix / decision. **Sources:** RUST-06.
- **Where:**
  - `crates/termite/src/lib.rs:509-555,1452` (`Input`, `Event`,
    `Session::poll`).
  - `crates/termite/src/routing.rs:553` (`poll_interaction`).
  - `crates/termite/src/event_loop.rs:674,681,686`: `next_event` returns a
    future.
  - `crates/termite/src/immediate/terminal.rs`: `:283`
    (`ImmediateTerminal::next_event(timeout)` blocks), `:301`
    (`next_event_async`).
- **Problem:** Rust users have five overlapping read paths. The root names
  `Event` and `Input` belong to the least capable model. The same method
  name blocks on one type and returns a future on another.
- **Proposal:**
  - Make `SessionEvent` and `next_event` the documented primary model.
  - Rename `ImmediateTerminal::next_event(timeout)` to `poll_event` and
    `next_event_async` to `next_event`, deprecating the old names in 0.6.
  - Either deprecate the basic `Input`/`Event`/`poll`/`inject(Input)`
    model, or move it under `termite::basic` (decision 1).
- **Cross-language:** The C ABI keeps `termite_poll` as legacy (API-22).
  Python and Go already have one event loop.

#### API-14 Duplicate and colliding Rust types

- **Severity / kind:** should-fix / deprecate. **Sources:** RUST-07, R9.
- **Where:**
  - Two role enums: `crates/termite/src/accessibility/mod.rs:57,87,131`
    (`Alertdialog`, `Option`, `Progressbar`) and
    `crates/termite/src/widget_api/mod.rs:528` (`ProgressBar`).
  - Two accessibility builders: `crates/termite/src/view.rs:1363`
    (`with_accessible`) and `crates/termite/src/widget_api/node.rs:226`
    (`with_accessibility`, which non-custom nodes ignore).
  - Two `Frame`s: `crates/termite/src/render.rs:56` and
    `crates/termite/src/immediate/frame.rs:170`.
  - Two `Direction`s: `crates/termite-render/src/bidi.rs:33` and
    `crates/termite/src/immediate/layout.rs:46`.
- **Problem:**
  - The two role enums spell the same role differently. The accessibility
    one has a variant named `Option`, which shadows `std::option::Option`
    under a glob import.
  - `ImmediateTerminal::draw` passes one `Frame` to its closure and returns
    the other.
  - Glob-importing `termite::*` and `termite::immediate::*` makes
    `Direction` ambiguous.
- **Proposal:**
  - **Roles.** Keep one `Role` with CamelCase variants and
    `#[serde(rename = "alertdialog")]` wire names: `AlertDialog`,
    `ProgressBar`, `Image`, `ListOption`. Make `widget_api::Accessibility`
    hold it.
  - **Accessibility builders.** Add
    `impl From<widget_api::Accessibility> for Accessible` and deprecate
    `with_accessibility`.
  - **Frame.** Rename `termite::Frame` to `RenderedFrame`, with a
    deprecated alias.
  - **Direction.** Rename the bidi `Direction` to `TextDirection`, with a
    deprecated alias.
- **Cross-language:** The wire names stay. Python and Go are unaffected.

#### API-15 Mixed builder naming (`with_*` and bare names on the same type)

- **Severity / kind:** should-fix / deprecate. **Sources:** RUST-08.
- **Where:**
  - `crates/termite/src/view.rs`: `:1256` (`disabled()`), `:1267`
    (`styled`), `:1273` (`identified`), `:1279` (`class`), `:1285`
    (`with_help`), `:1293` (`maximizable(bool)`).
  - `crates/termite/src/container_focus.rs:43` (`focusable(bool)`).
  - Across the crate there are 163 `with_*` builders and 77 bare builders.
- **Problem:** There is no rule a user can predict from, and after 1.0
  every spelling is permanent.
- **Proposal:** Write the convention in CONTRIBUTING.md:
  - retained builders use `with_<noun>(value)` and `with_<flag>(bool)`;
  - immediate-mode widgets keep their Ratatui-style bare names.

  Add `with_id`, `with_style`, `with_class`, `with_focusable` and
  `with_maximizable`. Deprecate the old names in 0.6 and remove them in
  0.7.
- **Cross-language:** Go already uses `WithX`. Python uses keyword
  arguments.

#### API-16 Rust error types: duplicated chain, missing `source()`, stringly payloads

- **Severity / kind:** should-fix / breaking. **Sources:** RUST-09.
- **Where:**
  - `crates/termite/src/lib.rs`: `:428-461` (`Display` prints the inner
    error) and `:463-475` (`source()` returns it as well), `:394`
    (`UnsupportedOperation(&'static str)`), `:416` (`InvalidSyntax(String)`).
  - `crates/termite/src/document.rs:66` (`impl std::error::Error for DocumentError {}`).
- **Problem:** anyhow and eyre print wrapper messages twice.
  `DocumentError` breaks the chain. Free-text payloads freeze the variant
  shape.
- **Proposal:**
  - Wrapper variants get a short context `Display` ("invalid view") and
    expose the inner error only through `source()`.
  - Implement `DocumentError::source`.
  - Replace the `&'static str` and `String` payloads with opaque
    `Unsupported` and `SyntaxProblem` types that have accessors.
- **Cross-language:** Binding status mapping keys off the variant and is
  unaffected.

#### API-17 Status codes and error reporting differ across the ABI and every binding

- **Severity / kind:** should-fix / breaking. **Sources:** ABI-2, ABI-8, PY-05, GO-2, CPP-LUA-03, CPP-LUA-07.
- **Where:**
  - The C ABI: `crates/termite-ffi/src/lib.rs:114-130` (after a panic the
    session is close-only), `:140-162` (`map_error`), `:192-196,263-266`
    (the `DocumentError` message is dropped), and
    `crates/termite-ffi/include/termite.h:15-32`.
  - The `post` op: `docs/dashboard-protocol.md:102-106`.
  - Python: `bindings/python/termite_tui/__init__.py:88-90` (3 of 12
    `STATUS_*`), `:187-192` (`TermiteError`), and plain `RuntimeError` at
    `:241,337,414,496,528,541,555`.
  - Go: `bindings/go/session.go:146-158` (no named codes), `:201`
    (ABI mismatch reported as `INVALID_ARGUMENT`), `:354-356`
    (`Runtime` without the capability reported as `INVALID_ARGUMENT`,
    while `:187` returns `UNSUPPORTED`).
  - C++: `bindings/cpp/termite.hpp:59` (ABI mismatch as
    `INVALID_ARGUMENT`) versus `:175` (`UNSUPPORTED`), and `:130`.
  - Lua: `bindings/lua/termite.c:9-11,38-39,146-147` (string errors with
    no code).
- **Problem:** A rejected request is `Termite error 1` in every language,
  with no operation name and no message, although `DocumentError` formats
  a precise one. The same condition yields different codes in different
  places. Lua errors cannot be told apart without matching on the message
  text. The header does not document:
  - the close-only state after a panic;
  - the three meanings of `TERMITE_CLOSED`;
  - which functions return which codes;
  - that a new code is returned only by newer functions.

  Changing which code a call returns, or the type of the Lua error value,
  is a breaking change after 1.0.
- **Proposal:**
  1. **ABI 1.149:** add
     `termite_last_error(handle, output, capacity, required)`. It uses the
     two-pass contract and returns
     `{"status","kind","op","message"}`. Handle 0 reports the calling
     thread's last open failure. `kind` and `status` are frozen; the
     message text is not. Name it `error_details` in
     `feature_capabilities`.
  2. **Header and stability.md:** add a per-function code table. Document
     the close-only state after `TERMITE_PANIC`. State the rule: "a code
     added in ABI 1.N is returned only by functions and operations added in
     1.N or later; treat any unknown nonzero code as failure". Reserve
     codes 12 to 255.
  3. **"Feature missing" and an ABI major mismatch** are
     `TERMITE_UNSUPPORTED` everywhere: Go `session.go:201,355`, C++
     `termite.hpp:59,130`, Python's six `RuntimeError` sites (as an
     `UnsupportedError(TermiteError)` that remains a `RuntimeError`) and
     Lua.
  4. **Bindings name every code:**
     - Python: `Status` IntEnum or all `STATUS_*`;
     - Go: `ErrInvalidArgument`…`ErrQueueFull` typed `Error` constants, so
       `errors.Is` works;
     - Lua: `termite.INVALID_ARGUMENT`…;
     - C++: `termite::status_name`.

     Messages read `Termite error 3 (wrong thread)`, plus the operation
     where known.
  5. **Lua** raises a table `{status=, message=}` with `__tostring`.
  6. **State in every language** that the message text is not part of the
     contract.
- **Cross-language:** All six languages. One status-name table is shared
  in spirit, and `tests/verify_capabilities.py` checks the names.

#### API-18 The `Theme` constructor parameter, the minimal `Color` enum and five style types

- **Severity / kind:** should-fix / decision. **Sources:** RUST-10, R2 (Color), R7.
- **Where:**
  - `crates/termite/src/theme.rs:7-35` (`Theme` with four button styles).
  - `crates/termite-render/src/style.rs`: `:5-17` (`Color`: `Default`,
    `White`, `Cyan`, `Indexed`, `Rgb`), `:21` (`Style` with fg, bg and
    `bold`), `:56-58` ("Bold remains in Style"; `TextAttributes`), `:180`
    (`AttributedStyle`), `:198-205` (`Cell` without attributes).
  - `crates/termite-render/src/rich_text.rs:14` (`TextStyle`).
  - `crates/termite-render/src/buffer.rs:27,82,179` (attributes kept in a
    side map; `diff` yields cells without them).
  - Every constructor takes `Theme`: `crates/termite/src/lib.rs:676`.
- **Problem:**
  - Every session constructor takes a four-field legacy struct, while real
    theming lives elsewhere.
  - `Color` names only the two colors `Theme::default` happens to use.
  - `bold` sits apart from the other attributes, and output adapters
    must query attributes cell by cell.
  - Everything here becomes permanent at 1.0.
- **Proposal:** Decide before the RC (decisions 6 and 7). Recommended
  minimum:
  - make `Theme` opaque (private fields, `default()`, `built_in(name)`,
    accessors);
  - give `Color` all 16 ANSI names and mark it `#[non_exhaustive]`;
  - move `bold` into `TextAttributes` and make `Style` `#[non_exhaustive]`
    with fg, bg and attributes, so `AttributedStyle` can be dropped;
  - make the `Cell` fields private (API-02).

  Document which style type is user-facing.
- **Cross-language:** Bindings pass themes by name or palette. Rust only.

#### API-20 Mandatory serde derives make wire shapes part of the Rust API

- **Severity / kind:** should-fix / decision. **Sources:** R5, RUST open question.
- **Where:**
  - `crates/termite-render/Cargo.toml:25` (serde is not optional).
  - The derives are inconsistent:
    - `crates/termite-render/src/geometry.rs:11-12` (`Rect`, both traits,
      `deny_unknown_fields`);
    - `style.rs:31,44` (`Deserialize` only);
    - `image.rs:59,74,263`;
    - `Color` and `Size` have none.
  - `crates/termite/src/viewport.rs:125` (`SessionOptions` derives both).
- **Problem:** Removing a derive, or gating it behind a feature later, is
  breaking. Changing a Rust type silently changes the protocol. This is
  the last chance to make serde optional for `no_std` users.
- **Proposal:** Add an optional `serde` feature to `termite-render`, enabled
  by `termite-tui`. State in stability.md that serde impls on
  `termite-tui`/`termite-render` types follow the scene-protocol rules
  (additive), and that they are not a separate Rust JSON contract
  (decision 5). Derive both traits consistently on value types, or none.
- **Cross-language:** Protects the protocol's additive rule.

#### API-21 Feature discovery has a gap of about 75 minors, and the capability mask needs an explicit freeze

- **Severity / kind:** should-fix / decision. **Sources:** ABI-3, ABI-4.
- **Where:**
  - `crates/termite/src/document.rs:4339-4350` (10 named features).
  - `docs/stability.md:168-171`.
  - `crates/termite-ffi/include/termite.h:99-100,163` (the last bit,
    `FOOTER_ACTIONS`, came with ABI 1.63).
  - `crates/termite-ffi/src/lib.rs:172-174`.
- **Problem:** The policy says `feature_capabilities` names every feature.
  It does not name the features from 1.64 to 1.140: keymaps, plots, the
  event loop, contrast checks and others. Bits 0 to 62 are used and bit 63
  is unassigned. The header still reads as if bits keep coming.
- **Proposal:** Choose option A (decision 11): backfill a `NAMED_FEATURES`
  entry, with its minor, for every user-visible feature from 1.64 to
  1.140. That is additive. Extend `tests/verify_docs.py` so that a
  protocol section introducing an ABI minor must also name its feature.
  State in `termite.h:99` and stability.md:

  > The mask is complete. Bits 0 to 62 keep their meaning for the life of
  > ABI 1. Bit 63 is reserved and always zero.

  Optionally add `TERMITE_CAP_ALL`. Optionally rename `LEGACY_FEATURES` to
  `CAPABILITY_MASK_FEATURES` with a deprecated alias.
- **Cross-language:** `tests/verify_capabilities.py` asserts that bit 63
  is zero in every binding.

#### API-22 Legacy surfaces are unlabeled, two default values are named `legacy`, and one operation is undocumented

- **Severity / kind:** should-fix / deprecate. **Sources:** ABI-5, ABI-6, ABI-7, ABI-11.
- **Where:**
  - `crates/termite-ffi/include/termite.h:197-221`: `termite_submit`,
    `termite_inject`, `termite_poll`, `termite_snapshot`.
  - `crates/termite/src/choice.rs:65,78` (`SelectValuePolicy::Legacy` and
    `RadioMode::Legacy`, the defaults). `docs/dashboard-protocol.md:1525-1537`
    documents `clearable` and `required` but not `value_policy: "legacy"`.
  - `crates/termite/src/document.rs:309` (`set_headless_input_modes`): no
    `docs/*.md` page mentions it, but
    `tests/fixtures/field-suggestion-menu.ndjson:3` replays it.
  - `crates/termite/src/document.rs:147,155,587-589,318`: the
    getter/setter naming exceptions and
    `poll_interaction_with_pointer_boundaries`.
- **Problem:** Two generations of most surfaces coexist with no label, so
  contributors extend the old paths and binding authors pick them by
  mistake: the Python `RadioSet` bug fixed in 6968e726 came from this. A
  permanent wire value named `legacy` does not say what it does. A
  fixture already freezes an undocumented operation. No naming rule
  exists for new operations.
- **Proposal:**
  - Add a "Legacy surface" section to stability.md, and
    `/* Legacy (ABI 1.0): prefer … */` comments on the four C functions.
    Legacy items stay supported and fixture-tested but never gain fields,
    kinds or values. The list:
    - `submit` JSON;
    - `input`/`poll` → `inject_interaction`/`poll_interaction` (add
      `pointer_boundaries: true`);
    - `chart` → `presentation`;
    - `theme` → `register_theme`/`switch_theme`;
    - one recommended log-write operation;
    - `termite_snapshot` → `snapshot_text`/attributed.
  - Add descriptive aliases for the `legacy` defaults: `radio_mode:
    "commit_on_move"` and `value_policy: "sticky"`, keeping `legacy` as a
    documented serde alias. Document the defaults. Decide whether
    `widget_state` reports them (decision 15).
  - Document `set_headless_input_modes` in `docs/workspace-protocol.md:15`,
    or fold it into `configure_input_modes`.
  - Extend `tests/verify_docs.py` to fail on any `Request` variant that no
    doc names.
  - Add a "Naming" paragraph to `docs/dashboard-protocol.md`:
    - `x` reads;
    - `set_x` writes;
    - `x_state` is per-key state;
    - `poll_x` drains a queue;
    - options are fields, not new operations.

    List the four existing exceptions (`color_policy`, `text_width`,
    `theme`, `color_depth`) as frozen.
- **Cross-language:** Mark the wrappers of `submit`, `inject` and `poll`
  as legacy in each binding. The high-level layers (`termite_tui.app`, Go
  `tui`/`ui`) use only the replacements.

#### API-23 Test pilots disagree on units, key syntax and names

- **Severity / kind:** should-fix / breaking. **Sources:** PY-03, GO-8.
- **Where:**
  - Python:
    - `bindings/python/termite_tui/testing.py:463` (`press(key, *, shift, control, alt)`)
      and `:548` (`advance(millis: int)`);
    - `app/_pilot.py:60,142` (`press(*keys)`, `advance(seconds)`);
    - `app/_app.py:1887,1927` (`AppPilot`, with no `hover`, `exit` or
      click offset) and `:871` (the docstring says `advance(ms)`);
    - `__init__.py:432` (`accessibility_tree` defaults to `bounds=True`,
      the pilots to `False`).
  - Go: `bindings/go/tui/tuitest/pilot.go:27`,
    `bindings/go/tui/tuitest/app.go:23` and
    `bindings/go/tui/ui/pilot.go:17` (three pilots);
    `bindings/go/tui/options.go:54-70` versus
    `bindings/go/tui/ui/app.go:150-160` (`WithHeadless()` plus
    `WithSize(uint16)` versus `WithHeadless(int, int)`).
- **Problem:**
  - `advance(500)` means 500 ms on one Python pilot and 500 s on the other
    two.
  - Two unrelated Python classes are named `Pilot`.
  - Go has three pilots and `AssertSnapshot` in three packages.
  - Sizes have different types in `tui` and `ui`.
- **Proposal:**
  - **Python:**
    - `testing.Pilot.advance(seconds: float)`, with `millis=` deprecated;
    - `press(*keys)` with Textual key names, and the flag keywords
      deprecated;
    - rename `testing.Pilot` to `SessionPilot`, with a deprecated alias;
    - give `AppPilot` the async pilot's method set;
    - one `bounds` default;
    - fix the docstring at `:871`.
  - **Go:**
    - `tui.WithSize(columns, rows int)`;
    - rename `tui.Node.IDValue` to `GetID`, or the setter to `WithID`;
    - move `ui.Pilot`/`StartHeadless` behind `tui/tuitest` with deprecated
      forwards (decision 23).
- **Cross-language:** The end state uses seconds or `time.Duration` and
  Textual key names everywhere.

#### API-24 Go type-safety: untyped kinds, mutable globals, panicking `Computed`

- **Severity / kind:** should-fix / breaking. **Sources:** GO-3, GO-4, GO-6.
- **Where:**
  - `bindings/go/session.go:21-41` (one untyped const block for node,
    input and event kinds) and `:295-302` (`Poll(timeoutMs uint32)`).
  - `bindings/go/tui/options.go:41-46` (`var DefaultTokens`, read on every
    open at `tui/app.go:152`).
  - `bindings/go/tui/accessibility.go:10` (`var Roles`, while validation
    uses a private copy).
  - `bindings/go/tui/ui/reactive.go:75-95` (`NewComputed` returns
    `*Reactive[T]`, whose `Set` panics).
- **Problem:**
  - `session.Inject(termite.Label, 0, 0)` compiles.
  - Any package can rewrite every app's palette, and a write racing
    `Open` is a data race.
  - A compile-time error becomes a runtime panic.

  None of this can change after 1.0.
- **Proposal:**
  - Add `type NodeKind`, `InputKind` and `EventKind uint32`, each with
    `String()`.
  - `Poll(timeout time.Duration)`.
  - Replace the globals with `func DefaultTokens() map[string]uint32` and
    `func Roles() []string`, which return copies.
  - `NewComputed` returns `*Computed[T]` with `Get` and `Watch`, plus a
    `ReadOnly[T]` interface.
- **Cross-language:** Matches the C++ scoped enums.

#### API-25 C++ and Lua API shape: implicit `bool` constructor, throwing move, 0-based `parent`

- **Severity / kind:** should-fix / breaking. **Sources:** CPP-LUA-02, CPP-LUA-05, CPP-LUA-10, CPP-LUA-11.
- **Where:**
  - `bindings/cpp/termite.hpp:58` (non-`explicit`
    `Session(bool, uint16_t = 0, uint16_t = 0)`) and `:73-79`
    (`operator=(Session&&)` calls a throwing `close()` and is not
    `noexcept`).
  - `bindings/lua/termite.c:23-33` (`open` requires columns and rows) and
    `:77` (`parent` passed through 0-based).
  - `examples/lua/counter.lua:9-13`.
- **Problem:**
  - `termite::Session s = true;` compiles and opens a terminal.
  - The move assignment weakens standard-library guarantees, and adding
    `noexcept` later can be observed through type traits.
  - In a 1-based Lua array, `parent = 0` means the first element. Every
    Lua user will get this wrong once.
- **Proposal:**
  - **C++:** mark the constructor `explicit`, add `Session::live()` and
    `Session::headless(columns, rows)`, and deprecate the `bool`
    constructor. Make the move assignment `noexcept` with the destructor's
    semantics.
  - **Lua:** make `parent` 1-based (decision 26), and use
    `luaL_optinteger` for columns and rows.
  - **Go:** add `OpenHeadless(cols, rows)` and `OpenLive()` as aliases.
- **Cross-language:** Python avoids the boolean trap with a keyword
  argument.

#### API-26 Python low-level module: discovery, a public call helper, the `Input` name clash, library reloads

- **Severity / kind:** should-fix / breaking. **Sources:** PY-06, PY-10.
- **Where:** `bindings/python/termite_tui/__init__.py`:
  - `:102` (`class Input`, which clashes with `termite_tui.widgets.Input`);
  - `:210-225` (`_load` creates a new `CDLL` on every call);
  - `:269-273`;
  - `:400-409` (`capabilities` and `abi_version` exist only on an open
    `Session`);
  - `:423` (`_request`, which is private, but `testing.py:89-99` and
    `app/_driver.py:97` re-implement it).
- **Problem:** Unlike Go, Python cannot check features before opening a
  session. There is no public way to send an operation, so the package's
  own modules copy the JSON call. Star imports collide on `Input`, and
  there is no `__version__`.
- **Proposal:**
  - Add module-level `abi_version()` and `capabilities()`, and cache
    `_load`.
  - Add a public `Session.call(op, **fields)` and route the internal
    callers through it.
  - Rename the enum to `InputKind`, keeping `Input` as a deprecated alias.
  - Add `__version__`, and optionally `Session.features()`.
- **Cross-language:** Matches Go's package-level discovery.

#### API-27 Binding coverage gaps and no minimum-ABI check

- **Severity / kind:** should-fix / additive. **Sources:** CPP-LUA-04, CPP-LUA-06, GO-9, PY-07.
- **Where:**
  - `bindings/cpp/termite.hpp:113-125` (no `snapshot_attributed`, no
    `event_loop_features`, no `handle()`).
  - `bindings/lua/termite.c:262-388` (only `CAP_*` constants; the
    examples use magic numbers at `examples/lua/counter.lua:8-33`).
  - `bindings/go/session.go:200-203` and
    `bindings/go/tui/app.go:96-135` (only the major is checked).
  - Python `widgets/_data.py:202-266` and `widgets/_containers.py:30-45`
    (no scroll API). The repository's tests use `widget._key` and `_call`
    (`tests/python/test_app_reactive.py:109`).
- **Problem:**
  - No binding wraps `termite_snapshot_attributed`.
  - Lua callers cannot name kinds, statuses or loop bits.
  - The Go `tui`/`ui` layers need up to ABI 1.148, yet an older system
    library fails mid-run with `Termite error 1`.
  - The documented test escape hatch in Python is a private attribute.
- **Proposal:**
  - Wrap `snapshot_attributed` in C++, Lua, Python and Go.
  - Add C++ `event_loop_features()` and `handle()`.
  - Generate the Lua constants (kinds, inputs, events, loop bits, statuses)
    from a table, and check them in preflight.
  - Add `tui.MinABIMinor` and make `Open` fail fast with a typed
    `ABIMismatchError`.
  - **Python:**
    - `Log.scroll_end`, `scroll_home` and `scroll_to`;
    - a Widget `scroll_*` family;
    - `DataTable.move_cursor` and `sort`;
    - a read-only `Widget.runtime_key`.

    Switch the tests and benchmarks off private attributes. Do the same in
    Go (`ui.Log`).
  - Add a preflight check that lists the `termite.h` exports each binding
    lacks, against an allowlist.
- **Cross-language:** All bindings.

#### API-28 Authoring helper names and semantics drift across C, C++ and Lua

- **Severity / kind:** should-fix / breaking. **Sources:** CPP-LUA-08.
- **Where:**
  - `bindings/cpp/termite_authoring.hpp:38` (`group(key, bool vertical, std::span<const std::string>)`)
    and `:126` (an empty string is omitted).
  - `bindings/c/termite_authoring.h:101,197-211`.
  - `bindings/lua/termite_authoring.lua:25-31,82-91` (`row`/`column`;
    `""` and key 0 are emitted).
- **Problem:** C and C++ use `group(bool)`, while Lua, Python and Go use
  `row`/`column`. The same input yields different documents in different
  languages. A `std::span` parameter cannot bind a braced list.
- **Proposal:**
  - Add C++ `row` and `column`, and C `termite_document_row` and
    `termite_document_column`. Deprecate `group`.
  - Adopt one rule: absent (`nullptr`, `nil`, `std::nullopt`) means
    derived, and an empty string is sent. Use `std::optional` in C++, and
    make Lua skip key 0.
  - Add `initializer_list` overloads.
- **Cross-language:** Verify the Python and Go helpers against the same
  rule.

#### API-29 Toolchain floors and package names are undecided

- **Severity / kind:** should-fix / decision. **Sources:** PY-09, GO-10, GO-11, CPP-LUA-09, R11.
- **Where:**
  - Python: `bindings/python/pyproject.toml:16` (`>=3.9`) and `:19`
    (`Alpha`).
  - Go: `bindings/go/go.mod:3` (`go 1.22`), while CI uses `1.24.x`
    (`.github/workflows/foundation.yml:35,64,320,491`).
  - Lua: `packaging/luarocks/termite-scm-1.rockspec:14` (`package = "termite"`)
    and `:32` (`lua >= 5.4, < 5.5`).
  - The `[lib] name` in `crates/termite/Cargo.toml`.
  - `bindings/go/pkgconfig.go:1-12` (the `termite_pkgconfig` tag).
- **Problem:**
  - Python 3.9 has been past end of life since October 2025, and 3.14 is
    untested.
  - Go 1.22 is promised but never built.
  - The rock's generic name invites a collision, and Lua 5.5 is excluded.
  - Each of these is effectively permanent at 1.0.
- **Proposal:**
  - **Python:** drop 3.9 in 0.7 and test 3.10 to 3.14. Add per-version
    classifiers, with Beta at the RC and Production/Stable at 1.0.
  - **Go:** raise `go` to 1.24, and add a version rule under "### Go".
  - **Lua:** publish the rock as `termite-tui` and widen to `< 5.6` with a
    Lua 5.5 CI job.
  - **Record in stability.md:**
    - the `termite-tui`/`termite` naming split;
    - `termite-render`'s empty default features;
    - the `tokio` feature is a no-op on `wasm32`;
    - `termite_pkgconfig` is a stable build tag;
    - the Lua and C++ minimums.
  - **Go without cgo:** add `bindings/go/nocgo.go` (`//go:build !cgo`),
    which fails with a message that names the fix.
- **Cross-language:** One version-floor rule for all languages.

#### API-30 Intentional Textual differences are undocumented

- **Severity / kind:** should-fix / docs. **Sources:** PY-08.
- **Where:**
  - `bindings/python/termite_tui/widgets/_containers.py:38-41`
    (`ScrollView` is an alias of `VerticalScroll`).
  - `widgets/_controls.py:325,411-431`.
  - `app/_widget.py:512-517` (`query` returns a list).
  - `app/_reactive.py:71-74`.
  - `app/_pilot.py:130`.
  - `docs/python-apps.md` has no differences section.
- **Problem:** Porters from Textual will run into each difference one at a
  time. `ScrollView` reuses a Textual name for a different concept.
- **Proposal:**
  - Add a "Differences from Textual" table to `docs/python-apps.md`.
  - Deprecate `ScrollView` in Python and Go (decision 20).
  - Add a `resize_terminal` alias.
  - Document that `query()` returns a `list`, which a future `DOMQuery`
    would subclass.
- **Cross-language:** Go `ui` mirrors the names.

### Nice-to-have

#### API-31 Identifiers are bare `u64` aliases

- **Severity / kind:** nice-to-have / decision. **Sources:** RUST-13.
- **Where:** `crates/termite/src/view.rs:17,19` (`Key`, `ActionId`),
  `crates/termite/src/scheduler.rs:12` (`TaskId`) and
  `crates/termite/src/motion.rs:11` (`TransitionId`).
- **Problem:** Swapped arguments compile. Moving to newtypes after 1.0
  breaks every caller.
- **Proposal:** Decision 2. Recommended: keep `Key` and `ActionId` as
  aliases, documented as mirroring the C ABI. Make `TaskId` and
  `TransitionId` opaque newtypes, since callers never construct them.
- **Cross-language:** None.

#### API-32 Header documentation and the release-to-ABI table

- **Severity / kind:** nice-to-have / docs. **Sources:** ABI-10, ABI-12.
- **Where:**
  - `crates/termite-ffi/include/termite.h:168-172`: the `termite_runtime`
    comment sits on `termite_capabilities`.
  - `crates/termite-ffi/src/wire.rs:34` versus `:131-133`: `bold` is
    documented as "nonzero", but values above 1 are rejected.
  - `crates/termite-ffi/src/lib.rs:79-88` (an implicit close at thread
    exit) and `:381` (the waker id equals the handle).
  - `docs/stability.md:135-182`.
- **Problem:** The generated C reference shows wrong or missing contracts.
  Readers cannot see which package release carries which ABI minor.
- **Proposal:** Fix the six header items listed in ABI-10. Add a table
  mapping each release to its ABI minor (0.1.0 = 1.126, 0.4.0 = 1.136,
  0.5.0 = 1.147, …), checked by `tests/verify_docs.py`. State that 1.0
  continues ABI 1.N and that ABI 2 is not planned for 1.x. Add
  `TERMITE_ABI_MAJOR` and `TERMITE_ABI_MINOR` macros (decision 29).
- **Cross-language:** Binding doc comments link to the table.

#### API-33 Redundant `termite-render` text helpers

- **Severity / kind:** nice-to-have / deprecate. **Sources:** R10.
- **Where:**
  - `crates/termite-render/src/rich_text.rs:895`: `rendered_graphemes`
    uses `WidthProfile::DEFAULT`, ignoring the active profile.
  - `rich_text.rs:899` (`display_symbol` is exported at two paths).
  - `crates/termite-render/src/text.rs` takes `WidthProfile` both by
    reference and by value.
- **Problem:** Measurements disagree with painting under a non-default
  profile, and the text API is inconsistent.
- **Proposal:** Deprecate the root `rendered_graphemes` and the root
  re-export of `display_symbol` in 0.6, and take `WidthProfile` by value
  everywhere.
- **Cross-language:** None.

## Freeze-ready as is

These parts were checked and can be frozen without change, once the
blockers that touch them are done:

- **Rust:**
  - `widget_api::CustomWidget` (two required methods and a
    `CONTRACT_VERSION`), once API-02 lands;
  - `Measure`, `WidgetInput`, `Accessibility`, `SessionEvent` and
    `ImmediateEvent`;
  - the opacity of `Node`, `Session` and `render::Frame`, and the `!Send`
    marker on `Session`;
  - the immediate-mode `Layout`, `Constraint`, `Buffer`, `Block`,
    `Paragraph`, `List` and `Tabs`;
  - `testing::Snapshots` and `Pilot`;
  - the Cargo feature names, which are additive with no `cfg` on variants
    or fields;
  - `Rect`, `Size`, `Cursor` and `Margin`.
- **`termite-render` and packaging:**
  - the MSRV (1.88 in `Cargo.toml` and CI);
  - `no_std` with an opt-in `std`;
  - the docs.rs metadata;
  - the publish set;
  - the re-export strategy;
  - the `WidthProfile` design;
  - `LineBreaks`;
  - `termite-web`, which is internal and unpublished.
- **C ABI:**
  - the handle model (`u64`, 0 invalid, never reused, owner thread);
  - the two-pass output contract;
  - `catch_unwind` on every export;
  - the event loop from ABI 1.136;
  - status code values 0 to 11;
  - mask bits 0 to 62;
  - transport options v1 (strict, rejects v2);
  - TMAS v1 and snapshot text v1;
  - `termite_register_syntax_grammar`;
  - the 1 MiB request limit and the 65,536-message post queue;
  - the shape of `feature_capabilities`;
  - the struct-variant requests, which are already strict.
- **Python:**
  - reactive and `var`;
  - `Message` and `@on`;
  - `@work` and `Worker`;
  - the `App` lifecycle and screens;
  - timers with Textual resume semantics;
  - the widget DOM API;
  - the session core calls and `Waker`;
  - `capture_output`;
  - the snapshot helpers;
  - the authoring node helpers;
  - `py.typed`, clean under `mypy --strict`;
  - the Textual-aligned widget messages.
- **Go:**
  - `Waker`, `Posted`, `PollPosted`, `WaitHandle`, `NextDeadline` and the
    `Loop*` bits;
  - `OutputWriter`;
  - the `Capability*` bits;
  - the `Session` owner-thread model, once API-17 and API-24 land;
  - `termitetest` (minus `UpdateMode`);
  - the sealed `ui` interfaces;
  - `On[M]`, workers, screens, `ui.Run` with `RunOption`, `Composer` and
    the hook interfaces, and timers;
  - the sealed `tui.Event` and its error variables;
  - `tuitest.RunTest` and `AppPilot`;
  - the `termite-install` flags and output.
- **C++, C and Lua:**
  - `Waker`;
  - the `Session` core methods and `close()` semantics;
  - `Error::status`;
  - the `termite::` and `termite::authoring::` namespaces;
  - the header-only model;
  - the `TermiteDocument` measure, write and finish contract;
  - `OutputBuffer`;
  - the Lua session object (`<close>`, `__gc`, snake_case names);
  - the rockspec build structure.

## Proposed scope of the 1.0 freeze

From 1.0.0, the items below are covered by the stability policy. Each line
is written into `docs/stability.md` before the release candidate.

- **Rust (`termite-tui`, `termite-render`).** The frozen surface is every
  public item reachable from the crate roots on docs.rs with all features,
  except:
  - items marked `#[doc(hidden)]`;
  - the `devtools` inspector records, which are declared unstable;
  - anything documented as unstable.

  Growth-prone types are `#[non_exhaustive]` (API-01, API-02). Trait impls
  and auto traits (`Send`, `Sync`, `Unpin`) are part of the surface, and
  the `cargo public-api` snapshot records them. The public dependencies
  are listed (API-10). `termite-tui` pins `termite-render` exactly. The
  MSRV rules are unchanged.
- **Python.** The names in `__all__` of `termite_tui`, `app`, `widgets`,
  `testing`, `authoring` and `capture`, with their type hints, are frozen.
  So are the exception classes and their bases. Not covered:
  - message text;
  - the shape of `Dict[str, Any]` replies, which follows the protocol
    rules;
  - names with an underscore.
- **Go.** The exported identifiers of `termite`, `termitetest`, `tui`,
  `tui/ui` and `tui/tuitest` are frozen, along with the `termite-install`
  flags and output and the `termite_pkgconfig` tag. `internal/` is not
  covered. The module major follows the model chosen in decision 21.
- **C ABI.** Frozen:
  1. the 20 exported functions, their signatures and the cdecl
     convention;
  2. the layouts of `TermiteNode`, `TermiteStyle` and `TermiteEvent`,
     pinned by static assertions;
  3. status codes 0 to 11, with the rule that a function never returns a
     code newer than itself;
  4. mask bits 0 to 62, with bit 63 reserved at zero and no new bits;
  5. the `TERMITE_LOOP_*` bits;
  6. the handle, waker, thread-ownership and reply-lifetime rules;
  7. the legacy snapshot, TMAS v1, snapshot text v1 and transport options
     v1 formats;
  8. the `feature_capabilities` names with their first minor.
- **Scene protocol.** Frozen:
  - every operation name, request field, enum value and reply key that
    exists at the RC;
  - unknown request keys are rejected everywhere (API-05);
  - replies may gain keys in later minors, and clients ignore keys they do
    not know (decision 14);
  - whether a key is omitted or `null` stays as it is.

  Error message text and key order are not frozen.
- **C++ headers.** `termite.hpp` and `termite_authoring.hpp` are frozen at
  the source level, with the C++ minimum chosen in decision 25. There is
  no ABI promise for inline code.
- **C authoring header.** The `Termite*` and `termite_document_*` names
  are reserved. Structs grow only at the end.
- **Lua.** Frozen: the `termite` functions, the constants, the error table
  shape (API-17), the `parent` indexing (decision 26) and the
  `termite_authoring` functions. A new function may appear without an ABI
  minor when it wraps an existing export.

## Deprecation plan

The stability policy requires one minor release of deprecation before
removal. Removal happens only where breaking changes are allowed: a `0.x`
minor, or the 1.0.0 major itself. `main` is 0.6.0 and unreleased.

| Release | What lands |
| --- | --- |
| **0.6** | **Breaking changes are made directly**, listed under "Changed": API-01, API-02 (`termite-tui` input types), API-03, API-04, API-07 (Go and Rust parts), API-16, API-17 (wrong codes, Lua error tables), API-24, API-25 (`explicit`, `noexcept`), API-08 (Go option types). **Deprecations start:** the Session telescopes (API-12), the event names (API-13), the duplicate types (API-14), the builder names (API-15), `SyntaxLanguage` (API-10), the Python driver exports (API-07), `testing.Pilot` and its `millis`/flag keywords (API-23), `Input` (API-26), C++ `group` and the `bool` constructor (API-25, API-28), `ScrollView` (API-30) and the text helpers (API-33). |
| **0.7** | **Removal of every 0.6 deprecation.** Remaining breaking changes: API-05 (protocol strictness, after the bindings are fixed), the rest of API-02 (`termite-render` structs and `Cell`), API-18, API-20, API-22 (the `legacy` aliases), the Lua `parent` change and Python 3.9 dropped. Any deprecation added in 0.7 may be removed in 1.0.0-rc.1, because 0.7 to 1.0.0 is a breaking boundary. Otherwise it stays deprecated through 1.x. |
| **1.0.0-rc.1** | **No new API.** The drift baselines (API-19) are committed from this tag. |
| **1.0.0** | **Identical API to the last RC.** Items still deprecated stay until 2.0, with a compiler or runtime warning. |

The C ABI and protocol deprecations (API-22) are labels only. Under ABI 1
they keep working forever.

## Decisions for the maintainer

The tasks refer to these as D-1 to D-30.

**Answers (2026-12-10).** The maintainer accepted the recommendation for
every decision, D-1 to D-30. Where a recommendation depends on a condition:

- D-22: no vanity domain has been named, so option (b) applies:
  `github.com/vanedaltro/termite/bindings/go` is the permanent import path,
  unless a domain is chosen before the release candidate.
- D-8: the opaque `Cell` and non-exhaustive `Style` land in 0.7; the full
  style merge only if there is capacity, as recommended.

1. **Does the basic `Input`/`Event`/`Session::poll`/`inject(Input)` model
   survive 1.0?** (API-13)
   - Options:
     - (a) deprecate it in favour of `InteractionInput` plus
       `SessionEvent`;
     - (b) move it under `termite::basic`;
     - (c) keep it at the root.
   - **Recommendation:** (a). The C `termite_poll` stays as a legacy label.
2. **Are `Key`, `ActionId`, `TaskId` and `TransitionId` kept as `u64`
   aliases or made newtypes?** (API-31)
   - Options:
     - (a) aliases forever;
     - (b) newtypes with `From<u64>`;
     - (c) a mix.
   - **Recommendation:** (c). Keep `Key` and `ActionId` as aliases and make
     `TaskId` and `TransitionId` opaque.
3. **Flat crate root, or widget families under modules?** (API-07)
   - Options:
     - (a) a flat root with one canonical path per item;
     - (b) a core root plus `charts`, `fields`, `table` and other modules.
   - **Recommendation:** (a), with `devtools` reachable only through its
     module.
4. **Worker result shape.** (API-12)
   - Options:
     - (a) document `Result<u64, String>` as the status design;
     - (b) add a generic `spawn_task<T>`.
   - **Recommendation:** (a) for 1.0. A generic API can be added later
     without breaking anything.
5. **Are serde impls a Rust contract?** (API-20)
   - Options:
     - (a) a separate Rust JSON contract;
     - (b) governed by the protocol's additive rules;
     - (c) remove them from `termite-render`.
   - **Recommendation:** (b), plus an optional `serde` feature on
     `termite-render`.
6. **`Theme` parameter.** (API-18)
   - Options:
     - (a) an opaque `Theme`, kept as the constructor parameter;
     - (b) move the theme into `SessionOptions`.
   - **Recommendation:** (a).
7. **`Color` names.** (API-02, API-18)
   - Options:
     - (a) all 16 ANSI names plus `#[non_exhaustive]`;
     - (b) drop `White` and `Cyan` for consts.
   - **Recommendation:** (a).
8. **Scope of the style-model consolidation.** (API-18)
   - Options:
     - (a) the full merge (`Style` with attributes, one `TextStyle`);
     - (b) only an opaque `Cell` and a non-exhaustive `Style`.
   - **Recommendation:** (b) in 0.7, and (a) only if capacity allows.
9. **Does `termite-render` release in lockstep, with an exact pin?**
   (API-04)
   - **Recommendation:** yes.
10. **Are the `syntax` and `devtools` features stable at 1.0?** (API-07,
    API-10)
    - Options:
      - (a) both stable;
      - (b) `devtools` records unstable, `syntax` stable once it takes
        only `LanguageFn`;
      - (c) both unstable.
    - **Recommendation:** (b).
11. **Feature discovery.** (API-21)
    - Options:
      - (A) backfill the names for ABI 1.64 to 1.140;
      - (B) make the ABI minor authoritative and correct the policy text.
    - **Recommendation:** (A).
12. **Is protocol strictness a listed breaking change in 0.7?** (API-05)
    - Options:
      - (a) yes;
      - (b) document the leniency and freeze it.
    - **Recommendation:** (a). Option (b) contradicts the policy as
      written.
13. **Is the ABI 1.0 basic view (`termite_submit`, `inject`, `poll`,
    `snapshot`) deprecated or labeled legacy?** (API-22)
    - **Recommendation:** labeled legacy-frozen, not deprecated. It works
      for the life of ABI 1.
14. **Reply keys.**
    - Options:
      - (a) freeze replies at the key level, so a new key is breaking;
      - (b) replies may gain keys in later minors, and clients ignore
        unknown keys.
    - **Recommendation:** (b). The omitted-or-`null` choice of existing
      keys stays frozen.
15. **Should `widget_state` report `radio_mode` and `value_policy` for
    default controls?** (API-22)
    - **Recommendation:** yes, before the RC, because changing it later
      alters replies.
16. **The browser inspector envelope.**
    - **Recommendation:** the `{"ok"}`/`{"error"}` envelope stays internal
      to `termite-web`. The browser transport's version 1 message protocol
      stays frozen as the policy already says.
17. **Python `testing`, `authoring` and `capture`.** (API-06)
    - Options:
      - (a) full promise;
      - (b) provisional for 1.x.
    - **Recommendation:** (a). They are documented and small.
18. **Is the synchronous `AppPilot`, `App.headless` and `App.run_sync`
    path kept?** (API-23)
    - **Recommendation:** keep it, with the same method set as the async
      `Pilot`.
19. **Python `str` enumerations.** (API-08)
    - Options:
      - (A) `Literal` aliases;
      - (B) relax the policy;
      - both.
    - **Recommendation:** both. Use (A) for severity, variant and update
      mode, and (B) as the catch-all.
20. **Is `ScrollView` deprecated in Python and Go?** (API-30)
    - **Recommendation:** yes, in the same minor in both.
21. **Go module major.** (API-09)
    - Options:
      - (a) follows the C ABI major (stays v1);
      - (b) strict lockstep with the crates.
    - **Recommendation:** (a).
22. **Go vanity import path before v1.**
    - Options:
      - (a) a vanity path on a domain you control;
      - (b) keep `github.com/vanedaltro/termite/bindings/go` for good.
    - **Recommendation:** (a) if a domain is available before the RC,
      otherwise (b), recorded as permanent.
23. **Go `ui.Pilot` and `StartHeadless`.** (API-23)
    - Options:
      - (a) move them to `tui/tuitest`;
      - (b) document them as stable in `ui`.
    - **Recommendation:** (a), with deprecated forwards.
24. **Are both Go `tui` and `ui` covered by 1.0?**
    - **Recommendation:** yes. `tui` is the scene layer and `ui` is the
      application layer, as in Python.
25. **C++ minimum standard.**
    - Options:
      - (a) C++20, documented;
      - (b) C++17, by replacing `std::span`.
    - **Recommendation:** (a). Raise it only in a minor release, announced
      one cycle ahead.
26. **Lua `parent` field.** (API-25)
    - Options:
      - (A) 1-based;
      - (B) keep it 0-based and document it.
    - **Recommendation:** (A).
27. **LuaRocks name.** (API-29)
    - **Recommendation:** rename to `termite-tui` before the first 1.0
      upload, and support Lua 5.4 and 5.5.
28. **Accessibility override strings.** (API-28)
    - **Recommendation:** absent means derived, and an empty string is
      sent. Apply this in all five helper layers.
29. **`termite_snapshot_attributed` and the ABI version macros.** (API-27,
    API-32)
    - **Recommendation:** wrap `termite_snapshot_attributed` in every
      binding, and add the `TERMITE_ABI_MAJOR` and `TERMITE_ABI_MINOR`
      macros.
30. **Python 3.9.** (API-29)
    - **Recommendation:** drop it in 0.7, so that 1.0 starts at Python
      3.10.
    - **Answer (revised 2026-12-10):** Python 3.10 also reached its end of
      life in October 2026, and 3.15 is out, so 0.7 raises the floor to
      **Python 3.11** and CI tests 3.11 to 3.15. 0.6 keeps 3.9 and 3.10
      working, warns about them on import, and adds 3.14 and 3.15 to CI.

## Post-1.0 additive backlog

These items are additive, so they can land in any 1.x minor:

- CPP-LUA-12: request builders for key input, `poll_interaction` and
  `poll_posted` in the C, C++ and Lua authoring layers, and C++
  `Session::poll_posted()`;
- a generic Go `RunFor[T]`;
- `Session.features()` helpers;
- a `DOMQuery` type that subclasses `list`.
