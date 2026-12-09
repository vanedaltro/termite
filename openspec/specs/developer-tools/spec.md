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

### Requirement: Opt-in live inspector
Termite SHALL provide a live inspector that starts only when the application calls the Rust API, sends the `devtools_start` document operation, or opens a live terminal session with `TERMITE_DEVTOOLS=1`. Stopping the inspector, closing the session or dropping it SHALL stop any inspector server thread before returning.

#### Scenario: The environment starts the inspector in a live terminal
- GIVEN an application opens a live terminal session with `TERMITE_DEVTOOLS=1` and `TERMITE_DEVTOOLS_URL_FILE` set
- WHEN the session opens
- THEN the inspector is active and terminal inspect mode is available
- AND when the library includes the inspector server, the file holds the loopback inspector URL and only the user can read it

#### Scenario: Stopping ends the server thread
- GIVEN a session serves the inspector
- WHEN the inspector is stopped, or another serving session is dropped
- THEN the count of running inspector server threads returns to zero and the port no longer accepts connections

### Requirement: No inspector overhead while stopped
While the inspector is stopped, a session SHALL record no inspector events or frame timings, paint no inspector overlay and run no inspector thread. Its frames, routed outcomes and replies SHALL match a session without the inspector.

#### Scenario: A stopped inspector has no effect
- GIVEN two sessions receive the same input, focus changes, actions and draws, and neither starts the inspector
- WHEN the inspector status, event log and frame timings are read, and F12 is routed
- THEN the status reports the inspector inactive with no server and no running server threads
- AND reading the event log or the timings fails as unsupported, and F12 reaches the application
- AND starting the inspector afterwards reports an empty event log and no frame timings

### Requirement: Inspector component tree
The inspector SHALL report the mounted component tree in depth-first order. Each entry SHALL give the component's key, generation, kind, selector id, classes, parent, depth and arranged bounds.

#### Scenario: Tree entries carry selector identity
- GIVEN a column holds a label with an id and a class, and two buttons
- WHEN the inspector tree is requested
- THEN the entries list the column, the label and the buttons in order, with their ids, classes, parents, depths and bounds

### Requirement: Computed style explanation
For a mounted component, the inspector SHALL list the matching stylesheet rules in cascade order. Each rule SHALL give its most specific matching selector, the specificity and the authored declarations. The inspector SHALL mark which declaration supplies each property's final value and SHALL report the painted style of the component's first visible cell.

#### Scenario: Computed style explains the cascade
- GIVEN a stylesheet sets a button's color by type, class and id selectors and its text style by type
- WHEN the computed style of that button is requested
- THEN the rules appear in cascade order with specificities (0, 0, 1), (0, 1, 0) and (1, 0, 0)
- AND only the id rule's color and the type rule's text style are marked applied
- AND the final values name the winning selector, and the painted cell shows the winning color
- AND when a lower-specificity declaration is marked important, it becomes the final value

### Requirement: Inspector event log
While the inspector runs, it SHALL keep a bounded event log of routed input, actions, focus changes, widget outcomes, inspector selections and stylesheet edits. Events SHALL have increasing sequence numbers and session-clock times. The log SHALL support kind and sequence filters and SHALL count the events it drops.

#### Scenario: The event log is a bounded ring buffer
- GIVEN the inspector runs with an event limit of four
- WHEN Tab, Enter on a focused button and Tab are routed
- THEN the log reports input, focus and action events with the action and the old and new focused keys
- AND only the newest four events remain, the dropped count is two, and a sequence filter returns only later events

#### Scenario: Programmatic focus and widget outcomes are logged
- GIVEN the inspector runs and two fields are mounted
- WHEN the application moves focus to the second field and a character is typed into it
- THEN the log records the focus change and the field's widget outcome

### Requirement: Inspector frame timings
While the inspector runs, it SHALL keep the timings of recent drawn frames. Each timing SHALL give a sequence number, whether the frame was laid out, repainted or reused, the render time and, for a terminal, the flush time.

#### Scenario: Timings report each frame's pass
- GIVEN the inspector runs
- WHEN a session draws, draws again unchanged, changes a color and then changes a width
- THEN the timings report a layout, a cached, a paint and a layout pass in order, without flush times for a headless session

