#!/usr/bin/env python3
"""Compile every code sample in the guides.

    python3 tests/verify_doc_samples.py [rust|go|c|cpp|python|lua|data ...]

Reads the fenced code blocks of docs/*.md, README.md and bindings/*/README.md
and type-checks each one against this checkout, without running it:

* rust: `cargo check` with every termite-tui feature;
* go: `go vet` against bindings/go (GO chooses the command, as in
  verify_cookbook_bindings.py);
* c, cpp: `cc`/`c++ -fsyntax-only` (CC and CXX override them);
* python: `mypy` 1.14 against bindings/python (MYPY overrides it);
* lua: `luac -p` (LUAC overrides it), which checks the syntax only, plus the
  `termite.*` and `authoring.*` names against tests/public-api/lua.txt;
* data: JSON and TOML blocks parse.

With no argument it checks all of them, and a missing tool is an error.

A guide often shows a fragment, so tests/doc-samples.toml supplies what the
page leaves out: imports, the enclosing function, stand-ins for the reader's
own code. Each `[[sample]]` names a page, a language and a text that only one
of its samples contains, and either a `wrap` template around `{sample}` or the
reason to `skip` it. A block without an entry must compile as it is. An entry
that matches no block, or several, is an error, so the file cannot go stale.
"""

from __future__ import annotations

import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import textwrap
import tomllib
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTEXTS = ROOT / "tests" / "doc-samples.toml"
OUT = ROOT / "target" / "doc-samples"
FENCE = re.compile(r"^(?P<indent> *)```(?P<lang>[\w+-]+)[^\n]*\n(?P<body>.*?)^ *```$", re.DOTALL | re.MULTILINE)
LANGUAGES = ("rust", "go", "c", "cpp", "python", "lua", "json", "toml")


@dataclass
class Sample:
    page: str
    line: int
    lang: str
    body: str
    code: str = ""
    skip: str = ""

    @property
    def where(self) -> str:
        return f"{self.page}:{self.line}"

    @property
    def stem(self) -> str:
        page = re.sub(r"\W+", "_", self.page.removesuffix(".md")).lower()
        return f"{page}_{self.line}"


def samples() -> list[Sample]:
    pages = [*sorted((ROOT / "docs").glob("*.md")), ROOT / "README.md",
             *sorted((ROOT / "bindings").glob("*/README.md"))]
    found = []
    for page in pages:
        text = page.read_text(encoding="utf-8")
        for block in FENCE.finditer(text):
            if block["lang"] in LANGUAGES:
                body = textwrap.dedent(block["body"])
                found.append(Sample(page.relative_to(ROOT).as_posix(),
                                    text.count("\n", 0, block.start()) + 1, block["lang"], body, body))
    return found


def apply_contexts(found: list[Sample]) -> list[str]:
    errors = []
    used: set[int] = set()
    for entry in tomllib.loads(CONTEXTS.read_text(encoding="utf-8")).get("sample", []):
        name = f"{CONTEXTS.name}: {entry['page']} {entry['lang']} {entry['contains']!r}"
        matches = [sample for sample in found if sample.page == entry["page"]
                   and sample.lang == entry["lang"] and entry["contains"] in sample.body]
        if len(matches) != 1:
            errors.append(f"{name} matches {len(matches)} samples, not one")
            continue
        sample = matches[0]
        if id(sample) in used:
            errors.append(f"{name} is a second entry for {sample.where}")
            continue
        used.add(id(sample))
        if ("skip" in entry) == ("wrap" in entry):
            errors.append(f"{name} needs either `wrap` or `skip`")
        elif "skip" in entry:
            sample.skip = entry["skip"]
        else:
            before, marker, after = entry["wrap"].partition("{sample}")
            if not marker:
                errors.append(f"{name}: `wrap` has no {{sample}}")
                continue
            # Keep the indentation of the marker, which Python needs.
            margin = before[before.rfind("\n") + 1:]
            body = sample.body.rstrip("\n")
            if margin.isspace():
                body = textwrap.indent(body, margin).removeprefix(margin)
            sample.code = before + body + after
    return errors


def fresh(name: str) -> Path:
    path = OUT / name
    shutil.rmtree(path, ignore_errors=True)
    path.mkdir(parents=True)
    return path


def run(command: list[str], cwd: Path = ROOT, **environment: str) -> bool:
    try:
        return subprocess.run(command, cwd=cwd, env={**os.environ, **environment}).returncode == 0
    except FileNotFoundError:
        print(f"error: {command[0]} is not installed", file=sys.stderr)
        return False


def check_rust(found: list[Sample]) -> bool:
    crate = fresh("rust")
    (crate / "src").mkdir()
    (crate / "Cargo.toml").write_text(textwrap.dedent(f"""\
        [package]
        name = "termite-doc-samples"
        version = "0.0.0"
        edition = "2024"
        publish = false

        [workspace]

        [dependencies]
        termite-tui = {{ path = {json.dumps(str(ROOT / "crates" / "termite"))}, features = ["browser", "tokio", "syntax"] }}
        termite-render = {{ path = {json.dumps(str(ROOT / "crates" / "termite-render"))} }}
        tokio = {{ version = "1.54", features = ["macros", "rt-multi-thread", "time"] }}
        """), encoding="utf-8")
    # Start from the workspace's lockfile, so the samples build with its versions.
    shutil.copy(ROOT / "Cargo.lock", crate / "Cargo.lock")
    allow = "#![allow(dead_code, unused, clippy::all)]\n"
    (crate / "src" / "lib.rs").write_text(
        allow + "".join(f"mod {sample.stem}; // {sample.where}\n" for sample in found), encoding="utf-8")
    for sample in found:
        (crate / "src" / f"{sample.stem}.rs").write_text(sample.code, encoding="utf-8")
    # --tests also checks the bodies of #[test] functions.
    return run(["cargo", "check", "--quiet", "--tests"], crate,
               CARGO_TARGET_DIR=os.environ.get("CARGO_TARGET_DIR", str(ROOT / "target")))


