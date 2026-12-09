#!/usr/bin/env bash
# Package a built C ABI library as a release archive with its headers,
# licenses and a relocatable pkg-config file.
#
# Usage: packaging/scripts/package-c-archive.sh TARGET VERSION LIBRARY_DIR [OUT_DIR]
#
# TARGET is a Rust target triple such as aarch64-unknown-linux-gnu, LIBRARY_DIR
# the Cargo output directory that holds the built library (for example
# target/aarch64-unknown-linux-gnu/release), and OUT_DIR receives
# termite-VERSION-TARGET.tar.gz (a .zip for Windows targets) and its .sha256
# file (default: the current directory). The archive path is printed last.
#
# Layout of the archive's single top-level directory:
#   lib/libtermite_ffi.{so,dylib}   (Linux, macOS)
#   lib/libtermite_ffi.a            (musl targets also ship a static library)
#   bin/termite_ffi.dll, lib/termite_ffi.dll.lib   (Windows)
#   lib/pkgconfig/termite.pc        (prefix=${pcfiledir}/../.., so it is relocatable)
#   include/termite.h, termite_authoring.h, termite.hpp, termite_authoring.hpp
#   LICENSE-MIT, LICENSE-APACHE, README.md, CHANGELOG.md
#
# On macOS the library's install name is set to @rpath/libtermite_ffi.dylib
# (Cargo records its build path) and the library is signed ad hoc again.
# TERMITE_LIBS_PRIVATE fills the pkg-config Libs.private field: the native
# libraries a static link needs (`rustc --print native-static-libs`).
set -euo pipefail

if [ $# -lt 3 ]; then
    echo "usage: $0 TARGET VERSION LIBRARY_DIR [OUT_DIR]" >&2
    exit 2
fi
target="$1"
version="$2"
library_dir="$3"
out="${4:-.}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
name="termite-$version-$target"

case "$target" in
    x86_64-* | aarch64-*) ;;
    *) echo "unsupported target $target" >&2; exit 2 ;;
esac
trap '[ -n "${stage:-}" ] && rm -rf "$stage"' EXIT
mkdir -p "$out"
out="$(cd "$out" && pwd)"
stage="$out/$name"
rm -rf "$stage"
mkdir -p "$stage/lib/pkgconfig" "$stage/include"

libs='-L${libdir} -ltermite_ffi'
case "$target" in
    *-apple-darwin)
        cp "$library_dir/libtermite_ffi.dylib" "$stage/lib/"
        install_name_tool -id @rpath/libtermite_ffi.dylib "$stage/lib/libtermite_ffi.dylib"
        codesign --force --sign - "$stage/lib/libtermite_ffi.dylib"
        ;;
    *-linux-musl)
        cp "$library_dir/libtermite_ffi.so" "$library_dir/libtermite_ffi.a" "$stage/lib/"
        ;;
    *-linux-gnu)
        cp "$library_dir/libtermite_ffi.so" "$stage/lib/"
        ;;
    *-windows-msvc)
        mkdir -p "$stage/bin"
        cp "$library_dir/termite_ffi.dll" "$stage/bin/"
        cp "$library_dir/termite_ffi.dll.lib" "$stage/lib/"
        # MinGW (cgo) links the DLL in bin directly; MSVC uses the import library.
        libs='-L${prefix}/bin -L${libdir} -ltermite_ffi'
        ;;
    *)
        echo "unsupported target $target" >&2
        exit 2
        ;;
esac

cp "$root/crates/termite-ffi/include/termite.h" "$root/bindings/c/termite_authoring.h" \
    "$root/bindings/cpp/termite.hpp" "$root/bindings/cpp/termite_authoring.hpp" "$stage/include/"
cp "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$root/README.md" "$root/CHANGELOG.md" "$stage/"

libs_private="${TERMITE_LIBS_PRIVATE:-}"
while IFS= read -r line; do
    line="${line//@VERSION@/$version}"
    line="${line//@LIBS@/$libs}"
    case "$line" in
        "Libs.private: @LIBS_PRIVATE@")
            if [ -n "$libs_private" ]; then echo "Libs.private: $libs_private"; fi
            ;;
        *) echo "$line" ;;
    esac
done < "$root/packaging/termite.pc.in" > "$stage/lib/pkgconfig/termite.pc"

checksum() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi
}

cd "$out"
case "$target" in
    *-windows-msvc)
        archive="$name.zip"
        rm -f "$archive"
        if command -v 7z >/dev/null 2>&1; then
            7z a -tzip -bso0 "$archive" "$name"
        else
            powershell -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath '$archive'"
        fi
        ;;
    *)
        archive="$name.tar.gz"
        tar -czf "$archive" "$name"
        ;;
esac
checksum "$archive" > "$archive.sha256"
echo "$out/$archive"
