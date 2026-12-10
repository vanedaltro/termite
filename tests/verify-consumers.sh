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
legacy_commit=8a1fe877226a322fd0f538199b5d2c310c087dcc
if [[ ${1:-} == --installed && $# -le 2 ]]; then
    commit="$(git -C "$root" rev-parse --verify --end-of-options "${2:-HEAD}^{commit}")"
    # Exercise quoting in compiler, linker and runtime search paths.
    prefix="$work/install prefix"
    source="$work/source"
    build="$work/build"
    mkdir -p "$source"
    git -C "$root" archive "$commit" | tar -xf - -C "$source"
    printf 'Testing installed consumers from source archive %s\n' "$commit"
    legacy_source="$work/legacy-source"
    mkdir -p "$legacy_source"
    git -C "$root" archive "$legacy_commit" -- bindings crates/termite-ffi/include examples |
        tar -xf - -C "$legacy_source"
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
# Optional Cargo features for a feature-enabled install, such as "syntax".
features="${TERMITE_FEATURES:-}"
feature_args=()
toml_features=""
if [[ -n "$features" ]]; then
    feature_args=(--features "$features")
    toml_features=", features = [\"${features//,/\", \"}\"]"
    printf 'Building consumers with Cargo features: %s\n' "$features"
fi

for tool in cargo "$go_cmd" "$lua_cmd" "$cc_cmd" "$cxx_cmd" "$python_cmd" pkg-config; do
    command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 1; }
done
# The README quick start shows the quickstart examples built and run below.
"$python_cmd" "$source/tests/verify_readme_snippets.py" "$source"

host="$(uname -s)"
case "$host" in
    Darwin) library=libtermite_ffi.dylib ;;
    Linux) library=libtermite_ffi.so ;;
    *) echo "Expected a macOS or Linux host" >&2; exit 1 ;;
esac

mkdir -p "$stage" "$prefix/lib" "$prefix/share/lua/5.4"
cd "$source"
export CARGO_TARGET_DIR="$build"
cargo build --locked -p termite-tui-ffi ${feature_args[@]+"${feature_args[@]}"}
rust_examples=(counter quickstart dashboard dashboard_replay workspace gallery transport)
syntax_enabled=false
if [[ ",$features," == *",syntax,"* ]]; then
    syntax_enabled=true
    # Registers a separately built grammar module through the typed Rust API.
    rust_examples+=(syntax_grammar)
fi
if [[ "$source" == "$root" ]]; then
    example_args=()
    for example in "${rust_examples[@]}"; do
        example_args+=(--example "$example")
    done
    cargo build --locked -p termite-tui "${example_args[@]}" ${feature_args[@]+"${feature_args[@]}"}
    rust_bins="$build/debug/examples"
else
    rust_project="$work/rust-consumer"
    mkdir -p "$rust_project/src/bin"
    for example in "${rust_examples[@]}"; do
        cp "$source/crates/termite/examples/$example.rs" "$rust_project/src/bin/"
    done
    cat > "$rust_project/Cargo.toml" <<TOML
[package]
name = "termite-release-consumer"
version = "0.0.0"
edition = "2024"

[dependencies]
termite-tui = { path = "../source/crates/termite"$toml_features }
serde_json = "1"
TOML
    cp "$source/Cargo.lock" "$rust_project/"
    # Cargo adds the external client and prunes workspace-only packages from the seeded lock.
    cargo build --offline --manifest-path "$rust_project/Cargo.toml" --bins
    rust_bins="$build/debug"
fi
cp "$rust_bins/counter" "$stage/rust-counter"
cp "$rust_bins/quickstart" "$stage/rust-quickstart"
cp "$rust_bins/dashboard_replay" "$stage/rust-dashboard"
cp "$rust_bins/dashboard" "$stage/rust-live-dashboard"
cp "$rust_bins/workspace" "$stage/rust-workspace"
cp "$rust_bins/gallery" "$stage/rust-gallery"
cp "$rust_bins/transport" "$stage/rust-transport"
if [[ "$syntax_enabled" == true ]]; then
    cp "$rust_bins/syntax_grammar" "$stage/rust-syntax-grammar"
fi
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
link_args=(-L "$prefix/lib" -ltermite_ffi "-Wl,-rpath,$prefix/lib")
go_module=github.com/vanedaltro/termite/bindings/go

go_consumer_environment() {
    local headers="$1"
    export GOWORK=off GOPROXY=off GOSUMDB=off CGO_ENABLED=1
    export CGO_CFLAGS="-I \"$headers\"" CGO_LDFLAGS="-L \"$prefix/lib\" \"-Wl,-rpath,$prefix/lib\""
}

