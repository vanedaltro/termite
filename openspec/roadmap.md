# Termite development roadmap

Milestones 1–5 are complete. **Milestone 6 is the feature-parity release**, with two release gates: remove Ratatui from every Termite dependency profile and verify the documented terminal UI capabilities of Textual 8.2.8. The [feature-parity change](changes/specify-upstream-feature-parity/proposal.md) defines the work, and its [pinned inventory](changes/specify-upstream-feature-parity/feature-inventory.md) also tracks the existing Ratatui behavior reference.

## Delivered milestones

- **Foundation:** All six language APIs run the counter and pass the same styled-frame replay, staged consumer checks, and terminal lifecycle checks. [Foundation tasks](changes/archive/2026-11-27-establish-termite-foundation/tasks.md)
- **Runtime, layout, and styles:** The dashboard combines keyed and reactive updates, timers, workers, grid and dock layout, scrolling, themes, and clipped drawing. The native live dashboard and all six staged replays passed on x86-64 Linux and arm64 macOS. [Dashboard requirements](specs/dashboard-composition/spec.md) · [Dashboard tasks](changes/archive/2026-11-27-build-runtime-layout-and-styles/tasks.md)

- **Input and navigation.** The workspace demonstrates normalized input, capture, scoped shortcuts, screen stacks, modal focus, and command discovery. Linux and macOS passed the same six-language replay and live terminal checks. [Requirements](specs/input-and-navigation/spec.md) · [Milestone tasks](changes/archive/2026-11-27-build-input-and-navigation/tasks.md)

- **Content, widgets, and motion.** The interactive gallery covers editing, collections, visualizations, and animated geometry and colors. ABI 1.3 exposes the same content operations to the foreign bindings. Linux and macOS passed the 191-step replay across all six APIs and the live terminal checks. [Milestone tasks](changes/archive/2026-11-27-build-content-widgets-and-motion/tasks.md) · [Gallery requirements](specs/widget-gallery/spec.md)

- **Transports and authoring tools.** ABI 1.4 adds session options and terminal capabilities. The milestone includes fixed and inline terminal viewports, opt-in fullscreen backends, browser transport, alloc-only Rust, and shared replay, inspection, SVG export, stylesheet diagnostics, and composition. [Milestone tasks](changes/archive/2026-11-27-build-transports-and-authoring-tools/tasks.md) · [Verified profiles](changes/archive/2026-11-27-build-transports-and-authoring-tools/acceptance.md)

## Development milestones

| Milestone | Depends on | Deliverable and completion evidence | OpenSpec work |
| --- | --- | --- | --- |
| Foundation | Foundation review | Interactive counter with matching actions and styled cells across all six languages, plus terminal lifecycle and consumer-install checks | [Foundation tasks](changes/archive/2026-11-27-establish-termite-foundation/tasks.md) |
| Runtime, layout, and styles | Foundation | Resizable dashboard with keyed updates, timers, workers, grid, docks, layers, scroll regions, themes, and custom drawing. Snapshots verify resize, clipping, and style precedence | [Milestone 2 implementation](changes/archive/2026-11-27-build-runtime-layout-and-styles/proposal.md) · [Runtime and compositor](changes/specify-upstream-feature-parity/tasks.md#2-extend-the-runtime-and-compositor) |
| Input and navigation | Runtime, layout, and styles | Workspace with keyboard and mouse routing, overlays, modal results, and a command palette. Interaction fixtures verify shortcut priority, hit testing, and focus restoration | [Input and navigation spec](specs/input-and-navigation/spec.md) |
| Content, widgets, and motion | Layout, styles, and navigation | Gallery with rich text, Markdown, logs, forms, trees, tables, editors, charts, canvas, calendar, and animation. Catalog checks cover widget behavior and a controlled clock verifies motion | [Gallery requirements](specs/widget-gallery/spec.md) · [Motion requirements](specs/styling-and-motion/spec.md) · [Milestone tasks](changes/archive/2026-11-27-build-content-widgets-and-motion/tasks.md) |
| Transports and authoring tools | Shared frame and input contracts | Inline and fixed viewports, supported terminal backends, browser transport, native Rust alloc-only rendering, inspection, and live stylesheet reload. Verify each with its documented platform or runtime profile | [Rendering and platforms](specs/rendering-and-platforms/spec.md) · [Developer tools](specs/developer-tools/spec.md) · [Verified profiles](changes/archive/2026-11-27-build-transports-and-authoring-tools/acceptance.md) |
| Feature-parity release | Applicable milestones above | Termite-owned terminal rendering with a Ratatui-free Cargo graph. The published support matrix links the complete pinned Textual TUI catalog to passing consumer tests and documents terminal fallbacks and host-specific profiles | [Release tasks](changes/specify-upstream-feature-parity/tasks.md#milestone-6-execution-order) |

Milestone 6 starts with a [release scope](changes/specify-upstream-feature-parity/proposal.md) and [first-pass evidence audit](changes/specify-upstream-feature-parity/release-audit.md). The audit identifies runtime, layout, style and navigation work and shows where case-level or installed-consumer evidence is still required.

- **Termite-owned terminal output.** Main at `48ca463` passed the dependency verifier and the hosted Ubuntu and macOS conformance workflow. Repeat those checks on the final parity candidate. [Hosted baseline](https://github.com/vanedaltro/termite/actions/runs/46327827883)
- **Complete Textual TUI coverage.** Retained stream layout, width expansion, and screen overlays and constraints have passing local replays through all six staged APIs. The remaining stylesheet and widget cases are tracked in the active change. [Layout evidence](changes/specify-upstream-feature-parity/release-audit.md#screen-placement-constraints) · [Parity tasks](changes/specify-upstream-feature-parity/tasks.md)
- **Shared content and visualization.** Configurable editor tabs, optional paragraph trimming, and shared subcell drawing and chart markers pass local replays in all six languages. The subcell cases also pass live Chromium and terminal checks. [Editor tabs](changes/specify-upstream-feature-parity/release-audit.md#document-tab-geometry-and-input) · [Paragraph trimming](changes/specify-upstream-feature-parity/release-audit.md#paragraph-wrap-trimming) · [Shared marker raster](changes/specify-upstream-feature-parity/release-audit.md#subcell-raster-and-chart-markers)
- **Floating Select.** ABI 1.78 adds floating, bordered, searchable, clearable and required selects. They pass local replays in all six languages, PTY input and Chromium. [Select evidence](changes/specify-upstream-feature-parity/release-audit.md#floating-select-in-abi-178)

## Review and release checks

- Use the active change's proposal, design, specs, and tasks as the scope for implementation. Run `openspec status --change <name>` to check artifact progress.
- Run `openspec validate --all --strict` when updating the specification. Run the applicable implementation checks and record their results before marking tasks complete.
- Verify new shared behaviors through staged consumer artifacts and compare semantic actions, state, and styled cells across the language APIs. Add terminal, browser, or alloc-only checks where the requirement depends on that profile.
- Archive an implementation change after delivery and verification. Keep the feature-parity inventory active until the release checks establish coverage for the pinned baseline.
