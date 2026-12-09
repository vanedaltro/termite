## 1. Complete the doc comments

- [x] 1.1 Document every public item of `termite-tui` and deny `missing_docs`. [Crate root](../../../../crates/termite/src/lib.rs)
- [x] 1.2 Document every public item of `termite-render` and deny `missing_docs`. [Crate root](../../../../crates/termite-render/src/lib.rs)
- [x] 1.3 Document the public items of `termite-web` and `termite-tui-ffi` and deny `missing_docs`; the C ABI version is unchanged. [Web](../../../../crates/termite-web/src/lib.rs) · [FFI](../../../../crates/termite-ffi/src/lib.rs)
- [x] 1.4 Fix the intra-doc link that broke without the `web` feature and move the misplaced `Node::with_tooltip` comment back to its method. [Immediate terminal](../../../../crates/termite/src/immediate/terminal.rs) · [View](../../../../crates/termite/src/view.rs)

## 2. Overviews and examples

- [x] 2.1 Write the `termite-tui` crate overview: quick start, module map and Cargo features. [Crate root](../../../../crates/termite/src/lib.rs)
- [x] 2.2 Write the `termite-render` crate overview with a quick start and module map, and overviews for `termite-web` and `termite-tui-ffi`.
- [x] 2.3 Add a runnable example to every `Node` constructor and `Widget` constructor. [View](../../../../crates/termite/src/view.rs) · [Widget](../../../../crates/termite/src/widget.rs)
- [x] 2.4 Add runnable examples to the widget and chart types and to `Session`, `poll_interaction`, `waker`, `set_stylesheet`, `accessibility_tree`, `set_text_width`, `Session::open` and the immediate-mode `Frame`.

## 3. docs.rs and CI

- [x] 3.1 Add `[package.metadata.docs.rs]` to `termite-tui` and `termite-render` and `doc(cfg)` annotations on the feature- and platform-gated items. [termite-tui](../../../../crates/termite/Cargo.toml) · [termite-render](../../../../crates/termite-render/Cargo.toml)
- [x] 3.2 Add the `rustdoc` CI job and `just doc-check`. [Workflow](../../../../.github/workflows/foundation.yml) · [justfile](../../../../justfile)
- [x] 3.3 Record the change in `CHANGELOG.md`, the Milestone 11 roadmap and `CONTRIBUTING.md`.
