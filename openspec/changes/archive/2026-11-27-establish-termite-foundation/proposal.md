# Establish the Termite foundation

## Why

Terminal applications in Rust, C, C++, Python, Go, and Lua should be able to share one implementation of layout, rendering, focus, and input. Termite needs a small interactive application that exercises those behaviors in every language before its public widget catalog grows. The [graphical feature roadmap](../../../../docs/graphics-roadmap.md) defines the broader Textual-inspired product direction, including styling, animation, and rich widgets in every language.

## What Changes

- Provide a native Rust API for composing terminal components and handling semantic actions.
- Run the same component tree against an interactive terminal or a deterministic in-memory session.
- Provide a versioned C ABI and C++, Python, Go, and Lua wrappers.
- Build the same counter example in all six languages, with styled text, focus traversal, button activation, resize behavior, and clean exit.

## Capabilities

### New Capabilities

- **terminal-runtime** covers session lifecycle, normalized input, drawing, and headless execution.
- **component-ui** covers composition, layout, styling, focus, and actions.
- **language-bindings** covers the C ABI and equivalent behavior across all supported language APIs.

### Modified Capabilities

## Impact

Creates the initial Rust workspace and foreign-language API. Proposed dependencies include Ratatui for rendering and Crossterm for terminal I/O. Linux and macOS are proposed for the first end-to-end acceptance matrix. Windows support and registry releases need separate acceptance criteria.
