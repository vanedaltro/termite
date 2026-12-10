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

import apiref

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
     "Starter apps to copy: six cargo generate templates (log viewer, form wizard, file manager, chat client, monitoring dashboard, git client) and Python (pipx run) and Go (go run) log viewer, form wizard and dashboard starters, each with tests and CI.", "Start"),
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
     "The original plan for the graphical features, all delivered by Milestone 6.", "Project"),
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


# ─── API references ─────────────────────────────────────────────────────────

API_LANGUAGES = [
    ("python", "Python", "termite_tui: the low-level session, the application layer, widgets and testing helpers."),
    ("go", "Go", "The termite, tui, tui/ui, termitetest and tui/tuitest packages."),
    ("c", "C", "termite.h, the stable C ABI, and the header-only termite_authoring.h helpers."),
    ("cpp", "C++", "termite.hpp, the RAII session wrapper, and the termite_authoring.hpp request builders."),
]
API_SOURCES = {"python": "bindings/python/termite_tui", "go": "bindings/go",
               "c": "crates/termite-ffi/include/termite.h", "cpp": "bindings/cpp"}
API_HOW = {
    "python": "Generated from the package in <code>bindings/python</code> with <code>inspect</code>: signatures "
              "show the type hints as written, and every description is the docstring in the source.",
    "go": "Generated with <code>go/doc</code> by <code>site/godoc</code> for linux/amd64 with cgo: the "
          "declarations and doc comments that <code>go doc -all</code> prints.",
    "c": "Generated from the declarations in the headers and the comments directly above them.",
    "cpp": "Generated from the declarations in the headers and the comments directly above them. Private "
           "members and <code>detail</code> namespaces are left out.",
}
LANGUAGE_LABELS = {lang: label for lang, label, _ in API_LANGUAGES}
SYMBOL = r"\b(?:termite_\w+|Termite[A-Z]\w*|TERMITE_[A-Z0-9_]+)\b"
URL = r"https?://[^\s<>()]+[^\s<>().,]"


class SymbolIndex:
    """Resolve a name written in a doc comment to its page and anchor."""

    def __init__(self, modules):
        self.exact, self.short = {}, {}
        for module in modules:
            for item in module.walk():
                target = (module.lang, module.slug, item.anchor)
                for name in [item.name, *(row[0] for row in item.rows)]:
                    dotted = name.replace("::", ".")
                    row_target = target if name == item.name or item.kind not in ROW_KINDS else (
                        module.lang, module.slug, row_anchor(module, item, name))
                    for key in (f"{module.lang}:{module.slug}:{dotted}", f"{module.lang}:{module.title}.{dotted}"):
                        self.exact.setdefault(key, row_target)
                    self.short.setdefault((module.lang, dotted.split(".")[-1]), set()).add(row_target)
                    if dotted.startswith("authoring."):
                        self.short.setdefault((module.lang, dotted[len("authoring."):]), set()).add(row_target)

    def resolve(self, module, name, owner=""):
        lang = module.lang
        name = name.lstrip("~*").replace("()", "").replace("::", ".").strip(".")
        if not name:
            return None
        keys = [f"{lang}:{module.slug}:{owner}.{name}" if owner else None, f"{lang}:{module.slug}:{name}",
                f"{lang}:{name}"]
        for key in keys:
            if key and key in self.exact:
                return self.exact[key]
        parts = name.split(".")
        for cut in range(1, len(parts)):
            # A module-qualified name, such as termite_tui.app.App or ui.Widget.
            tail = ".".join(parts[cut:])
            for key in (f"{lang}:{'.'.join(parts[:cut])}.{tail}", f"{lang}:{module.slug}:{tail}"):
                if key in self.exact:
                    return self.exact[key]
            for other in self.modules_named(lang, parts[:cut]):
                key = f"{lang}:{other}:{tail}"
                if key in self.exact:
                    return self.exact[key]
        matches = self.short.get((lang, parts[-1]), set())
        if len(matches) == 1 and len(parts) == 1:
            return next(iter(matches))
        return None

    def modules_named(self, lang, parts):
        """Module slugs whose title ends with the given package path (Go: ui, tui, tuitest)."""
        suffix = "/".join(parts)
        return {key.split(":")[1] for key in self.exact if key.startswith(f"{lang}:")
                and (key.split(":")[1] == suffix or key.split(":")[1].endswith("-" + suffix))}

    @staticmethod
    def href(module, target):
        lang, slug_, anchor = target
        if (lang, slug_) == (module.lang, module.slug):
            return f"#{anchor}"
        return f"{slug_}.html#{anchor}"


