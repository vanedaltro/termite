# Design for upstream feature parity

## Context

The [foundation](../archive/2026-11-27-establish-termite-foundation/design.md) defines a retained Rust runtime, private rendering adapter and versioned C ABI. This proposal specifies observable behavior at pinned upstream revisions. The [inventory](feature-inventory.md) links each feature family to a requirement.

## Decisions

### Compose retained components over a cell rendering interface

Keep stable node identity, input routing, widget state and layout in Termite. A measure and arrange pass computes integer boxes before paint. Scroll offsets and ordered layers affect both clipping and hit testing. The compositor resolves decorations and blends cells before handing a frame to the terminal adapter. Use Ratatui primitives where they satisfy the specified clipping and style semantics. Publish Termite-owned geometry, styled text, frame and custom drawing interfaces so applications can build on the same surface in every language.

### Resolve state, styles and motion before paint

Resolve selectors against the active component tree and semantic theme tokens. Preserve the last valid stylesheet on reload and use explicit invalidation for layout, paint and composition. A session time source drives animations, debounce and timers. Headless tests control time and input. Background work delivers results through the owner thread and uses owner and group identity to make cancellation and late completions observable.

### Extend the shared ABI with data and capabilities

Every shared feature has a documented Rust entry point, C representation and idiomatic wrapper in C++, Python, Go and Lua. Prefer batched data for view submission, custom drawing and collection updates. Transport capabilities and integration profiles are discoverable. Rust's alloc-only profile covers cell rendering and alloc-compatible widgets. Rust macros and Python conventions get host-idiomatic equivalents. Native transport integrations may have platform constraints. Specify any alternate backend limitations and unsupported behavior in their acceptance matrices.

### Keep behavior consistent across transports

Terminal and browser adapters normalize inputs and emit frames through the same runtime. Live terminal modes require restoration checks. Browser transport needs its own protocol, session lifecycle and security review before implementation. Test logical rendering with a common headless fixture, real terminal behavior with pseudoterminals, and browser interaction with an installed client. The graphical parity claim refers to the pinned catalog and requires evidence for each applicable row.

## Sequencing and risks

Start after the reviewed foundation. Establish geometry, compositing and style before a large widget catalog. Add interaction and content once those contracts can support retained editing and focus. Deliver advanced visual widgets, tooling, transports and opt-in profiles when their prerequisites are in place. Define backend and browser limits before declaring those profiles supported. The initial implementation plan will set toolchain baselines, performance budgets and platform release gates using measured evidence.
