"""Check that each README code snippet is byte-for-byte the file it names.

A snippet is a fenced code block directly after a marker comment:

    <!-- snippet: examples/python/quickstart.py -->
    ```python
    ...file contents...
    ```

Usage: python3 tests/verify_readme_snippets.py [repository root]
"""

from pathlib import Path
import difflib
import re
import sys

# Snippets the README must keep. Their files are built and run by
# tests/verify-consumers.sh, so a snippet that matches its file still works.
REQUIRED = (
    "crates/termite/examples/quickstart.rs",
    "examples/python/quickstart.py",
    "bindings/go/examples/quickstart/main.go",
    "examples/cpp/quickstart.cpp",
    "examples/lua/quickstart.lua",
    "examples/c/quickstart.c",
)
MARKER = re.compile(r"^<!-- snippet: (\S+) -->\n```[\w+-]*\n", re.MULTILINE)


def snippets(readme):
    for match in MARKER.finditer(readme):
        line = readme.count("\n", 0, match.start()) + 1
        close = readme.find("\n```\n", match.end() - 1)
        if close < 0:
            yield match.group(1), line, None
        else:
            yield match.group(1), line, readme[match.end():close + 1]


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent.parent).resolve()
    readme = (root / "README.md").read_text(encoding="utf-8")
    failures, seen = [], set()
    for path, line, body in snippets(readme):
        seen.add(path)
        where = f"README.md:{line}: snippet for {path}"
        source = root / path
        if body is None:
            failures.append(f"{where} has no closing ``` fence")
        elif not source.is_file():
            failures.append(f"{where} names a file that does not exist")
        else:
            expected = source.read_text(encoding="utf-8")
            if body != expected:
                diff = difflib.unified_diff(
                    expected.splitlines(keepends=True), body.splitlines(keepends=True),
                    fromfile=path, tofile=f"README.md (line {line})")
                failures.append(f"{where} differs from the file:\n" + "".join(diff).rstrip())
    for path in REQUIRED:
        if path not in seen:
            failures.append(f"README.md has no `<!-- snippet: {path} -->` block")
    if failures:
        print("README snippets are out of sync. Copy each file into README.md verbatim:",
              file=sys.stderr)
        for failure in failures:
            print(f"\n{failure}", file=sys.stderr)
        sys.exit(1)
    print(f"README snippets: {len(seen)} blocks match their source files")


if __name__ == "__main__":
    main()
