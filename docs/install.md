# Install Termite from a source archive

Choose a Termite commit or tag and use the same revision for the
runtime, headers, and bindings. These instructions target Linux and
macOS; [Windows](#windows) has its own section. The
[support matrix](support-matrix.md) lists the verified hosts and
toolchain versions.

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

Use Python 3.9 or later.

### From PyPI

Install the `termite-tui` wheel from PyPI. It bundles
the native library, so `TERMITE_LIBRARY` is not needed. Wheels are built
for Linux x86_64 (manylinux, glibc 2.28 or later) and macOS 11 or later on
Apple silicon and Intel (one universal2 wheel; Intel Macs need Termite 0.3.0
or later).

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

Use Go 1.22 or later and a C compiler for cgo. The example uses a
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

Use the Lua 5.4 interpreter, its development headers, a C compiler,
and pkg-config. On macOS with Homebrew Lua, set `LUA` to the formula's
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
[dashboard protocol](dashboard-protocol.md) shows how to submit a view
through the installed bindings.

## Windows

Termite supports Windows 10 and 11 on x86_64 with the MSVC Rust toolchain
(`x86_64-pc-windows-msvc`) in Windows Terminal and the classic console host.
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
library in `lib` and the headers in `include`. From a Developer Command Prompt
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
`termite_ffi.dll`, for 64-bit CPython 3.9 or later. To use a source build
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

The Lua module has not been built or tested on Windows yet.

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
