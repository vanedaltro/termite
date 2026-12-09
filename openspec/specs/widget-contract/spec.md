# widget-contract Specification

## Purpose
Define a semver-stable contract for third-party widgets: one Rust trait that draws in immediate frames and mounts in retained views with focus, events, styling parts and state classes, plus scene-protocol custom widgets that foreign languages paint with drawing commands.

## Requirements

### Requirement: Versioned widget contract
The Rust API SHALL provide a widget contract module with a contract version and a documented stability policy. The policy SHALL list the changes that need a new contract version, such as removed items, changed signatures, new required methods, changed defaults or changed delivery rules, and those that do not, such as new defaulted methods and new variants or fields of non-exhaustive types.

#### Scenario: The policy is published with the module
- GIVEN the widget contract module's documentation
- WHEN a widget author reads it
- THEN it SHALL state the contract version and list breaking and non-breaking changes

### Requirement: Minimal widgets
The widget trait SHALL require only a type name and rendering, and SHALL default measuring, focusability, event handling, part names, state classes and accessibility metadata.

#### Scenario: A minimal widget
- GIVEN a type that implements only the type name and rendering
- WHEN it is drawn in an immediate frame and mounted in a retained view
- THEN both SHALL succeed, the widget SHALL measure one cell, take no focus and ignore every input

#### Scenario: Invalid type names are rejected
- GIVEN a custom widget whose type name has an uppercase letter, a space, a leading digit or more than 64 bytes
- WHEN it is submitted in a retained view
- THEN the submission SHALL fail with an invalid widget error

### Requirement: One widget in both rendering modes
A widget SHALL draw in an immediate-mode frame into a given area, clipped to that area, and SHALL mount in a retained view through a shared handle. Drawn with the same theme and focus, the same widget state SHALL produce identical cells (symbols, colors and attributes) in both modes. The retained view SHALL size the widget by its preferred size when the stylesheet sizes nothing.

#### Scenario: Identical cells in both modes
- GIVEN a focusable meter widget at several values
- WHEN it is drawn as the only node of a retained view and into an immediate frame of the same size
- THEN every cell and text attribute SHALL match

#### Scenario: Example widgets draw identical frames
- GIVEN the knob mixer and the release plan examples at several sizes, focus positions and selections
- WHEN each is drawn with its immediate-mode drawing function and as its retained view
- THEN the frames SHALL match cell for cell, and the stored snapshots SHALL match

#### Scenario: Immediate rendering is clipped
- GIVEN a widget that writes text starting left of its area
- WHEN it is drawn into an immediate frame
- THEN only the cells inside the area SHALL change

#### Scenario: Preferred size in a retained column
- GIVEN a widget whose preferred height is two rows above a label in a column
- WHEN the view is laid out
- THEN the widget SHALL be two rows tall and the label SHALL start on the third row

### Requirement: Retained widget input
In a retained view a focusable widget SHALL join the Tab order and take focus on a left press. It SHALL receive key presses and repeats while focused (never Tab or Shift+Tab), pointer reports over it relative to its top-left cell, pastes while focused, and focus gained and lost notifications. A consumed input SHALL repaint the view and report `updated`; an ignored input SHALL continue as it would without the widget.

#### Scenario: Focus, keys and messages
- GIVEN a button followed by a focusable meter in a retained view
- WHEN Tab moves focus to the meter and Right is pressed twice
- THEN the meter SHALL hear that it gained focus, its value SHALL be two, two `custom_message` outcomes SHALL report the values, and the next frame SHALL show the new value

#### Scenario: Unfocused widgets get no keys
- GIVEN the meter after Tab moved focus back to the button
- WHEN Right is pressed
- THEN the meter SHALL hear that it lost focus and its value SHALL not change

#### Scenario: Pointer presses focus and are relative
- GIVEN an unfocused meter
- WHEN the left button is pressed five columns right of its left edge
- THEN the meter SHALL take focus and receive the press at column five

### Requirement: Retained widget state and messages
Messages a mounted widget emits SHALL be queued as `custom_message` widget outcomes. The application SHALL read and change the widget's state through its shared handle, and a view rebuilt after a change SHALL repaint.

#### Scenario: Messages follow consumed keys
- GIVEN a focused meter in a retained view
- WHEN a key it consumes changes its value
- THEN `poll_widget` SHALL report a `custom_message` with the new value, and a key it ignores SHALL report nothing

