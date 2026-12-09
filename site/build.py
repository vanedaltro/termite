#!/usr/bin/env python3
"""Build the Termite website into a static directory (standard library only).

    python3 site/build.py                 # build into _site/
    python3 site/build.py --api target/doc  # also publish rustdoc output under api/
    python3 site/build.py --serve          # build, then serve on http://localhost:8000/termite/
    python3 site/build.py --wasm termite_web.wasm  # include the live WebAssembly demos

Pages are HTML fragments in site/pages/. Code shown on the site is never
copied by hand: `<!-- code: path#anchor -->` directives pull it from the
repository at build time, and the build fails when a file or an anchor is
missing. Guides are rendered from docs/*.md with a small Markdown converter.
Every internal href and src in the output is checked before the build
succeeds. `<!-- demo: name "title" -->` directives embed a live WebAssembly
demo when --wasm names the module built by `just wasm`; without it they show
a note instead, so the site still builds without the wasm toolchain.
"""

import argparse
import functools
import html
import http.server
import json
import re
import shutil
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
REPO = "https://github.com/vanedaltro/termite"
BLOB = f"{REPO}/blob/main/"


class BuildError(Exception):
    pass


def read(path):
    file = ROOT / path
    if not file.is_file():
        raise BuildError(f"referenced file does not exist: {path}")
    return file.read_text(encoding="utf-8")


# ─── Source excerpts ────────────────────────────────────────────────────────

ANCHOR = re.compile(r"^\s*(?://|#|--)\s*ANCHOR(?:_END)?:\s*\S+\s*$")
LANGUAGES = {".rs": "rust", ".py": "python", ".go": "go", ".c": "c", ".h": "c",
             ".cpp": "cpp", ".hpp": "cpp", ".lua": "lua", ".sh": "sh", ".toml": "toml",
             ".css": "css", ".json": "json"}


def dedent(lines):
    indents = [len(line) - len(line.lstrip()) for line in lines if line.strip()]
    cut = min(indents, default=0)
    return [line[cut:] for line in lines]


def excerpt(spec):
    """Return (source text, language) for `path` or `path#anchor`."""
    path, _, anchor = spec.partition("#")
    lines = read(path).splitlines()
    if anchor:
        start = [i for i, line in enumerate(lines)
                 if re.match(rf"^\s*(?://|#|--)\s*ANCHOR:\s*{re.escape(anchor)}\s*$", line)]
        end = [i for i, line in enumerate(lines)
               if re.match(rf"^\s*(?://|#|--)\s*ANCHOR_END:\s*{re.escape(anchor)}\s*$", line)]
        if len(start) != 1 or len(end) != 1 or end[0] < start[0]:
            raise BuildError(f"{path} has no single ANCHOR/ANCHOR_END pair named {anchor!r}")
        lines = dedent(lines[start[0] + 1:end[0]])
    lines = [line for line in lines if not ANCHOR.match(line)]
    return "\n".join(lines).strip("\n") + "\n", LANGUAGES.get(Path(path).suffix, "text")


# ─── Syntax highlighting ────────────────────────────────────────────────────

KEYWORDS = {
    "rust": "as break const continue crate else enum false fn for if impl in let loop match mod move mut "
            "pub ref return self Self static struct super trait true type use where while Some None Ok Err",
    "python": "and as assert break class continue def del elif else except False finally for from global if "
              "import in is lambda None nonlocal not or pass raise return True try while with yield",
    "go": "break case chan const continue default defer else fallthrough for func go goto if import "
          "interface map package range return select struct switch type var nil true false",
    "c": "break case char const continue default do double else enum extern float for goto if int long "
         "return short signed sizeof static struct switch typedef union unsigned void while",
    "cpp": "auto break case catch char class const constexpr continue default delete do double else enum "
           "false float for if int long namespace new nullptr return static struct switch template this "
           "throw true try typename using void while",
    "lua": "and break do else elseif end false for function goto if in local nil not or repeat return then "
           "true until while",
    "sh": "if then else elif fi for while do done case esac in export cd",
}
COMMENT = {"rust": r"//[^\n]*|/\*.*?\*/", "go": r"//[^\n]*|/\*.*?\*/", "c": r"//[^\n]*|/\*.*?\*/",
           "cpp": r"//[^\n]*|/\*.*?\*/", "python": r"#[^\n]*", "sh": r"(?<![\w$])#[^\n]*",
           "lua": r"--[^\n]*", "toml": r"#[^\n]*", "css": r"/\*.*?\*/"}
