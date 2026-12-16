# Install Termite

Each release publishes prebuilt C libraries and Python wheels, plus a
Homebrew formula, a vcpkg port, a LuaRocks rockspec and a Go installer
that use them, so most languages install with one command. The rest of
this guide builds everything from a source archive instead. The
[support matrix](support-matrix.md) lists the verified hosts and
toolchain versions.

## Prebuilt packages

Replace `VERSION` with a release such as `0.7.0`. The release assets are
on the [GitHub releases page](https://github.com/vanedaltro/termite/releases).
Termite 0.4.0 and 0.4.1 had only the x86_64 Linux, arm64 macOS and x86_64 Windows
archives and wheels; the other platforms, the pkg-config files, the formula,
the port, the rockspec and the Go installer start with 0.5.0.

| Language | One command | Notes |
| --- | --- | --- |
| Rust | `cargo add termite-tui` | The library is imported as `termite`. |
| Python | `pip install termite-tui` | The wheel bundles the C library. |
| C and C++ (macOS, Linux) | `brew install --formula ./termite.rb` | Installs the library, headers and `termite.pc`. |
| C and C++ (vcpkg) | `vcpkg install termite --overlay-ports=vcpkg` | From the unpacked `termite-VERSION-vcpkg-port.tar.gz`. |
| C and C++ (any) | unpack `termite-VERSION-TARGET.tar.gz` | Then use `pkg-config termite` with `PKG_CONFIG_PATH=<dir>/lib/pkgconfig`. |
| Go | `eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@vVERSION)"` | Downloads and verifies the library, then sets the cgo flags. |
| Lua 5.4 and 5.5 | `luarocks make termite-tui-VERSION-1.rockspec TERMITE_DIR=<prefix>` | Builds the module against an installed C library. The rockspec is attached to the release; the rock is not on luarocks.org. Up to 0.5 the rock was named `termite`. |

Prebuilt artifacts by platform:

| Platform | C library archive | Python wheel | Tested in the release dry run |
| --- | --- | --- | --- |
| Linux x86_64, glibc | `x86_64-unknown-linux-gnu` (built on Ubuntu 24.04, glibc 2.39) | `manylinux_2_28_x86_64` | Archive and wheel on an x86_64 runner |
| Linux arm64, glibc | `aarch64-unknown-linux-gnu` (built on Ubuntu 24.04, glibc 2.39) | `manylinux_2_28_aarch64` | Archive and wheel on an arm64 runner |
| Linux x86_64, musl | `x86_64-unknown-linux-musl` (shared and static) | `musllinux_1_2_x86_64` | In fresh Alpine containers |
| Linux arm64, musl | `aarch64-unknown-linux-musl` (shared and static) | `musllinux_1_2_aarch64` | In fresh Alpine containers on an arm64 runner |
| macOS arm64 | `aarch64-apple-darwin` | `macosx_11_0_universal2` | Natively |
| macOS x86_64 | `x86_64-apple-darwin` | `macosx_11_0_universal2` | Under Rosetta 2 |
| Windows x86_64 | `x86_64-pc-windows-msvc` (zip) | `win_amd64` (CPython 3.11+) | Natively |
| Windows arm64 | `aarch64-pc-windows-msvc` (zip) | `win_arm64` (CPython 3.11+) | Natively on a Windows 11 Arm runner |

Each archive holds one directory with `include/` (`termite.h`,
`termite_authoring.h`, `termite.hpp`, `termite_authoring.hpp`), `lib/`
with the library and `lib/pkgconfig/termite.pc`, and the licenses.
Windows archives keep `termite_ffi.dll` in `bin/` and its import library
`termite_ffi.dll.lib` in `lib/`. The musl archives also carry the static
`libtermite_ffi.a`; link it with `pkg-config --static --libs termite`
(it adds `-lgcc_eh`, GCC's unwinder, which comes with `gcc`). The
pkg-config file locates its directory itself (`prefix=${pcfiledir}/../..`),
so an archive works wherever it is unpacked. Every archive has a `.sha256`
file next to it.

### C and C++ from an archive

```sh
tar -xzf termite-VERSION-aarch64-unknown-linux-gnu.tar.gz
export PKG_CONFIG_PATH="$PWD/termite-VERSION-aarch64-unknown-linux-gnu/lib/pkgconfig"
cc -std=c11 counter.c $(pkg-config --cflags --libs termite) \
    "-Wl,-rpath,$(pkg-config --variable=libdir termite)" -o counter
```

The macOS library's install name is `@rpath/libtermite_ffi.dylib`, so a
program needs an rpath to the archive's `lib` directory, as above.

### Homebrew

Download `termite.rb` from the release and install it. It is not in
homebrew-core or a public tap; recent Homebrew versions only install
formulae from taps, so put it in a local one if `brew install --formula`
refuses the file:

```sh
brew install --formula ./termite.rb
# or, with a local tap:
brew tap-new --no-git "$USER/local"
cp termite.rb "$(brew --repository)/Library/Taps/$USER/homebrew-local/Formula/"
brew install "$USER/local/termite"
pkg-config --cflags --libs termite
```

The formula covers macOS on Apple silicon and Intel and Linux on x86_64
and arm64 (glibc).

### vcpkg

The release's `termite-VERSION-vcpkg-port.tar.gz` is an overlay port
that downloads the matching archive and checks its SHA-512. It installs
the release build of the shared library (the triplet's linkage becomes
dynamic), the headers and `termite.pc`, on x64 and arm64 Windows, macOS
and Linux:

```sh
tar -xzf termite-VERSION-vcpkg-port.tar.gz
vcpkg install termite --overlay-ports=.
```

CMake projects use it through `pkg_check_modules(TERMITE REQUIRED
IMPORTED_TARGET termite)`. The port is not in the vcpkg registry.

### Go module and installer

The Go module is `github.com/vanedaltro/termite/bindings/go`, tagged
`bindings/go/vVERSION` with each `vVERSION` release, so `go get
github.com/vanedaltro/termite/bindings/go@vVERSION` resolves it. Its
packages use cgo and need the C library. The installer command downloads
the archive for the platform it runs on (`GOOS` and `GOARCH`, and musl on
Alpine), refuses it unless its SHA-256 matches the release's `.sha256`
file, unpacks it into the user cache directory and prints the settings:

```sh
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@vVERSION)"
go get github.com/vanedaltro/termite/bindings/go@vVERSION
go build ./...
```

It prints `CGO_CFLAGS`, `CGO_LDFLAGS` (with an rpath to the library) and
`PKG_CONFIG_PATH`. Options: `-sha256` pins the expected checksum,
`-dir` chooses the directory, `-target` another platform, `-version`
another release, `-base-url` another download location, `-force`
reinstalls and `-format json` prints JSON.
On Windows it prints flags for MinGW-w64 cgo; put the archive's `bin`
directory on `PATH` or copy `termite_ffi.dll` next to the program.

With a library from Homebrew, vcpkg or an unpacked archive on
`PKG_CONFIG_PATH`, build with `-tags termite_pkgconfig` instead and cgo
takes the flags from `termite.pc`.

### LuaRocks

The rock is named `termite-tui`, like the crate and the Python
distribution. The release's `termite-tui-VERSION-1.rockspec` (and
`packaging/luarocks/termite-tui-scm-1.rockspec` in a checkout) compiles
`bindings/lua/termite.c` against an installed C library and installs the
`termite` and `termite_authoring` modules for Lua 5.4 or 5.5. Point it at
the library's prefix:

```sh
luarocks make termite-tui-VERSION-1.rockspec TERMITE_DIR="$(brew --prefix termite)"
# a release archive, or a library built from a checkout:
luarocks make termite-tui-VERSION-1.rockspec TERMITE_DIR=/path/to/termite-VERSION-TARGET
luarocks make packaging/luarocks/termite-tui-scm-1.rockspec \
    TERMITE_INCDIR="$PWD/crates/termite-ffi/include" TERMITE_LIBDIR="$PWD/target/release"
```

Releases up to 0.5 attached the same rockspec as
`termite-VERSION-1.rockspec`, with the rock name `termite`; from 0.6 use
`termite-tui`. The module names in `require` did not change, so code that
loads `termite` and `termite_authoring` keeps working. If an older
`termite` rock is installed in the same tree, remove it first
(`luarocks remove termite`), because both install the same modules.
The rock is not uploaded to luarocks.org (the release workflow's upload
step is not configured), so `luarocks install termite-tui` does not find
it; use `luarocks make` with the rockspec from the release. On Linux
LuaRocks adds an rpath to `TERMITE_LIBDIR`. On macOS it does not: with an
archive or a checkout build, also pass
`LDFLAGS="-Wl,-rpath,<prefix>/lib"`; the Homebrew library needs nothing
extra. LuaRocks with MSVC on Windows links `termite_ffi.dll.lib` but is not
tested; [Lua on Windows](#lua-on-windows) shows the tested MSVC build.

## Install from a source archive

Choose a Termite commit or tag and use the same revision for the
runtime, headers, and bindings. These instructions target Linux and
macOS; [Windows](#windows) has its own section.

## Prepare the source

Run this from a Termite Git checkout. Set `termite_ref` to the revision
you want to install.

```sh
termite_ref=HEAD
termite_work="$(mktemp -d)"
termite_source="$termite_work/source"
termite_prefix="$termite_work/install"
termite_build="$termite_work/build"
mkdir -p "$termite_source"
git archive "$termite_ref" | tar -xf - -C "$termite_source"
```

## Rust

Use Rust 1.88 or later and the `termite-tui` Cargo package from the
extracted archive. Its library is imported as `termite`. The counter
demonstrates this setup from a separate Cargo project.

```sh
cargo init --bin --edition 2024 --name termite-counter "$termite_work/rust-counter"
cp "$termite_source/crates/termite/examples/counter.rs" "$termite_work/rust-counter/src/main.rs"
cp "$termite_source/Cargo.lock" "$termite_work/rust-counter/Cargo.lock"
(
    cd "$termite_work/rust-counter"
    cargo add --path "$termite_source/crates/termite" termite-tui
    cargo run -- --headless
)
```

## Shared library and headers

All five foreign bindings use the same library. Build it once with
Cargo, then copy it and the headers into an installation prefix.

```sh
case "$(uname -s)" in
    Darwin) termite_library=libtermite_ffi.dylib ;;
    Linux) termite_library=libtermite_ffi.so ;;
esac
CARGO_TARGET_DIR="$termite_build" cargo build --locked \
    --manifest-path "$termite_source/Cargo.toml" -p termite-tui-ffi
mkdir -p "$termite_prefix/lib" "$termite_prefix/include"
cp "$termite_build/debug/$termite_library" "$termite_prefix/lib/"
cp "$termite_source/crates/termite-ffi/include/termite.h" \
    "$termite_source/bindings/c/termite_authoring.h" \
    "$termite_source"/bindings/cpp/termite*.hpp "$termite_prefix/include/"
if [ "$(uname -s)" = Darwin ]; then
    install_name_tool -id "@rpath/$termite_library" "$termite_prefix/lib/$termite_library"
    codesign --force --sign - "$termite_prefix/lib/$termite_library"
fi
```

## C and C++

Use a C11 or C++20 compiler. Include the headers from the prefix and
point the runtime library search path at its `lib` directory.

```sh
cc -std=c11 -I "$termite_prefix/include" "$termite_source/examples/c/counter.c" \
    -L "$termite_prefix/lib" -ltermite_ffi "-Wl,-rpath,$termite_prefix/lib" \
    -o "$termite_work/c-counter"
c++ -std=c++20 -I "$termite_prefix/include" "$termite_source/examples/cpp/counter.cpp" \
    -L "$termite_prefix/lib" -ltermite_ffi "-Wl,-rpath,$termite_prefix/lib" \
    -o "$termite_work/cpp-counter"
"$termite_work/c-counter" --headless
"$termite_work/cpp-counter" --headless
```

## Python

Use Python 3.11 or later.

### From PyPI

Install the `termite-tui` wheel from PyPI. It bundles
the native library, so `TERMITE_LIBRARY` is not needed. Wheels are built
for Linux x86_64 and arm64 with glibc 2.28 or later (manylinux_2_28) or
musl 1.2 or later (musllinux_1_2; Alpine needs the `libgcc` package), macOS
11 or later on Apple silicon and Intel (one universal2 wheel; Intel Macs
need Termite 0.3.0 or later), and Windows on x86_64 and arm64. Linux
arm64, musl and Windows arm64 wheels start with Termite 0.5.0.

```sh
python3 -m pip install termite-tui
python3 -c 'import termite_tui as t; s = t.Session(headless=True); print(hex(s.abi_version)); s.close()'
```

### From a local wheel

`just wheel` (or `bindings/python/build-wheel.sh`) builds the release
library and a wheel for the current platform into `target/wheels`. It
needs Rust and Python with pip. `just wheel-check` also installs that
wheel in a fresh virtual environment and runs it headless.

```sh
just wheel
python3 -m venv "$termite_prefix/venv"
"$termite_prefix/venv/bin/python" -m pip install "$termite_source"/target/wheels/termite_tui-*.whl
"$termite_prefix/venv/bin/python" "$termite_source/examples/python/counter.py" --headless
```

### From source

Copy the package into a virtual environment and place the native library
next to its `__init__.py`.

```sh
python3 -m venv --without-pip "$termite_prefix/venv"
termite_python="$termite_prefix/venv/bin/python"
termite_site="$("$termite_python" -c 'import sysconfig; print(sysconfig.get_path("purelib"))')"
cp -R "$termite_source/bindings/python/termite_tui" "$termite_site/"
cp "$termite_prefix/lib/$termite_library" "$termite_site/termite_tui/"
"$termite_python" "$termite_source/examples/python/counter.py" --headless
```

### The application layer

The package includes `termite_tui.app` and `termite_tui.widgets`, a
pure-Python application layer with widget classes, stylesheets, reactive
attributes and typed messages. Check an installation with the counter in a
terminal:

```sh
"$termite_python" "$termite_source/examples/python/app_counter.py"
```

The [Python application guide](python-apps.md) describes it.

## Go

Use Go 1.24 or later and a C compiler for cgo. The example uses a
local module replacement so the Go code and native library come from
the same archive.

```sh
mkdir -p "$termite_work/go-counter"
cp "$termite_source/bindings/go/examples/counter/main.go" "$termite_work/go-counter/"
(
    cd "$termite_work/go-counter"
    export GOWORK=off CGO_ENABLED=1
    export CGO_CFLAGS="-I \"$termite_prefix/include\""
    export CGO_LDFLAGS="-L \"$termite_prefix/lib\" \"-Wl,-rpath,$termite_prefix/lib\""
    termite_go_module=github.com/vanedaltro/termite/bindings/go
    go mod init example.invalid/termite-counter
    go mod edit -require "$termite_go_module@v0.0.0" \
        -replace "$termite_go_module=$termite_source/bindings/go"
    go build -o counter .
    ./counter --headless
)
```

The same module contains the idiomatic `tui` package. Copy
`bindings/go/examples/app_counter/main.go` instead to build its counter
the same way; the [Go application guide](go.md) describes the package.

## Lua

Use a Lua 5.4 or 5.5 interpreter, its development headers, a C compiler,
and pkg-config (the commands below use 5.4; for 5.5 set `LUA` and
`LUA_PKG_CONFIG` to `lua5.5` and use `5.5` in the module paths).
`tests/verify-lua.sh` (`just lua`) builds the module against either
release and runs the Lua tests. On macOS with Homebrew Lua, set `LUA` to the formula's
interpreter, `LUA_PKG_CONFIG=lua`, and include the formula's
`lib/pkgconfig` directory in `PKG_CONFIG_PATH`.

```sh
termite_lua_pkg="${LUA_PKG_CONFIG:-lua5.4}"
mkdir -p "$termite_prefix/lib/lua/5.4" "$termite_prefix/share/lua/5.4"
cc -std=c11 -shared -fPIC -I "$termite_prefix/include" \
    $(pkg-config --cflags "$termite_lua_pkg") "$termite_source/bindings/lua/termite.c" \
    $(pkg-config --libs "$termite_lua_pkg") \
    -L "$termite_prefix/lib" -ltermite_ffi "-Wl,-rpath,$termite_prefix/lib" \
    -o "$termite_prefix/lib/lua/5.4/termite.so"
cp "$termite_source/bindings/lua/termite_authoring.lua" "$termite_prefix/share/lua/5.4/"
LUA_PATH="$termite_prefix/share/lua/5.4/?.lua" \
LUA_CPATH="$termite_prefix/lib/lua/5.4/?.so" \
    "${LUA:-lua5.4}" "$termite_source/examples/lua/counter.lua" --headless
```

The headless counters emit styled frames and action outcomes. Use the
[consumer verification script](../tests/verify-consumers.sh) for the
full comparison and live terminal checks. The
[document protocol](dashboard-protocol.md) shows how to submit a view
through the installed bindings.

## Windows

Termite supports Windows 10 and 11 on x86_64 with the MSVC Rust toolchain
(`x86_64-pc-windows-msvc`) in Windows Terminal and the classic console host.
Releases from 0.5.0 also ship an `aarch64-pc-windows-msvc` zip and a
`win_arm64` wheel, built and smoke-tested natively on Windows 11 on Arm;
the live console checks run on x86_64 only.
Live sessions need a console that accepts virtual terminal sequences
(Windows 10 version 1809 or later); MinTTY, the default Git Bash window, is
not a Windows console, so run live apps in Windows Terminal instead.
Headless sessions work anywhere.

Rust needs nothing beyond the Visual Studio C++ build tools that the MSVC
toolchain already requires; the optional `syntax` feature compiles its
grammars with the same compiler. The `backend-termina`, `backend-termion` and
`backend-termwiz` adapters are Unix-only, and selecting one on Windows returns
`TERMITE_UNSUPPORTED`.

### C and C++ on Windows

Cargo builds the C ABI as `termite_ffi.dll` with its import library
`termite_ffi.dll.lib`. Each release also has a
`termite-VERSION-x86_64-pc-windows-msvc.zip` with the DLL in `bin`, the import
library in `lib`, the headers in `include` and `lib\pkgconfig\termite.pc`
(and an `aarch64-pc-windows-msvc` zip for Windows on Arm). From a Developer Command Prompt
for Visual Studio:

```bat
cargo build --locked -p termite-tui-ffi
mkdir termite-include
copy crates\termite-ffi\include\termite.h termite-include
copy bindings\c\termite_authoring.h termite-include
copy bindings\cpp\termite*.hpp termite-include
cl -std:c11 -Itermite-include examples\c\counter.c -Fe:c-counter.exe -link target\debug\termite_ffi.dll.lib
cl -std:c++20 -EHsc -Itermite-include examples\cpp\counter.cpp -Fe:cpp-counter.exe -link target\debug\termite_ffi.dll.lib
copy target\debug\termite_ffi.dll .
c-counter.exe --headless
cpp-counter.exe --headless
```

[`tests\build-msvc-examples.cmd`](../tests/build-msvc-examples.cmd) builds the
counter, quick start and dashboard examples this way. Keep
`termite_ffi.dll` next to the executable or on `PATH`. The DLL uses the
Microsoft Visual C++ runtime, which Visual Studio and most Windows systems
already have; otherwise install the Visual C++ Redistributable.

### Python on Windows

`pip install termite-tui` installs the `win_amd64` wheel, which bundles
`termite_ffi.dll`, for 64-bit CPython 3.11 or later (the `win_arm64` wheel
for ARM64 CPython 3.11 or later). To use a source build
instead, point `TERMITE_LIBRARY` at the DLL:

```powershell
cargo build --locked -p termite-tui-ffi
$env:TERMITE_LIBRARY = "$PWD\target\debug\termite_ffi.dll"
$env:PYTHONPATH = "$PWD\bindings\python"
python examples\python\counter.py --headless
```

`bindings/python/build-wheel.sh` builds the wheel from Git Bash. Run
Python with `PYTHONUTF8=1` (or `python -X utf8`) when piping non-ASCII
protocol text, as the dashboard examples do.

### Go on Windows

The Go binding builds with cgo and MinGW-w64 GCC, which links
`termite_ffi.dll` directly. From Git Bash in the checkout:

```sh
cargo build --locked -p termite-tui-ffi
cd bindings/go
CGO_ENABLED=1 CGO_CFLAGS="-I$(cygpath -m "$PWD/../../crates/termite-ffi/include")" \
CGO_LDFLAGS="-L$(cygpath -m "$PWD/../../target/debug")" \
    go build -o ../../target/debug/go-counter.exe ./examples/counter
../../target/debug/go-counter.exe --headless
```

### Lua on Windows

The Lua module builds with MSVC against Lua 5.4.
[`tests\build-msvc-lua.cmd`](../tests/build-msvc-lua.cmd) compiles an
unpacked Lua 5.4 source release into `lua54.dll` and `lua.exe` (the
standard `LUA_BUILD_AS_DLL` build) and the module `termite.dll`, which
exports `luaopen_termite` and links `lua54.lib` and `termite_ffi.dll.lib`.
From a Developer Command Prompt for Visual Studio:

```bat
cargo build --locked -p termite-tui-ffi
mkdir termite-include
copy crates\termite-ffi\include\termite.h termite-include
call tests\build-msvc-lua.cmd C:\src\lua-5.4.7 termite-include target\debug target\lua
copy target\debug\termite_ffi.dll target\lua
set LUA_PATH=bindings\lua\?.lua
target\lua\lua.exe examples\lua\counter.lua --headless
```

Lua finds `termite.dll` next to `lua.exe`; with another interpreter, put
it on `LUA_CPATH` and keep `termite_ffi.dll` on `PATH`. The module must be
built against the same Lua DLL the interpreter uses. CI runs the counter
and replays every registered fixture through Lua this way.

### What differs on Windows

- Resize arrives as a console event; there is no SIGWINCH handler, so the
  `SA_ONSTACK` adjustment for Go hosts does not apply.
- Terminal suspension (`suspend_terminal`, `with_suspended_terminal`) releases
  and restores console modes so a host can run another program. Windows has
  no job control, so there is no SIGTSTP; in raw mode Ctrl+Z arrives as a key
  event, as it does on Unix.
- Scrolling regions are not used, so `scroll_rows` reports the capability as
  absent and the session repaints instead.
- Header clocks show the local UTC offset without a zone abbreviation.
- The inspector URL file (`TERMITE_DEVTOOLS_URL_FILE`) gets its directory's
  permissions rather than owner-only mode bits; keep it in your user profile.
- Mouse capture uses the console's mouse input mode. Hosted CI clicks
  through a pseudoconsole; focus and paste input, and rendering inside a
  Windows Terminal or console host window, have no automated check yet.

## ABI compatibility

The candidate shared library can run clients built from the original
ABI 1.0 headers and bindings. For current applications, use the
library and bindings from the same source archive.

In a local check with the original ABI 1.0 library, current C and C++
counters could use the original counter API. Current Python also
ran that counter and reported zero document capabilities. It
rejected dashboard requests and transport options before calling
the newer symbols. Current Go and Lua need those symbols when
linking. [Compatibility evidence](../openspec/changes/archive/2026-12-02-specify-upstream-feature-parity/release-audit.md#loading-the-original-library)
