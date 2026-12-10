#!/usr/bin/env python3
"""Check the public API of every language against committed snapshots.

The snapshots under tests/public-api/ and crates/termite-ffi/termite.symbols
record the public surface that the stability policy (docs/stability.md)
freezes. A pull request that changes the surface must update them, so the
change shows up in review. During the 1.0 release candidate cycle any
difference is a release blocker.

    python3 tests/verify_api_drift.py [--update] [rust|python|go|c ...]

With no surface named, every surface is checked. ``--update`` rewrites the
snapshots instead of comparing them (``just api-snapshots``).

* rust: ``cargo public-api`` (pinned below) lists termite-tui and
  termite-render with their default features and with every feature. It
  needs the pinned nightly toolchain, because it reads rustdoc's JSON.
* python: the names in each public module's ``__all__`` with their
  signatures, read with inspect the way the website's reference does
  (site/apiref.py). Importing termite_tui does not load the native library.
* go: the exported declarations of the Go packages, from site/godoc (which
  always reads them for linux/amd64 with cgo, so the host does not matter).
* c: the exported functions of termite.h, compared with
  crates/termite-ffi/termite.symbols and with the ``#[unsafe(no_mangle)]``
  functions of crates/termite-ffi/src/lib.rs. ``--library PATH`` also
  compares the symbols a built library exports.
* bindings: the header-only C authoring and C++ headers (headers.txt, read
  like the website's reference), the Lua module and termite_authoring
  (lua.txt), and binding-exports.txt, the termite.h exports that the C++,
  Lua, Python and Go bindings do not wrap. A new export lands there for
  every binding, so leaving one unwrapped is a reviewed decision (API-27).
* exhaustive: the non_exhaustive rule (API-01). Every public enum, and every
  public struct with a public field, in the Rust snapshots is either
  ``#[non_exhaustive]`` or listed in tests/public-api/exhaustive.txt. It
  runs with rust, or alone on the committed snapshots (no toolchain needed).
"""

from __future__ import annotations

import argparse
import difflib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Callable, Dict, List, Optional, Sequence, Tuple

ROOT = Path(__file__).resolve().parent.parent
SNAPSHOTS = ROOT / "tests/public-api"
SYMBOLS = ROOT / "crates/termite-ffi/termite.symbols"
HEADER = ROOT / "crates/termite-ffi/include/termite.h"
FFI_SOURCE = ROOT / "crates/termite-ffi/src/lib.rs"

# Pinned so the snapshot format cannot change unannounced. Bump both together
# (and the CI job in .github/workflows/foundation.yml), then regenerate.
PUBLIC_API_VERSION = "0.53.0"
PUBLIC_API_TOOLCHAIN = os.environ.get("PUBLIC_API_TOOLCHAIN", "nightly-2026-12-06")

# (snapshot file, package, extra cargo public-api arguments)
RUST_SNAPSHOTS: List[Tuple[str, str, List[str]]] = [
    ("termite-tui.txt", "termite-tui", []),
    ("termite-tui-all-features.txt", "termite-tui", ["--all-features"]),
    ("termite-render.txt", "termite-render", []),
    ("termite-render-all-features.txt", "termite-render", ["--all-features"]),
]

REGENERATE = "just api-snapshots"
HELP = f"""\
If the change is intended, regenerate the snapshots with `{REGENERATE}`
(or `python3 tests/verify_api_drift.py --update {{surface}}`), commit them,
and list the change in CHANGELOG.md: a removal or a changed signature is a
breaking change (docs/stability.md). During the 1.0 release candidate cycle
any difference is a release blocker."""


class DriftError(Exception):
    """A surface could not be read."""


# ─── Rust ──────────────────────────────────────────────────────────────────


