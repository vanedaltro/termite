# rust-immediate-mode Specification

## Purpose
Rust applications can own their loop and redraw every frame through an immediate-mode API (`termite::immediate`) that presents frames through the retained renderer, mixes with retained views, and gives Ratatui users a porting path through an unpublished compatibility crate outside the workspace.

## Requirements

### Requirement: Immediate-mode terminal
The Rust API SHALL provide an immediate-mode terminal whose application owns the loop. Each draw SHALL start from blank cells at the current size, run the drawing closure and present the frame through the retained renderer, so diffing, output, color policy, fallbacks, snapshots and SVG export are unchanged. It SHALL open live, headless or over a session, and a renderer SHALL present frames through a session another transport owns.

#### Scenario: Frames replace each other
- GIVEN a headless immediate terminal
- WHEN one frame writes two rows and the next frame writes one cell
- THEN the second frame SHALL show only that cell, the frame count SHALL be two, and each frame SHALL report how many frames were drawn before it

#### Scenario: A whole-frame redraw writes only changed cells
- GIVEN two consecutive frames that redraw the whole screen and differ in one digit
- WHEN the second frame is diffed against the first as the live terminal does
- THEN exactly one cell SHALL be written, a third identical frame SHALL write nothing, and a PTY run of the demo SHALL write a small fraction of the first frame's bytes when one list selection changes

#### Scenario: A failed fallible draw keeps the previous frame
- GIVEN a terminal showing a frame
- WHEN a fallible draw closure, or a retained node drawn into the frame, fails
- THEN the draw SHALL return the error and the terminal SHALL still show the previous frame

#### Scenario: Present through a browser page
- GIVEN an immediate renderer and a headless session served by an in-process browser page
- WHEN the page's dispatch callback presents a new frame for a key press
- THEN the page's next frame response SHALL contain the new cells

### Requirement: Immediate frame and buffer
A frame SHALL expose its area, its buffer, widget and stateful-widget rendering, and a cursor shown only for that frame. The buffer SHALL hold cells with a symbol, style and width in absolute coordinates, ignore writes outside its area and keep wide glyphs whole: a write over part of one clears all of it, and one that would cross the right edge is not written. Style changes SHALL be patches that keep unset fields.

#### Scenario: Wide glyphs and style patches
- GIVEN a buffer whose background was set first
- WHEN a string with a wide glyph is written with a foreground-only style, and later one cell over the glyph's continuation is written
- THEN the glyph SHALL occupy two cells with the original background, and the second write SHALL clear the whole glyph

#### Scenario: Cursor per frame
- GIVEN a frame that places the cursor inside the area
- WHEN the next frame does not place it, and a third places it outside the area
- THEN the session cursor SHALL be at the position after the first frame and hidden after the other two

### Requirement: Constraint layout
The immediate API SHALL split a rectangle into rows or columns from `Length`, `Min`, `Max`, `Percentage`, `Ratio` and `Fill` constraints with margins, spacing and flex placement, in whole cells and a documented order: overflow shrinks fixed sizes before minimums, and free space goes to fills, then minimums, then maximums, then the flex mode. Shares SHALL be rounded by the largest remainder and never exceed the space.

#### Scenario: Fills share exactly
- GIVEN three `Fill(1)` constraints over ten columns
- WHEN the layout is split
- THEN the widths SHALL be 4, 3 and 3

#### Scenario: Overflow shrinks fixed segments first
- GIVEN `Length(2)`, `Min(6)` and `Min(6)` over eight columns
- WHEN the layout is split
- THEN the widths SHALL be 0, 4 and 4, and for any area the sizes SHALL add up to at most its length

#### Scenario: Flex places free space
- GIVEN two `Length(2)` segments over ten columns
- WHEN the flex mode is start, end, center, space-between, space-evenly or legacy
- THEN the segments SHALL start at the documented columns, and legacy SHALL grow the last segment

### Requirement: Immediate widgets
The immediate API SHALL define widget and stateful-widget traits whose rendering draws into a rectangle of the buffer, the stateful form with state the application keeps between frames. It SHALL provide a block with borders, title and padding drawn as the stylesheet's borders are, a paragraph, a tab bar, a selectable scrolling list with state, and a clear widget, and Termite's data widgets SHALL draw as immediate widgets with the same cells as their retained nodes.

#### Scenario: A list keeps its selection visible
- GIVEN a four-item list with the last item selected in a two-row area
- WHEN it is drawn
- THEN it SHALL scroll so the selection is on the last row with the highlight symbol and style

#### Scenario: State survives frames
- GIVEN a stateful widget and a list state owned by the application
- WHEN two frames draw them
- THEN the widget's state SHALL have been updated twice and the list SHALL keep its offset

### Requirement: Immediate and retained rendering mix
A frame SHALL draw any retained node into a rectangle with the terminal's theme and stylesheet, keeping paint order with later immediate drawing, and the retained API SHALL provide an immediate region node painted by a callback at its laid-out size.

#### Scenario: A retained node in a frame
- GIVEN an immediate terminal with a stylesheet coloring a node id
- WHEN a frame draws a bordered block, a retained label with that id inside it, and then one cell over the label
- THEN the label SHALL appear inside the border with the stylesheet color and the later cell SHALL replace its first letter

#### Scenario: An immediate region in a retained view
- GIVEN a retained bordered panel containing an immediate region whose stylesheet height fills the panel
- WHEN the view is drawn
- THEN the callback SHALL receive the region's laid-out size and its cells, including a retained node it draws, SHALL appear inside the panel

#### Scenario: Immediate and retained demos match
- GIVEN the immediate demo and its retained version for the same state
- WHEN both draw every tab at three sizes and with a scrolled list
- THEN their attributed snapshots SHALL be identical

### Requirement: Immediate events
An immediate terminal SHALL report input decoded as for a retained session, resizes with the new size, messages posted through the session's waker or from the loop's thread, and runtime results, and SHALL wait for them with a timeout or as a future on any executor. A wake without a message SHALL end a wait early.

#### Scenario: Resize
- GIVEN a headless immediate terminal
- WHEN a resize is injected and the event is read
- THEN the event SHALL report the new size and the next frame's area SHALL have it

#### Scenario: Posts and wakes from other threads
- GIVEN a terminal waiting 30 seconds for an event
- WHEN another thread posts a message, and later wakes the terminal
- THEN the first wait SHALL return the message and the second SHALL return without an event, both well before the timeout

#### Scenario: A Tokio task posts a result
- GIVEN a Tokio runtime and a task holding the terminal's waker
- WHEN the task posts a payload and the loop awaits the next event
- THEN the loop SHALL receive the payload and can draw it

### Requirement: Ratatui compatibility adapter
An optional, unpublished adapter crate SHALL implement Ratatui's backend over an immediate terminal and SHALL draw Ratatui widgets and stateful widgets into immediate frames, converting colors and modifiers. It SHALL be a separate Cargo workspace with its own lockfile.

#### Scenario: Ratatui widgets match Ratatui's test backend
- GIVEN a Ratatui terminal on Ratatui's test backend and another on the Termite backend
- WHEN both draw the same blocks, paragraph, gauge, list and sparkline, and then a changed selection
- THEN every cell's symbol, colors, bold and reverse attribute SHALL match after each draw

#### Scenario: Ratatui widgets inside a Termite frame
- GIVEN an immediate frame with Termite text
- WHEN a Ratatui block and a stateful Ratatui list are drawn into regions of it
- THEN their cells SHALL replace the frame's cells in those regions only, and an area partly off screen SHALL be clipped
