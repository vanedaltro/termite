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

### Requirement: System monitor showcase

Termite SHALL ship a system monitor example that combines big-digit text, an interactive chart with a threshold line and a second Y axis, a live chart fed by appended points, a heatmap, stacked bars, a histogram, box plots and a table in one responsive dashboard. Its data SHALL come from a seeded simulation driven by the session clock, so a given wall time always produces the same frame on every platform, in WebAssembly and through the Python port.

#### Scenario: Snapshot at a fixed clock

- GIVEN a headless session whose wall time is 2026-12-06T10:22:08Z
- WHEN the system monitor mounts at 120 by 44 cells
- THEN the frame matches the stored wide snapshot
- AND the Python port's screen at the same clock matches it cell for cell

#### Scenario: Append each second and rebuild periodically

- GIVEN a mounted system monitor
- WHEN the clock advances one second inside a refresh interval
- THEN one point is appended to each network series and the big-digit clock shows the new second
- AND the next second rebuilds the dashboard while the CPU chart keeps its zoom

#### Scenario: Collapse panels on a narrow terminal

- GIVEN a terminal 72 columns wide and 32 rows high
- WHEN the system monitor draws
- THEN the CPU chart, the clock and the process table are shown
- AND the network chart, the heatmap and the latency panels are hidden

#### Scenario: Run in the browser playground

- GIVEN the website built with the WebAssembly module
- WHEN the playground's system monitor is left idle and then sent `?`
- THEN its uptime advances with the page heartbeat
- AND the key help is shown
