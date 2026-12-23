# api-stability Specification

## Purpose
Define what the 1.x compatibility promise covers in each language, the C ABI
and the scene protocol, and the CI checks that keep a release from breaking
it.

## Requirements

### Requirement: Growth-prone Rust types are non-exhaustive
From the 1.0 release candidate, `termite-tui` and `termite-render` SHALL mark these types `#[non_exhaustive]`:
- every public error, event, outcome, kind and mode enum;
- every public option, configuration, presentation and capability struct.

Each such struct SHALL be buildable through `Default`, a constructor or builder methods. CI SHALL fail when a public enum, or a public struct with public fields, lacks the attribute and is not on the reviewed allowlist of closed types.

#### Scenario: A new error variant is not breaking
- GIVEN a downstream crate that matches on `termite::Error` with a wildcard arm
- WHEN a minor release adds a variant to `Error`
- THEN the downstream crate SHALL still compile

#### Scenario: An unreviewed exhaustive type fails CI
- GIVEN a new `pub enum` without `#[non_exhaustive]` that is not on the allowlist
- WHEN the non-exhaustive check runs in CI
- THEN the check SHALL fail and name the type

### Requirement: Growing public constants are slices
No public Rust constant whose contents may grow, such as a feature, theme, backend or class list, SHALL have a fixed-length array type.

#### Scenario: A new named feature does not change a constant's type
- GIVEN a caller that stores `termite::NAMED_FEATURES` in a variable of its declared type
- WHEN a minor release adds a named feature
- THEN the caller SHALL still compile

### Requirement: The public surface is enumerated per language
`docs/stability.md` SHALL list, for each language, exactly what the 1.0 compatibility promise covers:
- the Rust crates and their unstable exceptions;
- the Python modules;
- the Go packages;
- the C ABI items and formats;
- the C and C++ headers with the C++ minimum standard;
- the Lua modules.

#### Scenario: The Go test package path is exact
- GIVEN the Go section of the stability policy
- WHEN a reader looks up the test-helper package
- THEN the policy SHALL name it by its import path `tui/tuitest`

### Requirement: Python modules define their public names
Each Python module that the stability policy names SHALL define `__all__`, and only names in `__all__` SHALL be public API. A test SHALL fail when a module's public names differ from its `__all__`.

#### Scenario: A stray import is not public API
- GIVEN the module `termite_tui` imports `json` at the top level
- WHEN a reader checks the policy and `termite_tui.__all__`
- THEN `json` SHALL NOT be part of the public Python API

#### Scenario: A new public name needs an `__all__` entry
- GIVEN a new public class added to `termite_tui.widgets` without an `__all__` entry
- WHEN the Python tests run
- THEN the surface test SHALL fail

### Requirement: The scene protocol rejects unknown request fields
Every scene, workspace and runtime request SHALL be rejected with an invalid-argument status when it carries a key that its operation does not define, including:
- operations that take no fields;
- every scene node;
- the kinds of the legacy `input` operation.

Replies MAY gain keys in later ABI minors, and clients SHALL ignore reply keys they do not know.

#### Scenario: An extra key on an operation that takes no fields
- GIVEN an open session
- WHEN a client sends `{"op":"draw","extra":1}`
- THEN the request SHALL fail with an invalid-argument status in every language

#### Scenario: A misspelled node field
- GIVEN an open session
- WHEN a client submits a `label` node with the key `toltip`
- THEN the submit SHALL fail with an invalid-argument status and the view SHALL be unchanged

### Requirement: Status codes keep one meaning in every language
A status code added in ABI 1.N SHALL be returned only by functions and operations added in ABI 1.N or later. Every binding SHALL expose all status codes under their C names. A missing library capability, or an ABI major other than 1, SHALL be reported as `TERMITE_UNSUPPORTED` in every binding. The text of error messages SHALL NOT be part of the compatibility promise.

#### Scenario: A library without a capability
- GIVEN a library that lacks the dashboard document capability
- WHEN a C++, Go, Lua or Python client sends a runtime request
- THEN each SHALL report the status `TERMITE_UNSUPPORTED`, which the caller can compare by name

#### Scenario: Lua errors carry the status
- GIVEN a Lua client that calls a session method from the wrong thread inside `pcall`
- WHEN the call fails
- THEN the error value SHALL be a table whose `status` equals `termite.WRONG_THREAD`

### Requirement: Legacy surfaces are frozen and never extended
`docs/stability.md` SHALL list each superseded C function, protocol operation and enum value with its replacement. Each listed item SHALL keep working and stay fixture-tested for the life of ABI 1. It SHALL NOT gain new fields, kinds or values. Every scene operation SHALL be documented in `docs/`, and the documentation check SHALL fail on a request variant that no page names.

#### Scenario: An undocumented operation fails the docs check
- GIVEN a new `Request` variant in `crates/termite/src/document.rs` that no `docs/*.md` page names
- WHEN `tests/verify_docs.py` runs
- THEN it SHALL fail and name the operation

### Requirement: API drift is checked in CI
CI SHALL compare the public API with the last release tag:
- `cargo-semver-checks` for `termite-tui` and `termite-render`;
- committed `cargo public-api` snapshots;
- committed Python and Go surface snapshots.

A difference in a snapshot SHALL require an explicit update in the same pull request.

#### Scenario: An accidental signature change
- GIVEN a pull request that changes a public function's parameter type
- WHEN CI runs
- THEN the semver or public-api check SHALL fail until the snapshot is updated

### Requirement: C ABI layout and symbols are checked
CI SHALL assert the size and field offsets of `TermiteNode`, `TermiteStyle` and `TermiteEvent`, and SHALL compare the exported `termite_*` symbols with a committed list. It SHALL also build the C clients against the header of the oldest supported release and run them against the current library.

#### Scenario: A lost export
- GIVEN a library build that no longer exports `termite_wake`
- WHEN the symbol check runs
- THEN CI SHALL fail

### Requirement: 1.0.0 follows a release candidate with no API changes
1.0.0 SHALL be published only after a `1.0.0-rc.N` release that went one release cycle without an API difference reported by the drift checks. The RC SHALL be cut only when the 1.0 API review's blockers are implemented or closed by a recorded decision. 1.0.0 SHALL have the same public API as the last release candidate.

#### Scenario: A diff during the cycle
- GIVEN `1.0.0-rc.1` is published and its drift baselines are committed
- WHEN a pull request during the cycle changes the public API snapshot
- THEN the change SHALL be treated as a release blocker, and 1.0.0 SHALL wait for a new candidate and a new cycle
