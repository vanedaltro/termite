# accessibility Specification

## Purpose
Termite describes every screen to assistive technology: a semantic tree derived on demand from the component tree, announcements, an opt-in terminal screen-reader mode, an ARIA mirror in the browser and WebAssembly painter, accessible palettes with contrast checks, and reduced motion across every animation, available through the scene protocol and every language binding without changing default output.

## Requirements

### Requirement: Semantic tree derived from the component tree
A session SHALL derive an accessibility tree from the arranged component tree of its active screen. Each node SHALL have a key and a WAI-ARIA 1.2 role. Nodes that are not displayed or are covered by a modal screen SHALL be left out, and unnamed layout containers SHALL be folded into their parent.

#### Scenario: Layout containers fold away
- GIVEN a column containing a row with a labelled checkbox and a button, and no accessibility overrides
- WHEN the accessibility tree is requested
- THEN the checkbox and the button SHALL be children of the screen's root node with roles `checkbox` and `button` and their labels as names
- AND the row and column SHALL not appear in the tree

#### Scenario: A modal screen hides the screen beneath
- GIVEN a modal screen pushed over a screen with three buttons
- WHEN the accessibility tree is requested
- THEN the modal's root SHALL have role `dialog` and the modal state
- AND none of the three buttons beneath SHALL appear

### Requirement: Semantic node properties
When applicable, a semantic node SHALL carry a name, a description, a value (text, current, minimum and maximum), states (focused, focusable, disabled, selected, expanded, checked including mixed, pressed, read-only, required, invalid, busy, modal, multiline, multiselectable), a heading or tree level, a position in set and set size, an orientation, a live-region politeness, relationships (labelled-by, described-by, controls, active descendant) and its arranged cell bounds.

#### Scenario: A tree item reports its place
- GIVEN a tree whose cursor is on the second of three children of an expanded root
- WHEN the accessibility tree is requested
- THEN that `treeitem` SHALL be focused and selected, at level 2 and position 2 of 3, and the root item SHALL be expanded

### Requirement: Large widgets expose visible rows
Tables, trees, logs and lists SHALL expose only their arranged rows as semantic nodes, each with its index, together with the total row count, so the size of the tree is proportional to what is on screen.

#### Scenario: A large table
- GIVEN a focusable table with 100,000 rows of which 20 are arranged on screen
- WHEN the accessibility tree is requested
- THEN the table SHALL have role `grid` with 20 row nodes, each with its row index, and the row count SHALL be 100,000

### Requirement: No accessibility cost without a consumer
A session SHALL derive and retain the accessibility tree only while a consumer exists: a query, the screen-reader mode, a browser mirror or an events poll.

#### Scenario: A session that never asks
- GIVEN a session that never requested the accessibility tree, enabled the screen-reader mode or connected a browser mirror
- WHEN frames are rendered
- THEN the session SHALL not derive or retain an accessibility tree

### Requirement: Built-in role mapping
Every component kind, choice kind and pane mode SHALL have a documented built-in mapping to a role, a name source, and the values and states it reports. Names SHALL fall back from an explicit override to the widget's label or prompt, then the border title, then the tooltip, then the help text. Charts, sparklines and plots SHALL expose a textual description instead of their glyphs.

#### Scenario: Choice kinds map to ARIA roles
- GIVEN a checkbox, a switch, a radio choice, a select and a multi-select
- WHEN the accessibility tree is requested
- THEN their roles SHALL be `checkbox`, `switch`, `radiogroup` with `radio` children, `combobox`, and `listbox` with the multiselectable state
- AND the checked, selected and expanded states SHALL match their `widget_state`

#### Scenario: Tabs report the selected tab
- GIVEN panes in tab mode with three panes and the second active
- WHEN the accessibility tree is requested
- THEN a `tablist` SHALL contain three `tab` nodes named by the pane labels, the second selected and at position 2 of 3, and the tab SHALL control the `tabpanel`

#### Scenario: A chart is described, not drawn
- GIVEN a line chart titled "CPU" with two series
- WHEN the accessibility tree is requested
- THEN the chart SHALL have role `figure` with role description `chart`, the name "CPU", and a description naming both series and their axis ranges
- AND no braille or block glyph SHALL appear in any name, description or value

### Requirement: Accessibility overrides
Applications SHALL be able to set or override a node's role, name, description, value text, live politeness, role description and relationships, and to hide a decorative node and its subtree, through `Node::with_accessible` in Rust and an optional `accessible` object on scene protocol nodes. An unknown role or a relationship to a key that is not mounted SHALL be rejected as an invalid view. Existing scenes SHALL render unchanged.

