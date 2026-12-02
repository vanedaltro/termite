"""Register a separately built native grammar through the installed Python binding.

Usage: verify_syntax_grammar.py <libtermite_ffi built with the syntax feature>

The PowerShell grammar is outside the packaged catalog. This script compiles
its generated parser from the locked Cargo source into a temporary shared
module, loads it with ctypes and keeps it loaded while the session uses it.
"""

import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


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


def main(library):
    os.environ["TERMITE_LIBRARY"] = str(Path(library).resolve())
    sys.path.insert(0, str(ROOT / "bindings/python"))
    from termite_tui import Session, TermiteError

    with tempfile.TemporaryDirectory() as directory:
        module = ctypes.CDLL(str(build_module(directory)))
        session = Session(headless=True, columns=20, rows=2)

        def run(request):
            return json.loads(session.runtime(json.dumps(request)))

        def rejected(action, status):
            try:
                action()
            except TermiteError as error:
                assert error.status == status, error
            else:
                raise AssertionError("request was accepted")

        assert run({"op": "syntax_catalog"})["available"]
        rejected(lambda: session.register_syntax_grammar("json", module.tree_sitter_powershell), 1)
        session.register_syntax_grammar("pwsh", module.tree_sitter_powershell)
        grammars = [g for g in run({"op": "syntax_catalog"})["grammars"] if g["name"] == "pwsh"]
        assert grammars == [{"name": "pwsh", "abi": 15, "packaged": False,
                             "packaged_query": False}], grammars
        run({"op": "define_syntax_theme", "name": "t",
             "styles": {"variable": {"foreground": 259, "italic": True}}})
        rejected(lambda: run({"op": "define_syntax_profile", "name": "p", "grammar": "pwsh",
                              "theme": "t"}), 1)
        run({"op": "define_syntax_profile", "name": "p", "grammar": "pwsh", "theme": "t",
             "query": "(variable) @variable"})
        editor = {"kind": "editor", "mode": "document", "key": 1, "value": "$name = 1",
                  "rows": 1, "options": {"syntax_profile": "p"}}
        run({"op": "submit", "root": editor})
        run({"op": "draw"})
        cell = run({"op": "inspect_cell", "column": 0, "row": 0, "attributes": True})
        assert (cell["symbol"], cell["foreground"], cell["attributes"]["italic"]) == (
            "$", 259, True), cell
        assert run({"op": "inspect_cell", "column": 6, "row": 0})["foreground"] == 1
        # The grammar stays registered while a profile uses it.
        rejected(lambda: run({"op": "remove_syntax_grammar", "name": "pwsh"}), 1)
        run({"op": "submit", "root": {**editor, "options": {}}})
        run({"op": "remove_syntax_profile", "name": "p"})
        run({"op": "remove_syntax_grammar", "name": "pwsh"})
        names = [g["name"] for g in run({"op": "syntax_catalog"})["grammars"]]
        assert "pwsh" not in names and len(names) == 15, names
        session.close()
    print("Python registered, painted and removed a separately built PowerShell grammar")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
