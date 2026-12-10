#!/usr/bin/env bash
# Build the Lua module against one Lua release and run the Lua checks with it.
#
#   tests/verify-lua.sh            # LUA (lua5.4) and LUA_PKG_CONFIG (lua5.4)
#   LUA=lua5.5 LUA_PKG_CONFIG=lua5.5 tests/verify-lua.sh
#   LUA=/opt/lua/bin/lua LUA_CFLAGS=-I/opt/lua/include tests/verify-lua.sh
#   just lua
#
# It builds the C library, compiles bindings/lua/termite.c with
# -Wall -Wextra -Werror -pedantic against the chosen Lua headers, then runs
# tests/lua/*.lua with the native module, the headless Lua counter, the
# 0-based `parent` deprecation notice and the replay of every registered
# fixture through examples/lua/dashboard.lua. CI runs it with Lua 5.4 and
# 5.5, the range the rockspec allows (`lua >= 5.4, < 5.6`).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
lua="${LUA:-lua5.4}"
lua_pkg="${LUA_PKG_CONFIG:-lua5.4}"
cc_cmd="${CC:-cc}"
command -v "$lua" >/dev/null || { echo "Missing Lua interpreter: $lua (set LUA)" >&2; exit 1; }
# LUA_CFLAGS, when set, replaces the pkg-config lookup (a Lua built from source
# has no .pc file). The module leaves the Lua API symbols to the interpreter.
if [[ -n "${LUA_CFLAGS:-}" ]]; then
    lua_cflags="$LUA_CFLAGS"
else
    pkg-config --exists "$lua_pkg" || { echo "Missing pkg-config file: $lua_pkg (set LUA_PKG_CONFIG)" >&2; exit 1; }
    lua_cflags="$(pkg-config --cflags "$lua_pkg")"
fi

# Two builds: an --example selection would leave out the library target.
cargo build --locked -p termite-tui-ffi
cargo build --locked -p termite-tui --example dashboard_replay
target="$(cargo metadata --format-version 1 --no-deps |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/debug"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
module_flags=(-shared -fPIC)
if [[ "$(uname -s)" == Darwin ]]; then module_flags+=(-undefined dynamic_lookup); fi
# The flags are a sequence of compiler arguments.
# shellcheck disable=SC2086
"$cc_cmd" -std=c11 -Wall -Wextra -Werror -pedantic "${module_flags[@]}" -I crates/termite-ffi/include \
    $lua_cflags bindings/lua/termite.c -L "$target" -ltermite_ffi \
    "-Wl,-rpath,$target" -o "$work/termite.so"
export LUA_CPATH="$work/?.so" LUA_PATH="$root/bindings/lua/?.lua"
unset LUA_INIT LUA_INIT_5_4 LUA_INIT_5_5 LUA_PATH_5_4 LUA_CPATH_5_4 LUA_PATH_5_5 LUA_CPATH_5_5
"$lua" -v

for test in tests/lua/*.lua; do
    "$lua" "$test"
done

output="$("$lua" examples/lua/counter.lua --headless)"
actions="$(grep '^event 3 ' <<< "$output" | tr '\n' ' ')"
last="$(tail -n 1 <<< "$output")"
[[ "$actions" == "event 3 2 event 3 1 " && "$last" == "event 4 0" ]] ||
    { echo "Lua counter: actions '$actions', last '$last'" >&2; exit 1; }
echo "Lua counter --headless: actions [+] [-], then quit"

# The 0-based parent is deprecated (D-26): with warnings on, the first node
# with a parent warns once per Lua state; with warnings off, nothing is printed.
notice='local t = require("termite"); local s <close> = t.open(true, 4, 1)
for _ = 1, 2 do s:submit({{key = 1, kind = t.COLUMN}, {key = 2, kind = t.LABEL, parent = 0, text = "a"}}) end'
warnings="$("$lua" -W -e "$notice" 2>&1)"
[[ "$(grep -c "makes it the 1-based Lua index" <<< "$warnings")" == 1 ]] ||
    { echo "expected one parent notice with warnings on, got: $warnings" >&2; exit 1; }
quiet="$("$lua" -e "$notice" 2>&1)"
[[ -z "$quiet" ]] || { echo "expected no output with warnings off, got: $quiet" >&2; exit 1; }
echo "Lua parent notice: once with warnings on, silent otherwise"

python3 tests/replay_fixtures.py "$target/examples/dashboard_replay" \
    --consumer "Lua=$lua examples/lua/dashboard.lua"
