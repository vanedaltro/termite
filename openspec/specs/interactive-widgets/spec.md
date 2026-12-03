# interactive-widgets Specification

## Purpose
Define the shared interaction, state, and rendering contracts for gallery controls.

## Requirements

### Requirement: Toggle and choice controls
Buttons, checkboxes, switches, radio buttons and groups, single-select menus, option lists and multi-select lists SHALL expose enabled, focused and selected states plus typed change and activation actions.

#### Scenario: Toggle and choice controls conformance
- GIVEN a radio group has a selected enabled option and disabled siblings
- WHEN the user changes selection with the keyboard
- THEN one enabled item remains selected and the action names the new item

#### Scenario: Activate a button by pointer
- GIVEN ordinary enabled and disabled buttons are mounted
- WHEN a primary pointer press and release occur on the same enabled button
- THEN the press focuses the button and the release emits its ordinary action once
- AND a drag, pointer capture, blur, hidden button, changed action, or screen replacement cancels a pending activation
- AND a disabled button or a release over a different target produces no action

#### Scenario: Place a checkbox or radio indicator after its label
- GIVEN a checkbox or radio choice opts into a trailing indicator
- WHEN it is measured, drawn, updated under the same key, or activated
- THEN the indicator follows the first label line without trailing label whitespace
- AND the allocated width and clipped indicator agree with the painted text
- AND pointer and keyboard activation continue to update the same selection keys

#### Scenario: Toggle a standalone radio button
- GIVEN a standalone radio button starts unchecked and receives focus
- WHEN the user presses Space and then Enter
- THEN it emits one checked change and one unchecked change with the same item key
- AND an arrow key leaves its value unchanged

#### Scenario: Navigate a radio set before committing
- GIVEN an initially unchecked radio set has a disabled row between two enabled rows
- WHEN the user moves the cursor, presses Enter twice and clicks another enabled row
- THEN the cursor skips the disabled row and changing the cursor leaves the selected keys empty
- AND only the first Enter and the later click emit committed changes
- AND the set exposes a single focus stop and displays the cursor independently of the checked marker

#### Scenario: Keep committed state keyed during radio set updates
- GIVEN multiple rows are initially checked and the first checked row is disabled
- WHEN the set mounts and the caller checks an enabled row programmatically
- THEN the first checked row is initially committed and the cursor begins on an enabled row
- AND checking an enabled row replaces the committed key exactly once
- AND reordering the mounted set retains the committed key
- AND stale updates cannot change a replacement mount

#### Scenario: Dismiss a select menu without committing its highlighted option
- GIVEN the user has opened a select menu and highlighted another option
- WHEN the user presses Escape or moves focus to a different control
- THEN the menu collapses and keeps its committed value
- AND reopening shows the committed option as the cursor
- AND dismissing the menu does not emit a selection action

#### Scenario: Reveal and activate choices in a constrained viewport
- GIVEN an option list, selection list, radio group, or expanded select has fewer allocated rows than configured
- WHEN the user navigates, scrolls, resizes, or clicks the control
- THEN keyboard navigation reveals the enabled cursor in the allocated rows
- AND wheel panning preserves the cursor and selected keys
- AND hit testing and pointer hints follow the resolved visible row
- AND disabled or unpainted items cannot activate by pointer

#### Scenario: Page through option and multi-select lists
- GIVEN an option list or multi-select list is shorter than the configured row budget and has disabled options
- WHEN the user presses Home, End, Page Up, or Page Down
- THEN endpoints use the first and last enabled options and paging uses the allocated row count
- AND paging skips disabled options in the direction of travel and clears the cursor if no enabled option remains in that direction
- AND cursor navigation leaves committed selection intact and consumes the key inside a nested scroll region

#### Scenario: Keep multi-select prompt paint aligned with row activation
- GIVEN a multi-select item has a multiline prompt and another item follows it
- WHEN the control is measured and painted and a user clicks the next row
- THEN only the first line of each prompt contributes to width and paint
- AND the click toggles the item painted on that row

#### Scenario: Show a floating select within the active viewport
- GIVEN a mounted select requests the floating presentation
- WHEN the user opens it near an edge or resizes the viewport while it is open
- THEN its menu shifts or clips to fit the active viewport while its neighboring controls keep their layout
- AND keyboard reveal and pointer hits use the same visible option rows
- AND a disabled or fully clipped option cannot be committed by pointer
- AND closing the menu restores access to the controls beneath it