### Requirement: Inspector data in every language API
The inspector operations SHALL be part of the document protocol, so the six language APIs return the same replies.

#### Scenario: Data reaches every language API
- GIVEN the shared devtools fixture starts the inspector without a server
- WHEN it is replayed through the Rust, C, C++, Python, Go and Lua APIs
- THEN the tree, computed style, events, selection, inspect mode, stylesheet edits, frame passes and stop replies match in every API

### Requirement: Terminal selection outline
Selecting a component in the inspector SHALL outline its arranged bounds in the presented frame without changing glyphs, hit testing or text targets. Clearing the selection or stopping the inspector SHALL remove the outline.

#### Scenario: The outline covers only the selection
- GIVEN the inspector runs and selects a label
- WHEN the session draws
- THEN the label's edge cells take the outline background and keep their glyphs
- AND cells outside the label are unchanged, and the frame matches the plain frame after the selection is cleared

### Requirement: Terminal inspect mode
While the inspector runs, F12 SHALL toggle a terminal inspect mode that outlines the component under the pointer and labels it with its kind, id, classes, key and size. A left click in inspect mode SHALL select the component instead of activating it. Escape SHALL leave inspect mode.

#### Scenario: Inspect mode in a real terminal
- GIVEN a live terminal session started with `TERMITE_DEVTOOLS=1` shows a button
- WHEN F12 is pressed, the mouse moves over the button and the left button is pressed and released
- THEN the frame shows the inspect banner, then a label naming the button below the pointer and an outline on its cells
- AND the inspector selection is the button and no action is reported
- AND a second F12 leaves inspect mode

### Requirement: Live stylesheet editing
The inspector SHALL show the stylesheet source the session applies and SHALL apply edited source through the same path as a watched stylesheet reload. An invalid edit SHALL keep the last valid stylesheet. Both outcomes SHALL queue a diagnostic, with line and column for errors, and SHALL be recorded in the event log.

#### Scenario: Valid and invalid edits
- GIVEN a session styles a button red and the inspector runs
- WHEN the inspector applies a lime color and then a source with an invalid second declaration
- THEN the frame paints the button lime and keeps it lime after the invalid edit
- AND the invalid edit reports line 2, and both diagnostics are returned by `poll_diagnostic`

### Requirement: Local browser inspector
With the `devtools` feature, an inspector started with a server SHALL serve a self-contained HTML and JavaScript page on an ephemeral 127.0.0.1 port. The page SHALL show the component tree, the computed style, widget state, the filterable event log, frame timings and an editable stylesheet. Starting a server without the feature SHALL fail as unsupported.

#### Scenario: The inspector page drives the terminal
- GIVEN the browser example runs with `--devtools` and its terminal page is open in Chromium
- WHEN the inspector page selects the button, edits its color and applies the stylesheet
- THEN the page lists the matching rules by specificity with overridden declarations struck out and shows the final color
- AND the terminal page outlines the button, then repaints it in the edited color
- AND a click in the terminal page appears as an action in the event log, which filters by kind and text

### Requirement: Browser inspector access control
The browser inspector URL SHALL carry a random token in its fragment. API requests SHALL require the token header and the exact host and origin. The API SHALL run only inspector operations and widget state, forwarded to the session's owner thread.

#### Scenario: Unauthorized requests are refused
- GIVEN the inspector server runs
- WHEN requests arrive with a wrong token, a foreign origin, a foreign host, or a document operation outside the inspector set
- THEN they are refused and the session is unchanged

### Requirement: Terminal output measurement
The testing module SHALL return the bytes the default fullscreen terminal adapter writes to replace one frame with another, using the adapter's own cell diff and escape sequence writer. A missing previous frame, or a previous frame of another size, SHALL count as an erased screen.

#### Scenario: Only changed cells are written
- GIVEN two headless frames that differ in one character of a label
- WHEN the bytes to replace the first frame with the second are requested
- THEN they SHALL contain the changed character and a style reset but not the unchanged text, and replacing a frame with itself SHALL write nothing

#### Scenario: A resized frame repaints
- GIVEN a previous frame of another size than the new frame
- WHEN the bytes to replace it are requested
- THEN they SHALL equal the bytes for the new frame on an erased screen

