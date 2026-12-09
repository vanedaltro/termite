# rust-api-reference Specification

## Purpose
The Rust API reference: every public item of the Termite crates is documented, the crate pages introduce the API with a runnable quick start, widget and node constructors carry examples that run as documentation tests, docs.rs shows which feature each gated item needs, and CI keeps all of this from regressing.

## Requirements

### Requirement: Every public Rust item is documented
The `termite-tui`, `termite-render`, `termite-web` and `termite-tui-ffi` crates SHALL deny the `missing_docs` lint, so every public module, type, field, variant, constant, function and method carries a doc comment on every supported target and feature set.

#### Scenario: An undocumented item fails the build
- GIVEN a new public field without a doc comment in one of the four crates
- WHEN the crate is built, linted or documented
- THEN the build SHALL fail with a missing documentation error

### Requirement: Crate overviews
The crate documentation of `termite-tui` and `termite-render` SHALL give an overview, a runnable quick start, a map from each area of the API to its main items, and the Cargo features with what each enables. The `termite-web` and `termite-tui-ffi` crate documentation SHALL say what the crate is for and where its contracts are described.

#### Scenario: The quick start runs
- GIVEN the `termite-tui` crate documentation
- WHEN its examples run as documentation tests
- THEN the quick start SHALL build a view, press a button with injected input and observe the counter change

### Requirement: Runnable examples on widgets and major APIs
Every `Node` constructor, every `Widget` constructor and the major APIs (the session and its event loop, stylesheets, accessibility, text width profiles, immediate-mode frames and layouts, and the third-party widget contract) SHALL carry an example that runs as a documentation test. A node example SHALL submit its node to a headless session and draw it.

#### Scenario: A node example draws its node
- GIVEN the example on a `Node` constructor
- WHEN the documentation tests run
- THEN the node SHALL be accepted by a headless session and drawn without error

#### Scenario: Examples check behaviour
- GIVEN the examples on `Session::set_stylesheet`, `Session::poll_interaction` and `Session::accessibility_tree`
- WHEN the documentation tests run
- THEN they SHALL assert the styled cell, the routed action and the accessible role and name they describe

### Requirement: Feature-gated items are marked on docs.rs
The published crates SHALL ask docs.rs to document every feature with the `docsrs` configuration, and items that exist only with a Cargo feature or on some platforms SHALL be annotated so the generated pages name the feature or platform they need.

#### Scenario: A feature badge on docs.rs
- GIVEN the `termite-render` documentation built with all features and `--cfg docsrs` on a nightly toolchain
- WHEN a reader opens `text::with_profile`
- THEN the page SHALL say that it is available on the `std` feature

### Requirement: Documentation is checked in CI
CI SHALL build the documentation of the workspace with warnings as errors, with every feature and with the default features of the published crates, and SHALL run the documentation tests of every crate. The same checks SHALL be available locally as one command.

#### Scenario: A broken intra-doc link fails CI
- GIVEN a doc comment that links to an item that does not exist without an optional feature
- WHEN the documentation job builds the published crates with their default features
- THEN the job SHALL fail on the unresolved link

#### Scenario: A failing example fails CI
- GIVEN a documentation example whose assertion no longer holds
- WHEN the documentation job runs the documentation tests
- THEN the job SHALL fail
