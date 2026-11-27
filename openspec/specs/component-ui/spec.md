# component-ui Specification

## Purpose
Define how applications submit keyed terminal component trees and use layout, focus, and semantic actions.

## Requirements

### Requirement: Compose and update a component tree
The runtime SHALL accept a tree with unique keys, row and column containers, labels, buttons, and typed visual styles. It SHALL validate a submitted tree before replacing the active tree.

#### Scenario: Invalid replacement
- GIVEN a valid displayed tree
- WHEN the caller submits a tree with duplicate keys
- THEN the runtime SHALL reject the submission and preserve the active tree and focus

### Requirement: Focus and activation
The runtime SHALL navigate enabled buttons in tree order with Tab and in reverse order with Shift+Tab, wrapping at the ends. It SHALL emit the focused enabled button's application action on Enter.

#### Scenario: Initial focus
- GIVEN a newly submitted tree containing enabled buttons
- WHEN the runtime accepts that tree
- THEN it SHALL focus the first enabled button in tree order

#### Scenario: Stable focus
- GIVEN a focused enabled button
- WHEN an updated tree retains that button's key as an enabled button
- THEN the runtime SHALL retain focus on that key

#### Scenario: Focused button disappears
- GIVEN a focused button and at least one other enabled button
- WHEN an updated tree removes or disables the focused button
- THEN focus SHALL move to the first remaining enabled button in tree order

#### Scenario: Keyboard activation
- GIVEN a focused enabled button with an action ID
- WHEN the runtime processes Enter
- THEN it SHALL emit that action ID once for the press

### Requirement: Cell-bounded layout
The runtime SHALL clip visual output to the viewport and to each component's assigned bounds without emitting a partial wide glyph.

#### Scenario: Wide glyph at a boundary
- GIVEN a label containing a two-column glyph
- WHEN only one column remains in the label's visible area
- THEN the rendered frame SHALL omit the glyph and preserve neighboring cells
