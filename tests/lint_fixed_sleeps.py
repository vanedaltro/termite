#!/usr/bin/env python3
"""Reject fixed sleeps added to tests.

    python3 tests/lint_fixed_sleeps.py [BASE]      # default BASE: origin/main
    python3 tests/lint_fixed_sleeps.py --self-test

A test that sleeps a fixed time and then expects asynchronous work to be done
passes on a fast machine and flakes on a loaded CI runner. Wait for the
condition instead, with a generous deadline. This lint looks only at lines
added since BASE (committed, staged and unstaged) in test code: `tests/`,
`crates/*/tests/`, `bindings/*/tests/`, Go `_test.go` files, Python `test_*.py`
files and Rust `#[cfg(test)]` modules are not distinguished from library code,
so Rust sources under `src/` are skipped.

A line that sleeps on purpose, such as the short pause between checks inside a
condition-polling loop, carries the marker `allow-sleep` in a comment on the
same line, with the reason.
"""

import re
import subprocess
import sys

PATTERNS = [
    re.compile(r"\btime\.sleep\s*\("),
    re.compile(r"\basyncio\.sleep\s*\("),
    re.compile(r"\bthread::sleep\s*\("),
    re.compile(r"\btokio::time::sleep\s*\("),
    re.compile(r"\btime\.Sleep\s*\("),
    re.compile(r"\b(?:nanosleep|usleep|Sleep)\s*\("),
    re.compile(r"\bsetTimeout\s*\("),
    re.compile(r"\bwaitForTimeout\s*\("),
    re.compile(r"(?:^|[;&|]\s*)sleep\s+[0-9.]+"),
]
MARKER = "allow-sleep"


def is_test_path(path):
    if path.startswith("fuzz/") or path == "tests/lint_fixed_sleeps.py":
        return False
    return (
        path.startswith("tests/")
        or re.match(r"(crates|bindings)/[^/]+/tests/", path) is not None
        or path.endswith("_test.go")
        or re.search(r"(^|/)test_[^/]*\.py$", path) is not None
    )


def offending(line):
    if MARKER in line:
        return False
    return any(pattern.search(line) for pattern in PATTERNS)


def added_lines(base):
    """(path, line number, text) for every line added since `base`."""
    diff = subprocess.run(
        ["git", "diff", "--unified=0", "--no-color", "--no-ext-diff", base, "--"],
        capture_output=True, text=True, check=True,
    ).stdout
    untracked = subprocess.run(
        ["git", "ls-files", "--others", "--exclude-standard"],
        capture_output=True, text=True, check=True,
    ).stdout.split()
    path, number = None, 0
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@"):
            number = int(re.search(r"\+(\d+)", line).group(1))
        elif line.startswith("+") and path:
            yield path, number, line[1:]
            number += 1
    for path in untracked:
        try:
            with open(path, encoding="utf-8") as handle:
                for number, text in enumerate(handle, 1):
                    yield path, number, text.rstrip("\n")
        except (UnicodeDecodeError, IsADirectoryError, FileNotFoundError):
            continue


def self_test():
    assert offending("    time.sleep(0.5)")
    assert offending("std::thread::sleep(Duration::from_millis(50));")
    assert offending("await new Promise((r) => setTimeout(r, 1000));")
    assert offending("sleep 2")
    assert offending("time.Sleep(100 * time.Millisecond)")
    assert not offending("    time.sleep(0.05)  # allow-sleep: poll interval inside wait_until")
    assert not offending("deadline = time.monotonic() + 30")
    assert is_test_path("tests/verify_transport.py")
    assert is_test_path("crates/termite/tests/tokio_events.rs")
    assert is_test_path("bindings/go/tui/app_test.go")
    assert not is_test_path("crates/termite/src/lib.rs")
    print("lint_fixed_sleeps: self-test passed")


def main():
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return
    base = sys.argv[1] if len(sys.argv) > 1 else "origin/main"
    merge_base = subprocess.run(["git", "merge-base", base, "HEAD"], capture_output=True,
                                text=True, check=True).stdout.strip()
    findings = [(path, number, text) for path, number, text in added_lines(merge_base)
                if is_test_path(path) and offending(text)]
    for path, number, text in findings:
        print(f"{path}:{number}: fixed sleep in a test: {text.strip()}")
    if findings:
        print(f"\n{len(findings)} fixed sleep(s) added since {base}. Wait for a condition with a "
              f"deadline instead, or mark a deliberate pause with '{MARKER}' and the reason.")
        sys.exit(1)
    print(f"No fixed sleeps added to tests since {base}")


if __name__ == "__main__":
    main()
