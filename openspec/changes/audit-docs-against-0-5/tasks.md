# Tasks

## 1. Audit

- [x] 1.1 Read README.md, CONTRIBUTING.md, every `docs/*.md` page and every `site/pages/*.html` page against the code, the justfile, the workflows and the 0.5.0 release.
- [x] 1.2 Stability policy: current ABI 1.147, the Go module tag pushed by each release, Lua on Windows covered by CI, release-built platforms (Intel macOS, Linux arm64 and musl, Windows on Arm) in tier 2, and the release steps (Go tag, LuaRocks).
- [x] 1.3 Status wording that predates Milestones 9 and 10: the widget guide's accessibility row, the graphics roadmap (historical), the support matrix's title and framing.
- [x] 1.4 Recipe and example lists in the README and the website's start page (system monitor, every showcase scene, `just verify`), the playground's demos in the README, CONTRIBUTING's CI platforms and `just verify` contents.
- [x] 1.5 Terminology: the protocol page names the scene protocol and the document protocol as one thing; the guides index says the guides follow the main branch.
- [x] 1.6 Check API names mechanically: Python dotted names import, Go `ui`, `tui`, `termite`, `termitetest` and `tuitest` identifiers exist, documented operation names exist in the runtime, and the Python widget table matches `termite_tui.widgets`.

## 2. Reference check

- [x] 2.1 Add `tests/verify_docs.py` (recipes, `TERMITE_*` names, paths, links and anchors, `cargo run` examples and packages, ABI versions, the named-feature table).
- [x] 2.2 Check that it fails on a broken recipe, variable, path, link, anchor, example, package and ABI version (run against a copy with injected errors).
- [x] 2.3 Add the `docs-check` recipe to `just verify` and `just ci`, and run the check in the website CI job.

## 3. Records

- [x] 3.1 CHANGELOG `[Unreleased]` entry and the Milestone 11 roadmap bullet.
- [x] 3.2 `openspec validate --all --strict`.
