#!/usr/bin/env bash
# Run the Python and Go snapshot tests, plus the Python and C event-loop
# tests, against a freshly built C ABI library.
#
#   tests/verify-snapshot-bindings.sh
#
# Both suites compare frames with the snapshot files that the Rust tests
# store in crates/termite/tests/snapshots, so they also prove that every API
# writes byte-identical snapshots. The Go part also vets and tests the
# idiomatic tui layer and its examples. Go is skipped when it is not
# installed; set GO to choose a toolchain.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

cargo build --locked -p termite-tui-ffi
target="$(cargo metadata --format-version 1 --no-deps |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/debug"
case "$(uname -s)" in
    Darwin) library="$target/libtermite_ffi.dylib" ;;
    *) library="$target/libtermite_ffi.so" ;;
esac

TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" tests/python/test_snapshots.py
TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" tests/python/test_plots.py
TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" tests/python/test_live_series.py
TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" tests/python/test_chart_axes.py
TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" tests/python/test_monitor.py
TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" tests/python/test_event_loop.py
# The public surface: __all__, deprecation warnings and the 0.6 additions.
TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
    "${PYTHON:-python3}" -W error::DeprecationWarning tests/python/test_public_api.py

# A C thread wakes a blocking termite_poll and posts messages to it.
wake_poll="$(mktemp -d)/wake-poll"
"${CC:-cc}" -std=c11 -Wall -Wextra -Werror -I crates/termite-ffi/include tests/c/wake_poll.c \
    -L "$target" -ltermite_ffi -lpthread -Wl,-rpath,"$target" -o "$wake_poll"
"$wake_poll"
rm -rf "$(dirname "$wake_poll")"

# The C and C++ input-method composition helpers drive a headless field, and
# the Lua wrappers build the same requests (ABI 1.141).
composition="$(mktemp -d)"
"${CC:-cc}" -std=c11 -Wall -Wextra -Werror -I crates/termite-ffi/include -I bindings/c \
    tests/c/composition.c -L "$target" -ltermite_ffi -Wl,-rpath,"$target" -o "$composition/c"
"$composition/c"
"${CXX:-c++}" -std=c++20 -Wall -Wextra -Werror -I crates/termite-ffi/include -I bindings/c \
    -I bindings/cpp tests/c/composition.cpp -L "$target" -ltermite_ffi -Wl,-rpath,"$target" \
    -o "$composition/cpp"
"$composition/cpp"
rm -rf "$composition"
lua="${LUA:-lua5.4}"
if command -v "$lua" >/dev/null 2>&1; then
    LUA_PATH="$root/bindings/lua/?.lua" "$lua" tests/lua/composition.lua
else
    echo "Lua 5.4 is not installed; skipping the Lua composition wrapper check"
fi

# The C and C++ accessibility helpers name an icon-only button in a headless
# session and read the tree, text, announcements and transcript back, and
# the Lua wrappers build the same requests (ABI 1.140 and 1.146).
accessibility="$(mktemp -d)"
"${CC:-cc}" -std=c11 -Wall -Wextra -Werror -I crates/termite-ffi/include -I bindings/c \
    tests/c/accessibility.c -L "$target" -ltermite_ffi -Wl,-rpath,"$target" -o "$accessibility/c"
"$accessibility/c"
"${CXX:-c++}" -std=c++20 -Wall -Wextra -Werror -I crates/termite-ffi/include -I bindings/c \
    -I bindings/cpp tests/c/accessibility.cpp -L "$target" -ltermite_ffi -Wl,-rpath,"$target" \
    -o "$accessibility/cpp"
"$accessibility/cpp"
# The C++ session and authoring surface: status names, Session::live and
# headless, the explicit and deprecated bool constructor, the noexcept move,
# handle(), the attributed snapshot, row and column (API-17, -25, -27, -28).
"${CXX:-c++}" -std=c++20 -Wall -Wextra -Werror -I crates/termite-ffi/include -I bindings/c \
    -I bindings/cpp tests/c/session.cpp -L "$target" -ltermite_ffi -Wl,-rpath,"$target" \
    -o "$accessibility/session"
"$accessibility/session"
rm -rf "$accessibility"
if command -v "$lua" >/dev/null 2>&1; then
    LUA_PATH="$root/bindings/lua/?.lua" "$lua" tests/lua/accessibility.lua
else
    echo "Lua 5.4 is not installed; skipping the Lua accessibility wrapper check"
fi

# The idiomatic application layer (termite_tui.app and termite_tui.widgets).
for test in tests/python/test_app_*.py; do
    TERMITE_LIBRARY="$library" PYTHONPATH="$root/bindings/python" \
        "${PYTHON:-python3}" "$test"
done

# mypy --strict over the typed application layer; set MYPY to choose the
# command. CI installs mypy 1.14; locally it is skipped when not installed.
mypy="${MYPY:-${PYTHON:-python3} -m mypy}"
if $mypy --version >/dev/null 2>&1; then
    $mypy --config-file bindings/python/mypy.ini
else
    echo "mypy is not installed; skipping the strict type check of termite_tui.app"
fi

go="${GO:-go}"
if command -v "$go" >/dev/null 2>&1; then
    (
        cd bindings/go
        export CGO_CFLAGS="-I$root/crates/termite-ffi/include"
        export CGO_LDFLAGS="-L$target -Wl,-rpath,$target"
        # go vet covers the low-level package, the idiomatic tui layer and
        # every example; the tests include the tui layer's event-loop,
        # cancellation and posting tests under the race detector.
        "$go" vet ./...
        "$go" test -race ./...
    )
else
    echo "Go is not installed; skipping the Go snapshot tests"
fi
