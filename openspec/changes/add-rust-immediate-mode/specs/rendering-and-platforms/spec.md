## MODIFIED Requirements

### Requirement: Ratatui-free terminal rendering

Termite SHALL render terminal sessions using Termite-owned frame, diff and adapter code. Every release profile SHALL exclude Ratatui and its component crates as direct, optional and transitive dependencies. The workspace lockfile SHALL contain no Ratatui packages. An optional Ratatui compatibility crate MAY exist only outside the workspace, unpublished, with its own lockfile, and no workspace package or release profile SHALL depend on it. The replacement SHALL preserve the public Rust and C ABI contracts, the declared backend capabilities, and the existing viewport and restoration behavior.

#### Scenario: Build release profiles without Ratatui

- GIVEN the release workspace, declared targets and Cargo feature profiles
- WHEN the default, optional backend, browser, alloc-only and all-feature dependency graphs and the workspace lockfile are inspected
- THEN no resolved package is Ratatui, a Ratatui component crate or the Ratatui compatibility crate

#### Scenario: Keep the compatibility crate outside

- GIVEN the Ratatui compatibility crate in the repository
- WHEN the dependency verifier inspects the workspace members, the root manifest, the crate's manifest and the crate's lockfile
- THEN the crate SHALL be excluded from the workspace, declare a workspace of its own and `publish = false`, and its own lockfile SHALL resolve Ratatui and Termite

#### Scenario: Preserve terminal output and lifecycle

- GIVEN comparable fullscreen, fixed and inline sessions using their supported backends
- WHEN a session draws wide glyphs, replaces them, resizes, moves the cursor and closes
- THEN the visible cells and cursor match the profile's documented behavior
- AND adjacent regions and supported scrollback are preserved
- AND normal close and failed startup restore owned terminal modes
