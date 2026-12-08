# Wider prebuilt packages and one-command installs

## Why

Termite 0.4.0 ships C library archives for x86_64 Linux, arm64 macOS and
x86_64 Windows, and wheels for manylinux x86_64, macOS universal2 and
win_amd64. Everyone else builds from source: Linux on arm64, Alpine and
other musl distributions, Intel Macs using the C library, Windows on Arm.
The Go module needs hand-written cgo flags pointing at a library the user
built, Lua needs a hand-written compiler line and has never been built on
Windows, and C and C++ users have no package manager entry. The hardening
track of the roadmap asks for prebuilt libraries and wheels for Linux
arm64, musl and Windows arm64, a Go module that downloads the prebuilt
library, a LuaRocks rock, a Homebrew formula and a vcpkg or Conan recipe,
and Lua on Windows, with every artifact installed in the release dry run.

## What Changes

- Release workflow:
  - C library archives for `aarch64-unknown-linux-gnu` (ubuntu-24.04-arm),
    `x86_64-` and `aarch64-unknown-linux-musl` (shared and static
    libraries, built in Alpine), `x86_64-apple-darwin` (cross-compiled on
    macOS 15, run under Rosetta 2) and `aarch64-pc-windows-msvc`
    (windows-11-arm).
  - Wheels for `manylinux_2_28_aarch64`, `musllinux_1_2_x86_64`,
    `musllinux_1_2_aarch64` and `win_arm64`.
  - Every archive is unpacked into an empty directory and the C and C++
    examples are built through its pkg-config file and run on the
    archive's architecture; musl archives also link statically in a fresh
    Alpine container. Every wheel is installed in fresh environments on its
    architecture (fresh `python:alpine` containers for musl).
  - Existing job names and artifact names keep working.
  - Jobs that render, install and test the Homebrew formula, the vcpkg port
    and the LuaRocks rock from the freshly built archives; a `luarocks` job
    that uploads only on tag releases with `LUAROCKS_API_KEY` and
    `PUBLISH_LUAROCKS=true`, and otherwise explains why it skipped.
  - Tag releases push the Go submodule tag `bindings/go/vX.Y.Z`; dry runs
    create no release, push no tag and publish nothing.
- `lib/pkgconfig/termite.pc` (relocatable through `${pcfiledir}`) in every
  C archive; the macOS library's install name becomes
  `@rpath/libtermite_ffi.dylib`.
- `packaging/`: archive and smoke-test scripts, a Homebrew formula
  template, a vcpkg overlay port template, a LuaRocks rockspec and
  `render.py`, which fills in the version and checksums.
- Go: `bindings/go/cmd/termite-install` downloads the release archive for
  the platform, verifies its SHA-256 against the release's `.sha256` file
  (and an optional pinned checksum), unpacks it safely and prints the cgo
  flags; a `termite_pkgconfig` build tag takes the flags from `termite.pc`.
- Lua on Windows: `tests/build-msvc-lua.cmd` builds Lua 5.4 and the module
  with MSVC; Windows CI runs the counter and every fixture replay through
  Lua.
- `docs/install.md` opens with one-command installs and a platform table;
  the support matrix, Go guide, README, CHANGELOG and roadmap follow.

No ABI, protocol or crate change; existing fixtures and screenshots are
untouched.

## Capabilities

### New Capabilities

- `release-distribution`: prebuilt artifacts per platform, their pkg-config
  file, the package-manager recipes, the Go installer, Lua on Windows, and
  dry-run safety.

## Impact

- `.github/workflows/release.yml` (new jobs and matrix entries),
  `.github/workflows/foundation.yml` (Lua on Windows, packaging check).
- New `packaging/`, `bindings/go/cmd/termite-install`,
  `bindings/go/pkgconfig.go`, `tests/build-msvc-lua.cmd`,
  `tests/verify_packaging.py`; `tests/build-msvc-examples.cmd` gains an
  ARM64 environment.
- The Go module gains a command package without cgo; the `termite` package
  is unchanged unless built with `-tags termite_pkgconfig`.