STRING = r'"""[\s\S]*?"""|r#*"[\s\S]*?"#*|f?"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\''


@functools.lru_cache(maxsize=None)
def tokenizer(lang):
    parts = []
    if lang in COMMENT:
        parts.append(f"(?P<c>{COMMENT[lang]})")
    if lang == "rust":
        # Lifetimes and character literals both start with a quote.
        parts.append(r"""(?P<s>"(?:\\.|[^"\\])*"|r#*"[\s\S]*?"#*|'(?:\\.|[^'\\])'|b'(?:\\.|[^'\\])')""")
    elif lang in ("css", "text"):
        parts.append(r"""(?P<s>"[^"\n]*")""")
    else:
        parts.append(f"(?P<s>{STRING})")
    if lang in ("c", "cpp"):
        parts.append(r"(?P<p>^\s*#\s*\w+)")
    if lang == "css":
        parts.append(r"(?P<t>#[0-9a-fA-F]{3,8}\b)|(?P<k>[#.]?[a-z][\w-]*(?=\s*[{,]))|(?P<f>[a-z-]+(?=\s*:))")
    if lang == "sh":
        parts.append(r"(?P<v>\$\{?\w+\}?|\$\()")
    if lang in KEYWORDS:
        parts.append(r"(?P<k>\b(?:" + "|".join(KEYWORDS[lang].split()) + r")\b)")
    if lang in ("rust", "go", "cpp", "c", "python"):
        parts.append(r"(?P<t>\b[A-Z][A-Za-z0-9_]*\b)")
        parts.append(r"(?P<m>\b[a-z_][a-z0-9_]*!)" if lang == "rust" else r"(?!x)x")
        parts.append(r"(?P<f>\b[a-z_][A-Za-z0-9_]*(?=\())")
    parts.append(r"(?P<n>\b\d[\d_]*(?:\.\d+)?\b)")
    return re.compile("|".join(parts), re.MULTILINE | re.DOTALL)


CLASSES = {"c": "tok-comment", "s": "tok-string", "k": "tok-keyword", "t": "tok-type", "n": "tok-number",
           "f": "tok-function", "m": "tok-macro", "p": "tok-keyword", "v": "tok-variable"}


def highlight(code, lang):
    if lang not in KEYWORDS and lang not in ("css", "toml"):
        return html.escape(code)
    out, last = [], 0
    for match in tokenizer(lang).finditer(code):
        out.append(html.escape(code[last:match.start()]))
        out.append(f'<span class="{CLASSES[match.lastgroup]}">{html.escape(match.group())}</span>')
        last = match.end()
    out.append(html.escape(code[last:]))
    return "".join(out)


def code_block(code, lang, source=None, label=None):
    caption = ""
    if source:
        name = label or source
        caption = (f'<figcaption><a href="{BLOB}{source}">{html.escape(name)}</a></figcaption>')
    return (f'<figure class="code" data-lang="{lang}">{caption}'
            f'<button class="copy" type="button" aria-label="Copy code">Copy</button>'
            f'<pre><code class="language-{lang}">{highlight(code, lang)}</code></pre></figure>')


# ─── Markdown ───────────────────────────────────────────────────────────────

def slug(text):
    text = re.sub(r"<[^>]+>", "", text).lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.strip().replace(" ", "-")


