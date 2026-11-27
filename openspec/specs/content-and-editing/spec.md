# content-and-editing Specification

## Purpose
Define terminal content rendering, log and value inspection, text fields, and document editing.

## Requirements

### Requirement: Styled text and wrapping
Termite SHALL represent styled spans, lines and multiline text with patchable styles, alignment, wrap, truncation and ellipsis, scroll offsets, grapheme-aware width and explicit markup escaping.

#### Scenario: Styled text and wrapping conformance
- GIVEN a styled line contains combining marks and a wide grapheme at the clipping boundary
- WHEN it is wrapped and painted into a narrow viewport
- THEN the wrap preserves graphemes and no truncated cell overwrites a neighbor

### Requirement: Markup links and Markdown
Termite SHALL render escaped and trusted markup, actions and hyperlinks, Markdown headings, lists, tables, code and links, and provide a scrollable viewer with navigation and a table of contents.

#### Scenario: Markup links and Markdown conformance
- GIVEN a Markdown document contains a heading and a link and the terminal lacks hyperlink support
- WHEN the user jumps to the heading and activates a focused link
- THEN the heading becomes visible, link text remains readable, and a semantic link event identifies its target

### Requirement: Text fields and validation
Text input SHALL support cursor movement, selections, paste, masking, placeholders, validation and suggestions. Applications SHALL observe value changes, submission and validation errors.

#### Scenario: Text fields and validation conformance
- GIVEN a masked input accepts a subset of characters and has a validator
- WHEN the user pastes invalid content then corrects and submits it
- THEN the invalid state is observable and the valid value is submitted once

### Requirement: Multiline editor
The editor SHALL support selection, editing, clipboard integration where available, undo/redo, indentation, line numbering, scroll, read-only state and optional syntax highlighting.

#### Scenario: Multiline editor conformance
- GIVEN a document with highlighting is edited across two lines
- WHEN the user undoes then redoes the edit
- THEN content, selection and visual highlighting match the expected checkpoints

### Requirement: Logs and structured values
Termite SHALL render plain and styled logs, structured value inspection, optional tail following and bounded retention with horizontal or vertical scrolling.

#### Scenario: Logs and structured values conformance
- GIVEN a log with bounded retention receives enough entries to evict an old entry
- WHEN the user scrolls up and more entries arrive
- THEN eviction follows the configured limit and the view follows the tail only when configured and active
