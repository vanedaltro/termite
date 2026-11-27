# Build content, widgets, and motion

## Why

The first three milestones established a shared terminal runtime and workspace navigation. Applications now need reusable text, editing, selection, visualization, and motion primitives. An interactive gallery will exercise them together across all six language APIs.

## What changes

- Add styled text and Markdown viewers, validated fields, multiline editing, logs, and structured value inspection.
- Add choice controls, lists and directory trees, tables, tabs, and structural widgets.
- Add progress indicators, charts, cell canvas primitives, calendars, and decorative cell art.
- Add deterministic transitions with timing, easing, cancellation, interruption, and reduced motion.
- Deliver a live gallery and an independently checked replay for staged Rust, C, C++, Python, Go, and Lua consumers.

## Capabilities

### New Capabilities

- `content-and-editing`
- `interactive-widgets`
- `visualization-widgets`
- `styling-and-motion`
- `widget-gallery`

### Modified Capabilities

## Impact

Extend the shared runtime and negotiate the gallery document capability through an additive ABI revision. Preserve earlier consumer operations and replay expectations. The parity inventory remains authoritative for features outside this milestone.