ROW_KINDS = ("constants", "macros", "enum")


def row_anchor(module, item, name):
    """C macros and enumerators are global names; elsewhere a row belongs to its item."""
    return name if module.lang == "c" else f"{item.anchor}.{name}"
INLINE = {
    "rst": re.compile(r"(?P<code>``(?P<code_text>.+?)``)"
                      r"|(?P<role>:(?:py:)?(?:class|meth|func|mod|attr|data|exc|obj|const):`(?P<role_text>[^`]+)`)"
                      r"|(?P<tick>`(?P<tick_text>[^`]+)`)"
                      rf"|(?P<url>{URL})"),
    "go": re.compile(r"(?P<link>\[(?P<link_text>\*?[A-Za-z_]\w*(?:\.[A-Za-z_]\w*){0,2})\](?!\())"
                     rf"|(?P<url>{URL})"),
    "c": re.compile(r"(?P<tick>`(?P<tick_text>[^`]+)`)"
                    r"|(?P<doc>\bdocs/(?P<doc_name>[\w-]+)\.md\b)"
                    rf"|(?P<url>{URL})"
                    rf"|(?P<sym>{SYMBOL})"),
}


class DocRenderer:
    """Render doc comments as HTML: reStructuredText-style docstrings (rst), Go
    doc comments (go) and header comments (c). Names that resolve to an API
    item become links; everything else is escaped text."""

    BULLET = re.compile(r"^(\s*)(?:[-*+•]|\d+[.)])\s+(.*)$")

    def __init__(self, symbols):
        self.symbols = symbols

    def inline(self, text, module, owner=""):
        fmt = module.doc_format
        out, last = [], 0
        for match in INLINE[fmt].finditer(text):
            out.append(html.escape(text[last:match.start()], quote=False))
            last = match.end()
            groups = match.groupdict()
            if groups.get("url"):
                url = html.escape(groups["url"])
                out.append(f'<a href="{url}">{url}</a>')
            elif groups.get("code"):
                out.append(f"<code>{html.escape(groups['code_text'])}</code>")
            elif groups.get("doc"):
                guide = groups["doc_name"]
                if any(g[0] == guide for g in GUIDES):
                    out.append(f'<a href="../../guides/{guide}.html">docs/{guide}.md</a>')
                else:
                    out.append(html.escape(groups["doc"]))
            else:
                raw = groups.get("role_text") or groups.get("tick_text") or groups.get("link_text") or groups["sym"]
                label = raw.lstrip("~")
                if raw.startswith("~"):
                    label = label.split(".")[-1]
                name = raw.lstrip("~")
                linkable = re.fullmatch(r"\*?[\w.:]+(?:\(\))?", name) is not None
                target = self.symbols.resolve(module, name, owner) if linkable else None
                if groups.get("link") and not target:
                    out.append(html.escape(groups["link"]))  # [text] that names no symbol
                    continue
                code = html.escape(label) if groups.get("sym") else f"<code>{html.escape(label)}</code>"
                if groups.get("sym"):
                    code = f"<code>{code}</code>"
                out.append(f'<a href="{SymbolIndex.href(module, target)}">{code}</a>' if target else code)
        out.append(html.escape(text[last:], quote=False))
        return "".join(out)

    def render(self, text, module, owner=""):
        if not text or not text.strip():
            return ""
        fmt = module.doc_format
        lines = text.expandtabs(4).splitlines()
        blocks, para = [], []
        i = 0

        def flush():
            if para:
                blocks.append(f"<p>{self.inline(' '.join(l.strip() for l in para), module, owner)}</p>")
                para.clear()

        def indented_block(i):
            block = []
            while i < len(lines) and (not lines[i].strip() or lines[i][:1] == " "):
                block.append(lines[i])
                i += 1
            while block and not block[-1].strip():
                block.pop()
            return block, i

        while i < len(lines):
            line = lines[i]
            if not line.strip():
                flush()
                i += 1
            elif fmt == "rst" and line.lstrip().startswith(">>>"):
                flush()
                block = []
                while i < len(lines) and lines[i].strip():
                    block.append(lines[i])
                    i += 1
                blocks.append(code_block("\n".join(dedent(block)) + "\n", "python"))
            elif fmt == "rst" and line.rstrip().endswith("::"):
                head = line.rstrip()[:-2].rstrip()
                if head:
                    para.append(head + ":")
                flush()
                block, i = indented_block(i + 1)
                if block:
                    blocks.append(code_block("\n".join(dedent(block)).strip("\n") + "\n", "python"))
            elif fmt == "go" and line.startswith("# ") and not para:
                blocks.append(f'<p class="api-heading"><strong>{html.escape(line[2:].strip())}</strong></p>')
                i += 1
            elif (match := self.BULLET.match(line)) and not para:
                items, indent = [], len(match.group(1))
                while i < len(lines):
                    current = self.BULLET.match(lines[i])
                    if current and len(current.group(1)) == indent:
                        items.append([current.group(2)])
                    elif lines[i].strip() and items and len(lines[i]) - len(lines[i].lstrip()) > indent:
                        items[-1].append(lines[i].strip())
                    else:
                        break
                    i += 1
                lis = "".join(f"<li>{self.inline(' '.join(item), module, owner)}</li>" for item in items)
                blocks.append(f"<ul>{lis}</ul>")
            elif fmt == "go" and line[:1] == " " and not para:
                block, i = indented_block(i)
                blocks.append(code_block("\n".join(dedent(block)) + "\n", "go"))
            else:
                para.append(line)
                i += 1
        flush()
        return "\n".join(blocks)


