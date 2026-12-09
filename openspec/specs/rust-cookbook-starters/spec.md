# rust-cookbook-starters Specification

## Purpose
Give Rust developers ready-to-generate starter apps for common terminal programs, each tested headlessly and kept building against the Termite checkout.

## Requirements

### Requirement: Rust starters as cargo-generate templates
The repository SHALL provide Rust starter apps under `cookbook/rust/` for a log viewer, a form wizard, a file manager, a chat client, a monitoring dashboard and a git client. Each starter SHALL be a cargo-generate template that becomes a standalone crate depending on `termite-tui` 0.5, with a README that shows the `cargo generate` command and the keys, headless snapshot tests that drive the app with scripted input, shipped snapshots, and a CI workflow for Linux, macOS and Windows.

#### Scenario: A starter instantiates out of tree
- GIVEN any starter directory in `cookbook/rust`
- WHEN it is instantiated outside the repository with its `termite-tui` dependency pointed at the checkout
- THEN `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` SHALL pass with `CI` set

#### Scenario: Shipped snapshots are required
- GIVEN an instantiated starter whose snapshot file was removed
- WHEN its tests run with `CI` set
- THEN the snapshot test SHALL fail instead of recording the snapshot

#### Scenario: The guide lists every starter
- GIVEN `docs/cookbook.md`
- WHEN the cookbook verifier runs
- THEN every starter directory SHALL be named in the guide and the guide SHALL name no missing starter

### Requirement: Testable application shape
Each starter SHALL keep its state in an application value whose update applies one event and whose draw paints the whole screen without touching the terminal, and SHALL provide the event loop that the binary runs. Its tests SHALL feed scripted input through a headless terminal to the same update and SHALL NOT wait a fixed time for asynchronous work.

#### Scenario: Scripted input reaches the same update as the loop
- GIVEN a headless terminal and a starter's application
- WHEN keys are injected and every queued event is passed to the update, then the screen is drawn
- THEN the frame SHALL match the stored snapshot

### Requirement: Log viewer
The log viewer SHALL follow a file as it grows, hold back an incomplete last line, read a truncated file again from the start, show each line's level, hide lines below a chosen level, keep only lines containing a filter text, and highlight search matches with next and previous jumps.

#### Scenario: Appended lines appear
- GIVEN the viewer following a file
- WHEN a line is appended and the loop's wait times out
- THEN the new line SHALL be shown at the bottom

### Requirement: Form wizard
The form wizard SHALL validate the current step before moving on, show each error under its field and focus the first invalid field, apply rules that depend on other fields, keep entered values when the user goes back, and show a summary before submitting.

#### Scenario: An invalid step does not advance
- GIVEN the first step with an empty name and an invalid email
- WHEN the user presses Enter
- THEN the wizard SHALL stay on the step, show both errors and focus the name

### Requirement: File manager confirmations
The file manager SHALL show two directory panes and a preview of the selection, and SHALL NOT delete an entry or replace a file without a confirmation that only the `y` key accepts. It SHALL NOT delete a non-empty directory.

#### Scenario: Any other key keeps the file
- GIVEN a delete or replace confirmation
- WHEN the user presses a key other than `y`
- THEN the file SHALL be unchanged

### Requirement: Chat client without external network
The chat client SHALL work with an echo server on the loopback interface in the same process, deliver received lines to the update through the terminal's waker without blocking the loop, and accept an in-process transport for tests.

#### Scenario: The loopback server answers
- GIVEN the client connected to the echo server
- WHEN the user sends a message
- THEN the bot's reply SHALL appear in the room

### Requirement: Monitoring dashboard data source
The monitoring dashboard SHALL draw gauges, sparklines, a chart and a service table from a pluggable data source, with a deterministic simulated source by default.

#### Scenario: Health sorts the table
- GIVEN a sample in which one service fails
- WHEN the table is sorted by health
- THEN the failing service SHALL be first and the header SHALL report it

### Requirement: Read-only git client
The git client SHALL show status, log and diffs read through the git command line, SHALL run only read-only git commands with optional locks off, and SHALL NOT modify the repository.

#### Scenario: The index is untouched
- GIVEN a repository with staged, modified and untracked files
- WHEN the user browses both views and refreshes
- THEN the index file SHALL be byte-for-byte unchanged and no index lock SHALL exist
