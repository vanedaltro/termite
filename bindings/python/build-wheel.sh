#!/usr/bin/env bash
# Build the `termite-tui` platform wheel for the host (or $CARGO_BUILD_TARGET).
#
# Usage: bindings/python/build-wheel.sh [output directory]
#
# Builds the release C ABI library, stages it next to termite_tui/__init__.py,
# builds the wheel into the output directory (default: `wheels` in the Cargo
# target directory, normally target/wheels) and removes the staged library and
# setuptools build output again. Set PYTHON to choose the interpreter that runs
# the build; it needs pip, and network access to fetch setuptools.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
package="$root/bindings/python"
python="${PYTHON:-python3}"

case "$(uname -s)" in
    Darwin) library=libtermite_ffi.dylib ;;
    *) library=libtermite_ffi.so ;;
esac

cleanup() {
    rm -rf "$package/termite_tui/$library" "$package/build" "$package"/*.egg-info
}
trap cleanup EXIT
cleanup

cd "$root"
cargo build --locked --release -p termite-tui-ffi
target_dir="$(cargo metadata --format-version 1 --no-deps \
    | "$python" -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
built="$target_dir/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/$library"

out="${1:-$target_dir/wheels}"

cp "$built" "$package/termite_tui/$library"
mkdir -p "$out"
"$python" -m pip wheel --no-deps --wheel-dir "$out" "$package"
