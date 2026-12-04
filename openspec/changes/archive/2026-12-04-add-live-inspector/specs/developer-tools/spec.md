## ADDED Requirements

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
