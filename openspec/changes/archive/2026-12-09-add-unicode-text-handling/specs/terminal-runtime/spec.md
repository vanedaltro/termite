## ADDED Requirements

### Requirement: Committed text and composition input
The interaction input SHALL include a `text` input carrying committed text not tied to one key and a `compose` input with a phase (`start`, `update`, `commit`, `cancel`), preedit text and a caret byte offset into it. Both SHALL route to the focused widget. Live terminals SHALL deliver terminal-committed text so that the editor receives whole grapheme clusters.

#### Scenario: Multi-scalar commit from a terminal IME
- GIVEN a focused field and a terminal that sends the UTF-8 bytes of `👨‍👩‍👧` as committed text
- WHEN the input is read
- THEN the field value SHALL end with the single cluster `👨‍👩‍👧`

### Requirement: Kitty associated text
When Kitty key reporting with all keys as escape codes is active, the session SHALL also request associated text and SHALL deliver the associated text of a key press as text instead of the base-layout key.

#### Scenario: Kitty associated text
- GIVEN Kitty key reporting with all keys as escape codes and associated text
- WHEN a key press reports base key `e` with associated text `é`
- THEN the focused field SHALL insert `é`

### Requirement: Terminal cursor follows the caret
When the `terminal_caret` setting is `follow`, a field or editor has focus in a live terminal session and the application has not set a cursor position, the session SHALL move the terminal cursor to the caret's cell after each frame, keeping it hidden unless requested, so terminal input methods place their preedit and candidate window at the caret. The setting SHALL default to `off`, which SHALL leave terminal output unchanged.

#### Scenario: Cursor at the caret
- GIVEN `terminal_caret` set to `follow` and a focused editor whose caret is at column 12, row 3
- WHEN a frame is drawn in a pseudo-terminal
- THEN the last cursor position written SHALL be column 12, row 3

#### Scenario: Caret following off by default
- GIVEN a focused editor and the default `terminal_caret` setting
- WHEN an unchanged frame is drawn again in a pseudo-terminal
- THEN no cursor position SHALL be written