class Markdown:
    """A converter for the Markdown subset used in docs/: headings, paragraphs,
    fenced code, nested lists, tables, block quotes and inline markup."""

    def __init__(self, link):
        self.link = link
        self.headings = []
        self.ids = set()

    def inline(self, text):
        codes = []

        def stash(match):
            codes.append(f"<code>{html.escape(match.group(2))}</code>")
            return f"\x00{len(codes) - 1}\x00"

        text = re.sub(r"(`+)(.+?)\1", stash, text)
        text = html.escape(text, quote=False)
        text = re.sub(r"!\[([^\]]*)\]\(([^)\s]+)\)",
                      lambda m: f'<img src="{self.link(m.group(2))}" alt="{m.group(1)}">', text)
        text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)",
                      lambda m: f'<a href="{self.link(m.group(2))}">{m.group(1)}</a>', text)
        text = re.sub(r"(?<![\w*])\*\*(.+?)\*\*(?![\w*])", r"<strong>\1</strong>", text)
        text = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", text)
        text = re.sub(r"(?<![\w])_(?!\s)(.+?)(?<!\s)_(?![\w])", r"<em>\1</em>", text)
        text = re.sub(r"(?<![\"=])(https?://[^\s<)]+[^\s<).,])", r'<a href="\1">\1</a>', text)
        return re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m.group(1))], text)

    def heading(self, level, text):
        body = self.inline(text)
        anchor = base = slug(text) or "section"
        count = 1
        while anchor in self.ids:
            anchor = f"{base}-{count}"
            count += 1
        self.ids.add(anchor)
        if level in (2, 3):
            self.headings.append((level, anchor, re.sub(r"<[^>]+>", "", body)))
        return (f'<h{level} id="{anchor}">{body}'
                f'<a class="anchor" href="#{anchor}" aria-label="Link to this section">#</a></h{level}>')

    def convert(self, source):
        return self.blocks(source.splitlines())

    def blocks(self, lines):
        out, i = [], 0
        while i < len(lines):
            line = lines[i]
            stripped = line.strip()
            if not stripped:
                i += 1
            elif stripped.startswith("```"):
                lang = stripped[3:].strip() or "text"
                indent = len(line) - len(line.lstrip())
                body, i = [], i + 1
                while i < len(lines) and not lines[i].strip().startswith("```"):
                    body.append(lines[i][indent:] if lines[i][:indent].strip() == "" else lines[i])
                    i += 1
                i += 1
                out.append(code_block("\n".join(body) + "\n", {"shell": "sh", "bash": "sh"}.get(lang, lang)))
            elif match := re.match(r"(#{1,6})\s+(.*?)\s*#*$", stripped):
                out.append(self.heading(len(match.group(1)), match.group(2)))
                i += 1
            elif re.match(r"^(-{3,}|\*{3,})$", stripped):
                out.append("<hr>")
                i += 1
            elif stripped.startswith(">"):
                quote = []
                while i < len(lines) and lines[i].strip().startswith(">"):
                    quote.append(re.sub(r"^\s*>\s?", "", lines[i]))
                    i += 1
                out.append(f"<blockquote>{self.blocks(quote)}</blockquote>")
            elif stripped.startswith("|") and i + 1 < len(lines) and re.match(r"^\s*\|?[\s:|-]+\|?\s*$", lines[i + 1]) and "-" in lines[i + 1]:
                rows = []
                while i < len(lines) and lines[i].strip().startswith("|"):
                    rows.append(lines[i].strip())
                    i += 1
                out.append(self.table(rows))
            elif re.match(r"^(\s*)([-*+]|\d+\.)\s+", line):
                i = self.list(lines, i, out)
            elif stripped.startswith("<") and re.match(r"^</?(details|summary|div|p|br|img)", stripped):
                out.append(stripped)
                i += 1
            else:
                para = []
                while i < len(lines) and lines[i].strip() and not self.starts_block(lines[i]):
                    para.append(lines[i].strip())
                    i += 1
                out.append(f"<p>{self.inline(' '.join(para))}</p>")
        return "\n".join(out)

    @staticmethod
    def starts_block(line):
        stripped = line.strip()
        return (stripped.startswith(("```", "#", ">", "|"))
                or re.match(r"^(\s*)([-*+]|\d+\.)\s+", line) is not None)

    def list(self, lines, i, out):
        first = re.match(r"^(\s*)([-*+]|\d+\.)\s+", lines[i])
        indent = len(first.group(1))
        ordered = first.group(2)[0].isdigit()
        items = []
        while i < len(lines):
            match = re.match(r"^(\s*)([-*+]|\d+\.)\s+(.*)$", lines[i])
            if not match or len(match.group(1)) != indent:
                break
            content = len(lines[i]) - len(match.group(3))
            body = [match.group(3)]
            i += 1
            while i < len(lines):
                line = lines[i]
                if not line.strip():
                    nxt = next((l for l in lines[i + 1:] if l.strip()), "")
                    if len(nxt) - len(nxt.lstrip()) > indent and not re.match(rf"^\s{{{indent}}}([-*+]|\d+\.)\s", nxt):
                        body.append("")
                        i += 1
                        continue
                    break
                if len(line) - len(line.lstrip()) <= indent:
                    break
                body.append(line[content:] if line[:content].strip() == "" else line.strip())
                i += 1
            loose = "" in body
            rendered = self.blocks(body)
            if not loose and rendered.startswith("<p>"):
                rendered = re.sub(r"^<p>(.*?)</p>", r"\1", rendered, count=1, flags=re.DOTALL)
            items.append(f"<li>{rendered}</li>")
        tag = "ol" if ordered else "ul"
        out.append(f"<{tag}>{''.join(items)}</{tag}>")
        return i

    def table(self, rows):
        def cells(row):
            row = row.strip().strip("|")
            return [cell.strip() for cell in re.split(r"(?<!\\)\|", row)]

        aligns = []
        for spec in cells(rows[1]):
            left, right = spec.startswith(":"), spec.endswith(":")
            aligns.append(" style=\"text-align:center\"" if left and right else
                          " style=\"text-align:right\"" if right else "")
        head = "".join(f"<th{aligns[n] if n < len(aligns) else ''}>{self.inline(c)}</th>"
                       for n, c in enumerate(cells(rows[0])))
        def row_html(row):
            return "".join(f"<td{aligns[n] if n < len(aligns) else ''}>{self.inline(c.replace(chr(92) + '|', '|'))}</td>"
                           for n, c in enumerate(cells(row)))

        body = "".join(f"<tr>{row_html(row)}</tr>" for row in rows[2:])
        return f'<div class="table"><table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table></div>'