#### Scenario: Isolate an active floating select
- GIVEN a floating select overlaps ordinary controls
- WHEN focus leaves the select, its anchor leaves view, its screen is suspended, or the select is unmounted
- THEN the popup stops intercepting input and an uncommitted choice is discarded
- AND a reused component key cannot inherit a previous mount's popup

#### Scenario: Keep compact and bordered Select layout stable
- GIVEN a floating Select uses a compact or bordered appearance and has a neighboring control
- WHEN its menu opens and closes
- THEN the anchor and neighboring control SHALL keep their arranged bounds
- AND compact appearance SHALL omit borders on the anchor and menu
- AND a pointer click on a visible menu border SHALL leave the committed value unchanged

#### Scenario: Commit an empty Select value
- GIVEN a clearable Select has a committed value and the user highlights its blank row
- WHEN the user activates that row
- THEN the menu SHALL close and the closed preview SHALL show the prompt
- AND the control SHALL emit a single change carrying no selected key
- AND selecting the blank row again SHALL close the menu without another value change
- AND the clearable Select SHALL be able to open with only its blank row

#### Scenario: Preserve a required Select value across updates
- GIVEN a required Select has a committed enabled choice
- WHEN its choices are replaced
- THEN it SHALL keep the committed key while that key is enabled
- AND it SHALL commit the first enabled replacement if that key is unavailable
- AND it SHALL reject a replacement without enabled choices or an attempt to clear the value

#### Scenario: Search open Select options without committing the cursor
- GIVEN a Select with type-to-search enabled is open with a committed value
- WHEN the user types a case-insensitive substring matching several option labels
- THEN the cursor SHALL reveal the enabled option with the earliest occurrence, breaking ties by menu order
- AND the committed value SHALL remain until ordinary activation
- AND a nonmatching query SHALL leave the current cursor in place
- AND a 700 ms idle period or closing the menu SHALL clear the query

### Requirement: Lists and trees
List views and list entries SHALL support selection, scrolling, and activation. Trees SHALL support expansion, selection, and activation, including a directory tree driven by a filesystem provider.

#### Scenario: Lists and trees conformance
- GIVEN a directory node is expanded and its provider returns entries or an error
- WHEN the user navigates into the node
- THEN entries are selectable in the defined order or an explicit loading error is rendered

### Requirement: Data tables
Tables SHALL support row and column identity, headers and footers, cell, row and column selection, scrolling, pinned rows or columns, and updates that preserve selection by key.

#### Scenario: Data tables conformance
- GIVEN a selected row remains in a table after its sort order changes
- WHEN the model is resubmitted
- THEN selection stays with its row key and the viewport can reveal it

### Requirement: Tabs and content containers
Tabs, tab panes, content switchers and collapsible sections SHALL provide keyboard selection, semantic change events, retained state, and focus recovery when content is hidden.

#### Scenario: Tabs and content containers conformance
- GIVEN a collapsed panel contains the currently focused control
- WHEN the panel is collapsed
- THEN focus moves to a visible eligible target while panel state survives re-expansion

#### Scenario: Keep custom disclosure symbols in sync with keyed state
- GIVEN a collapsible pane has different printable symbols for its two states
- WHEN the user toggles it by keyboard or pointer and the application resubmits its title and symbols under the same key
- THEN the header displays the current state's symbol and the updated title
- AND the revealed content and committed state keep their keys
- AND the header clips wide symbols at complete glyph boundaries

#### Scenario: Keep content retained while a switcher shows no child
- GIVEN a content switcher opts into an empty selection and contains an editable child
- WHEN the application hides the selected child, updates the collection, and later selects the same child
- THEN the empty switcher occupies no content rows and leaves the hidden child out of focus traversal
- AND the application can add unselected content while the switcher is empty
- AND the previously selected child retains its edits when revived by key

### Requirement: Labels and structural widgets
Termite SHALL provide labels, static content, clickable links, placeholders, headers, footers, separators, numeric display and a welcome view. Headers and footers SHALL expose relevant application title and binding information.

#### Scenario: Labels and structural widgets conformance
- GIVEN an application changes title and active key scope while a placeholder remains
- WHEN the next frame is drawn
- THEN the header and footer update and the placeholder does not create a false action