def doc_mentions(pattern):
    """The first guide section that mentions each name matching pattern: {name: (guide, anchor, heading)}."""
    found = {}
    for name, source, *_ in GUIDES:
        if not source.startswith("docs/"):
            continue
        ids, anchor, heading, fenced = set(), "", "", False
        for line in read(source).splitlines():
            stripped = line.strip()
            if stripped.startswith("```"):
                fenced = not fenced
            match = None if fenced else re.match(r"(#{1,6})\s+(.*?)\s*#*$", stripped)
            if match:
                base = slug(match.group(2)) or "section"
                anchor, count = base, 1
                while anchor in ids:
                    anchor = f"{base}-{count}"
                    count += 1
                ids.add(anchor)
                heading = re.sub(r"[`*_]", "", match.group(2))
                continue
            for term in re.findall(pattern, line):
                found.setdefault(term, (name, anchor, heading))
    return found


def module_label(module):
    """A short name: termite, tui/ui, termite_tui.app, termite.h."""
    if module.lang == "go":
        return module.title.replace(apiref.GO_MODULE, "termite").replace("termite/", "", 1) \
            if module.title != apiref.GO_MODULE else "termite"
    return module.title


def api_nav(current_lang, current_slug, by_lang, prefix, rust):
    """The left navigation of the API pages: every language, and the current language's modules."""
    marker = ' aria-current="page"'
    parts = [f'<li><a href="{prefix}index.html"{marker if current_lang is None else ""}>Overview</a></li>']
    if rust:
        parts.append(f'<li><a href="{prefix}termite/index.html">Rust</a></li>')
    for lang, label, _ in API_LANGUAGES:
        here = current_lang == lang and current_slug is None
        parts.append(f'<li><a href="{prefix}{lang}/index.html"{marker if here else ""}>{label}</a>')
        if lang == current_lang and by_lang.get(lang):
            sub = "".join(f'<li><a href="{prefix}{lang}/{m.slug}.html"{marker if m.slug == current_slug else ""}>'
                          f'{html.escape(module_label(m))}</a></li>' for m in by_lang[lang])
            parts.append(f'<ul class="api-sub">{sub}</ul>')
        parts.append("</li>")
    return f'<nav class="doc-nav" aria-label="API reference"><h2>API reference</h2><ul>{"".join(parts)}</ul></nav>'


