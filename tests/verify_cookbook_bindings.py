#!/usr/bin/env python3
"""Check the Python and Go cookbook starters against this checkout's library.

    cargo build --locked -p termite-tui-ffi
    python3 tests/verify_cookbook_bindings.py [--python-only | --go-only] [--race]

For every directory under cookbook/python/ it checks the starter's layout (an
app file named after the directory, a README.md and a test_<name>.py), that
the app's PEP 723 inline metadata lets `pipx run` install it (requires-python
and a termite-tui dependency), and runs the headless test with the local
library (TERMITE_LIBRARY and PYTHONPATH=bindings/python), not a published
wheel.

For every module under cookbook/go/ it checks the layout (main.go,
main_test.go, README.md), that go.mod requires the bindings module and
replaces it with this checkout, and runs `go vet` and `go test` with cgo
pointed at the local library. `--race` adds the race detector to the tests.
GO chooses the Go command (default: target/toolchains/go/bin/go when present,
else go on PATH); Go is skipped with a note when it is not installed.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Dict, List

ROOT = Path(__file__).resolve().parent.parent
BINDINGS_MODULE = "github.com/vanedaltro/termite/bindings/go"
# The PEP 723 reference expression for an inline metadata block.
METADATA = re.compile(
    r"(?m)^# /// (?P<type>[a-zA-Z0-9-]+)$\s(?P<content>(^#(| .*)$\s)+)^# ///$")


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    sys.exit(1)


def target_dir() -> Path:
    output = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=ROOT,
        capture_output=True, text=True, check=True).stdout
    return Path(json.loads(output)["target_directory"]) / "debug"


def library(debug: Path) -> Path:
    name = {"Darwin": "libtermite_ffi.dylib", "Windows": "termite_ffi.dll"}.get(
        platform.system(), "libtermite_ffi.so")
    path = debug / name
    if not path.exists():
        fail(f"{path} is missing: run `cargo build --locked -p termite-tui-ffi` first")
    return path


def script_metadata(source: str) -> str:
    """Return the TOML text of the file's `script` metadata block."""
    blocks = [match for match in METADATA.finditer(source) if match.group("type") == "script"]
    if len(blocks) != 1:
        raise ValueError(f"expected one `# /// script` block, found {len(blocks)}")
    return "".join(line[2:] if line.startswith("# ") else line[1:]
                   for line in blocks[0].group("content").splitlines(keepends=True))


def check_metadata(path: Path) -> None:
    toml = script_metadata(path.read_text(encoding="utf-8"))
    try:
        import tomllib  # Python 3.11 and later
    except ImportError:
        tomllib = None  # type: ignore[assignment]
    if tomllib is not None:
        data = tomllib.loads(toml)
        dependencies = data.get("dependencies", [])
        requires = data.get("requires-python", "")
    else:  # Older Pythons: the same checks on the text.
        dependencies = re.findall(r'"([^"]+)"', toml.split("dependencies", 1)[-1])
        found = re.search(r'requires-python\s*=\s*"([^"]+)"', toml)
        requires = found.group(1) if found else ""
    if not any(re.fullmatch(r"termite-tui\s*>=\s*1\.0(\.\d+)?", d) for d in dependencies):
        fail(f"{path}: the script metadata must depend on termite-tui>=1.0, has {dependencies}")
    if requires != ">=3.11":
        fail(f"{path}: requires-python must be '>=3.11' (the package's floor), is {requires!r}")


def python_starters(lib: Path) -> int:
    starters = sorted(p for p in (ROOT / "cookbook" / "python").iterdir() if p.is_dir())
    if not starters:
        fail("no Python starters under cookbook/python")
    environment = dict(os.environ, TERMITE_LIBRARY=str(lib),
                       PYTHONPATH=str(ROOT / "bindings" / "python"))
    for starter in starters:
        name = starter.name
        app, test, readme = starter / f"{name}.py", starter / f"test_{name}.py", starter / "README.md"
        for path in (app, test, readme):
            if not path.is_file():
                fail(f"{path.relative_to(ROOT)} is missing")
        check_metadata(app)
        print(f"== python {name}", flush=True)
        subprocess.run([sys.executable, test.name], cwd=starter, env=environment, check=True)
    return len(starters)


def go_command() -> str:
    local = ROOT / "target" / "toolchains" / "go" / "bin" / "go"
    return os.environ.get("GO") or (str(local) if local.exists() else "go")


def go_starters(lib: Path, race: bool) -> int:
    go = go_command()
    if shutil.which(go) is None:
        print("Go is not installed; skipping the Go cookbook starters (set GO)")
        return 0
    modules = sorted(p for p in (ROOT / "cookbook" / "go").iterdir() if (p / "go.mod").is_file())
    if not modules:
        fail("no Go modules under cookbook/go")
    debug = lib.parent
    include = ROOT / "crates" / "termite-ffi" / "include"
    environment: Dict[str, str] = dict(os.environ, CGO_ENABLED="1",
                                       CGO_CFLAGS=f"-I{include.as_posix()}")
    if platform.system() == "Windows":
        # MinGW-w64 links termite_ffi.dll directly; test binaries find it on PATH.
        environment["CGO_LDFLAGS"] = f"-L{debug.as_posix()}"
        environment["PATH"] = f"{debug}{os.pathsep}{environment.get('PATH', '')}"
    else:
        environment["CGO_LDFLAGS"] = f"-L{debug} -Wl,-rpath,{debug}"
    for module in modules:
        name = module.name
        for file in ("main.go", "main_test.go", "README.md"):
            if not (module / file).is_file():
                fail(f"cookbook/go/{name}/{file} is missing")
        go_mod = (module / "go.mod").read_text(encoding="utf-8")
        if not re.search(rf"^require {re.escape(BINDINGS_MODULE)} v\S+$", go_mod, re.M):
            fail(f"cookbook/go/{name}/go.mod must require {BINDINGS_MODULE}")
        if not re.search(rf"^replace {re.escape(BINDINGS_MODULE)} => \.\./\.\./\.\./bindings/go$",
                         go_mod, re.M):
            fail(f"cookbook/go/{name}/go.mod must replace {BINDINGS_MODULE} with ../../../bindings/go")
        print(f"== go {name}", flush=True)
        test: List[str] = [go, "test", "-count=1"] + (["-race"] if race else []) + ["./..."]
        for command in ([go, "vet", "./..."], test):
            subprocess.run(command, cwd=module, env=environment, check=True)
    return len(modules)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    only = parser.add_mutually_exclusive_group()
    only.add_argument("--python-only", action="store_true")
    only.add_argument("--go-only", action="store_true")
    parser.add_argument("--race", action="store_true", help="run the Go tests with -race")
    args = parser.parse_args()
    lib = library(target_dir())
    python = 0 if args.go_only else python_starters(lib)
    go = 0 if args.python_only else go_starters(lib, args.race)
    print(f"cookbook: {python} Python and {go} Go starters passed")


if __name__ == "__main__":
    main()
