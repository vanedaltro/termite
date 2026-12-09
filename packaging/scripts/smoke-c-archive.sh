#!/usr/bin/env bash
# Install a Linux or macOS C library release archive into an empty directory
# and check it the way a user would: through its pkg-config file.
#
# Usage: packaging/scripts/smoke-c-archive.sh ARCHIVE [--static]
#
# Builds the C counter and dashboard examples (and the C++ counter when a C++
# compiler is available) with `pkg-config --cflags --libs termite`, runs the
# counter headless and expects the [+] [-] actions and the quit event, and
# asks the dashboard for a snapshot. With --static (musl archives) the counter
# is also linked statically with `pkg-config --static` and must run without a
# dynamic loader. Set TERMITE_RUN to a command prefix, such as `arch -x86_64`,
# to run the programs under emulation; CC and CXX choose the compilers and may
# carry flags, such as `cc -arch x86_64`.
set -euo pipefail

archive="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
static="${2:-}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
read -r -a cc <<< "${CC:-cc}"
read -r -a cxx <<< "${CXX:-c++}"
read -r -a run <<< "${TERMITE_RUN:-}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

name="$(basename "$archive" .tar.gz)"
tar -xzf "$archive" -C "$work"
prefix="$work/$name"
[ -d "$prefix" ] || { echo "$archive has no top-level $name directory" >&2; exit 1; }
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig"

modversion="$(pkg-config --modversion termite)"
case "$name" in
    "termite-$modversion-"*) ;;
    *) echo "termite.pc reports version $modversion, which $name does not carry" >&2; exit 1 ;;
esac
read -r -a cflags <<< "$(pkg-config --cflags termite)"
read -r -a libs <<< "$(pkg-config --libs termite)"
case " ${cflags[*]} " in
    *" -I$prefix/include "* | *" -I$prefix/lib/pkgconfig/../../include "*) ;;
    *) echo "pkg-config --cflags termite gave '${cflags[*]}', not $prefix/include" >&2; exit 1 ;;
esac
rpath="-Wl,-rpath,$prefix/lib"

check_counter() {
    local program="$1" out
    out="$(${run[@]+"${run[@]}"} "$program" --headless | tr -d '\r')"
    local actions last
    actions="$(echo "$out" | grep '^event 3 ' | tr '\n' ' ')"
    last="$(echo "$out" | tail -n 1)"
    if [ "$actions" != "event 3 2 event 3 1 " ] || [ "$last" != "event 4 0" ]; then
        echo "$program --headless: actions '$actions', last '$last'" >&2
        exit 1
    fi
    echo "$(basename "$program") --headless: actions [+] [-], then quit"
}

"${cc[@]}" -std=c11 "${cflags[@]}" "$root/examples/c/counter.c" "${libs[@]}" "$rpath" -o "$work/c-counter"
check_counter "$work/c-counter"
"${cc[@]}" -std=c11 "${cflags[@]}" "$root/examples/c/dashboard.c" "${libs[@]}" "$rpath" -o "$work/c-dashboard"
reply="$(echo '{"op":"draw"}' | ${run[@]+"${run[@]}"} "$work/c-dashboard")"
grep -q '"snapshot"' <<< "$reply" || { echo "c-dashboard replied: $reply" >&2; exit 1; }
echo "c-dashboard: draw returned a snapshot"
if command -v "${cxx[0]}" >/dev/null 2>&1; then
    "${cxx[@]}" -std=c++20 "${cflags[@]}" "$root/examples/cpp/counter.cpp" "${libs[@]}" "$rpath" -o "$work/cpp-counter"
    check_counter "$work/cpp-counter"
fi

if [ "$static" = --static ]; then
    [ -f "$prefix/lib/libtermite_ffi.a" ] || { echo "$archive has no static library" >&2; exit 1; }
    read -r -a static_libs <<< "$(pkg-config --static --libs termite)"
    "${cc[@]}" -std=c11 -static "${cflags[@]}" "$root/examples/c/counter.c" "${static_libs[@]}" -o "$work/c-counter-static"
    if command -v readelf >/dev/null 2>&1 && readelf -l "$work/c-counter-static" | grep -q INTERP; then
        echo "c-counter-static still needs a dynamic loader" >&2
        exit 1
    fi
    # Without the archive's lib directory, only the linked-in copy can run.
    rm -rf "$prefix/lib"
    check_counter "$work/c-counter-static"
fi
echo "$name: pkg-config $modversion, examples built and ran"
