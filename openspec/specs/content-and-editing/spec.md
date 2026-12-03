# content-and-editing Specification

## Purpose
Define terminal content rendering, log and value inspection, text fields, and document editing.

## Requirements

### Requirement: Styled text and wrapping
Termite SHALL represent styled spans, lines and multiline text with patchable styles, alignment, wrap, truncation and ellipsis, scroll offsets, grapheme-aware width and explicit markup escaping.

#### Scenario: Styled text and wrapping conformance
- GIVEN a styled line contains combining marks and a wide grapheme at the clipping boundary
- WHEN it is wrapped and painted into a narrow viewport
- THEN the wrap preserves graphemes and no truncated cell overwrites a neighbor

### Requirement: Markup links and Markdown

Termite SHALL render escaped and trusted markup, actions and hyperlinks, Markdown headings, lists, tables, code and links, and provide a scrollable viewer with navigation and a table of contents. Applications SHALL be able to append Markdown fragments to a mounted document.

#### Scenario: Markup links and Markdown conformance

- GIVEN a Markdown document contains a heading and a link and the terminal lacks hyperlink support
- WHEN the user jumps to the heading and activates a focused link
- THEN the heading becomes visible, link text remains readable, and a semantic link event identifies its target

#### Scenario: Stream Markdown with markup split across writes

- GIVEN a mounted Markdown view has existing content and receives several successive fragments
- WHEN the fragments complete an emphasis span or a link and the producer finishes
- THEN the final document SHALL paint the completed markup and expose the correct link target
- AND a view scrolled away from an optional tail anchor SHALL retain its reading position

### Requirement: Text fields and validation
Text input SHALL support cursor movement, selections, paste, masking, placeholders, validation and suggestions. Applications SHALL observe value changes, submission and validation errors.

#### Scenario: Text fields and validation conformance
- GIVEN a masked input accepts a subset of characters and has a validator
- WHEN the user pastes invalid content then corrects and submits it
- THEN the invalid state is observable and the valid value is submitted once

### Requirement: Multiline editor
The editor SHALL support selection, editing, clipboard integration where available, undo/redo, indentation, line numbering, scroll, read-only state and optional syntax highlighting.

#### Scenario: Multiline editor conformance
- GIVEN a document with highlighting is edited across two lines
- WHEN the user undoes then redoes the edit
- THEN content, selection and visual highlighting match the expected checkpoints

#### Scenario: Keep wrapped text available when the line number gutter cannot fit
- GIVEN a soft-wrapped document displays line numbers
- WHEN the viewport is narrower than the full gutter plus one text cell
- THEN the gutter is hidden and pointer positions address the visible text
- AND widening the viewport restores complete line numbers and updates pointer positions
- AND resizing preserves the document and selection offsets

#### Scenario: Keep the visual column during vertical navigation
- GIVEN a multiline document contains wide graphemes and rows shorter than the starting caret column
- WHEN the user moves vertically through those rows
- THEN the caret maps the preferred display column to a grapheme boundary on each row
- AND a short row clamps the current position while later rows restore the preferred column
- AND extending selection uses the same positions and a horizontal command resets the preferred column

#### Scenario: Reconcile an unwrapped editor after resize
- GIVEN an unwrapped editor has a keyboard-selected range
- WHEN its viewport shrinks
- THEN the caret SHALL remain visible and the source selection SHALL be preserved
- AND a caret glyph that fits the viewport SHALL remain visible across all its cells, including the caret style on continuation cells
- AND manual wheel panning SHALL persist within the new scroll limits
- AND the next edit or keyboard caret movement SHALL resume caret following

#### Scenario: Register and select independent syntax profiles
- GIVEN a syntax-enabled host registers a caller-provided grammar and two profiles with distinct highlight queries or themes
- WHEN two editors select those profiles and display the same source
- THEN each editor renders its own capture styles from the shared model across Rust, C, C++, Python, Go and Lua
- AND multiline and overlapping captures preserve grapheme width, caret visibility and hit positions
- AND nested captures compose style fields and a later pattern wins conflicting fields on equal ranges
- AND a syntax background preserves the visible editor selection
- AND the feature-free build retains its existing plain and lexical editors

#### Scenario: Update a mounted editor's syntax profile
- GIVEN two mounted editors share a grammar and use independent profiles
- WHEN the host changes one profile's query or theme, or an editor switches its selected profile
- THEN each affected frame uses the new capture styles without resetting text, focus, selection, scroll or edit history
- AND edits and undo render syntax from the current document revision
- AND an invalid query, incompatible grammar or unknown name leaves the previous usable state intact

#### Scenario: Discover the optional installed grammar catalog
- GIVEN an installation on a declared syntax-enabled host
- WHEN the application queries capabilities and installed grammar names
- THEN each packaged grammar is discoverable and can render a verified language fixture
- AND document and browser clients select registered names and native grammar registration uses a host API
- AND an installation without the optional feature reports it unavailable

