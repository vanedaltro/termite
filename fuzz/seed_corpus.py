#!/usr/bin/env python3
"""Build the seed corpora for the fuzz targets from the replay fixtures.

    python3 fuzz/seed_corpus.py            # writes fuzz/corpus/<target>/
    python3 fuzz/seed_corpus.py OUT_DIR    # writes OUT_DIR/<target>/

Each target reads its own input format (see fuzz/fuzz_targets/*.rs); the
seeds are real requests, stylesheets, Markdown, editor text and images from
tests/fixtures and the test images, plus a few synthetic terminal input
streams. The output is deterministic, so CI and local runs start alike.
"""

import base64
import hashlib
import json
import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = sorted((ROOT / "tests" / "fixtures").glob("*.ndjson"))
MAX_REQUESTS = 96
GRAMMARS = ["bash", "css", "go", "html", "java", "javascript", "json", "markdown",
            "python", "regex", "rust", "sql", "toml", "xml", "yaml"]


def requests(path):
    out = []
    for line in path.read_text(encoding="utf-8").splitlines():
        value = json.loads(line)
        out.append(value["request"] if isinstance(value, dict) and "request" in value else value)
    return out


def walk(value):
    yield value
    if isinstance(value, dict):
        for item in value.values():
            yield from walk(item)
    elif isinstance(value, list):
        for item in value:
            yield from walk(item)


def write(directory, data):
    directory.mkdir(parents=True, exist_ok=True)
    (directory / hashlib.sha1(data).hexdigest()).write_bytes(data)


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "fuzz" / "corpus"
    rng = random.Random(0x7e3)
    css, markdown, editors, logs, images = [], [], [], [], []
    for path in FIXTURES:
        reqs = requests(path)
        lines = [json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in reqs[:MAX_REQUESTS]]
        write(out / "scene_document", ("\n".join(lines) + "\n").encode())
        for request in reqs:
            if request.get("op") == "stylesheet" and request.get("css"):
                css.append(request["css"])
            if request.get("op") in ("write_log", "append_log_lines") and isinstance(request.get("text"), str):
                logs.append(request["text"])
            if request.get("op") == "append_markdown":
                markdown.append(request.get("source", ""))
            for node in walk(request):
                if not isinstance(node, dict):
                    continue
                kind = node.get("kind")
                if kind in ("markdown", "markdown_viewer") and isinstance(node.get("source"), str):
                    markdown.append(node["source"])
                if kind == "editor" and isinstance(node.get("value"), str):
                    editors.append(node["value"])
                if kind == "image" and isinstance(node.get("data"), str):
                    images.append(base64.b64decode(node["data"]))

    for index, sheet in enumerate(css):
        write(out / "stylesheet", bytes([index % 256]) + sheet.encode())

    for path in sorted((ROOT / "docs").glob("*.md"))[:12]:
        markdown.append(path.read_text(encoding="utf-8")[:6000])
    for index, source in enumerate(markdown):
        write(out / "markdown", bytes([(index * 37) % 256]) + source.encode())

    for index, text in enumerate(editors):
        write(out / "syntax", bytes([(index % 2) * 4]) + text.encode())
    for index, text in enumerate(logs):
        write(out / "syntax", bytes([1 + (index % 3) * 4]) + text.encode())
        write(out / "syntax", bytes([2]) + b"[A-Z]+\\d{2,}|\\bhttps?://\\S+\n" + text.encode())
    samples = {
        "bash": "for f in *.txt; do echo \"$f\"; done\n",
        "css": "#a > .b:hover { color: red !important; }\n",
        "go": "package main\nfunc main() { println(\"hi\") }\n",
        "html": "<p class=\"x\">a &amp; b</p>\n",
        "java": "class A { int f() { return 1; } }\n",
        "javascript": "const f = (a) => `${a}`;\n",
        "json": "{\"a\": [1, 2.5, true, null]}\n",
        "markdown": "# Title\n\n- item `code`\n",
        "python": "def f(x):\n    return f\"{x!r}\"\n",
        "regex": "(?<name>[a-z]+)\\d*$",
        "rust": "fn main() { let s = r#\"x\"#; }\n",
        "sql": "SELECT a, b FROM t WHERE c > 1;\n",
        "toml": "[package]\nname = \"x\"\n",
        "xml": "<?xml version=\"1.0\"?><a b=\"c\"/>\n",
        "yaml": "a:\n  - b: 1\n",
    }
    for index, grammar in enumerate(GRAMMARS):
        choice = bytes([3 + 4 * index])
        source = samples[grammar].encode()
        write(out / "syntax", choice + source)
        write(out / "syntax", choice + b"(_) @string\n\0" + source)

    for path in sorted((ROOT / "crates" / "termite" / "tests" / "images").iterdir()):
        images.append(path.read_bytes())
    for data in images:
        for shape in (0x00, 0x47, 0xff):
            write(out / "image_decode", data + bytes([shape]))

    streams = [
        b"hello\r\t\x1b[Z\x7f\x03",
        b"\x1b[A\x1b[1;5C\x1bOP\x1b[15~\x1b[3;2~",
        b"\x1b[<0;5;3M\x1b[<0;5;3m\x1b[<32;6;3M\x1b[<64;2;2M\x1b[<65;2;2M",
        b"\x1b[M #!\x1b[M##!",
        b"\x1b[200~pasted\ttext\nline\x1b[201~",
        b"\x1b[97;5u\x1b[97;1:3u\x1b[57364;1u\x1b[13;2u\x1b[127u",
        b"\x1b[I\x1b[O\x1b[8;24;80t\x1bx\x1b\x1b",
        "naïve 界 ✓".encode(),
    ]
    for scene in range(18):
        for stream in streams:
            write(out / "input_decode", bytes([scene]) + stream)
            write(out / "input_decode", bytes([scene | 0x80]) + stream)

    for target, count, size in (("chart_values", 64, 48), ("ffi_ops", 64, 256)):
        for _ in range(count):
            write(out / target, bytes(rng.randrange(256) for _ in range(rng.randrange(8, size))))

    # A libFuzzer dictionary of every key, operation and kind in the fixtures,
    # so byte mutations of scene documents produce valid field names.
    tokens = set()
    for path in FIXTURES:
        for request in requests(path):
            for node in walk(request):
                if isinstance(node, dict):
                    tokens.update(f'"{key}"' for key in node)
                    for key in ("op", "kind"):
                        if isinstance(node.get(key), str):
                            tokens.add(f'"{node[key]}"')
    tokens = {token for token in tokens if token.isascii() and token.isprintable()}
    dictionary = "".join(f"{json.dumps(token)}\n" for token in sorted(tokens))
    (out / "scene_document.dict").write_text(dictionary, encoding="utf-8")

    for target in sorted(p.name for p in out.iterdir() if p.is_dir()):
        print(f"{target}: {len(list((out / target).iterdir()))} seeds")
    print(f"scene_document.dict: {len(tokens)} tokens")


if __name__ == "__main__":
    main()