### Requirement: Frame benchmark suite
The repository SHALL provide an unpublished benchmark crate with criterion benchmarks for full redraws of the system monitor and the widget gallery at 120x40 and 300x100, a label update, scrolling a 100,000-row table and log, pushing 1 and 1,000 points into a live chart, replacing a 500-rule stylesheet, and submitting a scene as protocol JSON. No published crate SHALL depend on it.

#### Scenario: The suite runs in the test pass
- GIVEN `cargo test --workspace --all-targets`
- WHEN the benchmark target runs without `--bench`
- THEN every scenario SHALL build and draw a frame without timing it

### Requirement: Per-frame measurements
For each benchmark scenario the suite SHALL report the median frame time, the heap allocations per frame and the bytes written to the terminal per frame.

#### Scenario: Measurements match the work
- GIVEN the label update and the full redraw of the system monitor at 120x40
- WHEN both are measured with the counting allocator installed
- THEN the label update SHALL write fewer than a twentieth of the full redraw's terminal bytes, both SHALL report allocations, and the full redraw SHALL allocate more

#### Scenario: Scrolling rewrites the visible rows
- GIVEN the table and log scenarios with 100,000 rows each
- WHEN each frame scrolls by one row
- THEN each frame SHALL differ from the previous one and write more than ten times the bytes of a label update

### Requirement: Benchmark regression gate
Continuous integration SHALL run the criterion suite on every pull request against the base branch measured on the same runner in three interleaved rounds, and SHALL fail when a gated benchmark's median per-round slowdown exceeds 15% and every round is more than 7.5% slower. Ungated benchmarks and benchmarks without a baseline SHALL be reported without failing.

#### Scenario: A real regression fails
- GIVEN a gated benchmark 26% to 35% slower in each of three rounds
- WHEN the gate compares the rounds
- THEN it SHALL report the benchmark as regressed and exit with a failure

#### Scenario: Noise does not fail
- GIVEN a gated benchmark 60% slower in one round and within 2% in the other two, and another 25% and 30% slower in two rounds but 4% in the third
- WHEN the gate compares the rounds
- THEN neither SHALL be reported as regressed

#### Scenario: A missing gated benchmark fails
- GIVEN results in which a gated benchmark did not run
- WHEN the gate compares them
- THEN it SHALL fail and name the missing benchmark

### Requirement: Cross-framework comparison
The repository SHALL provide equivalent dashboard, 10,000-line log and counter apps for Ratatui, Termite in Rust, Termite's Python app layer and Textual, and one runner that drives each app through a fixed-size pseudo-terminal and reports time per frame from key to last output byte, bytes per frame and peak memory. The comparison SHALL run only on demand.

#### Scenario: The runner measures a known app
- GIVEN a raw-mode test program that asks for the cursor position, prints the terminal size and then 13 bytes per key
- WHEN the runner's self-test drives it for five keys in a 97x31 pseudo-terminal
- THEN the cursor query SHALL be answered, the program SHALL see 97x31, every step SHALL measure 13 bytes, and the exit status and peak memory SHALL be read

### Requirement: Isolated comparison projects
The Ratatui comparison app SHALL build from its own manifest and lockfile outside the Termite workspace, and the published results SHALL state the machine, the exact versions and the method.

#### Scenario: Ratatui stays out of Termite's graph
- GIVEN the comparison apps in `benchmarks/compare`
- WHEN the dependency profile verifier runs over the workspace manifests, lockfile and every release profile
- THEN no Ratatui package SHALL appear

### Requirement: Mixed-script text corpus
The repository SHALL keep a mixed-script corpus of UTF-8 files and a manifest giving, for each line, its grapheme clusters with UTF-8 byte ranges, its cell widths in the default and ambiguous-wide profiles, the per-code-point width sum, the Unicode source of the expected values, and whether real terminals are known to disagree.

#### Scenario: Disagreement is recorded
- GIVEN a corpus entry whose rendering differs between terminals
- WHEN the manifest is read
- THEN the entry SHALL be flagged and SHALL say which terminals differ and how

### Requirement: Corpus consistency check
Continuous integration SHALL check that the corpus files match the manifest, that the byte ranges tile each line, that the widths add up, and that the clusters equal the running ICU's extended grapheme clusters.

