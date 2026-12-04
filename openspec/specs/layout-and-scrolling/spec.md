# layout-and-scrolling Specification

## Purpose
Define how Termite arranges, clips and scrolls views in terminal cells,
including the geometry shared by painting and input routing.

## Requirements

### Requirement: Cell geometry and nested layouts
Termite SHALL expose integer positions, sizes, rectangles, margins, intersections and offsets, and compose horizontal, vertical, grid, and streaming layouts with box sizing, alignment, fixed, fractional, percentage, ratio, intrinsic, min/max and weighted-fill sizing, gap and flex distribution.

#### Scenario: Cell geometry and nested layouts conformance
- GIVEN two nested containers receive a viewport with an odd number of free cells
- WHEN the same view is laid out twice and then resized
- THEN allocation is deterministic in documented sibling order and all clipped output stays in bounds

#### Scenario: Stylesheet spacing affects layout and hit testing
- GIVEN siblings declare per-edge margins and a bordered widget declares padding
- WHEN the parent arranges and paints its children
- THEN consecutive margins on the flow axis collapse to the larger adjacent margin
- AND padding reduces the content area inside the border while preserving the widget surface and hit region
- AND negative spacing is clipped to the containing region and overlapping widgets follow paint order
- AND a scroll viewport uses the content area remaining after padding and borders

#### Scenario: Sized grid children distinguish their content and border boxes
- GIVEN a stylesheet grid contains padded children with borders, explicit or intrinsic sizes, and size limits
- WHEN the container aligns its tracks and the children align their content
- THEN the size limits apply to the declared box and the widget paints within the resulting content area
- AND inline action targets follow their rendered cells when alignment changes

#### Scenario: Fractional bounds use the flow unit before cell rounding

- GIVEN a 24-cell row contains children sized 3fr and 1fr
- WHEN the first child has a maximum of 1fr
- THEN both children SHALL occupy 12 cells before margins and decoration
- AND changing the first child's maximum to 0fr SHALL allocate all available cells to the second undecorated child
- AND hard cell minimums remain eligible to overflow an exhausted flow
- AND an invalid automatic minimum or maximum SHALL preserve the previous stylesheet

#### Scenario: Measure automatic grid tracks and fit explicitly allocated slots
- GIVEN stylesheet grid children supply definite dimensions and an explicit grid or dock allocates fixed slots
- WHEN the view is arranged or resized
- THEN automatic tracks measure the child's declared box and size limits
- AND children in explicit slots apply stylesheet sizing without expanding the reservation
- AND pointer hits follow the fitted child bounds

#### Scenario: Pointer input follows aligned widget content
- GIVEN an editor or data widget aligns its content within a larger box
- WHEN a pointer selects a displayed grapheme, item, or cell
- THEN the widget resolves the selection using the same content origin used for painting
- AND editor scrolling retains the configured number of visible rows
- AND clearing the alignment restores the authored content origin

#### Scenario: Structural captions align within their reserved regions
- GIVEN a tab or collapsible caption is narrower than its header and a help panel contains text and shortcut hints
- WHEN a stylesheet aligns their content
- THEN the caption shifts within its reserved header row and receives hits at the rendered label
- AND the help text and shortcut hints align as one block

#### Scenario: Structural text changes update intrinsic layout
- GIVEN a header or help widget participates in intrinsic sizing or horizontal overflow
- WHEN the title, shortcut hints, or focused help changes
- THEN cell widths are recomputed from the displayed text
- AND sibling geometry and scroll limits follow the new size

#### Scenario: Flow sizing redistributes space within bounds
- GIVEN a row or column combines fixed, percentage, intrinsic, and fractional dimensions with size limits
- WHEN the viewport is arranged and resized
- THEN fixed and intrinsic children and collapsed margins take their space before fractional allocation
- AND a fractional child at its limit leaves available space for other fractional children
- AND group alignment shifts paint and hit boxes together
- AND a percentage size retains the scroll viewport as its reference while the content moves