# ─── Site content ───────────────────────────────────────────────────────────

NAV = [("index", "index.html", "Home"), ("start", "start.html", "Get started"),
       ("tutorial", "tutorial.html", "Tutorial"), ("gallery", "gallery.html", "Gallery"),
       ("playground", "playground.html", "Playground"), ("guides", "guides/index.html", "Guides"), ("api", "api/index.html", "API")]

# Rendered guides: output name, source, title, one-line summary, group.
GUIDES = [
    ("install", "docs/install.md", "Install",
     "One-command installs from the prebuilt packages (pip, Homebrew, vcpkg, LuaRocks, go run), or build everything from one source archive.", "Start"),
    ("testing", "docs/testing.md", "Testing your app",
     "Snapshot assertions with cell diffs and HTML reports, and a pilot that types, clicks and advances the clock.", "Start"),
    ("python-apps", "docs/python-apps.md", "Python applications",
     "Widget classes, stylesheets, reactive attributes, typed messages, screens, asyncio workers and run_test pilots with termite_tui.app.", "Start"),
    ("go", "docs/go.md", "Go applications",
     "Widget types, reactive state, bubbling typed messages, screens, goroutine workers and RunTest pilots with the ui package, over a lighter tui layer.", "Start"),
    ("immediate-mode", "docs/immediate-mode.md", "Immediate mode in Rust",
     "Own the loop and redraw every frame: ImmediateTerminal, Frame, Buffer, Layout constraints and immediate widgets.", "Start"),
    ("cookbook", "docs/cookbook.md", "Cookbook",
     "Starter apps to copy with cargo generate: a log viewer, a form wizard, a file manager, a chat client, a monitoring dashboard and a git client, each with snapshot tests and CI.", "Start"),
    ("writing-widgets", "docs/writing-widgets.md", "Writing widgets",
     "Publish a widget once for immediate and retained mode with the widget contract, the cargo-generate template, or custom nodes from Python, Go and C.", "Start"),
    ("porting-from-ratatui", "docs/porting-from-ratatui.md", "Porting from Ratatui",
     "Ratatui's Terminal, Frame, Buffer, Layout and widget traits mapped to Termite, and the optional compatibility crate.", "Start"),
    ("dashboard-protocol", "docs/dashboard-protocol.md", "Document protocol",
     "The JSON document interface every binding uses: views, styles, widgets, timers, workers and motion.", "Protocols"),
    ("workspace-protocol", "docs/workspace-protocol.md", "Workspace protocol",
     "Input reporting, scoped shortcuts, screens, the command palette and help panels.", "Protocols"),
    ("transport-protocol", "docs/transport-protocol.md", "Terminal transports",
     "Backends, fullscreen, fixed and inline viewports, and input modes.", "Transports"),
    ("text-handling", "docs/text-handling.md", "Text handling",
     "Grapheme clusters, width profiles, the width probe and fallback table, line breaking, word movement, bidirectional text, input methods and per-language notes.", "Transports"),
    ("browser-transport", "docs/browser-transport.md", "Browser transport",
     "Serve the same session to Chromium over a small JSON protocol.", "Transports"),
    ("webassembly", "docs/webassembly.md", "WebAssembly",
     "Run a Termite app inside a web page, with no server, through the browser transport's painter.", "Transports"),
    ("async", "docs/async.md", "Async and event loops",
     "Wake a session from other threads, post results back, and drive it from asyncio, Tokio or any event loop.", "Transports"),
    ("devtools", "docs/devtools.md", "Live inspector",
     "Inspect a running app in the browser or the terminal: component tree, matched style rules, events and frame timings.", "Transports"),
    ("alloc-rendering", "docs/alloc-rendering.md", "Alloc-only rendering",
     "Use the no_std termite-render crate on targets that only provide an allocator.", "Transports"),
    ("support-matrix", "docs/support-matrix.md", "Support matrix",
     "Verified behavior against Textual 8.2.8, and the hosts and toolchains it was checked on.", "Project"),
    ("benchmarks", "docs/benchmarks.md", "Benchmarks",
     "Frame time, allocations and terminal bytes per frame, the CI regression gate, and a reproducible comparison with Ratatui and Textual.", "Project"),
    ("accessibility", "docs/accessibility.md", "Accessibility",
     "The semantic tree, the terminal screen-reader mode, the browser ARIA mirror, accessible palettes, contrast checks and reduced motion, with the manual audit.", "Project"),
    ("terminal-compatibility", "docs/terminal-compatibility.md", "Terminal compatibility",
     "Automated checks in tmux, GNU Screen and xterm.js, and the release checklist for graphical terminals.", "Project"),
    ("fuzzing", "docs/fuzzing.md", "Fuzzing",
     "The cargo-fuzz targets for every input surface, how to run them and what to do with a crash.", "Project"),
    ("graphics-roadmap", "docs/graphics-roadmap.md", "Graphics roadmap",
     "Where terminal graphics support is headed.", "Project"),
    ("stability", "docs/stability.md", "Stability and support",
     "Semantic versioning, the frozen C ABI 1, protocol versions, the MSRV and deprecation rules, platform tiers and the release process.", "Project"),
    ("showcase", "docs/showcase.md", "Showcase",
     "Projects built with Termite, and how to add yours.", "Project"),
    ("changelog", "CHANGELOG.md", "Changelog", "Notable changes in each release.", "Project"),
    ("contributing", "CONTRIBUTING.md", "Contributing", "Set up a checkout, run the checks and send a change.", "Project"),
]

