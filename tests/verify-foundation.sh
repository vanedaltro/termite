#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
go_cmd="${GO:-go}"
lua_cmd="${LUA:-lua5.4}"
lua_pkg="${LUA_PKG_CONFIG:-lua5.4}"
cc_cmd="${CC:-cc}"
cxx_cmd="${CXX:-c++}"
python_cmd="${PYTHON:-python3}"

for tool in cargo "$go_cmd" "$lua_cmd" "$cc_cmd" "$cxx_cmd" "$python_cmd" pkg-config; do
    command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 1; }
done

case "$(uname -s)" in
    Darwin) library=libtermite_ffi.dylib ;;
    Linux) library=libtermite_ffi.so ;;
    *) echo "Expected a macOS or Linux host" >&2; exit 1 ;;
esac

cd "$root"
CARGO_TARGET_DIR="$root/target" cargo build --locked -p termite-tui --example counter
CARGO_TARGET_DIR="$root/target" cargo build --locked -p termite-tui-ffi
cp target/debug/examples/counter "$stage/rust-counter"
probe="$(CARGO_TARGET_DIR="$root/target" cargo test --locked -p termite-tui --lib \
    --no-run --message-format=json | "$python_cmd" -c '
import json, sys
for line in sys.stdin:
    event = json.loads(line)
    if event.get("reason") == "compiler-artifact" and event.get("executable"):
        print(event["executable"])
')"
cp "$probe" "$stage/startup-probe"
cp "target/debug/$library" "$stage"
cp crates/termite-ffi/include/termite.h bindings/cpp/termite.hpp "$stage"
cp -R bindings/python/termite_tui "$stage"
cp "$stage/$library" "$stage/termite_tui"
cp examples/python/counter.py examples/lua/counter.lua "$stage"
cp -R bindings/go "$stage/go-src"

"$cc_cmd" -std=c11 -Wall -Wextra -Werror -I "$stage" examples/c/counter.c \
    -L "$stage" -ltermite_ffi "-Wl,-rpath,$stage" -o "$stage/c-counter"
"$cxx_cmd" -std=c++20 -Wall -Wextra -Werror -I "$stage" examples/cpp/counter.cpp \
    -L "$stage" -ltermite_ffi "-Wl,-rpath,$stage" -o "$stage/cpp-counter"
# pkg-config emits a sequence of compiler arguments.
"$cc_cmd" -std=c11 -Wall -Wextra -Werror -shared -fPIC -I "$stage" \
    $(pkg-config --cflags "$lua_pkg") bindings/lua/termite.c \
    $(pkg-config --libs "$lua_pkg") -L "$stage" -ltermite_ffi \
    "-Wl,-rpath,$stage" -o "$stage/termite.so"
(
    cd "$stage/go-src"
    CGO_ENABLED=1 CGO_CFLAGS="-I$stage" CGO_LDFLAGS="-L$stage -Wl,-rpath,$stage" \
        "$go_cmd" build -o "$stage/go-counter" ./examples/counter
)
env -u TERMITE_LIBRARY PYTHONPATH="$stage" LUA_CPATH="$stage/?.so" TERM=xterm-256color \
    "$python_cmd" "$root/tests/verify_foundation.py" "$stage" "$lua_cmd"