#### Scenario: Render a tab at the same document boundary through resize
- GIVEN a document contains a literal tab after a wide grapheme
- WHEN the editor paints, wraps, scrolls or resizes
- THEN its padding is based on the configured stop and the hard line's display columns
- AND a tab wider than a wrapped row is clipped to the available cells without breaking source navigation
- AND pointer hits and caret movement address the original tab and neighboring graphemes
- AND selecting or copying the tab covers its visible padding and returns the original tab byte

#### Scenario: Select how Tab behaves in a mounted document editor
- GIVEN the application configures a tab width and a Tab key mode
- WHEN the user presses Tab
- THEN the editor inserts one literal tab, inserts enough spaces to reach the next stop, or moves focus according to the mode
- AND insertion is a single undoable edit and focus mode preserves the document
- AND an invalid width leaves the previous configuration intact

#### Scenario: Decorate the cursor line and matching bracket
- GIVEN a document editor enables cursor-line highlighting, bracket matching and a blinking caret
- WHEN the caret rests beside a bracket whose partner is in the document
- THEN the cursor row and both brackets SHALL use their configured styles without changing geometry
- AND an unmatched bracket or disabled option SHALL leave the cells unstyled
- AND the caret SHALL alternate visibility on the session clock while focused, stay visible after input, and stay steady under reduced motion

### Requirement: Logs and structured values
Termite SHALL render plain and styled logs, structured value inspection, optional tail following and bounded retention with horizontal or vertical scrolling.

#### Scenario: Logs and structured values conformance
- GIVEN a log with bounded retention receives enough entries to evict an old entry
- WHEN the user scrolls up and more entries arrive
- THEN eviction follows the configured limit and the view follows the tail only when configured and active

### Requirement: Select text across mounted components

The application SHALL be able to enable or disable selection in read-only content and retrieve or copy the displayed text selected across multiple mounted components.

#### Scenario: Copy a selection spanning two content nodes

- GIVEN two selectable text nodes contain styled spans and the first wraps across lines
- WHEN the user drags from the first node into the second and requests a copy
- THEN the frame SHALL highlight the selected graphemes and the session SHALL return their plain text in visual reading order
- AND copying preserves authored hard breaks, ignores soft wrap boundaries, and separates successive nodes with a newline
- AND selection SHALL update with scroll clipping and clear when its owning screen is removed

### Requirement: Field input restrictions
Text fields SHALL optionally reject typed or pasted text that would exceed a maximum length, violate a numeric field type, or fail an application-supplied character pattern, independently of validation.

#### Scenario: Reject restricted keystrokes and paste
- GIVEN a field restricts its value to signed integers and a maximum length
- WHEN the user types or pastes characters that would produce a disallowed value
- THEN the field SHALL keep its previous value and caret and report one restricted event per rejected edit
- AND accepted characters SHALL produce ordinary edit events and validation
- AND the field SHALL emit a terminal bell for a rejected edit only when the application enables that response

### Requirement: Field validation diagnostics
Text fields SHALL support multiple ordered validators and expose their
failure codes and messages independently of submission.

#### Scenario: Validate and submit a masked field
- GIVEN a masked field has length and range validators
- WHEN its input fails one or more validators
- THEN inspection reports those failures in order and Enter does not submit the invalid value
- AND the rendered field remains masked
- AND valid input can be submitted through the same field

#### Scenario: Publish validation during editing and focus transitions
- GIVEN a field requests validation diagnostics on edit, blur, and submit
- WHEN it changes value, loses focus, or attempts submission
- THEN each configured trigger reports validity and ordered failures with the field's mount generation
- AND inspecting the value or moving its cursor does not publish a diagnostic event

#### Scenario: Validate whole-field patterns and absolute URLs
- GIVEN fields use a whole-field pattern and an absolute URL validator
- WHEN they receive a partial match, malformed URL, or valid value
- THEN inspection and validation events report the same result
- AND a malformed pattern rejects the proposed view without replacing the mounted field

#### Scenario: Resolve custom validation for a mounted value
- GIVEN a field uses application-defined validators and has a pending value
- WHEN the application reports results for that value's ticket
- THEN accepted results allow submission and rejections include the validator's detail
- AND edits or remounting prevent earlier tickets from validating the current value

### Requirement: Field completion providers
Text fields SHALL support ordered static completions and opt-in
asynchronous completion providers with revision-safe result delivery.

#### Scenario: Reveal the caret after applying a static suggestion
- GIVEN a narrow field has a matching suggestion wider than its viewport
- WHEN the application applies that suggestion
- THEN the field SHALL store the completion and scroll to its caret
- AND one undo SHALL restore the previous value and selection

#### Scenario: Apply only the current asynchronous completion
- GIVEN two value revisions in one mounted field requested completions
- WHEN a stale result arrives after the current result
- THEN the stale result SHALL leave the current preview and stored value intact
- AND accepting the current completion SHALL commit its canonical text in one edit
- AND a newly mounted field SHALL reject results from the previous mount

### Requirement: Template-based text fields
Text fields SHALL support required and optional character slots,
literal separators, case conversion, and validation of formatted input.

#### Scenario: Edit and submit a formatted field
- GIVEN a field has a template with required slots and separators
- WHEN the user types or pastes raw or formatted text
- THEN separators and slot rules are applied consistently
- AND invalid input leaves the value intact
- AND submission requires every required slot to be filled