class ApiPages:
    """HTML pages for the Python, Go, C and C++ references."""

    def __init__(self, template, modules, mentions, rust):
        self.template = template
        self.modules = modules
        self.rust = rust
        self.by_lang = {}
        for module in modules:
            self.by_lang.setdefault(module.lang, []).append(module)
        self.docs = DocRenderer(SymbolIndex(modules))
        self.mentions = mentions

    def rows(self, module, item):
        if not item.rows or item.kind not in ROW_KINDS:
            return ""
        capability = any(name.startswith(("TERMITE_CAP_", "CAP_")) for name, *_ in item.rows)
        described = capability or any(doc for _, _, doc in item.rows)
        head = "<th>Name</th><th>Value</th>" + (
            "<th>Documented in</th>" if capability else "<th>Description</th>" if described else "")
        body = []
        for name, value, doc in item.rows:
            if capability:
                macro = name if name.startswith("TERMITE_") else f"TERMITE_{name}"
                where = self.mentions.get(macro)
                note = (f'<a href="../../guides/{where[0]}.html#{where[1]}">{html.escape(where[2] or where[0])}</a>'
                        if where else "")
                if module.lang != "c":
                    note = f'<a href="../c/termite-h.html#{macro}"><code>{macro}</code></a>' + (
                        f" · {note}" if note else "")
            else:
                note = self.docs.inline(doc, module)
            body.append(f'<tr id="{row_anchor(module, item, name)}"><td><code>{html.escape(name)}</code></td>'
                        f'<td><code>{html.escape(value)}</code></td>' + (f"<td>{note}</td>" if described else "") + "</tr>")
        return f'<div class="table"><table><thead><tr>{head}</tr></thead><tbody>{"".join(body)}</tbody></table></div>'

    def item(self, module, item, depth, owner=""):
        level = min(2 + depth, 6)
        source = (f'<a class="api-source" href="{BLOB}{item.source}#L{item.line}">source</a>'
                  if item.source and item.line else "")
        short = item.name if depth == 0 else item.name.replace("::", ".").split(".")[-1]
        heading = (f'<h{level} class="api-name"><code>{html.escape(short)}</code> '
                   f'<span class="api-kind">{html.escape(item.kind)}</span>{source}'
                   f'<a class="anchor" href="#{item.anchor}" aria-label="Link to {html.escape(item.name)}">#</a>'
                   f'</h{level}>')
        code = code_block(item.code.rstrip() + "\n", module.code_lang) if item.code else ""
        scope = item.name.replace("::", ".") if item.kind in ("class", "struct", "exception", "enum", "type") else owner
        doc = self.docs.render(item.doc, module, scope)
        children = "".join(self.item(module, child, depth + 1, scope) for child in item.children)
        if children:
            children = f'<div class="api-members">{children}</div>'
        return (f'<section class="api-item" id="{item.anchor}">{heading}{code}{doc}'
                f'{self.rows(module, item)}{children}</section>')

    def module_page(self, module):
        body = "".join(self.item(module, item, 0) for item in module.items)
        intro = self.docs.render(module.doc, module)
        toc = "".join(f'<li class="toc-2"><a href="#{item.anchor}">{html.escape(item.name)}</a></li>'
                      for item in module.items)
        label = LANGUAGE_LABELS[module.lang]
        content = (f'<div class="doc-layout">{api_nav(module.lang, module.slug, self.by_lang, "../", self.rust)}'
                   f'<article class="prose api-page"><p class="api-crumb"><a href="index.html">{label} reference</a>'
                   f'</p><h1><code>{html.escape(module_label(module))}</code></h1>{intro}'
                   f'{code_block(module.usage + chr(10), module.code_lang)}{body}'
                   f'<p class="source-note">Source: <a href="{BLOB}{module.source}">{module.source}</a></p></article>'
                   f'<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>{toc}</ul></nav></div>')
        return render(self.template, title=f"{module_label(module)} ({label} API)", description=module.summary,
                      nav="api", content=content, root="../../", wide=True)

    def language_page(self, lang, label, summary, note=None):
        modules = self.by_lang.get(lang, [])
        cards = "".join(f'<a class="card" href="{m.slug}.html"><h3>{html.escape(module_label(m))}</h3>'
                        f'<p>{html.escape(m.summary)}</p></a>' for m in modules)
        body = f'<div class="cards">{cards}</div>' if modules else f'<p class="note">{note}</p>'
        content = (f'<div class="doc-layout">{api_nav(lang, None, self.by_lang, "../", self.rust)}'
                   f'<article class="prose api-page"><h1>{label} API reference</h1><p class="lede">{summary}</p>'
                   f'{body}<p class="source-note">{API_HOW[lang]} Source: '
                   f'<a href="{BLOB}{API_SOURCES[lang]}">{API_SOURCES[lang]}</a></p></article></div>')
        return render(self.template, title=f"{label} API reference", description=summary, nav="api",
                      content=content, root="../../", wide=True)


