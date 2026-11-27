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
- **styling-and-motion** Stylesheet selectors, themes, decoration and animations.
- **content-and-editing** Styled content, Markdown, logs, input and editing.
- **interactive-widgets** Interactive controls, collections and structural widgets.
- **visualization-widgets** Progress, charts, canvas and calendar.
- **rendering-and-platforms** Frame APIs, backend modes, browser transport and alloc-only profile.
- **developer-tools** Headless replay, snapshots, inspection and authoring tools.
- **portability-contract** Feature coverage, installation and equivalence across APIs.

### Modified Capabilities

- **input-and-navigation** Extend the delivered workspace behavior with component enter and leave events, descendant focus notifications, screen modes, and reusable help panels.

## Impact

Extends the Termite design across the shared runtime, rendering, public APIs, conformance fixtures, transport adapters and optional Rust profiles. The [foundation change](../archive/2026-11-27-establish-termite-foundation/proposal.md) supplies the base runtime and binding contracts. This change defines target behavior for subsequent implementation and remains open for review.