#### Scenario: Reflow mounted text after a keyed update
- GIVEN a mounted label or button is measured by its wrapped content or automatic size
- WHEN a keyed text update changes that measurement
- THEN the next frame SHALL recompute its bounds and the affected sibling positions
- AND the update SHALL retain the component identity

#### Scenario: Footer hints dispatch their current binding
- GIVEN the active focus selects a binding shown in a footer hint
- WHEN the user presses the primary pointer button on a visible glyph in the hint
- THEN the routed outcome is the current binding's action and focus stays on its current component
- AND separators, clipped glyphs, and a footer behind a modal cannot dispatch an action

#### Scenario: Overflowing footer hints scroll with pointer input
- GIVEN visible binding hints exceed the footer width
- WHEN the user wheels over the footer or moves it through the scroll API
- THEN the visible hints and their action targets follow the clamped horizontal offset
- AND keyed updates retain the offset while resize and binding changes clamp it
- AND a vertical wheel event can reach the enclosing scroll region at the footer edge

#### Scenario: An animated footer follows the session clock
- GIVEN an overflowing footer enables animated wheel scrolling
- WHEN successive wheel events change its destination
- THEN each transition starts at the displayed offset and hit testing follows the sampled offset
- AND resize clamps the destination and continues from the clamped displayed offset
- AND a programmatic move cancels the animation and reduced motion resolves it immediately

#### Scenario: Compact footer hints can show one shortcut per action
- GIVEN a footer enables compact presentation and alias deduplication
- WHEN two visible shortcuts share an action and the active binding scope changes
- THEN the first visible shortcut represents that action and the shortcut is bold
- AND the aliases still work by keyboard
- AND intrinsic width, scroll limits and pointer dispatch follow the visible hints

#### Scenario: Named footer groups keep their actions distinct
- GIVEN a footer names a group of consecutive visible actions
- WHEN the group is drawn, scrolled, or reduced to a single visible member
- THEN each shown shortcut can dispatch its own action and the group label is inert
- AND a single member uses its own description
- AND invalid or overlapping group memberships leave the mounted view intact

#### Scenario: A command palette hint stays at the footer edge
- GIVEN a footer pins the shortcut for the command palette
- WHEN the other hints scroll or focus changes the winning binding
- THEN the palette hint stays at the right edge and its visible cells dispatch the current action
- AND the pinned entry can use an otherwise hidden binding
- AND the separator is inert and the scrolling viewport excludes the pinned area

#### Scenario: Headers display screen title overrides
- GIVEN a session has application-wide titles and multiple screens
- WHEN a screen overrides either title and the active screen or mode changes
- THEN each header displays its own override or inherits the corresponding session value
- AND an explicit empty string suppresses the inherited value
- AND suspended screens retain their overrides and a modal displays its own header over the previous screen

#### Scenario: An expandable header reflows the content below it
- GIVEN a mounted header enables expansion on click
- WHEN the user presses and releases the primary button over the header
- THEN the header switches between one and three rows and reflows the content below it
- AND focus stays in place and equivalent keyed submissions preserve the current height
- AND releasing outside the header or dragging does not toggle it
- AND pointer events routed from an owned popover leave the header height unchanged

#### Scenario: A header action shares the command palette binding
- GIVEN an actionable label in a header uses the same action as the command palette keyboard binding and visible footer hint
- WHEN the user presses and releases on the header action
- THEN the application receives the same action ID without changing header height or focus
- AND standard layout, clipping, and modal routing constrain the active cells

#### Scenario: A header clock refreshes in its reserved slot

- GIVEN a header enables a clock with a validated time format
- WHEN a live session crosses a second boundary or a headless replay advances past midnight
- THEN the clock SHALL display the corresponding wall time in its configured right-hand slot
- AND the title and leading action SHALL retain the same bounds as with a blank slot of the same width
- AND a malformed runtime clock configuration SHALL leave the previous configuration intact
- AND the visible clock cells SHALL follow the existing header expansion behavior

#### Scenario: Headless wall time remains independent of elapsed timers

- GIVEN a replay configures a wall-time start value and advances the scheduler
- WHEN the replay replaces the wall-time start value and redraws
- THEN the clock SHALL display the replacement value and advance from it on subsequent clock advances
- AND previously scheduled timers and animations SHALL keep their elapsed time

### Requirement: Oriented rules and formatted large digits

Termite SHALL provide an opt-in rule with configurable orientation and
stroke, and a formatted three-row display that retains its source value.

