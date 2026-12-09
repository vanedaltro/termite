#!/usr/bin/env python3
"""Check a built website: the API references, the search index and self-containment.

    python3 tests/verify_site.py SITE_DIR

SITE_DIR is `python3 site/build.py --out SITE_DIR` output (with the Go
reference, so without --skip-go). The check fails when:

* the search index misses a known symbol of Python, Go, C or C++, a guide
  page, or a guide section, or when an index entry points at a missing page
  or anchor;
* a generated reference page repeats an id;
* a public item of the Python, Go, C or C++ API has no doc comment
  (`python3 site/apiref.py` lists them);
* a page outside the rustdoc output loads a script or stylesheet from
  another site.
"""

import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "site"))

import apiref  # noqa: E402

# (title, url, kind): one known symbol per language and a few pages.
EXPECTED = [
    ("Session.poll", "api/python/termite_tui.html#Session.poll", "python"),
    ("App.run_test", "api/python/termite_tui.app.html#App.run_test", "python"),
    ("DataTable", "api/python/termite_tui.widgets.html#DataTable", "python"),
    ("assert_snapshot", "api/python/termite_tui.testing.html#assert_snapshot", "python"),
    ("Session.Poll", "api/go/termite.html#Session.Poll", "go"),
    ("RunTest", "api/go/tui-tuitest.html#RunTest", "go"),
    ("NewButton", "api/go/tui-ui.html#NewButton", "go"),
    ("AssertSnapshot", "api/go/termitetest.html#AssertSnapshot", "go"),
    ("termite_open", "api/c/termite-h.html#termite_open", "c"),
    ("TermiteNode", "api/c/termite-h.html#TermiteNode", "c"),
    ("TERMITE_CAP_FOOTER_ACTIONS", "api/c/termite-h.html#TERMITE_CAP_FOOTER_ACTIONS", "c"),
    ("termite_document_label", "api/c/termite_authoring-h.html#termite_document_label", "c"),
    ("Session::poll", "api/cpp/termite-hpp.html#Session.poll", "cpp"),
    ("authoring::announce", "api/cpp/termite_authoring-hpp.html#authoring.announce", "cpp"),
    ("Install", "guides/install.html", "page"),
    ("Search", None, None),  # the search page itself is not indexed
]


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids, self.duplicates, self.external = set(), [], []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            if attrs["id"] in self.ids:
                self.duplicates.append(attrs["id"])
            self.ids.add(attrs["id"])
        source = attrs.get("src") if tag == "script" else attrs.get("href") if tag == "link" else None
        if source and re.match(r"^(?:[a-z]+:)?//", source):
            self.external.append(source)


def parse(path, cache={}):
    if path not in cache:
        page = Page()
        page.feed(path.read_text(encoding="utf-8"))
        cache[path] = page
    return cache[path]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    site = Path(sys.argv[1]).resolve()
    failures = []
    script = (site / "search-index.js").read_text(encoding="utf-8")
    prefix = "window.TERMITE_SEARCH_INDEX = "
    if not script.startswith(prefix):
        sys.exit("search-index.js does not define window.TERMITE_SEARCH_INDEX")
    index = json.loads(script[len(prefix):].rstrip().rstrip(";"))
    entries = index["entries"]
    found = {(title, url, kind) for title, url, kind, _, _ in entries}
    for title, url, kind in EXPECTED:
        if url is None:
            if any(entry[1] == "search.html" for entry in entries):
                failures.append("the search page is in its own index")
        elif (title, url, kind) not in found:
            failures.append(f"search index has no {kind} entry {title!r} -> {url}")
    kinds = {entry[2] for entry in entries}
    for kind in ("page", "section", "python", "go", "c", "cpp"):
        if kind not in kinds:
            failures.append(f"search index has no {kind} entries")
    if not any(kind == "section" and url.startswith("guides/") for _, url, kind, _, _ in entries):
        failures.append("search index has no guide sections")

    for title, url, kind, _, _ in entries:
        path, _, anchor = url.partition("#")
        target = site / path
        if not target.is_file():
            failures.append(f"search entry {title!r} points at a missing page: {url}")
        elif anchor and kind != "rust" and anchor not in parse(target).ids:
            failures.append(f"search entry {title!r} points at a missing anchor: {url}")

    api = site / "api"
    for lang in ("python", "go", "c", "cpp"):
        for page in sorted((api / lang).glob("*.html")):
            duplicates = parse(page).duplicates
            if duplicates:
                failures.append(f"{page.relative_to(site)} repeats ids: {', '.join(sorted(set(duplicates))[:5])}")

    for page in sorted(site.rglob("*.html")):
        rel = page.relative_to(site).as_posix()
        if rel.startswith(("api/termite/", "api/termite_render/", "api/src/")):
            continue
        for source in parse(page).external:
            failures.append(f"{rel} loads {source} from another site")

    modules = apiref.python_reference() + apiref.c_reference()
    go = apiref.find_go()
    if go is None:
        failures.append("no Go toolchain to check the Go doc comments (set GO)")
    else:
        modules += apiref.go_reference(go)
    for gap in apiref.undocumented(modules):
        failures.append(f"no doc comment: {gap}")

    if failures:
        print("site check failed:\n  " + "\n  ".join(failures), file=sys.stderr)
        sys.exit(1)
    counts = {kind: sum(1 for entry in entries if entry[2] == kind) for kind in sorted(kinds)}
    print("site check passed: " + ", ".join(f"{count} {kind}" for kind, count in counts.items()))


if __name__ == "__main__":
    main()