def rust_surfaces() -> Dict[str, str]:
    cargo = shutil.which("cargo")
    if cargo is None:
        raise DriftError("cargo is not on PATH")
    env = dict(os.environ, RUSTUP_TOOLCHAIN=PUBLIC_API_TOOLCHAIN)
    version = subprocess.run([cargo, "public-api", "--version"], capture_output=True, text=True, env=env,
                             check=False)
    if version.returncode != 0:
        raise DriftError(f"cargo public-api is not installed; run "
                         f"`cargo install cargo-public-api --locked --version {PUBLIC_API_VERSION}`")
    found = version.stdout.split()[-1] if version.stdout.split() else "?"
    if found != PUBLIC_API_VERSION:
        raise DriftError(f"cargo public-api {found} is installed, but the snapshots are written by "
                         f"{PUBLIC_API_VERSION}; run "
                         f"`cargo install cargo-public-api --locked --version {PUBLIC_API_VERSION}`")
    out: Dict[str, str] = {}
    for name, package, extra in RUST_SNAPSHOTS:
        # Blanket impls (`impl<T> From<T> for T` and the like) are noise;
        # auto traits and derived impls are part of the surface.
        command = [cargo, "public-api", "--package", package, "--omit", "blanket-impls", *extra]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, env=env, check=False)
        if result.returncode != 0:
            raise DriftError(f"{' '.join(command[1:])} failed (toolchain {PUBLIC_API_TOOLCHAIN}):\n"
                             f"{result.stderr.strip()}")
        out[name] = result.stdout
    return out


# ─── Python and Go (through the website's reference reader) ───────────────


def _apiref():  # type: ignore[no-untyped-def]
    site = str(ROOT / "site")
    if site not in sys.path:
        sys.path.insert(0, site)
    import apiref  # type: ignore[import-not-found]
    return apiref


def _code_lines(code: str) -> List[str]:
    """Declaration code with runs of spaces collapsed, so alignment changes are not diffs."""
    lines = []
    for line in code.strip().splitlines():
        indent = "    " if line[:1].isspace() else ""
        line = re.sub(r"\s+", " ", line.strip())
        # Python 3.9 prints typing.Union where later versions print Union.
        line = re.sub(r"\btyping\.", "", line)
        # Doc comments inside a Go declaration are documentation, not API.
        if line.startswith("//") and "unexported fields" not in line:
            continue
        line = re.sub(r"\s*//.*$", "", line) if "//" in line and not line.startswith("//") else line
        if line:
            lines.append(indent + line)
    return lines


def _surface_lines(modules) -> List[str]:  # type: ignore[no-untyped-def]
    """One block per item: its kind and qualified name, then its declaration."""
    lines: List[str] = []
    for module in modules:
        lines.append(f"## {module.title}")
        for item in module.walk():
            lines.append(f"{item.kind} {module.title}::{item.name}")
            code = _code_lines(item.code) if item.code else []
            lines.extend("    " + line for line in code)
            for row_name, value, _ in item.rows:
                if not any(row_name in line for line in code):
                    lines.append(f"    | {row_name}" + (f" = {value}" if value else ""))
    return lines


def python_surfaces() -> Dict[str, str]:
    apiref = _apiref()
    try:
        modules = apiref.python_reference()
    except apiref.ApiReferenceError as error:
        raise DriftError(str(error)) from error
    return {"python.txt": "\n".join(_surface_lines(modules)) + "\n"}


def go_surfaces() -> Dict[str, str]:
    apiref = _apiref()
    go = apiref.find_go()
    if go is None:
        raise DriftError("no Go toolchain: set GO or put go on PATH")
    try:
        modules = apiref.go_reference(go)
    except apiref.ApiReferenceError as error:
        raise DriftError(str(error)) from error
    return {"go.txt": "\n".join(_surface_lines(modules)) + "\n"}


# ─── C ABI ─────────────────────────────────────────────────────────────────