def load_references(skip_go=False):
    """Every language's reference, and a note for each language left out."""
    modules, notes = [], {}
    try:
        modules += apiref.python_reference()
        go = None if skip_go else apiref.find_go()
        if go is None:
            # The site check (tests/verify_site.py) requires the Go reference, so CI cannot skip it.
            notes["go"] = ("This build was made without the Go reference. Set <code>GO</code> or put "
                           "<code>go</code> on <code>PATH</code> and run <code>just site</code> to include it.")
            if not skip_go:
                print("warning: no Go toolchain (set GO or put go on PATH); the Go reference is left out",
                      file=sys.stderr)
        else:
            modules += apiref.go_reference(go)
        modules += apiref.c_reference()
    except apiref.ApiReferenceError as error:
        raise BuildError(str(error)) from error
    return modules, notes


def build_api(out, template, api, modules, notes):
    target = out / "api"
    if api:
        api = Path(api)
        for crate in ("termite", "termite_render"):
            if not (api / crate / "index.html").is_file():
                raise BuildError(f"{api} has no rustdoc output for {crate}; run cargo doc first")
        shutil.copytree(api, target, ignore=shutil.ignore_patterns(".lock", "*.json.bak"), dirs_exist_ok=True)
    built = api is not None
    if not (ROOT / "bindings/lua/termite.c").is_file():
        _missing("bindings/lua/termite.c")
    pages = ApiPages(template, modules, doc_mentions(r"\bTERMITE_CAP_[A-Z0-9_]+\b"), built)
    for lang, label, summary in API_LANGUAGES:
        folder = target / lang
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "index.html").write_text(pages.language_page(lang, label, summary, notes.get(lang)),
                                           encoding="utf-8")
        for module in pages.by_lang.get(lang, []):
            (folder / f"{module.slug}.html").write_text(pages.module_page(module), encoding="utf-8")
    rust = ('<a class="card" href="termite/index.html"><h3>Rust: termite-tui</h3><p>The runtime: sessions, views, '
            'widgets, stylesheets, input, motion and transports. Imported as <code>termite</code>.</p></a>'
            '<a class="card" href="termite_render/index.html"><h3>Rust: termite-render</h3><p>The <code>no_std</code> '
            'renderer: geometry, styles, grapheme-aware text and cell buffers.</p></a>') if built else ""
    missing = "" if built else (
        '<p class="note">This build was made without the Rust API documentation. Run <code>just site</code> to '
        'include it, or read it locally with <code>just doc</code>.</p>')
    languages = "".join(f'<a class="card" href="{lang}/index.html"><h3>{label}</h3><p>{html.escape(summary)}</p></a>'
                        for lang, label, summary in API_LANGUAGES)
    content = (f'<div class="doc-layout">{api_nav(None, None, pages.by_lang, "", built)}'
               f'<article class="prose api-page"><h1>API reference</h1><p class="lede">Reference documentation for '
               f'every language, generated from the same commit as this site: <code>cargo doc</code> for Rust, and '
               f'the docstrings, doc comments and header comments of the Python, Go, C and C++ bindings.</p>'
               f'<div class="cards">{rust}{languages}</div>{missing}'
               f'<h2 id="other-interfaces">Other interfaces</h2><ul class="link-list">'
               f'<li><a href="{BLOB}bindings/lua/termite.c">termite.c</a> — the Lua 5.4 module</li>'
               f'<li><a href="../guides/dashboard-protocol.html">Document protocol</a> — the JSON interface shared '
               f'by every binding</li>'
               f'<li><a href="../search.html">Search</a> — the guides and every API symbol</li></ul></article></div>')
    target.mkdir(parents=True, exist_ok=True)
    (target / "index.html").write_text(render(template, title="API reference",
                                              description="Rust, Python, Go, C and C++ API references.",
                                              nav="api", content=content, root="../", wide=True), encoding="utf-8")
    return pages


