#!/usr/bin/env bash
# Local CI preflight: the checks that used to fail only in CI.
#
#   just preflight              # every step
#   just preflight c go-vet     # chosen steps
#
# Steps:
#   c          C examples and tests with -std=c11 -Wall -Wextra -Werror -pedantic,
#              the C headers as C++17, and the C++ wrapper and examples as
#              C++20 (the flags CI uses, plus -pedantic). With zig on PATH the
#              C sources are also compiled against glibc (x86_64-linux-gnu)
#              and MinGW-w64 (x86_64-windows-gnu) headers, which is how a
#              missing _POSIX_C_SOURCE shows up on macOS.
#   rust       cargo clippy -D warnings for x86_64-pc-windows-msvc,
#              x86_64-pc-windows-gnu and x86_64-unknown-linux-gnu with the
#              pinned clippy, and cargo check for the same targets on the
#              minimum Rust version. Type-checking only: nothing is linked.
#              The `syntax` feature compiles C grammars and needs a target C
#              compiler, so it is left out of the cross-target runs; the
#              native lint and the CI jobs cover it.
#   bindings   the export coverage and surfaces of the C authoring, C++ and
#              Lua bindings: which termite.h exports each binding lacks,
#              against tests/public-api/binding-exports.txt, and the header
#              and Lua snapshots (tests/verify_api_drift.py bindings).
#   mypy       mypy --strict over termite_tui (bindings/python/mypy.ini).
#   go-vet     go vet for GOOS=windows and GOOS=linux (cgo through zig cc), for
#              bindings/go and every Go cookbook starter.
#   sleeps     no fixed sleeps added to tests since origin/main
#              (tests/lint_fixed_sleeps.py).
#   openspec   openspec validate --all --strict.
#
# Environment: CLIPPY_TOOLCHAIN (default 1.99.1, the CI pin), MSRV (1.88.0),
# GO, MYPY, CC, CXX, ZIG, PREFLIGHT_BASE (origin/main), PREFLIGHT_TARGETS (the three
# Rust targets, space-separated).
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

clippy_toolchain="${CLIPPY_TOOLCHAIN:-1.99.1}"
msrv="${MSRV:-1.88.0}"
cc_cmd="${CC:-cc}"
cxx_cmd="${CXX:-c++}"
zig="${ZIG:-zig}"
go="${GO:-}"
if [ -z "$go" ]; then
    if [ -x target/toolchains/go/bin/go ]; then go="$root/target/toolchains/go/bin/go"; else go=go; fi
fi
read -r -a targets <<< "${PREFLIGHT_TARGETS:-x86_64-pc-windows-msvc x86_64-pc-windows-gnu x86_64-unknown-linux-gnu}"
# Every optional feature except `syntax` (see above).
cross_features="termite-tui/backend-termina,termite-tui/backend-termion,termite-tui/backend-termwiz,termite-tui/browser,termite-tui/tokio,termite-tui-ffi/devtools"

failed=()
# Object files go here: zig ignores `-o /dev/null` and writes into the current directory.
objects="$(mktemp -d)"
trap 'rm -rf "$objects"' EXIT
skipped=()
note() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
skip() { echo "skipped: $*"; skipped+=("$*"); }

# The toolchain name rustup knows for a version: the version itself when it
# is installed, or the default toolchain when that is the same release.
toolchain_for() {
    local version="$1"
    if rustup run "$version" rustc --version >/dev/null 2>&1; then
        echo "$version"
    elif rustc --version 2>/dev/null | grep -q "^rustc $version "; then
        rustup show active-toolchain | cut -d' ' -f1
    else
        rustup toolchain install "$version" --profile minimal --component clippy >&2 && echo "$version"
    fi
}

compile_c() {
    local compiler=("$@")
    local status=0 source
    for source in "${c_sources[@]}"; do
        "${compiler[@]}" -std=c11 -Wall -Wextra -Werror -pedantic -I crates/termite-ffi/include \
            -I bindings/c -c -o "$objects/out.o" "$source" || { echo "failed: ${compiler[*]} $source"; status=1; }
    done
    return $status
}