def header_prototypes(text: str) -> List[str]:
    """Every exported function of termite.h as one normalized line."""
    text = re.sub(r"/\*.*?\*/", " ", text, flags=re.DOTALL)
    text = re.sub(r"//[^\n]*", " ", text)
    text = re.sub(r"^\s*#[^\n]*", " ", text, flags=re.MULTILINE)
    prototypes = []
    for match in re.finditer(r"([A-Za-z_][\w \t\n*]*?\b(termite_\w+)\s*\([^;{)]*\))\s*;", text):
        declaration = re.sub(r"\s+", " ", match.group(1)).strip()
        declaration = re.sub(r"\s*\*\s*", " *", declaration).replace("( ", "(")
        declaration = re.sub(r"^(?:typedef|extern)\s.*", "", declaration)
        if declaration:
            prototypes.append(declaration)
    return sorted(prototypes)


def exported_rust_functions(text: str) -> List[str]:
    attributes = r"(?:(?:#\[[^\]]*\]|//[^\n]*)\s*)*"
    return sorted(re.findall(r"#\[unsafe\(no_mangle\)\]\s*" + attributes
                             + r"pub\s+(?:unsafe\s+)?extern\s+\"C\"\s+fn\s+(\w+)", text))


def library_symbols(path: Path) -> List[str]:
    nm = shutil.which("nm")
    if nm is None:
        raise DriftError("nm is not on PATH")
    flags = ["-g", "-U"] if sys.platform == "darwin" else ["-D", "--defined-only"]
    result = subprocess.run([nm, *flags, str(path)], capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise DriftError(f"nm {path} failed:\n{result.stderr.strip()}")
    names = set()
    for line in result.stdout.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[1] in ("T", "t"):
            name = parts[2].lstrip("_") if sys.platform == "darwin" else parts[2]
            if name.startswith("termite_"):
                names.add(name)
    return sorted(names)


def c_surfaces() -> Dict[str, str]:
    return {"termite.symbols": "\n".join(header_prototypes(HEADER.read_text(encoding="utf-8"))) + "\n"}


def symbol_names(symbols_text: str) -> List[str]:
    names = []
    for line in symbols_text.splitlines():
        match = re.search(r"\b(termite_\w+)\(", line)
        if match:
            names.append(match.group(1))
    return sorted(names)


def check_c_exports(library: Optional[Path]) -> List[str]:
    """Problems that a snapshot diff alone does not explain."""
    problems = []
    declared = symbol_names(SYMBOLS.read_text(encoding="utf-8")) if SYMBOLS.exists() else []
    exported = exported_rust_functions(FFI_SOURCE.read_text(encoding="utf-8"))
    if declared != exported:
        problems.append("termite.h and crates/termite-ffi/src/lib.rs disagree on the exported functions:\n"
                        f"  only in termite.symbols: {sorted(set(declared) - set(exported))}\n"
                        f"  only in lib.rs: {sorted(set(exported) - set(declared))}")
    if library is not None:
        built = library_symbols(library)
        if built != declared:
            problems.append(f"{library} exports a different set of termite_* functions than termite.symbols:\n"
                            f"  missing from the library: {sorted(set(declared) - set(built))}\n"
                            f"  not in termite.symbols: {sorted(set(built) - set(declared))}")
    return problems


# ─── C authoring, C++ and Lua (API-06, API-27) ────────────────────────────

LUA_MODULE = ROOT / "bindings/lua/termite.c"
LUA_AUTHORING = ROOT / "bindings/lua/termite_authoring.lua"
# Where each binding calls the C ABI, and how a call to an export looks there.
BINDING_SOURCES: List[Tuple[str, List[str], str]] = [
    ("c++", ["bindings/cpp/termite.hpp"], r"\b{name}\("),
    ("lua", ["bindings/lua/termite.c"], r"\b{name}\("),
    ("python", ["bindings/python/termite_tui/__init__.py"], r"\b{name}\b"),
    ("go", ["bindings/go/*.go"], r"\bC\.{name}\("),
]


def header_surfaces() -> Dict[str, str]:
    """termite_authoring.h, termite.hpp and termite_authoring.hpp, read the way the website's reference does."""
    apiref = _apiref()
    try:
        modules = [module for module in apiref.c_reference() if module.title != "termite.h"]
    except apiref.ApiReferenceError as error:
        raise DriftError(str(error)) from error
    return {"headers.txt": "\n".join(_surface_lines(modules)) + "\n"}


def lua_surface_lines(module: str, authoring: str) -> List[str]:
    """The Lua module's functions, session methods and constants, and the termite_authoring functions."""
    tables = dict(re.findall(r"const luaL_Reg (\w+)\[\] = \{(.*?)\{NULL, NULL\}", module, re.DOTALL))
    if set(tables) != {"methods", "module"}:
        raise DriftError(f"{LUA_MODULE.relative_to(ROOT)}: expected the luaL_Reg tables methods and module")
    lines = ["## termite"]
    lines += [f"function termite.{name}" for name in sorted(re.findall(r'\{"(\w+)",', tables["module"]))]
    lines += [f"method session:{name}" for name in sorted(re.findall(r'\{"(\w+)",', tables["methods"]))]
    lines += [f"constant termite.{name}" for name in sorted(re.findall(r"CONSTANT\(([A-Z]\w*)\)", module))]
    metamethods = re.findall(r'lua_setfield\(lua, -2, "(__\w+)"\)', module)
    lines += [f"metamethod {name}" for name in sorted(set(metamethods))]
    lines.append("## termite_authoring")
    lines += [f"function termite_authoring.{name}({args})"
              for name, args in sorted(re.findall(r"^function authoring\.(\w+)\(([^)]*)\)", authoring, re.MULTILINE))]
    return lines


def binding_export_lines() -> List[str]:
    """Every termite.h export a binding does not call: the allowlist of known gaps (API-27)."""
    exports = symbol_names(SYMBOLS.read_text(encoding="utf-8"))
    lines = ["# The termite.h exports each binding does not wrap. A new export appears here",
             "# for every binding until it is wrapped, so a gap is a reviewed decision."]
    for binding, patterns, call in BINDING_SOURCES:
        text = "\n".join(path.read_text(encoding="utf-8") for pattern in patterns
                         for path in sorted(ROOT.glob(pattern)))
        lines += [f"{binding} {name}" for name in exports if not re.search(call.format(name=name), text)]
    return lines


def binding_surfaces() -> Dict[str, str]:
    surfaces = header_surfaces()
    surfaces["lua.txt"] = "\n".join(lua_surface_lines(LUA_MODULE.read_text(encoding="utf-8"),
                                                      LUA_AUTHORING.read_text(encoding="utf-8"))) + "\n"
    surfaces["binding-exports.txt"] = "\n".join(binding_export_lines()) + "\n"
    return surfaces


# ─── The non_exhaustive rule (API-01) ─────────────────────────────────────

EXHAUSTIVE = SNAPSHOTS / "exhaustive.txt"
EXHAUSTIVE_SOURCES = ["termite-tui-all-features.txt", "termite-render-all-features.txt"]


def exhaustive_types(snapshot: str) -> List[str]:
    """Public enums, and public structs with a public field, without #[non_exhaustive]."""
    lines = snapshot.splitlines()
    with_fields = set()
    for line in lines:
        match = re.match(r"pub ([\w:]+)::\w+: ", line)
        if match:
            with_fields.add(match.group(1))
    found = []
    for line in lines:
        match = re.match(r"(#\[non_exhaustive\] )?pub (enum|struct) ([\w:]+)", line)
        if match and not match.group(1) and (match.group(2) == "enum" or match.group(3) in with_fields):
            found.append(match.group(3))
    return found


def check_exhaustive(snapshots: Dict[str, str]) -> List[str]:
    allowed = set()
    for line in EXHAUSTIVE.read_text(encoding="utf-8").splitlines():
        path = line.split("#", 1)[0].strip()
        if path:
            allowed.add(path)
    found = set()
    for name in EXHAUSTIVE_SOURCES:
        text = snapshots.get(name)
        if text is None:
            text = (SNAPSHOTS / name).read_text(encoding="utf-8")
        found.update(exhaustive_types(text))
    problems = []
    new = sorted(found - allowed)
    if new:
        problems.append(
            "These public types can be matched exhaustively or built with a struct literal, so adding a\n"
            "variant or a field later is a breaking change (docs/stability.md, API-01):\n  "
            + "\n  ".join(new) + "\n"
            "Give each one #[non_exhaustive] (and a constructor or Default for a struct). Only a type that is\n"
            f"closed by definition may be listed in {EXHAUSTIVE.relative_to(ROOT)}, with its reason.")
    stale = sorted(allowed - found)
    if stale:
        problems.append(f"Remove these lines from {EXHAUSTIVE.relative_to(ROOT)}: the types are gone or are "
                        "#[non_exhaustive] now:\n  " + "\n  ".join(stale))
    return problems


# ─── Driver ────────────────────────────────────────────────────────────────


SURFACES: Dict[str, Callable[[], Dict[str, str]]] = {
    "rust": rust_surfaces,
    "python": python_surfaces,
    "go": go_surfaces,
    "c": c_surfaces,
    "bindings": binding_surfaces,
    # Reads the committed (or, with rust, the regenerated) Rust snapshots.
    "exhaustive": dict,
}


def snapshot_path(name: str) -> Path:
    return SYMBOLS if name == "termite.symbols" else SNAPSHOTS / name


def compare(surface: str, generated: Dict[str, str], update: bool) -> List[str]:
    failures = []
    for name, text in generated.items():
        path = snapshot_path(name)
        if update:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
            print(f"wrote {path.relative_to(ROOT)}")
            continue
        old = path.read_text(encoding="utf-8") if path.exists() else ""
        if old == text:
            print(f"{path.relative_to(ROOT)}: unchanged")
            continue
        diff = difflib.unified_diff(old.splitlines(), text.splitlines(), f"{path.relative_to(ROOT)} (committed)",
                                    f"{path.relative_to(ROOT)} (this tree)", lineterm="", n=3)
        lines = list(diff)
        shown = "\n".join(lines[:200]) + (f"\n... {len(lines) - 200} more lines" if len(lines) > 200 else "")
        failures.append(f"The {surface} public API differs from {path.relative_to(ROOT)}:\n{shown}\n\n"
                        + HELP.format(surface=surface))
    return failures


def main(argv: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("surfaces", nargs="*", metavar="surface", help="rust, python, go, c, bindings or exhaustive (default: all)")
    parser.add_argument("--update", action="store_true", help="rewrite the snapshots")
    parser.add_argument("--library", type=Path, help="a built termite_ffi library to compare with termite.symbols")
    args = parser.parse_args(argv)
    unknown = [name for name in args.surfaces if name not in SURFACES]
    if unknown:
        parser.error(f"unknown surface {', '.join(unknown)}; choose from {', '.join(SURFACES)}")
    chosen = args.surfaces or list(SURFACES)
    if "rust" in chosen and "exhaustive" in chosen:
        chosen.remove("exhaustive")  # the rust check runs it on the fresh snapshots
    failures: List[str] = []
    for surface in chosen:
        try:
            generated = SURFACES[surface]()
        except DriftError as error:
            failures.append(f"{surface}: {error}")
            continue
        failures += compare(surface, generated, args.update)
        if surface == "c":
            failures += check_c_exports(args.library)
        if surface in ("rust", "exhaustive"):
            failures += check_exhaustive(generated)
    if failures:
        print("\n\n".join(failures), file=sys.stderr)
        return 1
    if not args.update:
        print(f"public API unchanged: {', '.join(chosen)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
