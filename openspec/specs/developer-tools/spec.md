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

### Requirement: Stable snapshot text
Termite SHALL encode a frame as reviewable snapshot text with the frame size, one line of symbols per row, one style letter per cell and a legend of each letter's colors and text attributes, and SHALL expose the same encoder to every API.

#### Scenario: Encode a styled frame deterministically
- GIVEN two headless sessions of the same size and theme submit the same view and receive the same input and clock advances
- WHEN each requests its snapshot text
- THEN both texts SHALL be byte-identical
- AND style letters SHALL follow first appearance in row-major order
- AND a wide glyph SHALL appear once in its text row while its continuation column keeps its own style letter

#### Scenario: Read snapshots from a foreign binding
- GIVEN a Python or Go host and a Rust test render the same scene
- WHEN each stores the snapshot through its testing helper
- THEN the stored files SHALL be byte-identical

### Requirement: Snapshot assertions and reports
Termite SHALL provide snapshot assertions in Rust, Python and Go that compare the current frame with a stored file, fail with a readable cell diff, write the actual frame and a side-by-side HTML report for review, and record or replace snapshots according to an update mode.

#### Scenario: Report a changed frame
- GIVEN a stored snapshot and a frame in which one cell's symbol differs
- WHEN the assertion runs
- THEN it SHALL fail with a diff naming the changed row, both versions of the row and a caret under the changed column
- AND it SHALL leave the stored snapshot unchanged and write the actual frame and an HTML report that outlines the differing cell on both sides

#### Scenario: Report a style-only change
- GIVEN a stored snapshot and a frame whose symbols match but whose colors differ
- WHEN the frames are compared
- THEN the diff SHALL name the affected columns with the old and new styles
- AND renumbered style letters alone SHALL NOT count as a change

#### Scenario: Update or refuse snapshots by mode
- GIVEN the update mode is `always`, `new` or `never`
- WHEN a snapshot is missing or differs
- THEN `always` SHALL write it and pass, `new` SHALL record only a missing snapshot, and `never` SHALL fail and write the actual frame for review
- AND an unset mode SHALL behave as `new`, or as `never` when `CI` is set

#### Scenario: Pass and clean up
- GIVEN review files remain from an earlier failure
- WHEN the snapshot matches
- THEN the assertion SHALL pass and remove the stale actual frame and report

### Requirement: Scripted input pilot
Termite SHALL provide a pilot for headless sessions in Rust and Python that presses keys with modifiers, types and pastes text, clicks a selector, key or cell, resizes the viewport and advances the virtual clock, routing each input before returning its outcome.

#### Scenario: Drive a form
- GIVEN a field and a button are mounted and the field has focus
- WHEN the pilot types text, presses Enter and clicks the button's selector
- THEN the field SHALL submit the typed text and the click SHALL report the button's action and move focus to it
- AND a selector without matches SHALL fail without injecting input

### Requirement: Live website demos

The project website SHALL run the calculator and the quick-start counter live in the browser from a WebAssembly build of the examples' own code, with no server, on the landing page and a playground page. The site SHALL build without the module and show a note in place of each demo. CI SHALL build the module and load the playground in Chromium.

#### Scenario: Use the calculator on the playground

- GIVEN the website built with the WebAssembly module
- WHEN a visitor clicks the 7 and multiply keys of the calculator demo, types 6 and presses Enter
- THEN the painted expression line shows `7 × 6 =`
- AND further typed keys chain on the result

#### Scenario: Use the counter and the to-do list

- GIVEN the website built with the WebAssembly module
- WHEN a visitor clicks the counter's increment and decrement buttons, and types a task into the to-do list and presses Enter
- THEN the painted count follows the clicks
- AND the new task and the done count appear in the to-do list

#### Scenario: Build the site without the module

- GIVEN a checkout without the WebAssembly toolchain
- WHEN the website is built
- THEN the build and its link check succeed
- AND each demo shows a note naming the command that adds the live demo
- AND opening the demo page directly reports that the module is missing
