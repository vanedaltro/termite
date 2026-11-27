## ADDED Requirements

### Requirement: Input normalization
Sessions SHALL normalize key codes, characters, modifiers, repeat, focus, mouse position and buttons, pointer capture, wheel axes, bracketed paste and resize when reported by the transport. Unsupported inputs SHALL use declared capability fallbacks.

#### Scenario: Input normalization conformance
- GIVEN a captured pointer moves outside its widget while a paste event arrives
- WHEN both inputs are dispatched
- THEN movement reaches the capture owner and paste reaches the text focus as one payload

### Requirement: Key bindings and focus
Termite SHALL support traversal, explicit focus, scoped and priority bindings, disabled state and discoverable key hints.

#### Scenario: Key bindings and focus conformance
- GIVEN a focused editor and its enclosing screen bind the same shortcut at different priorities
- WHEN the shortcut is pressed
- THEN the higher-priority active binding emits exactly one action and the hint reflects it

### Requirement: Screens and overlays
Termite SHALL support named screen stacks, modal dialogs with results, popovers, tooltips, notifications, focus containment and restoration, and suspend/resume on stack transitions.

#### Scenario: Screens and overlays conformance
- GIVEN a focused control opens a modal while a tooltip was visible
- WHEN focus traverses the modal and the user dismisses it
- THEN traversal stays inside the modal, the modal result is emitted, and focus returns to a valid prior target

### Requirement: Command discovery
The runtime SHALL expose searchable command providers with labels, descriptions, availability, cancellation and semantic invocation, including help and key panels.

#### Scenario: Command discovery conformance
- GIVEN a command provider supplies enabled and disabled matches
- WHEN the user filters and activates an enabled match
- THEN the selected action is emitted once and disabled matches cannot be invoked
