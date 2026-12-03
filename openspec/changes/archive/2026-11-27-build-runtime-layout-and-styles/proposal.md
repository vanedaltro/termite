# Build the runtime, layout, and styles milestone

## Why

The foundation counter proves the shared runtime and bindings. A resizable dashboard will prove that the same APIs can support composed layouts, cascading styles, asynchronous updates, and custom drawing.

## What Changes

- Extend keyed component reconciliation with lifecycle notifications, reactive values, controllable timers, and owner-scoped workers.
- Add deterministic grid and dock layout, ordered layers, scrolling and clipping, themes, a stylesheet cascade, and custom drawing.
- Build the dashboard in native Rust and run its shared conformance workload through Rust, C, C++, Python, Go, and Lua.

## Capabilities

### New Capabilities

- **dashboard-composition** defines integrated behavior and acceptance across runtime, layout, styling, and renderer APIs.

### Modified Capabilities

## Impact

Depends on the completed [foundation](../2026-11-27-establish-termite-foundation/proposal.md). The [parity inventory](../2026-12-02-specify-upstream-feature-parity/feature-inventory.md) owns the broader capability contracts. This change supplies the milestone's implementation scope and integrated fixtures.