build_foreign_clients() {
    local client_source="$1" client_prefix="$2" client_stage="$3"
    shift 3
    local headers="$client_prefix/include" go_project="$client_prefix/go-consumer"
    local example site
    mkdir -p "$headers" "$go_project" "$client_stage" "$client_prefix/lib/lua/5.4"
    cp "$client_source/crates/termite-ffi/include/termite.h" "$client_source"/bindings/cpp/termite*.hpp "$headers"
    for example in "$@"; do
        cp "$client_source/examples/python/$example.py" "$client_source/examples/lua/$example.lua" "$client_stage"
        cp -R "$client_source/bindings/go/examples/$example" "$go_project/"
        "$cc_cmd" -std=c11 -Wall -Wextra -Werror -I "$headers" "$client_source/examples/c/$example.c" \
            "${link_args[@]}" -o "$client_stage/c-$example"
        "$cxx_cmd" -std=c++20 -Wall -Wextra -Werror -I "$headers" "$client_source/examples/cpp/$example.cpp" \
            "${link_args[@]}" -o "$client_stage/cpp-$example"
    done
    # pkg-config emits a sequence of compiler arguments.
    "$cc_cmd" -std=c11 -Wall -Wextra -Werror -shared -fPIC -I "$headers" \
        $(pkg-config --cflags "$lua_pkg") "$client_source/bindings/lua/termite.c" \
        $(pkg-config --libs "$lua_pkg") "${link_args[@]}" -o "$client_prefix/lib/lua/5.4/termite.so"

    "$python_cmd" -m venv --without-pip "$client_prefix/venv"
    site="$("$client_prefix/venv/bin/python" -c 'import sysconfig; print(sysconfig.get_path("purelib"))')"
    cp -R "$client_source/bindings/python/termite_tui" "$site/"
    cp "$prefix/lib/$library" "$site/termite_tui/"
    (
        cd "$go_project"
        go_consumer_environment "$headers"
        "$go_cmd" mod init example.invalid/termite-consumer
        "$go_cmd" mod edit -require "$go_module@v0.0.0" -replace "$go_module=$client_source/bindings/go"
        for example in "$@"; do
            "$go_cmd" build -o "$client_stage/go-$example" "./$example"
        done
    )
}

# Clients that register a separately built grammar module. They build in
# both library profiles; a feature-free library reports TERMITE_UNSUPPORTED.
build_syntax_grammar_clients() {
    local clients="$source/tests/syntax_grammar" headers="$prefix/include"
    local dl_args=()
    if [[ "$host" == Linux ]]; then dl_args=(-ldl); fi
    "$cc_cmd" -std=c11 -Wall -Wextra -Werror -I "$headers" "$clients/syntax_grammar.c" \
        "${link_args[@]}" ${dl_args[@]+"${dl_args[@]}"} -o "$stage/c-syntax-grammar"
    "$cxx_cmd" -std=c++20 -Wall -Wextra -Werror -I "$headers" "$clients/syntax_grammar.cpp" \
        "${link_args[@]}" ${dl_args[@]+"${dl_args[@]}"} -o "$stage/cpp-syntax-grammar"
    "$cc_cmd" -std=c11 -Wall -Wextra -Werror -shared -fPIC $(pkg-config --cflags "$lua_pkg") \
        "$clients/grammar_loader.c" $(pkg-config --libs "$lua_pkg") ${dl_args[@]+"${dl_args[@]}"} \
        -o "$prefix/lib/lua/5.4/termite_grammar_loader.so"
    cp "$clients/syntax_grammar.py" "$clients/syntax_grammar.lua" "$stage"
    cp -R "$clients/syntax_grammar" "$prefix/go-consumer/"
    (
        cd "$prefix/go-consumer"
        go_consumer_environment "$headers"
        "$go_cmd" build -o "$stage/go-syntax-grammar" ./syntax_grammar
    )
}

mkdir -p "$prefix/include"
cp bindings/c/termite_authoring.h "$prefix/include"
cp bindings/lua/termite_authoring.lua "$prefix/share/lua/5.4"
build_foreign_clients "$source" "$prefix" "$stage" counter dashboard quickstart accessibility
build_syntax_grammar_clients
# ABI 1 freezes the struct layouts and the exported functions.
"$cc_cmd" -std=c11 -Wall -Wextra -Werror -I "$prefix/include" "$source/tests/c/abi_layout.c" -o "$stage/c-abi-layout"
"$stage/c-abi-layout"
"$python_cmd" "$source/tests/verify_api_drift.py" c --library "$prefix/lib/$library"

if [[ "$source" != "$root" ]]; then
    legacy_prefix="$work/legacy install prefix"
    legacy_stage="$work/legacy-consumers"
    build_foreign_clients "$legacy_source" "$legacy_prefix" "$legacy_stage" counter
    # The ABI 1.0 header describes the same struct layouts as today's.
    "$cc_cmd" -std=c11 -Wall -Wextra -Werror -I "$legacy_prefix/include" "$source/tests/c/abi_layout.c" \
        -o "$legacy_stage/c-abi-layout"
    "$legacy_stage/c-abi-layout"
    # The shared library must load from the install, even if Cargo's copy is absent.
    rm -rf "$build"
fi
cd "$stage"
unset TERMITE_LIBRARY NO_COLOR PYTHONPATH PYTHONHOME LUA_PATH_5_4 LUA_CPATH_5_4 LUA_INIT LUA_INIT_5_4
unset LD_LIBRARY_PATH DYLD_LIBRARY_PATH DYLD_FALLBACK_LIBRARY_PATH
export PYTHONNOUSERSITE=1 LUA_PATH="$prefix/share/lua/5.4/?.lua" LUA_CPATH="$prefix/lib/lua/5.4/?.so"
export TERM=xterm-256color
(
    go_consumer_environment "$prefix/include"
    "$prefix/venv/bin/python" "$source/tests/verify_capabilities.py" "$prefix" "$go_cmd" "$lua_cmd"
)
for suite in foundation dashboard workspace gallery transport syntax_grammar accessibility; do
    "$prefix/venv/bin/python" "$source/tests/verify_$suite.py" "$stage" "$lua_cmd"
done
if [[ "$source" != "$root" ]]; then
    printf 'Testing ABI 1.0 clients from source archive %s\n' "$legacy_commit"
    LUA_CPATH="$legacy_prefix/lib/lua/5.4/?.so" "$legacy_prefix/venv/bin/python" \
        "$source/tests/verify_foundation.py" "$legacy_stage" "$lua_cmd" --legacy
fi