#### Scenario: Corpus check
- GIVEN the corpus and `node tests/verify_text_corpus.cjs`
- WHEN a manifest cluster disagrees with its file line or with ICU
- THEN the check SHALL fail and name the entry

### Requirement: Text benchmarks
The benchmark suite SHALL measure laying out ASCII prose, mixed-script corpus text and bidirectional labels, and typing ASCII and CJK text into an editor; the ASCII layout benchmark SHALL be gated by the regression gate.

#### Scenario: ASCII fast path is gated
- GIVEN a change that makes ASCII text layout more than the gate's threshold slower in every round
- WHEN the Performance workflow compares it with the base branch
- THEN the gate SHALL fail

### Requirement: Accessibility snapshots and inspector view
The testing module and the Python and Go test pilots SHALL assert the accessibility tree and the linear screen-reader text against stored snapshots with the existing snapshot report format. The live inspector SHALL show the accessibility tree beside the component tree, highlight the node under the pointer, and show contrast audit findings as an overlay.

#### Scenario: A snapshot catches a lost name
- GIVEN a stored accessibility snapshot of a form with a labelled input
- WHEN the input's label is removed and the snapshot assertion runs
- THEN the assertion SHALL fail and its report SHALL show the input's name changing from the label to none

#### Scenario: The inspector lists semantic nodes
- GIVEN a running app with the browser inspector open
- WHEN the accessibility view is selected
- THEN it SHALL list the nodes returned by `accessibility_tree` with role, name and states

### Requirement: Generated binding API references

The project website SHALL publish API references for Python, Go, C and C++ next to the Rust documentation, generated at build time from the same commit without downloads: Python signatures with type hints and docstrings, Go declarations and doc comments, and the C and C++ headers' functions, types, constants and capability bits with their comments. The API index and every reference page SHALL link each language.

#### Scenario: Read a Python method with its type hints

- GIVEN the website built from a checkout
- WHEN a reader opens the Python reference for `termite_tui`
- THEN `Session.poll` SHALL be listed with its signature `poll(timeout_ms: int = 0) -> Event` and its docstring
- AND a name in a docstring that refers to another documented item SHALL link to it

#### Scenario: Find a C capability bit and where it is explained

- GIVEN the website built from a checkout
- WHEN a reader opens the C reference for `termite.h`
- THEN the capability bits SHALL be one table with each macro's value
- AND each bit SHALL link to the guide section that introduces it
- AND the Python and Go capability constants SHALL link to the matching C row

#### Scenario: Build without Go

- GIVEN a machine without a Go toolchain
- WHEN the website is built
- THEN the build SHALL succeed with a warning that the Go reference is left out
- AND the Go index page SHALL say how to include it
- AND the site check SHALL fail on that build

### Requirement: Documented public binding API

CI SHALL fail when a public Python, Go, C or C++ API item that can carry a doc comment has none, and SHALL name each such item.

#### Scenario: An undocumented item fails the site check

- GIVEN a new public Go function without a doc comment
- WHEN the site check runs
- THEN it SHALL fail and name the function

### Requirement: Keyboard-accessible site search

Every website page SHALL offer a search over the pages, guide sections and API symbols of every language, from a static index built with the site, without a server or external scripts. The search box SHALL follow the WAI-ARIA combobox pattern with arrow keys, Enter, Escape and a key that focuses it from anywhere on the page.

#### Scenario: Open a C function from a guide with the keyboard

- GIVEN a guide page of the built website
- WHEN the reader presses `/`, types `termite_open`, presses Down and then Enter
- THEN the C reference SHALL open at the `termite_open` entry
- AND while choosing, the input's `aria-activedescendant` SHALL name the option whose `aria-selected` is true

#### Scenario: Search from a local copy

- GIVEN the built website opened from `file://` URLs
- WHEN the reader types `Session::poll` on the C++ reference page
- THEN the C++ method SHALL be the first result

### Requirement: Search results page

The website SHALL have a search page that lists every result for the query in its address and accepts a language filter.

#### Scenario: Filter the search page by language

- GIVEN the search page opened with the query `go: RunTest`
- WHEN the results are listed
- THEN every result SHALL be a Go symbol and the `tuitest` function `RunTest` SHALL be first
