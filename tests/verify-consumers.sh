#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
work="$(cd "$work" && pwd -P)"
stage="$work/consumers"
prefix="$work/prefix"
source="$root"
build="$root/target"
if [[ ${1:-} == --installed && $# -le 2 ]]; then
    commit="$(git -C "$root" rev-parse --verify --end-of-options "${2:-HEAD}^{commit}")"
    source="$work/source"
    build="$work/build"
    mkdir -p "$source"
    git -C "$root" archive "$commit" | tar -xf - -C "$source"
    printf 'Testing installed consumers from source archive %s\n' "$commit"
elif [[ $# != 0 ]]; then
    echo "Usage: $0 [--installed [commit]]" >&2
    exit 2
fi
go_cmd="${GO:-go}"
lua_cmd="${LUA:-lua5.4}"
lua_pkg="${LUA_PKG_CONFIG:-lua5.4}"
cc_cmd="${CC:-cc}"
cxx_cmd="${CXX:-c++}"
python_cmd="${PYTHON:-python3}"

for tool in cargo "$go_cmd" "$lua_cmd" "$cc_cmd" "$cxx_cmd" "$python_cmd" pkg-config; do
    command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 1; }
done

host="$(uname -s)"
case "$host" in
    Darwin) library=libtermite_ffi.dylib ;;
    Linux) library=libtermite_ffi.so ;;
    *) echo "Expected a macOS or Linux host" >&2; exit 1 ;;
esac

mkdir -p "$stage" "$prefix/include" "$prefix/lib" "$prefix/lib/lua/5.4" "$prefix/share/lua/5.4"
cd "$source"
export CARGO_TARGET_DIR="$build"
cargo build --locked -p termite-tui-ffi
rust_examples=(counter dashboard dashboard_replay workspace gallery transport)
if [[ "$source" == "$root" ]]; then
    example_args=()
    for example in "${rust_examples[@]}"; do
        example_args+=(--example "$example")
    done
    cargo build --locked -p termite-tui "${example_args[@]}"
    rust_bins="$build/debug/examples"
else
    rust_project="$work/rust-consumer"
    mkdir -p "$rust_project/src/bin"
    for example in "${rust_examples[@]}"; do
        cp "$source/crates/termite/examples/$example.rs" "$rust_project/src/bin/"
    done
    cat > "$rust_project/Cargo.toml" <<'TOML'
[package]
name = "termite-release-consumer"
version = "0.0.0"
edition = "2024"

[dependencies]
termite-tui = { path = "../source/crates/termite" }
serde_json = "1"
TOML
    cp "$source/Cargo.lock" "$rust_project/"
    # Cargo adds the external client and prunes workspace-only packages from the seeded lock.
    cargo build --offline --manifest-path "$rust_project/Cargo.toml" --bins
    rust_bins="$build/debug"
fi
cp "$rust_bins/counter" "$stage/rust-counter"
cp "$rust_bins/dashboard_replay" "$stage/rust-dashboard"
cp "$rust_bins/dashboard" "$stage/rust-live-dashboard"
cp "$rust_bins/workspace" "$stage/rust-workspace"
cp "$rust_bins/gallery" "$stage/rust-gallery"
cp "$rust_bins/transport" "$stage/rust-transport"
probe="$(cargo test --locked -p termite-tui --lib \
    --no-run --message-format=json | "$python_cmd" -c '
import json, sys
for line in sys.stdin:
    event = json.loads(line)
    if event.get("reason") == "compiler-artifact" and event.get("executable"):
        print(event["executable"])
')"
cp "$probe" "$stage/startup-probe"
cp "$build/debug/$library" "$prefix/lib"
if [[ "$host" == Darwin ]]; then
    install_name_tool -id "@rpath/$library" "$prefix/lib/$library"
    codesign --force --sign - "$prefix/lib/$library"
fi
cp crates/termite-ffi/include/termite.h bindings/c/termite_authoring.h bindings/cpp/termite*.hpp "$prefix/include"
cp examples/python/{counter,dashboard}.py examples/lua/{counter,dashboard}.lua "$stage"
cp bindings/lua/termite_authoring.lua "$prefix/share/lua/5.4"

link_args=(-L "$prefix/lib" -ltermite_ffi "-Wl,-rpath,$prefix/lib")
for example in counter dashboard; do
    "$cc_cmd" -std=c11 -Wall -Wextra -Werror -I "$prefix/include" "examples/c/$example.c" \
        "${link_args[@]}" -o "$stage/c-$example"
    "$cxx_cmd" -std=c++20 -Wall -Wextra -Werror -I "$prefix/include" "examples/cpp/$example.cpp" \
        "${link_args[@]}" -o "$stage/cpp-$example"
done
# pkg-config emits a sequence of compiler arguments.
"$cc_cmd" -std=c11 -Wall -Wextra -Werror -shared -fPIC -I "$prefix/include" \
    $(pkg-config --cflags "$lua_pkg") bindings/lua/termite.c \
    $(pkg-config --libs "$lua_pkg") "${link_args[@]}" -o "$prefix/lib/lua/5.4/termite.so"

"$python_cmd" -m venv --without-pip "$prefix/venv"
python="$prefix/venv/bin/python"
site="$("$python" -c 'import sysconfig; print(sysconfig.get_path("purelib"))')"
cp -R bindings/python/termite_tui "$site/"
cp "$prefix/lib/$library" "$site/termite_tui/"

go_module=github.com/vanedaltro/termite/bindings/go
go_project="$work/go-consumer"
mkdir -p "$go_project"
cp -R bindings/go/examples/{counter,dashboard} "$go_project/"
(
    cd "$go_project"
    export GOWORK=off GOPROXY=off GOSUMDB=off
    export CGO_ENABLED=1
    export CGO_CFLAGS="-I \"$prefix/include\"" CGO_LDFLAGS="-L \"$prefix/lib\" \"-Wl,-rpath,$prefix/lib\""
    "$go_cmd" mod init example.invalid/termite-consumer
    "$go_cmd" mod edit -require "$go_module@v0.0.0" -replace "$go_module=$source/bindings/go"
    "$go_cmd" build -o "$stage/go-counter" ./counter
    "$go_cmd" build -o "$stage/go-dashboard" ./dashboard
)

if [[ "$source" != "$root" ]]; then
    # The shared library must load from the install, even if Cargo's copy is absent.
    rm -rf "$build"
fi
cd "$stage"
unset TERMITE_LIBRARY NO_COLOR PYTHONPATH PYTHONHOME LUA_PATH_5_4 LUA_CPATH_5_4 LUA_INIT LUA_INIT_5_4
unset LD_LIBRARY_PATH DYLD_LIBRARY_PATH DYLD_FALLBACK_LIBRARY_PATH
export PYTHONNOUSERSITE=1 LUA_PATH="$prefix/share/lua/5.4/?.lua" LUA_CPATH="$prefix/lib/lua/5.4/?.so"
export TERM=xterm-256color
for suite in foundation dashboard workspace gallery transport; do
    "$python" "$source/tests/verify_$suite.py" "$stage" "$lua_cmd"
done
