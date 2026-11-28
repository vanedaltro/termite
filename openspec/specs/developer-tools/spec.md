# developer-tools Specification

## Purpose
Define shared Termite replay, inspection, diagnostics, and authoring tools.

## Requirements

### Requirement: Deterministic replay and snapshots
Termite SHALL provide a headless test driver with event injection, viewport control, logical time, inspectable components and cells, and exportable visual snapshots.

#### Scenario: Deterministic replay and snapshots conformance
- GIVEN a saved fixture drives a component through resize, activation and a timed change
- WHEN the fixture is replayed via all supported APIs
- THEN action streams, component state and snapshots match the fixture expectations

### Requirement: Live stylesheet and diagnostics
Termite SHALL expose stylesheet reload, runtime logs and UI inspection, with errors showing failed source locations while preserving the last valid stylesheet.

#### Scenario: Live stylesheet and diagnostics conformance
- GIVEN an app watches a loaded stylesheet and the file is edited with invalid syntax
- WHEN reload is followed by a valid edit
- THEN the first attempt reports a diagnostic and preserves the frame style, then the valid edit takes effect

### Requirement: Authoring and integration helpers
Termite SHALL provide host-idiomatic composition helpers for styles, text, table rows and layouts, and typed query and render metadata for custom widgets. It SHALL document integration patterns and tracing hooks.

#### Scenario: Authoring and integration helpers conformance
- GIVEN equivalent views are built with Rust helpers and a foreign binding builder
- WHEN both receive the same data
- THEN layout and frame values match and diagnostic events can be associated with the same component keys
