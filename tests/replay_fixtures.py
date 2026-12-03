"""Replay shared fixtures through the native Rust dashboard consumer.

Usage: python3 tests/replay_fixtures.py BINARY [FIXTURE ...]

BINARY is a built `dashboard_replay` example. Without fixture names, every
fixture registered in tests/verify_workspace.py is replayed. This is the
quick native check; tests/verify-consumers.sh replays the same fixtures
through all six installed language APIs.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests"))

import verify_workspace  # noqa: E402


def registered_fixtures():
    source = (ROOT / "tests" / "verify_workspace.py").read_text()
    return re.findall(r'verify_replay\(stage, sys\.argv\[2\], "([^"]+)"', source)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__.strip())
    binary = str(Path(sys.argv[1]).resolve())
    names = sys.argv[2:] or registered_fixtures()
    verify_workspace.dashboard_consumers = lambda stage, lua: {"rust": [binary]}
    failed = 0
    for name in names:
        try:
            verify_workspace.verify_replay(str(ROOT), None, name)
        except Exception as error:  # report every fixture, then fail once
            failed += 1
            print(f"FAIL {name}: {error!r}"[:400])
    print(f"{len(names) - failed} passed, {failed} failed of {len(names)} fixtures")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
