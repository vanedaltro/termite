# Design: API references and site search

## Context

The website is a static site built by `site/build.py` with the Python
standard library only. It must stay self-contained: no CDN scripts, no
external fonts, everything generated at build time. Rustdoc output is copied
under `api/` when `--api target/doc` is given. Every internal link is checked
before the build succeeds.

## Goals and non-goals

- Goals: one reference per binding language, generated from the source of
  the same commit; a search over every page and API symbol that works with
  the keyboard and a screen reader; a CI check that keeps both complete.
- Non-goals: replacing rustdoc; documenting the Lua module (it has no doc
  comments to extract; the API index still links its source); a search
  server or a third-party search library.

## Decisions

### 1. Python: `inspect` over the source package

`site/apiref.py` puts `bindings/python` first on `sys.path` and imports the
public modules. Importing does not load the native library (it is loaded on
first use), so the build needs no compiled artifact. Public names come from
`__all__`, or the classes and functions a module defines itself.
Signatures come from `inspect.signature` and show the annotations as
written in the source: the modules use `from __future__ import annotations`,
so those strings are exactly what the author wrote, and resolving them with
`typing.get_type_hints` would fail for names imported under `TYPE_CHECKING`
(such as `Unpack`) and would expand aliases like `ComposeResult`. Overrides
without a docstring show the docstring of the member they override, as
`inspect.getdoc` does. A second public name for a class (`Editor` for
`TextArea`) is shown as an alias. Docstrings are reStructuredText-style:
paragraphs, `::` literal blocks, `>>>` examples, bullets, ``code`` and the
`:class:`/`:meth:`/`:func:` roles, which become links when they resolve.

Alternative considered: `pdoc` or Sphinx pinned in CI. Rejected: a download
in the site build, a second rendering style, and the site build would no
longer run with the standard library alone.

### 2. Go: a `go/doc` program, not `go doc` text

`site/godoc/main.go` (its own module, standard library only) uses
`go/build` to pick each package's files for linux/amd64 with cgo enabled, so
the output does not depend on the host, then `go/doc` for the exported
declarations, and prints JSON: each const/var group, function, type and
method with its doc comment, its declaration (printed with `go/printer`
without the doc comment and body, keeping comments inside struct and const
blocks) and its source line. Parsing `go doc -all` text would lose the
grouping and the positions. Doc comments render like `go/doc/comment`:
paragraphs, indented code blocks, lists, `# ` headings and `[Name]` links.

The build finds Go through `GO`, `target/toolchains/go/bin/go` or `PATH`.
Without one (or with `--skip-go`) it leaves the Go reference out with a
warning, and the Go index page says how to include it, so the site still
builds with the standard library alone. CI installs Go 1.24 with
`actions/setup-go`, and the site check fails when the Go symbols are missing
from the index, so CI cannot publish a site without the Go reference.

### 3. C and C++: a declaration parser for these headers

The headers are written in a regular style, so a small scanner suffices: it
skips string and character literals and comments while matching braces,
reads each declaration up to `;` or `{` outside parentheses, skips function
bodies, private and protected class members, `friend` and `using`
declarations and `detail` namespaces, and attaches the comment block
directly above a declaration (a blank line detaches it). Anonymous enums
become constant tables titled from their comment; consecutive `#define`
lines become one group (the capability bits and the event-loop features).
Overloads merge into one entry with every signature. Capability rows link to
the first guide section that mentions the macro, found by scanning the
guides with the site's own heading-anchor rules; the Python and Go
capability constants link to the C rows.

Alternative considered: Doxygen or libclang. Rejected: a large external
dependency for four headers.

### 4. Search index and search box

After the pages are written, the build parses each page's `<main>` with
`html.parser` into the title, the `h1`–`h3` headings with ids and a short
excerpt of the text after each, skipping code, navigation and the rustdoc
pages; adds every API item (and constant row) with its kind, module and
first sentence; and, when rustdoc is published, the items listed on each
crate's `all.html`. It writes `search-index.js` as
`window.TERMITE_SEARCH_INDEX = {...}`: a script, not JSON, so the search
also works from `file://` where `fetch` is blocked. The script loads the
first time the box is focused.

The search box is a `<form role="search">` in the header that submits to
`search.html`, so it degrades to a page load without JavaScript. Its input
is a WAI-ARIA 1.2 combobox controlling a `listbox`: typing filters, Up and
Down move `aria-activedescendant` (focus never leaves the input), Enter
opens the chosen result or, with none chosen, the search page; Escape closes
the list or clears the box; Tab closes it; `/` focuses the box from anywhere
outside a text field. A visually hidden `role="status"` region announces the
result count. Ranking is exact name, last name segment, prefix, substring,
then context and excerpt, with a bonus for an exact query (`Session::poll`)
and for the language of the API page being read. `python:`, `go:`, `c:`,
`cpp:`, `rust:` and `guide:` prefixes filter by kind.

### 5. Completeness check

`apiref.undocumented()` lists items that could carry a doc comment and have
none (struct fields, attributes and enum rows are covered by their parent's
comment). `tests/verify_site.py` fails on any, and also checks that the index
names known symbols of every language and that each entry's page and anchor
exist, that generated pages have unique ids, and that no page outside
rustdoc loads a script or stylesheet from another origin.

## Risks and trade-offs

- The C/C++ parser understands the style of these headers, not all of C++.
  A new construct it cannot read fails the build or shows up in the
  reference, where review catches it.
- The completeness check makes an undocumented public binding item a CI
  failure. That is the intent of Milestone 11's "every public item is
  documented", and `python3 site/apiref.py` lists what to fix.
- The index grows with the API (about 450 KB with rustdoc). It is loaded
  lazily, once per page, and cached by the browser.
