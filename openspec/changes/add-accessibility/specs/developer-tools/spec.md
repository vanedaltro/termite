## ADDED Requirements

### Requirement: Accessibility snapshots and inspector view
The testing module and the Python and Go test pilots SHALL assert the accessibility tree and the linear screen-reader text against stored snapshots with the existing snapshot report format. The live inspector SHALL show the accessibility tree beside the component tree, highlight the node under the pointer, and show contrast audit findings as an overlay.

#### Scenario: A snapshot catches a lost name
- GIVEN a stored accessibility snapshot of a form with a labelled input
- WHEN the input's label is removed and the snapshot assertion runs
- THEN the assertion SHALL fail and its report SHALL show the input's name changing from the label to none

#### Scenario: The inspector lists semantic nodes
- GIVEN a running app with the browser inspector open
- WHEN the accessibility view is selected
- THEN it SHALL list the nodes returned by `accessibility_tree` with role, name and states
