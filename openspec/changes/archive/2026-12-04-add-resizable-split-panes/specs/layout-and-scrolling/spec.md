## ADDED Requirements

### Requirement: Split pane layout
Termite SHALL provide an opt-in split container in Rust and the scene protocol that arranges one or more panes horizontally or vertically, nested as needed, with one-cell dividers between neighbours. Pane sizes SHALL follow optional initial, minimum and maximum lengths in cells or fractions of the shared space, and existing node kinds SHALL lay out as before.

#### Scenario: Panes share the space between dividers
- GIVEN a 32-column horizontal split of three panes sized 6 cells, half the shared space, and unsized
- WHEN it is laid out
- THEN two dividers take one column each and the panes receive 6, 15 and 9 columns
- AND each divider paints a line with a grip at its middle and its cells hit test to the split while pane cells hit test to the pane's node
- AND a vertical split nested in a pane arranges its own panes in rows inside that pane

#### Scenario: Dividers clip and route correctly with scrolling, overlays and maximize
- GIVEN a split inside a scroll region beneath an overlay
- WHEN the region scrolls and the pointer moves over the divider and the overlay
- THEN the divider paints and takes input only where it is visible in the viewport, and the overlay takes the cells it covers
- AND when a pane is maximized the split and its dividers are not painted or hit, and restoring brings them back with their sizes

#### Scenario: Stylesheet parts paint divider states
- GIVEN a stylesheet that sets `splitter-divider-color`, `splitter-divider-hover-color` and `splitter-divider-active-background`
- WHEN a divider is idle, hovered and dragged
- THEN the idle part, the hover part and the active part over the hover part paint the divider in turn

### Requirement: Split pane resizing
The user SHALL resize the two panes beside a divider by dragging it with pointer capture or by keyboard input while the split has focus, within each pane's limits.

#### Scenario: A captured drag resizes the neighbouring panes
- GIVEN a split whose divider is under the pointer, which reports the resize pointer shape
- WHEN the user presses the left button on the divider, moves across the neighbouring pane and releases
- THEN every move routes to the split and resizes only the two neighbours within their minimum and maximum sizes
- AND the press focuses the split, no event is reported before the release, and the release reports one `split_resized` event with the new sizes
- AND after the release the pointer reaches the pane under it again

#### Scenario: The focused split resizes from the keyboard
- GIVEN a focused split with two dividers and a step of three cells
- WHEN the user presses Right, Left, Home, Down and End without modifiers
- THEN the active divider moves three cells at a time and then to each limit, Down selects the next divider, and each change reports `split_resized`
- AND the active divider paints in the focused style while modified keys leave the sizes unchanged

### Requirement: Collapsible split panes
A collapsible split pane SHALL collapse to no cells and expand to its previous size by a double click on an adjacent divider, Enter or Space on the focused split, or an operation.

#### Scenario: Collapsible panes collapse and expand
- GIVEN a split whose first pane is collapsible and contains the focused button
- WHEN the user double-clicks the divider
- THEN the pane takes no cells, its neighbour takes them, the grip shows the collapsed side, focus leaves the hidden pane, and `split_resized` reports the collapse
- AND Enter on the focused split or `set_split_collapsed` expands the pane to its previous size, and dragging a collapsed pane open past its minimum expands it
- AND collapsing a pane that is not collapsible is rejected

### Requirement: Split pane size persistence
User sizes SHALL scale with the split when the terminal resizes, SHALL be retained by keyed resubmission, and SHALL be reported through widget state and events and set by operations in all six APIs.

#### Scenario: Terminal resizes scale user sizes within the limits
- GIVEN a split whose user has dragged its divider and whose second pane has a minimum size
- WHEN the terminal grows, shrinks below the proportional minimum and returns to its original width
- THEN the sizes scale in proportion, the second pane keeps its minimum while the first gives up cells, and the original sizes return exactly
- AND before any user resize a cell length stays fixed while the terminal changes size

#### Scenario: Sizes persist and can be set by the application
- GIVEN a split whose user has resized its panes
- WHEN the application resubmits the split with the same orientation and pane keys
- THEN the user's sizes, collapsed panes and active divider are kept, and changing the pane keys starts from the declared lengths
- AND `set_split_sizes` resolves fractions against the shared space, fits the lengths to the limits and reports `split_resized` when they changed
- AND a wrong number of lengths, a fraction outside 0 to 1, an empty pane list, a cell minimum above a cell maximum, an initially collapsed pane that is not collapsible or a zero step is rejected

#### Scenario: Split panes replay through every binding
- GIVEN the shared split pane fixture
- WHEN it replays through the native runtime and the C, C++, Python, Go and Lua bindings
- THEN every binding returns the same layout, cell paint, pointer shapes, widget state, events and operation replies
