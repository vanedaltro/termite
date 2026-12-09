## ADDED Requirements

### Requirement: Word movement and deletion
Fields and document editors with the `word_movement` option SHALL move the caret to the previous or next UAX #29 word boundary with Control+Left and Control+Right, extend the selection with Shift, and delete to the previous or next word boundary with Control+Backspace and Control+Delete, never inside a grapheme cluster. Template fields SHALL keep their group movement, and without the option the keys SHALL stay unclaimed.

#### Scenario: Word movement over mixed text
- GIVEN a field with `word_movement` containing `café naïve 中文`
- WHEN Control+Right is pressed from the start three times
- THEN the caret SHALL stop after `café`, after `naïve` and after `中`, because UAX #29 makes each ideograph its own word

#### Scenario: Word keys stay unclaimed by default
- GIVEN a field without `word_movement` containing `ab cd` with the caret at the end
- WHEN Control+Left and Alt+Backspace are pressed
- THEN both keys SHALL be ignored by the field and the value and caret SHALL be unchanged

#### Scenario: Word deletion keeps clusters
- GIVEN a field with `word_movement` ending in `👍🏽 done` with the caret at the end
- WHEN Control+Backspace is pressed twice
- THEN the first press SHALL remove `done` and the second SHALL remove the space and the whole `👍🏽` cluster

### Requirement: Grapheme-consistent text length
Every text length rule (field validators, field restrictions and reactive text constraints) SHALL count grapheme clusters, and type-ahead and fuzzy matching SHALL compare whole clusters.

#### Scenario: Reactive length counts clusters
- GIVEN a reactive text constraint with a maximum length of 1
- WHEN the value is `👨‍👩‍👧‍👦`
- THEN the value SHALL satisfy the constraint

### Requirement: Corpus editing behaviour
For every corpus line, fields and editors SHALL move the caret with Right exactly over the manifest's cluster boundaries, remove exactly one cluster per Backspace from the end, and map a pointer press on any cell to a cluster boundary, using the active width profile for columns.

#### Scenario: Caret walks the corpus boundaries
- GIVEN a field containing a corpus line with the caret at offset 0
- WHEN Right is pressed until the caret stops moving
- THEN the visited offsets SHALL equal the manifest's cluster start offsets followed by the text length

### Requirement: Bidirectional caret and selection
In fields and editors with right-to-left text, Left and Right SHALL move the caret visually on lines that contain right-to-left text unless the `caret_movement` option is `logical`, and Backspace and Delete SHALL remove the logically previous and next cluster. The caret at an offset SHALL be drawn on the cell of the cluster that starts there or on the end-of-line cell, so each offset has one cell.

#### Scenario: Visual movement in Hebrew
- GIVEN a field with `direction: rtl` containing `שלום` and the caret at the logical start
- WHEN Left is pressed
- THEN the caret SHALL move one cluster further in logical order and one cell to the left on screen

### Requirement: Bidirectional selection and hits
In fields and editors with right-to-left text, a selection SHALL be one logical range painted as one or more visual segments, and pointer hits SHALL map visual cells to logical offsets.

#### Scenario: Selection across a direction boundary
- GIVEN a field containing `ab שלום` with the logical range from `b` to `ש` selected
- WHEN it is painted
- THEN `b`, the space and `ש` SHALL be highlighted in two separate segments

### Requirement: Input-method preedit
Fields and document editors SHALL show input-method preedit text inline at the caret, underlined and styled by a `preedit` widget part, with the caret at the preedit's caret, without changing the value, undo history, validation state or change events until the composition commits. A commit SHALL replace the selection as one undo step and one change; a cancel, Escape, focus loss or unmount SHALL discard the preedit. Masked fields SHALL show the preedit as mask characters.

#### Scenario: Japanese composition
- GIVEN a focused field containing `東京` with the caret at the end
- WHEN compose start, an update with `えき` and caret 6, an update with `駅` and caret 3, and a commit with `駅` arrive
- THEN the field SHALL paint `東京えき` and then `東京駅` underlined after `東京` while its value stays `東京`, and after the commit its value SHALL be `東京駅` with one change event and one undo step

#### Scenario: Cancelled composition
- GIVEN a field with a preedit
- WHEN Escape is pressed
- THEN the preedit SHALL disappear and the value SHALL be unchanged
