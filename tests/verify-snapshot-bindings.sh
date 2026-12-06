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

# A C thread wakes a blocking termite_poll and posts messages to it.
wake_poll="$(mktemp -d)/wake-poll"
"${CC:-cc}" -std=c11 -Wall -Wextra -Werror -I crates/termite-ffi/include tests/c/wake_poll.c \
    -L "$target" -ltermite_ffi -lpthread -Wl,-rpath,"$target" -o "$wake_poll"
"$wake_poll"
rm -rf "$(dirname "$wake_poll")"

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
