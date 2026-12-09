"""Write tests/fixtures/text-corpus.ndjson from the corpus manifest.

Every corpus line is shown in a label and, when it has no control
characters, in a one-row field. The fixture checks each cluster's cell
(symbol and width, with zero-width continuation cells after wide clusters)
in the label and the field, and the field's `widget_state` value and
cursor. The expectations come from the manifest alone, not from a recorded
run, so the fixture fails when any language binding draws a cluster with
another width. A label paints its first line: tabs become spaces to the
next 8-column stop, control characters U+FFFD, and the first hard break (LF,
CR LF, NEL, U+2028, U+2029) ends it. Fields keep their own tab width and
control handling (editing is a later work package), so the tab line checks
only the field's value and the lines with controls have no field. A second
part switches the session to ambiguous-wide widths with `text_width` and
checks the ambiguous line, the reply and the switch back.

  python3 tests/fixtures/text-corpus/tools/replay_fixture.py
"""

import json
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT.parent / "text-corpus.ndjson"
COLUMNS = 40
LABEL, FIELD = 10, 11
HARD_BREAKS = ("\n", "\r\n", "\u0085", " ", " ")


def control(cluster):
    return any(unicodedata.category(ch) == "Cc" for ch in cluster)


def cells(entry, row, wide=False, label=True):
    """One expectation per cell the first line covers."""
    expected = []
    column = 0
    for grapheme in entry["graphemes"]:
        text = grapheme["text"]
        if text in HARD_BREAKS:
            break
        width = grapheme.get("width_ambiguous_wide", grapheme["width"]) if wide else grapheme["width"]
        if text == "\t":
            for _ in range(width):
                expected.append([column, row, {"symbol": " ", "width": 1}])
                column += 1
            continue
        if width == 0:
            continue
        symbol = "�" if control(text) else text
        expected.append([column, row, {"symbol": symbol, "width": width}])
        for continuation in range(1, width):
            expected.append([column + continuation, row, {"symbol": "", "width": 0}])
        column += width
    return expected


def encode(line):
    """Compact JSON. NEL, U+2028 and U+2029 are escaped: the replay verifiers
    split fixtures with `str.splitlines`, which breaks lines at them."""
    text = json.dumps(line, ensure_ascii=False, separators=(",", ":"))
    for character in "\u0085\u2028\u2029":
        text = text.replace(character, f"\\u{ord(character):04x}")
    return text


def step(request, expect=None, **checks):
    line = {"request": request, "expect": expect if expect is not None else {}}
    line.update(checks)
    return line


def scene(text, index, field=True):
    """A label (and a field) with keys of their own, so no state carries over."""
    children = [{"key": LABEL + 100 * index, "kind": "label", "text": text}]
    if field:
        children.append({"key": FIELD + 100 * index, "kind": "editor", "mode": "field",
                         "value": text, "rows": 1})
    return {"op": "submit", "root": {"key": 1, "kind": "column", "children": children}}


DEFAULT_STATE = {
    "base": "unicode", "ambiguous": "narrow", "overrides": {}, "default": True,
    "resync": False, "fallback": None, "terminal": None, "probe": None,
    "setting": {"profile": "unicode", "ambiguous": "narrow", "overrides": {}, "probe": False,
                "probe_timeout_ms": 100, "resync": None},
}


def main():
    manifest = json.loads((ROOT / "manifest.json").read_text(encoding="utf-8"))
    entries = manifest["entries"]
    steps = [
        step({"op": "inject_interaction", "input": {"kind": "resize", "columns": COLUMNS, "rows": 3}},
             {"accepted": True}),
        step({"op": "poll_interaction", "timeout_ms": 0},
             {"outcome": {"kind": "resized", "columns": COLUMNS, "rows": 3}}),
        step({"op": "text_width_state"}, DEFAULT_STATE),
    ]
    fields = 0
    for index, entry in enumerate(entries, 1):
        assert entry["width"] < COLUMNS, entry["id"]
        text = entry["text"]
        field = not any(control(grapheme["text"]) and grapheme["text"] != "\t"
                        for grapheme in entry["graphemes"])
        steps.append(step(scene(text, index, field)))
        expected = cells(entry, 0)
        if field and "\t" not in text:
            expected += cells(entry, 1)
        steps.append(step({"op": "draw"}, {}, cell_styles=expected))
        if field:
            fields += 1
            steps.append(step({"op": "widget_state", "key": FIELD + 100 * index},
                              {"value": text, "cursor": len(text.encode())}))

    ambiguous = next(entry for entry in entries if entry["id"] == "chinese-ambiguous")
    wide_state = json.loads(json.dumps(DEFAULT_STATE))
    wide_state.update({"ambiguous": "wide", "default": False, "resync": True})
    wide_state["setting"]["ambiguous"] = "wide"
    steps.append(step({"op": "text_width", "ambiguous": "wide"}, wide_state))
    steps.append(step(scene(ambiguous["text"], len(entries) + 1)))
    steps.append(step({"op": "draw"}, {}, cell_styles=cells(ambiguous, 0, wide=True)))
    steps.append(step({"op": "text_width"}, DEFAULT_STATE))
    steps.append(step({"op": "draw"}, {}, cell_styles=cells(ambiguous, 0)))

    FIXTURE.write_text("".join(encode(line) + "\n" for line in steps), encoding="utf-8")
    print(f"{FIXTURE.name}: {len(entries)} corpus lines in labels, {fields} in fields, "
          f"{len(steps)} steps")


if __name__ == "__main__":
    main()
