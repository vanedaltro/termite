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
compiler, Python 3, Go 1.22 or newer and Lua 5.4 with pkg-config. The
[installation guide](docs/install.md) lists the platform details.

The [`justfile`](justfile) wraps the common commands. Install
[just](https://github.com/casey/just) and run `just` to see every recipe.

## Before you open a pull request

Run the fast local gate:

```sh
just verify   # formatting, Rust tests, native fixture replay, specs, README snippets
```

If your change touches the scene protocol, the C ABI or a binding, also run
the six-language suite (about ten minutes):

```sh
just consumers
```

CI runs the same checks on Ubuntu and macOS, plus Chromium, the optional
terminal backends, the embedded build and a dependency and license audit
(`cargo deny check`).

## Releases

Bump the version in every published crate and in
`bindings/python/pyproject.toml` together (`just version-check` fails when
they differ), add a `CHANGELOG.md` section, and push a `vX.Y.Z` tag. The
[release workflow](.github/workflows/release.yml) builds the C library
archives and the Python wheels, creates the GitHub release and publishes to
crates.io and PyPI. Its header comment lists the one-time setup: the
`CARGO_REGISTRY_TOKEN` secret, and for PyPI a Trusted Publisher on pypi.org
plus the `pypi` environment and the `PUBLISH_PYPI=true` repository variable.
Running the workflow by hand is a dry run that publishes nothing. Patch
releases come from the `release/X.Y` maintenance branches; the
[stability policy](docs/stability.md#release-process) has the details.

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
  `docs/dashboard-protocol.md` with that version. ABI 1.0 clients must keep
  working.
- **Docs track features.** Update `docs/support-matrix.md` and the relevant
  protocol document with each feature.
- **README snippets are real files.** Each quick-start snippet in the README
  must match its source file byte for byte; `just snippets` checks this.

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
