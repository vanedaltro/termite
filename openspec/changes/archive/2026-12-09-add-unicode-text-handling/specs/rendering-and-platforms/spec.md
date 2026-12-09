## ADDED Requirements

### Requirement: Browser text input and composition
The browser and WebAssembly transports SHALL attach a hidden text input at the caret cell reported by each frame, SHALL send `compose` inputs for composition start, update and end, SHALL send `text` inputs for committed text from `beforeinput` and for keys whose value has more than one scalar, and SHALL NOT forward key events that belong to a composition or a dead key.

#### Scenario: Composition in Chromium
- GIVEN the browser transport with a focused field
- WHEN synthetic composition start, update and end events with `にほん` and then `日本` are dispatched
- THEN the session SHALL receive matching `compose` inputs and the field value SHALL become `日本` only after the end event

#### Scenario: Emoji picker text
- GIVEN the browser transport with a focused field
- WHEN a `beforeinput` event inserts `👍🏽` without key events
- THEN the field value SHALL end with `👍🏽`

### Requirement: Alloc-only text module
The shared text module (segmentation, width profiles, bidi reordering) SHALL be available in the alloc-only rendering crate without the standard library, and SHALL add only dependencies that build without the standard library under the existing license policy.

#### Scenario: Embedded build
- GIVEN the alloc-only consumer build
- WHEN it lays out a bidirectional corpus line
- THEN it SHALL build without the standard library and paint the same cells as the full runtime
