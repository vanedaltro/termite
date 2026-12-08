# Design: wider prebuilt packages

## Context

The release workflow builds archives and wheels on three hosted platforms
and smoke-tests them; publishing (GitHub release, crates.io, PyPI) is gated
on a tag. GitHub now offers hosted `ubuntu-24.04-arm` and `windows-11-arm`
runners for public repositories, so every new artifact can be tested on its
own architecture except x86_64 macOS, which runs under Rosetta 2 on the
arm64 macOS runner.

## Goals / Non-goals

- Goals: prebuilt artifacts for the platforms the roadmap names, one
  install command per language, package recipes tested from the archives
  the same run built, and dry runs that never publish or tag.
- Non-goals: submitting the formula, port or rock to public registries;
  Conan; a Lua module binary in the release; changing the library.

## Decisions

### One packaging script for every archive

`packaging/scripts/package-c-archive.sh TARGET VERSION LIBDIR OUT` builds
every archive, so all of them share one layout and one pkg-config file.
The pkg-config file uses `prefix=${pcfiledir}/../..`, which pkgconf and
pkg-config both support, so an archive works wherever it is unpacked;
Homebrew rewrites `prefix` to its opt path and vcpkg's
`vcpkg_fixup_pkgconfig` accepts it. The macOS library's install name is
set to `@rpath/libtermite_ffi.dylib`: Cargo records the build path, which
no user has. `smoke-c-archive.sh` installs an archive into an empty
directory and builds the examples only through `pkg-config`, which is how
users consume it.

### musl: shared and static libraries

musl targets link the C runtime statically by default, which forbids a
`cdylib`. The shared library is built with `-C target-feature=-crt-static`
(it then needs `libc.musl` and `libgcc_s`, as Rust shared libraries on
Alpine do), and a static library with the default settings through
`cargo rustc --crate-type staticlib` (no change to the crate's
`crate-type`, so other builds do not grow). `rustc --print
native-static-libs` fills `Libs.private`, and the smoke test links the
counter with `-static` and runs it with the archive's `lib` removed.

Builds run in containers through `docker run` rather than `container:`,
because JavaScript actions do not run in Alpine containers on arm64
runners. The manylinux aarch64 wheel keeps the existing `container:` job
(glibc images work on arm64 runners).

### Windows on Arm

The `c-library-windows` and `python-wheel-windows` jobs become matrices
with an arm64 entry on `windows-11-arm`. Rust is installed with
`rustup-init` when the image lacks it, the wheel's DLL is built for the
target explicitly (`CARGO_BUILD_TARGET`) in case the toolchain host is
x86_64, and `build-msvc-examples.cmd` loads `vcvarsarm64.bat` when
`TERMITE_MSVC_ARCH=arm64`. ARM64 CPython exists from 3.11, so the arm64
wheel is tested with 3.11 and 3.13.

### Recipes are templates rendered per release

The formula, the port and the rockspec need the version and the archive
checksums, which exist only after the build. `packaging/render.py` fills
templates from the archives (SHA-256 for Homebrew, SHA-512 for vcpkg,
cross-checked against the `.sha256` files) and refuses unfilled
placeholders; the release requires every archive. CI renders with a local
web server as the base URL, so the formula and port install the archives
of the same run. Homebrew 4.6 and later refuse formula files outside taps,
so CI installs through a local `brew tap-new --no-git` tap. The rockspec
is a real `scm-1` file; the release version is derived from it with the
`vX.Y.Z` tag.

### Go: an installer instead of bundling

A Go module cannot ship per-platform binaries without bloating every
download, and cgo flags cannot point at a module cache path. The
`termite-install` command (no cgo) takes its default version from the
module version `go run pkg@vX.Y.Z` resolved, maps `GOOS`/`GOARCH` (and
musl, detected from `/lib/ld-musl-*`) to the archive, downloads it and its
`.sha256`, refuses a mismatch or a mismatch with `-sha256`, extracts only
regular files below the archive's top-level directory into a temporary
directory next to the destination and renames it into place, then prints
`export` lines for `CGO_CFLAGS`, `CGO_LDFLAGS` (with an rpath) and
`PKG_CONFIG_PATH`. The `termite_pkgconfig` build tag adds `#cgo
pkg-config: termite` for system installs; the default build is unchanged.
The release creates the `bindings/go/vX.Y.Z` tag in the `github-release`
job, which runs only for tags.

### Dry runs never publish

`github-release` (release assets and the Go tag) and `pypi` keep their
job-level `release == 'true'` condition. `luarocks` must run in dry runs
to report its configuration, so it checks `RELEASE`, the secret and the
variable in its script and exits with a notice. `tests/verify_packaging.py`
checks that every job that can publish or tag is gated one of these ways.

### Lua on Windows

Lua for Windows has no canonical binary distribution, so CI downloads the
Lua 5.4.7 source release (checked against its SHA-256) and builds the
standard `LUA_BUILD_AS_DLL` layout with MSVC; the module exports
`luaopen_termite` with `/EXPORT`, so `termite.c` is unchanged.

## Risks / Trade-offs

- The release workflow can only run on GitHub; locally the archive,
  pkg-config, Homebrew, LuaRocks and Go installer paths were exercised on
  macOS arm64, while the musl, arm64 Linux, Windows arm64 and vcpkg paths
  are first exercised by the dry run.
- musl shared libraries need `libgcc_s` (Alpine's `libgcc`), which the
  musllinux policy permits; the docs say so.
- The Go installer trusts the `.sha256` file from the same release; users
  who want an independent check pass `-sha256`.
