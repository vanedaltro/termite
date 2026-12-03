# input-and-navigation Specification

## Purpose
Define consistent workspace interaction across Termite transports and language APIs.

## Requirements

### Requirement: Input normalization and targeting

Termite SHALL normalize reported key codes, text, modifiers and key phases, pointer and wheel events, terminal focus, paste and resize. Termite SHALL expose transport capability fallbacks and deliver pointer events to the valid capture owner before hit testing. The runtime SHALL emit component enter and leave events when an uncaptured pointer moves between hit regions.

#### Scenario: Captured drag and paste

- GIVEN a mounted control has pointer capture and a separate control has text focus
- WHEN the pointer moves outside the capture owner's bounds and bracketed paste arrives
- THEN the movement SHALL reach the capture owner and the focused control SHALL receive one paste event

#### Scenario: Pointer crosses component boundaries

- GIVEN a pointer is over one visible component and is not captured
- WHEN the pointer moves into another visible component
- THEN the previous component SHALL receive leave before the new component receives enter

#### Scenario: Leave a fixed or inline terminal viewport

- GIVEN a live fixed or inline viewport has a hovered component or a captured drag
- WHEN a motion or release report arrives from outside its physical bounds
- THEN uncaptured motion SHALL report leave without targeting an in-viewport widget
- AND the capture owner SHALL continue to receive its drag or release
- AND an outside release SHALL end a transient drag or press without activating a widget

#### Scenario: Cancel a browser pointer gesture

- GIVEN a pointer is hovered over the browser screen or has a press in progress
- WHEN the pointer leaves the screen, releases outside, or loses browser capture
- THEN hover SHALL clear on an uncaptured exit
- AND cancellation or outside release SHALL end the press without emitting its click action

#### Scenario: Count consecutive clicks on a component

- GIVEN the same button completes successive clicks at the same cell on the same mounted target within the configured interval
- WHEN the client reads the normalized click events
- THEN the events SHALL report the consecutive counts one, two, and three
- AND a timeout, target change, or canceled press SHALL start a new sequence

#### Scenario: Count consecutive clicks

- GIVEN an application has opted in to click-chain reporting
- WHEN the user completes primary clicks on the same component within the configured interval
- THEN each click outcome SHALL carry a chain count of 1, 2, 3 and so on
- AND a click after the interval, on another component, or with a different button SHALL restart the count at 1

### Requirement: Scoped shortcuts and focus

Termite SHALL support explicit focus, traversal past disabled controls, scoped shortcut priorities, and hints that reflect the active winning bindings. The runtime SHALL report component focus and blur and notify ancestors when descendant focus changes.

#### Scenario: Competing shortcuts

- GIVEN a focused control and its enclosing screen register different priorities for the same shortcut
- WHEN the user requests key hints and presses the shortcut
- THEN the displayed hint SHALL match the higher-priority binding and its action SHALL be emitted once

#### Scenario: Focus moves between controls

- GIVEN two sibling controls share an ancestor and one is focused
- WHEN focus moves to the other control
- THEN the previous control SHALL receive blur, the new control SHALL receive focus, and the common ancestor SHALL observe the descendant change

#### Scenario: Rebind identified shortcuts through a keymap

- GIVEN bindings carry stable identifiers and the application installs a keymap naming one of them
- WHEN the user presses the original key and then the replacement key
- THEN only the replacement key SHALL dispatch the identified binding, and key hints SHALL show the replacement
- AND bindings without a keymap entry SHALL keep their keys, and replacing the keymap SHALL apply atomically

### Requirement: Screen stacks and overlays

Termite SHALL support named screens, suspend and resume events, modal dialogs with results, popovers, tooltips, and notifications. A modal SHALL contain focus and restore a valid prior focus upon dismissal. The application SHALL be able to choose named screen modes with independent stacks and remembered focus.

#### Scenario: Dismiss a modal

- GIVEN a focused control opens a modal over a screen with a visible tooltip
- WHEN the user traverses the modal and dismisses it with a result
- THEN traversal SHALL stay inside the modal, the result SHALL be reported, and focus SHALL return to the prior valid target or a deterministic fallback

#### Scenario: Return to a named mode

- GIVEN two modes have distinct stacks and focus targets
- WHEN the application switches from one mode to the other and back
- THEN the restored mode SHALL present its previous stack and valid focus target

#### Scenario: Maximize and restore a mounted component

- GIVEN a screen contains an eligible widget with focus and retained state
- WHEN the application maximizes the widget or its eligible ancestor and then restores it
- THEN the maximized subtree SHALL use the screen's presentation area while unrelated siblings leave its hit and focus order
- AND restoring SHALL return the original layout and keep valid focus and widget state

#### Scenario: Show contextual tooltip content after hover

- GIVEN a mounted component or its ancestor supplies styled tooltip content
- WHEN an uncaptured pointer remains over its hit region for the configured dwell
- THEN the nearest tooltip content appears within the active viewport and leaves pointer hits available to the underlying scene
- AND changing visible tooltip content updates its next frame
- AND hover departure, capture, blur or owner teardown removes the visible tooltip and cancels a pending one

