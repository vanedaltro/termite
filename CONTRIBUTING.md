# Contributing to Termite

Thanks for helping. This guide covers the checks a change needs and the
conventions the code base follows.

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
| `c` | The C examples and tests with `-std=c11 -Wall -Wextra -Werror -pedantic`, the C headers as C++17, the C++ wrapper and examples as C++20, and the Lua module. With [zig](https://ziglang.org) installed, the C sources are also compiled against glibc and MinGW-w64 headers, which catches a missing `_POSIX_C_SOURCE` on macOS. |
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

Bump the version in every published crate and in
`bindings/python/pyproject.toml` together (`just version-check` fails when
they differ), add a `CHANGELOG.md` section, and push a `vX.Y.Z` tag. The
[release workflow](.github/workflows/release.yml) builds the C library
archives and the Python wheels, creates the GitHub release and publishes to
crates.io and PyPI. Its header comment lists the one-time setup: the
`CARGO_REGISTRY_TOKEN` secret, and for PyPI a Trusted Publisher on pypi.org
plus the `pypi` environment and the `PUBLISH_PYPI=true` repository variable.
Running the workflow by hand is a dry run that publishes nothing.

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

## Licensing

Termite is licensed under either of the [Apache License, Version
2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.
Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in Termite by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
