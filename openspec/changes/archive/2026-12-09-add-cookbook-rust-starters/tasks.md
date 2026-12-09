## 1. Starters

- [x] 1.1 Add the log viewer: `Follower` (appended lines, held-back partial line, truncation), level detection with continuation lines, minimum level, filter and search prompts, highlights and jumps, follow mode, a `--demo` writer. [Starter](../../../../cookbook/rust/log-viewer)
- [x] 1.2 Add the form wizard: text, choice and toggle fields, three steps and a summary, validation on Next with cross-field rules, focus order, Back keeping values, clickable buttons, the result printed on exit. [Starter](../../../../cookbook/rust/form-wizard)
- [x] 1.3 Add the file manager: two panes, preview (text, binary, directory), hidden files, copy with a replace confirmation, new directory, delete with a confirmation, files and empty directories only. [Starter](../../../../cookbook/rust/file-manager)
- [x] 1.4 Add the chat client: line protocol, `Transport` trait, `TcpTransport` posting through the `Waker`, the loopback `echo_server`, rooms with unread counts, wrapping, `/join` and `/nick`. [Starter](../../../../cookbook/rust/chat-client)
- [x] 1.5 Add the monitoring dashboard: `Source` and the deterministic `Simulated` source, gauges, sparklines, the latency chart, the sortable health table, pause, sampling on time while input arrives. [Starter](../../../../cookbook/rust/monitoring-dashboard)
- [x] 1.6 Add the git client: `Repo::git` with pinned output settings and `GIT_OPTIONAL_LOCKS=0`, `parse_status` and `parse_log`, Status and Log views, colored diffs for modified, staged, untracked files and commits. [Starter](../../../../cookbook/rust/git-client)
- [x] 1.7 Give each starter a README, `cargo-generate.toml`, a `.gitignore` and a CI workflow for Linux, macOS and Windows.

## 2. Tests

- [x] 2.1 Headless tests in each starter that inject scripted keys (and clicks in the form wizard), run them through `App::update` as the loop does, and compare with shipped snapshots; unit tests for parsers and helpers.
- [x] 2.2 No fixed sleeps: file polling, scratch trees and repositories, posted replies and a deadline-bounded wait for the loopback server.
- [x] 2.3 Deterministic git fixtures: fixed names, emails and dates, global and system configuration ignored, `LC_ALL=C`.

## 3. Repository checks

- [x] 3.1 Add `tests/verify_cookbook.py` (instantiate out of tree, format, Clippy, tests with `CI=true`, a removed snapshot must fail, layout and guide checks, `--only`, `--keep`, `--record`). [Verifier](../../../../tests/verify_cookbook.py)
- [x] 3.2 Add `just cookbook` and the `cookbook` CI job. [Workflow](../../../../.github/workflows/foundation.yml)

## 4. Documentation

- [x] 4.1 Write `docs/cookbook.md` and register it as a website guide. [Guide](../../../../docs/cookbook.md)
- [x] 4.2 Mention the starters in the README, the changelog and the Milestone 11 roadmap bullet.

## 5. Verification

- [x] 5.1 `python3 tests/verify_cookbook.py` passes for all six starters with Rust 1.88.
- [x] 5.2 The website builds and `openspec validate --all --strict` passes.