compile_cpp() {
    local compiler=("$@")
    local status=0 source header
    header="$(mktemp -d)/headers.cpp"
    printf '#include "termite.h"\n#include "termite_authoring.h"\nint main() { return termite_abi_version() == 0; }\n' > "$header"
    "${compiler[@]}" -std=c++17 -Wall -Wextra -Werror -pedantic -I crates/termite-ffi/include -I bindings/c \
        -c -o "$objects/out.o" "$header" || { echo "failed: the C headers as C++17"; status=1; }
    rm -rf "$(dirname "$header")"
    for source in examples/cpp/*.cpp tests/c/*.cpp tests/syntax_grammar/syntax_grammar.cpp; do
        "${compiler[@]}" -std=c++20 -Wall -Wextra -Werror -pedantic -I crates/termite-ffi/include -I bindings/c \
            -I bindings/cpp -c -o "$objects/out.o" "$source" || { echo "failed: ${compiler[*]} $source"; status=1; }
    done
    return $status
}

step_c() {
    local status=0
    c_sources=(examples/c/*.c tests/c/*.c tests/syntax_grammar/syntax_grammar.c)
    echo "native C11 and C++ ($cc_cmd, $cxx_cmd)"
    compile_c "$cc_cmd" || status=1
    compile_cpp "$cxx_cmd" || status=1
    # The Lua binding against each supported Lua (5.4 and 5.5) that has a
    # pkg-config file; set PKG_CONFIG_PATH to reach a keg-only Lua.
    local lua_flags lua_found=0 version package
    for version in 5.4 5.5; do
        for package in "lua$version" "lua-$version"; do
            pkg-config --exists "$package" 2>/dev/null || continue
            lua_flags="$(pkg-config --cflags "$package")"
            lua_found=1
            echo "Lua binding with $package"
            for source in bindings/lua/termite.c tests/syntax_grammar/grammar_loader.c; do
                # shellcheck disable=SC2086
                "$cc_cmd" -std=c11 -Wall -Wextra -Werror -pedantic -fPIC -I crates/termite-ffi/include $lua_flags \
                    -c -o "$objects/out.o" "$source" || { echo "failed: $source with $package"; status=1; }
            done
            break
        done
    done
    [ "$lua_found" = 1 ] || skip "the Lua binding (no Lua 5.4 or 5.5 pkg-config file)"
    if command -v "$zig" >/dev/null 2>&1; then
        echo "glibc headers (zig cc -target x86_64-linux-gnu)"
        compile_c "$zig" cc -target x86_64-linux-gnu || status=1
        compile_cpp "$zig" c++ -target x86_64-linux-gnu || status=1
        echo "MinGW-w64 headers (zig cc -target x86_64-windows-gnu)"
        c_sources=(examples/c/*.c tests/c/*.c)
        compile_c "$zig" cc -target x86_64-windows-gnu || status=1
    else
        skip "glibc and MinGW header checks (install zig to run them)"
    fi
    return $status
}

# The test-only Tree-sitter grammars (dev-dependencies) compile C for the
# target, so test and example targets need a C compiler for it. Pick one, or
# fall back to the library and binaries. Prints the cargo target selection.
cross_c_compiler() {
    local target="$1" wrappers="$2" triple=""
    case "$target" in
        x86_64-unknown-linux-gnu) command -v x86_64-linux-gnu-gcc >/dev/null 2>&1 && { echo --all-targets; return; }
            triple=x86_64-linux-gnu ;;
        x86_64-pc-windows-gnu) command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1 && { echo --all-targets; return; }
            triple=x86_64-windows-gnu ;;
        *) echo "--lib --bins"; return ;;   # MSVC: no cross C toolchain; the Windows CI job builds the tests.
    esac
    if [ "$(uname -s)" = Linux ] && [ "$target" = x86_64-unknown-linux-gnu ] && [ "$(uname -m)" = x86_64 ]; then
        echo --all-targets
    elif command -v "$zig" >/dev/null 2>&1; then
        # cc-rs adds --target=<rust triple>, which zig does not accept.
        printf '#!/bin/sh\nfor a; do shift; case "$a" in --target=*) ;; *) set -- "$@" "$a" ;; esac; done\nexec "%s" cc -target %s "$@"\n' \
            "$zig" "$triple" > "$wrappers/cc-$target"
        printf '#!/bin/sh\nexec "%s" ar "$@"\n' "$zig" > "$wrappers/ar-$target"
        chmod +x "$wrappers/cc-$target" "$wrappers/ar-$target"
        echo --all-targets
    else
        echo "--lib --bins"
    fi
}

step_rust() {
    local status=0 clippy check target selection variable wrappers
    clippy="$(toolchain_for "$clippy_toolchain")" || return 1
    check="$(toolchain_for "$msrv")" || return 1
    wrappers="$(mktemp -d)"
    for target in "${targets[@]}"; do
        rustup target add --toolchain "$clippy" "$target" >/dev/null 2>&1
        rustup target add --toolchain "$check" "$target" >/dev/null 2>&1
        selection="$(cross_c_compiler "$target" "$wrappers")"
        variable="$(echo "$target" | tr '-' '_')"
        local environment=()
        if [ -x "$wrappers/cc-$target" ]; then
            environment=("CC_$variable=$wrappers/cc-$target" "AR_$variable=$wrappers/ar-$target")
        fi
        [ "$selection" = --all-targets ] || skip "tests and examples for $target (no C compiler for it)"
        echo "clippy ($clippy) for $target ($selection)"
        # shellcheck disable=SC2086
        env ${environment[@]+"${environment[@]}"} RUSTUP_TOOLCHAIN="$clippy" cargo clippy --locked --workspace \
            $selection --target "$target" --features "$cross_features" -- -D warnings || status=1
        echo "check ($check) for $target ($selection)"
        # shellcheck disable=SC2086
        env ${environment[@]+"${environment[@]}"} RUSTUP_TOOLCHAIN="$check" cargo check --locked --workspace \
            $selection --target "$target" --features "$cross_features" || status=1
    done
    rm -rf "$wrappers"
    return $status
}

step_bindings() {
    python3 tests/verify_api_drift.py bindings
}

step_mypy() {
    local mypy="${MYPY:-python3 -m mypy}"
    if ! $mypy --version >/dev/null 2>&1; then
        echo "mypy is not installed: python3 -m pip install mypy==1.14.1 (the CI version), or set MYPY"
        return 1
    fi
    $mypy --config-file bindings/python/mypy.ini
}

step_go_vet() {
    if ! command -v "$go" >/dev/null 2>&1; then
        skip "go vet (Go is not installed; set GO)"
        return 0
    fi
    if ! command -v "$zig" >/dev/null 2>&1; then
        skip "go vet for Windows and Linux (the cgo package needs a target C compiler: install zig)"
        return 0
    fi
    local status=0 goos triple module
    for goos in windows linux; do
        case "$goos" in windows) triple=x86_64-windows-gnu ;; linux) triple=x86_64-linux-gnu ;; esac
        # The bindings module and each Go cookbook starter (its own module).
        for module in bindings/go cookbook/go/*/; do
            [ -f "$module/go.mod" ] || continue
            echo "go vet GOOS=$goos ($module)"
            (
                cd "$module"
                CGO_ENABLED=1 GOOS="$goos" GOARCH=amd64 CC="$zig cc -target $triple" \
                    CGO_CFLAGS="-I$root/crates/termite-ffi/include" "$go" vet ./...
            ) || status=1
        done
    done
    return $status
}

