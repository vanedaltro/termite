# release-distribution Specification

## Purpose
How Termite's release workflow builds, smoke-tests and attaches prebuilt C library archives, wheels and package recipes (Homebrew, vcpkg, LuaRocks, the Go installer) for each supported platform, and how a dry run checks every artifact without publishing or tagging anything.

## Requirements

### Requirement: Prebuilt artifacts for every supported platform

The release SHALL publish C library archives, each with a SHA-256 file, for `x86_64` and `aarch64` Linux with glibc and with musl, `aarch64` and `x86_64` macOS, and `x86_64` and `aarch64` Windows with MSVC. It SHALL publish `termite-tui` wheels tagged `manylinux_2_28_x86_64`, `manylinux_2_28_aarch64`, `musllinux_1_2_x86_64`, `musllinux_1_2_aarch64`, `macosx_11_0_universal2`, `win_amd64` and `win_arm64`. musl archives SHALL contain both a shared and a static library.

#### Scenario: Name every archive

- GIVEN a release version
- WHEN the release workflow and the package renderer list the archives
- THEN both name the same eight targets and the renderer refuses a release with any of them missing

### Requirement: Artifacts tested on their own architecture

The release workflow SHALL test every archive and wheel on a host of its architecture before release, using emulation only where no hosted runner exists (x86_64 macOS under Rosetta 2), and SHALL keep the existing job and artifact names.

#### Scenario: Install a musl archive in a clean container

- GIVEN the `aarch64-unknown-linux-musl` archive and a fresh Alpine container on an arm64 runner with only a C compiler and pkg-config
- WHEN the archive is unpacked and the C counter is built with `pkg-config --cflags --libs termite`, and again with `-static` and `pkg-config --static --libs termite`
- THEN both counters run headless with the [+] and [-] actions followed by the quit event, the static one with the archive's `lib` directory removed and without a dynamic loader

#### Scenario: Install a wheel on its own architecture

- GIVEN the `musllinux_1_2_x86_64`, `manylinux_2_28_aarch64` or `win_arm64` wheel
- WHEN it is installed into a fresh virtual environment on a host of that platform and architecture without `TERMITE_LIBRARY`
- THEN it imports, reports ABI major version 1, draws a headless snapshot and runs the counter with the expected actions

### Requirement: Relocatable pkg-config file in every C archive

Every C library archive SHALL contain `lib/pkgconfig/termite.pc` naming the release version, `-I` for the archive's `include` directory and `-ltermite_ffi`, with its prefix derived from the file's own location so the archive works wherever it is unpacked. Static archives SHALL list the native libraries a static link needs in `Libs.private`. The macOS library SHALL carry the install name `@rpath/libtermite_ffi.dylib`.

#### Scenario: Build through the pkg-config file

- GIVEN an archive unpacked into an arbitrary directory and `PKG_CONFIG_PATH` set to its `lib/pkgconfig`
- WHEN `pkg-config --modversion termite` and `pkg-config --cflags --libs termite` run
- THEN they report the archive's version and flags that resolve to the unpacked `include` and `lib` directories, and the C and C++ examples build and run with them

#### Scenario: Refuse an incomplete or unknown archive

- GIVEN a musl target without a static library, or a target triple outside the published architectures
- WHEN the packaging script runs
- THEN it fails and writes no archive

### Requirement: Package recipes tested from the built archives

The project SHALL provide a Homebrew formula, a vcpkg overlay port and a LuaRocks rockspec, rendered for each release with the version and the archive checksums, attached to the GitHub release and never submitted to a public registry by the workflow. Rendering for a release SHALL fail when an archive is missing or its checksum file disagrees with it. The release dry run SHALL install each recipe from the archives built in the same run.

#### Scenario: Install the Homebrew formula

- GIVEN the formula rendered against a local server holding the freshly built `aarch64-apple-darwin` archive
- WHEN it is installed from a local tap and `brew test` runs
- THEN the library, headers and `termite.pc` are installed under the Homebrew prefix, the test program reports ABI major version 1, the C counter builds through `pkg-config` and runs, and the LuaRocks rock builds against the installed library and runs the Lua counter

#### Scenario: Install the vcpkg port

- GIVEN the port rendered against a local server holding the freshly built `x86_64-unknown-linux-gnu` archive
- WHEN `vcpkg install termite --overlay-ports` runs for `x64-linux`
- THEN the SHA-512 matches, the shared library, headers, `termite.pc` and copyright are installed, and the C and C++ counters build with the installed `termite.pc` and run

### Requirement: Go module consumable with go get

The Go module SHALL be tagged `bindings/go/vX.Y.Z` by tag releases and never by dry runs. The command `github.com/vanedaltro/termite/bindings/go/cmd/termite-install` SHALL take its default release version from the module version it was run at, install the archive for its platform, reuse an existing installation unless `-force` is given, and print the `CGO_CFLAGS`, `CGO_LDFLAGS` and `PKG_CONFIG_PATH` settings. Building with the `termite_pkgconfig` tag SHALL take the cgo flags from `termite.pc`.

#### Scenario: Install and build with the installer

- GIVEN a release archive and its `.sha256` file served over HTTP
- WHEN `termite-install -version VERSION -base-url URL` runs and its output is evaluated in a shell
- THEN a separate module that requires the Go binding builds the counter, and it runs headless with the expected actions; a second build with `-tags termite_pkgconfig` and only `PKG_CONFIG_PATH` (plus a run-time library path) also runs

### Requirement: Go installer verifies what it installs

The installer SHALL refuse an archive whose SHA-256 differs from the release's `.sha256` file or from a `-sha256` value, SHALL extract only regular files and directories below the archive's top-level directory, and SHALL move the result into place only after it is complete.

#### Scenario: Refuse a tampered download

- GIVEN a checksum file that does not match the archive, a pinned `-sha256` that does not match, a checksum file for another archive, or an archive with a `..` entry, an absolute path, a symbolic link or no `termite.pc`
- WHEN the installer runs
- THEN it fails with a message naming the problem and leaves nothing in the destination's parent directory

### Requirement: Lua on Windows

The Lua module SHALL build on Windows with MSVC against Lua 5.4 built as `lua54.dll`, and Windows CI SHALL run the Lua counter headless and replay every registered fixture through the Lua dashboard consumer with replies matching native Rust.

#### Scenario: Replay through Lua on Windows

- GIVEN Lua 5.4.7 built from its checksummed source release and `termite.dll` built with MSVC against it and `termite_ffi.dll.lib`
- WHEN the counter runs headless and `replay_fixtures.py` replays the registered fixtures with a Lua consumer
- THEN the counter reports the [+] and [-] actions and the quit event and every Lua reply matches the native reply

### Requirement: Dry runs publish nothing

A manually dispatched release run SHALL build, install and test every artifact and recipe but SHALL NOT create a GitHub release, push a tag, or upload to crates.io, PyPI or LuaRocks. The LuaRocks upload SHALL additionally require the `LUAROCKS_API_KEY` secret and the `PUBLISH_LUAROCKS=true` variable and SHALL report with a notice why it skipped.

#### Scenario: Dispatch the workflow on a branch

- GIVEN `gh workflow run release.yml --ref BRANCH`
- WHEN the run completes
- THEN the build, smoke-test and package jobs pass, `github-release` and `pypi` are skipped, `crates-io` performs only `cargo publish --dry-run` and `cargo package`, and `luarocks` ends with a dry-run notice
