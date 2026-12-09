"""Write tests/fixtures/text-corpus.ndjson from the corpus manifest.

Every corpus line is shown in a label and in a one-row field. The fixture
checks each cluster's cell (symbol and width, with zero-width continuation
cells after wide clusters) in the label and in the field, and the field's
`widget_state` value and cursor. The expectations come from the manifest
alone, not from a recorded run, so the fixture fails when any language
binding draws a cluster with another width. A second part switches the
session to ambiguous-wide widths with `text_width` and checks the
ambiguous line, the reply and the switch back.

  python3 tests/fixtures/text-corpus/tools/replay_fixture.py

Lines with control characters, tabs or line separators are left out: labels
reject control characters, and tabs and line breaks have their own fixtures.
"""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT.parent / "text-corpus.ndjson"
COLUMNS = 40
LABEL, FIELD = 10, 11


def printable(entry):
    return not any(
        ord(ch) < 0x20 or 0x7F <= ord(ch) <= 0x9F or ch in "  " for ch in entry["text"]
    )


def cell_styles(entry, row, wide=False):
    """One expectation per cell the line covers."""
    cells = []
    column = 0
    for grapheme in entry["graphemes"]:
        width = grapheme.get("width_ambiguous_wide", grapheme["width"]) if wide else grapheme["width"]
        if width == 0:
            continue
        cells.append([column, row, {"symbol": grapheme["text"], "width": width}])
        for continuation in range(1, width):
            cells.append([column + continuation, row, {"symbol": "", "width": 0}])
        column += width
    return cells


def step(request, expect=None, **checks):
    line = {"request": request, "expect": expect if expect is not None else {}}
    line.update(checks)
    return line


def scene(text, index):
    """A label and a field with keys of their own, so no state carries over."""
    return {"op": "submit", "root": {"key": 1, "kind": "column", "children": [
        {"key": LABEL + 100 * index, "kind": "label", "text": text},
        {"key": FIELD + 100 * index, "kind": "editor", "mode": "field", "value": text, "rows": 1},
    ]}}


DEFAULT_STATE = {
    "base": "unicode", "ambiguous": "narrow", "overrides": {}, "default": True,
    "resync": False, "fallback": None, "terminal": None, "probe": None,
    "setting": {"profile": "unicode", "ambiguous": "narrow", "overrides": {}, "probe": False,
                "probe_timeout_ms": 100, "resync": None},
}


def main():
    manifest = json.loads((ROOT / "manifest.json").read_text(encoding="utf-8"))
    entries = [entry for entry in manifest["entries"] if printable(entry) and "\t" not in entry["text"]]
    steps = [
        step({"op": "inject_interaction", "input": {"kind": "resize", "columns": COLUMNS, "rows": 3}},
             {"accepted": True}),
        step({"op": "poll_interaction", "timeout_ms": 0},
             {"outcome": {"kind": "resized", "columns": COLUMNS, "rows": 3}}),
        step({"op": "text_width_state"}, DEFAULT_STATE),
    ]
    for index, entry in enumerate(entries, 1):
        assert entry["width"] < COLUMNS, entry["id"]
        steps.append(step(scene(entry["text"], index)))
        steps.append(step({"op": "draw"}, {},
                          cell_styles=cell_styles(entry, 0) + cell_styles(entry, 1)))
        steps.append(step({"op": "widget_state", "key": FIELD + 100 * index},
                          {"value": entry["text"], "cursor": len(entry["text"].encode())}))

    ambiguous = next(entry for entry in manifest["entries"] if entry["id"] == "chinese-ambiguous")
    wide_state = json.loads(json.dumps(DEFAULT_STATE))
    wide_state.update({"ambiguous": "wide", "default": False, "resync": True})
    wide_state["setting"]["ambiguous"] = "wide"
    steps.append(step({"op": "text_width", "ambiguous": "wide"}, wide_state))
    steps.append(step(scene(ambiguous["text"], len(entries) + 1)))
    steps.append(step({"op": "draw"}, {}, cell_styles=cell_styles(ambiguous, 0, wide=True)))
    steps.append(step({"op": "text_width"}, DEFAULT_STATE))
    steps.append(step({"op": "draw"}, {}, cell_styles=cell_styles(ambiguous, 0)))

    FIXTURE.write_text(
        "".join(json.dumps(line, ensure_ascii=False, separators=(",", ":")) + "\n" for line in steps),
        encoding="utf-8",
    )
    print(f"{FIXTURE.name}: {len(entries)} corpus lines, {len(steps)} steps")


if __name__ == "__main__":
    main()
