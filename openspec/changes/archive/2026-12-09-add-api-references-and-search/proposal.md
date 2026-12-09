# Add API references for Python, Go, C and C++ and a searchable website

## Why

Milestone 11 of the roadmap ("Reference") promises generated API references
for Python (with type hints), Go, C and C++ on the website, and a searchable
docs site.

Before this change the website published only the Rust documentation from
`cargo doc`. The API index linked the C header, the C++ wrapper, the Python
package and the Go module as source files on GitHub, so a Python or Go user
had to read the source to find a signature, and nothing showed which public
items had no documentation at all: about 190 Python methods, properties and
classes, most of the Go root package and a dozen C functions and enum groups
had none. The site had no search, so finding `termite_open`, `Session.poll`
or a guide section meant browsing page by page.

## What Changes

- `site/build.py` generates an API reference per language next to rustdoc:
  - **Python** (`api/python/`): `termite_tui`, `termite_tui.app`,
    `termite_tui.widgets`, `termite_tui.testing`, `termite_tui.authoring` and
    `termite_tui.capture`, read with `inspect` from `bindings/python`:
    signatures with the type hints as written, docstrings, class members,
    nested message classes, enum members and constant groups.
  - **Go** (`api/go/`): the `termite`, `tui`, `tui/ui`, `termitetest` and
    `tui/tuitest` packages, read by a small standard-library `go/doc`
    program in `site/godoc` for linux/amd64 with cgo.
  - **C and C++** (`api/c/`, `api/cpp/`): `termite.h`, `termite_authoring.h`,
    `termite.hpp` and `termite_authoring.hpp`, read by a small parser that
    groups functions, types, enums, `#define` sets and capability bits with
    the comments directly above them. Each capability bit links to the guide
    section that introduces it.
  - Names in doc comments link to their entries; each item links to its
    source line. The API index and a side navigation link every language.
- The site gets a search: `search-index.js` (pages, guide sections and API
  symbols, Rust included when rustdoc is published) and a dependency-free
  search box in the page template that follows the WAI-ARIA combobox
  pattern, plus a `search.html` page with language filters.
- The missing docstrings and doc comments are filled in, with no behaviour or
  ABI change; Go's capability constants become one documented `const` block.
- `tests/verify_site.py` checks the index, its anchors, unique ids, the
  absence of external scripts and that every public item is documented;
  `tests/verify_site_search.cjs` drives the search with the keyboard in
  Chromium. The `site` CI job installs Go 1.24 and Playwright and runs both;
  `just site-check` runs them locally.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `developer-tools`: the website publishes generated API references for
  Python, Go, C and C++ and a keyboard-accessible search.

## Impact

- New files: `site/apiref.py`, `site/godoc/` (`go.mod`, `main.go`),
  `site/pages/search.html`, `tests/verify_site.py`,
  `tests/verify_site_search.cjs`.
- Changed: `site/build.py`, `site/template.html`, `site/assets/site.js`,
  `site/assets/style.css`, the `site`, `wasm` and Pages CI jobs, the
  `justfile` (`site-check`, `GO` passed to the site builds), `README.md`,
  `CONTRIBUTING.md`, `CHANGELOG.md` and the roadmap.
- Doc comments only in `bindings/python/termite_tui`, `bindings/go`,
  `bindings/c`, `bindings/cpp` and `crates/termite-ffi/include/termite.h`.
  The C ABI stays 1.147.
- The Go reference needs a Go toolchain at build time; without one the build
  warns and replaces the Go pages with a note, and the site check fails.
