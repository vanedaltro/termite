"""Check that the published packages share one version and print it.

The published crates (termite-render, termite-tui, termite-tui-ffi), the
Python package (bindings/python/pyproject.toml) and its `__version__`
(bindings/python/termite_tui/__init__.py) must all carry the same
version. Exits non-zero, naming each version, when they differ.

termite-render and termite-tui release in lockstep, so termite-tui must pin
termite-render exactly (`version = "=X.Y.Z"`, docs/stability.md); the check
also fails when that requirement is anything else.

Usage: python3 tests/verify_versions.py [repository root]
"""

from pathlib import Path
import json
import re
import subprocess
import sys

try:
    import tomllib
except ImportError:  # Python < 3.11
    tomllib = None

CRATES = ("termite-render", "termite-tui", "termite-tui-ffi")


def python_version(pyproject):
    text = pyproject.read_text(encoding="utf-8")
    if tomllib is not None:
        return tomllib.loads(text)["project"]["version"]
    section = None
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("["):
            section = line
        elif section == "[project]" and line.startswith("version"):
            return line.split("=", 1)[1].strip().strip('"')
    raise SystemExit(f"{pyproject}: no [project] version")


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent)
    metadata = json.loads(subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=root, check=True, capture_output=True, text=True).stdout)
    versions = {package["name"]: package["version"] for package in metadata["packages"]
                if package["name"] in CRATES}
    versions["termite-tui (PyPI)"] = python_version(root / "bindings/python/pyproject.toml")
    module = (root / "bindings/python/termite_tui/__init__.py").read_text(encoding="utf-8")
    match = re.search(r'^__version__ = "([^"]+)"$', module, re.M)
    if match is None:
        raise SystemExit("bindings/python/termite_tui/__init__.py: no __version__")
    versions["termite_tui.__version__"] = match.group(1)
    if len(set(versions.values())) != 1:
        listing = ", ".join(f"{name} {version}" for name, version in versions.items())
        print(f"package versions differ: {listing}", file=sys.stderr)
        return 1
    version = versions["termite-tui"]
    tui = next(package for package in metadata["packages"] if package["name"] == "termite-tui")
    pins = [dependency["req"] for dependency in tui["dependencies"]
            if dependency["name"] == "termite-render"]
    if not pins or any(pin != f"={version}" for pin in pins):
        print(f"termite-tui must pin termite-render exactly (\"={version}\"), found {pins}",
              file=sys.stderr)
        return 1
    print(version)
    return 0


if __name__ == "__main__":
    sys.exit(main())