#### Scenario: Choose the intrinsic contribution of a fractional child
- GIVEN an auto-width parent contains a fractional child with measurable content
- WHEN a stylesheet changes the child between `expand: greedy` and `expand: optimal`
- THEN greedy can pull the available width into the parent's measurement and optimal contributes the measured child width
- AND after width is established, the existing weighted solver allocates the fractional children or tracks
- AND explicit height and definite width behavior continue to follow their own sizing rules
- AND a reset restores the existing intrinsic behavior

#### Scenario: Fractional stylesheet flow uses adjacent cell edges
- GIVEN a stylesheet row or column computes non-integer child lengths after reserving margins and applying size limits
- WHEN Termite places the children on the main axis
- THEN each child's cell extent comes from flooring its accumulated start and end positions
- AND a fitting sequence keeps its intended total extent without adding or losing cells to independent rounding
- AND paint, clipping, hit testing and scroll limits use the same arranged edges

#### Scenario: Stylesheet reload changes a mounted container's layout
- GIVEN a mounted row or column contains a focused editor with an existing value
- WHEN the stylesheet selects horizontal, vertical, or grid layout
- THEN child geometry follows the selected layout and focus and editor state are retained
- AND scroll offsets clamp to the new extent
- AND clearing the declaration restores the authored direction

#### Scenario: Measure and route a stylesheet stream
- GIVEN a stream contains children with explicit dimensions, margins, and both cell and relative height bounds
- WHEN the viewport is arranged or resized
- THEN children fill the available width after margins and measure intrinsic height at their painted width
- AND adjacent vertical margins collapse and only cell-valued height bounds constrain ordinary stream rows
- AND docks and splits reserve their layer's edges, while absolute offsets leave stream rows in order
- AND painting, focus reveal and pointer hits follow the same placements

#### Scenario: Append without moving the visible stream
- GIVEN a mounted stream is scrolled and a child appends to its unchanged keyed prefix
- WHEN the next frame is drawn
- THEN the prefix placements are reused and the content extent grows while the scroll offset remains stable
- AND explicitly revealing the appended child scrolls it into view
- AND resizing or changing an earlier row invalidates affected placements and recomputes the extent

#### Scenario: Promote and restore a mounted stream item
- GIVEN a scrolled stream contains a focused item that still has its mounted identity
- WHEN a stylesheet promotes the item to a screen overlay
- THEN the stream SHALL exclude its footprint and clamp the previous scroll offset
- AND explicit reveal and pointer input SHALL address the raised item through the screen clip
- AND resetting the overlay SHALL restore flow placement with the same mounted identity and focus

### Requirement: Grid and docking
Grid SHALL support explicit rows and columns, track sizing, gutters and cell spans. Docked and split panes SHALL reserve edges before laying out remaining flow content.

#### Scenario: Grid and docking conformance
- GIVEN a viewport has a docked footer and a grid with a spanning child
- WHEN the viewport shrinks
- THEN the footer retains its defined edge and grid spans honor the remaining area and clipping
- AND a spanning child occupies the gutters between its tracks while uncovered gutters hit the grid container
- AND fixed tracks take space before fractional tracks, whose leftover cells follow declaration order
- AND restoring the original size restores the original track and dock geometry

#### Scenario: Stylesheet grids place children with implicit rows
- GIVEN a stylesheet grid defines a column count, a repeating track list, gutters, and a child that spans rows and columns
- WHEN displayed flow children are arranged without an explicit row count
- THEN placement follows authored order and skips cells occupied by earlier spans
- AND the resolved track sizes and gutters determine the visible rectangles and pointer targets

