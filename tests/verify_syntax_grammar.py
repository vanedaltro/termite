"""Register a separately built native grammar through every installed API.

Usage: verify_syntax_grammar.py <consumer stage> <lua>

The PowerShell grammar is outside the packaged catalog. This script compiles
its generated parser from the locked Cargo source into a shared module. Each
staged client loads that module, registers its entry point through its own
binding and keeps the module loaded while its session uses the grammar. With
a feature-free library every foreign client reports TERMITE_UNSUPPORTED.
"""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from verify_workspace import syntax_available

ROOT = Path(__file__).resolve().parents[1]
ENTRY = "tree_sitter_powershell"
INVALID_ARGUMENT, UNSUPPORTED = 1, 10
ANY = object()


def grammar_source():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1"], cwd=ROOT, text=True))
    for package in metadata["packages"]:
        if package["name"] == "tree-sitter-powershell":
            return Path(package["manifest_path"]).parent / "src"
    raise SystemExit("tree-sitter-powershell is missing from the locked graph")


def build_module(directory):
    source = grammar_source()
    suffix = "dylib" if sys.platform == "darwin" else "so"
    module = Path(directory) / f"libtree-sitter-powershell.{suffix}"
    subprocess.check_call([os.environ.get("CC", "cc"), "-shared", "-fPIC", "-O1", "-I", source,
                           source / "parser.c", source / "scanner.c", "-o", module])
    return module


def clients(stage, lua):
    found = {
        "C": [stage / "c-syntax-grammar"],
        "C++": [stage / "cpp-syntax-grammar"],
        "Python": [sys.executable, stage / "syntax_grammar.py"],
        "Go": [stage / "go-syntax-grammar"],
        "Lua": [lua, stage / "syntax_grammar.lua"],
    }
    if (stage / "rust-syntax-grammar").exists():
        found = {"Rust": [stage / "rust-syntax-grammar"], **found}
    return found


def status(code):
    return {"status": code}


EDITOR = {"kind": "editor", "mode": "document", "key": 1, "value": "$name = 1", "rows": 1}
VARIABLE_CELL = {"op": "inspect_cell", "column": 0, "row": 0, "attributes": True}
PLAIN_CELL = {"op": "inspect_cell", "column": 6, "row": 0}
PWSH = {"name": "pwsh", "abi": 15, "packaged": False, "packaged_query": False}

# Each step is a request and a subset matcher for its reply, as in fixtures.
# Mutations reply null.
ENABLED = [
    ({"op": "syntax_catalog"}, {"available": True, "themes": ["termite"], "profiles": []}),
    # Packaged names cannot be replaced.
    ("register json", status(INVALID_ARGUMENT)),
    ("register pwsh", status(0)),
    ({"op": "syntax_catalog"}, ANY),
    ({"op": "define_syntax_theme", "name": "t",
      "styles": {"variable": {"foreground": 259, "italic": True}}}, None),
    # A caller grammar has no packaged query.
    ({"op": "define_syntax_profile", "name": "p", "grammar": "pwsh", "theme": "t"},
     status(INVALID_ARGUMENT)),
    ({"op": "define_syntax_profile", "name": "p", "grammar": "pwsh", "theme": "t",
      "query": "(variable) @variable"}, None),
    ({"op": "submit", "root": {**EDITOR, "options": {"syntax_profile": "p"}}}, {}),
    ({"op": "draw"}, {}),
    (VARIABLE_CELL, {"symbol": "$", "foreground": 259, "attributes": {"italic": True}}),
    (PLAIN_CELL, {"symbol": "=", "foreground": 1}),
    # Replacing the grammar recompiles the dependent query and repaints.
    ("register pwsh", status(0)),
    ({"op": "draw"}, {}),
    (VARIABLE_CELL, {"symbol": "$", "foreground": 259, "attributes": {"italic": True}}),
    # The grammar stays registered while a profile uses it.
    ({"op": "remove_syntax_grammar", "name": "pwsh"}, status(INVALID_ARGUMENT)),
    ({"op": "submit", "root": {**EDITOR, "options": {}}}, {}),
    ({"op": "remove_syntax_profile", "name": "p"}, None),
    ({"op": "remove_syntax_grammar", "name": "pwsh"}, None),
    ({"op": "draw"}, {}),
    (VARIABLE_CELL, {"symbol": "$", "foreground": 1, "attributes": {"italic": False}}),
    ({"op": "syntax_catalog"}, {"profiles": []}),
]

FEATURE_FREE = [
    ("register pwsh", status(UNSUPPORTED)),
    ({"op": "syntax_catalog"},
     {"available": False, "grammars": [], "themes": [], "profiles": []}),
    ({"op": "define_syntax_theme", "name": "t", "styles": {}}, status(UNSUPPORTED)),
]


def matches(expected, actual):
    if isinstance(expected, dict):
        return isinstance(actual, dict) and all(
            key in actual and matches(value, actual[key]) for key, value in expected.items())
    return expected == actual


def replay(stage, lua, module, steps):
    workload = "".join(
        (request if isinstance(request, str) else json.dumps(request)) + "\n"
        for request, _ in steps)
    reference = None
    for name, command in clients(stage, lua).items():
        result = subprocess.run([*command, module, ENTRY], input=workload, cwd=stage,
                                timeout=30, capture_output=True, text=True)
        assert result.returncode == 0, (name, result.stderr)
        replies = [json.loads(line) for line in result.stdout.splitlines()]
        assert len(replies) == len(steps), (name, result.stdout)
        for index, ((request, expected), reply) in enumerate(zip(steps, replies), 1):
            assert expected is ANY or matches(expected, reply), (name, index, request, reply)
        if reference is None:
            reference = replies
        assert replies == reference, (name, replies, reference)
    return reference, list(clients(stage, lua))


def main(stage, lua):
    stage = Path(stage)
    with tempfile.TemporaryDirectory() as directory:
        module = str(build_module(directory))
        if not syntax_available(stage, lua):
            assert not (stage / "rust-syntax-grammar").exists()
            _, names = replay(stage, lua, module, FEATURE_FREE)
            print(f"{', '.join(names)} report grammar registration unsupported")
            return
        replies, names = replay(stage, lua, module, ENABLED)
    assert len(names) == 6, names
    grammars = replies[3]["grammars"]
    assert [g for g in grammars if g["name"] == "pwsh"] == [PWSH], grammars
    assert len(grammars) == 16, grammars
    assert "pwsh" not in [g["name"] for g in replies[-1]["grammars"]], replies[-1]
    assert len(replies[-1]["grammars"]) == 15, replies[-1]
    print(f"{', '.join(names)} registered, painted, replaced and removed a separately "
          "built PowerShell grammar")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
