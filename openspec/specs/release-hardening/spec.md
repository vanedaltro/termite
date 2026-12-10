# release-hardening Specification

## Purpose
Define the checks that harden releases: fuzzing every input surface, running
the runtime in real terminals, and catching CI-only failures locally before a
push.

## Requirements

### Requirement: Fuzz targets for every input surface
The repository SHALL provide cargo-fuzz targets for scene documents and operation sequences, chart values, stylesheets, terminal input decoding, Markdown, syntax highlighting, image decoding and C ABI call sequences. The fuzz crate SHALL be its own workspace outside the root workspace and the release profiles, seeded from the replay fixtures.

#### Scenario: The fuzz crate stays out of normal builds
- GIVEN the root workspace
- WHEN `cargo build`, `cargo test` or `cargo deny check` runs, or the published crates are packaged
- THEN neither the fuzz crate nor its fuzzing dependencies SHALL be built, resolved into the root lock file or packaged

#### Scenario: Seed corpora from the fixtures
- GIVEN the replay fixtures in `tests/fixtures`
- WHEN `fuzz/seed_corpus.py` runs
- THEN every target SHALL receive seeds, the scene target SHALL receive one request stream per fixture, and two runs SHALL write the same files

#### Scenario: A C ABI panic is a finding
- GIVEN the `ffi_ops` target and any call sequence
- WHEN a call returns the panic status, or a panic occurs inside the ABI boundary
- THEN the fuzzer SHALL report a crash with the reproducing input

#### Scenario: Harness limits are explicit
- GIVEN a request with a poll timeout, a resize beyond 240 by 120 cells, or a file-watching or socket operation
- WHEN a target runs it
- THEN the harness SHALL clamp the timeout to zero and the size to the limit, or skip the operation, and these limits SHALL be documented as the only harness-side restrictions

### Requirement: Continuous fuzzing
CI SHALL run every fuzz target nightly for about five minutes from the seed corpus plus the corpus earlier runs grew, and SHALL upload the reproducing input of any crash, panic, timeout or memory failure. Pull requests SHALL at least build every target. A crash a fuzzer finds in the library SHALL be fixed in the library and kept as a regression test or replay fixture.

#### Scenario: Nightly run finds a crash
- GIVEN the scheduled fuzz workflow
- WHEN a target crashes
- THEN the job SHALL fail and the crashing input SHALL be available as a workflow artifact

#### Scenario: Pull request smoke run
- GIVEN a pull request
- WHEN the consumer workflow runs
- THEN every fuzz target SHALL be built and run for 30 seconds from the seed corpus

### Requirement: Checks in real terminal software
CI SHALL run the quick start, the gallery, the image fallback and the system monitor in tmux and xterm.js, and the quick start and gallery in GNU Screen, reading back the rendered screen. The tmux and xterm.js checks SHALL deliver keys, a paste, a click and a resize through the terminal and SHALL check the terminal modes during and after the run. Waits SHALL poll a condition with a deadline.

#### Scenario: Gallery in tmux
- GIVEN the gallery running in a 100 by 30 tmux window
- WHEN keys switch pages, tmux pastes text into the focused field, an SGR click selects the Controls tab and the window shrinks to 72 by 22
- THEN the captured screen SHALL show the pasted and submitted text, the Controls page and the key footer clipped to 72 columns, and after Escape the example SHALL exit with status 0 with tmux reporting the alternate screen and mouse tracking off

#### Scenario: Image fallback in a terminal without a graphics protocol
- GIVEN the image viewer running in tmux or in xterm.js
- WHEN it starts and the fallback is cycled
- THEN it SHALL report the cell protocol and draw half-block, quadrant and braille cells, and in xterm.js no Kitty, iTerm2 or Sixel sequence SHALL be written

#### Scenario: A real click in xterm.js
- GIVEN the gallery running in xterm.js in Chromium
- WHEN Chromium clicks the cell of the Controls tab
- THEN xterm.js SHALL encode the mouse report and the gallery SHALL switch to the Controls page

### Requirement: Manual terminal checklist
The documentation SHALL provide a release checklist for Windows Terminal, Kitty, iTerm2, WezTerm and Alacritty covering the quick start, the gallery, images with the expected protocol per terminal, the system monitor and keyboard handling, with a results table per terminal and release, linked from the support matrix.

#### Scenario: Recording a release check
- GIVEN a release candidate and one of the listed terminals
- WHEN a maintainer runs the checklist
- THEN the results table SHALL have a row for that terminal with its version, operating system and the outcome of each step

### Requirement: Local CI preflight
`just preflight` SHALL run locally, with a summary, the checks that previously failed only in CI: strict C11 and C++ compiles with `-pedantic`, clippy and check for the Windows MSVC, Windows GNU and Linux targets, strict mypy, `go vet` for Windows and Linux, a lint against fixed sleeps added to tests, and OpenSpec validation. A step the host cannot run SHALL be reported as skipped with the reason.

#### Scenario: glibc feature macros on macOS
- GIVEN a C test that calls `nanosleep` under `-std=c11` without defining `_POSIX_C_SOURCE`, on a macOS host with zig installed
- WHEN `just preflight c` runs
- THEN the step SHALL fail on the glibc compile, although the native macOS compile passes

#### Scenario: A fixed sleep added to a test
- GIVEN a change that adds `time.sleep(0.5)` to a test file
- WHEN `just preflight sleeps` runs
- THEN the step SHALL fail and name the file and line, unless the line carries an `allow-sleep` marker with its reason

### Requirement: Documentation reference check
Continuous integration SHALL check README.md, CONTRIBUTING.md, GOVERNANCE.md, SECURITY.md, every page in `docs/` and every website page in `site/pages/` for references to things that do not exist: `just` recipes, `TERMITE_*` names, repository paths, relative and GitHub links, Markdown heading anchors, and `cargo run` examples and packages. The check SHALL run in the website job and in `just verify`, and each failure SHALL name the file, the line and the reference.

#### Scenario: A renamed recipe
- GIVEN a guide that tells the reader to run `just site-serve`
- WHEN the recipe is renamed in the justfile and `python3 tests/verify_docs.py` runs
- THEN the check SHALL fail and name the guide, the line and `just site-serve`

#### Scenario: A link to a removed heading
- GIVEN a README link to `docs/install.md#windows`
- WHEN the Windows heading is renamed
- THEN the check SHALL fail and name the link

#### Scenario: Generated and external paths
- GIVEN a guide that names `fuzz/corpus/`, written by `just fuzz-seed`, or a file in Textual's repository
- WHEN the check runs on a fresh checkout
- THEN the path SHALL be skipped through the checker's documented skip list rather than reported

### Requirement: Documented ABI versions match the library
The documentation reference check SHALL fail when a page names an ABI minor version newer than the one `termite_abi_version` reports, when the stability policy states a current ABI other than the library's, or when the document protocol's named-feature table differs from the runtime's `NAMED_FEATURES` list.

#### Scenario: A stale current ABI
- GIVEN the stability policy stating that the current library reports ABI 1.137
- WHEN `termite_abi_version` reports ABI 1.147
- THEN the check SHALL fail and give both versions

#### Scenario: A feature added without its table row
- GIVEN a new entry in `NAMED_FEATURES`
- WHEN the document protocol's feature table does not list it with its ABI minor
- THEN the check SHALL fail and show both lists
