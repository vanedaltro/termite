"""Check that the published packages share one version and print it.

The published crates (termite-render, termite-tui, termite-tui-ffi), the
Python package (bindings/python/pyproject.toml) and its `__version__`
(bindings/python/termite_tui/__init__.py) must all carry the same
version. Python spells a prerelease the PEP 440 way, so the crates'
1.0.0-rc.1 is 1.0.0rc1 there. Exits non-zero, naming each version, when
they differ.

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
PRERELEASE = {"alpha": "a", "beta": "b", "rc": "rc"}


def pep440(version):
    """1.0.0-rc.1 as Python spells it (1.0.0rc1); X.Y.Z is unchanged."""
    match = re.fullmatch(r"(\d+\.\d+\.\d+)(?:-(alpha|beta|rc)\.(\d+))?", version)
    if match is None:
        return version
    base, kind, number = match.groups()
    return base if kind is None else f"{base}{PRERELEASE[kind]}{number}"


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
    python = {"termite-tui (PyPI)": python_version(root / "bindings/python/pyproject.toml")}
    module = (root / "bindings/python/termite_tui/__init__.py").read_text(encoding="utf-8")
    match = re.search(r'^__version__ = "([^"]+)"$', module, re.M)
    if match is None:
        raise SystemExit("bindings/python/termite_tui/__init__.py: no __version__")
    python["termite_tui.__version__"] = match.group(1)
    crate_versions = set(versions.values())
    if len(crate_versions) != 1 or set(python.values()) != {pep440(v) for v in crate_versions}:
        listing = ", ".join(f"{name} {version}" for name, version in {**versions, **python}.items())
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
