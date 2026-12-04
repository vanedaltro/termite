# Changelog

All notable changes to Termite are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). The C ABI has its own version,
reported by `termite_abi_version()`; a new ABI minor version only adds
operations, so clients built against an older 1.x ABI keep working.

## [Unreleased]

### Added

- A project website for GitHub Pages, built by `site/build.py` from the
  repository's examples, screenshots and guides, with a five-step to-do list
  tutorial (`tutorial_1` to `tutorial_4` examples and `examples/python/todo.py`)
  and the Rust API documentation.
- An opt-in live inspector (devtools, ABI 1.NEXT). Start it with
  `Session::start_devtools`, the `devtools_start` document operation or
  `TERMITE_DEVTOOLS=1`. A browser inspector served on 127.0.0.1 behind a
  random token shows the component tree, the stylesheet rules that match a
  component with their specificity and winning values, widget state, a
  filterable event log of input, actions, focus changes and widget outcomes,
  and frame timings. Stylesheet edits apply through the watched-file reload
  path. Selecting a component outlines it in the terminal, and F12 toggles a
  terminal inspect mode that names the component under the mouse. The
  `devtools` Cargo feature provides the server, and the C library includes
  it. A session that never starts the inspector is unchanged. See
  [the live inspector guide](docs/devtools.md).

## [0.1.0] - Unreleased

The first release. It covers the terminal UI feature catalog of Textual 8.2.8
through one Rust runtime and its C, C++, Python, Go and Lua bindings, at C ABI
1.126.

### Added

- **Runtime, layout and styles:** keyed and reactive updates, timers and
  workers, grid, dock and stream layout, layers and overlays, scroll regions,
  CSS-style stylesheets with transitions, breakpoints and widget parts, themes,
  and custom cell and subcell drawing.
- **Input and navigation:** normalized keyboard, mouse and paste input,
  capture, scoped shortcuts and keymaps, screen stacks, modal focus,
  focusable containers, maximize and restore, a fuzzy command palette and
  help panels.
- **Content and widgets:** styled text and Markdown (including streamed
  Markdown), logs, fields with validation, restrictions, templates,
  completion providers and a suggestion menu, a multiline editor with
  built-in and grammar-based syntax highlighting, buttons, toggles, radio
  sets, floating selects, lists, trees, tables, tabs, tooltips,
  notifications and loading covers.
- **Visualization and motion:** charts with axes and legends, sparklines,
  progress bars with gradients, digits, rules, a calendar, a header clock,
  and clock-driven animation with reduced-motion support.
- **Transports and tools:** fullscreen, fixed and inline terminal viewports,
  opt-in termina, termion and termwiz backends, a browser transport, an
  alloc-only renderer for bare-metal targets, SVG export, inspection, and a
  JSON scene protocol shared by every binding.
- **Python packaging:** the `termite-tui` package on PyPI, as wheels for
  Linux x86_64 (manylinux_2_28) and macOS arm64 that bundle the native
  library; `just wheel` builds one locally.
- **Examples:** a quick-start counter in all six languages, the widget
  gallery, a dashboard, a workspace, showcase scenes, and four example apps
  (launcher, request console, database monitor and calculator).

### Fixed

- The Go binding no longer aborts with "non-Go code set up signal handler
  without SA_ONSTACK flag" when the terminal is resized.

[Unreleased]: https://github.com/vanedaltro/termite/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/vanedaltro/termite/releases/tag/v0.1.0
