# Tasks: API references and site search

## 1. Reference generators

- [x] 1.1 Add `site/apiref.py` with the shared `Module` and `Item` model and the Python reference (`inspect` over `bindings/python`, annotations as written, inherited docstrings for overrides, aliases, enum and constant tables).
- [x] 1.2 Add `site/godoc` (`go.mod`, `main.go`): a standard-library `go/doc` program that prints the exported API of the five Go packages as JSON for linux/amd64 with cgo; `go vet` passes.
- [x] 1.3 Add the C and C++ header parser: functions, types, structs, enums, `#define` groups, classes with public members, overload merging, comments directly above declarations.
- [x] 1.4 Render `api/python/`, `api/go/`, `api/c/` and `api/cpp/` in `site/build.py` with doc-comment rendering per format, symbol links, source links, capability rows linked to their guide sections, a side navigation and the new API index; include the generated pages in the link check.
- [x] 1.5 Find Go through `GO`, `target/toolchains/go/bin/go` or `PATH`; without one, or with `--skip-go`, leave the Go reference out with a warning and a note.

## 2. Documentation gaps

- [x] 2.1 Docstrings for the public Python items that had none (about 190 across `termite_tui`, `app`, `widgets`, `testing` and `authoring`); `mypy --strict` passes.
- [x] 2.2 Go doc comments for the root package types, methods and node helpers, the error and worker-state groups and the `String`/`Error` methods; the capability constants in one documented block; `gofmt` clean.
- [x] 2.3 Comments for `TermiteHandle`, `TermiteStatus`, the status, node, input and event enums, `TermiteNode`, `TermiteEvent`, the capability bits, `termite_runtime`, `termite_runtime_reply`, `termite_close`, `termite_inject`, `termite_poll`, `termite_draw` and `termite_event_loop_features`, and for the undocumented helpers in `termite_authoring.h`, `termite.hpp` and `termite_authoring.hpp`. No ABI change (1.147).

## 3. Search

- [x] 3.1 Build `search-index.js` from every page's headings and text, every API item and constant, and rustdoc's `all.html` when `--api` is given.
- [x] 3.2 Add the header search combobox to `site/template.html` and its script to `site/assets/site.js` (lazy index load, ranking, filters, arrows, Enter, Escape, Tab, `/`, live result count) with styles for light and dark.
- [x] 3.3 Add `site/pages/search.html` (works from `?q=`, filters, no-JavaScript note).

## 4. Checks, CI and docs

- [x] 4.1 Add `tests/verify_site.py`: known symbols per language, entry pages and anchors, unique ids, no external scripts or stylesheets, no undocumented public item.
- [x] 4.2 Add `tests/verify_site_search.cjs`: keyboard-only header search, combobox attributes, Escape, Enter, the search page with a filter, and search from `file://`; no fixed sleeps.
- [x] 4.3 Add `just site-check`, pass `GO` to the site recipes, install Go 1.24 in the `site`, `wasm` and Pages jobs and run both checks in the `site` job (Playwright 1.58.2, as the other browser checks).
- [x] 4.4 Update `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md` and the Milestone 11 roadmap bullets.