#### Scenario: Change a mounted rule's orientation and stroke

- GIVEN a mounted dashed vertical rule spans its allocated height
- WHEN the caller changes it to a blank vertical rule and then a horizontal double rule
- THEN the blank state SHALL keep the allocated geometry
- AND the horizontal state SHALL reflow to one row and paint the double stroke inside the new clip
- AND the component SHALL preserve its mount identity

#### Scenario: Update and select formatted large digits

- GIVEN a formatted display contains leading zeros, a decimal mark, and a literal suffix
- WHEN the caller replaces the value with one of a different grapheme width and selects it
- THEN the display SHALL remeasure its three rows while keeping the same component identity
- AND selection SHALL return the complete original replacement string

### Requirement: Styled control and collection labels

Termite SHALL support opt-in attributed labels in buttons, choice rows,
selected value previews, tree entries, tab captions, and collapsible
titles while preserving plain-string labels.

#### Scenario: A styled label preserves keyed state and visible hit geometry

- GIVEN a keyed control or item has an attributed label with a wide glyph
- WHEN the label changes and the viewport resizes
- THEN layout and painting SHALL use the same rendered label width and grapheme boundaries
- AND selection, focus and the control's action SHALL stay associated with the existing key
- AND only complete visible glyphs SHALL contribute label hit cells

#### Scenario: Keep choice prompt attributes across presentation changes

- GIVEN a select has options with different inline attributes and a multi-select item has a multiline attributed prompt
- WHEN a user opens the select, commits another option and toggles the multi-select item
- THEN the selected-value preview SHALL show the newly committed option with its inline attributes
- AND the multi-select SHALL preserve the inline attributes of its first line across the toggle

#### Scenario: Update the prompt for an empty Select

- GIVEN a Select has a configurable attributed prompt
- WHEN its value is cleared and the prompt changes
- THEN its closed preview SHALL show the updated prompt with its inline attributes

#### Scenario: Inline and enclosing click actions remain observable

- GIVEN an enabled control has an explicit inline target in its visible label
- WHEN a matching primary-button press and release lands on that target
- THEN the control SHALL emit the text activation and preserve its ordinary outcome
- AND a disabled button SHALL suppress both outcomes
- AND an explicit inline target on a disabled option in an enabled list SHALL stay actionable while the option remains unselectable

#### Scenario: Measure a multiline attributed pane caption
- GIVEN an opt-in tab caption and a collapsible title each contain more than one line
- WHEN the pane is arranged or resized
- THEN the tab SHALL measure its widest line while painting its first line in the tab bar
- AND the collapsible SHALL reserve space for the title's wrapped rows ahead of the body
- AND an ordinary click on any visible title row SHALL toggle the same pane
- AND the plain caption API SHALL retain its one-row geometry

### Requirement: Attributed headers and independently styled footer hints
An opt-in header SHALL render attributed title and subtitle content.
An opt-in footer SHALL support separate style and horizontal padding
for the shortcut and its description.

#### Scenario: A styled title inherits through screen changes
- GIVEN an app supplies an attributed title and a screen overrides its subtitle
- WHEN the user switches screens or narrows the viewport
- THEN the header SHALL resolve each field using the same inheritance rules as a plain header
- AND the visible glyphs SHALL retain their attributes through clipping and expansion

#### Scenario: Styled footer descriptions stay on their assigned row
- GIVEN a footer contains scoped shortcut hints with independent shortcut and description styles
- WHEN the hints are rendered and scrolled
- THEN the first line of each description SHALL occupy its hint's row
- AND paint, scroll limits and pointer targets SHALL use the same padded run extents

### Requirement: Tab strip presentation and keyed navigation
Tabbed panes SHALL support an optional display-width divider and an active label underline in the existing header row.

#### Scenario: Tab markers follow keyboard and pointer selection
- GIVEN a tab strip includes a wide divider and a wide tab label
- WHEN a user uses an arrow, Home, End, or clicks a visible tab label
- THEN the active tab and child content follow the selected pane key
- AND the active foreground, bold and underline move with the selection
- AND divider columns leave selection unchanged
- AND alignment and clipping preserve the displayed positions of complete glyphs

### Requirement: Animated tab track and active-tab reveal
A tab strip SHALL support an opt-in indicator row that follows the active tab on the session clock and SHALL reveal an active tab beyond the horizontal viewport.

