# Termite development roadmap

Begin with the [foundation change](changes/establish-termite-foundation/proposal.md). It proves that Rust, C, C++, Python, Go, and Lua can build the same interactive application against one Rust runtime. The [feature-parity change](changes/specify-upstream-feature-parity/proposal.md) defines the broader target. Its [pinned inventory](changes/specify-upstream-feature-parity/feature-inventory.md) maps Textual and Ratatui features to their requirements.

## First development milestone

1. Review the [foundation proposal](changes/establish-termite-foundation/proposal.md), [design](changes/establish-termite-foundation/design.md), and [tasks](changes/establish-termite-foundation/tasks.md). Record the supported toolchains and target architectures, license, distribution names, and whether clean local installs satisfy the first milestone. The current draft proposes Linux and macOS.
2. Create the Rust workspace and build the headless counter. Use it to prove tree submission, keyboard focus, semantic actions, style, resize, and a deterministic cell snapshot through the native API.
3. Run the counter in a live terminal. Verify terminal setup, input, redraw, and restoration in a pseudoterminal, including startup failure and interrupted shutdown.
4. Expose the counter through the versioned C ABI. Compile the C consumer against the staged header and library. Verify ownership, version negotiation, invalid inputs, and error propagation before adding wrappers.
5. Deliver C++, Python, Go, and Lua counter examples. Run the same headless fixture across all six language APIs and build or install each example in a clean consumer environment on the agreed matrix.

The first implementation target is the native headless counter. It gives terminal integration and the bindings a stable fixture. The foundation is complete when all six APIs pass that fixture and the agreed terminal and packaging checks pass.

## Development milestones

| Milestone | Depends on | Deliverable and completion evidence | OpenSpec work |
| --- | --- | --- | --- |
| Foundation | Foundation review | Interactive counter with matching actions and styled cells across all six languages, plus terminal lifecycle and consumer-install checks | [Foundation tasks](changes/establish-termite-foundation/tasks.md) |
| Runtime, layout, and styles | Foundation | Resizable dashboard with keyed updates, timers, workers, grid, docks, layers, scroll regions, themes, and custom drawing. Snapshots verify resize, clipping, and style precedence | [Milestone 2 draft](changes/build-runtime-layout-and-styles/proposal.md) · [Runtime and compositor](changes/specify-upstream-feature-parity/tasks.md#2-extend-the-runtime-and-compositor) |
| Input and navigation | Runtime, layout, and styles | Workspace with keyboard and mouse routing, overlays, modal results, and a command palette. Interaction fixtures verify shortcut priority, hit testing, and focus restoration | [Input and navigation spec](changes/specify-upstream-feature-parity/specs/input-and-navigation/spec.md) |
| Content, widgets, and motion | Layout, styles, and navigation | Gallery with rich text, Markdown, logs, forms, trees, tables, editors, charts, canvas, calendar, and animation. Catalog checks cover widget behavior and a controlled clock verifies motion | [Application and widget tasks](changes/specify-upstream-feature-parity/tasks.md#3-build-the-application-and-widget-catalog) · [Styling and motion spec](changes/specify-upstream-feature-parity/specs/styling-and-motion/spec.md) |
| Transports and authoring tools | Shared frame and input contracts | Inline and fixed viewports, supported terminal backends, browser transport, native Rust alloc-only rendering, inspection, and live stylesheet reload. Verify each with its documented platform or runtime profile | [Transport and tooling tasks](changes/specify-upstream-feature-parity/tasks.md#4-deliver-transports-and-tooling) |
| Feature-parity release | Applicable milestones above | Published support matrix linking each inventory entry to consumer test evidence and documenting terminal fallbacks and host-specific profiles | [Parity verification tasks](changes/specify-upstream-feature-parity/tasks.md#5-verify-the-parity-claim) |

Transport and tooling work can run alongside widget development once the required contracts have been reviewed. Each follow-on implementation change should identify the parity requirements it delivers and link to the corresponding acceptance fixtures.

## Review and release checks

- Use the active change's proposal, design, specs, and tasks as the scope for implementation. Run `openspec status --change <name>` to check artifact progress.
- Run `openspec validate --all --strict` when updating the specification. Run the applicable implementation checks and record their results before marking tasks complete.
- Verify new shared behaviors through staged consumer artifacts and compare semantic actions, state, and styled cells across the language APIs. Add terminal, browser, or alloc-only checks where the requirement depends on that profile.
- Archive an implementation change after delivery and verification. Keep the feature-parity inventory active until the release checks establish coverage for the pinned baseline.
