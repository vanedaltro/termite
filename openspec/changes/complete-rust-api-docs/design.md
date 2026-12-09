# Design: complete Rust API reference

## Enforcement: `deny(missing_docs)` in the crates

The lint lives in each crate root rather than in CI flags, so `cargo build`,
`cargo clippy` and `cargo doc` all fail on an undocumented public item, on
every target. CI already builds the WebAssembly target and lints the
Windows and Linux targets, which covers the items that exist only on some
targets (the browser module, `RawWaitHandle`). `deny` rather than `warn`
keeps the check independent of the `RUSTFLAGS` a contributor uses.

## Examples that run, not just compile

Examples are ordinary doctests, so `cargo test --doc` runs them. Node
constructor examples build the node and, in hidden lines, submit it to a
headless session and draw it: a constructor whose node the session rejects
would fail the example. Session examples assert observable results (an
action reported by a pressed button, a cell's color after a stylesheet, a
node's role in the accessibility tree), so they also pin behaviour the text
describes. Edition 2024 merges compatible doctests into one binary, which
keeps the run short.

## Documentation without features must also resolve

docs.rs builds with every feature, but `cargo doc` without features is what
contributors and the website's `--api` build use. The CI job builds both;
an intra-doc link to an item behind a feature is written as plain code
instead, and the item itself carries `#[cfg_attr(docsrs, doc(cfg(...)))]`
so docs.rs shows the feature badge.

## Writing the comments from the code

Each comment states what the code does, read from the implementation: for
example, `Event::Quit` is documented as Escape or Ctrl+C because that is
what `dispatch_legacy` and the interrupt path return, and `CalendarDate`
fields give the ranges `CalendarDate::valid` checks. Where a document and
the code disagreed, the comment follows the code.
