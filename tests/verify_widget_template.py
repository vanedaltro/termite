"""Instantiate templates/termite-widget out of tree and run its checks.

Usage: python3 tests/verify_widget_template.py [--name termite-widget-sample]
       [--widget sample] [--keep DIR]

The template is a cargo-generate template. This check does what
`cargo generate` does for the template's placeholders without needing
cargo-generate: it copies the template to a temporary directory outside the
repository, expands `{{project-name}}`, `{{crate_name}}`, `{{widget_name}}`
and `{{widget_name | pascal_case}}`, drops the `{% raw %}` markers and
cargo-generate.toml, and points the `termite-tui` dependency at this
checkout's crates/termite. It then runs `cargo fmt --check`, `cargo clippy
-D warnings` and `cargo test` there with CI=true, so a snapshot the template
does not ship fails the run. CARGO_TARGET_DIR is honoured.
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
TEMPLATE = ROOT / "templates" / "termite-widget"
PLACEHOLDER = re.compile(r"\{\{\s*([a-z_-]+)\s*(?:\|\s*([a-z_]+)\s*)?\}\}")
TEXT_SUFFIXES = {".rs", ".toml", ".md", ".yml", ".snap", ""}


def pascal_case(name):
    return "".join(part[:1].upper() + part[1:] for part in re.split(r"[-_]", name) if part)


def expand(text, values):
    def replace(match):
        name, filter_name = match.group(1), match.group(2)
        if name not in values:
            raise SystemExit(f"unknown placeholder {match.group(0)!r}")
        value = values[name]
        if filter_name == "pascal_case":
            return pascal_case(value)
        if filter_name is not None:
            raise SystemExit(f"unsupported filter {filter_name!r}")
        return value

    raw = re.compile(r"\{% raw %\}(.*?)\{% endraw %\}", re.S)
    pieces, last = [], 0
    for match in raw.finditer(text):
        pieces.append(PLACEHOLDER.sub(replace, text[last:match.start()]))
        pieces.append(match.group(1))
        last = match.end()
    pieces.append(PLACEHOLDER.sub(replace, text[last:]))
    return "".join(pieces)


def instantiate(destination, project, widget):
    values = {"project-name": project, "crate_name": project.replace("-", "_"),
              "widget_name": widget}
    shutil.copytree(TEMPLATE, destination, ignore=shutil.ignore_patterns("cargo-generate.toml"))
    for path in destination.rglob("*"):
        if path.is_file() and path.suffix in TEXT_SUFFIXES:
            path.write_text(expand(path.read_text(encoding="utf-8"), values), encoding="utf-8")
    manifest = destination / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    local = (ROOT / "crates" / "termite").as_posix()
    text, count = re.subn(r'^termite-tui = "[^"]+"$', f'termite-tui = {{ path = "{local}" }}',
                          text, flags=re.M)
    assert count == 1, "the template's manifest must name termite-tui once"
    manifest.write_text(text, encoding="utf-8")
    # Start from this repository's lockfile so the run resolves the same
    # dependency versions as Termite's own CI; Cargo adds the new package.
    shutil.copy(ROOT / "Cargo.lock", destination / "Cargo.lock")
    def unexpanded(path):
        text = path.read_text(encoding="utf-8", errors="ignore")
        return PLACEHOLDER.search(text) is not None or "{%" in text

    leftovers = [str(path) for path in destination.rglob("*") if path.is_file() and unexpanded(path)]
    assert not leftovers, f"unexpanded placeholders in {leftovers}"


def run(command, cwd):
    print("+", " ".join(command), flush=True)
    environment = dict(os.environ, CI="true")
    subprocess.run(command, cwd=cwd, env=environment, check=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--name", default="termite-widget-sample")
    parser.add_argument("--widget", default="sample")
    parser.add_argument("--keep", type=Path, help="instantiate here and keep the result")
    arguments = parser.parse_args()
    assert arguments.name.startswith("termite-widget-"), "widget crates are named termite-widget-*"
    assert re.fullmatch(r"[a-z][a-z0-9_-]{0,63}", arguments.widget), "invalid widget type name"
    parent = arguments.keep or Path(tempfile.mkdtemp(prefix="termite-widget-template-"))
    destination = parent / arguments.name
    if destination.exists():
        shutil.rmtree(destination)
    # The copy must not sit inside this repository's Cargo workspace.
    assert ROOT not in destination.resolve().parents, "instantiate the template out of tree"
    try:
        instantiate(destination, arguments.name, arguments.widget)
        run(["cargo", "fmt", "--", "--check"], destination)
        run(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"], destination)
        run(["cargo", "test", "--all-targets"], destination)
    finally:
        if arguments.keep is None:
            shutil.rmtree(parent, ignore_errors=True)
    print(f"the widget template passes as the out-of-tree crate {arguments.name}")


if __name__ == "__main__":
    sys.exit(main())