# ─── Search index ───────────────────────────────────────────────────────────

class PageText(HTMLParser):
    """A page's title, and the headings in <main> with the text that follows each one."""

    SKIP = {"script", "style", "pre", "nav", "button", "figcaption", "dialog", "noscript", "form"}
    VOID = {"img", "br", "hr", "input", "meta", "link", "source", "wbr"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.title, self.sections = "", []
        self.in_title = self.in_main = False
        self.skip = []  # tags that opened a skipped region
        self.heading = None  # [id, text] inside an h1, h2 or h3

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "title":
            self.in_title = True
        elif tag == "main":
            self.in_main = True
        elif not self.in_main or tag in self.VOID:
            return
        elif self.skip:
            self.skip.append(tag)
        elif tag in self.SKIP or "anchor" in (attrs.get("class") or "").split():
            self.skip.append(tag)
        elif tag in ("h1", "h2", "h3"):
            self.heading = [attrs.get("id") or "", ""]

    def handle_endtag(self, tag):
        if tag == "title":
            self.in_title = False
        elif tag == "main":
            self.in_main = False
        elif self.skip:
            if self.skip[-1] == tag:
                self.skip.pop()
        elif self.heading is not None and tag in ("h1", "h2", "h3"):
            self.sections.append([self.heading[0], self.heading[1].strip(), ""])
            self.heading = None

    def handle_data(self, data):
        if self.in_title:
            self.title += data
        elif self.in_main and not self.skip:
            if self.heading is not None:
                self.heading[1] += data
            elif self.sections:
                self.sections[-1][2] += " " + data
            else:
                self.sections.append(["", "", data])


def excerpt_text(text, limit=150):
    text = re.sub(r"\s+", " ", text or "").strip()
    return text if len(text) <= limit else text[:limit].rsplit(" ", 1)[0] + "…"


def rust_symbols(out):
    """The items rustdoc lists on each crate's all.html, when the Rust API docs are part of the build."""
    entries = []
    for crate, label in (("termite", "termite-tui"), ("termite_render", "termite-render")):
        page = out / "api" / crate / "all.html"
        if not page.is_file():
            continue
        text = page.read_text(encoding="utf-8")
        for section in re.finditer(r'<h3 id="(\w+)">([^<]+)</h3>\s*<ul class="all-items">(.*?)</ul>', text, re.DOTALL):
            kind = re.sub(r"(e?s)$", "", section.group(2).lower()).replace("type aliase", "type alias")
            kind = {"macro": "macro", "struct": "struct", "enum": "enum", "constant": "constant", "trait": "trait",
                    "function": "function", "type aliase": "type alias"}.get(kind, kind)
            for href, name in re.findall(r'<li><a href="([^"]+)">([^<]+)</a></li>', section.group(3)):
                entries.append([html.unescape(name), f"api/{crate}/{href}", "rust", f"Rust {kind} · {label}", ""])
    return entries


def build_search_index(out, pages):
    """Write search-index.js: every page and section, and every API symbol."""
    entries = []
    generated = {f"api/{lang}/" for lang, *_ in API_LANGUAGES}
    for page in sorted(out.rglob("*.html")):
        rel = page.relative_to(out).as_posix()
        if rel.startswith(("demo/", "api/termite/", "api/termite_render/")) or rel == "search.html":
            continue
        if rel.startswith("api/") and rel != "api/index.html" and not rel.endswith("/index.html"):
            continue  # module pages are indexed from their symbols below
        if any(rel.startswith(prefix) for prefix in ("api/src/", "api/static.files/")) or (
                rel.startswith("api/") and rel.count("/") > 1 and not any(rel.startswith(p) for p in generated)):
            continue
        parser = PageText()
        parser.feed(page.read_text(encoding="utf-8"))
        title = re.sub(r"\s*·\s*Termite$", "", parser.title.strip())
        if title.startswith("Termite —"):
            title = "Termite"
        intro = next((text for _, _, text in parser.sections if text.strip()), "")
        entries.append([title, rel, "page", "", excerpt_text(intro)])
        for anchor, heading, text in parser.sections:
            if anchor and heading and heading != title:
                entries.append([heading, f"{rel}#{anchor}", "section", title, excerpt_text(text)])
    for module in pages.modules:
        base = f"api/{module.lang}/{module.slug}.html"
        label = LANGUAGE_LABELS[module.lang]
        short = module_label(module)
        entries.append([short, base, module.lang, f"{label} module", excerpt_text(module.summary)])
        for item in module.walk():
            entries.append([item.name, f"{base}#{item.anchor}", module.lang, f"{label} {item.kind} · {short}",
                            excerpt_text(apiref.first_sentence(item.doc))])
            for name, _, doc in item.rows:
                anchor = row_anchor(module, item, name) if item.kind in ROW_KINDS else item.anchor
                entries.append([name, f"{base}#{anchor}", module.lang, f"{label} constant · {short}",
                                excerpt_text(apiref.first_sentence(doc))])
    entries += rust_symbols(out)
    payload = json.dumps({"version": 1, "entries": entries}, ensure_ascii=False, separators=(",", ":"))
    # A script rather than a JSON file, so search also works when the site is opened from file:// URLs.
    (out / "search-index.js").write_text(f"window.TERMITE_SEARCH_INDEX = {payload};\n", encoding="utf-8")
    return len(entries)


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
    # Rustdoc output is checked by rustdoc; the generated references are checked here.
    generated = [api / lang for lang, *_ in API_LANGUAGES]
    pages = [p for p in out.rglob("*.html")
             if not (p.is_relative_to(api) and p != api / "index.html"
                     and not any(p.is_relative_to(folder) for folder in generated))]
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

def build(out, api, wasm=None, skip_go=False):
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
    modules, notes = load_references(skip_go)
    pages = build_api(out, template, api, modules, notes)
    entries = build_search_index(out, pages)
    (out / ".nojekyll").write_text("", encoding="utf-8")
    return (*check_links(out), entries, apiref.undocumented(modules))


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
    parser.add_argument("--skip-go", action="store_true",
                        help="leave out the Go reference (left out with a warning when no Go is found)")
    parser.add_argument("--serve", action="store_true", help="serve the site after building it")
    parser.add_argument("--port", type=int, default=8000)
    args = parser.parse_args()
    out = Path(args.out).resolve()
    try:
        pages, links, entries, gaps = build(out, args.api, args.wasm, args.skip_go)
    except BuildError as error:
        print(f"site build failed: {error}", file=sys.stderr)
        sys.exit(1)
    demos = "with" if args.wasm else "without"
    print(f"Built {out}: {pages} pages, {links} internal links checked, {entries} search entries, "
          f"{demos} live demos")
    if gaps:
        print(f"note: {len(gaps)} API items have no doc comment; python3 site/apiref.py lists them")
    if args.serve:
        serve(out, args.port)


if __name__ == "__main__":
    main()