QUICKSTARTS = [
    ("rust", "Rust", "crates/termite/examples/quickstart.rs", "just quickstart rust"),
    ("python", "Python", "examples/python/app_counter.py", "just python-app app_counter"),
    ("go", "Go", "bindings/go/examples/quickstart/main.go", "just quickstart go"),
    ("cpp", "C++", "examples/cpp/quickstart.cpp", "just quickstart cpp"),
    ("c", "C", "examples/c/quickstart.c", "just quickstart c"),
    ("lua", "Lua", "examples/lua/quickstart.lua", "just quickstart lua"),
]


def tabs(group, panels):
    """Accessible tabs: every panel is visible without JavaScript."""
    buttons, bodies = [], []
    for index, (key, label, body) in enumerate(panels):
        selected = index == 0
        buttons.append(
            f'<button role="tab" type="button" id="{group}-tab-{key}" aria-controls="{group}-{key}" '
            f'aria-selected="{str(selected).lower()}" tabindex="{0 if selected else -1}">{label}</button>')
        bodies.append(f'<div role="tabpanel" id="{group}-{key}" aria-labelledby="{group}-tab-{key}" '
                      f'tabindex="0" data-label="{label}">{body}</div>')
    return (f'<div class="tabs" data-group="{group}"><div role="tablist" aria-label="Language">'
            f'{"".join(buttons)}</div>{"".join(bodies)}</div>')


def quickstart_tabs():
    panels = []
    for key, label, path, command in QUICKSTARTS:
        code, lang = excerpt(path)
        run = code_block(command + "\n", "sh")
        panels.append((key, label, code_block(code, lang, path) + run))
    return tabs("quickstart", panels)


def gallery(root, teaser=False):
    entries = json.loads((SITE / "gallery.json").read_text(encoding="utf-8"))
    if teaser:
        entries = [e for e in entries if e.get("teaser")]
    cards = []
    for entry in entries:
        image = f"docs/screenshots/{entry['image']}"
        if not (ROOT / image).is_file():
            _missing(image)
        command = "" if teaser else code_block(entry["command"] + "\n", "sh")
        text = "" if teaser else f"<p>{entry['caption']}</p>"
        cards.append(
            f'<figure class="shot{" shot-teaser" if teaser else ""}" id="{Path(entry["image"]).stem}">'
            f'<a class="zoom" href="{root}images/{entry["image"]}">'
            f'<img src="{root}images/{entry["image"]}" alt="{html.escape(entry["alt"])}" loading="lazy" '
            f'width="{entry["width"]}" height="{entry["height"]}"></a>'
            f'<figcaption><h3>{entry["title"]}</h3>{text}</figcaption>{command}</figure>')
    return f'<div class="{"teaser-grid" if teaser else "gallery-grid"}">{"".join(cards)}</div>'


