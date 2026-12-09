## ADDED Requirements

### Requirement: Accessibility in every language API
The accessibility node overrides, the `announce`, `accessibility_tree`, `accessibility_text`, `accessibility_events`, `theme_contrast` and `contrast_audit` operations, the `accessibility` open option and the reduced-motion getter SHALL be reachable from Rust, C, C++, Python, Go and Lua through the scene protocol without a new exported C function. Each delivered package that adds protocol SHALL bump the ABI minor version, and ABI 1.0 clients SHALL keep working.

#### Scenario: Six languages see the same tree
- GIVEN the accessibility replay fixture
- WHEN it is replayed through Rust, C, C++, Python, Go and Lua
- THEN every reply SHALL match the expected replies

### Requirement: Accessibility in the application layers
The Python application layer SHALL offer accessible name, description, role, live and hidden options on widgets, `App.announce`, a reduced-motion property and a screen-reader option on `run`. The Go application layer SHALL offer matching widget options, `App.Announce`, a reduced-motion accessor and a screen-reader option.

#### Scenario: App layers name a widget
- GIVEN a Python app and a Go app that each label an icon-only button "Refresh" through the accessible-name option
- WHEN their accessibility trees are read in a test pilot
- THEN each SHALL contain a `button` named "Refresh"
