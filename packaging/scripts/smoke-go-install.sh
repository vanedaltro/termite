#!/usr/bin/env bash
# Install a C library release archive with the Go installer command and build
# the Go counter against it, the way a `go get` user would.
#
# Usage: packaging/scripts/smoke-go-install.sh ARCHIVE_DIR VERSION
#
# ARCHIVE_DIR holds termite-VERSION-TARGET.tar.gz and its .sha256 file for this
# platform. A local web server publishes it; `go run ./cmd/termite-install`
# downloads, verifies and unpacks the archive and prints the cgo settings. A
# separate module then builds bindings/go/examples/counter twice: with those
# settings, and with `-tags termite_pkgconfig` and only PKG_CONFIG_PATH (plus
# the run-time library path). Both counters must run headless with the
# expected actions. GO chooses the Go command (default: go).
set -euo pipefail

archives="$(cd "$1" && pwd)"
version="$2"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
go="${GO:-go}"
python="$(command -v python3 || command -v python)"
work="$(mktemp -d)"
server=""
cleanup() {
    if [ -n "$server" ]; then
        kill "$server" 2>/dev/null || true
        wait "$server" 2>/dev/null || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT

port="$("$python" -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()')"
"$python" -m http.server "$port" --bind 127.0.0.1 --directory "$archives" >"$work/server.log" 2>&1 &
server=$!
for _ in $(seq 1 100); do
    "$python" -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:$port/')" 2>/dev/null && break
    sleep 0.1
done

(cd "$root/bindings/go" && GOWORK=off "$go" run ./cmd/termite-install -version "$version" \
    -base-url "http://127.0.0.1:$port" -dir "$work/termite") > "$work/env.sh"
cat "$work/env.sh"

check_counter() {
    local out actions last
    out="$("$1" --headless | tr -d '\r')"
    actions="$(echo "$out" | grep '^event 3 ' | tr '\n' ' ')"
    last="$(echo "$out" | tail -n 1)"
    if [ "$actions" != "event 3 2 event 3 1 " ] || [ "$last" != "event 4 0" ]; then
        echo "$1 --headless: actions '$actions', last '$last'" >&2
        exit 1
    fi
    echo "$(basename "$1") --headless: actions [+] [-], then quit"
}

mkdir -p "$work/app"
cp "$root/bindings/go/examples/counter/main.go" "$work/app/"
module=github.com/vanedaltro/termite/bindings/go
(
    cd "$work/app"
    export GOWORK=off GOFLAGS=-mod=mod
    "$go" mod init example.invalid/termite-counter >/dev/null 2>&1
    "$go" mod edit -require "$module@v0.0.0" -replace "$module=$root/bindings/go"
    (
        # shellcheck disable=SC1091
        . "$work/env.sh"
        "$go" build -o counter-env .
    )
    check_counter "$work/app/counter-env"
    (
        # shellcheck disable=SC1091
        . "$work/env.sh"
        unset CGO_CFLAGS
        export CGO_LDFLAGS="-Wl,-rpath,$work/termite/lib"
        "$go" build -tags termite_pkgconfig -o counter-pkgconfig .
    )
    check_counter "$work/app/counter-pkgconfig"
)
echo "termite-install $version: verified, unpacked and linked by the Go counter"