# Demos the WebAssembly module provides (crates/termite-web DEMOS): fallback screenshot and terminal rows.
DEMOS = {"calculator": ("app-calculator.png", 29), "counter": (None, 6),
         "monitor": ("app-system-monitor.png", 44), "todo": ("tutorial-4.png", 18)}
DEMO_FILES = ("index.html", "termite-web.js")
PAINTER = ("crates/termite/src/browser/app.js", "crates/termite/src/browser/style.css")


def demo(root, name, title, live):
    if name not in DEMOS:
        raise BuildError(f"unknown demo: {name}")
    image, rows = DEMOS[name]
    if live:
        # The painter draws 16-pixel rows; the frame sizes the terminal.
        return (f'<div class="demo"><iframe src="{root}demo/index.html?app={name}" title="{html.escape(title)}" '
                f'style="height:{rows * 16}px" loading="lazy"></iframe></div>')
    picture = (f'<img src="{root}images/{image}" alt="{html.escape(title)} screenshot" loading="lazy">'
               if image else "")
    return (f'<div class="demo demo-missing">{picture}<p class="note">This build of the site has no '
            f'WebAssembly demos. Run <code>just wasm</code>, then <code>just site-serve</code>, to try '
            f'{html.escape(title)} live here.</p></div>')


def build_demo(out, wasm):
    """Copy the demo page, the browser transport's painter and, when built, the module."""
    target = out / "demo"
    target.mkdir()
    for name in DEMO_FILES:
        shutil.copy2(SITE / "demo" / name, target / name)
    for path in PAINTER:
        if not (ROOT / path).is_file():
            _missing(path)
        shutil.copy2(ROOT / path, target / Path(path).name)
    if wasm is None:
        return False
    wasm = Path(wasm)
    if not wasm.is_file() or wasm.read_bytes()[:4] != b"\0asm":
        raise BuildError(f"{wasm} is not a WebAssembly module; run just wasm first")
    shutil.copy2(wasm, target / "termite_web.wasm")
    return True


def _missing(path):
    raise BuildError(f"referenced file does not exist: {path}")


def expand(page, root, live=False):
    def code(match):
        spec, *rest = match.group(1).split(None, 1)
        text, lang = excerpt(spec)
        return code_block(text, lang, spec.partition("#")[0], rest[0] if rest else None)

    def github(match):
        path = match.group(1)
        if not (ROOT / path).exists():
            _missing(path)
        return BLOB + path

    page = re.sub(r"<!--\s*code:\s*(.+?)\s*-->", code, page)
    page = re.sub(r"<!--\s*tabs:\s*quickstart\s*-->", lambda _: quickstart_tabs(), page)
    page = re.sub(r"<!--\s*gallery:\s*(all|teaser)\s*-->", lambda m: gallery(root, m.group(1) == "teaser"), page)
    page = re.sub(r"<!--\s*guides\s*-->", lambda _: guide_cards(root), page)
    page = re.sub(r'<!--\s*demo:\s*(\w+)\s+"([^"]+)"\s*-->', lambda m: demo(root, m.group(1), m.group(2), live), page)
    page = re.sub(r"\{\{gh:([^}]+)\}\}", github, page)
    return page.replace("{{root}}", root)


def guide_cards(root):
    groups = {}
    for name, source, title, summary, group in GUIDES:
        groups.setdefault(group, []).append(
            f'<a class="card" href="{root}guides/{name}.html"><h3>{title}</h3><p>{summary}</p></a>')
    return "".join(f'<section><h2 id="{slug(group)}">{group}</h2><div class="cards">{"".join(cards)}</div></section>'
                   for group, cards in groups.items())


def render(template, *, title, description, nav, content, root, wide=False):
    current = ' aria-current="page"'
    links = "".join(f'<a href="{root}{href}"{current if key == nav else ""}>{label}</a>'
                    for key, href, label in NAV)
    full_title = "Termite — terminal UI runtime" if nav == "index" else f"{title} · Termite"
    return (template.replace("{{title}}", html.escape(full_title))
            .replace("{{description}}", html.escape(description))
            .replace("{{nav}}", links)
            .replace("{{main_class}}", "wide" if wide else "")
            .replace("{{content}}", content)
            .replace("{{root}}", root))


