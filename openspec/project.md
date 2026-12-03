# Termite project definition

## Product

Termite is a Rust library for building rich terminal applications. Developers can build the same class of applications in native Rust, C, C++, Python, Go, and Lua. Textual sets the target for graphical breadth, including complex layouts, layered screens, cascading styles and themes, animation, rich content, editors, and data widgets. The [graphical roadmap](../docs/graphics-roadmap.md) maps those families to proof applications and upstream references.

## Architecture direction

- One Rust runtime owns the retained component tree, layout, focus, action routing, and terminal lifecycle. Applications own their domain state and update the UI through stable component keys and semantic actions.
- Use Ratatui and Crossterm behind private adapters for the foundation. Termite owns the public layout and rendering contracts so it can extend cell composition for features such as layers and animation.
- Ship the feature-parity release with Termite-owned terminal rendering and output adapters. The release dependency graph must exclude Ratatui, including optional and transitive dependencies. Preserve the terminal behavior and supported backend profiles delivered by earlier milestones.
- Rust gets a native typed API. C gets a versioned ABI with explicit ownership and error reporting. C++, Python, Go, and Lua expose idiomatic interfaces over that ABI. Shared behavior is implemented once in Rust. See the [upstream source review](../docs/research/termite-tui-architecture.md).

## Capability sequence

The [development roadmap](roadmap.md) gives the build order, first implementation target, and completion checks for each milestone.

1. Prove runtime, composition, and binding parity with a styled interactive counter. The [foundation change](changes/archive/2026-11-27-establish-termite-foundation/proposal.md) contains the initial requirements and scenarios.
2. Build styling and layout primitives for a resizable dashboard. Specify the box model, clipping, scroll behavior, layers, theme resolution, and terminal capability fallbacks.
3. Build the interactive application model. Specify mouse routing, key bindings, screens, modal focus, and command discovery.
4. Expand content and widgets. Deliver a gallery and workspace covering rich text, Markdown, logs, forms, trees, tables, and editing.
5. Add motion and the authoring workflow. Prove animation with a controlled clock and demonstrate stylesheet reload and inspection. Timing, invalidation, and layering requirements can inform earlier changes.

The [upstream parity change](changes/archive/2026-12-02-specify-upstream-feature-parity/proposal.md) requires observable parity for Textual's documented terminal UI capabilities through Termite's APIs. Its [pinned inventory](changes/archive/2026-12-02-specify-upstream-feature-parity/feature-inventory.md) also retains Ratatui's observable behavior as a reference for existing features. Use focused implementation changes to deliver the requirements in stages.

## Acceptance across capabilities

- Drive identical input through all six public APIs for shared UI behavior. Compare actions and styled cells at defined checkpoints.
- Verify keyboard navigation, focus changes, resize behavior, Unicode width and clipping, and degraded terminal capabilities wherever they affect a feature.
- Verify live terminal lifecycle in a pseudoterminal and exercise each binding from clean consumer environments on the agreed target matrix.
- Review the proposal, design, and tasks before starting a medium or large capability. Validate the OpenSpec change and run its implementation checks before archiving it.

## Decisions to resolve during foundation review

- Confirm target architectures and toolchain versions. The draft proposes Linux and macOS for initial acceptance and leaves Windows timing open.
- Choose the project license and distribution names. The product name is Termite.
- Decide whether the first milestone requires published packages or whether verified clean installs from build artifacts meet the release criteria.
