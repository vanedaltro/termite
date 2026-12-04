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
- Resizable split panes (ABI 1.NEXT): a `split` scene node and `Node::split`
  arrange two or more panes horizontally or vertically, nested as needed,
  with draggable one-cell dividers (pointer capture, resize pointer shapes,
  and `splitter-divider`, `splitter-divider-hover` and
  `splitter-divider-active` widget parts), keyboard resizing on the focused
  split, initial sizes and minimum and maximum sizes in cells or fractions,
  collapsible panes, and proportional resizing with the terminal. Sizes are
  kept by keyed resubmission, reported by `widget_state` and `split_resized`
  events, and set with `set_split_sizes` and `set_split_collapsed`. The
  showcase has a new `split` scene.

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
