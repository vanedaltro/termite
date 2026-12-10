# Termite graphical feature roadmap

> **Status:** historical. This page is the plan written before the first
> milestone. Every capability in the table below was delivered by Milestone 6
> (0.1.0), and later milestones added more. The current plan is the
> [development roadmap](../openspec/roadmap.md).

Termite aims to offer the graphical breadth of Textual in a terminal, through native Rust, C, C++, Python, Go, and Lua APIs. Visual behavior should stay consistent across languages. The [confirmed upstream feature inventory](https://textual.textualize.io/widget_gallery/) and the [source review](research/termite-tui-architecture.md) guide the roadmap.

The [pinned OpenSpec feature inventory](../openspec/changes/archive/2026-12-02-specify-upstream-feature-parity/feature-inventory.md) also covers Ratatui rendering primitives, terminal profiles and Textual application features.

## The original OpenSpec sequence

| Capability | Target features | Proof application |
| --- | --- | --- |
| Foundation | Typed component tree, row and column layout, basic theme styles, keyboard focus, headless snapshots, native Rust and all five foreign interfaces | Counter in all six languages |
| Layout and scrolling | Grid, responsive sizing, docking, padding, borders, clipping, horizontal and vertical scrolling, scrollbars, sticky regions and layers | Resizable dashboard with docked navigation and independently scrolling panels. [Textual layout](https://textual.textualize.io/guide/layout/) |
| Styling and themes | Terminal CSS-style type, ID and class selectors, focus/hover/disabled states, specificity, variables, reusable theme roles, light/dark themes and runtime theme switching. Include RGB colors, text attributes, border variants, tint, and cell-based opacity and overlays where terminals permit | Switchable dashboard themes with style-state snapshots. [Textual CSS](https://textual.textualize.io/guide/CSS/) · [Textual styles](https://textual.textualize.io/guide/styles/) · [Textual themes](https://textual.textualize.io/guide/design/) |
| Input and navigation | Mouse targeting and capture, key bindings, paste, screen stack, modal focus trapping and restoration, tooltips, notifications, tabs and searchable command palette | Workspace with keyboard and mouse navigation, a palette, and modal dialogs. [Textual input](https://textual.textualize.io/guide/input/) · [Textual screens](https://textual.textualize.io/guide/screens/) · [Textual command palette](https://textual.textualize.io/guide/command_palette/) |
| Rich content and widgets | Styled spans and markup, hyperlinks, Markdown, rich logs, progress bars, indicators, sparklines, lists, trees and directory browsing, data tables, selection controls, forms and validated input, masked input, and multiline editing with syntax highlighting | Widget gallery and a data browser with a table, tree and editor. [Textual content](https://textual.textualize.io/guide/content/) · [Textual widgets](https://textual.textualize.io/widget_gallery/) |
| Animation and reactive updates | Timed and eased transitions for color, position, size and other supported styles, loading effects, invalidation for affected layout and paint, and reduced-motion behavior | Animated panels and theme transitions replayed with a controlled clock. [Textual animation](https://textual.textualize.io/guide/animation/) · [Textual reactivity](https://textual.textualize.io/guide/reactivity/) |
| Authoring workflow | Stylesheet reload and inspection, deterministic interaction testing, and a published gallery of equivalent examples | Edit a theme during a running demo and replay the same interaction script in each binding. [Textual devtools](https://textual.textualize.io/guide/devtools/) · [Textual testing](https://textual.textualize.io/guide/testing/) |

## Cross-language acceptance

The [Milestone 6 release gates](../openspec/roadmap.md#development-milestones) required complete behavioral coverage of the pinned Textual terminal UI catalog and Termite-owned terminal rendering with a Ratatui-free dependency graph.

Each capability should define semantic events, input and focus behavior, headless fixtures, and terminal capability fallbacks. Add the runtime feature in Rust and expose it through the versioned ABI where it is part of the shared UI surface. Verify the same behavior through the six language APIs before calling that capability complete.

Keep terminal capabilities explicit. Color depth, hyperlink support, mouse reporting, Unicode cell width, and available keyboard protocols vary by emulator. Specify observable fallbacks and exercise those fallbacks in headless snapshots.

The graphics roadmap covers terminal rendering and interaction. Textual's Python APIs, Rich integration, and browser deployment inform separate design decisions.