#### Scenario: Route inline targets beneath transparent overlays

- GIVEN an explicit tooltip or notification covers an inline action or link in the active view
- WHEN a user activates the underlying target by pointer
- THEN the action or link receives the activation
- AND terminal hyperlink output covers only visible link glyphs

#### Scenario: Stack and expire application notifications

- GIVEN a session shows multiple titled notifications with different severities and deadlines
- WHEN the viewport resizes, a modal is opened, and one notification reaches its deadline
- THEN the visible stack SHALL keep the newest entries nearest the lower-right corner
- AND unexpired application notifications SHALL survive screen changes while expired ones disappear
- AND dismissing an entry or clearing the stack SHALL remove its painted and hit regions

#### Scenario: Dismiss a notification by clicking its visible content

- GIVEN a managed notification overlaps an active control and contains an explicit inline action
- WHEN the user completes a primary click on that visible action
- THEN the session SHALL dispatch the inline action and dismiss the notification once
- AND the underlying control SHALL keep focus and receive no click

#### Scenario: Maximize and restore a focused widget

- GIVEN the focused widget permits maximization
- WHEN the application or a command maximizes it and the user then presses Escape
- THEN the widget SHALL be laid out as the only visible content of the screen while other widgets stop painting and receiving input, and the screen SHALL carry a maximized-view class
- AND Escape SHALL restore the previous layout and focus unless the screen disables escape-to-restore
- AND a widget that does not permit maximization SHALL leave the screen unchanged

### Requirement: Command discovery and invocation

Termite SHALL expose searchable command providers with labels, descriptions, availability, cancellation, and semantic invocation. The workspace SHALL expose a command palette, help, and active key hints. Applications SHALL be able to show reusable help and key panels populated from the active bindings.

#### Scenario: Filter and invoke

- GIVEN a provider supplies available and unavailable matches and an earlier query is superseded
- WHEN the provider returns both results and the user invokes an available match
- THEN stale results SHALL be discarded, unavailable entries SHALL remain noninvokable, and the selected action SHALL be emitted once

#### Scenario: Update reusable key panel

- GIVEN a key panel is visible while the active scope changes
- WHEN the panel refreshes its bindings
- THEN the panel SHALL show the same active shortcuts and labels as command discovery

#### Scenario: Show contextual help

- GIVEN the focused component or one of its ancestors provides contextual help
- WHEN the help panel renders or focus changes
- THEN the panel SHALL show the nearest available help and the winning labeled shortcuts for that screen

#### Scenario: Group aliases and show inline binding help

- GIVEN a key panel or help panel uses the binding-table presentation
- AND the winning bindings contain a named namespace with aliases for one action
- WHEN the panel renders the active bindings
- THEN each consecutive namespace run SHALL show its configured heading
- AND one row per action within that run SHALL show distinct chord labels in winner order, the first alias's attributed description, and its dim inline tooltip text
- AND system bindings SHALL be omitted from the table

#### Scenario: Discover an unavailable binding and dispatch an enabled fallback

- GIVEN a high-precedence binding is listed unavailable and a lower-precedence binding on the same key is enabled
- WHEN the panel renders and the user presses that key
- THEN the panel SHALL show the listed binding and the key press SHALL invoke the enabled binding
- AND changing the high-precedence binding to hidden unavailable SHALL expose the lower-precedence row

#### Scenario: Scroll the bindings while preserving control focus

- GIVEN the active bindings exceed a binding table's allocated height
- WHEN the user wheels over the table and the terminal is then resized
- THEN the table SHALL reveal further rows, keep keyboard focus on the current control, and clamp its offset to the resized range

#### Scenario: Rank fuzzy command matches

- GIVEN a command query uses the opt-in fuzzy matching mode
- WHEN the query characters appear in order but not contiguously within entry labels
- THEN matching entries SHALL be returned in descending score order with the matched character positions
- AND entries lacking any query character in order SHALL be excluded
- AND an empty query SHALL return the providers' discovery entries

#### Scenario: Offer built-in system commands

- GIVEN an application enables the built-in system command provider
- WHEN the user opens the palette on a screen with a maximizable focused widget
- THEN the palette SHALL offer theme selection, quit, key help, maximize or restore, and screenshot export commands alongside application commands
- AND each command SHALL perform the same operation as its documented session action
- AND pressing the interrupt key while a quit binding exists SHALL show a notification naming that binding instead of exiting

### Requirement: Screen text selection

Applications SHALL be able to opt in to pointer selection of rendered text across components on a screen and copy the selected text through the clipboard effect.

#### Scenario: Select and copy text across components

- GIVEN screen text selection is enabled and two static text components are visible
- WHEN the user drags from one component into the next, double-clicks a component, or triple-clicks it
- THEN the selection SHALL cover the dragged range, the whole component, or its enclosing container respectively
- AND selected cells SHALL use the selection style while geometry stays unchanged
- AND the copy action SHALL deliver the selected text with rows joined by line breaks, and a single click elsewhere SHALL clear the selection
- AND components that disable selection SHALL be skipped
