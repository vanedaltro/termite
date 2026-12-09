# Complete the Rust API reference

## Why

Milestone 11 asks for complete docs.rs pages: every public item documented
and an example on each widget. Before this change `termite-tui` had about
1,800 public items without a doc comment (mostly fields, enum variants and
builder methods), `termite-render` about 200, and the C ABI and WebAssembly
crates a few more. The crate page of `termite-tui` was one sentence, only a
handful of APIs had examples, feature-gated items gave no hint of the
feature they need, and a broken intra-doc link only showed when the
documentation was built without features. Nothing in CI checked any of it,
so the gaps would come back.

## What Changes

- Document every public item of `termite-tui`, `termite-render`,
  `termite-web` and `termite-tui-ffi`, and make the compiler enforce it with
  `#![deny(missing_docs)]` in each crate.
- Write crate overviews for `termite-tui` and `termite-render` with a
  runnable quick start, a module map and the Cargo features, and short
  overviews for `termite-web` and `termite-tui-ffi`.
- Add runnable examples to every `Node` constructor, the `Widget`
  constructors, the widget and chart types, and the major APIs: `Session`,
  the event loop (`poll`, `poll_interaction`, `waker`), stylesheets,
  accessibility, text width profiles, immediate-mode `Frame` and `Layout`,
  and `widget_api`.
- Add `[package.metadata.docs.rs]` (all features, `--cfg docsrs`) to the
  published crates and `doc(cfg)` annotations on items behind a Cargo
  feature or a platform.
- Fix the intra-doc link that broke without the `web` feature and a doc
  comment that had attached to the wrong method (`Node::with_tooltip`).
- Add a `rustdoc` CI job and `just doc-check`: the documentation builds
  with warnings as errors, with and without the optional features, and the
  documentation examples run.

No behaviour, public signature or C ABI version changes.

## Impact

- Rust sources of the four crates (doc comments only), the two published
  `Cargo.toml` files, `.github/workflows/foundation.yml`, `justfile`,
  `CONTRIBUTING.md`, `CHANGELOG.md` and the roadmap.
- New capability spec: `rust-api-reference`.
