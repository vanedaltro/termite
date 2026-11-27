# input-and-navigation Specification

## Purpose
Define consistent workspace interaction across Termite transports and language APIs.

## Requirements

### Requirement: Input normalization and targeting

Termite SHALL normalize reported key codes, text, modifiers and key phases, pointer and wheel events, terminal focus, paste and resize. Termite SHALL expose transport capability fallbacks and deliver pointer events to the valid capture owner before hit testing.

#### Scenario: Captured drag and paste

- GIVEN a mounted control has pointer capture and a separate control has text focus
- WHEN the pointer moves outside the capture owner's bounds and bracketed paste arrives
- THEN the movement SHALL reach the capture owner and the focused control SHALL receive one paste event

### Requirement: Scoped shortcuts and focus

Termite SHALL support explicit focus, traversal past disabled controls, scoped shortcut priorities, and hints that reflect the active winning bindings.

#### Scenario: Competing shortcuts

- GIVEN a focused control and its enclosing screen register different priorities for the same shortcut
- WHEN the user requests key hints and presses the shortcut
- THEN the displayed hint SHALL match the higher-priority binding and its action SHALL be emitted once

### Requirement: Screen stacks and overlays

Termite SHALL support named screens, suspend and resume events, modal dialogs with results, popovers, tooltips, and notifications. A modal SHALL contain focus and restore a valid prior focus upon dismissal.

#### Scenario: Dismiss a modal

- GIVEN a focused control opens a modal over a screen with a visible tooltip
- WHEN the user traverses the modal and dismisses it with a result
- THEN traversal SHALL stay inside the modal, the result SHALL be reported, and focus SHALL return to the prior valid target or a deterministic fallback

### Requirement: Command discovery and invocation

Termite SHALL expose searchable command providers with labels, descriptions, availability, cancellation, and semantic invocation. The workspace SHALL expose a command palette, help, and active key hints.

#### Scenario: Filter and invoke

- GIVEN a provider supplies available and unavailable matches and an earlier query is superseded
- WHEN the provider returns both results and the user invokes an available match
- THEN stale results SHALL be discarded, unavailable entries SHALL remain noninvokable, and the selected action SHALL be emitted once