def guide_link(source):
    """Map a link in a Markdown file to the site or to GitHub."""
    base = Path(source).parent

    def link(target):
        if re.match(r"^[a-z]+:", target) or target.startswith("#"):
            return target
        path, _, fragment = target.partition("#")
        resolved = (ROOT / base / path).resolve()
        try:
            relative = resolved.relative_to(ROOT).as_posix()
        except ValueError:
            return target
        for name, guide_source, *_ in GUIDES:
            if guide_source == relative:
                return f"{name}.html" + (f"#{fragment}" if fragment else "")
        if relative == "README.md":
            return "../index.html"
        if relative.startswith("docs/screenshots/"):
            return f"../images/{Path(relative).name}"
        if not resolved.exists():
            raise BuildError(f"{source} links to a missing file: {target}")
        return BLOB + relative + (f"#{fragment}" if fragment else "")

    return link


def guide_page(template, name, source, title):
    markdown = Markdown(guide_link(source))
    body = markdown.convert(read(source))
    toc = "".join(f'<li class="toc-{level}"><a href="#{anchor}">{text}</a></li>'
                  for level, anchor, text in markdown.headings)
    current = ' aria-current="page"'
    side = "".join(f'<li><a href="{n}.html"{current if n == name else ""}>{t}</a></li>'
                   for n, _, t, *_ in GUIDES)
    content = (f'<div class="doc-layout"><nav class="doc-nav" aria-label="Guides"><h2>Guides</h2><ul>{side}</ul></nav>'
               f'<article class="prose">{body}<p class="source-note">Source: <a href="{BLOB}{source}">{source}</a></p></article>'
               + (f'<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>{toc}</ul></nav>' if toc else "")
               + "</div>")
    summary = next(g[3] for g in GUIDES if g[0] == name)
    return render(template, title=title, description=summary, nav="guides", content=content,
                  root="../", wide=True)


PAGE_META = re.compile(r"^<!--\s*(\w+):\s*(.*?)\s*-->\n", re.MULTILINE)


def build_pages(out, template, live=False):
    for page in sorted((SITE / "pages").glob("*.html")):
        text = page.read_text(encoding="utf-8")
        meta = {}
        while match := PAGE_META.match(text):
            meta[match.group(1)] = match.group(2)
            text = text[match.end():]
        root = "../" * page.stem.count("__")
        name = page.stem.replace("__", "/")
        target = out / f"{name}.html"
        target.parent.mkdir(parents=True, exist_ok=True)
        content = expand(text, root, live)
        target.write_text(render(template, title=meta.get("title", name), description=meta.get("description", ""),
                                 nav=meta.get("nav", name), content=content, root=root,
                                 wide=meta.get("wide") == "true"), encoding="utf-8")


def build_api(out, template, api):
    target = out / "api"
    if api:
        api = Path(api)
        for crate in ("termite", "termite_render"):
            if not (api / crate / "index.html").is_file():
                raise BuildError(f"{api} has no rustdoc output for {crate}; run cargo doc first")
        shutil.copytree(api, target, ignore=shutil.ignore_patterns(".lock", "*.json.bak"), dirs_exist_ok=True)
    built = api is not None
    links = ('<div class="cards">'
             '<a class="card" href="termite/index.html"><h3>termite-tui</h3><p>The runtime: sessions, views, '
             'widgets, stylesheets, input, motion and transports. Imported as <code>termite</code>.</p></a>'
             '<a class="card" href="termite_render/index.html"><h3>termite-render</h3><p>The <code>no_std</code> '
             'renderer: geometry, styles, grapheme-aware text and cell buffers.</p></a></div>') if built else (
        '<p class="note">This build was made without the Rust API documentation. Run <code>just site</code> to '
        'include it, or read it locally with <code>just doc</code>.</p>')
    content = (f'<div class="page-head"><h1>API reference</h1><p class="lede">Rust documentation for both '
               f'published crates, generated by <code>cargo doc</code> from the same commit as this site.</p></div>'
               f'{links}<h2 id="c-abi">C ABI and bindings</h2><p>The foreign bindings all build on one stable C ABI. '
               f'Its header documents every function, structure and capability bit.</p><ul class="link-list">'
               f'<li><a href="{BLOB}crates/termite-ffi/include/termite.h">termite.h</a> — the C ABI</li>'
               f'<li><a href="{BLOB}bindings/cpp/termite.hpp">termite.hpp</a> — the C++ RAII wrapper</li>'
               f'<li><a href="{BLOB}bindings/python/termite_tui/__init__.py">termite_tui</a> — the Python package</li>'
               f'<li><a href="{BLOB}bindings/go/session.go">bindings/go</a> — the Go module</li>'
               f'<li><a href="{BLOB}bindings/lua/termite.c">termite.c</a> — the Lua 5.4 module</li>'
               f'<li><a href="../guides/dashboard-protocol.html">Document protocol</a> — the JSON interface shared by every binding</li></ul>')
    for path in ("bindings/go/session.go", "bindings/cpp/termite.hpp", "bindings/lua/termite.c",
                 "crates/termite-ffi/include/termite.h"):
        if not (ROOT / path).is_file():
            _missing(path)
    target.mkdir(parents=True, exist_ok=True)
    (target / "index.html").write_text(render(template, title="API reference",
                                              description="Rust API documentation and the C ABI header.",
                                              nav="api", content=content, root="../"), encoding="utf-8")


