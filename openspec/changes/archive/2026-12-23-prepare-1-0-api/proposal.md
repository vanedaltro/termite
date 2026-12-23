# Prepare the public API for the 1.0 freeze

## Why

Milestone 11 ends with 1.0.0. It is published after a release candidate
that goes one release cycle with no API changes. After that, the
[stability policy](../../../docs/stability.md) turns every public name,
signature, enum, field, protocol operation and status code into a
long-term promise. A change that is free in a `0.x` minor becomes a major
release.

We reviewed six API surfaces against the policy at 0.6.0 (main, ABI 1.148):
- the Rust `termite-tui` crate;
- `termite-render` and Rust packaging;
- the C ABI and the JSON scene protocol;
- the Python package;
- the Go module;
- the C++ headers, the C authoring header and the Lua module.

The review found that the surface is not ready to freeze:

- **Rust growth types.** The policy's own 1.0 rule says growth-prone types
  get `#[non_exhaustive]`. It is applied to 13 of about 340 public enums
  and structs with public fields. It is missing even on the three chart
  types the policy cites as its precedent.
- **Array consts.** Several public consts are fixed-length arrays, so the
  next feature, theme or backend changes their type.
- **Hidden cross-crate dependency.** `termite-tui` depends on
  `#[doc(hidden)]` items of `termite-render` under a caret requirement,
  which the policy exempts from compatibility.
- **Protocol strictness.** The scene protocol silently ignores unknown
  fields on about 73 operations and on every scene node, although the
  policy says they are rejected.
- **Undefined surfaces.** The public surface is undefined or too wide in
  three places. Python has no `__all__`, and `termite_tui.widgets` is
  outside the policy. Go exports internal test helpers. The C, C++ and Lua
  authoring helpers are not classified at all.
- **Untested claims.** Nothing checks API drift. The "legacy ABI tests"
  that the policy cites do not exist. The release candidate gate ("no API
  changes for one cycle") therefore cannot be verified.
- **Inconsistencies.** Error reporting, test pilots, option types and
  naming differ across languages in ways that cannot be fixed after 1.0.

This change records the verified review, the proposed exact scope of the
1.0 freeze in each language, a deprecation plan that fits the one-minor
deprecation window, the work packages, and the decisions the maintainer
has to make first.

## What Changes

This change is design only. No code, ABI or protocol behaviour changes in
this pull request.

- **The 1.0 API review** ([design.md](design.md)) covers the method, a
  summary for each surface, 33 verified findings, what is ready to freeze
  as it is, the exact 1.0 freeze scope, and the deprecation plan. The 33
  findings are merged across languages from 70 reviewer findings: 9
  blockers, 21 should-fix and 3 nice-to-have.
- **Decisions for the maintainer** (design.md) lists 30 numbered questions,
  each with options and a recommendation.
- **Work packages** ([tasks.md](tasks.md)) are grouped so they can be
  implemented in parallel. They are ordered so that breaking changes land
  before the release candidate, then deprecations, additive work and
  documentation. The release candidate process comes last: `1.0.0-rc.1`,
  one release cycle with no API changes, then `1.0.0`.
- **A new `api-stability` capability** ([spec](specs/api-stability/spec.md))
  holds the freeze requirements. It covers:
  - growth-prone Rust types;
  - the enumerated public surface per language;
  - protocol strictness;
  - the status-code contract;
  - legacy surfaces;
  - API drift checks;
  - the release candidate gate.

## Scope of the release candidate

`1.0.0-rc.1` is cut only when all of the following hold:

1. Every blocker in design.md is implemented or closed by a recorded
   decision.
2. Every 0.6 deprecation has either been removed in a `0.x` minor or is
   kept and documented as deprecated through 1.x.
3. The API drift checks run in CI with a committed baseline:
   `cargo-semver-checks`, `cargo public-api` snapshots, Python and Go
   surface snapshots, and the C ABI layout and symbol checks.
4. `docs/stability.md` states the exact 1.0 scope in each language.
5. `tests/verify_docs.py` passes against the candidate.

1.0.0 is the release candidate with only the version changed, after one
release cycle in which the drift checks show no API difference.

## Impact

- Breaking changes are listed under "Changed" in a `0.x` minor:
  - Rust: `#[non_exhaustive]` plus constructors, slices for the array
    consts, renames;
  - scene protocol: unknown fields rejected;
  - Python: `__all__`, unit and key-syntax fixes in the pilots;
  - Go: typed constants, option types, `Computed`;
  - C++ and Lua: error values, `explicit`, the Lua `parent` index.
- New ABI minors are planned for `termite_last_error` and feature-name
  backfill. No ABI 1 entry point changes.
- `docs/stability.md` gains:
  - the per-language surface lists;
  - public dependencies;
  - the header-only C, C++ and Lua rules;
  - the capability-mask freeze;
  - the status-code rule;
  - the legacy surface;
  - a release-to-ABI table;
  - the Go module major model.
