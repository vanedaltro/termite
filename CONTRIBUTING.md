# Contributing to Termite

Thanks for helping. This guide covers the checks a change needs and the
conventions the code base follows.

Related documents:

- [Code of conduct](CODE_OF_CONDUCT.md), which applies in every project space.
- [Governance](GOVERNANCE.md): roles, how decisions are made and how to
  become a maintainer.
- [Stability policy](docs/stability.md): what counts as a breaking change,
  the C ABI and MSRV rules, platform tiers and the release process.
- [Security policy](SECURITY.md): report vulnerabilities privately, never in
  a public issue.
- [Showcase](docs/showcase.md): add a project you built with Termite.

Questions are welcome in
[GitHub Discussions](https://github.com/vanedaltro/termite/discussions). Bug
reports and feature requests use the issue templates, and pull requests
start from a checklist that mirrors this guide.

## Getting set up

You need Rust 1.88 or newer. The language bindings also need a C and C++
compiler, Python 3.11 or newer, Go 1.24 or newer and Lua 5.4 with pkg-config. The
[installation guide](docs/install.md) lists the platform details.

The [`justfile`](justfile) wraps the common commands. Install
[just](https://github.com/casey/just) and run `just` to see every recipe.

## Before you open a pull request

Run the fast local gate:

```sh
just verify   # formatting, Rust tests, native fixture replay, specs, text corpus, README snippets, docs, versions
```

If your change touches the scene protocol, the C ABI or a binding, also run
the six-language suite (about ten minutes):

```sh
just consumers
```

If your change touches a public API in any language, also compare it with
the committed API snapshots:

```sh
just api-check        # every surface (Rust, Python, Go, C, headers, Lua), binding coverage, the non_exhaustive rule
just api-snapshots    # after an intended change: regenerate, review the diff, commit it
```

CI runs the same checks on Ubuntu and macOS, the Rust tests and headless
binding checks on Windows, plus Chromium, the optional terminal backends, the
embedded build, the API drift checks (`api-drift` job) and a dependency and
license audit (`cargo deny check`). The `minimal-versions` job builds
`termite-tui` and `termite-render` at the MSRV (Rust 1.88) with every direct
dependency at the lowest version its `Cargo.toml` requirement allows, so
raise a lower bound when code starts to need a newer release of a dependency.

### CI retries

GitHub sometimes fails or cancels a job, most often on macOS, before any
runner picks it up. Such a job has no completed steps, not even "Set up job".
The `Re-run jobs that never got a runner` workflow
([`rerun-infra.yml`](.github/workflows/rerun-infra.yml)) runs when a run of
another workflow completes and re-runs its failed jobs only when all of
these hold:

- the run failed, was cancelled, timed out or failed to start, and its
  attempt is below 3, so a broken runner pool gets two retries and then a
  person;
- no newer run of the same workflow exists for the same branch and event, so
  a run superseded by a later push stays cancelled;
- every failed or cancelled job has zero completed steps.

One job that ran and failed, or was cancelled while running, blocks the
retry: real failures are never re-run. The workflow has `actions: write` and
`contents: read`, and runs the default branch's copy of
[`.github/scripts/rerun_infra.py`](.github/scripts/rerun_infra.py), never the
triggering run's code. Its job summary says what it decided and why. A new
workflow is covered once its `name:` is added to the `workflows:` list in
`rerun-infra.yml`. Test a change to the rules with
`python3 .github/scripts/test_rerun_infra.py` (the `openspec` CI job runs it
and lints the workflow with actionlint).

### Catch CI-only failures locally

Some failures used to show up only in CI: a C test that strict `-std=c11`
rejects on glibc, code that does not compile for Windows, and tests that
sleep a fixed time and flake on a loaded runner. Run the preflight before
pushing:

```sh
just preflight            # every step, then a summary
just preflight c sleeps   # chosen steps
```

| Step | What it runs |
| --- | --- |
| `c` | The C examples and tests with `-std=c11 -Wall -Wextra -Werror -pedantic`, the C headers as C++17, the C++ wrapper and examples as C++20, and the Lua module against each Lua 5.4 and 5.5 that pkg-config finds. With [zig](https://ziglang.org) installed, the C sources are also compiled against glibc and MinGW-w64 headers, which catches a missing `_POSIX_C_SOURCE` on macOS. |
| `bindings` | The C authoring, C++ and Lua surface snapshots and the binding coverage check: the `termite.h` exports each binding lacks, against `tests/public-api/binding-exports.txt` (`python3 tests/verify_api_drift.py bindings`). |
| `rust` | `cargo clippy -D warnings` (the CI pin, 1.99.1) and `cargo check` (Rust 1.88) for `x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu` and `x86_64-unknown-linux-gnu`, type-checking only. Tests and examples compile C dev-dependencies, so they are included when a C compiler for the target exists (MinGW-w64 or zig) and the step reports when they are skipped. The `syntax` feature is checked natively and in CI. |
| `mypy` | `mypy --strict` over `termite_tui` (`bindings/python/mypy.ini`). |
| `go-vet` | `go vet` for `GOOS=windows` and `GOOS=linux`, compiling cgo through zig. |
| `sleeps` | [`tests/lint_fixed_sleeps.py`](tests/lint_fixed_sleeps.py): fails on a fixed sleep added to a test since `origin/main`. |
| `openspec` | `openspec validate --all --strict`. |

**Never wait a fixed time for asynchronous work in a test.** Poll the
condition with a generous deadline instead (see `wait_until` in
[`tests/verify_real_terminals.py`](tests/verify_real_terminals.py)). A
deliberate pause, such as the interval inside such a polling loop, carries an
`allow-sleep` comment with the reason on the same line.

### Fuzzing and real terminals

A change to a parser (scene documents, stylesheets, input, Markdown, syntax
highlighting, images) or to the C ABI should get a short fuzz run of the
matching target, `just fuzz <target> 120`; the [fuzzing guide](docs/fuzzing.md)
lists the targets and what to do with a crash. A change to terminal output or
input handling should pass `just real-terminals` (tmux, GNU Screen and
xterm.js). Before a release, run the manual checklist in
[terminal compatibility](docs/terminal-compatibility.md) and record the
results there.

## Releases

Bump the version in every published crate, in
`bindings/python/pyproject.toml` and in `__version__` of
`bindings/python/termite_tui/__init__.py` together (`just version-check`
fails when they differ), add a `CHANGELOG.md` section, and push a `vX.Y.Z` tag. The
[release workflow](.github/workflows/release.yml) builds the C library
archives and the Python wheels, creates the GitHub release and publishes to
crates.io, PyPI and LuaRocks. Its header comment lists the one-time setup: the
`CARGO_REGISTRY_TOKEN` secret, and for PyPI a Trusted Publisher on pypi.org
plus the `pypi` environment and the `PUBLISH_PYPI=true` repository variable,
and for LuaRocks the `LUAROCKS_API_KEY` secret and `PUBLISH_LUAROCKS=true`.
A tag release also pushes the Go module tag `bindings/go/vX.Y.Z`. A release
candidate tag (`vX.Y.Z-rc.N`) creates a GitHub prerelease instead, and the
Python package and the rockspec spell its version `X.Y.ZrcN`. Running the
workflow by hand is a dry run that builds, installs and tests every package
but publishes and tags nothing. `just packaging` checks the packaging files
locally and `just archive-check` builds and installs this host's archive.
Patch releases come from the `release/X.Y` maintenance branches; the
[stability policy](docs/stability.md#release-process) has the details.
When `main` moves to the next version, add its row to the release-to-ABI
table in the [stability policy](docs/stability.md#the-c-abi)
(`just docs-check` fails without it). The 1.0 release candidates follow the
[steps toward 1.0](docs/stability.md#toward-10): their API snapshots become
the baselines that 1.x is checked against.

## How changes are specified

Behavior is specified with [OpenSpec](https://github.com/Fission-AI/OpenSpec)
in [`openspec/`](openspec). Larger features start as a change proposal in
`openspec/changes/` with a proposal, design, spec deltas and tasks, and are
archived into `openspec/specs/` once delivered. Run `just spec` to validate.

## Conventions

- **Shared behavior goes through the scene protocol.** A feature reaches C,
  C++, Python, Go and Lua through the JSON scene protocol in
  `crates/termite/src/document.rs`. Add a replay fixture under
  `tests/fixtures/` and register it in `tests/verify_workspace.py`, so every
  binding is checked against the same replies.
- **Existing output stays identical.** New options are opt-in. Every existing
  fixture must replay with unchanged replies.
- **The C ABI is additive.** A new protocol feature bumps the ABI minor
  version (`termite_abi_version` in `crates/termite-ffi/src/lib.rs` and the
  minimum in `tests/verify_capabilities.py`) and is documented in
  `docs/dashboard-protocol.md` with that version, with a name in
  `NAMED_FEATURES`. ABI 1.0 clients must keep working: `just consumers`
  runs the ABI 1.0 clients against the current library. The struct layouts
  are asserted at compile time and never change; a new export is added to
  `crates/termite-ffi/termite.symbols` (`just api-snapshots c`).
- **New operations follow the protocol's naming rule.** `x` reads, `set_x`
  writes, `x_state` is per-key state, `poll_x` drains a queue, and an
  option is a field, not a new operation (see
  [Naming](docs/dashboard-protocol.md#naming)). The
  [legacy surface](docs/stability.md#legacy-surface) never gains fields,
  kinds or values; extend the replacements instead.
- **API changes are visible in review.** The public API of every language
  is recorded under `tests/public-api` and in
  `crates/termite-ffi/termite.symbols`. A pull request that changes it
  commits the regenerated snapshots (`just api-snapshots`) and lists the
  change in `CHANGELOG.md`: additions under "Added", and a removal or
  changed signature under "Changed" with the migration. During the 1.0
  release candidate cycle any snapshot difference is a release blocker.
- **New public types can grow.** A public enum, or a struct with public
  fields, gets `#[non_exhaustive]` and is built through `Default`, a
  constructor or `with_*` setters. Only a type that is closed by definition
  (such as `Rect`) is listed in `tests/public-api/exhaustive.txt`, with its
  reason; `just api-check exhaustive` fails on any other. Python uses
  keyword arguments with defaults and `Literal` aliases for closed string
  sets; Go uses keyed struct literals and typed constants.
- **Deprecate before removing.** Mark the old item (`#[deprecated(since,
  note)]`, `DeprecationWarning` with `stacklevel=2`, or a Go
  `// Deprecated:` paragraph), keep it working, name its replacement, and
  list it under "Deprecated" in the changelog. It is removed at the next
  breaking boundary at the earliest, under "Removed" (see the
  [deprecation schedule](docs/stability.md#the-deprecation-schedule-to-10)).
- **Docs track features.** Update `docs/support-matrix.md` and the relevant
  protocol document with each feature. `just docs-check` fails when a page
  names a recipe, path, link, heading, `TERMITE_*` variable or ABI version
  that does not exist.
- **Every public binding item has a doc comment.** The website generates the
  Python, Go, C and C++ API references from docstrings, Go doc comments and
  the comments directly above declarations in the headers. Document what you
  add; `python3 site/apiref.py` lists the gaps and `just site-check` (the
  `site` CI job) fails on them, and also drives the site search in Chromium.
- **Every public Rust item is documented.** The published crates deny
  `missing_docs`, so a new public type, field, variant or function needs a
  doc comment, and a new widget or node constructor needs a runnable
  example. Mark an item behind a Cargo feature with
  `#[cfg_attr(docsrs, doc(cfg(feature = "...")))]` so docs.rs shows the
  feature it needs. `just doc-check` builds the documentation with warnings
  as errors, with and without the optional features, and runs every
  example, as CI does.
- **Rust builder names.** Retained-mode builders (`Node`, options and
  presentation types) use `with_<noun>(value)` and `with_<flag>(bool)`, such
  as `Node::with_class`, `Node::with_focusable(true)` and
  `TimerOptions::with_missed_ticks`. A new parameter becomes a field of the
  operation's options struct, set with a `with_*` method, never a new
  `_with_x` method name: each `Session` operation has one short form and
  one `_with(options)` form (`schedule_timer` and `schedule_timer_with`).
  Immediate-mode widgets keep their Ratatui-style bare names (`block`,
  `style`). An old name is deprecated for one minor release before it goes
  (see the [stability policy](docs/stability.md#deprecation)).
- **README snippets are real files.** Each quick-start snippet in the README
  must match its source file byte for byte; `just snippets` checks this.
- **Code samples in the guides compile.** `just doc-samples` type-checks
  every Rust, Go, C, C++ and Python block in `docs/` and the READMEs against
  this checkout, and checks the syntax of the Lua, JSON and TOML ones; the
  `consumers` CI job runs it. A sample that is a fragment needs an entry in
  `tests/doc-samples.toml` with the imports and the function around it.

## Writing reliable tests

CI runs on loaded Linux, macOS and Windows runners, where a thread, a
browser or a pseudo-terminal can stall for hundreds of milliseconds.

- **Wait for a condition, not for a time.** Never sleep for a fixed time
  and then assert that asynchronous work (a worker, a handler, a thread, a
  timer on a real clock, a child process) has finished. Poll for the
  condition with a generous deadline (10 to 30 seconds) and fail with a
  message that shows what was seen. Helpers exist: `pilot.wait_until()`
  and `pilot.wait_for_workers()` in Python app tests, `settledGoroutines`
  and `waitRunning` in the Go `tui` tests, `waitForFunction` in Playwright,
  and the `wait`/deadline loops in `tests/verify_transport.py`.
- **Prefer the controlled clock.** Headless sessions have a manual clock:
  move it with `advance_clock` (`pilot.advance()`) instead of waiting for
  real time, so timers fire deterministically.
- **Bound only what you mean.** An upper bound on elapsed time is fine to
  prove that something did not wait for a timeout (a wake ends a 30-second
  poll), but keep it far from the expected time. Sleeping is fine to make
  real time pass before checking that a deadline has expired, or to make a
  producer start after a consumer blocks, when the order does not change
  the result.
- **Expect startup events first.** A live terminal or a Windows
  pseudoconsole can report resizes, focus or device replies before your
  input, so read until the event you want instead of asserting on the first
  one.
- **Prove the test fails without the change.** Revert the fix locally, see
  the new test fail, then restore it.
- **Keep C tests portable.** Strict `-std=c11` on glibc hides POSIX calls
  such as `nanosleep` unless the file defines `_POSIX_C_SOURCE`.

## Licensing

Termite is licensed under either of the [Apache License, Version
2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.
Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in Termite by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
