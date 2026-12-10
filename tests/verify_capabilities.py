"""Compare the installed bindings' capability names and values to the C header."""

import re
import subprocess
import sys
from pathlib import Path

import termite_tui


def capability_catalog(prefix):
    header = (prefix / "include" / "termite.h").read_text()
    constants = re.findall(r"^#define TERMITE_(CAP_\w+) UINT64_C\((\d+)\)$", header, re.M)
    declared = {name: int(value) for name, value in constants}
    assert declared and len(declared) == len(constants)
    return declared


def constant_catalog(prefix):
    """The enum constants and TERMITE_LOOP_* bits of termite.h, without the TERMITE_ prefix."""
    header = (prefix / "include" / "termite.h").read_text()
    constants = re.findall(r"^\s+TERMITE_(\w+) = (\d+),?$", header, re.M)
    constants += re.findall(r"^#define TERMITE_(LOOP_\w+) UINT64_C\((\d+)\)$", header, re.M)
    declared = {name: int(value) for name, value in constants}
    assert len(declared) == len(constants) and {"OK", "QUEUE_FULL", "TARGETED", "LOOP_WAKE"} <= set(declared)
    return declared


def compare(binding, expected, observed):
    assert observed == expected, (binding, expected.items() - observed.items(),
                                  observed.items() - expected.items())
    print(f"{binding}: capability names, values and loaded mask match the C header")


def probe(command, cwd):
    output = subprocess.run(command, cwd=cwd, stdout=subprocess.PIPE, text=True, check=True,
                            timeout=90).stdout
    return {name: int(value) for name, value in map(str.split, output.splitlines())}


def probe_go(go, prefix, declared):
    project = prefix / "go-consumer"
    statements = ['fmt.Println("mask", termite.Capabilities())']
    for name in declared:
        suffix = name.removeprefix("CAP_").title().replace("_", "")
        statements.append(f'fmt.Println("{name}", uint64(termite.Capability{suffix}))')
    (project / "main.go").write_text(
        'package main\n\nimport (\n    "fmt"\n'
        '    "github.com/vanedaltro/termite/bindings/go"\n)\n\n'
        'func main() {\n    ' + '\n    '.join(statements) + '\n}\n'
    )
    return probe([go, "run", "."], project)


def main():
    prefix, go, lua = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
    declared = capability_catalog(prefix)
    assert all(bit > 0 and bit & (bit - 1) == 0 for bit in declared.values())
    assert len(set(declared.values())) == len(declared)
    expected = dict(declared, mask=sum(declared.values()))
    # The mask is complete: bit 63 is reserved and zero for the life of ABI 1.
    assert expected["mask"] >> 63 == 0 and expected["mask"] == (1 << 63) - 1

    api = termite_tui._load()
    version = api.termite_abi_version()
    assert version >> 16 == 1 and (version & 0xFFFF) >= 150
    python = {name: value for name, value in vars(termite_tui).items() if name.startswith("CAP_")}
    compare("Python", expected, dict(python, mask=api.termite_capabilities()))

    # Lua names every constant of termite.h without the TERMITE_ prefix:
    # statuses, node kinds and flags, inputs, events, loop bits and
    # capabilities (API-27).
    lua_probe = """
        local termite = require("termite")
        print("mask", termite.capabilities())
        for name, value in pairs(termite) do
            if name:match("^[A-Z][A-Z0-9_]*$") then print(name, value) end
        end
    """
    compare("Lua", dict(expected, **constant_catalog(prefix)), probe([lua, "-e", lua_probe], prefix))
    compare("Go", expected, probe_go(go, prefix, declared))


if __name__ == "__main__":
    main()
