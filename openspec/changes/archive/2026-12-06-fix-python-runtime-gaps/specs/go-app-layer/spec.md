## ADDED Requirements

### Requirement: Default tokens follow theme switches

When an app opens without `WithTheme`, the Go layer SHALL register `tui.DefaultTokens` as fallback tokens, so a later theme switch replaces each of them, while colours given with `WithToken` SHALL remain explicit tokens that every theme keeps.

#### Scenario: Switch to light after opening without a theme

- GIVEN an app opened without `WithTheme`, with `WithToken("accent", 0x123456)` and labels coloured `$panel` and `$accent`
- WHEN the app calls `switch_theme` with `light`
- THEN the panel label uses the light palette's panel colour and the accent label keeps `0x123456`
