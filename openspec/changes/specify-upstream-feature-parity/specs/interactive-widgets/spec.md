## ADDED Requirements

### Requirement: Table row labels and cursor visibility
Tables SHALL support a pinned label band keyed by data row and allow
applications to hide the selection cursor without disabling scrolling.

#### Scenario: Row labels track the visible records
- GIVEN a table has labels attached to its row keys
- WHEN the table scrolls horizontally or vertically
- THEN labels stay before the data columns and align with the rows they describe
- AND a label click reports its row key without selecting a data cell

#### Scenario: Disable selection while keeping scrolling available
- GIVEN a table has a selected row and column
- WHEN the application hides its selection cursor
- THEN keyboard and wheel scrolling remain available and data cells cannot be selected or activated
- AND restoring the cursor restores the retained selection keys that still exist

### Requirement: Styled table cells
Tables SHALL support explicit text spans keyed by row and column and
render their styles within the measured column.

#### Scenario: Keyed styled cells remain intact under selection and reordering
- GIVEN a table has a cell containing styled spans and wide glyphs
- WHEN the cell renders, the cursor selects it, and its row and column are reordered
- THEN the cell clips glyphs without drawing partial graphemes and remains attached to its row and column keys
- AND selection remains visible while explicit span backgrounds are retained
