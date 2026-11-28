# Specify Textual and Ratatui feature parity

## Why

Termite needs a reviewable contract for the graphical and application features promised by the project definition. A pinned catalog and capability scenarios make it possible to assess coverage as the library and its six language APIs grow.

## What Changes

- Define requirements for the observable feature families in Textual 8.2.8 and Ratatui 0.30.2, with a pinned inventory linked to each requirement.
- Plan staged delivery over the existing foundation and add cross-language, platform and installed-artifact acceptance.
- Describe host-specific integrations and equivalents for upstream implementation mechanisms and assets.

## Capabilities

### New Capabilities

- **application-model** Component lifecycle, messages, reactive state, timers and workers.
- **layout-and-scrolling** Geometry, layout composition, docking, layers and scrolling.
- **portability-contract** Feature coverage, installation and equivalence across APIs.

### Modified Capabilities

- **styling-and-motion** Extend the delivered transitions with the remaining cascade, theme, and decoration contracts.

- **input-and-navigation** Extend the delivered workspace behavior with component enter and leave events, descendant focus notifications, screen modes, and reusable help panels.

### Delivered in Milestone 4

The [content, widgets, and motion change](../archive/2026-11-27-build-content-widgets-and-motion/tasks.md)
delivered styled content, editing, interactive and visual widgets, and clock-driven transitions.
The inventory links those requirements to their living specs.

### Delivered in Milestone 5

The [transports and authoring tools change](../archive/2026-11-27-build-transports-and-authoring-tools/tasks.md)
delivered terminal viewport and backend profiles, browser transport,
alloc-only Rust rendering, and shared replay and authoring tools.

## Impact

Extends the Termite design across the shared runtime, rendering, public APIs, conformance fixtures, transport adapters and optional Rust profiles. The [foundation change](../archive/2026-11-27-establish-termite-foundation/proposal.md) supplies the base runtime and binding contracts.

## Milestone 6 review

- Close the remaining application model, compositor, style and navigation requirements using the current retained runtime and versioned C ABI.
- Build a conformance index from the [pinned inventory](feature-inventory.md). Verify each named widget and style property with an applicable assertion. Verify shared behavior through Rust, C, C++, Python, Go and Lua consumer artifacts.
- Carry forward the supported terminal, browser and alloc-only profiles from Milestone 5. Publish the verified platforms, capabilities, behavioral equivalents and unsupported combinations.
- Use the [first-pass audit](release-audit.md) to prioritize implementation and pinpoint where existing suites need stronger assertions.
