"""Instantiate the Rust cookbook starters out of tree and run their checks.

Usage: python3 tests/verify_cookbook.py [--only NAME ...] [--keep DIR] [--record]

Every directory in cookbook/rust with a cargo-generate.toml is a
cargo-generate template. Like tests/verify_widget_template.py, this check
does what `cargo generate` does without needing cargo-generate: it copies
each starter to a temporary directory outside the repository, expands
`{{project-name}}` and `{{crate_name}}`, drops cargo-generate.toml, points
the `termite-tui` dependency at this checkout's crates/termite and starts
from this repository's Cargo.lock. It then runs `cargo fmt --check`,
`cargo clippy -D warnings` and `cargo test` there with CI=true, so a
snapshot a starter does not ship fails the run; to prove it, the check
removes one snapshot from each copy and requires the tests to fail.

The starters share one Cargo target directory (CARGO_TARGET_DIR when set,
otherwise one inside the temporary directory), so Termite compiles once.

It also checks that each starter has a README and a CI workflow, and that
docs/cookbook.md documents every starter and names no missing one.

--record runs the tests without CI and with TERMITE_UPDATE_SNAPSHOTS=1 and
copies the recorded snapshots back into the starters, for review.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COOKBOOK = ROOT / "cookbook" / "rust"
GUIDE = ROOT / "docs" / "cookbook.md"
PLACEHOLDER = re.compile(r"\{\{\s*([a-z_-]+)\s*\}\}")
TEXT_SUFFIXES = {".rs", ".toml", ".md", ".yml", ".snap", ".log", ".txt", ""}


def starters():
    return sorted(path.parent.name for path in COOKBOOK.glob("*/cargo-generate.toml"))


def check_layout(names, recording):
    for name in names:
        starter = COOKBOOK / name
        for required in ["README.md", "Cargo.toml", "src/lib.rs", "src/main.rs",
                         ".github/workflows/ci.yml"]:
            assert (starter / required).is_file(), f"{name} has no {required}"
        assert recording or list((starter / "tests" / "snapshots").glob("*.snap")), \
            f"{name} ships no snapshots"
        readme = (starter / "README.md").read_text(encoding="utf-8")
        assert f"cookbook/rust/{name}" in readme, f"{name}/README.md shows no cargo generate command"
    if recording:
        return
    guide = GUIDE.read_text(encoding="utf-8")
    documented = set(re.findall(r"cookbook/rust/([a-z0-9-]+)", guide))
    missing = set(names) - documented
    assert not missing, f"docs/cookbook.md does not document {sorted(missing)}"
    unknown = documented - set(starters())
    assert not unknown, f"docs/cookbook.md names missing starters {sorted(unknown)}"


def instantiate(name, destination):
    project = f"my-{name}"
    values = {"project-name": project, "crate_name": project.replace("-", "_")}
    shutil.copytree(COOKBOOK / name, destination,
                    ignore=shutil.ignore_patterns("cargo-generate.toml", "target", "*.snap.new",
                                                  "*.diff.html"))

    def replace(match):
        if match.group(1) not in values:
            raise SystemExit(f"{name}: unknown placeholder {match.group(0)!r}")
        return values[match.group(1)]

    for path in destination.rglob("*"):
        if path.is_file() and path.suffix in TEXT_SUFFIXES:
            text = path.read_text(encoding="utf-8")
            raw = re.compile(r"\{% raw %\}(.*?)\{% endraw %\}", re.S)
            pieces, last = [], 0
            for match in raw.finditer(text):
                pieces.append(PLACEHOLDER.sub(replace, text[last:match.start()]))
                pieces.append(match.group(1))
                last = match.end()
            pieces.append(PLACEHOLDER.sub(replace, text[last:]))
            path.write_text("".join(pieces), encoding="utf-8")
    manifest = destination / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    local = (ROOT / "crates" / "termite").as_posix()
    text, count = re.subn(r'^termite-tui = "[^"]+"$', f'termite-tui = {{ path = "{local}" }}',
                          text, flags=re.M)
    assert count == 1, f"{name}: the manifest must name termite-tui once"
    manifest.write_text(text, encoding="utf-8")
    shutil.copy(ROOT / "Cargo.lock", destination / "Cargo.lock")
    def unexpanded(path):
        text = path.read_text(encoding="utf-8", errors="ignore")
        return PLACEHOLDER.search(text) is not None or "{%" in text

    leftovers = [str(path) for path in destination.rglob("*") if path.is_file() and unexpanded(path)]
    assert not leftovers, f"unexpanded placeholders in {leftovers}"


def require_snapshots(destination, environment):
    """With CI set, a test whose snapshot is missing must fail, not record it."""
    snapshots = sorted((destination / "tests" / "snapshots").glob("*.snap"))
    removed = snapshots[0]
    kept = removed.read_bytes()
    removed.unlink()
    try:
        result = subprocess.run(["cargo", "test", "--test", "app"], cwd=destination,
                                env=environment, capture_output=True, text=True)
        assert result.returncode != 0, f"{destination.name} passed without {removed.name}"
        assert not removed.exists(), f"{destination.name} recorded {removed.name} under CI"
    finally:
        removed.write_bytes(kept)
    print(f"  a missing {removed.name} fails the tests under CI", flush=True)


def run(command, cwd, environment):
    print("+", " ".join(command), f"({cwd.name})", flush=True)
    subprocess.run(command, cwd=cwd, env=environment, check=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", action="append", help="check only this starter (repeatable)")
    parser.add_argument("--keep", type=Path, help="instantiate here and keep the result")
    parser.add_argument("--record", action="store_true",
                        help="record snapshots and copy them back into the starters")
    arguments = parser.parse_args()
    names = arguments.only or starters()
    unknown = set(names) - set(starters())
    assert not unknown, f"no such starters: {sorted(unknown)}"
    check_layout(names, arguments.record)

    parent = arguments.keep or Path(tempfile.mkdtemp(prefix="termite-cookbook-"))
    parent.mkdir(parents=True, exist_ok=True)
    assert ROOT not in parent.resolve().parents, "instantiate the starters out of tree"
    environment = dict(os.environ)
    environment.setdefault("CARGO_TARGET_DIR", str(parent / "target"))
    if arguments.record:
        environment.pop("CI", None)
        environment["TERMITE_UPDATE_SNAPSHOTS"] = "1"
    else:
        environment["CI"] = "true"
    try:
        for name in names:
            destination = parent / f"my-{name}"
            if destination.exists():
                shutil.rmtree(destination)
            instantiate(name, destination)
            run(["cargo", "fmt", "--", "--check"], destination, environment)
            run(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"], destination,
                environment)
            recorded = destination / "tests" / "snapshots"
            if arguments.record:
                # Record every snapshot afresh so renamed tests leave none behind.
                for snapshot in recorded.glob("*.snap"):
                    snapshot.unlink()
            run(["cargo", "test", "--all-targets"], destination, environment)
            if arguments.record:
                target = COOKBOOK / name / "tests" / "snapshots"
                for snapshot in target.glob("*.snap"):
                    snapshot.unlink()
                for snapshot in recorded.glob("*.snap"):
                    shutil.copy(snapshot, target / snapshot.name)
            else:
                require_snapshots(destination, environment)
            print(f"the {name} starter passes as the out-of-tree crate my-{name}", flush=True)
    finally:
        if arguments.keep is None:
            shutil.rmtree(parent, ignore_errors=True)
    print(f"{len(names)} cookbook starter(s) pass out of tree")


if __name__ == "__main__":
    sys.exit(main())
