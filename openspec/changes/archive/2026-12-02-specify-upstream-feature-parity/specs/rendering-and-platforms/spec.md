## ADDED Requirements

### Requirement: Ratatui-free terminal rendering

Termite SHALL render terminal sessions using Termite-owned frame, diff and adapter code. Every release profile SHALL exclude Ratatui and its component crates as direct, optional and transitive dependencies. The workspace lockfile SHALL contain no Ratatui packages. The replacement SHALL preserve the public Rust and C ABI contracts, the declared backend capabilities, and the existing viewport and restoration behavior.

#### Scenario: Build release profiles without Ratatui

- GIVEN the release workspace, declared targets and Cargo feature profiles
- WHEN the default, optional backend, browser, alloc-only and all-feature dependency graphs and the workspace lockfile are inspected
- THEN no resolved package is Ratatui or a Ratatui component crate

#### Scenario: Preserve terminal output and lifecycle

- GIVEN comparable fullscreen, fixed and inline sessions using their supported backends
- WHEN a session draws wide glyphs, replaces them, resizes, moves the cursor and closes
- THEN the visible cells and cursor match the profile's documented behavior
- AND adjacent regions and supported scrollback are preserved
- AND normal close and failed startup restore owned terminal modes
