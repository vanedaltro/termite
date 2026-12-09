# text-handling Specification

## Purpose
Termite measures, wraps, edits and paints text in grapheme clusters through one shared alloc-only module, with opt-in width profiles, a terminal width probe and fallback table, bidirectional text, input-method composition and Unicode line breaking, so mixed-script text lines up with what terminals and browsers draw while the default output stays unchanged.

## Requirements

### Requirement: Shared grapheme segmentation
Termite SHALL measure, wrap, truncate, paint, select and edit text in UAX #29 extended grapheme clusters through one shared alloc-only text module, in every widget, chart, layout and transport. No cluster SHALL be split by wrapping, truncation, clipping, selection, deletion or bidi reordering. CR LF, LF, U+0085, U+2028 and U+2029 SHALL be hard line breaks.

#### Scenario: Corpus clusters
- GIVEN each line of the mixed-script corpus in `tests/fixtures/text-corpus`
- WHEN the shared module segments it
- THEN the clusters and their UTF-8 byte ranges SHALL equal the manifest's `graphemes`

#### Scenario: Wrapping keeps clusters whole
- GIVEN a corpus line painted in a label of every width from 1 to the line's width
- WHEN the label wraps or truncates
- THEN no row SHALL end inside a cluster and no wide cluster SHALL be split across rows

#### Scenario: Line separators break lines
- GIVEN text containing U+2028 and U+2029
- WHEN it is laid out
- THEN each separator SHALL start a new line and SHALL NOT be painted as a glyph

