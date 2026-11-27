# Content, widgets, and motion design

## Runtime

Keep widget models and actions in the Rust core. Extend the existing keyed composition and focus rules so replacing compatible nodes preserves edit, selection, and scroll state where specified. Keep visible geometry and routing consistent. Widget events carry stable identifiers and typed payloads.

## Content and editing

Use a shared grapheme-aware line layout for styled text, Markdown, logs, and editable content. Distinguish plain text from explicit markup and represent links as semantic targets with terminal-dependent rendering. Model documents, selections, undo, and redo independently of the viewport. Apply the existing normalized key and paste inputs to fields and editors, and make validation and suggestion outcomes observable.

## Controls and drawing

Use stable row, column, and item keys so selection can survive sorting, updates, and hiding content. Directory entries come from a host-supplied provider. Give canvas commands a deterministic draw order and clip at the cell boundary. Progress, calendar, and chart widgets share the same clipped frame API. The gallery should expose state and semantic actions alongside the rendered views.

## Motion and compatibility

Advance transitions using the existing session clock. Headless fixtures advance it explicitly. Interrupted transitions start from their current rendered value. Reduced motion resolves the destination deterministically. Add new operations and replies to the existing document interface through capability negotiation. Preserve previous event meanings and ABI layouts.

## Verification

Use native behavior tests and the [gallery checkpoints](gallery-conformance.md) across all six staged APIs. Check independent event, state, and styled-cell expectations on Linux and macOS. Verify the native gallery in a pseudoterminal, then rerun the counter, dashboard, and workspace suites.
