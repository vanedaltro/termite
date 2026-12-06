#!/usr/bin/env bash
# Install a `termite-tui` wheel into a fresh virtual environment and check it
# works headless with only the library it bundles.
#
# Usage: tests/verify_python_wheel.sh WHEEL [PYTHON]
#
# On macOS, set TERMITE_WHEEL_RUN_ARCH=x86_64 to run the checks under Rosetta
# with a universal2 Python, which proves the x86_64 slice of a universal2 wheel.
set -euo pipefail

wheel="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
python="${2:-${PYTHON:-python3}}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
run=()
if [ -n "${TERMITE_WHEEL_RUN_ARCH:-}" ]; then
    run=(arch "-$TERMITE_WHEEL_RUN_ARCH")
fi

"$python" -m venv "$work/venv"
# Windows virtual environments keep the interpreter in Scripts (run from Git Bash).
venv_python="$work/venv/bin/python"
[ -x "$venv_python" ] || venv_python="$work/venv/Scripts/python.exe"
"$venv_python" -m pip install --quiet --disable-pip-version-check "$wheel"

# Run outside the source tree, without TERMITE_LIBRARY, so only the installed
# package and its bundled library can load.
cd "$work"
env -u TERMITE_LIBRARY -u PYTHONPATH ${run[@]+"${run[@]}"} "$venv_python" -I - <<'EOF'
from importlib.metadata import version
from pathlib import Path
import sys

import termite_tui

package = Path(termite_tui.__file__).parent
library = {"win32": "termite_ffi.dll", "darwin": "libtermite_ffi.dylib"}.get(sys.platform, "libtermite_ffi.so")
assert (package / library).is_file(), f"{library} is not bundled in {package}"
with termite_tui.Session(headless=True, columns=16, rows=3) as session:
    abi = session.abi_version
    assert abi >> 16 == 1, f"unexpected ABI {abi:#x}"
    session.submit([termite_tui.Node(1, termite_tui.Kind.COLUMN),
                    termite_tui.Node(2, termite_tui.Kind.LABEL, 0, "ok")])
    session.draw()
    assert session.snapshot(), "empty snapshot"
import platform
print(f"termite-tui {version('termite-tui')} on Python {sys.version.split()[0]} ({platform.machine()}): "
      f"ABI {abi >> 16}.{abi & 0xFFFF}, library {package / library}")
EOF
env -u TERMITE_LIBRARY -u PYTHONPATH ${run[@]+"${run[@]}"} "$venv_python" -I \
    "$root/examples/python/counter.py" --headless | tr -d '\r' > "$work/counter.out"
# The replay presses [+] then [-] and ends with Escape, which quits (kind 4).
actions="$(grep '^event 3 ' "$work/counter.out" | tr '\n' ' ')"
last="$(tail -n 1 "$work/counter.out")"
if [ "$actions" != "event 3 2 event 3 1 " ] || [ "$last" != "event 4 0" ]; then
    echo "unexpected counter.py --headless events: actions '$actions', last '$last'" >&2
    exit 1
fi
echo "counter.py --headless: actions [+] [-], then quit"

# The pure-Python application layer ships in the wheel, typed (PEP 561).
env -u TERMITE_LIBRARY -u PYTHONPATH ${run[@]+"${run[@]}"} "$venv_python" -I - <<'EOF'
from pathlib import Path

import termite_tui
from termite_tui.app import App, on
from termite_tui.widgets import Button, Label

assert (Path(termite_tui.__file__).parent / "py.typed").is_file(), "py.typed is not installed"


class Clicks(App):
    ENABLE_COMMAND_PALETTE = False

    def compose(self):
        yield Label("0", id="count")
        yield Button("+", id="add")

    @on(Button.Pressed, "#add")
    def add(self):
        label = self.query_one("#count", Label)
        label.update(str(int(label.renderable) + 1))


app = Clicks()
with app.headless(size=(12, 3)) as pilot:
    pilot.press("enter", "enter")
    assert pilot.screen_text().startswith("2"), pilot.screen_text()
print("termite_tui.app: compose, @on and a keyed update work from the installed wheel")
EOF
