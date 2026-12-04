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
#
# On macOS the wheel's platform tag follows the library it carries, not the
# interpreter that builds it (a python.org Python reports universal2 even on
# Apple silicon). Set TERMITE_WHEEL_ARCH=universal2 to build the library for
# both arm64 and x86_64 and merge them with lipo; this needs the
# aarch64-apple-darwin and x86_64-apple-darwin Rust targets. The default is
# the host architecture. MACOSX_DEPLOYMENT_TARGET sets the minimum macOS
# version in the tag (default 11.0).
#
# On Windows, run it from Git Bash (or another MSYS2 bash) with the MSVC Rust
# toolchain: it bundles termite_ffi.dll and pip tags the wheel for the
# interpreter's platform (win_amd64 for 64-bit CPython).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
package="$root/bindings/python"
python="${PYTHON:-python3}"

case "$(uname -s)" in
    Darwin) library=libtermite_ffi.dylib ;;
    MINGW* | MSYS* | CYGWIN*) library=termite_ffi.dll ;;
    *) library=libtermite_ffi.so ;;
esac

cleanup() {
    rm -rf "$package/termite_tui/$library" "$package/build" "$package"/*.egg-info
}
trap cleanup EXIT
cleanup

cd "$root"
target_dir="$(cargo metadata --format-version 1 --no-deps \
    | "$python" -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
# Cargo reports a Windows path on Windows; bash wants the POSIX form.
if command -v cygpath >/dev/null 2>&1; then
    target_dir="$(cygpath -u "$target_dir")"
fi

if [ "$(uname -s)" = Darwin ]; then
    arch="${TERMITE_WHEEL_ARCH:-$(uname -m)}"
    case "$arch" in
        universal2) targets="aarch64-apple-darwin x86_64-apple-darwin"; archs="arm64 x86_64" ;;
        arm64) targets=aarch64-apple-darwin; archs=arm64 ;;
        x86_64) targets=x86_64-apple-darwin; archs=x86_64 ;;
        *) echo "TERMITE_WHEEL_ARCH must be arm64, x86_64 or universal2, not $arch" >&2; exit 2 ;;
    esac
    slices=()
    for target in $targets; do
        cargo build --locked --release -p termite-tui-ffi --target "$target"
        slices+=("$target_dir/$target/release/$library")
    done
    built="$target_dir/wheel-$arch/$library"
    mkdir -p "$(dirname "$built")"
    lipo -create "${slices[@]}" -output "$built"
    # Refuse a library whose architectures differ from the tag it will get.
    sorted() { tr ' ' '\n' | sort | tr '\n' ' '; }
    [ "$(lipo -archs "$built" | sorted)" = "$(echo "$archs" | sorted)" ] \
        || { echo "$built has architectures '$(lipo -archs "$built")', expected '$archs'" >&2; exit 1; }
    version="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
    export MACOSX_DEPLOYMENT_TARGET="$version"
    export _PYTHON_HOST_PLATFORM="macosx-$version-$arch"
else
    cargo build --locked --release -p termite-tui-ffi
    built="$target_dir/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/$library"
fi

out="${1:-$target_dir/wheels}"

cp "$built" "$package/termite_tui/$library"
mkdir -p "$out"
"$python" -m pip wheel --no-deps --wheel-dir "$out" "$package"