#### Scenario: The track follows keyboard and pointer selection
- GIVEN a tab strip with a track has labels wider than its viewport
- WHEN a user selects tabs with arrows, Home, End, or clicks on a label or the track row
- THEN the label row scrolls to center the active tab, clamped to the strip, and hides cut wide glyphs
- AND the indicator moves from its displayed range to the active label on the session clock
- AND a selection during a transition retargets from the displayed range
- AND reduced motion and resize show the destination immediately
- AND track clicks select the tab above, while divider columns leave the selection unchanged
- AND a keyed replacement that reorders tabs keeps the active key and its indicator

### Requirement: List cursor visibility and keyed retention
A list SHALL use its allocated viewport for scrolling and cursor reveal, retain enabled selected items by key, and clear selections whose keys are removed.

#### Scenario: A short viewport keeps a navigable list
- GIVEN a list has more items than the allocated viewport and includes a disabled item
- WHEN the user navigates, resizes, pans with the wheel, or replaces the items
- THEN keyboard movement skips disabled items and reveals the cursor within the allocated rows
- AND wheel panning displays the list tail while preserving the current cursor and selection
- AND subsequent keyboard movement resumes cursor reveal
- AND pointer activation addresses the item rendered on the hit row
- AND each plain label uses its first line so it occupies exactly one item row

### Requirement: Structured list item content
A list SHALL allow opt-in keyed items containing mounted content that can
occupy more than one row. It SHALL preserve the single-row plain item API.

#### Scenario: Styled children reflow within one item
- GIVEN a list item contains a styled heading and a detail that wraps at narrow widths
- WHEN the viewport narrows
- THEN the item SHALL grow to include the reflowed detail
- AND cursor reveal, wheel scrolling, and the positions of subsequent items SHALL use the measured heights
- AND activating any visible noninteractive child SHALL address the enclosing item's key

#### Scenario: Skip disabled items and retain mounted children
- GIVEN a list has a disabled item and a selected item with mounted content
- WHEN the user moves through the list and replaces or reorders items under stable keys
- THEN navigation SHALL skip the disabled item
- AND still-enabled selection keys and compatible mounted child state SHALL be retained
- AND explicit descendant interactions SHALL address the descendant without also activating its item

### Requirement: Tree navigation and branch gestures
Trees SHALL support cursor paging, parent and sibling traversal, and expand or collapse the current branch by keyboard.
Each visible entry SHALL occupy one row, using the first line of its
plain label and any directory error summary for measurement and paint.

#### Scenario: Navigate visible tree branches and load directories from the keyboard
- GIVEN a tree has expanded branches, collapsed branches and a lazily loaded directory
- WHEN the user pages, uses modified arrow keys, or presses Space
- THEN paging uses the allocated rows and keeps one row of overlap
- AND modified arrows follow parent and sibling relationships among visible entries
- AND Space toggles a branch or requests directory children using the existing ticketed path
- AND Enter still activates a leaf

#### Scenario: Expand or collapse sibling branches together
- GIVEN the tree cursor is on a node whose siblings include branches and unloaded directories
- WHEN the user presses Shift+Space
- THEN every expandable sibling SHALL expand if none was expanded, and otherwise the expanded siblings SHALL collapse
- AND each unloaded directory SHALL request its children with its own ticket, accepting results in any order and rejecting stale tickets
- AND the cursor SHALL stay on the current node and remain visible

### Requirement: Table row labels and cursor visibility
Tables SHALL support a pinned label band keyed by data row and allow
applications to hide the selection cursor without disabling scrolling.

#### Scenario: Row labels track the visible records
- GIVEN a table has labels attached to its row keys
- WHEN the table scrolls horizontally or vertically
- THEN labels stay before the data columns and align with the rows they describe
- AND a label click reports its row key without selecting a data cell

#### Scenario: Disable selection while keeping scrolling available
- GIVEN a table has a selected row and column
- WHEN the application hides its selection cursor
- THEN keyboard and wheel scrolling remain available and data cells cannot be selected or activated
- AND restoring the cursor restores the retained selection keys that still exist

#### Scenario: Table cursor mode determines keyboard movement
- GIVEN a table is focused and can scroll in both axes
- WHEN the user navigates in row or column selection mode
- THEN keys on the cursor's axis move and reveal the selection
- AND keys on the other axis scroll without changing the selected key
- AND Enter activates the selected row or column

