# Design: documentation audit and reference check

## The audit

Each page was read against the released code rather than against other
pages: recipe names against the justfile, paths against the tree, API names
against the Rust, Python, Go and C++ sources, operation and feature names
against `crates/termite/src/document.rs`, platform claims against
`.github/workflows/foundation.yml` and `release.yml`, and statuses against
the roadmap and the changelog. Where a page and the code disagreed, the page
was changed; nothing in the code looked wrong enough to change behaviour.

Historical records (the Milestone 6 release audit in the support matrix, the
benchmark results, the archived OpenSpec changes) keep their numbers and
commits. They are framed as records with dates and commits instead of being
rewritten.

## The check

`tests/verify_docs.py` is a standard-library Python script with no network
access, so it runs anywhere Python 3.9 runs and takes well under a second.
It only flags references it can resolve with certainty:

- A recipe counts only after `just` at the start of a command (line start,
  `$`, `(`, `;`, `&`, `|` or a backtick), so prose such as "cargo install
  just" is not a recipe.
- A path counts only inside code (backticks, code blocks, HTML `<code>`) and
  only when it starts with a top-level directory of the repository. It may
  be relative to the root, to `crates/termite` or to the Go and Python
  binding directories, because the guides run commands from there.
  Placeholders (`VERSION`, `NAME`, `X.Y`, `*`, `<...>`) are skipped, and so
  are the paths listed in `SKIP_PREFIXES` and `SKIP_PATHS`: generated fuzz
  corpora and crash artifacts, example output in the testing guide, and the
  Textual files the Python guide compares with.
- Anchors use GitHub's heading slugs (lowercase, punctuation removed, spaces
  to hyphens, `-1` and up for duplicates), the same rule `site/build.py`
  uses for the website, which already checks the rendered pages' anchors.
- `TERMITE_*` names must occur somewhere in the source tree (Rust, C
  headers, bindings, tests, packaging, workflows); the docs do not count.

Alternatives considered: running every documented shell command was rejected
as slow and platform-dependent; a Markdown link checker from npm would need
the network and would not know recipes, ABI versions or the feature table.
