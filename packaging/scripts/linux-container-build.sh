#!/usr/bin/env bash
# Build Linux release artifacts inside a container; the release workflow runs
# it with `docker run`, with the checkout mounted as the working directory.
#
# Usage:
#   packaging/scripts/linux-container-build.sh c-archive TARGET VERSION OUT_DIR
#   packaging/scripts/linux-container-build.sh wheel PLATFORM OUT_DIR
#
# c-archive (an Alpine container, for the musl targets) builds the shared
# library and a static library and packages them with
# package-c-archive.sh. musl targets link the C runtime statically by
# default, which rules out a shared library, so the shared library is built
# with `-C target-feature=-crt-static` (it links libc.musl dynamically), and
# the static library with the default settings; its pkg-config Libs.private
# lists what `rustc --print native-static-libs` reports, with LLVM's
# libunwind replaced by GCC's libgcc_eh.
#
# wheel (a manylinux_2_28 or musllinux_1_2 image) builds the termite-tui
# wheel with build-wheel.sh, repairs and retags it with `auditwheel repair
# --plat PLATFORM`, and smoke-tests it with every CPython in the image.
#
# Rust is installed with rustup when cargo is missing.
set -euo pipefail

if command -v apk >/dev/null 2>&1; then
    apk add --no-cache bash curl gcc musl-dev >/dev/null
fi
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi
rustc --version

mode="$1"
shift
case "$mode" in
    c-archive)
        target="$1" version="$2" out="$3"
        case "$target" in
            *-linux-musl) ;;
            *) echo "c-archive builds musl targets only, not $target" >&2; exit 2 ;;
        esac
        staging="$(mktemp -d)"
        # The static library and the native libraries a static link needs.
        cargo rustc --locked --release -p termite-tui-ffi --lib --target "$target" \
            --crate-type staticlib -- --print native-static-libs 2> "$staging/rustc.log" \
            || { cat "$staging/rustc.log" >&2; exit 1; }
        libs_private="$(sed -n 's/.*native-static-libs: //p' "$staging/rustc.log" | tail -n 1)"
        # Rust names LLVM's libunwind, which it does not bundle into the
        # static library and which a stock musl toolchain lacks. GCC's
        # libgcc_eh, shipped with every gcc, provides the same _Unwind_* API
        # (Rust itself uses libgcc_s on musl when crt-static is off).
        libs_private="$(printf '%s\n' "$libs_private" | sed -E 's/(^| )-lunwind( |$)/\1-lgcc_eh\2/g')"
        cp "target/$target/release/libtermite_ffi.a" "$staging/"
        # The shared library, linked against the musl C library dynamically.
        RUSTFLAGS="-C target-feature=-crt-static" \
            cargo build --locked --release -p termite-tui-ffi --target "$target"
        cp "target/$target/release/libtermite_ffi.so" "$staging/"
        echo "Libs.private: ${libs_private:-(none)}"
        TERMITE_LIBS_PRIVATE="$libs_private" \
            packaging/scripts/package-c-archive.sh "$target" "$version" "$staging" "$out"
        ;;
    wheel)
        platform="$1" out="$2"
        export PYTHON=/opt/python/cp312-cp312/bin/python
        case "$platform" in
            musllinux_*) export RUSTFLAGS="-C target-feature=-crt-static" ;;
        esac
        raw="$(mktemp -d)"
        bindings/python/build-wheel.sh "$raw"
        auditwheel repair --plat "$platform" --wheel-dir "$out" "$raw"/*.whl
        auditwheel show "$out"/*.whl
        "$PYTHON" -m zipfile -l "$out"/*.whl
        # Every CPython in the image, skipping free-threaded builds.
        for python in /opt/python/cp3*-cp3*[0-9]/bin/python; do
            # pip refuses the wheel below its requires-python floor.
            "$python" -c 'import sys; sys.exit(sys.version_info < (3, 11))' || continue
            tests/verify_python_wheel.sh "$out"/*.whl "$python"
        done
        ;;
    *)
        echo "usage: $0 c-archive TARGET VERSION OUT_DIR | wheel PLATFORM OUT_DIR" >&2
        exit 2
        ;;
esac