#### Scenario: Measured grid spans account for existing tracks and gutters
- GIVEN a stylesheet grid contains a child spanning multiple tracks
- WHEN the axis is measured for layout
- THEN fixed tracks, single-track measurements and internal gutters contribute to the required size
- AND, for a span without positive fractional tracks, automatic tracks share any remaining requirement and earlier tracks receive leftover cells
- AND, for a span with positive fractional tracks, intrinsic measurement preserves the authored weights and bounded layout allocates fractional space from the available extent
- AND painting and input use the resolved rectangles and clip to the visible viewport

#### Scenario: Stylesheet splits reserve space before docks
- GIVEN a layout contains a stylesheet split and two stylesheet docks on the same edge
- WHEN the viewport is arranged
- THEN the split reserves its strip before the docks are positioned
- AND the docks share the edge and ordinary flow reserves their largest extent

#### Scenario: Named layers arrange and clip stylesheet flow independently
- GIVEN a stylesheet container has children in two named layers, with a split or dock on one of them
- WHEN the container lays out and scrolls its children
- THEN occupancy and edge reservations apply within their own layer
- AND each layer clips to its own remaining viewport while fixed edges stay in place
- AND changing layer order changes painting and hit testing while preserving the positions within each layer

#### Scenario: Derive item grid columns from a minimum width
- GIVEN an item grid has a minimum column width and more children than fit in one row
- WHEN the container is laid out at several widths
- THEN the column count SHALL be the largest count whose columns meet the minimum, with at least one column
- AND children SHALL fill rows in order, and leftover cells SHALL be distributed across the columns
- AND row heights SHALL stretch children to the tallest member unless stretching is disabled

### Requirement: Positioning and layer composition
The compositor SHALL support offsets, overlay and flow positioning, ordered layers, visibility, excluded layout nodes, shadows and clipped painting; hit testing SHALL use the same visible stacking order.

#### Scenario: Positioning and layer composition conformance
- GIVEN overlapping enabled widgets occupy two layers and the upper widget is visible
- WHEN the user clicks the overlap and then hides the upper widget
- THEN the first click targets the upper widget and a repeat targets the lower widget

#### Scenario: Offsets and inherited visibility preserve flow space
- GIVEN a widget has a stylesheet offset and a container hides its descendants by default
- WHEN the view is arranged and the stylesheet changes visibility
- THEN the offset translates paint and hit geometry without moving the widget's flow siblings
- AND a hidden widget keeps its layout space without drawing, receiving pointer hits, or taking focus
- AND a descendant can make itself visible by overriding inherited visibility

#### Scenario: Layout exclusion preserves mounted state
- GIVEN a focused widget, its siblings, and a docked region are mounted
- WHEN the stylesheet sets their display to none
- THEN excluded subtrees SHALL contribute no flow size, margins, dock reservation, paint, hits, or focus
- AND the visible siblings use the released layout space
- AND restoring display reuses the mounted identity and existing widget state

#### Scenario: Stylesheet layers order paint and hit testing
- GIVEN a container defines an ordered list of named layers and its children overlap
- WHEN widgets are assigned layers and a stylesheet state changes the order
- THEN their relative paint and hit order follows the winning layer list
- AND widgets in the same layer retain their authored paint order
- AND the layer order leaves their layout allocation intact

#### Scenario: Absolute offsets use the container origin
- GIVEN a padded container includes a widget with absolute positioning and a cell offset
- WHEN its children are arranged
- THEN that widget SHALL use the parent content origin for its offset and reserve no flow or dock space
- AND paint and hit geometry SHALL remain clipped to the parent and ordered by the applicable layers
- AND resetting position restores the child's normal flow placement

#### Scenario: Raise a child beyond its parent clip
- GIVEN two ordinary children in a scroll viewport are raised with `overlay: screen`
- WHEN the overlays overlap outside the parent and the viewport scrolls
- THEN the overlays retain their layout anchors and move with the scroll
- AND the normal siblings and scroll extent exclude the raised footprints
- AND the later visible overlay paints and owns hits above the earlier overlay
- AND hiding or suspending it removes its hit regions without changing its mounted identity
- AND the overlay SHALL retain the opacity of its mounted ancestors when composited against the raised backdrop