# ─── Link check ─────────────────────────────────────────────────────────────

class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.refs, self.ids, self.base = [], set(), None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if tag == "a" and "name" in attrs:
            self.ids.add(attrs["name"])
        if tag == "base":
            self.base = attrs.get("href")
        for name in ("href", "src"):
            if attrs.get(name) is not None and tag != "base":
                self.refs.append(attrs[name])


def parse(path, cache={}):
    if path not in cache:
        parser = Links()
        parser.feed(path.read_text(encoding="utf-8"))
        cache[path] = parser
    return cache[path]


def check_links(out):
    failures, checked = [], 0
    api = out / "api"
    pages = [p for p in out.rglob("*.html")
             if not (p.is_relative_to(api) and p != api / "index.html")]
    for page in pages:
        parser = parse(page)
        base = out if parser.base == "/termite/" else page.parent
        for ref in parser.refs:
            parts = urlsplit(ref)
            if parts.scheme or ref.startswith("//"):
                continue
            checked += 1
            if not parts.path:
                target = page
            else:
                target = (base / unquote(parts.path)).resolve()
                if target.is_dir():
                    target = target / "index.html"
            if not target.is_file() or not target.is_relative_to(out.resolve()):
                failures.append(f"{page.relative_to(out)}: {ref} does not resolve")
                continue
            if parts.fragment and target.suffix == ".html" and not target.is_relative_to((api).resolve() / "termite"):
                if not target.is_relative_to(api.resolve() / "termite_render") and parts.fragment not in parse(target).ids:
                    failures.append(f"{page.relative_to(out)}: {ref} has no #{parts.fragment} target")
    if failures:
        raise BuildError("broken internal links:\n  " + "\n  ".join(failures))
    return len(pages), checked


# ─── Main ───────────────────────────────────────────────────────────────────

def build(out, api, wasm=None):
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    template = (SITE / "template.html").read_text(encoding="utf-8")
    shutil.copytree(SITE / "assets", out / "assets")
    images = out / "images"
    images.mkdir()
    for image in sorted((ROOT / "docs/screenshots").glob("*.png")):
        shutil.copy2(image, images / image.name)
    live = build_demo(out, wasm)
    build_pages(out, template, live)
    (out / "guides").mkdir(exist_ok=True)
    for name, source, title, *_ in GUIDES:
        (out / "guides" / f"{name}.html").write_text(guide_page(template, name, source, title), encoding="utf-8")
    build_api(out, template, api)
    (out / ".nojekyll").write_text("", encoding="utf-8")
    return check_links(out)


def serve(out, port):
    class Handler(http.server.SimpleHTTPRequestHandler):
        """Serve the output at / and at /termite/, as GitHub Pages does."""

        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(out), **kwargs)

        def translate_path(self, path):
            if path == "/termite" or path.startswith("/termite/"):
                path = path[len("/termite"):] or "/"
            return super().translate_path(path)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
    print(f"Serving {out} at http://localhost:{port}/termite/ (Ctrl+C stops)")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", default=str(ROOT / "_site"), help="output directory (default: _site)")
    parser.add_argument("--api", help="rustdoc output directory (target/doc) to publish under api/")
    parser.add_argument("--wasm", help="termite_web.wasm from `just wasm`, to include the live demos")
    parser.add_argument("--serve", action="store_true", help="serve the site after building it")
    parser.add_argument("--port", type=int, default=8000)
    args = parser.parse_args()
    out = Path(args.out).resolve()
    try:
        pages, links = build(out, args.api, args.wasm)
    except BuildError as error:
        print(f"site build failed: {error}", file=sys.stderr)
        sys.exit(1)
    demos = "with" if args.wasm else "without"
    print(f"Built {out}: {pages} pages, {links} internal links checked, {demos} live demos")
    if args.serve:
        serve(out, args.port)


if __name__ == "__main__":
    main()
