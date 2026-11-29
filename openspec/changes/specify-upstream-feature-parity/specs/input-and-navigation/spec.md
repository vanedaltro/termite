## MODIFIED Requirements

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

#### Scenario: Show contextual tooltip content after hover

- GIVEN a mounted component or its ancestor supplies styled tooltip content
- WHEN an uncaptured pointer remains over its hit region for the configured dwell
- THEN the nearest tooltip content appears within the active viewport and leaves pointer hits available to the underlying scene
- AND changing visible tooltip content updates its next frame
- AND hover departure, capture, blur or owner teardown removes the visible tooltip and cancels a pending one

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