#### Scenario: Name and hide through the scene protocol
- GIVEN a scene with a drawing whose `accessible` object is `{"role":"img","name":"Network map"}` and a rule whose `accessible` object is `{"hidden":true}`
- WHEN the accessibility tree is requested
- THEN the drawing SHALL appear as `img` named "Network map" and the rule SHALL not appear

#### Scenario: An unknown role is rejected
- GIVEN a scene node with `"accessible": {"role": "spinner"}`
- WHEN the scene is submitted
- THEN the submission SHALL fail with an invalid view error and the previous scene SHALL stay mounted

### Requirement: Announcements
A session SHALL queue announcements with polite or assertive politeness from `Session::announce` and the `announce` operation. It SHALL announce managed notifications (assertive for the error severity, polite otherwise, with the severity, title and body in the text) and field validation failures (assertive). The session SHALL keep the last 50 announcements.

#### Scenario: A notification is announced
- GIVEN a consumer of accessibility events
- WHEN the app shows a warning notification titled "Disk" with the body "90% full"
- THEN one polite announcement with the text "Warning: Disk. 90% full" SHALL be queued

### Requirement: Live regions
A node marked live SHALL announce its name or value when it changes. Announcements for one node SHALL be coalesced to at most one per 500 ms of session clock, keeping the latest value, and progress bars SHALL announce at most at each 10% step and on completion. Charts, clocks and sparklines SHALL not be live unless the application marks them.

#### Scenario: Rapid live changes are coalesced
- GIVEN a label marked `live: polite` whose text changes every 100 ms on a controlled clock
- WHEN the clock advances one second
- THEN at most two announcements SHALL be queued for it and the last SHALL carry the latest text

### Requirement: Accessibility queries
The scene protocol SHALL provide `accessibility_tree`, returning the focused key and the nodes in depth-first order with parent and depth; `accessibility_text`, returning the linear screen-reader rendering of the current screen; and `accessibility_events`, returning focus, name, value and state changes and announcements since the previous call. The browser inspector SHALL be allowed to run the first two.

#### Scenario: Tests read the tree and the text
- GIVEN the widget gallery in a headless session at 120 by 40 cells
- WHEN `accessibility_tree` and `accessibility_text` are requested
- THEN the replies SHALL match stored snapshots, and the same replies SHALL be produced through Rust, C, C++, Python, Go and Lua

#### Scenario: Events report a focus move
- GIVEN a consumer that has called `accessibility_events` once
- WHEN Tab moves focus from one button to another and `accessibility_events` is called again
- THEN the reply SHALL contain one focus change naming the second button

### Requirement: Terminal screen-reader mode
A live or headless session SHALL offer an opt-in screen-reader mode, enabled through session options, the `accessibility` open option, or `TERMITE_SCREEN_READER=1` when the app samples the environment. In this mode the session SHALL write a linear transcript in the normal screen buffer instead of painting cells, SHALL leave the cursor after the last written line, and SHALL keep reduced motion on.

#### Scenario: Focus changes are read as lines
- GIVEN a screen with a select named "Theme" showing "dark" and a button "Save", in screen-reader mode
- WHEN the user presses Tab
- THEN the transcript SHALL gain exactly one line "button Save, 2 of 2 controls"

### Requirement: Screen-reader transcript content
The transcript SHALL contain the screen title and an outline of landmarks, headings and controls when a screen opens or changes, one line per focus change, one line per value or state change of the focused node, and one line per announcement, prefixing assertive ones with "Alert:". Review keys SHALL reread the focused item, write the screen outline again, and replay recent announcements.

#### Scenario: Review keys reread
- GIVEN screen-reader mode with a focused checkbox and two earlier notifications
- WHEN the user presses the reread-focus, read-screen and replay-announcements review keys
- THEN the transcript SHALL gain the focused item with its description, the screen outline, and the two notification announcements

### Requirement: No decorative output in screen-reader mode
In screen-reader mode the session SHALL not use the alternate screen, absolute cursor positioning, colour or blink, and SHALL not write box-drawing, block element, braille or chart glyphs.

#### Scenario: The gallery in a pseudo-terminal
- GIVEN the widget gallery in screen-reader mode in a pseudo-terminal
- WHEN the screen opens and the user tabs through every control
- THEN the written bytes SHALL contain no alternate-screen, absolute cursor-position or SGR blink sequence and no box-drawing, block element or braille character

### Requirement: Colour is never the only cue
Built-in widgets SHALL keep focus, selection, checked state and validation failures distinguishable without colour, and the semantic tree SHALL carry each of those states.

#### Scenario: States survive no-colour mode
- GIVEN a list with a selected item, a focused button and an invalid input with the no-colour preference enabled
- WHEN the frame is rendered
- THEN each state SHALL be visible through text attributes or markers in the cells and SHALL be present in the accessibility tree