#### Scenario: Raised paint covers a focused editor's caret
- GIVEN a raised opaque surface covers a focused editor's visible caret
- WHEN the user types and later hides the raised surface
- THEN the overlay SHALL cover the rendered caret while it is visible
- AND the editor SHALL keep keyboard focus and retain the edit
- AND the uncovered editor SHALL paint its updated caret

#### Scenario: Raise a child inside a collapsed layout container
- GIVEN an otherwise empty auto-sized container has a screen overlay as a descendant
- WHEN the container's ordinary footprint collapses to zero rows
- THEN the overlay SHALL retain its anchored screen geometry and pointer hits
- AND absolute positioning SHALL use the parent's anchor and preserve the raised box's height
- AND the collapsed ancestors SHALL remain absent from painted and hit regions
- AND excluding an ancestor from display SHALL remove the overlay

#### Scenario: Resolve per-axis viewport constraints
- GIVEN a widget with margins and a positioned offset crosses two viewport edges
- WHEN the stylesheet selects `inside` on one axis and `inflect` on the other
- THEN the box translates independently on each axis, retaining its size
- AND a longhand overrides the corresponding shorthand axis under the normal cascade
- AND an oversized widget clips at the viewport and paint and hit testing use the same resulting box
- AND ordinary layout keeps its authored flow footprint and ancestor clip

#### Scenario: Shadows composite without adding hit regions
- GIVEN a widget declares a tinted or symbol shadow
- WHEN it paints above existing cells in a clipped viewport
- THEN the shadow uses the translated widget bounds outside its footprint
- AND tinting preserves underlying text targets and whole graphemes
- AND symbol fill replaces covered glyphs
- AND the shadow creates no additional layout space or widget hit region

### Requirement: Scrollable regions
Scrollable containers SHALL support both axes, wheel and keyboard scrolling, scrollbar position and size, gutter reservation and visibility, programmatic reveal, and clamped offsets after resize or content changes.

#### Scenario: Reveal a descendant using explicit alignment
- GIVEN a target is mounted inside nested scrollable owners
- WHEN the caller requests center or start alignment on an enabled axis
- THEN the runtime SHALL calculate offsets from arranged bounds and effective viewports
- AND each offset SHALL respect the applicable overflow policy and clamp to the current extent
- AND the existing reveal operation SHALL continue to use nearest placement

#### Scenario: Retain geometry during an animated scroll
- GIVEN a mounted scroll region starts a timed scroll with an optional completion action
- WHEN the clock advances, the extent changes, or one axis receives a replacement request
- THEN sampled offsets SHALL determine paint, pointer targets, and scrollbar state
- AND the destination SHALL clamp to available content and an unchanged axis SHALL keep moving
- AND normal completion SHALL dispatch the action once while removed owners SHALL discard it
- AND reduced motion SHALL reach the destination immediately

#### Scenario: Hand unused widget wheel axes to enclosing regions
- GIVEN a field, editor, choice list, tree, table, Markdown view, or log is mounted inside a scroll region
- WHEN pointer wheel input reaches the widget and an axis cannot move its viewport
- THEN that axis SHALL reach the nearest enclosing scroll region that can move
- AND the widget SHALL emit a scroll outcome only if at least one of its offsets changes
- AND a log SHALL use its allocated width and retained cell width for horizontal wheel limits
- AND horizontal wheel motion SHALL preserve the log's vertical tail state

#### Scenario: Keep tree paint and pointer hits aligned after resize
- GIVEN a tree has more configured rows than its allocated viewport
- WHEN keyboard input moves its cursor or wheel input pans the tree
- THEN the tree SHALL use its allocated rows for cursor reveal, scroll limits, painting, and pointer hits
- AND panning SHALL retain the cursor and survive keyed updates
- AND resizing SHALL clamp the displayed offset to the new viewport

