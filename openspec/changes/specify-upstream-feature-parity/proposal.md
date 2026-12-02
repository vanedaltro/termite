# Specify Textual and Ratatui feature parity

## Why

Termite needs a reviewable contract for the graphical and application features promised by the project definition. A pinned catalog and capability scenarios make it possible to assess coverage as the library and its six language APIs grow.

## What Changes

- Verify equivalent behavior for the full documented terminal UI scope of Textual 8.2.8 using a pinned inventory linked to each requirement. Retain Ratatui 0.30.2 as a behavioral reference for existing capabilities.
- Replace the Ratatui-backed terminal implementation and remove all direct, optional and transitive Ratatui packages from the release.
- Plan staged delivery over the existing foundation and add cross-language, platform and installed-artifact acceptance.
- Describe host-specific integrations and equivalents for upstream implementation mechanisms and assets.

## Capabilities

### New Capabilities

- **application-model** Component lifecycle, messages, reactive state, timers, workers, scoped application output subscriptions, clipboard export, and terminal bell.
- **layout-and-scrolling** Geometry, layout composition, fractional size bounds, docking, layers, aligned reveal and animated scrolling.
- **portability-contract** Feature coverage, installation and equivalence across APIs.

### Modified Capabilities

- **styling-and-motion** Extend the delivered transitions with the remaining cascade, theme, decoration, and widget part styling contracts.
- **content-and-editing** Add TextArea syntax profiles, incremental Markdown, and selection and copy across mounted content.

- **input-and-navigation** Extend the delivered workspace behavior with pointer and focus notifications, consecutive click counts, screen modes, widget maximize and restore, reusable help panels, and managed timed notifications. Add binding tables with namespace titles, grouped aliases, and inline help.
- **interactive-widgets** Extend the header with an optional formatted clock and deterministic wall-time source. Add opt-in styled labels, structured list items, inline header and footer styles, oriented rules and formatted large digits.
- **visualization-widgets** Add opt-in chart axes, overlay legends, fractional dataset coordinates and filled-area series.
- **rendering-and-platforms** Deliver Termite-owned terminal output while preserving supported backends, viewport semantics, and public frame behavior.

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

Use the [maintainer review index](design.md#maintainer-review) to review
the remaining designs, their sequencing, and the declared host profiles.

- Close the remaining application model, compositor, style and navigation requirements using the current retained runtime and versioned C ABI.
- Reconcile the [pinned inventory](feature-inventory.md) with Textual's documented TUI surface. Verify each named widget, style property and terminal UI behavior using Rust, C, C++, Python, Go and Lua consumer artifacts where applicable.
- Replace Ratatui buffers, frame output, viewport painting and backend wrappers. Verify the resolved dependency graphs and workspace lockfile after removal.
- Carry forward the supported terminal, browser and alloc-only profiles from Milestone 5. Publish the verified platforms, capabilities, behavioral equivalents and unsupported combinations.
- Use the [first-pass audit](release-audit.md) to prioritize implementation and pinpoint where existing suites need stronger assertions.
- Complete the pinned color-state selectors through a shared session policy, with native palette and grayscale behavior verified against the supported display profiles. The [terminal color policy design](design.md#proposed-terminal-color-policies) is ready for maintainer review.
- Add standalone loading indicators and owner-bound component covers with reduced motion, visual customization and covered input handling. The [loading cover design](design.md#proposed-loading-indicators-and-component-covers) is ready for maintainer review.
- Add optional fractional gradient progress bars and independent status slots. The [progress presentation design](design.md#proposed-progress-bar-gradient-and-status) records the proposed behavior and release checks.
- Cover the standalone boolean radio and separate radio-set cursor and commit behavior through opt-in choice modes. The [radio interaction design](design.md#proposed-standalone-radio-buttons-and-radio-sets) is ready for maintainer review.
- Expand literal tabs in rendered text with consistent display-cell measurement, paint and hit targets. The [rendered-tab design](design.md#proposed-tab-stops-in-rendered-text) is ready for maintainer review.
- Add per-line stylesheet padding to intrinsic measurement, wrapping, paint and hit geometry. The [line padding design](design.md#proposed-stylesheet-line-padding) is ready for maintainer review.
- Add stylesheet stream layout with content-sized rows, retained placements, and existing scroll and focus routing. The [stream layout design](design.md#proposed-stylesheet-stream-layout) is ready for maintainer review.
- Add stylesheet screen overlays and independent viewport constraints for ordinary mounted components. The [overlay placement design](design.md#proposed-screen-overlays-and-placement-constraints) is ready for maintainer review.
- Add explicit optimal and greedy width expansion, sharing measurement and allocation with the existing flow and grid solvers. The [expansion design](design.md#proposed-optimal-width-expansion) is ready for maintainer review.
- Add clock-driven stylesheet transitions for cascaded paint and geometry with defined timing, interruption and discrete values. The [transition design](design.md#proposed-stylesheet-transitions) is ready for maintainer review.
- Add delayed automatic tooltips for mounted components, with inherited content and viewport-aware placement. The [tooltip design](design.md#proposed-automatic-hover-tooltips) is ready for maintainer review.
- Extend canvas and chart drawing to the remaining pinned subcell marker modes. Share the occupancy and color rules across shapes and plotted series. The [subcell raster design](design.md#proposed-subcell-raster-for-drawing-and-charts) has [local language and display evidence](release-audit.md#subcell-raster-and-chart-markers).