#### Scenario: Updating a handle repaints
- GIVEN a mounted meter drawn empty
- WHEN the application changes its value through the handle and resubmits the view
- THEN the next frame SHALL show the new value

### Requirement: Widget styling
A retained view SHALL match a custom widget by its type name and by the type selector `custom`, and SHALL match the widget's state classes, refreshed after each consumed input. A part SHALL resolve as a child element with the class `<type>--<part>` that shares the widget's focus and hover, and SHALL return only the declared foreground, background, bold and text attributes. Immediate mode SHALL accept explicit part styles that produce the same cells.

#### Scenario: Parts from a stylesheet
- GIVEN a stylesheet with `meter > .meter--fill { color: #ff0000; text-style: bold; }`
- WHEN the meter is drawn in a retained view, and in an immediate frame with the same part style passed explicitly
- THEN both frames SHALL match, the fill cells SHALL be bold red, and the unstyled retained frame SHALL differ

#### Scenario: Type selectors and state classes
- GIVEN a meter that adds the class `-high` at five or more
- WHEN its value rises from four to five through a key press
- THEN `meter` and `custom` SHALL match it throughout and `.-high` SHALL match it only after the press

### Requirement: Scene-protocol custom widgets
The scene protocol SHALL provide a `custom` node with a type name, a natural size, drawing commands, an opt-in focus flag and optional accessibility metadata. The runtime SHALL paint the commands clipped to the laid-out area and apply the same layout, focus and selector rules as Rust widgets. Existing fixtures SHALL replay unchanged.

#### Scenario: Paint and select a scene widget
- GIVEN a focusable `knob` custom node with a text command and a stylesheet for `knob` and `knob:focus`
- WHEN the scene is drawn
- THEN the text SHALL appear with the focused style, and `knob` and `custom:focus` queries SHALL match the node

### Requirement: Scene custom widget input
The runtime SHALL queue each input for a scene `custom` node as a `custom_event` outcome with the event's kind and fields instead of handling it. A focused custom node SHALL take every key press except Tab and Shift+Tab, which move focus unreported, and Escape and Ctrl+C, which are reported and keep their usual meaning.

#### Scenario: Custom widget replay
- GIVEN a column with a label, a focusable `knob` custom node and a button, and a stylesheet for `knob` and `knob:focus`
- WHEN the scene is drawn, Up and Shift+Right are pressed, the node is resubmitted with new commands, Tab is pressed, Up is pressed, and the node is clicked
- THEN the replay SHALL show the commands, the focused style, `knob` and `custom:focus` queries matching the node, `custom_event` outcomes for focus, both keys, the blur and the click relative to the node, the new commands after resubmission, and no event for the key pressed while the button had focus

### Requirement: Custom widgets in the language layers
The Python and Go application layers SHALL let a widget be written as a class or painter that draws onto a canvas of drawing commands and receives the node's events, repainting when its handler asks to.

#### Scenario: Python custom widgets
- GIVEN a Python `CustomWidget` subclass that draws a bar and handles Up, Down and pointer presses
- WHEN the app focuses it, presses Up twice, tabs away, presses Up, clicks a button that resets it and presses on the widget
- THEN the screen SHALL show each new value, keys SHALL reach it only while focused, and the press SHALL focus it and arrive relative to its left edge

#### Scenario: Go custom widgets
- GIVEN a Go `CustomPainter` mounted with `NewCustomWidget`
- WHEN it is focused, Up is pressed twice, focus moves away and it is clicked
- THEN the painter SHALL repaint with each value, every input SHALL post a bubbling `CustomInput` message, and an invalid type name SHALL be rejected

### Requirement: Widget template and naming
The repository SHALL provide a cargo-generate template for widget crates named `termite-widget-<name>`, with a manifest, a sample widget implementing the contract, tests that draw it in both modes and compare snapshots, a demo, a README and a CI workflow. A check SHALL instantiate the template outside the repository with its Termite dependency pointed at the checkout and run its format, lint and test steps in CI mode, failing on any unexpanded placeholder or missing snapshot.

#### Scenario: The template passes out of tree
- GIVEN the template instantiated as `termite-widget-sample` in a temporary directory outside the repository
- WHEN its format check, lint with warnings denied and tests run with `CI=true`
- THEN all SHALL pass, including the snapshot test against the shipped snapshots

#### Scenario: Missing snapshots fail in CI
- GIVEN the template instantiated without its snapshot files
- WHEN its tests run with `CI=true`
- THEN the snapshot test SHALL fail instead of writing them
