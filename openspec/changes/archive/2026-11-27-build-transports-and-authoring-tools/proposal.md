# Build transports and authoring tools

## Why

Milestone 4 established shared input, widget, and frame behavior across the six language APIs. Applications now need to run that behavior in terminal viewports and browser sessions, render selected widgets on alloc-only Rust targets, and diagnose layout and styling changes during development.

## What changes

- Extend live terminal sessions with fullscreen, fixed, and inline viewports, capability discovery, cursor control, redraw, and inline scrollback insertion.
- Add a browser transport that uses the shared normalized input and frame contracts.
- Provide a native Rust alloc-only rendering profile for a documented subset of the shared rendering primitives and widgets.
- Expose deterministic replay, component and cell inspection, snapshot export, stylesheet reload, runtime diagnostics, and idiomatic composition helpers.
- Keep existing constructors, events, and ABI-major-1 snapshots compatible. Publish evidence for the profiles tested in this milestone.

## Capabilities

### New capabilities

- **rendering-and-platforms** Frame buffers, viewport modes, backend selection, browser transport, and alloc-only Rust.
- **developer-tools** Deterministic replay, snapshots, stylesheet diagnostics, inspection, and authoring helpers.

## Impact

The Rust runtime, terminal and browser adapters, and existing foreign bindings gain additive APIs. Browser transport and the alloc-only profile have separate installation and verification contracts. The feature-parity release retains the wider [Textual and Ratatui coverage inventory](../2026-12-02-specify-upstream-feature-parity/feature-inventory.md).