#### Scenario: Applications move and reveal table selections by key
- GIVEN a table has a selected cell and a viewport with pinned bands
- WHEN the application supplies one or both cursor keys
- THEN omitted coordinates retain their keys and an unknown key rejects the whole move
- AND the viewport follows the active cursor axes when immediate reveal is enabled
- AND a visible selection change emits a non-activating selection event
- AND hidden cursors retain the new keys without moving the viewport

#### Scenario: Reveal a programmatic table selection on the session clock
- GIVEN a table has pinned bands and an application selects an offscreen cell
- WHEN the application requests animated reveal
- THEN the keyed selection changes immediately and both scroll axes follow the session clock
- AND resize recalculates the destination while preserving animation progress
- AND manual scrolling, cursor navigation or replacing the table interrupts the animation
- AND reduced motion shows the destination immediately

#### Scenario: Pointer presses can activate the current cursor coordinate
- GIVEN a table enables pointer activation and has a visible cell, row, or column cursor
- WHEN a left press hits the current row and column keys
- THEN the table emits an activated selection in the current cursor mode
- AND pressing a different cell moves the cursor and emits a non-activating selection
- AND header and row label presses retain their own events with the cursor visible or hidden

#### Scenario: Pointer hover follows the displayed table
- GIVEN a table has a visible cursor, pinned bands, and cells styled by the application
- WHEN the pointer moves over table content and the user scrolls
- THEN the hovered cell, row, or column is highlighted using the current layout
- AND the highlight preserves explicit span backgrounds and the selected keys
- AND keyboard navigation or leaving the table clears the pointer highlight
- AND hiding the selection cursor suppresses the pointer highlight

### Requirement: Styled table cells
Tables SHALL support explicit text spans keyed by row and column and
render their styles within the measured column.

#### Scenario: Keyed styled cells remain intact under selection and reordering
- GIVEN a table has a cell containing styled spans and wide glyphs
- WHEN the cell renders, the cursor selects it, and its row and column are reordered
- THEN the cell clips glyphs without drawing partial graphemes and remains attached to its row and column keys
- AND selection remains visible while explicit span backgrounds are retained

#### Scenario: Set cursor colors independently of the cell
- GIVEN a table has explicit span colors and a custom cursor style
- WHEN the cell, row, or column is selected
- THEN foreground and background precedence follow their independently configured sources
- AND colors fall back to the other source when the preferred source leaves them unset
- AND moving or hiding the cursor restores the ordinary span and row styles

### Requirement: Variable table row heights
Tables SHALL support fixed and content-measured row heights while keeping
labels, pinned rows, cell styles, and pointer targeting aligned.

#### Scenario: Scroll and select a multiline row
- GIVEN a table has fixed-height pinned rows and a wrapped row taller than the scrolling body
- WHEN the application pages within the tall row and clicks a visible continuation line
- THEN the pinned rows stay visible and the pointer selects the corresponding keyed cell
- AND resizing clamps the scroll offset without losing the keyed selection

### Requirement: Table row styles and header interactions
Tables SHALL support alternating body row styles, independent pinned row
styles, and keyed header click events.

#### Scenario: Preserve row styling and header identity while scrolling
- GIVEN a table has alternating row styles, a multiline row, and a pinned column
- WHEN an application scrolls the table and clicks a visible header
- THEN each continuation line keeps its owning row's style
- AND the header event reports the visible column's key, label, and index without moving the data cursor
- AND header events remain available when the selection cursor is hidden

### Requirement: Table header height and cell padding
Tables SHALL allow applications to reserve multiple lines for the header
and customize horizontal padding for column cells and row labels.

#### Scenario: Render and target padded cells under a multiline header
- GIVEN a table has a wrapped header, padded cells, row labels, and pinned bands
- WHEN the application scrolls or resizes the table
- THEN the configured header stays above the scrolling body and all its visible lines use the same column keys
- AND cell and label padding contributes to painted and clickable geometry
- AND hiding the header releases its reserved lines without changing keyed selection

### Requirement: Table sorting and measured columns
Tables SHALL support explicit and content-measured column widths and
stable sorting by column keys.

#### Scenario: Sort measured columns without losing selection
- GIVEN a table has automatic column widths, a selected cell, and duplicate sort values
- WHEN the application sorts by multiple columns
- THEN ties retain their input order and selection follows its row and column keys
- AND width measurement includes headers, footers, and effective styled cell text