#### Scenario: Keep the template cursor off separators during pointer placement
- GIVEN an input template displays literal separators beside editable slots
- WHEN the user clicks a separator that precedes an editable value
- THEN the reported cursor and the visible caret SHALL point to the next editable slot
- AND a click on the continuation of a wide editable glyph SHALL address that glyph's starting byte
- AND template fields SHALL use the painted text origin even when the editor's line-number option is enabled

#### Scenario: Display positional placeholders in a template field
- GIVEN a partially filled template has placeholder text for some slot positions
- WHEN the field paints or replaces its placeholder
- THEN the empty slots SHALL show the applicable placeholder graphemes and use the template blank marker for uncovered slots
- AND the placeholder SHALL leave the value, validation, and undo history unchanged
- AND pointer placement after the stored value SHALL address its current end

#### Scenario: Navigate and clear editable groups in template fields
- GIVEN a template has several editable groups separated by literal characters
- WHEN the user invokes group navigation and a group deletion command
- THEN navigation SHALL address editable group boundaries in the stored value
- AND deletion SHALL clear only the applicable editable slots and preserve separators
- AND one undo SHALL restore the previous value and selection
- AND a registered application shortcut for the same key SHALL receive the command first

### Requirement: Log operations and structured entries
Logs SHALL support appending batches of plain entries, appending styled
structured values, and clearing retained history.

#### Scenario: Retain and clear a mixed log
- GIVEN a log contains styled spans and a structured value
- WHEN the application appends a batch or clears the log
- THEN retention counts each batch string and each structured value as one entry
- AND the visible log preserves span styles and object-key formatting
- AND clearing resets both offsets and restores the configured follow behavior

#### Scenario: Retain a word-wrapped styled entry
- GIVEN a mounted log has a known content width
- WHEN the application writes a wrapped entry using that width or an explicit positive width
- THEN words wrap by terminal cell width while preserving styles, targets, and hard line breaks
- AND scrolling and tail following address the visual rows
- AND the wrapped entry keeps its line breaks when the viewport resizes

#### Scenario: Limit log history by rendered lines
- GIVEN a log is configured with a maximum number of rendered lines
- WHEN the history exceeds the limit after writing or reconfiguration
- THEN the oldest rows are evicted even if an entry is only partially evicted
- AND a paused viewport keeps its retained rows in view whenever possible
- AND a following viewport shows the newest retained rows

#### Scenario: Apply configured markup and lexical highlighting to new log entries
- GIVEN a log enables trusted markup and a supported lexical highlighter
- WHEN the application writes formatted text
- THEN the entry shows highlighted tokens and preserves explicit styles, targets, and escapes
- AND wrapping and retention operate on the formatted text
- AND malformed markup leaves the retained history intact
- AND verbatim batch writes retain their source text

#### Scenario: Highlight representations and diagnostics
- GIVEN a log uses the general representation highlighter
- WHEN it receives diagnostic text containing values, paths, addresses, or identifiers
- THEN recognizable tokens are colored without changing their text or adding links
- AND highlighting continues across markup boundaries while preserving explicit styles and targets

#### Scenario: Apply application-defined highlighting rules
- GIVEN a log uses ordered application-defined matching rules
- WHEN it receives text matching one or more rules
- THEN the first matching rule styles each matching position while retaining explicit markup and targets
- AND replacing the rules affects future writes and preserves previously formatted entries
- AND an invalid pattern rejects the proposed view without altering mounted rules or history

#### Scenario: Append a rendered view to a log
- GIVEN the application supplies a renderable Termite node and a capture height
- WHEN it appends the node using the log width or an explicit width
- THEN the node is rendered in an isolated view and the resulting cells and targets are retained as one entry
- AND width, painted styles and spacing are preserved through later writes and eviction
- AND invalid nodes leave the log history intact

#### Scenario: Override vertical scrolling for one log write
- GIVEN a log is following its tail or the user has paused scrolling
- WHEN a write requests scrolling to the end or preserving the current position
- THEN the override applies after retention without moving the horizontal offset
- AND later writes without overrides use the existing following policy

#### Scenario: Negotiate log entry width
- GIVEN a log can accept wrapped text and rendered views
- WHEN an application supplies width controls on the log or on a write
- THEN the entry is measured in terminal cells and expands or shrinks against the content viewport as requested
- AND a configured minimum applies after expansion or shrinking
- AND an explicit width takes precedence over negotiation

#### Scenario: Defer writes until a log has a layout
- GIVEN a mounted log has no usable width
- WHEN a width-dependent write arrives before subsequent writes
- THEN the writes are committed in arrival order when a width becomes available
- AND clearing or unmounting discards pending entries
- AND a deferred size error reports a widget outcome and later writes still commit

#### Scenario: Animate a write to the tail
- GIVEN a write requests animated tail scrolling
- WHEN the session clock advances
- THEN the vertical viewport moves from the retained position to the new tail
- AND manual scrolling cancels the animation and horizontal position is preserved
- AND reduced motion resolves the animation immediately