### Requirement: Width profiles
Termite SHALL compute the cells of each cluster from a width profile with a base rule (`unicode`: unicode-width per cluster; `grapheme`: the first scalar's width adjusted by VS15 and VS16; `codepoints`: the sum of per-scalar widths), an East Asian ambiguous setting (`narrow` or `wide`), and per-class width overrides for emoji, flag, keycap, tag, conjoining jamo, Indic and ambiguous clusters.

#### Scenario: Override a class
- GIVEN a profile overriding the emoji presentation class to width 1
- WHEN `❤️` is measured
- THEN it SHALL take one cell while `❤` and other clusters keep their base widths

### Requirement: Default width profile
The default profile SHALL be the `unicode` base with narrow ambiguous characters and no overrides, and SHALL reproduce the widths Termite used before this change. Control clusters SHALL be shown as one narrow U+FFFD in every profile.

#### Scenario: Default profile matches the corpus
- GIVEN the default profile
- WHEN each corpus line is measured
- THEN each cluster's width SHALL equal its manifest `width`

#### Scenario: Ambiguous characters as wide
- GIVEN a profile with `ambiguous: wide`
- WHEN each corpus line is measured
- THEN each cluster's width SHALL equal its manifest `width_ambiguous_wide` when present and `width` otherwise

#### Scenario: Codepoint base for terminals without clusters
- GIVEN a profile with the `codepoints` base
- WHEN a corpus line without control characters is measured
- THEN its width SHALL equal the manifest `wcwidth_sum`

#### Scenario: Existing output is unchanged
- GIVEN every existing replay fixture and snapshot
- WHEN it runs with the default profile
- THEN its cells and replies SHALL be unchanged

### Requirement: Terminal width probe
When enabled, a live terminal session SHALL measure the emulator's width for each cluster class before its first frame by writing test clusters at a scratch position and reading cursor position reports with a single bounded deadline, and SHALL record the measured widths as profile overrides. A missing, late or malformed reply SHALL leave that class on the fallback table. The probe SHALL leave no visible output.

#### Scenario: Probe records a narrow emoji presentation
- GIVEN a pseudo-terminal that answers the probe for `❤️` with a column one cell to the right
- WHEN a session opens with the probe enabled
- THEN the `emoji_vs16` class SHALL have width 1 and a label with `❤️` SHALL reserve one cell

#### Scenario: Probe times out
- GIVEN a pseudo-terminal that never answers cursor position reports
- WHEN a session opens with the probe enabled
- THEN the session SHALL open within the probe deadline plus normal startup and use the fallback table

#### Scenario: Headless sessions never probe
- GIVEN a headless session or output that is not a terminal
- WHEN the session opens with the probe enabled
- THEN nothing SHALL be written to probe the terminal and the configured profile SHALL be used

### Requirement: Grapheme cluster mode
When the probe runs and the terminal reports DEC mode 2027 as supported, the session SHALL enable the mode, use the `grapheme` base and restore the mode when it closes.

#### Scenario: Mode 2027
- GIVEN a terminal that reports DEC mode 2027 as resettable
- WHEN the probe runs
- THEN the session SHALL enable the mode, use the `grapheme` base and disable the mode when it closes

### Requirement: Width fallback table
Termite SHALL keep a documented table of width profiles keyed by terminal identity (environment variables and the XTVERSION reply) and SHALL use it when the probe is disabled, cannot run or times out, and the application has opted into terminal-aware widths. The support matrix SHALL publish the table.

#### Scenario: Unknown terminal
- GIVEN terminal-aware widths enabled, the probe disabled and an unrecognised terminal
- WHEN the session chooses a profile
- THEN it SHALL use the table's conservative row and report it in the width state

### Requirement: Cursor re-synchronisation after uncertain clusters
The terminal writers SHALL write every cluster outside the plain class by blanking its cells, writing the cluster from its first cell, and moving the cursor to the cell after it with an absolute column move, so that a terminal drawing the cluster with a different width does not shift later cells on the row. Output for plain clusters, including all ASCII, SHALL stay byte-identical.

#### Scenario: Terminal draws a ZWJ family as eight cells
- GIVEN a frame with `👨‍👩‍👧‍👦` followed by `x` on one row and a terminal that draws the family as eight cells
- WHEN the frame is written
- THEN `x` SHALL appear at the column the frame assigns it

#### Scenario: ASCII bytes unchanged
- GIVEN a frame of ASCII text
- WHEN the bytes to write it are measured
- THEN they SHALL equal the bytes written before this change

### Requirement: Opt-in Unicode line breaking
Termite SHALL offer the `text-wrap: unicode` stylesheet value, advertised as the `unicode_line_breaks` feature, that word-wraps text at the line-break opportunities of UAX #14 instead of only after spaces. Without the value, wrapping SHALL be unchanged. Scripts whose word boundaries need a dictionary (Thai, Lao, Khmer, Burmese) SHALL break only where UAX #14 finds an opportunity without one, such as spaces and U+200B.

#### Scenario: Chinese punctuation stays with its ideograph
- GIVEN the corpus line `中文测试，你好！` in a label 8 columns wide with `text-wrap: unicode`
- WHEN it is drawn
- THEN the rows SHALL be `中文测`, `试，你` and `好！`, so no row starts with the fullwidth comma or exclamation mark

#### Scenario: Zero width space and word joiner
- GIVEN the corpus line `co`, U+00AD, `op`, U+2060, `era`, U+200B, `te` in a label 8 columns wide with `text-wrap: unicode`
- WHEN it is drawn
- THEN the rows SHALL be `coopera` and `te`, breaking after U+200B and never at U+2060

#### Scenario: Wrapping without the value is unchanged
- GIVEN the same labels with `text-wrap: wrap`
- WHEN they are drawn
- THEN they SHALL wrap as before, after spaces and otherwise between clusters

### Requirement: Bidirectional text
When the session reorders (an opt-in `bidi` setting), Termite SHALL lay out text with right-to-left characters by UAX #9: it SHALL wrap in logical order, reorder each display line by rules L1 to L4 with mirrored brackets, and resolve `start` and `end` alignment against the paragraph direction. Text without right-to-left characters or directional controls SHALL be laid out exactly as before.

#### Scenario: Hebrew with numbers
- GIVEN the corpus line `גרסה 2.5 שוחררה ב-2026` in a label with `direction: auto` in a session with `bidi` on
- WHEN it is painted
- THEN the Hebrew words SHALL appear right to left, `2.5` and `2026` SHALL read left to right, and the label SHALL be aligned to the right edge

#### Scenario: Left-to-right text unchanged
- GIVEN a corpus line with no right-to-left characters
- WHEN it is painted with bidi support enabled
- THEN the frame SHALL be identical to the frame without bidi support

### Requirement: Paragraph direction
The paragraph direction SHALL come from a `direction` style property with `ltr`, `rtl` or `auto`, where `auto` (the default) uses the first strong character and falls back to left to right.

#### Scenario: Explicit right-to-left field
- GIVEN an empty field with `direction: rtl`
- WHEN it is painted with focus
- THEN its caret and placeholder SHALL sit at the right edge

### Requirement: Logical text storage
Values, byte offsets, selections, undo history, the clipboard and semantic events SHALL stay in logical order whatever the display order.

#### Scenario: Copy is logical
- GIVEN a text selection across an Arabic and Latin line
- WHEN the selection is copied
- THEN the copied text SHALL be the logical substring of the source

### Requirement: Terminals that reorder text
When Termite reorders bidirectional text in a live terminal it SHALL request explicit bidi mode (BDSM reset) and restore implicit mode on close, and a `bidi` session setting (`auto`, `on`, `off`, also `TERMITE_BIDI`) SHALL let users of terminals that reorder without that control turn Termite's reordering off.

#### Scenario: Bidi off
- GIVEN `TERMITE_BIDI=off`
- WHEN a label with Hebrew text is painted
- THEN the cells SHALL hold the clusters in logical order and no BDSM sequence SHALL be written
