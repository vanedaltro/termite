# Add Rust cookbook starters

## Why

Milestone 11's cookbook asks for starter templates for common apps: a log
viewer, a form wizard, a file manager, a chat client, a monitoring
dashboard and a git client. Termite has a `cargo generate` template for
widget crates, but nothing a newcomer can copy to start an application.
The examples in `crates/termite/examples` live inside the workspace, are
not shaped to be copied, and do not show how to test an app of one's own.

## What Changes

- Add six cargo-generate templates under `cookbook/rust/`: `log-viewer`,
  `form-wizard`, `file-manager`, `chat-client`, `monitoring-dashboard` and
  `git-client`. Each is a standalone crate on `termite-tui` 0.5 with
  `src/lib.rs` (an `App` with `update` and `draw`, and the `run` event
  loop), `src/main.rs`, a README with the `cargo generate` command and the
  keys, `tests/app.rs` driving the app in a headless terminal with
  scripted input, shipped snapshots, and a CI workflow for Linux, macOS and
  Windows. The library keeps a fixed name, so only `Cargo.toml` and the
  README carry placeholders.
- Behaviour of the starters:
  - log viewer: follows a file (including truncation), level gutter,
    minimum level, text filter, search with highlights and jumps;
  - form wizard: three validated steps with cross-field rules, back and
    next, a summary and clickable buttons;
  - file manager: two panes, a preview, copy, new directory and delete,
    with a confirmation before anything is replaced or deleted;
  - chat client: rooms, unread counts, wrapped messages and slash
    commands over a line protocol to an echo server on `127.0.0.1` in the
    same process, with network lines posted through the `Waker`;
  - monitoring dashboard: gauges, sparklines, a latency chart and a
    sortable health table from a deterministic simulation behind a
    `Source` trait;
  - git client: status, log and diffs through the `git` command line,
    read-only with optional locks off.
- Add `tests/verify_cookbook.py`, `just cookbook` and a `cookbook` CI job
  that instantiate every starter out of tree against the checkout and run
  `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` with
  `CI=true`, and check that each starter has a README, a workflow and
  snapshots and that the guide lists every starter.
- Add `docs/cookbook.md`, register it as a website guide, and mention it in
  the README, the changelog and the roadmap.

No library code, protocol or C ABI changes.

## Capabilities

### New Capabilities

- `rust-cookbook-starters`: the Rust starter templates, what each one
  provides, how they are tested and how the repository checks them.

### Modified Capabilities

None.

## Impact

- New files only, plus a CI job, a `just` recipe, a website guide entry
  and documentation. The `pipx run` and `go run` starters of the same
  roadmap bullet are not part of this change.