#### Scenario: Follow log history within the allocated viewport
- GIVEN a log is allocated fewer rows than its configured height
- WHEN a write, wheel input, explicit scroll, or animated tail reveal changes its viewport
- THEN painting and inspection SHALL agree on the offset within the allocated rows
- AND queued writes SHALL start their scroll behavior when applied to the viewport
- AND an animation completing after a resize SHALL reveal the tail in the resized viewport

#### Scenario: Scrollable regions conformance
- GIVEN a child is focused beyond the lower edge of a scrolling container
- WHEN the runtime reveals the focused child and the container then grows
- THEN the child is visible and the new scroll offset remains within the new bounds

#### Scenario: Reveal uses the visible slice of an inner viewport
- GIVEN a target lies entirely outside a locked inner viewport inside an outer scrolling region
- WHEN the runtime performs an ordinary reveal
- THEN it SHALL retain both scroll offsets
- AND a forced reveal SHALL move the inner viewport within its extent
- AND outer reveal SHALL use only the slice the inner viewport can display

#### Scenario: Reserve a scrollbar gutter

- GIVEN a scroll region uses automatic bars with configured thickness and a stable gutter
- WHEN content overflows and later fits inside the reserved viewport
- THEN the shown bars use proportional thumbs and the configured thickness
- AND the empty gutter remains reserved without drawing a bar

#### Scenario: Overflow declarations control each scroll axis
- GIVEN a scroll region declares distinct horizontal and vertical overflow modes
- WHEN the viewport changes or input tries to scroll a hidden axis
- THEN auto and scroll use their documented indicator and gutter rules
- AND a hidden axis preserves its current clamped offset
- AND axes that remain enabled continue to respond to input and programmatic scroll
- AND an enclosing region can handle a wheel delta the inner region cannot consume

#### Scenario: Stylesheet overflow creates a flow viewport
- GIVEN an allocated row or column declares automatic overflow and its children exceed the viewport
- WHEN the runtime lays out, scrolls, and redraws the container
- THEN it measures a virtual extent from the same child layout used for painting
- AND wheel input, focus reveal, and scrollbar capture use the configured viewport
- AND submitting the same keyed container preserves its clamped offset

#### Scenario: A horizontal flow viewport measures mounted widgets
- GIVEN a horizontally scrollable row or column contains collection controls, tab headers, or document content wider than its viewport
- WHEN layout is measured and the application scrolls horizontally
- THEN the scroll extent includes the widgets' rendered content widths, including decorations and Unicode cell widths
- AND tree expansion or log history changes update the extent and clamp existing offsets

#### Scenario: Forced scroll and reveal use the geometric extent
- GIVEN an axis uses hidden overflow and its content exceeds the viewport
- WHEN an application requests a scroll or reveal with force enabled
- THEN that axis can move within its geometric limits
- AND subsequent wheel, keyboard, and ordinary programmatic movement continue to follow the lock

#### Scenario: Diagonal wheel input can scroll different ancestors
- GIVEN a child scroll region can move horizontally and only its parent can move vertically
- WHEN a wheel event targets the child and supplies deltas on both axes
- THEN the child consumes the horizontal delta and the parent consumes the vertical delta

#### Scenario: Drag a scrollbar thumb

- GIVEN the pointer is on a scroll region thumb
- WHEN the user presses, drags beyond the track, and releases
- THEN the thumb SHALL use its active style during the drag
- AND the offset SHALL clamp to the track's corresponding limit
- AND the released pointer SHALL follow normal hit testing

#### Scenario: Keep an anchored region at its end

- GIVEN an application anchors a scroll region to its end
- WHEN children are appended or grow
- THEN the region SHALL keep its offset at the new end
- AND a user or programmatic scroll away from the end SHALL release the anchor while keeping the position
- AND returning to the end SHALL restore following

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
