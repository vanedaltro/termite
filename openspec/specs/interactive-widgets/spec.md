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

### Requirement: Labels and structural widgets
Termite SHALL provide labels, static content, clickable links, placeholders, headers, footers, separators, numeric display and a welcome view. Headers and footers SHALL expose relevant application title and binding information.

#### Scenario: Labels and structural widgets conformance
- GIVEN an application changes title and active key scope while a placeholder remains
- WHEN the next frame is drawn
- THEN the header and footer update and the placeholder does not create a false action
