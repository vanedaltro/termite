# widget-gallery Specification

## Purpose
Prove that Termite widgets compose into an interactive terminal application through all supported language APIs.

## Requirements

### Requirement: Shared gallery conformance

Termite SHALL deliver an interactive gallery covering content, editors, controls, visualization, and motion. Shared gallery operations SHALL preserve existing ABI behavior.

#### Scenario: Replay from staged consumers

- GIVEN native Rust, C, C++, Python, Go, and Lua consumers on the verified Linux and macOS profiles
- WHEN each consumer replays the same gallery inputs and explicit clock advances
- THEN each SHALL produce the expected widget actions, state, and styled cells at the acceptance checkpoints

#### Scenario: Live gallery navigation

- GIVEN a terminal opens the gallery
- WHEN the user navigates between widget families, edits a field, and exits
- THEN the gallery SHALL render the changes and restore every terminal mode it acquired