step_sleeps() {
    python3 tests/lint_fixed_sleeps.py --self-test >/dev/null &&
        python3 tests/lint_fixed_sleeps.py "${PREFLIGHT_BASE:-origin/main}"
}

step_openspec() {
    if ! command -v openspec >/dev/null 2>&1; then
        echo "openspec is not installed: npm install -g @fission-ai/openspec@2.0.0"
        return 1
    fi
    OPENSPEC_TELEMETRY=0 openspec validate --all --strict
}

all=(c bindings rust mypy go-vet sleeps openspec)
chosen=("$@")
[ ${#chosen[@]} -eq 0 ] && chosen=("${all[@]}")
for step in "${chosen[@]}"; do
    case "$step" in
        c | bindings | rust | mypy | go-vet | sleeps | openspec) ;;
        *) echo "unknown step '$step': use ${all[*]}" >&2; exit 2 ;;
    esac
    note "$step"
    if ! "step_${step//-/_}"; then
        failed+=("$step")
    fi
done

note "preflight summary"
for step in "${chosen[@]}"; do
    if printf '%s\n' "${failed[@]+"${failed[@]}"}" | grep -qx "$step"; then echo "FAIL  $step"; else echo "ok    $step"; fi
done
for reason in "${skipped[@]+"${skipped[@]}"}"; do echo "skip  $reason"; done
[ ${#failed[@]} -eq 0 ]
