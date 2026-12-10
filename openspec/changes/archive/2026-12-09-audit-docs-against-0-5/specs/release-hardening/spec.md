## ADDED Requirements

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
