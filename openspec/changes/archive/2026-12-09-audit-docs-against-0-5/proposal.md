# Audit the documentation against the 0.5.0 release

## Why

Milestone 11's exit criterion is that every page on the website and in
`docs/` is checked against the released behaviour. Milestones 9 and 10 and
the hardening track changed a lot at once (immediate mode, the widget
contract, prebuilt packages for eight platforms, Lua on Windows, text
handling and accessibility, ABI 1.139 to 1.147), and several pages still
described the state before them: the stability policy stated ABI 1.137 as
current, said Go module tags would come "before 1.0" and listed Lua on
Windows and Linux arm64 as unbuilt; the widget guide called the
screen-reader mode "still planned"; the graphics roadmap read as a plan
although every row was delivered.

Nothing checked these references automatically. The site build checks its
own internal links, and `tests/verify_readme_snippets.py` checks the README
snippets, but a renamed recipe, a removed file, a broken heading anchor or a
stale ABI number in a guide went unnoticed.

## What changes

- Fix the drift found by reading each page against the code, the justfile,
  the workflows and the release: the stability policy (current ABI, Go
  module tags, platform tiers, release steps), the support matrix's
  framing, the widget guide's accessibility row, the graphics roadmap's
  status, README and website recipe lists, CONTRIBUTING's CI platforms,
  the protocol page's terminology, and SECURITY.md's supported versions
  (0.5.x is the latest line).
- Add `tests/verify_docs.py`, run by the website CI job and by `just verify`
  (as `just docs-check`). It fails on references that do not exist: `just`
  recipes, `TERMITE_*` names, repository paths, relative and GitHub links
  and their Markdown heading anchors, `cargo run` examples and packages, ABI
  versions newer than the library's or a stale "current" ABI, and the
  protocol page's named-feature table against `NAMED_FEATURES`.

No runtime behaviour, API or ABI changes. The C ABI stays at 1.147.

## Impact

- Specs: `release-hardening` gains a documentation reference check.
- Code: `tests/verify_docs.py`, a `docs-check` recipe, one CI step.
- Docs: README, CONTRIBUTING, several guides and website pages.
