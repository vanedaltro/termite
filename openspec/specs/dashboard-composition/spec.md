# dashboard-composition Specification

## Purpose
Define integrated dashboard behavior and conformance across the runtime, layout, styling, and language APIs.

## Requirements

### Requirement: Keyed dashboard updates
The dashboard SHALL preserve compatible keyed panel state and expose lifecycle events across view submissions. Validation failure SHALL preserve the active view.

#### Scenario: Replace a dashboard panel
- GIVEN a scrolled panel and an unrelated focused button are mounted
- WHEN the panel is replaced with a different component type and the button is retained
- THEN the original panel SHALL unmount, the replacement SHALL mount, and the button SHALL retain focus

### Requirement: Atomic reactive invalidation
Termite SHALL apply a batch of keyed text, style, and scroll changes atomically and report affected keys and the required invalidation. Paint-only changes SHALL reuse existing geometry.

#### Scenario: Update an activity label
- GIVEN a mounted label in a measured dashboard
- WHEN its text changes without altering its assigned dimensions
- THEN the frame SHALL show the new text with the same geometry and component identity
- AND the change report SHALL identify the label and paint invalidation

#### Scenario: One update in a batch is invalid
- GIVEN a valid text change and an unsupported scroll change on the same label
- WHEN the changes are submitted together
- THEN the runtime SHALL reject the batch and preserve the original frame and component state

### Requirement: Owner-scoped background updates
The dashboard SHALL apply timer and worker updates on the session owner and expose completion, failure, and cancellation as semantic events.

#### Scenario: A cancelled generation reports late
- GIVEN a mounted activity panel owns a repeating timer and an exclusive worker
- WHEN the worker is superseded and the panel is unmounted before either worker finishes
- THEN late completions SHALL leave the active view unchanged and the removed timer SHALL stop producing updates

### Requirement: Deterministic dashboard geometry
The dashboard SHALL arrange docks, grid tracks, spans, layers, and scroll clips in integer cells using stable rounding and ordering.

#### Scenario: Shrink and scroll a layered dashboard
- GIVEN a bottom dock, a grid containing a spanning panel, a scrolling activity panel, and a badge above that panel
- WHEN the viewport shrinks, the activity panel scrolls, and an input targets the overlap
- THEN the dock SHALL remain at the bottom, content SHALL clip to the new regions, and the badge SHALL receive the input while visible

### Requirement: Theme and stylesheet resolution
The dashboard SHALL support changing themes, resolving state selectors and token references, and reporting stylesheet validation failures without discarding the active stylesheet.

#### Scenario: Theme change under limited color support
- GIVEN a focused button matches conflicting style rules on an indexed-color terminal profile
- WHEN the theme changes and a malformed stylesheet replacement is submitted
- THEN output SHALL reflect the cascade winner and indexed fallback, and the malformed stylesheet SHALL yield a diagnostic without changing the active rules

### Requirement: Cross-language dashboard fixture
The shared APIs SHALL support an equivalent dashboard workload through native Rust, C, C++, Python, Go, and Lua, including clipped custom drawing.

#### Scenario: Replay from clean consumer builds
- GIVEN the same dashboard data, virtual clock, and terminal profile in each language
- WHEN the test applies resize, focus, theme, timer, worker, and custom-draw inputs
- THEN semantic events, component state, resolved geometry, and styled cells SHALL match across all six APIs
