# Stability and support policy

This page says what Termite promises about compatibility: how versions are
numbered, what counts as a breaking change in each language layer, how the C
ABI and the scene protocol evolve, which Rust toolchains and platforms are
supported, how features are deprecated and how releases are made.

From 1.0.0 the rules below are a long-term commitment:
[The 1.0 freeze](#the-10-freeze) lists the surface it covers and
[Checking the API](#checking-the-api) the CI checks that hold it in place.
Earlier releases followed the same rules, with the exception for minor
versions described in [Versions before 1.0](#versions-before-10);
[Toward 1.0](#toward-10) records the release candidate process.

## What is versioned

| Component | Where it is published | Version |
| --- | --- | --- |
| `termite-tui` (the runtime crate, imported as `termite`) | crates.io | Package version |
| `termite-render` (the `no_std` alloc-only renderer) | crates.io | Package version, same as `termite-tui` |
| `termite-tui` Python package (`termite_tui` and its `app`, `widgets`, `testing`, `authoring` and `capture` modules) | PyPI | Package version, same as the crates |
| Go module `github.com/vanedaltro/termite/bindings/go` (`termite`, `termitetest`, `tui`, `tui/ui`, `tui/tuitest`, `cmd/termite-install`) | Source tree, resolved by `go get` | Module tag `bindings/go/vX.Y.Z`, same as the crates (see [Go](#go) for the major version) |
| C library and `termite.h` (`libtermite_ffi`) | Release archives, Homebrew formula, vcpkg port | Package version and a separate ABI version |
| C authoring header `termite_authoring.h` | Release archives, Homebrew formula, vcpkg port | Package version; header-only (see [Header-only C and C++](#header-only-c-and-c)) |
| C++ headers `termite.hpp` and `termite_authoring.hpp` | Release archives, Homebrew formula, vcpkg port | Package version; source compatibility only |
| Lua module `termite` and `termite_authoring.lua` | Source tree and the `termite-tui` LuaRocks rockspec on each release | Package version and the ABI version |
| JSON scene protocol | Part of the runtime | ABI minor version |

The published crates and the Python package share one version number, and
the release workflow refuses a tag that does not match it
(`just version-check`). `termite-render` and `termite-tui` release in
lockstep, and `termite-tui` pins `termite-render` exactly
(`version = "=X.Y.Z"`), so a `cargo update` never pairs one release of
`termite-tui` with another release of `termite-render`;
`just version-check` fails when the pin differs from the version.
The C ABI has its own version, reported by `termite_abi_version`, because
the binary interface changes much less often than the packages. `termite-tui-ffi`, `termite-web`, `termite-bench` and
`termite-ratatui-compat` are not published to crates.io and carry no
compatibility promise of their own.

## Semantic versioning

Every published package follows [Semantic Versioning 2.0](https://semver.org/):

- A **patch** release (`0.4.0` to `0.4.1`) contains bug fixes, security
  fixes and dependency updates only. It never removes or changes public API,
  never raises the minimum Rust version and never changes the output of an
  existing document except to fix a documented bug.
- A **minor** release (`1.2` to `1.3`) adds features in a backward-compatible
  way. It may deprecate API, raise the minimum supported Rust version
  under the [MSRV policy](#minimum-supported-rust-version) and drop a
  platform under the [platform policy](#supported-platforms).
- A **major** release (`1.x` to `2.0`) may remove deprecated API and make
  other breaking changes, listed in a "Breaking changes" section of the
  [changelog](../CHANGELOG.md) with migration notes.

### Versions before 1.0

Cargo and pip treat `0.x` minor versions as incompatible with each other, and
Termite used that room: a `0.x` minor release (`0.4` to `0.5`) could contain
breaking changes. Each one is listed in the changelog under "Changed" with
the code that has to change. Patch releases of a `0.x` line followed the full
patch rule above, so `termite-tui = "0.4"` never breaks on `cargo update`.

### Rust: what counts as breaking

The Rust crates follow the [Cargo SemVer
reference](https://doc.rust-lang.org/cargo/reference/semver.html). In
practice, these are breaking changes:

- removing, renaming or moving a public item, or making it less visible;
- changing a public function's signature, including its generic bounds;
- adding a public field to a struct that can be built with a struct
  literal, or making a field private;
- adding a variant to an enum that callers can match exhaustively;
- adding a trait method without a default, or tightening a trait's bounds;
- removing a Cargo feature, or removing something from the default
  features;
- changing what an existing document, widget or stylesheet renders, except
  to fix a bug. Existing replay fixtures must replay with identical
  replies (see [CONTRIBUTING.md](../CONTRIBUTING.md#conventions)).

These are not breaking: adding new items, functions, methods with defaults,
Cargo features and trait implementations; adding a field to a
`#[non_exhaustive]` struct or a variant to a `#[non_exhaustive]` enum; fixing
behavior that contradicts the documentation; and changes to items marked
`#[doc(hidden)]` or documented as unstable.

**The chart precedent.** In 0.3.0, `ChartAxis`, `ChartDataset` and
`ChartPresentation` gained public fields, so code that built them with
struct literals stopped compiling. That was allowed in a `0.x` minor
release and was recorded in the changelog, but after 1.0 the same change
would need a major release. To avoid it, the 1.0 API review applies this
rule to every public type that is likely to grow:

- option and configuration structs get `#[non_exhaustive]` and are built
  through `Default`, a constructor (`ChartAxis::new(...)`) or builder
  methods, never a struct literal;
- enums that may gain variants (events, errors, widget kinds, input
  modes) get `#[non_exhaustive]`, so callers keep a wildcard arm;
- fields that only exist for the implementation are private;
- public lists, such as `document::NAMED_FEATURES`, `BUILT_IN_THEMES` and
  `Backend::ALL`, are slices (`&[T]`), so their length is not part of the
  type.

0.6.0 applies the rule to `termite-tui`: its errors, events, kinds and
modes, its input types, its option, presentation and capability structs and
its public lists. Types that are closed by definition (`Rect`, `Size`,
`Cursor`, `KeyPhase`, `ComposePhase`, `EventResult` and `immediate::Margin`)
say so in their documentation and stay exhaustive.

0.7.0 applies it to `termite-render`. Its option and style structs
(`Style`, `TextStyle`, `TextAttributes`, `TextAttributeOverrides`,
`TextFlow`, `RichText`, `Progress`, `BigText`, `ImageLayout`, `Bidi`) are
`#[non_exhaustive]` and built from `new()`, `Default` or a `NONE` const and
the `with_*` setters; its growable enums (`Color`, `Underline`, `Blink`,
`ClusterClass`, `ImageCellMode`, `ProgressKind`, `BigTextFont`,
`SparklineSummary`, `TextTarget`, `TextOverflow`, `WallTimeError`,
`ClockFormatError`) are `#[non_exhaustive]`. `Cell` keeps its fields
private behind `Cell::new`, `symbol()`, `style()` and `width()`, and
`termite::Theme` is opaque (`Theme::new`, `Theme::built_in`, the accessors
and the `with_*` setters). `Color` names all sixteen ANSI palette entries
with the standard numbering: `Cyan` is entry 6 and `White` entry 7, and the
colors 0.6 called `Cyan` and `White` are `BrightCyan` (14) and
`BrightWhite` (15). Plain data stays exhaustive: `Rect`, `Size`,
`FitRect`, `ImageCell`, `SparklineSample` and `LineGaugeSegment`.

New public types should follow this rule from the start, even before 1.0.

### Rust: the shape of the 1.0 surface

These rules, settled in 0.6.0, say which Rust items 1.0 freezes and how:

- **One canonical path per item.** The crate root is flat: widgets,
  options and session types live at `termite::*`. Modules hold areas with
  their own vocabulary (`accessibility`, `contrast`, `document`,
  `immediate`, `testing`, `widget_api`, `text`, `bidi`, `browser`). An item
  reachable at two paths on purpose (such as `AccessibilityOptions`, also at
  `termite::accessibility`) is re-exported with `#[doc(no_inline)]`.
- **The inspector is unstable.** `termite::devtools` is reachable only
  through its module, and its records (`DevtoolsNode`, `DevtoolsEvent`,
  `ComputedStyle`, `FrameTiming` and the rest) change with the inspector, so
  they are not covered by the stability promise. Starting and stopping the
  inspector (`Session::start_devtools`, the `devtools_*` requests) is.
- **Grammar registration is stable.** The `syntax` feature takes a grammar
  as a `SyntaxLanguageFn`, the `tree-sitter-language` 0.1 shim, so the
  Tree-sitter version is not part of the API. `SyntaxLanguage`
  (`tree_sitter::Language`) was removed in 0.7.
- **Public dependencies.** These crates appear in public signatures, so a
  major release of one of them needs a Termite major release: `serde` 1 and
  `serde_json` 1; `tokio` 1 (feature `tokio`); `futures-core` 0.3 (feature
  `futures`); `tree-sitter-language` 0.1 (feature `syntax`). Regular
  expressions are wrapped (`PatternError`), so `regex` is not one of them.
- **Serde impls follow the protocol.** `Serialize` and `Deserialize` on
  `termite-tui` and `termite-render` types exist for the scene protocol.
  Their JSON shapes change only as the protocol's additive rules allow (new
  optional keys and values), and they are not a separate Rust JSON
  contract. `termite-render` derives them behind its `serde` feature, on by
  default and enabled by `termite-tui`, so `no_std` users can turn them off.
- **Identifiers.** `Key` and `ActionId` stay `u64` aliases because they
  mirror the C ABI and the protocol. `TaskId` is opaque: the session
  assigns it and `TaskId::get` reads its number. `TransitionId` is a
  newtype the application chooses, built with `TransitionId::new` or from a
  `u64`.
- **Worker results.** A worker returns `Result<u64, String>`: a status by
  design, the shape every binding and the C ABI share. Larger results stay
  on the application side and the value finds them. A generic task API may
  be added in a 1.x minor without breaking this one.
- **One event model.** `InteractionInput`, `Session::poll_interaction` and
  `SessionEvent` (`Session::next_event`) are the event model. The basic
  `Input`, `Session::inject` and `Session::poll` were removed in 0.7;
  `Event` stays as the outcome of a routed input
  (`RoutedInput::outcome`). The C `termite_inject` and `termite_poll` keep
  working for the life of ABI 1.
- **Errors.** `Error` and `DocumentError` print a short context message and
  expose the wrapped error through `source()`, so `anyhow` and `eyre`
  print each message once. Free-text payloads are opaque types with
  accessors (`Unsupported`, `SyntaxProblem`, `PatternError`); their text is
  for people and may change in any release.

### Python: what counts as breaking

The public Python API is the names in `__all__` of `termite_tui`,
`termite_tui.app`, `termite_tui.widgets`, `termite_tui.testing`,
`termite_tui.authoring` and `termite_tui.capture`, with their type hints,
and the exception classes with their bases. Names that start with an
underscore and modules not listed here are private. Message text and the
shape of `Dict[str, Any]` replies are not covered: replies follow the
protocol rules. The package is checked with `mypy --strict`, so its
annotations are part of the contract:

- removing or renaming a public class, function, method, attribute,
  message type or keyword argument, or reordering positional parameters,
  is breaking;
- narrowing a parameter type or widening a return type in a way that makes
  correct, type-checked code fail is breaking;
- adding a keyword argument with a default, a new message type, a new
  widget or a new method is not breaking.

A documented `str` parameter may be narrowed to a `Literal` of its
documented values in a minor release. The common ones are already
`Literal` aliases: `Severity`, `ButtonVariant`, `InputType`, `Orientation`,
`UpdateMode` and `ComposePhase`.

The Python package supports Python 3.11 and later (`requires-python` in
`bindings/python/pyproject.toml`, with one classifier per tested version).
Support for a Python version is dropped only in a minor release, after it
has reached its upstream end of life, and the changelog says so. Python 3.9
and 3.10 reached their end of life in October 2025 and October 2026, so 0.6
warned about them on import and 0.7 dropped both: pip refuses to install
0.7 on them. 1.0 starts at Python 3.11. CI tests 3.11, 3.13, 3.14 and the
newest release, 3.15.

0.7 removed the Python names deprecated in 0.6: `termite_tui.Input` (use
`InputKind`), `termite_tui.testing.Pilot` (use `SessionPilot`, whose
`advance` takes seconds), the `millis=` keyword of `SessionPilot.advance`,
the `shift`, `control` and `alt` keywords of `SessionPilot.press` (write
`"shift+tab"`), `termite_tui.widgets.ScrollView` (use `VerticalScroll`),
and the `termite_tui.app` driver exports (`EventDriver`, `TerminalDriver`,
`HeadlessDriver`, `ManualDriver`, `RuntimeSession`) and
`rewrite_type_selectors`, which no public API takes.

### Go

The Go module follows the same rules as the Rust crates, applied to the
exported identifiers of its packages: `termite`, `termitetest`, `tui` (the
scene layer), `tui/ui` (the application layer) and `tui/tuitest`, plus the
flags and output of `cmd/termite-install`. Packages under `internal/`
(`internal/parity`, `tui/internal/pilot`) are not covered. The
`termite_pkgconfig` build tag, which takes the cgo flags from the
`termite.pc` file of the release archives and packages, is part of the
contract too. A deprecated identifier carries a `// Deprecated:`
paragraph in its doc comment, which `go vet`, staticcheck and gopls report.

**Module path and major version.** The import path
`github.com/vanedaltro/termite/bindings/go` is permanent: once a v1 tag
exists, the Go proxy and checksum database keep it for good. The module's
major version follows the C ABI major, which is frozen at 1, not the
crates' major. A Termite 2.0 that leaves the Go API compatible keeps the Go
module at v1; the module moves to `/v2` only for a breaking change to the
Go API itself.

**Tags.** From 0.5.0 the release workflow pushes the module tag
`bindings/go/vX.Y.Z` with each release tag `vX.Y.Z`, so
`go get github.com/vanedaltro/termite/bindings/go@vX.Y.Z` resolves; the
[installation guide](install.md#go) also builds it from a source archive.
A release candidate pushes a prerelease tag the same way:
`vX.Y.Z-rc.N` pushes `bindings/go/vX.Y.Z-rc.N`, which `go get` only
selects when asked for by name.

**Toolchain.** The module needs Go 1.24 or later (the `go` line of
`bindings/go/go.mod`, which CI builds with). The Go floor rises only in a
minor release, to a Go release that upstream still supports, and the
changelog says so. The module needs cgo; a build with cgo disabled stops
with a compiler error that names the fix.

**ABI floor.** `tui.MinABIMinor` is the oldest ABI 1 minor the `tui` and
`ui` layers work with. `tui.Open` reports an older library as a
`*tui.ABIMismatchError`, which matches `termite.ErrUnsupported`. Raising
`MinABIMinor` is allowed in a minor release.

### Lua

The Lua module (`termite.c`, built as `termite`) is a thin binding of the C
ABI that wraps every export of `termite.h`. Its module functions are
`abi_version`, `capabilities`, `event_loop_features`, `open`,
`open_options` (`termite_open_with_options`) and the cross-thread `wake`
and `post`; every session function is a method: `close`, `submit`,
`inject`, `poll`, `draw`, `snapshot`, `snapshot_attributed`, `runtime`
(which returns the `termite_runtime_reply` text),
`register_syntax_grammar`, `waker`, `wake`, `post`, `wait_handle` and
`next_deadline`. `termite.open(headless[, columns, rows])` and
`session:inject(kind[, columns, rows])` default the size to 0 by 0.

The module also carries every constant of `termite.h` under its C name
without the `TERMITE_` prefix: the status codes (`termite.OK` to
`termite.QUEUE_FULL`), the node kinds and flags (`termite.COLUMN`,
`termite.STYLED`), the inputs (`termite.TAB`, `termite.RESIZE`), the
events (`termite.ACTION`, `termite.QUIT`), the `termite.LOOP_*` bits and
the `termite.CAP_*` bits. A failed call raises an error table
`{status = code, message = text}` whose `__tostring` returns the message,
such as `Termite error 3 (wrong thread)`; compare `status` with the
constants, because the message text is not part of the contract. When the
library explains the failure (ABI 1.150), the message adds the operation
and the detail, and the table has `op` and `detail` fields too. A
missing feature and an ABI major mismatch raise `termite.UNSUPPORTED`. A
bad argument (a wrong type or an out-of-range size) raises an ordinary Lua
error string. A session closes on `<close>` and on garbage collection.

In `session:submit`, a node's `parent` is the 1-based Lua index of its
parent node in the submitted array (D-26), so `parent = 1` names the first
node; leave it out for the root. Before 0.7 it was a 0-based index; since
0.7 a `parent` of 0 or a non-integer raises an ordinary Lua error string.

The pure-Lua `termite_authoring` module builds scene requests: `style`,
`label`, `row`, `column`, `table_row`, `submit`, `write_output`,
`output_printer`, `text_input`, `compose`, `accessible`, `button`,
`announce`, `accessibility_tree`, `accessibility_text`,
`accessibility_events`, `reduced_motion`, `screen_reader` and
`screen_reader_transcript`. Its local functions are not part of the
surface. In `accessible`, a `nil` field keeps the derived value, a string
is sent as it is (even when empty) and a key of 0 counts as absent, the
same rule as the C and C++ helpers (D-28).

The Lua module follows the C ABI rules below. A new Lua function appears
in a minor release, either with the ABI minor that adds its operation or
later, when it wraps an export that already exists. Removing or renaming a
function or a constant, or changing the shape of its errors, is breaking.
Lua 5.4 and 5.5 are supported (`lua >= 5.4, < 5.6` in the rockspec), and
CI builds and tests the module with both. The rock is published as
`termite-tui` from 0.6 (D-27); the modules it installs keep the names
`termite` and `termite_authoring`.

## Header-only C and C++

`termite_authoring.h`, `termite.hpp` and `termite_authoring.hpp` ship
next to `termite.h` but are compiled into the application, so they have
no binary interface of their own:

- **Reserved names.** The `Termite*` type names and the `termite_*`,
  `termite_document_*` and `TERMITE_*` identifiers belong to Termite, so
  `termite.h` never reuses a name the authoring header defines, and an
  application must not define them.
- **Authoring structs grow at the end.** A struct in `termite_authoring.h`,
  such as `TermiteAccessible`, may gain fields only after the existing
  ones. Zero-initialize it (`= {0}`) or use designated initializers, so a
  new field takes its zero default.
- **C++ compatibility is at the source level.** Code that compiles against
  one 1.x `termite.hpp` compiles against later ones. There is no ABI promise
  for inline code: rebuild the application when you update the headers.
  The `termite::` and `termite::authoring::` namespaces are covered;
  `detail` namespaces are not.
- **Language levels.** The C headers need C11 (and compile as C++17); the
  C++ headers need C++20 (D-25). Either minimum rises only in a minor
  release, announced one release ahead in the changelog.
- **The surface.** In `termite_authoring.h`: `TermiteDocument`,
  `TermiteTableCell`, `TermiteAccessible` and the `termite_document_*`
  functions; names that end in `_` are private. In `termite.hpp`:
  `termite::status_name`, `termite::Error` (with `status`), `termite::Waker`
  and `termite::Session`. In `termite_authoring.hpp`: the functions,
  `Accessible` and `OutputBuffer` in `termite::authoring`. The
  `tests/public-api/headers.txt` snapshot records all three headers.
- **Accessibility overrides (D-28).** An absent string keeps the derived
  value and a present one is sent as it is, even when empty: `NULL` in
  `TermiteAccessible`, `std::nullopt` in the `std::optional` fields of
  `termite::authoring::Accessible`, `nil` in Lua. A relationship key of 0
  counts as absent in all three.
- **Errors.** `termite::Error::status` holds the status code;
  `termite::status_name` names it. A missing feature and an ABI major
  mismatch are `TERMITE_UNSUPPORTED`. From ABI 1.150,
  `termite::Error::op` and `termite::Error::detail` carry the failed
  operation and the library's detail, which `what()` also shows. The
  `what()` and `detail` text is not part of the contract.

## The C ABI

`termite_abi_version()` returns the ABI version packed into 32 bits: the
major version in the high 16 bits and the minor version in the low 16
bits. The current library reports **ABI 1.150**. C++, Python, Go and Lua
expose the same value through `Session::abi_version()`,
`Session.abi_version`, `ABIVersion()` and `termite.abi_version()`.

**ABI major version 1 is frozen.** For as long as the major version is 1:

- no exported function is removed, renamed or given a different
  signature or calling convention;
- no status code, capability bit or constant changes its value or meaning;
- no public struct changes its layout;
- ownership rules stay the same: buffers returned by the library stay
  valid for the documented lifetime and are freed the documented way;
- a client built against ABI 1.0 keeps working with every later ABI 1
  library. CI checks this on Linux and macOS in the `consumers` job:
  `tests/verify-consumers.sh --installed` (also `just consumers`) builds
  the C, C++, Go, Lua and Python counter clients from the ABI 1.0 sources
  (commit `8a1fe877`, whose `termite.h` declares only the basic view) and
  runs them against the library built from the current tree. The same job
  compiles `tests/c/abi_layout.c` against that ABI 1.0 header and against
  the current one, and compares the library's exported symbols with
  `crates/termite-ffi/termite.symbols` (see
  [Checking the API](#checking-the-api)).

**What ABI 1 freezes.** The exported functions and their signatures (the
21 in `crates/termite-ffi/termite.symbols`); the layouts of
`TermiteNode`, `TermiteStyle` and `TermiteEvent`, which
`crates/termite-ffi/src/wire.rs`, `tests/c/abi_layout.c` and the Python
binding's tests assert; the status codes below; capability mask bits 0 to
62 with bit 63 reserved at zero; the `TERMITE_LOOP_*` bits; the handle,
waker, thread-ownership and reply-lifetime rules; the legacy snapshot,
attributed snapshot, snapshot text version 1 and transport options
version 1 formats; and each `feature_capabilities` name with its first
minor. The [protocol page](dashboard-protocol.md#what-abi-1-freezes) gives
the full list, including the scene protocol rules.

**Status codes.** Every function that can fail returns a `TermiteStatus`.
The values 0 to 11 keep their meaning for the life of ABI 1, and 12 to 255
are reserved:

| Code | Name | Meaning |
| --- | --- | --- |
| 0 | `TERMITE_OK` | Success. |
| 1 | `TERMITE_INVALID_ARGUMENT` | A null pointer, a value out of range, or a document request the library rejects (an unknown operation or field, a bad value). |
| 2 | `TERMITE_INVALID_HANDLE` | The handle or waker was never opened, or was closed. |
| 3 | `TERMITE_WRONG_THREAD` | The call ran on a thread that does not own the session. |
| 4 | `TERMITE_BUFFER_TOO_SMALL` | The output buffer is too small; `required` gives the size for the second call. |
| 5 | `TERMITE_INVALID_VIEW` | A submitted node tree or style is malformed. |
| 6 | `TERMITE_TERMINAL_ERROR` | The terminal or another I/O resource failed. |
| 7 | `TERMITE_PANIC` | The runtime panicked inside the call. The session is now close-only: every later call except `termite_close` returns `TERMITE_CLOSED`. |
| 8 | `TERMITE_CLOSED` | The session is closing or close-only after a panic, or the session behind a waker has closed (`termite_wake`, `termite_post`). |
| 9 | `TERMITE_INVALID_UTF8` | Text that must be UTF-8 is not. |
| 10 | `TERMITE_UNSUPPORTED` | The library or this session lacks the feature, such as a Cargo feature that was not built in. |
| 11 | `TERMITE_QUEUE_FULL` | ABI 1.136: `termite_post` found 65,536 unread messages. |

The rule: a code added in ABI 1.N is returned only by functions and
operations added in 1.N or later, so older code never sees a code it does
not know. Treat any unknown nonzero code as a failure. A missing feature
or an ABI major mismatch is `TERMITE_UNSUPPORTED`. Python names every code
(`termite_tui.Status`) and raises `UnsupportedError` for both. C++ names
them with `termite::status_name` and throws `termite::Error` with
`TERMITE_UNSUPPORTED` for both; Lua has the constants `termite.OK` to
`termite.QUEUE_FULL` and raises an error table whose `status` is
`termite.UNSUPPORTED` for both. Go names them `termite.ErrInvalidArgument`
to `termite.ErrQueueFull`, compared with `errors.Is`, and returns
`ErrUnsupported` for both. The text of an error message is never part of
the contract, in any language.

**Error details.** From ABI 1.150, `termite_last_error` explains a failed
call as `{"status","kind","op","message"}`: per session on its owner
thread, and with handle 0 for the calling thread's last open or close. A
successful call clears it. `status`, `kind` and `op` are frozen and later
minors may add kinds; the message is not. Every binding reads it after a
failure: Python's `TermiteError.details` and `message`, Go's
`*termite.ErrorDetail` (which wraps the `termite.Error` code), C++'s
`termite::Error::op` and `detail`, and the `op` and `detail` fields of
Lua's error table. The [protocol page](dashboard-protocol.md#error-details)
lists the kinds.

**Release-to-ABI table.** Each release carries one ABI minor. A patch
release never changes it.

| Release | ABI |
| --- | --- |
| `0.1.0` | 1.126 |
| `0.2.0` | 1.130 |
| `0.3.0` | 1.135 |
| `0.4.0`, `0.4.1` | 1.136 |
| `0.5.0` | 1.147 |
| `0.6.0` | 1.150 |
| `0.7.0` | 1.150 |
| `1.0.0-rc.1` | 1.150 |
| `1.0.0-rc.2` | 1.150 |
| `1.0.0` | 1.150 |
| `1.1.0` (unreleased) | 1.150 |

Termite 1.0 continues ABI 1 from the minor of its release candidate; ABI 2
is not planned for the 1.x releases. `tests/verify_docs.py` checks that
the row of the version in the workspace `Cargo.toml` names the library's
current minor, and that each released row matches its tag when the tags
are present.

**Minor versions are additive.** Each new exported function, capability
bit, document operation or document field bumps the minor version
(`termite_abi_version` in `crates/termite-ffi/src/lib.rs` and the minimum in
`tests/verify_capabilities.py`) and is documented with that version in the
[document protocol](dashboard-protocol.md). A minor bump can happen in any
minor package release; it never happens in a patch release.

**Capability detection.** A client that needs a feature checks for it at
run time instead of assuming a package version:

1. Read `termite_abi_version()`. Refuse to run if the major version is not
   1, and treat the minor version as the newest feature level the library
   supports.
2. For the features that have a bit, test the mask from
   `termite_capabilities()` (for example `TERMITE_CAP_DASHBOARD_DOCUMENT`).
   The mask is complete. Bits 0 to 62 keep their meaning for the life of
   ABI 1. Bit 63 is reserved and always zero, and no bit is added.
3. With ABI 1.100 or later, send the `feature_capabilities` document
   operation. It lists every supported feature by name, including the ones
   added without a mask bit, and the
   [feature table](dashboard-protocol.md#discover-document-features) gives
   the ABI minor that introduced each of those.
4. For behavior that depends on the terminal or backend rather than the
   library, use `transport_capabilities` and `backend_profiles`.

A library that is older than a feature rejects the unknown operation or
field with an invalid-argument status instead of guessing, so a client can
always fall back cleanly.

A future ABI 2 would only be introduced with a new major package version,
and the library would keep exporting the ABI 1 entry points for at least one
major release so that existing clients have time to move.

### Legacy surface

ABI 1.0's basic view is labeled legacy and frozen, not deprecated:
`termite_submit` with the `TermiteNode` tree, `termite_inject`,
`termite_poll` and `termite_snapshot`, and in the scene protocol the
`input` and `poll` operations, the `chart` field and the `theme`
operation. They work and stay fixture-tested for the life of ABI 1, but
they never gain fields, kinds or values, and new code (including the
high-level `termite_tui.app` and Go `tui`/`ui` layers) uses the
replacements. `termite.h` marks each legacy function, each binding marks
its `submit`, `inject` and `poll` wrappers, and the
[protocol page](dashboard-protocol.md#legacy-surface) lists the
replacement for each one.

## The scene protocol

The JSON scene protocol (the document, workspace and runtime operations in
`crates/termite/src/document.rs`) is how every binding reaches the shared
runtime, so it follows the ABI rules:

- operations, fields and enum values are only added, and each addition is
  tied to the ABI minor that introduced it;
- requests with unknown operations or extra fields are rejected rather than
  ignored, so a client checks the ABI version or `feature_capabilities`
  before it sends something new;
- replies may gain keys in a later minor, and clients ignore keys they do
  not know. Whether an existing key is omitted or `null` does not change.
  Error message text and key order are not part of the contract. The
  [protocol page](dashboard-protocol.md#what-abi-1-freezes) lists what
  ABI 1 freezes, the legacy surface and the request keys that 0.6 ignored
  and 0.7 rejects;
- every registered replay fixture in `tests/fixtures/` must replay through
  Rust, C, C++, Go, Lua and Python with identical replies, release after
  release. That is the regression test for this policy;
- documents that carry their own format number keep it: the transport
  options document (`"version": 1`, see [terminal transports](transport-protocol.md)),
  snapshot text (`version` `1`) and the browser transport's version 1
  message protocol. An incompatible change to one of these would introduce
  version 2 alongside version 1, never replace it within ABI 1. The browser
  host closes a connection whose client speaks a version it does not
  support.

## The 1.0 freeze

From 1.0.0 the stability promise covers exactly this surface. Everything
in it is recorded by a baseline that CI compares on every pull request
([Checking the API](#checking-the-api)).

- **Rust (`termite-tui`, `termite-render`).** Every public item reachable
  from the crate roots with all features enabled, as docs.rs shows them,
  including trait implementations and the auto traits (`Send`, `Sync`,
  `Unpin`). Not covered: items marked `#[doc(hidden)]`, the inspector
  records under `termite::devtools`, and anything documented as unstable.
  Growth-prone types are `#[non_exhaustive]`, the public dependencies are
  the ones listed above, `termite-tui` pins `termite-render` exactly, and
  the [MSRV rules](#minimum-supported-rust-version) apply.
- **Python.** The names in `__all__` of `termite_tui`, `termite_tui.app`,
  `termite_tui.widgets`, `termite_tui.testing`, `termite_tui.authoring` and
  `termite_tui.capture`, with their type hints, and the exception classes
  with their bases. Not covered: message text, the shape of
  `Dict[str, Any]` replies (which follows the protocol rules) and names
  that start with an underscore.
- **Go.** The exported identifiers of `termite`, `termitetest`, `tui`,
  `tui/ui` and `tui/tuitest`, the flags and output of
  `cmd/termite-install` and the `termite_pkgconfig` build tag. Not covered:
  `internal/`. The module major follows the C ABI major ([Go](#go)).
- **C ABI.** The 21 exported functions with their signatures and calling
  convention, the three struct layouts, status codes 0 to 11 and their
  rule, mask bits 0 to 62 (bit 63 reserved at zero), the `TERMITE_LOOP_*`
  bits, the handle, waker, thread-ownership and reply-lifetime rules, the
  versioned formats and the `feature_capabilities` names with their first
  minor ([The C ABI](#the-c-abi)).
- **Scene protocol.** Every operation name, request field, enum value and
  reply key that exists at the release candidate. Unknown request keys are
  rejected everywhere (from 0.7). Replies may gain keys in later minors,
  and clients ignore keys they do not know. Whether a key is omitted or
  `null` stays as it is. Error message text and key order are not frozen.
- **C++ headers.** `termite.hpp` and `termite_authoring.hpp` at the source
  level, with C++20 as the minimum and no ABI promise for inline code.
- **C authoring header.** The reserved `Termite*` and `termite_document_*`
  names, and structs that grow only at the end.
- **Lua.** The `termite` functions and constants, the error value shape,
  the indexing of the `parent` field (1-based from 0.7) and the
  `termite_authoring` functions.

## Checking the API

These checks run in CI, so an API change is visible in review instead of
being found by users. Each one fails with a diff and the command that
regenerates its baseline. A change to a baseline is a reviewed change: a
removal or a changed signature is breaking and needs its changelog entry,
and during a release candidate cycle any difference is a release
blocker.

| Check | What it compares | Where it runs | Regenerate |
| --- | --- | --- | --- |
| Rust public API | `cargo public-api` output (pinned version and nightly) for `termite-tui` and `termite-render`, with default and with all features, against the `termite-*.txt` files in `tests/public-api` | `api-drift` job | `just api-snapshots rust` |
| Growth rule | every public enum, and every public struct with a public field, is `#[non_exhaustive]` or listed with its reason in `tests/public-api/exhaustive.txt` | `api-drift` job | edit the list |
| Rust semver | `cargo semver-checks check-release` against the last release tag; a `0.x` minor may break, from 1.0 only a major may | `api-drift` job | `just semver` |
| Python surface | each public module's `__all__` with signatures, against `tests/public-api/python.txt`; `__all__` against `dir()` in `tests/python/test_public_api.py` | `api-drift` and `consumers` jobs | `just api-snapshots python` |
| Go surface | the exported declarations of the Go packages, against `tests/public-api/go.txt` | `api-drift` job | `just api-snapshots go` |
| C exports | the prototypes in `termite.h`, the `#[unsafe(no_mangle)]` functions and the built library's symbols, against `crates/termite-ffi/termite.symbols` | `api-drift` and `consumers` jobs | `just api-snapshots c` |
| C authoring, C++ and Lua surfaces | the declarations of `termite_authoring.h`, `termite.hpp` and `termite_authoring.hpp` (`tests/public-api/headers.txt`), the Lua functions, methods and constants and the `termite_authoring` functions (`lua.txt`) | `api-drift` job, `just preflight bindings` | `just api-snapshots bindings` |
| Binding coverage | the `termite.h` exports that the C++, Lua, Python and Go bindings do not call, against the reviewed gaps in `tests/public-api/binding-exports.txt` | `api-drift` job, `just preflight bindings` | `just api-snapshots bindings` |
| C struct layouts | sizes and offsets of `TermiteNode`, `TermiteStyle` and `TermiteEvent`: compile-time assertions in `crates/termite-ffi/src/wire.rs` and `tests/c/abi_layout.c` (with the current and the ABI 1.0 header), and `ctypes` sizes in the Python tests | every Rust build, `consumers` job | never: a layout change breaks ABI 1 |
| ABI 1.0 clients | the ABI 1.0 counter clients in five languages, run against the current library | `consumers` job | never |
| Protocol | every registered replay fixture, through all six languages | `consumers` and `windows` jobs | never: fixtures replay unchanged |

`just api-check` runs the snapshot checks locally. The Rust check needs
`cargo install cargo-public-api --locked --version 0.53.0` and the nightly
toolchain that `tests/verify_api_drift.py` names. The Python surface reads
the same from Python 3.11 to 3.15, and the Go surface is read as
linux/amd64 with cgo, so the host does not matter.

## Version floors and names

| Language | Floor | Rule |
| --- | --- | --- |
| Rust | 1.88 (`rust-version`) | [MSRV policy](#minimum-supported-rust-version) |
| Python | 3.11 (`requires-python`) | Dropped in a minor release, after upstream end of life |
| Go | 1.24 (`go.mod`) | Raised in a minor release, to a Go release upstream supports |
| C | C11 | Raised only in a minor release, announced one release ahead |
| C++ | C++20 | Raised only in a minor release, announced one release ahead |
| Lua | 5.4 (5.4 and 5.5 tested) | Raised or widened in a minor release |

**Names.** The Rust runtime is published as `termite-tui` and imported as
`termite` (its `[lib] name`). The Python distribution is `termite-tui` and
its import package `termite_tui`. The Go module path is permanent
([Go](#go)). The C library is `libtermite_ffi`, with the pkg-config name
`termite`.

**Features.** `termite-render` has one default feature, `serde`; `std` is
opt-in. In `termite-tui`, the `tokio` feature compiles but does nothing on
`wasm32`, where there is no Tokio runtime.

## Minimum supported Rust version

The minimum supported Rust version (MSRV) is **Rust 1.88**. It is declared as
`rust-version` in the workspace `Cargo.toml`, and CI builds and tests every
crate, the bindings and the WebAssembly and embedded targets with the 1.88.0
toolchain. (Clippy and coverage use a newer pinned toolchain; that does not
change the MSRV.)

The MSRV is raised only under these rules:

- only in a minor release, never in a patch release;
- the new MSRV is a stable Rust release that is at least six months old
  when the Termite release ships;
- the change is listed in the changelog, and `rust-version`, the CI
  toolchain and [CONTRIBUTING.md](../CONTRIBUTING.md) move together in the
  same pull request.

A patch release on a maintenance branch keeps the MSRV of its minor line.

## Deprecation

A public item is deprecated for **at least one minor release** before it
is removed, and removal waits for a release where breaking changes are
allowed (a `0.x` minor before 1.0, a major release after it). The
deprecated item keeps working until then, and the changelog lists it under
"Deprecated" with its replacement.

- **Rust:** `#[deprecated(since = "X.Y.0", note = "use ... instead")]`, so
  callers get a compiler warning. A renamed type keeps a deprecated type
  alias and a renamed enum variant a deprecated associated constant.
- **Python:** `warnings.warn(..., DeprecationWarning, stacklevel=2)` and a
  `.. deprecated::` note in the docstring.
- **Go:** a `// Deprecated: use ... instead.` paragraph in the doc comment,
  which `go vet`, staticcheck and gopls report.
- **C ABI and scene protocol:** a header comment and a note in the protocol
  document point to the replacement. Because ABI 1 is frozen, a deprecated
  C function or protocol operation keeps working for the whole life of ABI 1.
- **C++ headers:** `[[deprecated("use ... instead")]]`.
- **Lua:** a note in the module documentation and the changelog, and,
  where the module can tell, a one-time `warn` notice that Lua prints when
  warnings are on (`lua -W`).

### The deprecation schedule to 1.0

The 1.0 API review
([`openspec/changes/archive/2026-12-23-prepare-1-0-api`](../openspec/changes/archive/2026-12-23-prepare-1-0-api/design.md))
made the last breaking changes in two minor releases, 0.6.0 and 0.7.0:

| Release | What happens |
| --- | --- |
| 0.6 | The breaking changes that need no deprecation are made directly and listed under "Changed" in the changelog: `#[non_exhaustive]` on the growth-prone `termite-tui` types, slices for public lists, error sources, the Python `__all__` lists. Deprecations start, each with its replacement: the `Session` method chains, the basic `Input` event model, duplicate type names, the old builder names, `SyntaxLanguage`, the Python driver exports, `testing.Pilot` and its `millis` and flag keywords, Python `Input`, `ScrollView`, the root text helpers, the C++ `Session(bool, ...)` constructor and `group` helper, the C `termite_document_group`, and the 0-based Lua `parent` (a notice only: the 1-based switch is in 0.7). |
| 0.7 | Every 0.6 deprecation is removed and listed under "Removed". The remaining breaking changes land: protocol strictness on unknown request keys, the `termite-render` style and cell types, the `legacy` value aliases, the 1-based Lua `parent`, and Python 3.9 and 3.10 are dropped. A deprecation added in 0.7 may be removed in 1.0.0-rc.1, because 0.7 to 1.0.0 is also a breaking boundary. |
| 1.0.0-rc.1 | The two Rust items deprecated in 0.7 are removed: `widget_api::Role` (use `termite::accessibility::Role`) and `ImmediateTerminal::next_event_async` (use `next_event`). Nothing else is deprecated. |
| 1.0.0-rc.N | No new API. |
| 1.0.0 | The same API as the last release candidate. Anything deprecated in a 1.x release stays, with its compiler or run-time warning, until 2.0. |

From 1.0 the window is the general rule above: at least one minor release,
and removal only in a major release. The C ABI and protocol labels
([legacy surface](#legacy-surface)) are never removed under ABI 1.

## Supported platforms

Platforms are supported at three tiers.

**Tier 1: built and tested in CI on every pull request, with prebuilt
release artifacts.** A failure blocks the merge.

| Platform | Rust target | What runs | Release artifacts |
| --- | --- | --- | --- |
| Linux x86_64 (glibc 2.28 or later) | `x86_64-unknown-linux-gnu` | Rust tests, all six language consumers, fixture replay, live PTY checks, the optional Unix backends, Chromium and WebAssembly checks (Ubuntu 24.04) | C library archive, manylinux_2_28 wheel |
| macOS arm64 (macOS 11 or later) | `aarch64-apple-darwin` | Rust tests, all six language consumers, fixture replay, live PTY checks, the optional Unix backends (macOS 15) | C library archive, universal2 wheel |
| Windows x86_64 (Windows 10 1809 or later, 11) | `x86_64-pc-windows-msvc` | Rust tests, clippy, the C, C++, Go, Lua and Python counters headless, fixture replay through every language, the Windows pseudoconsole checks (Windows Server 2025) | C library archive, `win_amd64` wheel |

**Tier 2: built in CI or in the release workflow, with partial or smoke
testing.** Problems are fixed, but a failure may not block a release.

| Platform | What is checked |
| --- | --- |
| macOS x86_64 (Intel, macOS 11 or later) | The release workflow builds an `x86_64-apple-darwin` C library archive and the x86_64 slice of the universal2 wheel, and runs the archive's C and C++ examples and the wheel's smoke test under Rosetta 2. Not run in pull request CI. |
| Linux arm64 (glibc) and Linux x86_64 and arm64 (musl) | The release workflow builds the C library archives and the `manylinux_2_28_aarch64` and `musllinux_1_2` wheels, and smoke-tests them on an arm64 runner and in fresh Alpine containers. Not run in pull request CI. |
| Windows arm64 (`aarch64-pc-windows-msvc`) | The release workflow builds the zip archive and the `win_arm64` wheel and smoke-tests them natively on a Windows 11 Arm runner. Not run in pull request CI. |
| WebAssembly (`wasm32-unknown-unknown`) | Built in CI; headless sessions run in Chromium through the browser painter. No live terminal or worker threads. See [WebAssembly](webassembly.md). |
| Alloc-only embedded (`thumbv7em-none-eabihf`, `termite-render`) | Built in CI; equivalence tests run on the host. See [alloc-only rendering](alloc-rendering.md). |

**Tier 3: expected to work, not built in CI.** Fixes are welcome, but no
release is held for them. This includes Linux on other architectures (for
example riscv64), other Unix systems such as the BSDs, and LuaRocks builds on
Windows (the Lua module itself is built with MSVC and run in Windows CI).

The [support matrix](support-matrix.md) records exactly which behavior was
verified on which host and toolchain, and the
[installation guide](install.md) has per-platform details. A platform moves
down a tier, or out of the list, only in a minor release, with a changelog
entry.

## Release process

**Branches.** `main` carries the next release; its version is the next
unreleased version (for example 1.1.0 after 1.0.0). Each released
minor line has a maintenance branch, `release/X.Y` (for example
`release/1.0`), created from the `vX.Y.0` tag when the first patch is
needed. Fixes land on `main` first and are cherry-picked to the maintenance
branch; when that is not possible, the branch gets its own fix and `main`
gets the equivalent change, as with 0.4.1.

**Which lines get patches.** Only the latest released 1.x minor line receives
patch releases, for bugs and security alike (see the
[security policy](../SECURITY.md)). When `1.(N+1).0` is released, `1.N.x`
stops: a 1.x minor is backward compatible, so upgrading is the fix. The 0.x
lines and the release candidates get no patches after 1.0.0. How long the
last 1.x line is patched after 2.0 will be decided before 2.0 is released.

**Cutting a release.**

1. Bump every published crate, `bindings/python/pyproject.toml` and
   `termite_tui.__version__` to the new version (`just version-check` fails
   when they differ; the Python package spells a release candidate
   `X.Y.ZrcN`, as PEP 440 normalizes it), and add a
   `## [X.Y.Z]` section to `CHANGELOG.md` that credits the contributors.
2. Run the release workflow by hand on the branch (`workflow_dispatch`).
   That is a dry run: it builds the C library archives and the wheels,
   smoke-tests the wheels and runs `cargo publish --dry-run`, but publishes
   nothing.
3. Push the `vX.Y.Z` tag on `main` (minor releases) or on `release/X.Y`
   (patch releases). The tag triggers the
   [release workflow](../.github/workflows/release.yml), which checks that the
   tag, the package versions and the changelog agree, builds and tests the
   artifacts, creates the GitHub release with the archives, wheels and
   package files, pushes the Go module tag `bindings/go/vX.Y.Z`, publishes
   `termite-render` and `termite-tui` to crates.io and, when enabled, the
   wheels to PyPI through Trusted Publishing and the rockspec to
   luarocks.org.

   A release candidate tag, `vX.Y.Z-rc.N`, runs the same workflow. It
   creates a GitHub prerelease, so the latest GitHub release stays the
   last stable one, and pushes the Go prerelease tag
   `bindings/go/vX.Y.Z-rc.N`. The wheels and the rockspec carry the
   version as `X.Y.ZrcN` (`packaging/render.py`), so pip installs it only
   with `--pre` or an exact version.
4. After a minor release, move `main` to the next minor version.

Tags are never moved or deleted after they are pushed, and a published
version is never replaced; a broken release is fixed by the next patch
release (and yanked from crates.io if it is harmful).

### Toward 1.0

1.0.0 is published after a release candidate that goes one release cycle
without API changes, once every page on the website and in `docs/` has been
checked against the released behavior (see the
[roadmap](../openspec/roadmap.md#milestone-11-documentation-stability-and-10)).
The steps:

1. **Entry.** Every blocker of the 1.0 API review is done or closed by a
   recorded decision, every 0.6 deprecation is removed or kept on purpose,
   the [API checks](#checking-the-api) pass and `tests/verify_docs.py`
   passes.
2. **Release candidate.** Bump to `1.0.0-rc.1` (the Python package and
   the LuaRocks rockspec spell it `1.0.0rc1`), run the release workflow's
   dry run, and push the `v1.0.0-rc.1` tag when the maintainer says so.
   The tag creates a GitHub prerelease and pushes the candidate's Go tag
   (`bindings/go/vX.Y.Z-rc.N`).
3. **Baselines.** Commit the drift baselines from the release candidate
   tag: the `cargo-semver-checks` baseline, the public-API snapshots, the
   Python and Go surface snapshots and `termite.symbols`.
4. **One release cycle.** Hold the candidate for one release cycle. Any
   snapshot difference is a release blocker. A bug fix ships as
   `1.0.0-rc.N` only when the API checks show no difference.
5. **1.0.0.** Publish the last candidate with only the version changed,
   and set the patch policy for 1.x lines here and in the
   [security policy](../SECURITY.md).

### Decisions recorded for 1.0

The maintainer accepted the review's recommendation for every decision
(D-1 to D-30 in the
[design](../openspec/changes/archive/2026-12-23-prepare-1-0-api/design.md#decisions-for-the-maintainer)):

| Decision | Outcome |
| --- | --- |
| D-1 basic event model | `Input`, `Session::inject` and `Session::poll` were deprecated in 0.6 and removed in 0.7 for `InteractionInput` and `SessionEvent`; `termite_poll` stays as a legacy label |
| D-2 identifiers | `Key` and `ActionId` stay `u64` aliases; `TaskId` and `TransitionId` are newtypes |
| D-3 crate root | flat, one canonical path per item; `devtools` only through its module |
| D-4 worker results | `Result<u64, String>` by design; a generic task API may come in a 1.x minor |
| D-5 serde | impls follow the protocol's additive rules; an optional `serde` feature on `termite-render` |
| D-6 theme | `Theme` is opaque (0.7) and stays the constructor parameter |
| D-7 colors | `Color` has all 16 ANSI names and is `#[non_exhaustive]` (0.7) |
| D-8 style model | an opaque `Cell` and a non-exhaustive `Style` in 0.7; the full merge only if there is capacity |
| D-9 `termite-render` | released in lockstep and pinned exactly |
| D-10 features | `syntax` is stable (it takes `SyntaxLanguageFn`); the `devtools` records are unstable |
| D-11 feature discovery | every feature after the capability mask has a `feature_capabilities` name |
| D-12 protocol strictness | unknown request keys are rejected in 0.7, as a listed breaking change |
| D-13 basic C view | labeled legacy and frozen, not deprecated |
| D-14 reply keys | replies may gain keys; clients ignore keys they do not know |
| D-15 choice defaults | `widget_state` reports `radio_mode` and `value_policy` |
| D-16 inspector envelope | internal to `termite-web`; the browser transport's version 1 stays frozen |
| D-17 Python helpers | `testing`, `authoring` and `capture` get the full promise |
| D-18 synchronous pilot | `AppPilot`, `App.headless` and `App.run_sync` stay, with the async pilot's methods |
| D-19 Python strings | `Literal` aliases for the common cases, and a documented `str` parameter may narrow to a `Literal` |
| D-20 `ScrollView` | deprecated in Python and Go in 0.6, removed in 0.7 |
| D-21 Go major | follows the C ABI major |
| D-22 Go import path | `github.com/vanedaltro/termite/bindings/go`, permanent unless a vanity domain is chosen before the release candidate |
| D-23 Go pilots | `ui.Pilot` and `StartHeadless` moved to `tui/tuitest`; the deprecated forwards were removed in 0.7 |
| D-24 Go layers | both `tui` and `ui` are covered |
| D-25 C++ standard | C++20, raised only in a minor release announced one release ahead |
| D-26 Lua `parent` | 1-based, in 0.7 |
| D-27 LuaRocks | published as `termite-tui`, for Lua 5.4 and 5.5 |
| D-28 accessibility strings | absent means derived, and an empty string is sent, in every helper layer |
| D-29 binding coverage | every binding wraps `termite_snapshot_attributed`; `termite.h` has `TERMITE_ABI_MAJOR` and `TERMITE_ABI_MINOR` |
| D-30 Python 3.9 and 3.10 | dropped in 0.7; 1.0 starts at 3.11 |
