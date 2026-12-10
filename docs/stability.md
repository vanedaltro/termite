# Stability and support policy

This page says what Termite promises about compatibility: how versions are
numbered, what counts as a breaking change in each language layer, how the C
ABI and the scene protocol evolve, which Rust toolchains and platforms are
supported, how features are deprecated and how releases are made.

Termite is pre-1.0. The rules below already apply to every release, with the
pre-1.0 exception for minor versions described in
[Versions before 1.0](#versions-before-10). The 1.0 release turns them into
a long-term commitment.

## What is versioned

| Component | Where it is published | Version |
| --- | --- | --- |
| `termite-tui` (the runtime crate, imported as `termite`) | crates.io | Package version |
| `termite-render` (the `no_std` alloc-only renderer) | crates.io | Package version, same as `termite-tui` |
| `termite-tui` Python package (`termite_tui` and its `app`, `widgets`, `testing`, `authoring` and `capture` modules) | PyPI | Package version, same as the crates |
| Go module `github.com/vanedaltro/termite/bindings/go` | Source tree, resolved by `go get` | Module tag `bindings/go/vX.Y.Z`, same as the crates |
| C library and headers (`libtermite_ffi`, `termite.h`, `termite.hpp`) | Release archives | Package version and a separate ABI version |
| Lua module | Source tree and a LuaRocks rockspec on each release | Package version and the ABI version |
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
Termite uses that room: a `0.x` minor release (`0.4` to `0.5`) may contain
breaking changes. Each one is listed in the changelog under "Changed" with
the code that has to change. Patch releases of a `0.x` line follow the full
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
say so in their documentation and stay exhaustive. The `termite-render`
style and cell types follow in 0.7.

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
  (`tree_sitter::Language`) is deprecated and leaves in 0.7.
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
  `Input`, `Session::inject` and `Session::poll` are deprecated and leave in
  0.7; `Event` stays as the outcome of a routed input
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

The Python package supports Python 3.9 and later (`requires-python` in
`bindings/python/pyproject.toml`). Support for a Python version is dropped
only in a minor release, after it has reached its upstream end of life,
and the changelog says so.

### Go

The Go module follows the same rules as the Rust crates, applied to the
exported identifiers of its packages (`termite`, `termitetest`, `tui`,
`tui/ui` and `tuitest`). The module needs Go 1.22 or later. From 0.5.0 the
release workflow pushes the module tag `bindings/go/vX.Y.Z` with each
release tag `vX.Y.Z`, so
`go get github.com/vanedaltro/termite/bindings/go@vX.Y.Z` resolves; the
[installation guide](install.md#go) also builds it from a source archive.

### Lua

The Lua module wraps the C ABI one-to-one. It follows the C ABI rules
below; a new Lua function only appears together with the ABI minor that
adds the operation.

## The C ABI

`termite_abi_version()` returns the ABI version packed into 32 bits: the
major version in the high 16 bits and the minor version in the low 16
bits. The current library reports **ABI 1.149**. C++, Python, Go and Lua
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
  library. CI checks this with the legacy ABI tests.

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
  ABI 1 freezes, the legacy surface and the request keys that 0.6 still
  ignores;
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

**Branches.** `main` carries the next minor release; its version is the next
unreleased version (for example 0.6.0 while 0.5.x is current). Each released
minor line has a maintenance branch, `release/X.Y` (for example
`release/0.4`), created from the `vX.Y.0` tag when the first patch is
needed. Fixes land on `main` first and are cherry-picked to the maintenance
branch; when that is not possible, the branch gets its own fix and `main`
gets the equivalent change, as with 0.4.1.

**Which lines get patches.** Before 1.0, only the latest released minor line
receives patch releases (see the [security policy](../SECURITY.md)). The
policy for 1.x lines will be set with the 1.0 release.

**Cutting a release.**

1. Bump every published crate, `bindings/python/pyproject.toml` and
   `termite_tui.__version__` to the new version (`just version-check` fails
   when they differ), and add a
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
4. After a minor release, move `main` to the next minor version.

Tags are never moved or deleted after they are pushed, and a published
version is never replaced; a broken release is fixed by the next patch
release (and yanked from crates.io if it is harmful).

### Toward 1.0

1.0.0 is published after a release candidate that goes one release cycle
without API changes, once every page on the website and in `docs/` has been
checked against the released behavior (see the
[roadmap](../openspec/roadmap.md#milestone-11-documentation-stability-and-10)).
