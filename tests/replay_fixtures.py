"""Replay shared fixtures through the native Rust dashboard consumer.

Usage: python3 tests/replay_fixtures.py BINARY [--consumer NAME=COMMAND ...] [FIXTURE ...]

BINARY is a built `dashboard_replay` example. Without fixture names, every
fixture registered in tests/verify_workspace.py is replayed. This is the
quick native check; tests/verify-consumers.sh replays the same fixtures
through all six installed language APIs.

Each `--consumer` adds another dashboard consumer, such as a built
examples/c/dashboard.c, whose replies must match the native ones. COMMAND is
split like a POSIX shell command line, so use forward slashes in paths.
"""

import re
import shlex
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests"))

# The verifier modules also hold PTY checks that import POSIX-only modules.
# Replay needs none of them, so stand in empty modules on Windows.
if sys.platform == "win32":
    import types

    for _posix in ("fcntl", "pty", "termios"):
        sys.modules.setdefault(_posix, types.ModuleType(_posix))

import verify_workspace  # noqa: E402


def registered_fixtures():
    source = (ROOT / "tests" / "verify_workspace.py").read_text()
    return re.findall(r'verify_replay\(stage, sys\.argv\[2\], "([^"]+)"', source)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__.strip())
    consumers = {"rust": [str(Path(sys.argv[1]).resolve())]}
    arguments = sys.argv[2:]
    names = []
    while arguments:
        argument = arguments.pop(0)
        if argument == "--consumer" and arguments:
            name, _, command = arguments.pop(0).partition("=")
            if not name or not command:
                sys.exit("--consumer takes NAME=COMMAND")
            program, *rest = shlex.split(command)
            if Path(program).is_file():
                program = str(Path(program).resolve())
            consumers[name] = [program, *rest]
        else:
            names.append(argument)
    names = names or registered_fixtures()
    verify_workspace.dashboard_consumers = lambda stage, lua: consumers
    failed = 0
    for name in names:
        try:
            # Frame timings differ between consumers (the devtools fixture).
            verify_workspace.verify_replay(str(ROOT), None, name, volatile={"render_us"})
        except Exception as error:  # report every fixture, then fail once
            failed += 1
            print(f"FAIL {name}: {error!r}"[:400])
    print(f"{len(names) - failed} passed, {failed} failed of {len(names)} fixtures")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