def check_go(found: list[Sample]) -> bool:
    local = ROOT / "target" / "toolchains" / "go" / "bin" / "go"
    go = os.environ.get("GO") or (str(local) if local.exists() else "go")
    module = fresh("go")
    bindings = "github.com/vanedaltro/termite/bindings/go"
    (module / "go.mod").write_text(
        f"module docsamples\n\ngo 1.24\n\nrequire {bindings} v0.0.0\n\n"
        f"replace {bindings} => {json.dumps(str(ROOT / 'bindings' / 'go'))}\n", encoding="utf-8")
    for sample in found:
        package = module / sample.stem
        package.mkdir()
        # The guides elide a function body as `{ ... }`.
        code = sample.code.replace("{ ... }", "{}")
        (package / "sample_test.go" if "*testing.T" in code else package / "sample.go").write_text(
            code, encoding="utf-8")
    include = (ROOT / "crates" / "termite-ffi" / "include").as_posix()
    return run([go, "vet", "./..."], module, CGO_ENABLED="1", CGO_CFLAGS=f"-I{include}", GOFLAGS="-mod=mod")


def check_native(found: list[Sample], lang: str) -> bool:
    directory = fresh(lang)
    compiler, standard = (("CC", "cc"), "c11") if lang == "c" else (("CXX", "c++"), "c++20")
    includes = [f"-I{ROOT / path}" for path in ("crates/termite-ffi/include", "bindings/c", "bindings/cpp")]
    passed = True
    for sample in found:
        source = directory / f"{sample.stem}.{lang}"
        source.write_text(sample.code, encoding="utf-8")
        passed &= run([*shlex.split(os.environ.get(*compiler)), f"-std={standard}", "-fsyntax-only", "-Wall",
                       "-Wno-unused", *includes, str(source)])
    return passed


def check_python(found: list[Sample]) -> bool:
    directory = fresh("python")
    for sample in found:
        (directory / f"{sample.stem}.py").write_text(sample.code, encoding="utf-8")
    mypy = shlex.split(os.environ.get("MYPY", f"{shlex.quote(sys.executable)} -m mypy"))
    return run([*mypy, "--config-file=", "--python-version", "3.11", "--check-untyped-defs",
                "--follow-imports", "silent", "--allow-empty-bodies", "."], directory,
               MYPYPATH=str(ROOT / "bindings" / "python"))


def check_lua(found: list[Sample]) -> bool:
    directory = fresh("lua")
    surface = (ROOT / "tests" / "public-api" / "lua.txt").read_text(encoding="utf-8")
    passed = True
    for sample in found:
        source = directory / f"{sample.stem}.lua"
        source.write_text(sample.code, encoding="utf-8")
        passed &= run([os.environ.get("LUAC", "luac"), "-p", str(source)])
        for module, name in re.findall(r"\b(termite|authoring)\.(\w+)", sample.code):
            full = f"{'termite_authoring' if module == 'authoring' else module}.{name}"
            if not re.search(rf"\b{re.escape(full)}\b", surface):
                print(f"error: {sample.where}: {full} is not in the Lua API", file=sys.stderr)
                passed = False
    return passed


def check_data(found: list[Sample]) -> bool:
    passed = True
    for sample in found:
        try:
            if sample.lang == "toml":
                tomllib.loads(sample.code)
                continue
            # A block holds one document, or one packet after another; `, ...`
            # elides the rest of a list.
            decoder, rest = json.JSONDecoder(), re.sub(r",\s*\.\.\.", "", sample.code).strip()
            while rest:
                _, end = decoder.raw_decode(rest)
                rest = rest[end:].lstrip()
        except ValueError as error:
            print(f"error: {sample.where}: {sample.lang}: {error}", file=sys.stderr)
            passed = False
    return passed


CHECKS = {
    "rust": check_rust,
    "go": check_go,
    "c": lambda found: check_native(found, "c"),
    "cpp": lambda found: check_native(found, "cpp"),
    "python": check_python,
    "lua": check_lua,
    "data": check_data,
}


def main() -> int:
    chosen = sys.argv[1:] or list(CHECKS)
    if unknown := set(chosen) - set(CHECKS):
        print(f"error: unknown language {', '.join(sorted(unknown))}; choose from {', '.join(CHECKS)}",
              file=sys.stderr)
        return 2
    found = samples()
    errors = apply_contexts(found)
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    failed = bool(errors)
    for language in chosen:
        group = [sample for sample in found
                 if sample.lang == language or (language == "data" and sample.lang in ("json", "toml"))]
        checked = [sample for sample in group if not sample.skip]
        passed = CHECKS[language](checked)
        failed |= not passed
        print(f"{language}: {len(checked)} samples {'ok' if passed else 'FAILED'}", flush=True)
        for sample in group:
            if sample.skip:
                print(f"  skipped {sample.where}: {sample.skip}")
    if failed:
        print("The generated sources are in target/doc-samples; the file names give the page and line.",
              file=sys.stderr)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
