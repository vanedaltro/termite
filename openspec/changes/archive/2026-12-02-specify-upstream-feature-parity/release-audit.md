# Milestone 6 first-pass evidence audit

Baseline: Termite `84e2653`, Textual 8.2.8 and Ratatui 0.30.2. The table follows the [pinned inventory](feature-inventory.md) in order and includes evidence from later candidates. The last column identifies the remaining implementation or verification for release. The [support matrix](../../../../docs/support-matrix.md) records candidate profiles and links all inventory requirements to their cases.

The [widget and style evidence index](catalog-evidence.md) links named cases to specific fixture steps and calls out the assertions still needed.

| Inventory requirement | Baseline evidence | Release work |
| --- | --- | --- |
| Component lifecycle and queries | [Shared component query replay](../../../../tests/fixtures/component-queries.ndjson), [native lifecycle and error tests](../../../../crates/termite/tests/components.rs) | Covers type, ID, class, selector lists, scoped and immediate-child queries, breadth-first lookup, removal and remount generations. Verify final hosted artifacts |
| Message routing and actions | Rust input-routing tests and staged workspace replay | The Milestone 6 branch adds structured application messages and scoped defaults. The shared replay checks bubbling, payloads, propagation stop and default suppression. Rust verifies stale acknowledgements and mount cleanup. Verify using final release artifacts |
| Reactive updates | [Reactive values](../../../../tests/fixtures/reactive-state.ndjson), [refresh and recomposition](../../../../tests/fixtures/reactive-refresh.ndjson), and [native geometry tests](../../../../crates/termite/tests/reactive.rs) | Atomic validation and derived values, watcher FIFO, paint and layout invalidation, and coalesced requests for caller-owned keyed composition. Verify final hosted artifacts |
| Workers and timers | [Dashboard worker replay](../../../../tests/verify_dashboard.py), [worker groups](../../../../tests/fixtures/worker-groups.ndjson), [worker progress](../../../../tests/fixtures/worker-progress.ndjson), [worker states](../../../../tests/fixtures/worker-states.ndjson), [timer control](../../../../tests/fixtures/timer-control.ndjson), [missed ticks](../../../../tests/fixtures/timer-missed-ticks.ndjson), [timer diagnostics](../../../../tests/fixtures/timer-diagnostics.ndjson), and [native scheduler tests](../../../../crates/termite/src/scheduler.rs) | The staged APIs exercise worker group membership, replacement, scoped cancellation, outcomes, stale progress rejection, known and unknown totals, clamped percentages, deferred start and ordered state notifications. Timer cases cover pause, resume, reset, finite intervals, cancellation, owner cleanup, coalescing, phase-preserving skipping, catch-up, and named timer and event diagnostics. Verify final hosted artifacts |
| Application helpers | Session title API, [subtitle replay](../../../../tests/fixtures/session-subtitle.ndjson), [output replay](../../../../tests/fixtures/application-output.ndjson), and [live PTY checks](../../../../tests/verify_transport.py) | The six staged macOS consumers passed fullscreen suspend/resume and captured output routing. PTY checks verify that a worker record appears in the log while the header remains intact and a captured escape sequence stays out of terminal output. Native Rust also passed these fullscreen checks with Termina, Termion, and Termwiz under Rust 1.88. Fixed and inline suspension, resize, redraw, backend retention, close while suspended, and [native sender lifecycle and backpressure](../../../../crates/termite/tests/application_output.rs) have local coverage. Verify hosted profiles and review [scoped print capture and subscriber fan-out](#captured-print-and-stream-routing) |
| Cell geometry and nested layouts | [Stylesheet spacing replay](../../../../tests/fixtures/stylesheet-spacing.ndjson), [flow sizing replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson), and [layout switching replay](../../../../tests/fixtures/stylesheet-layout-switch.ndjson) | Fixtures cover margins, padding, fractional sizing, alignment, viewport-relative dimensions, odd-size resize, mounted layout changes, and retained state. [Grid slot sizing](../../../../tests/fixtures/grid-slot-sizing.ndjson) checks automatic track measurement, typed slot limits and pointer hits. [Grid span sizing](../../../../tests/fixtures/grid-span-sizing.ndjson) covers spanning box measurement, fractional track sizing and resize clipping. Audit streaming and remaining sizing constraints |
| Grid and docking | [Typed grid replay](../../../../tests/fixtures/grid-and-docking.ndjson), [stylesheet edges](../../../../tests/fixtures/stylesheet-flow-edges.ndjson), [stylesheet grids](../../../../tests/fixtures/stylesheet-grid.ndjson), [box sizing](../../../../tests/fixtures/stylesheet-box-sizing.ndjson), and [named layer layout](../../../../tests/fixtures/stylesheet-layer-layout.ndjson) | The fixtures check spans, tracks, sizing, nested measurement, independent named-layer edge reservations, scroll clipping, alignment, hit targets, resize, and cascade reset. Verify final installed artifacts |
| Positioning and layer composition | Staged [placement](../../../../tests/fixtures/stylesheet-placement.ndjson), [layout exclusion](../../../../tests/fixtures/stylesheet-display.ndjson), [named layers](../../../../tests/fixtures/stylesheet-layers.ndjson), [position](../../../../tests/fixtures/stylesheet-position.ndjson), and [shadows](../../../../tests/fixtures/stylesheet-shadows.ndjson) replays | Verify offsets, visibility, display, layers, absolute positioning, and shadow composition from final release installs |
| Scrollable regions | Dashboard scroll offsets and clipped cells, collection widgets, [per-axis overflow](../../../../tests/fixtures/stylesheet-overflow.ndjson), [stylesheet flow scroll](../../../../tests/fixtures/stylesheet-flow-scroll.ndjson), [scroll policy](../../../../tests/fixtures/scroll-policy.ndjson), and [natural widget widths](../../../../tests/fixtures/stylesheet-widget-overflow.ndjson) | Staged replays cover keyboard and wheel routing, forced scrolling and reveal, nested diagonal wheel routing, width changes after tree and log updates, resize clamping, proportional scrollbars, stable gutters, track paging and thumb dragging. Verify release artifacts and audit nested layout sizing |
| Stylesheet cascade | Rust stylesheet precedence and combinator tests, staged invalid and valid reload | See the [case-level evidence](catalog-evidence.md#style-cases) for selector lists, nesting, interactive and structural states, stylesheet variables and live theme tokens. The [declaration audit](catalog-evidence.md#stylesheet-declaration-reconciliation) verified recognition for every documented property and found additional declaration and value gaps. Verify their behavior and the remaining [color selector states](catalog-evidence.md#pseudo-class-reconciliation) |
| Theme tokens and switching | Dashboard palette and stylesheet tokens, staged themed frames | The Milestone 6 branch adds [named palettes, appearance selectors, live semantic tokens, serialization and color-depth fallback](../../../../tests/fixtures/theme-palettes.ndjson), [opaque color formats and automatic foreground](../../../../tests/fixtures/stylesheet-colors.ndjson), and [alpha colors for painted cells](../../../../tests/fixtures/stylesheet-alpha.ndjson). [Theme derivatives](../../../../tests/fixtures/theme-derivatives.ndjson) cover lightness scales, muted colors and live overrides. [Theme paint tokens](../../../../tests/fixtures/theme-paint-tokens.ndjson) cover automatic and attenuated text, translucent roles, and opaque widget aliases. Verify additional text attributes |
| Decorations and state styling | Cell styles, structural chrome and drawing fixtures | The Milestone 6 branch adds [full-area backgrounds and tints](../../../../tests/fixtures/stylesheet-surfaces.ndjson), [outlines and hatches](../../../../tests/fixtures/stylesheet-decorations.ndjson), [layout-aware per-edge borders](../../../../tests/fixtures/stylesheet-borders.ndjson), [styled border captions](../../../../tests/fixtures/border-captions.ndjson), [joined keylines](../../../../tests/fixtures/stylesheet-keylines.ndjson), [group and text opacity](../../../../tests/fixtures/stylesheet-opacity.ndjson), [action link styles](../../../../tests/fixtures/stylesheet-links.ndjson), [scrollbar interaction styles](../../../../tests/fixtures/scrollbar-styles.ndjson), and [stylesheet](../../../../tests/fixtures/stylesheet-pointer.ndjson) and [widget pointer hints](../../../../tests/fixtures/pointer-defaults.ndjson). [Edge shorthands](../../../../tests/fixtures/stylesheet-edge-shorthands.ndjson) verify field order, default color, alpha and resets. [Edge colors](../../../../tests/fixtures/stylesheet-edge-colors.ndjson) verify widget and backdrop roles, caption inversion, and alpha. [Collapsed borders](../../../../tests/fixtures/stylesheet-collapsed-borders.ndjson) verifies junction glyphs, later-pane styles, clipping and resize. [Attributed snapshots and inline text](catalog-evidence.md#style-cases) verify inheritance, per-run clears, wide-cell continuations, and legacy snapshot compatibility. Revisit loading and selection hints with the associated widget capabilities |
| Animation and transitions | [Timed easing and completion](../../../../tests/fixtures/gallery-content.ndjson#L32), [delay, speed, interruption, explicit cancellation and reduced motion](../../../../tests/fixtures/gallery-content.ndjson#L86), and [native motion tests](../../../../crates/termite/tests/motion.rs) | Implement [stylesheet-triggered transitions](design.md#proposed-stylesheet-transitions) and verify the hosted release profiles |
| Input normalization | Rust capture/paste tests and staged workspace replay | The Milestone 6 branch adds ordered pointer boundaries with mount generation and capture suppression. Implement [click counts](catalog-evidence.md#consecutive-clicks-and-canceled-gestures) and verify the extended polls against final release artifacts and declared profiles |
| Key bindings and focus | Rust input priority test and staged workspace shortcuts | The Milestone 6 branch adds component and ancestor focus notifications. The shared replay verifies ordering and mount identities in all six staged APIs. Verify against final release artifacts |
| Screens and overlays | Rust modal and focus-restoration tests, staged workspace navigation | The Milestone 6 branch adds independent modes. The shared replay verifies stack, focus, modal results and visible cells. Rust verifies cancellation of timers owned by a removed mode. Implement [maximize and restore](catalog-evidence.md#screen-maximize-and-restore) and [managed notifications](catalog-evidence.md#application-notification-lifecycle), then verify final release artifacts. |
| Command discovery | Rust provider tests, [workspace palette replay](../../../../tests/fixtures/workspace.ndjson), [header action replay](../../../../tests/fixtures/header-action.ndjson), and [pinned footer palette](../../../../tests/fixtures/footer-palette.ndjson) | The live workspace example opens its searchable palette from the header and the pinned footer entry, which share the shortcut action. Verify hosted installs and audit the reusable palette presentation contract |
| Styled text and wrapping | [Rust rich-text tests](../../../../crates/termite/tests/rich_text.rs), staged gallery, [stylesheet text flow replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson), and [paragraph wrap trimming](../../../../tests/fixtures/paragraph-wrap-trim.ndjson) | Static text has stylesheet-driven alignment, word wrapping and overflow with cell and target assertions. Verify installed release artifacts and audit widget-specific flow and editing behavior |
| Markup links and Markdown | Rust content tests, staged gallery, and [Markdown viewport replay](../../../../tests/fixtures/markdown-text-flow.ndjson) | The viewer applies stylesheet text flow to rendering, heading jumps, scroll limits, and link navigation. Implement [streamed fragments](catalog-evidence.md#streamed-markdown-and-split-inline-markup) and [selection across read-only content](catalog-evidence.md#cross-widget-selection-and-copy), then verify final release installations |
| Text fields and validation | [Editor tests](../../../../crates/termite/tests/editor.rs), [catalog cases](catalog-evidence.md#widget-cases), and [host validators](../../../../tests/fixtures/host-field-validation.ndjson) | Covers bounded rules, patterns, URLs, application-defined validation, diagnostics on edit, blur and submit, password display, and input templates. Audit remaining template interactions and verify hosted profiles |
| Multiline editor | Rust editor tests, staged gallery, [soft-wrap replay](../../../../tests/fixtures/editor-soft-wrap.ndjson), and [document tab replay](../../../../tests/fixtures/editor-tabs.ndjson) cover visual navigation, selection, undo, narrow gutter resize and configurable tabs | Verify hosted installs. The [pinned Textual TextArea](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L1082) supports per-widget Tree-sitter language registration and live highlight-query replacement. Termite currently exposes built-in Rust and JSON lexical profiles. Audit the remaining TextArea options |
| Logs and structured values | [Log operations](../../../../tests/fixtures/log-operations.ndjson), [wrapped entries](../../../../tests/fixtures/log-wrap.ndjson), [line limits](../../../../tests/fixtures/log-line-limit.ndjson), [formatted writes](../../../../tests/fixtures/log-text-format.ndjson), [representation highlighting](../../../../tests/fixtures/log-repr-highlight.ndjson), [custom highlighting](../../../../tests/fixtures/log-highlight-rules.ndjson), [renderable writes](../../../../tests/fixtures/log-renderable.ndjson), [per-write scrolling](../../../../tests/fixtures/log-write-scroll.ndjson), [width controls](../../../../tests/fixtures/log-width-options.ndjson), [deferred writes](../../../../tests/fixtures/log-deferred-writes.ndjson), [animated scrolling](../../../../tests/fixtures/log-animated-scroll.ndjson), and [native log tests](../../../../crates/termite/tests/log_view.rs) | Covers styled entries, JSON formatting, batched appends, clear, rendered-line retention, large scroll offsets, word wrapping, trusted markup, built-in or application-defined highlighting, and styled snapshots of declared nodes. Rich integration is tracked in [portability](specs/portability-contract/spec.md) |
| Toggle and choice controls | Rust mounted-widget tests, staged gallery, [select dismissal](../../../../tests/fixtures/select-dismissal.ndjson), and [constrained choice replays](../../../../tests/fixtures/choice-viewport.ndjson) | The [pinned Textual select](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_select.py#L631) closes on Escape or blur and restores the committed highlight on reopen. Termite matches those semantics for its inline select. In the pinned headless app the menu overlaid the next control without moving it. Termite currently reflows siblings, so floating overlay geometry remains open |
| Lists and trees | Rust tree tests, staged gallery, [list viewport](../../../../tests/fixtures/list-viewport.ndjson) and [tree navigation](../../../../tests/fixtures/tree-navigation.ndjson) | Implement [bulk sibling expansion](design.md#proposed-bulk-tree-sibling-expansion) and verify hosted release artifacts |
| Data tables | [Data table case index](catalog-evidence.md#widget-cases), [sort and width replay](../../../../tests/fixtures/data-table-sort.ndjson), and [Rust table tests](../../../../crates/termite/tests/table.rs) | Covers navigation, pinned bands, resize, labels, hidden cursor scrolling, styled cells, multiline rows, keyed header clicks, alternating row styles, stable sorting and measured widths. [Cursor navigation replay](../../../../tests/fixtures/data-table-cursor-navigation.ndjson) verifies axis-specific keyboard behavior. [Cell geometry replay](../../../../tests/fixtures/data-table-cell-geometry.ndjson) verifies configurable header height and cell padding. [Table hover](../../../../tests/fixtures/data-table-hover.ndjson) verifies cell, row and column highlights and keyboard suppression. [Cursor styling](../../../../tests/fixtures/data-table-cursor-style.ndjson) verifies custom color priorities. [Programmatic movement](../../../../tests/fixtures/data-table-cursor-movement.ndjson) verifies keyed cursor changes, immediate reveal, and event rules. [Click activation](../../../../tests/fixtures/data-table-click-activation.ndjson) checks supported cursor modes, pinned bands, hidden cursors and default behavior. [Animated reveal](../../../../tests/fixtures/data-table-animated-reveal.ndjson) verifies sampled scroll offsets, resize, replacement, interruption, and reduced motion. Audit remaining custom rendering equivalents |
| Tabs and content containers | Rust pane tests, staged gallery replay, 24 [custom disclosure checkpoints](../../../../tests/fixtures/collapsible-symbols.ndjson) and 37 [empty switcher checkpoints](../../../../tests/fixtures/switcher-empty.ndjson) in each of the six staged APIs | Verify hosted release artifacts, and complete the animated tab indicator and horizontal reveal cases |
| Labels and structural widgets | Rust chrome tests, staged gallery, [structural alignment replay](../../../../tests/fixtures/stylesheet-chrome-alignment.ndjson), [structural sizing replay](../../../../tests/fixtures/stylesheet-chrome-sizing.ndjson), [screen titles](../../../../tests/fixtures/screen-titles.ndjson), [header expansion](../../../../tests/fixtures/header-expansion.ndjson), [header actions](../../../../tests/fixtures/header-action.ndjson), [footer actions](../../../../tests/fixtures/footer-actions.ndjson), [footer scrolling](../../../../tests/fixtures/footer-scroll.ndjson), [footer animation](../../../../tests/fixtures/footer-animation.ndjson), [footer presentation](../../../../tests/fixtures/footer-presentation.ndjson), [footer groups](../../../../tests/fixtures/footer-groups.ndjson), and [pinned footer palette](../../../../tests/fixtures/footer-palette.ndjson) | Verify hosted installs. Audit the pinned header clock |
| Progress and indicators | Rust visual tests, staged gallery replay and the [line gauge replay](../../../../tests/fixtures/chart-and-gauge.ndjson#L8) | The thin gauge reflows with viewport width and independently styles each segment. The [pinned loading probes](catalog-evidence.md#loading-indicator-and-component-cover) establish the remaining automatic motion and component cover cases. Implementation and release verification are open |
| Charts and sparklines | Rust visual tests, staged gallery replay, [named axes and datasets](../../../../tests/fixtures/chart-and-gauge.ndjson), and [sparkline presentation](../../../../tests/fixtures/sparkline-presentation.ndjson) | Complete chart configuration and the [sparkline bucket cases](catalog-evidence.md#sparkline-bucket-summaries), then verify release installs on the declared hosts |
| Canvas and drawing primitives | Rust drawing tests, staged gallery, [marker replay](../../../../tests/fixtures/drawing-markers.ndjson), and [subcell marker replay](../../../../tests/fixtures/subcell-markers.ndjson) | Verify hosted release installs. Local tests cover the full marker catalog, mixed-color half blocks, clipping, and clear |
| Calendar and decorative rendering | [Calendar catalog cases](catalog-evidence.md#widget-cases), Rust visual tests, and staged gallery replay | Verify calendar presentation and date styles on the declared hosts and document original decorative equivalents |
| Frame buffers and custom widgets | [Native custom buffer and drawing tests](../../../../crates/termite/tests/alloc_profile.rs) compare both snapshot formats and cursor while caller state changes under the same key. [Installed drawing replay](../../../../tests/fixtures/drawing-markers.ndjson#L10) checks attributes, ordered wide-cell clearing, resize, cursor and preserved mount identity. | The [shared raster check](#subcell-raster-and-chart-markers) covers the opt-in drawing and chart APIs. Verify hosted release artifacts |
| Terminal viewport modes | Staged transport replay and fixed/inline PTY suite | Rerun fullscreen, fixed and inline cases and record negotiated capabilities |
| Backend selection | Milestone 5 optional backend PTY suite | Rerun the supported backends and index documented fallbacks and unsupported viewport requests |
| Browser transport | [Chromium replay and server checks](#local-chromium-verification) | The candidate passed locally in single-process mode. Verify the default Ubuntu profile in hosted CI |
| Alloc-only Rust profile | Local locked `thumbv7em-none-eabihf` consumer build and [native frame equivalence tests](../../../../crates/termite/tests/alloc_profile.rs) | Verify the declared embedded build and dependency boundary on the hosted release candidate |
| Deterministic replay and snapshots | Staged authoring replay and SVG export checks | Index deterministic input, timing, resize and styled export assertions |
| Live stylesheet and diagnostics | [Accepted and rejected nested stylesheets](../../../../tests/fixtures/stylesheet-nesting.ndjson#L2) check diagnostic offsets and retained colors. [Native watcher tests](../../../../crates/termite/tests/authoring.rs) check live file reload and recovery | Verify the isolated hosted artifacts and documented file watching profile |
| Authoring and integration helpers | [Cross-language composition replay](../../../../tests/fixtures/authoring.ndjson) checks geometry, cells and diagnostics. [Public construction and integration profiles](../../../../docs/support-matrix.md#upstream-integration-profiles) map host-specific equivalents | Verify the final hosted consumer builds |
| Feature and API coverage | Six-language staged counter, dashboard, workspace, gallery and authoring suites | Link every named widget and style property to applicable assertions and public APIs |
| Compatibility and installed artifacts | [Source-archive conformance](#isolated-consumer-installation), [ABI 1.0 clients](#backward-compatibility), and the transport ABI probe | Verify the final candidate and the legacy client path on both hosted targets |
| Upstream integrations and assets | [Public integration profiles](../../../../docs/support-matrix.md#upstream-integration-profiles) link authoring, messages, styled log rendering, diagnostics, custom painting, cursor, terminal lifecycle, embedded rendering and original gallery cases | Verify the final release revision and carry the same profile mapping into the archived change |

## Inventory acceptance traceability

Each of the 42 [inventory families](feature-inventory.md) now links to
an acceptance case or runtime verifier, with a matching row in the
[support matrix](../../../../docs/support-matrix.md) and this audit. The
36 indexed shared replay references matched the recorded ABI 1.75
source-archive results for Rust, C, C++, Python, Go and Lua. The
other entries point to profile, source-archive or compatibility checks.
The case-level index and task list still track outstanding behavior
and hosted release coverage.

A local Rust 1.88 run of
`cargo build --locked -p termite-embedded-example --target thumbv7em-none-eabihf`
passed on the working candidate. The local dependency verifier checked
all 11 profiles. The hosted embedded and dependency checks remain
release gates.

The [consumer runner](../../../../tests/verify-consumers.sh) can test a working tree or extract a committed source archive and build independent consumers. CI runs the archive mode. Release evidence must come from the final candidate and declared host profiles.

Profile evidence starts from the [Milestone 5 checkpoints](../2026-11-27-build-transports-and-authoring-tools/acceptance.md). Ubuntu 24.04 and macOS 15 are the proposed hosted release profiles. Chromium on Ubuntu and the Rust `thumbv7em-none-eabihf` target have dedicated checks. Platforms and transports outside those profiles need their own passing evidence before inclusion in the support matrix.

Ratatui's collapsed border example overlaps adjacent pane edges by one
cell, merges the line connections, and draws the active pane last to give
its border style precedence. Termite's collapsed-border replay verifies
this arrangement with shared cells, exact and fuzzy Unicode junctions,
active-pane styling, and pointer targets. The ordinary layout rules
supply the overlap through placement or matching negative margins.
[Pinned Ratatui example](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/examples/collapsed-borders.rs)

Ratatui's thin gauge uses a left-aligned label and fills the remaining
track with independent symbols and styles. Termite calculates the track
width from the assigned content box and keeps the segment attributes in
the logical frame. [Pinned Ratatui gauge](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/src/gauge.rs)

Textual installs and removes a custom or built-in cover when a widget
enters or leaves its loading state. The default cover stops input events
and replaces the animation with text when animation is disabled. These
behaviors remain open in the parity audit. [Pinned Textual widget](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py) · [Pinned loading indicator](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_loading_indicator.py)

The chart replay verifies axis titles and a bottom legend. Ratatui also
exposes styled tick labels and their alignment, legend positions and
space constraints, and dataset styles and subcell marker modes. Keep
these configurable chart behaviors open until they have case-level
evidence. [Pinned Ratatui chart](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/src/chart.rs)

The enhanced sparkline applies the pinned direction, absent-value,
per-sample style, and custom bar-level behaviors to the visible plot.
The existing integer-only document path keeps its one-row tail window.
[Pinned Ratatui sparkline](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/src/sparkline.rs)

Textual activates an enabled footer item on a pointer press through the
active key binding. Termite uses the same winning binding for the hint
and its pointer action, and updates it when focus or the active screen
changes. [Pinned Textual footer](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_footer.py)

Footer overflow uses Termite's scroll state. A vertical wheel event
moves the footer horizontally while it can move. At an edge the
enclosing region can handle the event. Termite can ease wheel scrolling
on the session clock and accumulate wheel steps against the current
destination. The replay checks how new input, resize, reduced motion,
and programmatic scrolling affect the sample. [Pinned Textual footer scrolling](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_footer.py)

Termite's compact footer reduces the space between hints and bolds
their shortcuts. Optional action deduplication uses the first visible
winning binding as the representative, while all aliases stay
registered for keyboard dispatch. The shared replay covers a scoped
binding that hides one alias, plus repaint, width, scrolling, and
wide-glyph hit regions.

Textual groups consecutive visible actions under a common description
after resolving aliases. Termite configures membership by action ID.
The grouped keys retain their individual action targets while the
description is inert. The replay verifies focus-driven fallback to a
single hint, an interleaved group, wide keys, and scrolled clicks.
[Pinned Textual footer grouping](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_footer.py)

Textual resolves each header field from the screen override when present
and otherwise uses the corresponding application value. Termite applies
the same lookup to each visible screen, including a modal's backdrop,
and retains the overrides when switching modes. Consumers discover this
document support by checking ABI 1.64. The capability mask stays within
the positive range of Lua's signed integer type. [Pinned Textual header](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_header.py)

The header can be configured for the pinned one- and three-row height
behavior, with a complete click toggling the current height. Termite
keeps the one-row, passive header as its default. The shared replay
checks drag cancellation and layout reflow. Chromium exercises both
expansion and collapse.

The pinned Textual header icon invokes the application command palette.
Termite exposes a header action linked to the application's chosen
action ID. The workspace example uses that action ID for its header
icon, keyboard shortcut, and footer hint. Its live PTY check clicks the
icon, opens the modal, filters results, and selects one. [Pinned Textual header icon](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_header.py)

## Local Chromium verification

At `d308561`, Chromium rasterized an exported frame with an italic
`f` and an italic wide glyph beside blank cells. Both glyphs stayed
inside their allocated cells. Before the change, the same probe
detected paint in the neighboring blank cells. The native SVG test
also verified that a wide glyph keeps a single text element and one
clip spanning both columns.
[Chromium verifier](../../../../tests/verify_browser.cjs) · [Native SVG tests](../../../../crates/termite/tests/authoring.rs)

At `c50c9a5`, Chromium observed both the visible and invisible
phases of slow and rapid text blink during 18 consecutive editor
repaints. The regression originally reproduced slow glyphs staying
visible throughout the repaints. Replacement glyphs now resume the
document's blink phase. The existing checks still pass for
reduced-motion handling, concealed glyph geometry, and equality with
the attributed Rust snapshot. Three consecutive local browser runs
passed on macOS 26.7 arm64.
[Chromium verifier](../../../../tests/verify_browser.cjs)

At `a880aaa`, the browser and native replay examples built with Rust 1.88
and the `browser` feature. On macOS 26.7 arm64, Playwright 1.58.2 launched
Chromium 145.0.7632.6 with `--single-process`. The replay verified
keyboard and clipboard input, pointer hints and capture, routed actions,
wide-cell layout and CSS decoration, resize, and clean disconnect. It
compared every rendered cell with the native attributed snapshot,
including the text attributes on wide-cell continuations. The HTTP
origin and version-teardown checks also passed.

With Playwright installed on Node's module path, the local command is
`node tests/verify_browser.cjs target/debug/examples/browser target/debug/examples/dashboard_replay --chromium-single-process`.
The default launch on this host exited with Mach port registration error
141 before page load. The Ubuntu 24.04 job uses the default launch and
still needs a hosted candidate run.

## Verified baseline results

GitHub Actions verified `48ca463` on remote `main`. The Ubuntu 24.04
Chromium step ran the attributed frame comparison, SVG clipping and
decoration raster checks, conceal, blink, and reduced-motion assertions
from that commit. The Ubuntu and macOS 15 jobs passed the installed
consumers and Ratatui dependency checks.
[Baseline job results](https://github.com/vanedaltro/termite/actions/runs/46327827883)

The later candidate `f700e9d` is saved on the local
`verify/milestone-6-f700e9d` branch. It passed strict OpenSpec
validation and the local Chromium verifier with Rust 1.88 and
single-process Chromium. The clean source install built the same
commit with Rust 1.88 on macOS arm64. Rust, C, C++, Python, Go and Lua
each matched 6,149 replies across 137 replays. The installation suite
passed the current fullscreen, fixed and inline PTYs and the five
ABI 1.0 client checks. The local workflow commands also passed
workspace tests, all-feature and all-target compilation, the three
optional fullscreen backends, the bare-metal build, and all 11
Ratatui dependency profiles. Hosted candidate verification remains
open because the GitHub push requires working write credentials.
[Consumer runner](../../../../tests/verify-consumers.sh) · [Hosted workflow](../../../../.github/workflows/foundation.yml)

The [main-branch CI run for `84e2653`](https://github.com/vanedaltro/termite/actions/runs/46092292110) passed workspace tests, staged consumer checks and optional fullscreen backend PTYs on Ubuntu 24.04 and macOS 15. The Ubuntu job also passed its Chromium transport check and the bare-metal build. The workflow gates those last two checks to Linux.

A local rerun of `tests/verify-consumers.sh` passed against the same tracked implementation on macOS 26.7 arm64 with Rust 1.99.1, Go 1.27.4 and Homebrew Lua 5.4. Each language matched the counter and dashboard checks and all 95 workspace, 191 gallery, 22 transport and four authoring replay replies. The run passed its ABI probes and live terminal checks, including Crossterm fullscreen, fixed and inline. An external Cargo project using a local path dependency built and ran the counter offline and passed seven action checkpoints.

### Clipboard export and terminal bell

Pinned Textual 8.2.8 kept copied Unicode text in its session. A
recording driver received one OSC 52 clipboard write carrying the
UTF-8 text as Base64, including an embedded newline and bell byte
inside the encoded payload. Copying an empty string produced an empty
OSC payload and cleared the local value. A live-mode recording
driver received a single bell byte from `bell()`. The mounted
headless driver produced no bell write. The probe verifies the
emitted commands and local state.
[Pinned clipboard implementation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L1770) ·
[Pinned bell implementation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L3907)

Termite has a session clipboard, editor copy and cut, and bracketed
paste input. The shared API does not currently export the clipboard
to a terminal or request a bell. The [terminal effects design](design.md#proposed-clipboard-export-and-terminal-bell)
keeps the session clipboard usable on every profile and adds explicit
transport operations.
[Session clipboard](../../../../docs/dashboard-protocol.md#session-clipboard) ·
[Transport verifier](../../../../tests/verify_transport.py)

### Captured print and stream routing

A mounted Textual 8.2.8 app registered one widget for both streams
and a second for stderr. A Python `print` with two arguments delivered
four ordered writes, including the separator and newline. A stderr
write reached both widgets with the stderr flag. Removing one
subscriber stopped its delivery while the other kept receiving
stderr. The headless driver echoed captured output to the original
streams and restored both Python stream objects on exit. Direct writes
to OS descriptors 1 and 2 reached the original streams without
producing widget events.
[Pinned capture API](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L2084) ·
[Print event](https://textual.textualize.io/events/print/)

Termite currently routes each explicit UTF-8 stream to one mounted
log at a time. Its installed replays verify ordering, log
retention, route replacement, and generation cleanup. Independent
widget subscriptions and scoped host-level stream capture remain
open. The [stream capture design](design.md#proposed-application-output-subscriptions)
preserves the existing log route and adds widget subscriptions.
[Output routing and limits](../../../../docs/dashboard-protocol.md#L941) ·
[Shared output replay](../../../../tests/fixtures/application-output.ndjson)

### Backward compatibility

On macOS arm64, the C, C++, Python, Go and Lua counter sources, headers and wrappers from the [ABI 1.0 foundation commit](https://github.com/vanedaltro/termite/tree/8a1fe877226a322fd0f538199b5d2c310c087dcc) were staged in a temporary directory and built or loaded against the ABI 1.4 shared library. The [foundation verifier](../../../../tests/verify_foundation.py) confirmed exact legacy events and styled frames. All five consumers also passed live PTY resize and terminal restoration after both Escape and Ctrl+C. This was a local source rebuild and load test. Platform and release-artifact coverage remain part of the release checks.

The same five ABI 1.0 clients passed the headless replay and live PTY checks against the local ABI 1.16 border-caption build on macOS arm64.

The installed runner now rebuilds those five clients from the pinned
foundation sources each time CI verifies a candidate. On macOS 26.7
arm64 with Rust 1.88, all five passed against the ABI 1.24 library built
from `43648f9`. They matched the complete headless counter transcript and
passed live resize and restoration after both Escape and Ctrl+C. The
probe also verified the ABI major, caller-owned buffers, ownership checks
and UTF-8 handling through the original Python wrapper.

The [transport ABI probe](../../../../tests/verify_transport.py) covers capability discovery, the explicit unsupported status for an unavailable backend and viewport combination, a cleared output handle, and successful use of the original headless constructor after rejection.

### Local profile reruns

| Profile | Result on the Milestone 6 review branch |
| --- | --- |
| Termina, Termion and Termwiz | All three passed the macOS arm64 fullscreen PTY checks for frames, input and terminal restoration |
| Alloc-only Rust | The library consumer built for `thumbv7em-none-eabihf`. All three host rendering tests passed and the target dependency tree contained no hosted I/O packages |
| Browser host protocol | The HTTP origin and incompatible-version teardown checks passed locally when run independently of Chromium |
| Chromium client | The local launch exited before opening a page with a macOS Mach port registration failure. The verified Chromium client result remains the linked Ubuntu baseline CI run |

At `918fe93`, the optional fullscreen adapters passed again under Rust
1.88, including suspension. The embedded target built and all three host
equivalence tests passed under Rust 1.99.1. The browser host-only verifier
passed. Chromium again exited locally during Mach port registration.

On the joined-keyline build, the Termina, Termion and Termwiz fullscreen PTY checks passed again on macOS arm64 with Rust 1.88. The embedded consumer also built again for `thumbv7em-none-eabihf` using the local stable toolchain.

### Termite-owned terminal output

The replacement uses Termite cell frames for fullscreen, fixed and inline drawing. Unit checks cover wide-glyph replacement and clipping at a fixed edge. The staged consumer suite checks exact actions and styled cells across the six APIs and verifies terminal restoration and viewport behavior. The fullscreen PTY checks exercise Crossterm, Termina, Termion and Termwiz, including repainting the cells released by a wide glyph.

The [dependency profile verifier](../../../../tests/verify_dependency_profiles.py)
checks Cargo's workspace declarations for direct and optional dependencies,
including renamed declarations, and rejects Ratatui packages in the lockfile.
It also checks 11 locked graphs covering default Rust and FFI, each optional
backend through both interfaces, the browser, the embedded renderer, and the
all-feature, all-target workspace. The Rust 1.88 local rerun at `5324f0b` passed all 11.
The embedded graph includes Termite's portable renderer and Serde's alloc
support. The [consumer CI workflow](../../../../.github/workflows/foundation.yml)
runs the same gate on Ubuntu and macOS.

The ABI 1.45 runtime at `ce147b0` passed the Rust 1.88 optional-backend
PTY verifier on macOS 26.7 arm64. The browser host verifier and
`thumbv7em-none-eabihf` build also passed. Playwright 1.58.2's local
Chromium process exited during Mach port registration before loading the
page. The final candidate still needs hosted Ubuntu and macOS evidence,
including the Ubuntu Chromium run.

### Local verification at `762db41`

On macOS 26.7 arm64 with Rust 1.99.1, the staged consumer verifier passed in Rust, C, C++, Python, Go and Lua, including all 32 [scrollbar stylesheet checkpoints](../../../../tests/fixtures/scrollbar-styles.ndjson). The live checks covered Crossterm fullscreen, fixed and inline modes. Locked workspace tests passed for all targets, and the optional fullscreen PTY verifier passed frame output, wide-cell clearing, input and terminal restoration for Termina, Termion and Termwiz. The embedded consumer built for `thumbv7em-none-eabihf`.

A scan of the Cargo manifests and lockfile and a successful `cargo tree --locked --workspace --all-features --target all --prefix none` found zero Ratatui packages. Strict OpenSpec validation passed all 13 items. Hosted Ubuntu and macOS runs, including the Chromium check on Ubuntu, remain outstanding for this implementation.

## TextArea grammar feasibility

An isolated Cargo probe on macOS arm64 built the 15 candidate grammar
packages with Rust 1.88.0 and a single Tree-sitter 0.25.10 runtime. Each
parser accepted a representative input without syntax errors. Each pinned
Textual query compiled and returned captures for its sample. The resolved
graph used `tree-sitter-language` 0.1.7. The runtime and grammar packages
declare MIT licenses in Cargo metadata. Query attribution and release
license notices remain part of implementation review. [Pinned Textual queries](https://github.com/Textualize/textual/tree/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/tree-sitter/highlights) · [Tree-sitter runtime](https://github.com/tree-sitter/tree-sitter/tree/v0.25.10)

| Textual language | Candidate Cargo package and version | Parser ABI | Sample captures |
| --- | --- | --- | --- |
| Python | `tree-sitter-python` 0.25.0 | 15 | 12 |
| Markdown | `tree-sitter-md` 0.5.4 | 15 | 3 |
| JSON | `tree-sitter-json` 0.24.8 | 14 | 15 |
| TOML | `tree-sitter-toml-ng` 0.7.0 | 14 | 7 |
| YAML | `tree-sitter-yaml` 0.7.2 | 14 | 8 |
| HTML | `tree-sitter-html` 0.23.2 | 14 | 11 |
| CSS | `tree-sitter-css` 0.25.0 | 15 | 6 |
| JavaScript | `tree-sitter-javascript` 0.25.0 | 15 | 14 |
| Rust | `tree-sitter-rust` 0.24.2 | 15 | 9 |
| Go | `tree-sitter-go` 0.25.0 | 15 | 4 |
| Regex | `tree-sitter-regex` 0.25.0 | 15 | 8 |
| SQL | `tree-sitter-sequel` 0.3.13 | 15 | 5 |
| Java | `tree-sitter-java` 0.23.5 | 14 | 6 |
| Bash | `tree-sitter-bash` 0.25.1 | 15 | 6 |
| XML | `tree-sitter-xml` 0.7.0 | 14 | 12 |

The Markdown probe used the block grammar with the crate's optional
`parser` feature disabled. This kept the graph on Tree-sitter 0.25.10.
The SQL Cargo and Python packages use the same upstream grammar project.
The XML probe selected the XML entry point. [Markdown grammar](https://github.com/tree-sitter-grammars/tree-sitter-markdown) · [SQL grammar](https://github.com/DerekStride/tree-sitter-sql) · [XML grammar](https://github.com/tree-sitter-grammars/tree-sitter-xml)

A separate native-module probe compiled PowerShell parser 0.26.4 as a
shared library and called its existing C entry point. The same Rust 1.88
process parsed a sample and captured its variable through Tree-sitter
0.25.10, then dropped the parser objects before unloading the module.
Termite integration, wider query semantics, installed bindings and hosted
platform checks remain open.

### Pinned TextArea paint behavior

The pinned Textual source ran a headless 36×8 app on macOS arm64 with
Python 3.13.5, Tree-sitter Python 0.25.2, JSON grammar 0.24.8, Python grammar 0.25.0 and
Rich 14.2.0. The probe registered an explicit syntax theme and inspected
the widget's rendered strips and capture ranges. It used
`{"wide":"界é"}` for JSON and a Python triple-quoted string spanning two
lines with `界` and `é`. Three additional runs with different Python hash
seeds produced identical output.
[Pinned capture collection](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L824) · [Pinned paint order](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L1463)

| Probe | Observed Textual behavior | Termite acceptance case |
| --- | --- | --- |
| Pair and nested string captures | Both query orders gave the string the outer pair's bold plus the inner string's blue and italic. The colon kept the outer red and bold. | Compose style fields across nested ranges and keep the interior style after widening or clipping. |
| Two captures covering the same string | The later conflicting color won. Reversing the pattern order reversed the color. Adding `#set! priority` did not change the result. | Check conflicting fields in both orders and preserve compatible fields. |
| Conceal and locality metadata | Built-in JSON rendered its quotes. Custom `#is? local` and `#is-not? local` patterns both captured the same strings when run separately. | Preserve source symbols and check capture results for the pinned queries that use those directives. |
| Selection over a styled string | Syntax foreground and attributes composed with the selection background. A syntax capture with its own background replaced that background. The caret colors remained visible. | Preserve the visible Termite selection and caret even when a syntax theme assigns backgrounds. |
| Query replacement | Replacing the active JSON query recolored the mounted editor and reset its selection to the first position. | Recolor the mounted editor while retaining Termite's selection, caret, scroll and history. |
| Multiline Python capture | Both rendered lines kept the string color and italic style. The second captured line ended at UTF-8 byte offset 11, including the multibyte character and closing quotes. | Map byte ranges to whole graphemes on both rows and verify wide-cell continuations and pointer positions. |

### Pinned TextArea tab behavior

The pinned Textual app was tested headlessly with a TextArea and a
focusable button. The source document stayed intact throughout the
paint and caret probes. The initial Termite reference replay painted
`a�X` and `界�Y` for the two lines `a\tX` and `界\tY`, while
retaining the original tabs in editor state.
[Pinned tab expansion](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/expand_tabs.py) · [Pinned Tab key dispatch](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L1821)

| Probe | Observed Textual behavior | Termite acceptance case |
| --- | --- | --- |
| Four- and eight-cell stops | In the lines `a\tX` and `界\tY`, the glyphs after the tabs started at display columns 4 and 8 respectively for the two configurations. | Check stop width after narrow and wide graphemes and preserve UTF-8 offsets. |
| Tabs in pointer geometry | In `界\tA\tBC` with four-cell stops, clicks at content columns 1, 2, 3, 4, 5, 7, and 8 produced source columns 0, 1, 1, 2, 3, 3, and 4. Shift+Left from the final hit selected one literal tab. | All visible padding cells address the original tab. Selection and copying use the original source range. |
| Wrapping | With six text columns, `界\tA\tBC` wrapped after the first tab. The next row retained the three-space width of its tab, which had been calculated from the hard line. | Use the same tab widths for wrap and paint. Check the clipped-padding boundary separately when a single tab exceeds a row. |
| Tab key modes | At the end of `界`, spaces mode inserted two spaces for a four-cell stop. Literal mode then inserted one tab. Switching to focus mode moved focus to the next button. | Verify insertion, one-step undo, and focus routing through the document and installed bindings. |

### Document tab geometry and input

The 105 [editor tab checkpoints](../../../../tests/fixtures/editor-tabs.ndjson)
passed through staged Rust, C, C++, Python, Go and Lua consumers. They
exercise four- and eight-cell stops after wide glyphs, clipping a tab
wider than a wrapped row, navigation, raw clipboard bytes, selection
paint, horizontal scrolling, and hits with a gutter. They also cover
default indent, literal and spaces-to-stop input, focus traversal in
both directions, one-step undo and redo, and history retained after a
keyed scene change. The Rust setter uses a positive `NonZeroU16`
width. Scene validation rejects invalid widths and modes and options
on field editors.

All six staged consumers passed 122 editor-tab replies after adding
the [narrow horizontal crop case](../../../../tests/fixtures/editor-tabs.ndjson#L106).
It resizes an unwrapped editor and pans a tab followed by a wide glyph.
The frame clears the clipped half of the wide glyph. Clicking the
next visible character uses its UTF-8 byte offset and paints the caret
at the clicked column while retaining the original tab in the document.

### Paragraph wrap trimming

The 28 [paragraph checkpoints](../../../../tests/fixtures/paragraph-wrap-trim.ndjson)
passed through staged Rust, C, C++, Python, Go and Lua consumers. They
compare default indentation and opt-in trimming, blank hard lines,
nonbreaking spaces, and aligned wide glyphs with attributes and
links. They verify that nowrap restores authored spaces and resizing
reflows measured rows, visible text and hit targets together. The
[pinned Paragraph probes](catalog-evidence.md#static-content-and-paragraph-viewports)
record the whitespace cases used for comparison.

### Subcell raster and chart markers

The original 19 [subcell checkpoints](../../../../tests/fixtures/subcell-markers.ndjson)
passed through staged Rust, C, C++, Python, Go and Lua consumers. The
fixture checks every marker mode, color precedence, clips before and
after resize, clear, mapped points, chart overlap, axis and legend
placement, and line, scatter and bar series. The legacy drawing and
chart fixtures also passed. The occupancy tables use the Unicode
16.0 block names and equivalent symbols. The [pinned Canvas probe](catalog-evidence.md#canvas-subcell-occupancy-and-color)
confirms the mixed-color and overlapping cells.

The local [Chromium run](../../../../tests/verify_browser.cjs) checked
mixed-color drawing and chart glyphs before and after resize.
Fullscreen [PTY cases](../../../../tests/verify_transport.py) verified
colored subcells in all six staged consumers with Crossterm, plus
native termina, termion and termwiz. The [signal monitor](../../../../README.md#array-07-signal-monitor)
uses the new marker modes for a built-in chart and a custom trace.

An isolated install from the local ABI 1.72 source snapshot passed
5,822 replies across 132 shared replays per API. The same install
passed the five ABI 1.0 foreign-client rebuilds and their fullscreen
PTY checks. The all-features workspace suite passed 101 tests, Rust
1.88 checked all targets, and the dependency verifier passed all 11
profiles.

The [grouped-bar regression](../../../../tests/fixtures/subcell-markers.ndjson#L20)
reproduced a collision between Braille and cell marker bars at the same
data coordinate. The fix keeps the bars in separate cells across resize
and retains each bar's glyph and color. All 26 subcell replay checkpoints
passed through the six staged consumers. Chromium checked both
positions and both Braille columns across resize. Fullscreen Crossterm
PTYs passed for all six consumers, along with native Termina, Termion,
and Termwiz PTYs.

The [extreme-coordinate regression](../../../../tests/fixtures/subcell-markers.ndjson#L27)
uses endpoints near both ends of the signed 64-bit coordinate range.
Before clipping in data space, the visible Braille line changed slope
and another segment appeared even though it passed above the plot.
The tested frames now match the equivalent in-range line and exclude
the outside segment at both widths. The six staged APIs passed all
33 subcell replies and the existing chart and drawing replays.

The [reversed-segment replay](../../../../tests/fixtures/subcell-markers.ndjson#L34)
checks a descending segment that enters at the fractional data
coordinate `x = 14 / 3` and a vertical segment wholly outside the
horizontal range. Both sizes matched independent rational clipping.
A separate 150-segment comparison against a rational reference
matched every rendered Braille cell across both directions and
varying viewport sizes.

The local `5810c94` source archive passed all 40 subcell checkpoints
and 6,236 replies across 137 replays per installed API on Rust 1.88.
All five ABI 1.0 clients passed. The all-feature workspace suite and
11 dependency profiles passed locally. Both Array 07 examples
regenerated the SVG frames used for the existing screenshots.

### Empty switcher and ABI 1.74 installation

The local ABI 1.74 snapshot `65d873b` passed the source-archive install
suite with 5,883 matched replies across 134 replays in each of the six
APIs. The [empty switcher fixture](../../../../tests/fixtures/switcher-empty.ndjson)
checks initial absence, keyed additions, focus recovery, retained
edits, and the ordinary first-item default. All five rebuilt ABI 1.0
foreign clients passed against the isolated library and restored
terminal modes in their fullscreen PTYs. The all-features workspace
suite passed 101 tests, and all 11 Ratatui-free dependency checks
passed. Hosted confirmation remains part of the final release.

### Choice paging and ABI 1.75 installation

The 94 [choice paging checkpoints](../../../../tests/fixtures/choice-paging.ndjson)
passed through Rust, C, C++, Python, Go and Lua. They cover both choice
lists, disabled page targets, selected-value retention, two viewport
heights and repeated End inside a scroll region. The
[Chromium verifier](../../../../tests/verify_browser.cjs) sends Page Down
and Home to the focused list and verifies the highlighted cells.
The [fullscreen PTY verifier](../../../../tests/verify_transport.py)
sends the physical key sequences through all six Crossterm consumers
and checks the item keys in their outcomes.

The local ABI 1.75 library built from snapshot `7fcc4ec` passed
5,977 replies in 135 replays per API and all five rebuilt ABI 1.0
foreign-client checks. The live paging assertions ran separately
with the local browser and staged consumers.

### Toggle indicator order in ABI 1.76

All 29 [toggle checkpoints](../../../../tests/fixtures/toggle-position.ndjson)
passed in each of the six staged APIs. The fixture verifies width
measurement and paint for a first-line label with a tab, clicks on
both the label and trailing indicator, disabled-row suppression, and
retained selection during a keyed wide-label update and resize.
The default leading indicator has a separate assertion in the same
fixture. Rust 1.88 checked the workspace with all features and targets.

### Tree navigation in ABI 1.77

The original 88 [tree checkpoints](../../../../tests/fixtures/tree-navigation.ndjson)
passed in each of the six staged APIs. The replay checks branch
movement, overlap when paging, cursor reveal after resize, retained
expansion on a keyed update, and ticketed directory loading.
Local [Chromium](../../../../tests/verify_browser.cjs) verified Space,
Shift+Arrow and Page Down. The [fullscreen PTY verifier](../../../../tests/verify_transport.py)
sent Space, Down and Shift+Down and checked item outcomes in all six
Crossterm consumers. The Rust 1.88 all-features, all-targets check passed.

All 99 tree checkpoints passed in the six staged APIs after adding the
[single-row regression](../../../../tests/fixtures/tree-navigation.ndjson#L89).
The replay checks the next entry's cell and pointer selection after a
multiline label and after a multiline directory error. Local Chromium
also passed tree expansion and navigation with a multiline root label.

### ABI 1.77 isolated install and local profiles

The macOS arm64 source-archive install at local snapshot `434ae47`
matched 6,094 replies across 137 replays in each of Rust, C, C++,
Python, Go and Lua. The five rebuilt ABI 1.0 foreign clients passed
their replay, C ABI and fullscreen restoration checks against the
isolated library. The source-archive suite also ran the native
startup rollback and scoped suspension PTY tests.

The Rust 1.88 all-features workspace suite passed 101 tests. Local
Rust 1.88 builds passed the Termina, Termion and Termwiz fullscreen
PTY cases, the Chromium single-process and server protocol cases,
and the locked `thumbv7em-none-eabihf` embedded build. The dependency
verifier passed all 11 profiles. These runs cover the local candidate.
The declared hosted Ubuntu and macOS workflow remains a release gate.
[Isolated consumer verifier](../../../../tests/verify-consumers.sh) · [Transport verifier](../../../../tests/verify_transport.py) · [Chromium verifier](../../../../tests/verify_browser.cjs) · [Dependency verifier](../../../../tests/verify_dependency_profiles.py)

### Pinned Select overlay geometry

The pinned Textual headless app mounted 16 options in a 14-column
Select. Opening and dismissing the menu preserved the arranged Select
and sibling regions in six viewport and anchor combinations. The probe
measured the visible menu below. Coordinates are zero-based screen
cells. [Pinned overlay styling](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_select.py#L324)

| Screen | Anchor top | Visible menu top | Visible width × height |
| --- | --- | --- | --- |
| 30 × 24 | 1 | 5 | 14 × 12 |
| 30 × 24 | 12 | 12 | 14 × 12 |
| 30 × 24 | 19 | 12 | 14 × 12 |
| 30 × 10 | 6 | 0 | 14 × 10 |
| 16 × 10 | 6 | 0 | 14 × 10 |
| 10 × 7 | 3 | 0 | 10 × 7 |

In a separate run, Down skipped a disabled item and highlighted option
4 while the committed value remained 2. Resizing from 30 × 20 to
10 × 9 kept the menu open and the highlighted and committed values
intact. Clicking the visible first option committed value 1 and closed
the menu. Termite's current Select uses inline reflow, as exercised by
the [dismissal replay](../../../../tests/fixtures/select-dismissal.ndjson).
The [floating design](design.md#proposed-floating-select-menu) adds a
separate presentation using the measured clamp and clipping behavior.

### Pinned Select type-to-search

A mounted Textual 8.2.8 Select started with `Zulu` committed. Typing
`Alp` highlighted `ALPine` ahead of a later prefix match and an
earlier row whose match began farther into its label. Completing
`Alpha` highlighted the option supplied as styled Rich text. A
nonmatching suffix left the highlight and value in place. The query
cleared after idle time, and typing `é` then highlighted `Éclair`.
Escape closed the menu with `Zulu` still committed. Reopening and
typing `b` highlighted `Beta`, which Enter committed. Disabling
type-to-search left the original cursor in place.

The pinned timer's configured interval is 700 ms. One mounted run
cleared the query about 930 ms after its last search key. Timer reset
is processed at the next tick. A native Termite replay opened an
inline Select and confirmed that typing `b` left both cursor and
selection on `Zulu`. The proposed Termite timeout is measured from
the last search key on the session clock, with a deterministic boundary.
[Pinned Select search](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_select.py#L69) · [Pinned timer reset](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/timer.py#L136)

### Pinned Select compact and empty-value behavior

In a 32 × 14 screen, the 18-column bordered Select occupied three
rows and opened a five-row menu directly below. Its compact
counterpart occupied one row and opened a three-row menu. Compact
mode removed the borders from both surfaces and moved the anchor
label to its left edge. In both runs, opening the menu kept the
anchor and its following sibling at their arranged positions.

With blank values allowed, the first menu row displayed the prompt
with a subdued foreground. Selecting that row with Home and Enter
cleared the committed value, closed the menu, restored the closed
prompt, and emitted one change event. Choosing blank again closed
the menu and emitted no further change. A Select with zero choices
could still open and dismiss its blank-only menu. With blank values
disabled, the first option was committed by default, clearing was
rejected, and replacing the options reset the value to the first
option. Constructing a required Select with no options failed.

The Termite replay confirmed a one-row closed control and a legacy
initial empty value. Its open menu contained only keyed options.
An empty option list could not open. The [proposed Select options](design.md#proposed-floating-select-menu)
cover the clear row, required selection and bordered geometry.
[Pinned Select implementation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_select.py#L513) · [Pinned compact OptionList styles](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_option_list.py#L139)

### Floating Select in ABI 1.78

The local source archive `a1d0427` passed the isolated install suite on
macOS arm64 with Rust 1.88. Rust, C, C++, Python, Go and Lua each
matched 6,590 replies across 140 replays, identical to native Rust. The
original ABI 1.0 clients passed against the new library.

- The [floating replay](../../../../tests/fixtures/select-floating.ndjson)
  covers:
  - menu placement over a sibling whose arranged bounds stay fixed
  - disabled rows skipped and revealed, and wheel panning
  - pointer shapes and disabled-row clicks
  - edge shifting across the control, and resize with a pending cursor
  - narrow screens and modal bounds
  - closing on Escape, a click on the control, Tab, a pushed screen,
    unmounting and scrolling the control out of view
- The [search replay](../../../../tests/fixtures/select-search.ndjson)
  repeats the pinned probe: `Alp` ranks `ALPine` first, `é` finds
  `Éclair`, and the query resets at exactly 700 ms. It also covers
  inline search and the disabled option.
- The [value replay](../../../../tests/fixtures/select-values.ndjson)
  covers:
  - the pinned three-row bordered control with a five-row menu
  - border clicks, and a single clear followed by a repeat clear
  - clear-only menus and keyed replacement in both policies
- [Native tests](../../../../crates/termite/tests/select_menu.rs) reject
  invalid required and non-select configurations without disturbing an
  open menu. They also check SVG export of the subdued clear row.

All six installed APIs passed the crossterm fullscreen PTY steps. Real
Enter, arrow and SGR mouse input opened compact, bordered and clearable
menus, ignored border clicks, committed rows drawn over a button and
cleared a value. Termina, Termion and Termwiz passed their PTY cases.
Chromium in single-process mode verified the menu shifting over its
control near the bottom edge. It also ignored a disabled-row click,
committed by pointer and searched with typed keys before Enter. The
Rust 1.88 all-feature workspace check, the workspace tests and strict
OpenSpec validation passed. The hosted Ubuntu and macOS workflow
remains a release gate.

### Textual 8.2.8 inventory reconciliation (task 1.4)

This is local native evidence. Installed-suite totals are recorded at
release. The documentation and export reconciliation was made at
`ac40a77` and committed as `95de431`. The upstream source is the
textual 8.2.8 source tree (version string confirmed in
`pyproject.toml`) plus a PyPI `textual==8.2.8` venv, probed with
`App.run_test` on macOS 26.7 arm64. Line links are anchored to pinned
commit `5e5b7ef`; the local tree was not checked to be exactly that
commit. The classification is in the
[catalog evidence](catalog-evidence.md#documentation-and-export-reconciliation).
This change adds no scene or ABI change.

Scope: 18 guides, 29 event pages, 49 API pages, 14 container classes
and 40 distinct built-in actions on App, Screen, Widget and DOMNode,
plus the default bindings (ctrl+q quit, ctrl+c help_quit, ctrl+c
copy_text) and the five default system commands (Theme, Quit, Keys,
Maximize/Minimize, Screenshot). This adds to the earlier
reconciliations of the 42 widget exports, the 103 declaration handlers
and the 19 pseudo-classes.

Probe results:

- Breakpoints gave `-narrow -short` at 39x10, `-normal -tall` at 40x20
  and `-wide -short` at 120x5.
- Maximize centered the button at (7,3), gave its sibling a zero region
  and added `-maximized-view`. Escape restored the layout, and a
  non-focusable Static was refused.
- Double-click selected `hello world`. Triple-click selected the
  container's text and Ctrl+C copied it. A drag selected
  `world\nsecon`, and a single click cleared the selection.
- Field restrictions: an integer input turned `-1a2.5` into `-125` with
  2 bells, `max_length=3` kept `abc` with 3 bells, and
  `restrict=[a-c]*` rejected `x` and `d`.
- `set_keymap` moved binding `ring` from F1 to F2.
- Ctrl+C showed the notification "Do you want to quit?" with "Press
  ctrl+q to quit the app".
- The fuzzy matcher scored `qt`/Quit at 3.75 with highlights at offsets
  0 and 3, and `qt`/Theme at 0.
- Resize events reported 20x3, then 15x3 after a resize. Show and Hide
  fired on display and visible changes. MouseCapture fired on capture,
  and MouseRelease fired when capture moved to another widget.
- Lazy was absent at the first test frame and mounted after two pauses.
- ItemGrid with min width 10 gave two columns at 25 cells (widths 12
  and 13), three at 30 and five at 52.
- An anchored VerticalScroll followed the tail at 7. After a scroll to
  the top, a new append kept the offset at 0.
- The TextArea matched bracket (0,8) to (2,0).

Gates on the branch: `cargo fmt --all` made no changes. `cargo test
--workspace --all-targets --locked` ran 32 suites with 98 passed and 0
failed. Native replay passed all 121 registered fixtures. `RUSTUP_TOOLCHAIN=1.88.0
cargo check --workspace --all-features --all-targets --locked` passed,
and `openspec validate --all --strict` passed 13 items.

### Click chains in ABI 1.79

This is local native evidence. Installed-suite totals are recorded at
release.

Click chains are implemented in Rust (`Session::poll_click`,
`Session::set_click_interval`) and in the shared document (`poll_click`,
`set_click_interval`). The
[replay fixture](../../../../tests/fixtures/click-chains.ndjson) has 184
steps and 33 click polls. It covers:

- counts 1, 2, 3 with release modifiers
- the exact 500 ms threshold continuing the chain, and 501 ms resetting
  it
- another cell in the same component starting a new chain, while hover
  moves do not reset it
- drag cancellation
- separate chains per button, and a wrong-button release cancelling the
  click
- a release off the target clearing the chain
- button activation still emitting action 7 while counting clicks
- keyed replacement (generation 3 to 5)
- capture changes
- a configured 1000 ms interval
- modal isolation: a press carried over a `push_screen`, clicks outside
  the modal bounds, separate chains per screen, and a reset after
  `pop_screen`

The fixture is registered in
[the workspace verifier](../../../../tests/verify_workspace.py). Native
replay of all 138 registered fixtures passed. A
[native Rust test](../../../../crates/termite/tests/input_routing.rs)
covers:

- the default interval
- zero-interval rejection through Rust and the document
- interval changes
- cancellation when the owner unmounts or mouse reports are disabled
- the 64-click retention limit
- errors after close

Live PTY (fullscreen crossterm, 26x8): after the raised-button click,
the next clicks report counts 2 and 3 for key 52 while action 53 still
fires. A press released at another cell resets the next click to 1.
Passed natively.

Chromium (`--screen-overlays`): the "After" label reports Left1, Left2,
Left3; another cell reports Left1; a drag-cancelled press is followed by
Left1; a right click reports Right1, then Left1. Passed natively with
`--chromium-single-process`.

Other gates: `cargo test --workspace --all-targets --locked` had 0
failures. `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
--all-features --all-targets --locked` is clean. `openspec validate
--all --strict` passed 13 of 13, and `verify_dependency_profiles.py`
passed. Not yet run: the six-API release suite and hosted CI.

### Screen maximize and restore in ABI 1.80

This is local native evidence. Installed-suite totals are recorded at
release.

Verified locally with native builds on macOS at commit `a8a7266`.

The new [replay fixture](../../../../tests/fixtures/screen-maximize.ndjson)
has 66 steps and is registered in
[the workspace verifier](../../../../tests/verify_workspace.py). It covers:

- Direct maximize of an edited field, with the footer kept at the bottom
  edge (`text_at` returns the footer action) and the outside input's
  former cell hitting the maximized field.
- Tab staying on the field, then a resize from 24x6 to 30x5 that reflows
  it with focus kept.
- An ancestor (`container`) request that picks the eligible row, with Tab
  and pointer input cycling between the two peers.
- Restore at the new size with edits and geometry intact, after which Tab
  reaches the outside input.
- Focus moving into the maximized subtree when it was outside it.
- Modal isolation: the modal reports `maximized` null, keeps its own Tab
  order and can maximize its own button. The base screen's maximized
  field comes back after pop.
- A keyed resubmit keeping the maximized component, and a replacement
  with a different kind clearing it.
- A `#form .edited` background selector still applying to the maximized
  field.

A deliberately wrong expectation made the fixture fail, so the matcher is
checking it. Native replay of all 138 registered fixtures passed (138
passed, 0 failed).

[`crates/termite/tests/maximize.rs`](../../../../crates/termite/tests/maximize.rs)
adds 6 Rust tests:

- Rejections, including the default for scroll containers and plain
  rows, which need the opt-in. These are: a label, `maximizable(false)`,
  a scroll container, a row without opt-in, and an unknown key. Each
  leaves the current state unchanged.
- Fallback of a container request to the component itself.
- Hidden siblings refusing focus, plus geometry and `hit_test` checks
  before and after restore.
- A modal being unable to maximize the suspended screen, which keeps its
  state after pop.
- A stylesheet-hidden or removed component restoring the layout.
- A closed session rejecting all three operations.

Gates:

- `cargo test --workspace --all-targets --locked`: 35 suites, 110 tests,
  0 failures.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: clean.
- `openspec validate --all --strict`: 13 passed.
- `tests/verify_dependency_profiles.py`: passed.
- `cargo fmt --all`: applied.

Live checks: the new PTY check in the 26x8 fullscreen Crossterm block of
`verify_suspension` passed natively (a deliberately wrong expectation made
it fail), and the new Chromium check `verifyMaximize` passed in the full
`verify_browser.cjs` run. The installed-API replays for C, C++, Python, Go
and Lua were not run; that happens in the release suite.

After the merge into `verify/milestone-6-handoff`, native replay of all
139 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 111 tests in 35 suites with 0 failures, and `openspec
validate --all --strict` passed 13 of 13.

### Incremental Markdown in ABI 1.81

This is local native evidence. Installed-suite totals are recorded at
release.

Verified locally with native builds on macOS at commit `623c518`, whose
base contains `f741f1d`. Local checks pass.

The [markdown-stream replay fixture](../../../../tests/fixtures/markdown-stream.ndjson)
is registered in [the workspace verifier](../../../../tests/verify_workspace.py).
It covers these scenarios in one viewer:

- Bold and a link split across writes. `inspect_cell` checks bold and the
  link target `https://example.com/docs`, and keyboard focus and
  activation reach that link.
- A heading completed by a later write, checked through the headings list
  and `jump_markdown`.
- Finish, which reports `changed` true and then false.
- Keyed resubmission: the same source keeps the stream, and a new source
  replaces it with `retained_bytes` 0.

A second, tail-anchored viewer covers reading away from the tail. An Up
key keeps the reading position across an append, End engages the tail
again, and the wheel releases and re-engages it.

Native replay of all 138 registered fixtures on the branch passed (138
passed, 0 failed).

[`crates/termite/tests/markdown_stream.rs`](../../../../crates/termite/tests/markdown_stream.rs)
has 8 passing tests. They compare every two-part split and every
per-character stream of a corpus, and 600 generated streams, with a
complete parse. They also check that kept blocks are dropped when a
reference definition appears, that appends are rejected after finish and
for components that are not viewers, keyed resubmission, and the tail
anchor release and re-engage.

Gates:

- `cargo test --workspace --all-targets --locked`: 35 suites, 112 tests,
  0 failures.
- `cargo fmt --all --check`: clean.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: passed with no warnings.
- `openspec validate --all --strict`: 13 of 13 passed.
- `tests/verify_dependency_profiles.py`: passed (alloc-only renderer: 11
  packages; all features: 142 packages).

No live profile was required. The six-API run happens in the release
suite through the shared document ABI.

After the merge into `verify/milestone-6-handoff`, native replay of all
140 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 119 tests with 0 failures, `cargo fmt --all -- --check`
was clean, and `openspec validate --all --strict` passed 13 of 13.

### Timed notifications in ABI 1.82

This is local native evidence. Installed-suite totals are recorded at
release.

Timed notifications were verified at commit `5b063bc` on top of
`verify/milestone-6-handoff`. The shared replay
[`tests/fixtures/notifications.ndjson`](../../../../tests/fixtures/notifications.ndjson)
has 102 steps and is registered in `tests/verify_workspace.py`. It covers
deadline boundaries and expiry while idle, the size limits of the toast
stack, newest-lowest ordering, information, warning and error colors with
styled spans, inline action and link clicks, focus staying put, clear-all,
screen changes and owner lifetime, and compatibility with explicit
overlays.

Gates:

- Native replay: all 140 registered fixtures passed (0 failed).
- `cargo test --workspace --all-targets --locked`: 36 suites, 117 tests,
  0 failures. This includes
  [`crates/termite/tests/notifications.rs`](../../../../crates/termite/tests/notifications.rs)
  (6 tests: rejected notifications leave the stack unchanged, closing a
  modal releases notifications owned by its components, and worker
  threads queue notifications for delivery on the owner thread) and a
  scheduler unit test for native-worker notifications.
- Live Crossterm PTY (`verify_suspension`, fullscreen, 26x8): passed. It
  sends a real SGR click to a toast's inline action, checks that it is
  dispatched as action 7 with focus kept and the toast dismissed once,
  and checks that a 300 ms toast expires on the realtime clock without
  input.
- Chromium: passed ("Chromium verified managed notification placement,
  inline action clicks, focus retention, idle expiry and resize").
- `cargo fmt --check`: clean.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: passed.
- `openspec validate --all --strict`: 13 of 13 passed.
- `tests/verify_dependency_profiles.py`: passed (alloc-only renderer: 11
  packages; all features: 142 packages; Ratatui absent).

After the merge into `verify/milestone-6-handoff`, native replay of all
141 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 125 tests in 37 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13
of 13.

### Cross-widget selection and copy in ABI 1.83

This is local native evidence. Installed-suite totals are recorded at
release.

Read-only `label`, `rich_text` and `markup` nodes can opt in with
`selectable: true` (or `Node::with_text_selection(true)` in Rust). A
primary-button drag selects source graphemes across successive selectable
nodes on the active screen. The selection is painted with the editor
selection style. It survives resize, scroll clipping and suspension of a
covered screen, and it is discarded when its screen is popped or an
endpoint unmounts. `text_selection`, `copy_text_selection` (writes the
session clipboard) and `clear_text_selection` inspect, copy and clear it.
Copied text keeps authored hard breaks and tabs, ignores soft wraps and
joins nodes with a newline.

Verification on commit `4fd50d8`:

- `cargo fmt --all --check` is clean.
- `cargo test --workspace --all-targets --locked`: 35 suites, 111 tests
  passed, 0 failed. This includes 5 tests in
  [`crates/termite/tests/text_selection.rs`](../../../../crates/termite/tests/text_selection.rs)
  (Rust builders, rejection on other node kinds, tab preservation and
  clamping after shorter text, focus loss and unmount clearing, wide
  graphemes and hard breaks) and the selection unit tests.
- Native replay of all 138 registered fixtures passed with 0 failures.
  That includes
  [`tests/fixtures/cross-widget-selection.ndjson`](../../../../tests/fixtures/cross-widget-selection.ndjson):
  188 requests, 48 injected interactions each followed by a poll, 39
  `inspect_cell` checks, 26 `text_selection` checks, 3 copy and 2
  clipboard checks, plus resize (`draw`), `scroll_to` and push/pop screen.
- Live checks: the PTY fullscreen Crossterm 26x8 `verify_suspension` drag
  passed natively, and the Chromium `verify_browser.cjs` run reported
  "cross-widget text selection and copy" verified.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13 passed, 0 failed.
- `tests/verify_dependency_profiles.py` passed (alloc-only renderer: 11
  packages; workspace with all features: 142 packages; Ratatui absent).

After the merge into `verify/milestone-6-handoff`, native replay of all
142 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 132 tests in 38 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13
of 13. The live PTY `verify_suspension` run (fullscreen Crossterm, 26x8)
and the Chromium verifier also passed after the merge, as did the Rust
1.88 check and the dependency profile check.

### Automatic hover tooltips in ABI 1.84

This is local native evidence. Installed-suite totals are recorded at
release.

Any node can carry an optional `tooltip` (a literal string or styled
spans, or `Node::with_tooltip` in Rust), and the `tooltip` update property
replaces or clears it. An uncaptured pointer move takes content from the
hovered component or its nearest ancestor with one. After a dwell on the
session clock (500 ms by default) the surface appears one row below the
pointer, or above it at the bottom edge, clamped to the active screen or
modal bounds and word-wrapped within `max_width` (40 cells by default).
The surface is input-transparent. Leaving the content's path, capture,
terminal blur, disabled mouse reports, screen transitions, remounts and
cleared content remove it. `tooltip_options` and `tooltip` configure and
inspect it.

Verification on commit `802b3ee` (`m6/tooltips`, based on
`verify/milestone-6-handoff`):

- `cargo fmt --all --check` is clean.
- `cargo test --workspace --all-targets --locked`: 119 tests passed, 0
  failed. This includes 8 new tests in
  [`crates/termite/tests/tooltips.rs`](../../../../crates/termite/tests/tooltips.rs):
  rejected width cap below three cells, hover without mouse reports,
  closed-session calls, remount cancellation, hidden-owner clearing,
  zero-delay reveal at the minimum width, Rust content replace and clear,
  and lone `Tooltip` selector styling.
- Two new replay fixtures are registered in `tests/verify_workspace.py`:
  [`tests/fixtures/tooltip-lifecycle.ndjson`](../../../../tests/fixtures/tooltip-lifecycle.ndjson)
  (129 lines) and
  [`tests/fixtures/tooltip-placement.ndjson`](../../../../tests/fixtures/tooltip-placement.ndjson)
  (64 lines). They cover dwell, queued-owner replacement, ancestor
  fallback, live content change, narrow and edge placement, pointer
  transparency and teardown. Native replay of all 141 registered fixtures
  passed with 0 failures.
- Live checks: `verify_live_tooltip` (fullscreen Crossterm, 26x8, inside
  `verify_suspension`) passed natively. A real SGR pointer report shows
  "Live hint" at bounds `{x:1,y:1,width:11,height:1}`, `inspect_cell`
  confirms the paint and that hits still reach the underlying owner, and a
  terminal blur clears it. The Chromium `verify_browser.cjs` run with
  `--chromium-single-process` reported "automatic tooltip dwell, styled
  paint, pointer transparency, resize and exit verified".
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13 passed, 0 failed.
- `tests/verify_dependency_profiles.py` passed (alloc-only renderer: 11
  packages; workspace with all features: 142 packages; Ratatui absent).

The branch left the ABI number unchanged and marked the new fields "ABI
1.NEXT". The merge assigned ABI 1.84.

After the merge into `verify/milestone-6-handoff`, native replay of all
144 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 140 tests with 0 failures, `cargo fmt --all -- --check`
was clean, and `openspec validate --all --strict` passed 13 of 13. The
live PTY `verify_suspension` run (fullscreen Crossterm, 26x8), the
Chromium verifier (including managed notifications and automatic
tooltips) and the dependency profile check also passed after the merge.

### Application output subscriptions in ABI 1.85

This is local native evidence. Installed-suite totals are recorded at
release.

The new shared replay
[`tests/fixtures/output-subscriptions.ndjson`](../../../../tests/fixtures/output-subscriptions.ndjson)
has 39 steps. Its expectations were checked by hand against native
replies. It covers:

- a rejected write before anyone subscribes;
- one component subscribed to both streams, a second to stderr only, and
  a log subscribed to stderr;
- three separate stdout writes, like print boundaries;
- a stderr write delivered first to the both-stream subscriber and then to
  the stderr subscriber, in registration order, with raw control text in
  the event and inert text in the log;
- filter replacement that keeps the owner's position;
- unsubscribe returning true, then false on a repeat call;
- no delivery to the remounted generation;
- the direct route and a subscriber both active, with the route kept after
  unsubscribe.

It is registered in `tests/verify_workspace.py` and passed natively.
Native replay of all 142 registered fixtures passed.
[`crates/termite/tests/application_output.rs`](../../../../crates/termite/tests/application_output.rs)
adds 5 tests, and all 7 tests in that file pass. They cover:

- `io::Write` fan-out from another thread;
- UTF-8 boundaries and the 16 KiB split;
- `BrokenPipe` after the session closes;
- delivery waiting while the owner is on a saved screen, and stale
  generations being skipped;
- one queue slot per write across three destinations, including
  `WouldBlock` and recovery;
- rerouting that keeps subscriber deliveries;
- rejection of an unmounted key, empty streams, and log delivery to a
  non-log component.

The workspace has a new `verify_python_capture()` check. Run natively
against the built `libtermite_ffi`, it passed:

- `print("a","b")` gave 4 ordered records, and a stderr write reached both
  subscribers;
- a worker-thread print was queued and delivered;
- `fileno()` is unsupported, so descriptor writes stay with the host;
- a 9000-character "é" string split at the 16 KiB boundary;
- tee echoed to the replaced stream;
- an exception inside the scope still restored the streams;
- after session close, a write raised `BrokenPipeError`.

A local C++ program built against the C and C++ helpers and the dylib, and
delivered `OutputBuffer` flushes as events. The Lua helpers produce valid
JSON.

Gate results:

- `cargo fmt` applied.
- `cargo test --workspace --all-targets --locked` exited 0 (37 suites, 130
  tests, 0 failed).
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13 passed.
- `verify_dependency_profiles.py`: alloc-only and all-features profiles
  passed.

The branch left the ABI number unchanged and marked the new fields "ABI
1.NEXT". The merge assigned ABI 1.85.

After the merge into `verify/milestone-6-handoff`, native replay of all
145 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 145 tests in 39 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13 of
13.

### Clipboard export and terminal bell in ABI 1.86

This is local native evidence. Installed-suite totals are recorded at
release.

The new shared replay
[`tests/fixtures/clipboard-bell.ndjson`](../../../../tests/fixtures/clipboard-bell.ndjson)
has 28 steps and is registered in `tests/verify_workspace.py`. It checks
the default disabled export, the opt-in, that capabilities report
`clipboard_export` and `bell` as false on a headless session, and that a
disabled or headless copy keeps the exact Unicode value
`"Grüße 界\n\u0007"` locally. It also checks the headless bell result,
an empty copy leaving `""`, `set_clipboard` null, frames identical before
and after the effects, unchanged editor state, and Ctrl+V pasting the
copied text into a field. Native replay of all 142 registered fixtures
passed, 0 failed.

Native Rust tests in
[`crates/termite/tests/clipboard_bell.rs`](../../../../crates/termite/tests/clipboard_bell.rs)
(4 tests) cover headless reasons, empty copy, unchanged frame, focus and
editor state, closed-session rejection, that headless sessions cannot
suspend, document replies, and 5 rejected malformed requests. A unit test
checks the base64 encoder against the RFC 4648 vectors.
`cargo test --workspace --all-targets --locked` passed.

PTY: `verify_suspension` now runs `verify_terminal_effects` for every
viewport. It asserts the exact OSC 52 bytes (base64 of UTF-8 text
containing a newline and a BEL), exactly one OSC 52 per copy, one BEL per
bell, an empty payload for `""`, no output when export is disabled,
capability flags, and an unchanged snapshot. While suspended, it asserts
copy and bell report `suspended` with no bytes written and the local
value kept. After resume, the bell is emitted again. This passed natively
for Crossterm fullscreen 26x8, fixed 12x3 and inline 3 rows, and through
`--backends` for Termina, Termion and Termwiz fullscreen.

Chromium (Playwright, single-process): all existing checks passed, plus
`verifyClipboard`. It confirms that a non-gesture copy on connect reports
`Gesture` and leaves the page clipboard alone. A key press (F7) and a
button click each export the Unicode payload, read back exactly via
`navigator.clipboard.readText`. The bell reports `Unsupported`, and a
disabled copy stays local with the browser clipboard unchanged.

Gate results:

- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13 passed.
- `verify_dependency_profiles.py` passed (alloc-only renderer and the
  all-features workspace).

The branch left the ABI number unchanged and marked the new operations
"ABI 1.NEXT". The merge assigned ABI 1.86.

After the merge into `verify/milestone-6-handoff`, native replay of all
146 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 150 tests in 40 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13 of
13. The Crossterm fullscreen 26x8 PTY suspension check and the Chromium
single-process verifier, including `verifyClipboard` and the automatic
tooltip check merged earlier, also passed on the merged tree.

### Aligned reveal and scroll motion in ABI 1.87

This is local native evidence. Installed-suite totals are recorded at
release.

Two new shared replays are registered in `tests/verify_workspace.py`.

[`aligned-reveal`](../../../../tests/fixtures/aligned-reveal.ndjson) (44
checkpoints) reproduces the pinned Textual 8.2.8 probe geometry: a
six-row viewport with a two-row target at content row 10. Nearest
reveal stops at 6, center at 8 and start at 10, and centering from
offset 30 returns to 8. It also covers:

- an eight-row target that keeps its leading edge visible at 12
- horizontal nearest, center and start at x=10, 15 and 20
- a locked inner owner: ordinary centered reveal leaves both owners at
  0, forced reveal moves the inner owner to 4 (clamped) and the outer
  to 2

[`scroll-motion`](../../../../tests/fixtures/scroll-motion.ndjson) (109
checkpoints) covers:

- an ease-out 0→16 scroll: offset 7 at 100 ms, scrollbar thumb and
  painted rows at the sampled offset, pointer press and release hitting
  the row painted at the sampled offset (key 109), one completion and
  then null
- independent axes: a vertical replacement at (5,5) leaves horizontal
  motion running, giving (8,3) and then (10,0); only the replacement's
  action fires
- relative motion with speed timing (2, then 4)
- wheel interruption that discards the completion
- a resize that clamps the destination from 24 to 20 mid-flight
- reduced motion, both immediate and mid-flight
- a scrollbar track page that supersedes motion
- unmount discarding the completion
- an animated forced nested reveal moving both owners together (2/2,
  then 4/4) with one completion owned by the revealed component
- a locked axis completing at once without moving

Gate results:

- Native replay of all 146 registered fixtures passed.
- `cargo test --workspace --all-targets --locked` passed, including
  four new native tests in
  [`crates/termite/tests/scroll_regions.rs`](../../../../crates/termite/tests/scroll_regions.rs)
  (rejections of unknown targets and invalid speeds with no movement,
  document field rejections, clock sampling and completion without
  drawing, pause and resume across a pushed screen).
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13/13.
- `verify_dependency_profiles.py` passed (Ratatui-free, alloc-only
  renderer checked).
- The live PTY suspension check (26x8 crossterm) passed with the new
  scroll-motion block.
- The full Chromium suite passed with the new `verifyScrollMotion`.

The six installed consumer APIs were not run here. The two fixtures
reach them through the shared document ABI in the release suite.

The branch left the ABI number unchanged and marked the new fields
"ABI 1.NEXT". The merge assigned ABI 1.87.

After the merge into `verify/milestone-6-handoff`, native replay of all
148 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 154 tests in 40 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13 of
13. The Crossterm fullscreen 26x8 PTY suspension check, which now runs
the terminal effects and live scroll motion blocks together, and
`verify_dependency_profiles.py` also passed on the merged tree.

### Template placeholders in ABI 1.88

This is local native evidence. Installed-suite totals are recorded at
release.

Template placeholders follow the pinned Textual 8.2.8 probe
([masked input placeholders](catalog-evidence.md#masked-input-placeholders)).
With template `99-99;_`, value `12-` and placeholder `ab-cd`, the field
displays `12-cd`. A click on the last unfilled slot and Right both keep
the cursor at 3. Typing 8 gives value `12-8` and display `12-8d`.
Replacing the placeholder with `XY` repaints `12-8_` and keeps the value,
cursor and selection [3,4], the `template_incomplete` validation and the
undo/redo history. Ctrl+Z restores `12-`, and later edits complete the
field as valid.

The fixture
[`tests/fixtures/template-placeholders.ndjson`](../../../../tests/fixtures/template-placeholders.ndjson)
(91 steps) also covers these cases:

- A field without a placeholder keeps the default-colored blank marker.
- Wide placeholders `年月日時` in a 4-cell field scroll to [1,0] after
  `abc`, and pointer hits on the continuation of a wide placeholder
  resolve to the value end.
- An interior empty slot (`a c`) shows its wide placeholder, and clicks
  before, on and after it map to cursors 1, 2 and 3.
- A live replacement on the scrolled field shows `abc.`.

Branch evidence:

- Native replay of all 147 registered fixtures passed (147 passed, 0
  failed).
- `cargo test --workspace --all-targets --locked` ran 40 suites, 151
  passed, 0 failed. The new native test in
  [`crates/termite/tests/editor.rs`](../../../../crates/termite/tests/editor.rs)
  covers interior-slot styling, fallback for control and zero-width
  graphemes, and fallback when a placeholder would join a
  regional-indicator separator.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` is clean.
- `openspec validate --all --strict`: 13/13.
- `verify_dependency_profiles.py` passed (alloc-only checked 11
  packages).

The fixture replays through all six installed APIs in the release
suite. That suite was not run here.

The branch left the ABI number unchanged and marked the protocol entry
"ABI 1.NEXT". The merge assigned ABI 1.88.

After the merge into `verify/milestone-6-handoff`, native replay of all
149 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 155 tests in 40 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13 of
13.

### Template group commands in ABI 1.89

This is local native evidence. Installed-suite totals are recorded at
release.

At 085cc99, template fields move and clear editable groups. Native
replay passed 147 of 147 registered replays, about 7,361 checkpoints
across 146 fixture files. The new
[`input-template-groups`](../../../../tests/fixtures/input-template-groups.ndjson)
replay has 234 checkpoints, all expected values checked by hand. Its
field `12-34-56` matches the pinned Textual probe
([masked input group commands](catalog-evidence.md#masked-input-group-commands)):
Ctrl+Left goes 8→6→3→0 and Ctrl+Right goes back 0→3→6→8. Shift extends
the selection between the same boundaries. Ctrl+W at offset 6 and
Ctrl+Backspace or Alt+Backspace at offset 3 each store `12-  -56`, paint
`12-__-56`, report `template_incomplete`, and are restored by a single
undo. Ctrl+W inside a group clears back to the group start. A selection
is cleared instead of the group range. Ctrl+Delete leaves the field
unchanged.

The replay also covers these cases:

- Boundaries clamped on the partial value `12-3`.
- The adjacent separators `-/`.
- Byte offsets with the wide glyph `界`.
- A read-only field that moves but reports `read_only` on deletion.
- Global and component bindings that take precedence for Ctrl+W and
  Ctrl+Left.
- A field without a template that leaves the keys unclaimed.

Two native Rust tests in
[`crates/termite/tests/editor.rs`](../../../../crates/termite/tests/editor.rs)
cover the edge cases: a leading separator, clearing the only group to an
empty value, unclaimed Ctrl+Alt, Ctrl+Shift+W and Ctrl+Delete
combinations, and read-only handling.

Branch evidence:

- `cargo fmt` was clean.
- `cargo test --workspace --all-targets --locked` ran 40 suites, 152
  tests.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13/13.
- `verify_dependency_profiles.py` passed.
- Clippy reported no new warnings in the touched files.

Replay through the six installed APIs was not run here. It is left to
the release suite.

The branch adds no scene field or capability and marked the protocol
entry "ABI 1.NEXT". The merge assigned ABI 1.89.

After the merge into `verify/milestone-6-handoff`, native replay of all
150 registered fixtures passed, `cargo test --workspace --all-targets
--locked` passed 157 tests in 40 suites with 0 failures, `cargo fmt --all
-- --check` was clean, and `openspec validate --all --strict` passed 13 of
13.

### Field completion providers in ABI 1.90

This is local native evidence. Installed-suite totals are recorded at
release.

At 01ebcfc, a text field can name a host completion provider with
`completion: {"provider": n}`, optionally with `case_sensitive` and a
`cache` of up to 256 values. `begin_field_completion` issues one ticket
per value revision, and `finish_field_completion` accepts only the
current ticket. A matching result paints its remaining suffix after the
value, and Right at the end of the value accepts it as one undoable
edit. The design is in
[field completion providers](design.md#proposed-field-completion-providers),
and the pinned Textual behavior is in
[field completion evidence](catalog-evidence.md#field-completion-providers).

The shared replays are
[`field-completion`](../../../../tests/fixtures/field-completion.ndjson)
(94 lines) and
[`field-completion-lifecycle`](../../../../tests/fixtures/field-completion-lifecycle.ndjson)
(33 lines). Ten native Rust tests in
[`crates/termite/tests/field_completion.rs`](../../../../crates/termite/tests/field_completion.rs)
cover rejected configurations, stale tickets after provider removal or
an editor mode change, oversized results, cache eviction, full Unicode
case folding, read-only fields and selections, and single-undo
acceptance after rapid edits.

Branch evidence, as reported by the branch: only these checks ran:
`cargo fmt --all -- --check` passes after `cargo fmt --all`, and the
diff was reviewed by hand (2 files, +79/-19). None of the following ran
on the branch because free disk was 2.6 GB, under the 3 GB stop rule:
compile, workspace tests, `cargo test -p termite-tui --test
field_completion`, native replay of the field completion fixtures, the
Rust 1.88 all-features check, openspec strict, the PTY run, and the
Chromium run. The branch code had not been compiled or tested before
the merge.

The branch marked the protocol entry "ABI 1.NEXT". The merge assigned
ABI 1.90. The branch adds the `unicase` dependency to `termite-tui`.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 168 tests in
  41 suites with 0 failures, including the 10 tests in
  `field_completion.rs`.
- Native replay of all 152 registered fixtures passed, including both
  field completion replays.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check -p termite-tui --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed.
- `openspec validate --all --strict` passed 13 of 13.

The PTY and Chromium runs and replay through the six installed APIs
were not run here. They are left to the release suite.

### Terminal color policies in ABI 1.91

This is local native evidence. Installed-suite totals are recorded at
release.

Terminal color policies were rechecked on commit `87cbd1b`
(`m6/color-policy`, based on `e994862`, which contains `f741f1d`). All
of the following passed:

- `cargo fmt --all --check` is clean.
- `cargo test --workspace --all-targets --locked`: 36 test binaries,
  114 passed, 0 failed. This includes
  [`color_policy.rs`](../../../../crates/termite/tests/color_policy.rs)
  (3 tests covering rejected configurations and environment sampling).
- Native replay of every registered fixture through `dashboard_replay`:
  139 of 139 pass.
  [`color-policy.ndjson`](../../../../tests/fixtures/color-policy.ndjson)
  matches all 59 replies. It covers policy changes,
  `color_policy_state`, depth fallbacks, the `:ansi` and `:nocolor`
  selectors, both snapshot formats (`snapshot_attributed` bytes, plus
  `snapshot_svg` span and fill checks in grayscale and in RGB with the
  palette override), and malformed requests.
- Live PTY check ([`verify_transport.py`](../../../../tests/verify_transport.py),
  `verify_suspension`, fullscreen Crossterm block, 26x8,
  `TERM=xterm-256color`) passes natively. It includes
  `verify_color_policy_environment` with explicit and sampled
  `NO_COLOR`.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` succeeds.
- `verify_dependency_profiles.py` passes: alloc-only renderer 11
  packages, all-features workspace 142 packages, no ratatui.
- `openspec validate --all --strict`: 13 of 13 pass.

The SVG profile is checked through the replay's `svg_fills` assertions.
It runs through all six installed APIs in the release suite.

The branch marked the protocol entry "ABI 1.NEXT". The merge assigned
ABI 1.91. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 171 tests in
  42 suites with 0 failures.
- Native replay of all 152 registered fixtures passed, including all
  59 color policy replies.
- The live PTY check (`verify_suspension`, fullscreen Crossterm, 26x8)
  passed natively, including the color policy block.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed: alloc-only renderer 11
  packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

The Chromium run and replay through the six installed APIs were not run
here. They are left to the release suite.

### Inline header and footer styles in ABI 1.92

This is local native evidence. Installed-suite totals are recorded at
release.

Inline header and footer styles were checked again on commit `bfbadd6`
(`m6/inline-chrome`, based on `verify/milestone-6-handoff`). Results:

- `cargo fmt --all --check`: clean.
- `cargo test --workspace --all-targets --locked`: 154 tests passed and
  0 failed across 41 suites. This includes the 4 tests in
  [`inline_chrome.rs`](../../../../crates/termite/tests/inline_chrome.rs):
  styled header with literal titles, padded footer runs matching targets
  and scrolling, scene footer styles matching the Rust builder, and
  malformed styles rejected.
- Native replay of all 147 registered fixtures: 147 passed. The new
  [`inline-header-styles.ndjson`](../../../../tests/fixtures/inline-header-styles.ndjson)
  matched all 46 replies and
  [`inline-footer-styles.ndjson`](../../../../tests/fixtures/inline-footer-styles.ndjson)
  matched all 92.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: clean.
- `openspec validate --all --strict`: 13 of 13 items passed.
- `verify_dependency_profiles.py`: the alloc-only renderer checked 11
  packages and the full workspace checked 142.

This unit requires no live profiles.

The branch marked the protocol entries "ABI 1.NEXT". The merge assigned
ABI 1.92. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 175 tests in
  43 suites with 0 failures.
- Native replay of all 154 registered fixtures passed, including all 46
  inline header and 92 inline footer replies.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed: alloc-only renderer 11
  packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

Replay through the six installed APIs was not run here. It is left to
the release suite.

### Standalone radio buttons and radio sets in ABI 1.93

This is local native evidence. Installed-suite totals are recorded at
release.

Standalone radio buttons and radio sets were checked again on commit
`c1563a4` (`m6/radio-modes`, worktree detached and clean). Results:

- `cargo fmt --all --check`: clean.
- `cargo test --workspace --all-targets --locked`: 159 tests passed and
  0 failed across 41 suites. This includes the 4 tests in
  [`radio_modes.rs`](../../../../crates/termite/tests/radio_modes.rs). They
  cover rejections (unknown item, legacy radio, other control) and edge
  cases (stale generation, disabled member).
- Native replay of all 149 registered fixtures: 149 passed, 0 failed.
  The new [`radio-modes.ndjson`](../../../../tests/fixtures/radio-modes.ndjson)
  matched all 175 of its replies. It covers standalone toggles, set
  cursor and commit, repeated commit, pointer, programmatic
  `set_radio_value`, keyed replacement and the legacy contract.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: clean.
- `openspec validate --all --strict`: 13 of 13 items passed.
- `verify_dependency_profiles.py` passed.

The fixture is registered in `tests/verify_workspace.py`, so the release
suite replays it through all six installed APIs. This unit requires no
live profiles.

The branch marked the protocol entry "ABI 1.NEXT" and did not touch
`termite_abi_version`. The merge assigned ABI 1.93. It adds no
capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 179 tests in
  45 suites with 0 failures.
- Native replay of all 155 registered fixtures passed, including all 175
  radio-modes replies.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed: browser runtime 73 packages,
  alloc-only renderer 11 packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

Replay through the six installed APIs was not run here. It is left to
the release suite.

### Oriented rules and formatted Digits in ABI 1.94

This is local native evidence. Installed-suite totals are recorded at
release.

Oriented rules and formatted Digits were checked on commit `27fd5bd`
(`m6/rules-digits`, rebased onto `verify/milestone-6-handoff` at
`e89d7e1`).

The scene gains a `rule` node with an orientation (horizontal or
vertical) and a stroke: ascii, dashed, double, heavy, solid, thick or
blank. `hidden` and `none` are aliases for blank. The rule's margins
default through the stylesheet cascade. Digits gain a formatted text
mode next to the integer value. `set_digits` updates it under the same
key and keeps the component's identity. Rust adds `Node::rule`,
`Rule::horizontal`, `Rule::vertical` and `Node::formatted_digits`. The
fields are documented in
[`dashboard-protocol.md`](../../../../docs/dashboard-protocol.md).

Results:

- `cargo test --workspace --all-targets --locked --no-fail-fast` ran 185
  tests in 44 targets with 0 failures. This includes the 7 tests in
  [`rules_digits.rs`](../../../../crates/termite/tests/rules_digits.rs) for
  rejections, keyed updates, stroke weight and selection.
- Native replay of all 156 registered fixtures passed with no failures,
  including the new
  [`rule-orientation.ndjson`](../../../../tests/fixtures/rule-orientation.ndjson)
  and
  [`digits-formatted.ndjson`](../../../../tests/fixtures/digits-formatted.ndjson).
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` was clean. It was run again after the source
  was touched.
- `openspec validate --all --strict`: 13 of 13 items passed.
- `verify_dependency_profiles.py` passed: alloc-only renderer 11
  packages, all-features workspace 142 packages, no Ratatui.

This unit requires no live profiles.

The branch marked the protocol entries "ABI 1.NEXT". The merge assigned
ABI 1.94. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 189 tests in
  45 suites with 0 failures.
- Native replay of all 157 registered fixtures passed, including all 24
  rule-orientation and 37 digits-formatted replies.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed: browser runtime 73 packages,
  alloc-only renderer 11 packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

Replay through the six installed APIs was not run here. It is left to
the release suite.

### Header clock in ABI 1.95

This is local native evidence. Installed-suite totals are recorded at
release.

Header clock was verified on `m6/header-clock` at `dfe8daf` (base
check: `f741f1d` is an ancestor).

- **Replay:**
  [`header-clock.ndjson`](../../../../tests/fixtures/header-clock.ndjson)
  has 80 requests and is registered in
  [`verify_workspace.py`](../../../../tests/verify_workspace.py). Natively
  all 80 replies match. A native replay of every registered fixture
  passed (150 of 150).
- **Rust tests:**
  [`header_clock.rs`](../../../../crates/termite/tests/header_clock.rs)
  has 7 tests, all passing. They cover:
  - an absent clock keeps the old header snapshot
  - blank and visible slots give the same title bounds
  - runtime clock changes to the wrong target are rejected
  - malformed updates keep the previous clock and wall time
  - replacing the wall time keeps scheduler time
  - format rejections are reported
  - alloc-only callers can render a supplied time
- **Full test suite:** `cargo test --workspace --all-targets --locked`
  passed: 41 test binaries, 167 tests, 0 failures.
- **Other checks:**
  - `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
    --all-targets --locked` is clean.
  - `openspec validate --all --strict` passed 13 of 13.
  - `verify_dependency_profiles.py` passed (browser 73, alloc-only 11
    and all-features 142 packages checked).
  - The `thumbv7em-none-eabihf` alloc-only embedded build succeeds.
- **Live PTY (26x8 crossterm fullscreen, `verify_live_header_clock`):**
  this checks three things.
  - The `wall_time` reply matches host local time, UTC offset and zone
    name.
  - `inspect_cell` shows `HH:MM:SS` centred in columns 17-24, and the
    slot belongs to node 60.
  - A 1500 ms idle poll rewrites clock cells with no input.
- **Chromium:** passed. "Chromium verified the host-time header clock,
  heartbeat refresh without input, slot geometry and expansion".

The branch marked the protocol entry "ABI 1.NEXT". The merge assigned
ABI 1.95. It adds no capability bit. The merge combined the clock slot
with the header title and subtitle styles from ABI 1.92: a header can
carry both, and the styled title is painted in the columns left of the
clock slot.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 199 tests in
  46 suites with 0 failures.
- Native replay of all 158 registered fixtures passed, including all 80
  header-clock replies.
- `verify_dependency_profiles.py` passed: browser runtime 73 packages,
  alloc-only renderer 11 packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

Replay through the six installed APIs was not run here. It is left to
the release suite.

### Bulk tree sibling expansion in ABI 1.96

This is local native evidence. Installed-suite totals are recorded at
release.

Bulk tree sibling expansion was verified on `m6/bulk-tree-expansion`
at `88e3ec5`.

- **Replay:**
  [`tree-sibling-expansion.ndjson`](../../../../tests/fixtures/tree-sibling-expansion.ndjson)
  has 100 requests and is registered in
  [`verify_workspace.py`](../../../../tests/verify_workspace.py). Natively
  all 100 replies match. It covers:
  - Shift+Space on three collapsed siblings gives directory tickets 1
    and 2 plus a `tree_expanded` for a branch
  - results arriving out of order (the error first, then entries),
    with a duplicate finish rejected
  - a leaf cursor collapses all three expanded siblings, keeps the
    cursor and stays revealed
  - after a resize to 3 rows, re-expansion reuses loaded children,
    retries the failed directory with ticket 3 and reveals the cursor
    at the bottom
  - in a mixed expanded state only the expanded siblings collapse
  - a sibling group with no branches leaves the key unhandled
  - collapsed pending directories expand again without new tickets
  - stale tickets are rejected after removal (ticket 6) and after a
    path change (ticket 5), while the compatible ticket 4 is accepted
  - the counter continues at ticket 7
- **Rust tests:** [`tree.rs`](../../../../crates/termite/tests/tree.rs)
  gains 2 tests, both passing. They cover a duplicate-key directory
  result being rejected with the request left pending, Ctrl+Shift+Space
  left unhandled, collapse order, and an empty tree.
- **Upstream:** the behavior was checked against the pinned Textual
  8.2.8 source (`_tree.py` `action_toggle_expand_all`, where the
  siblings include the node itself).
- **Branch gate at `88e3ec5`:**
  - `cargo fmt` was clean.
  - `cargo test --workspace --all-targets --locked` passed 181 tests in
    44 suites with 0 failures.
  - Native replay of all 156 registered fixtures passed.
  - `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
    --all-targets --locked` is clean.
  - `verify_dependency_profiles.py` passed (alloc-only 11 and
    all-features 142 packages checked).
  - `openspec validate --all --strict` passed 13 of 13.

This unit requires no live profiles.

The branch reported no protocol change but marked the new
`dashboard-protocol.md` entry "ABI 1.NEXT". The merge assigned ABI
1.96. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 201 tests in
  46 suites with 0 failures.
- Native replay of all 159 registered fixtures passed, including all
  100 tree-sibling-expansion replies.
- `openspec validate --all --strict` passed 13 of 13.

The fixture has not yet been replayed through the five installed
non-Rust APIs. That happens in the release suite.

### Animated tab track and active-tab reveal in ABI 1.97

This is local native evidence. Installed-suite totals are recorded at
release.

- **Candidate:** verified natively against `de7da01`. The five non-Rust
  APIs were not run locally, so their pass in the release suite is
  still pending.
- **Replay:** the new
  [`tab-track.ndjson`](../../../../tests/fixtures/tab-track.ndjson) has 93
  steps and is registered in `tests/verify_workspace.py`, so it runs
  through all six installed APIs in the release suite. It covers:
  - default and custom track settings
  - keyboard selection (Right, Left, Home, End)
  - pointer selection on the label row and the track row, and no
    selection on divider columns
  - pointer hints
  - a wide-label strip wider than the viewport with the active tab
    centered, and a cut wide glyph hidden
  - a transition interrupted and retargeted
  - a resize showing the destination at once
  - reduced motion
  - a keyed replacement that reorders tabs and keeps the active key
  - centered content alignment with track clicks
  - short viewports of 2 and 1 rows that clip the child content, then
    the track
- **Rust tests:**
  [`tab_track.rs`](../../../../crates/termite/tests/tab_track.rs) adds 4
  tests: Rust builder animation on the controlled clock, programmatic
  selection with zero duration, rejection of a track outside tabs or
  over the duration cap plus malformed track JSON, and unchanged
  single-row strips without a track.
- **Branch gate:**
  - Native replay of all 156 registered fixtures passed.
  - `cargo test --workspace --all-targets --locked` passed 183 tests
    with 0 failures.
  - `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
    --all-targets --locked` passed, re-run after touching `panes.rs`.
  - `verify_dependency_profiles.py` passed. It builds the alloc-only
    renderer profile and keeps Ratatui out.
  - `openspec validate --all --strict` passed 13 of 13.
  - `cargo fmt` was clean. Clippy reports nothing in the changed files.
- **Live checks:** the PTY check at 26x8 with crossterm passed
  natively, and the full Chromium run of `tests/verify_browser.cjs`
  with `--chromium-single-process` passed, including the new
  `verifyTabTrack`.

The branch marked the new `dashboard-protocol.md` entry "ABI 1.NEXT".
The merge assigned ABI 1.97. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean after formatting the merged
  import list in `crates/termite/examples/browser.rs`.
- `cargo test --workspace --all-targets --locked` passed 205 tests in
  47 suites with 0 failures.
- Native replay of all 160 registered fixtures passed.
- `openspec validate --all --strict` passed 13 of 13.

The fixture has not yet been replayed through the five installed
non-Rust APIs. That happens in the release suite.

### Sparkline bucket summaries in ABI 1.98

This is local native evidence. Installed-suite totals are recorded at
release.

Termite adds an opt-in `presentation.summary` (`maximum`, `minimum`,
`mean`) that splits the full series into `min(width, samples)` buckets.
Bucket i of k covers floor(i*n/k)..floor((i+1)*n/k). The buckets are
recomputed when the allocated width changes.

The new replay fixture
[`sparkline-buckets.ndjson`](../../../../tests/fixtures/sparkline-buckets.ndjson)
(43 replies) covers:

- the pinned 12-sample series at three and four columns for all three
  reducers, next to the unchanged legacy and enhanced sample-window rows
  (`▁█▄` and `▁▂▂`);
- rebucketing a two-row right-to-left plot across resizes from 6 to 4
  to 3 columns;
- an exact fractional mean with explicit bounds (`▆▄`; truncating the
  mean would draw `▄`);
- missing and styled samples under all three reducers, with
  inspect_cell checks of bucket and absent styles, and clamping to the
  bounds;
- keyed switches between reducers and the individual-sample view, each
  with an empty lifecycle;
- an empty series, a singleton, a viewport wider than the data, and a
  constant series.

Branch gate results:

- `cargo test --workspace --all-targets --locked`: 46 test binaries,
  205 passed, 0 failed. This includes four new tests in
  [`visuals.rs`](../../../../crates/termite/tests/visuals.rs): bucket
  ranges up to `usize::MAX`, rebucketing through the Rust API on resize,
  fractional and extreme `i64` means, and rejected reducers or inverted
  bounds leaving the mounted plot intact.
- Native replay: all 160 registered fixtures pass.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passes.
- `openspec validate --all --strict`: 13 items passed.
- `verify_dependency_profiles.py` passes (no Ratatui).
- The `termite-render` build for `thumbv7em-none-eabihf` passes.
- `cargo fmt --check` is clean.

The branch marked the new `dashboard-protocol.md` entry "ABI 1.NEXT".
The merge assigned ABI 1.98. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 209 tests in
  47 suites with 0 failures.
- Native replay of all 161 registered fixtures passed.
- `openspec validate --all --strict` passed 13 of 13.

The fixture replays through all six installed APIs in the release
suite. That suite was not run in this step.

### Chart axes, legends and datasets in ABI 1.99

This is local native evidence. Installed-suite totals are recorded at
release.

The opt-in chart presentation (ABI 1.99) was checked natively on commit
b973401.

- **Replays:** all 161 registered fixtures passed against the native
  dashboard_replay, including 4 new ones:
  [`chart-presentation`](../../../../tests/fixtures/chart-presentation.ndjson)
  (28 replies),
  [`chart-presentation-ticks`](../../../../tests/fixtures/chart-presentation-ticks.ndjson)
  (10),
  [`chart-presentation-legend`](../../../../tests/fixtures/chart-presentation-legend.ndjson)
  (33) and
  [`chart-presentation-geometry`](../../../../tests/fixtures/chart-presentation-geometry.ndjson)
  (13). The existing chart-and-gauge (33) and subcell-markers (40)
  replies are unchanged. The new fixtures cover:
  - wide, styled and italic Y ticks, plus all three alignments for X and
    Y, including endpoint clamping, a single tick and empty tick lists;
  - named, unnamed and empty-named datasets, all eight legend positions
    with title clearance, independent width and height suppression,
    fraction limits under resize, and the default quarter limits;
  - an explicit hide and toggle with identical plot cells;
  - fractional geometry, line versus area with the same points, a
    nonzero area baseline (0.5) and a bar baseline;
  - a clipped crossing from ±1e300, overlapping incompatible markers
    with an inherited background, and cell and style checks at 32x12,
    20x7, 12x4, 6x2 and 3x1;
  - a legacy chart to presentation to legacy round trip at one key,
    which kept the same mount and gave identical legacy cells.
- **Native Rust tests:** 8 tests in
  [`chart_presentation.rs`](../../../../crates/termite/tests/chart_presentation.rs)
  passed. They check:
  - 15 rejected document configurations, each leaving the previous
    scene;
  - NaN and infinite points, bounds, baselines and legend fractions
    rejected through the Rust API;
  - the Rust builders against the shared scene;
  - extreme-sample direction;
  - legend visibility at all 8 positions;
  - absent versus empty names;
  - the dataset style over name spans;
  - wide tick widths and suppression.
- **Live PTY:** the Crossterm fullscreen 26x8 check passed. It covers a
  bordered presentation and the legend hiding, asserted with
  inspect_cell.
- **Chromium:** the full verify_browser.cjs run passed, including the
  new chart presentation check. It covers ticks, the wide tick, dataset
  colors, toggling the legend with a button, and resizing from 26 to 16
  columns.
- **Gates:** `cargo test --workspace --all-targets --locked` and the
  Rust 1.88 all-features check passed. `openspec validate --all
  --strict` passed 13 of 13 items. verify_dependency_profiles passed,
  with the alloc-only renderer and the all-features workspace both
  checked.

The branch marked the new `dashboard-protocol.md` entry "ABI 1.NEXT".
The merge assigned ABI 1.99. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 217 tests in
  48 suites with 0 failures.
- Native replay of all 165 registered fixtures passed.
- `openspec validate --all --strict` passed 13 of 13.
- The browser example built with the `browser` feature. The merge kept
  both the tab track and the chart presentation Chromium checks. The
  Chromium suite was not rerun in this step.

The fixtures replay through all six installed APIs in the release
suite. That suite was not run in this step.

### Named document features in ABI 1.100

This is local native evidence. Installed-suite totals are recorded at
release.

At 87d32b6 on `m6/named-features`, based on `verify/milestone-6-handoff`
(f741f1d is an ancestor), the new `feature_capabilities` document
operation returns the sorted catalog: the 63 legacy mask names plus
`radio_modes`, the first feature with no mask bit (ABI 1.93).

- **Replays:** the
  [`feature-capabilities`](../../../../tests/fixtures/feature-capabilities.ndjson)
  replay (7 replies) asserts the exact list before and after mounting a
  `radio_mode` "set" choice, plus that choice's widget_state and drawn
  cells. Native replay of all 162 registered fixtures passed (162 of
  162).
- **Native Rust tests:** `cargo test --workspace --all-targets --locked`
  passed: 48 suites, 215 tests, 0 failures. Five new tests in
  [`feature_capabilities.rs`](../../../../crates/termite/tests/feature_capabilities.rs)
  cover:
  - sorting, uniqueness and lowercase names;
  - legacy names and bit values matching
    [`termite.h`](../../../../crates/termite-ffi/include/termite.h)
    one-for-one, with a mask of (1<<63)-1;
  - named features having no legacy bit;
  - the same catalog across separate, mounted and closed sessions;
  - rejection without frame changes for extra fields and for an unknown
    operation, which is how an older library answers.
- **FFI test:** one test checks the two-pass `termite_runtime` reply
  bytes against the Rust catalog and `termite_capabilities`.
- **Gates:** `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
  --all-features --all-targets --locked` passed after forcing
  termite-render, termite-tui and termite-tui-ffi to recheck. `openspec
  validate --all --strict` passed 13 of 13 items. verify_dependency_profiles
  passed (browser 73, alloc-only 11, all-features 142 packages).

The branch marked the `dashboard-protocol.md` entries "ABI 1.NEXT". The
merge assigned ABI 1.100. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 223 tests in
  49 suites with 0 failures.
- Native replay of all 166 registered fixtures passed.
- `openspec validate --all --strict` passed 13 of 13.

### Progress bar gradient and status in ABI 1.101

This is local native evidence. Installed-suite totals are recorded at
release.

At 002996a on `m6/progress-presentation`, the new
[`progress-presentation`](../../../../tests/fixtures/progress-presentation.ndjson)
replay fixture (35 steps) is registered in `tests/verify_workspace.py`,
so the release suite replays it through all six installed APIs. Locally
I replayed it only through the native Rust binary. It covers:

- the upstream probe case: 4.5 of 8 on a ten-cell track with a
  red-to-blue gradient. It renders `━━━━━╸━━━━  56% --:--:--`, with six
  distinct gradient colors that override a green bar style, and the
  track color on unfilled cells.
- a percentage-only bar (`  25%`), an ETA-only bar, a missing total
  (indeterminate track at phase 5 and `--%`) and a zero total (`100%`).
- three positioned gradient stops, and a resize from 24 to 20 columns
  that recomputes the fill.
- indexed color depth quantizing the gradient cells, and an SVG snapshot
  with exact fill colors.
- a controlled-clock ETA: 00:00:09, then 00:00:07 after 2.5 s of
  extrapolation; reset on a total change and when the key is remounted;
  00:01:03 capped at 00:00:33 after 30 s; 00:00:00 at completion; reset
  when the total is removed or restored.

All 160 registered fixtures passed the native replay on the branch. The
8 new Rust tests in
[`progress_bar.rs`](../../../../crates/termite/tests/progress_bar.rs)
assert:

- the builders' output, including colors and the dim track attribute
- that the legacy `progress` snapshot is unchanged
- unknown, zero and clamped totals
- every ETA format (`HH:MM:SS`, `100h`, `+999999h`)
- the ETA reset rules
- rejection of NaN, negative or infinite values and of bad gradients
  (one stop, wrong endpoints, unordered, default color)
- that 9 malformed documents leave the previous scene in place
- that narrow widths reserve the status slots before the track

Branch gate results:

- `cargo fmt` is clean.
- `cargo test --workspace --all-targets --locked`: 47 suites, 209
  passed, 0 failed.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` is clean.
- `openspec validate --all --strict`: 13 of 13 passed.
- `verify_dependency_profiles.py` passes (alloc-only checked 11
  packages, all features 142).
- The live PTY check in `tests/verify_transport.py` and the Chromium
  check in `tests/verify_browser.cjs` passed natively.

The Textual 8.2.8 probe used for comparison is the existing one recorded
in [catalog evidence](catalog-evidence.md). I also read the pinned
`eta.py`, `_progress_bar.py` and `bar.py` from the existing scratchpad
venv.

The branch marked the `dashboard-protocol.md` entry "ABI 1.NEXT". The
merge assigned ABI 1.101. It adds no capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean after reformatting the merged
  import list in `crates/termite/examples/browser.rs`.
- `cargo test --workspace --all-targets --locked` passed 231 tests in
  50 suites with 0 failures.
- Native replay of all 167 registered fixtures passed.
- `openspec validate --all --strict` passed 13 of 13.
- The browser example checked with the `browser` feature. The Chromium
  and PTY suites were not rerun in this step.

### Show, hide, resize and pointer capture notifications in ABI 1.102

This is local native evidence. Installed-suite totals are recorded at
release.

The shared replay
[`component-notifications.ndjson`](../../../../tests/fixtures/component-notifications.ndjson)
(84 steps, registered in `tests/verify_workspace.py`) reproduces the
pinned Textual probe. A label with `width: 50%` reports show and a 20x3
resize at 40 columns, then 15x3 after a resize to 30 columns.
`display: none` and `visibility: hidden` each produce hide, and
restoring them produces show with no extra resize. A scroll region
reports its viewport size and its scrollable `virtual_size`.
Programmatic capture moved from key 2 to key 4 and then cleared reports
capture, release, capture, release. A real editor drag reports capture
on press and release on button-up. Terminal blur releases an
application capture. A pushed screen leaves the base screen's
components unreported. Unsubscribing stops further reports, and
subscribing again reports show and resize again. Unmounting discards a
queued resize, and the remount at a new generation is unsubscribed.
Expectations come from replies checked by hand.

On the branch, native replay passed for all 166 registered fixtures,
including the new one.
[`component_notifications.rs`](../../../../crates/termite/tests/component_notifications.rs)
adds 7 tests. They cover ordering through the Rust API, coalescing
between frames versus capture reported at each change, release before
hide when a captured component is hidden, rejected unknown keys and
malformed or extra fields, requests on a closed session, cleanup on
unmount and remount, the 256-entry queue limit, and the JSON shape. A
live Crossterm PTY check and a Chromium check were added. The branch
gates passed: `cargo fmt --all`, `cargo test --workspace --all-targets
--locked`, `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
--all-features --all-targets --locked`, `openspec validate --all
--strict` (13/13) and `verify_dependency_profiles.py`. Clippy added no
warnings in the changed code.

The branch marked the protocol entry "ABI 1.NEXT" and did not touch
`termite_abi_version`. The merge assigned ABI 1.102. It adds no
capability bit.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 238 tests in
  51 suites with 0 failures.
- Native replay of all 168 registered fixtures passed, including all 84
  component-notifications replies.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed: browser runtime 73 packages,
  alloc-only renderer 11 packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

Replay through the six installed APIs was not run here. It is left to
the release suite.

### Identified bindings remapped through atomic keymaps in ABI 1.103

This is local native evidence. Installed-suite totals are recorded at
release.

Keymaps were added in ABI 1.103. The pinned probe for Textual 8.2.8
(`set_keymap` moves binding `ring` from F1 to F2) was checked against the
pinned `BindingsMap.apply_keymap` and `App.set_keymap`/`update_keymap`
source in the existing textual-venv.

- Replay: [`keymaps.ndjson`](../../../../tests/fixtures/keymaps.ndjson) has
  72 requests and is registered in `tests/verify_workspace.py`. It covers:
  - F1 dispatching before the keymap and only F2 dispatching after
    `set_keymap` moves `ring` to F2.
  - `update_keymap` merging a component-scope entry (k to e).
  - A replacing keymap that drops the merged entry and gives `ring` two
    chords (q and F3). Quit is reported as shadowed and q dispatches Ring.
  - An atomic swap of two identified chords (`ring` to x, `close` to F1).
  - The component binding leaving the hints when focus moves away.
  - An entry applying to a binding registered later (F4 to F5).
  - An empty keymap restoring every declared chord.
  - Key hints and footer cells checked at five points.
- Native replay on the branch: all 168 registered fixtures passed through
  the Rust consumer.
- Native tests:
  [`keymaps.rs`](../../../../crates/termite/tests/keymaps.rs) has 5 tests.
  They cover the builders and the JSON shape; rejections (empty entry,
  duplicate chord, blank id in a keymap or `bind_key`, unknown field,
  closed session) with the previous keymap kept; precedence across owners
  while focus moves; same-owner shadowing with earliest-registration ties;
  and the keymap surviving unmount and applying when the binding is
  registered again.
- `cargo test --workspace --all-targets --locked` on the branch: 51
  suites, 236 tests passed, 0 failed.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `openspec validate --all --strict`: 13 of 13 passed.
- `tests/verify_dependency_profiles.py` passed: browser 73, alloc-only 11
  and all-features 142 packages.
- Clippy found nothing new in the files this change touched.
- PTY check `verify_live_keymaps` passed natively.
- Chromium check `verifyKeymaps` passed along with the rest of
  `tests/verify_browser.cjs`.

The branch marked the protocol entry "ABI 1.NEXT" and did not touch
`termite_abi_version`. The merge assigned ABI 1.103. It adds no
capability bit. The only conflict was in `design.md`, where both the
component notification and keymap notes were kept.

After the merge into `verify/milestone-6-handoff`, these checks ran
locally:

- `cargo fmt --all -- --check` was clean.
- `cargo test --workspace --all-targets --locked` passed 243 tests in
  52 suites with 0 failures.
- Native replay of all 169 registered fixtures passed, including all 72
  keymaps replies.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed.
- `verify_dependency_profiles.py` passed: browser runtime 73 packages,
  alloc-only renderer 11 packages, all-features workspace 142 packages.
- `openspec validate --all --strict` passed 13 of 13.

Replay through the six installed APIs was not run here. It is left to
the release suite.

### Deferred (Lazy) and staged (Reveal) subtree mounting in ABI 1.104

This is local native evidence. Installed-suite totals are recorded at
release.

Deferred and staged mounting was added in ABI 1.104. Every check below
ran natively on the native Rust consumer only. The release suite has not
yet been run on the other five installed APIs.

- **Replay fixture:** [`deferred-mount.ndjson`](../../../../tests/fixtures/deferred-mount.ndjson)
  has 34 replies, each checked by hand, and is registered in
  `tests/verify_workspace.py`. It shows:
  - A submit that mounts only keys 1, 2, 4 and 5, with 3, 6, 7 and 8
    pending.
  - Empty `button` and `#lazy` queries before the mount.
  - Tab finding no target, and a click on row 1 landing on the following
    label (key 4) rather than the pending button.
  - The deferred button and the first staged child mounting after that
    first frame.
  - Staged children 7 and 8 mounting at 20 ms and on the next step, never
    before.
  - A resubmit with an empty lifecycle.
  - A second scene whose first frame shows only Head and Foot, then a
    nested deferred label (key 24) that waits for its own frame, then a
    50 ms stage boundary checked at 49 and 50 ms.
- **All registered fixtures:** 168 of 168 passed on the native replay
  binary on the branch. After the merge, 170 of 170 pass.
- **Native Rust tests:** 5 new tests in
  [`deferred_mount.rs`](../../../../crates/termite/tests/deferred_mount.rs),
  covering:
  - Rejected placements: a deferred root, a deferred child outside a row
    or column, a stage on a leaf, a zero interval, `stage_interval_ms`
    without `staged`, and a duplicate key inside a pending subtree.
  - Focus, update, timer and capture calls on a pending key are refused,
    and a clock step alone mounts nothing.
  - One child per step even after a 5 s jump, and stage timing kept across
    a resubmit.
  - Pending nodes are dropped when their parent is removed.
  - A screen suspended before it painted keeps its pending node until it
    is shown again.
- **Workspace tests:** `cargo test --workspace --all-targets --locked`
  passed on the branch (236 tests, 0 failed). After the merge it passes
  with 248 tests and 0 failed.
- **Other checks:** `RUSTUP_TOOLCHAIN=1.88.0 cargo check` is clean.
  `openspec validate --all --strict` passes 13 of 13.
  `verify_dependency_profiles.py` passes. The embedded example builds for
  `thumbv7em-none-eabihf`.
- **PTY (crossterm fullscreen, 26x8):** passed 3 runs on the branch and
  once after the merge. The first live frame leaves out "Later" and the
  staged labels. The next frame writes "Later" and "s1". On the realtime
  clock, s2 mounts on the next refresh after the 50 ms interval.
- **Chromium:** the full `verify_browser.cjs` suite passed on the branch,
  including the new check. The first frame shows only "Ready" and "Tail".
  The deferred button and s1 appear in the same later frame. s2 and s3
  each appear in later separate frames at a 300 ms interval. A click on
  the mounted button dispatches Action(61).

### Opt-in fuzzy command ranking with match offsets in ABI 1.105

This is local native evidence. Installed-suite totals are recorded at
release.

Fuzzy command ranking was added in ABI 1.105. It was verified natively
on macOS. The release suite has not yet been run on the installed APIs.
The branch marked the protocol entries "ABI 1.NEXT". The merge assigned
ABI 1.105.

- **Replay fixture:** [`command-fuzzy.ndjson`](../../../../tests/fixtures/command-fuzzy.ndjson)
  has 35 replies, each checked by hand, and is registered in
  `tests/verify_workspace.py`. It covers:
  - The probe case `qt`: Quit [0,3], then Toggle quiet mode [7,11], then
    Quick start [0,7]. Theme is left out even though its description
    contains "Quit", because only labels are matched.
  - Out-of-order exclusion: `tq` matches only Toggle quiet mode.
  - Ranking across providers, with equal scores kept in provider order:
    `  sc ` gives Close screen, Screenshot, Scroll, then Save changes.
  - A later provider outranking an earlier one: `o r` gives Open report
    before Close report.
  - Case folding: `TH`.
  - A blank fuzzy query returning every entry in provider order with
    empty offsets.
  - The default and explicit `terms` modes behaving as before (`qt`
    matches nothing; `quit` matches the description and the label, with
    no offsets).
  - A stale ticket, invoking a fuzzy match, and the query being used up
    after invoking.
- **Expected values:** every expected value was checked by hand against
  the Textual 8.2.8 `FuzzySearch.match` probe.
- **All registered fixtures:** 169 of 169 passed on the native replay
  binary on the branch. After the merge, 171 of 171 pass.
- **Native Rust tests:** 8 tests in
  [`command_fuzzy.rs`](../../../../crates/termite/tests/command_fuzzy.rs),
  covering:
  - Pinned scores and offsets (qt/Quit 3.75 [0,3]; exact match 12.0;
    substring 6.0).
  - Offsets counted in characters for `é`.
  - Bounded run time on a 400-repeat label.
  - Ranking and invoking.
  - Label-only matching and blank-query discovery.
  - Entry validation and stale tickets under fuzzy mode.
  - Replies with no `mode` or `offsets` for terms queries.
  - Rejection of unknown modes (`prefix`, `Fuzzy`, 1, null).
- **Matcher cross-check:** a one-off comparison against the pinned
  matcher on 7,824 random query/label pairs (1,724 of them matches)
  agreed on every score and offset.
- **Workspace tests:** `cargo test --workspace --all-targets --locked`
  passed on the branch (246 tests, 0 failed). After the merge it passes
  with 256 tests and 0 failed.
- **Other checks:** `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
  --all-features --all-targets --locked` is clean. `openspec validate
  --all --strict` passes 13 of 13. `verify_dependency_profiles.py`
  passes. Clippy reports nothing for the changed files.

### Maximize and restore a focused component in ABI 1.106

Local native evidence on macOS at commit 1606f3a (branch
m6/screen-maximize, based on verify/milestone-6-handoff). Installed-suite
totals for the other APIs are recorded at release. The branch marked the
protocol entries "ABI 1.NEXT". The merge assigned ABI 1.106.

- **Replay fixture:** [`screen-maximize-escape.ndjson`](../../../../tests/fixtures/screen-maximize-escape.ndjson)
  has 52 steps and is registered in `tests/verify_workspace.py`. It covers:
  - Escape firing a priority-1 global Escape binding (action 40) while
    nothing is maximized.
  - A direct maximize of an edited field, with
    `#form:maximized-view Editor:focus` and `Footer:maximized-view`
    backgrounds painted. Both backgrounds are asserted as reset after
    restore.
  - Shift+Escape not restoring.
  - Plain Escape restoring before the priority binding, with outcome
    `updated`. Focus, the edit and the full normal geometry come back.
  - `set_escape_to_restore false` on a container-maximized row, after
    which Escape goes back to the binding.
  - A new modal that starts with Escape restoring, maximizes its own
    button, and restores it with Escape while staying on the stack. The
    base footer keeps its maximized-view style under the modal.
  - After pop, the base screen remembers both its maximized row and its
    opt-out.
  - Turning the setting back on restores the base screen.
- **Negative check:** a deliberately wrong expectation made the fixture
  fail.
- **All registered fixtures:** 170 of 170 passed on the native replay
  binary on the branch. After the merge, 172 of 172 pass.
- **Native Rust tests:** [`maximize.rs`](../../../../crates/termite/tests/maximize.rs)
  now has 9 tests (3 new, plus the closed-session test extended):
  - Release does not restore. Repeat restores. Legacy `Input::Escape`
    restores instead of quitting while maximized and quits afterwards.
  - Each mode remembers its own Escape choice.
  - `:maximized-view` queries follow the active screen and come back
    empty on a modal and after restore.
  - A closed session rejects `set_escape_to_restore` and
    `escape_to_restore`.
- **Workspace tests:** `cargo test --workspace --all-targets --locked`
  passed on the branch (52 suites, 243 passed, 0 failed). After the merge
  it passes with 54 suites, 259 passed and 0 failed.
- **Other checks:** `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
  --all-features --all-targets --locked` is clean. `openspec validate
  --all --strict` passes 13 of 13. `verify_dependency_profiles.py`
  passes (alloc-only renderer and all-features workspace). `cargo fmt
  --all` was applied.
- **Live Crossterm check:** the 26x8 fullscreen Crossterm block of
  `verify_suspension` maximizes the outside field, sends a real lone ESC
  byte, and asserts `maximized` null and the restored cells with
  `inspect_cell`. It passed natively. Changing the expected reply to 13
  made it fail.
- **Live Chromium check:** `verifyMaximize` maximizes the field with F5,
  checks the `Footer:maximized-view` background (#445566) on the kept
  footer, presses a real Escape, and checks the restored rows, the reset
  footer background and continued typing. It passed in the full
  `verify_browser.cjs` run.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Opt-in system command provider and interrupt quit hint in ABI 1.107

Local native evidence on macOS at commit 6bd81c7 (branch
m6/system-commands, based on verify/milestone-6-handoff). Installed-suite
totals for the other APIs are recorded at release. The system commands
unit (task 2.1 subtask) is checked natively; the six-API release run is
still to do. The branch marked the protocol entry "ABI 1.NEXT". The merge
assigned ABI 1.107.

- **Replay fixture:** [`system-commands.ndjson`](../../../../tests/fixtures/system-commands.ndjson)
  has 80 steps and is registered in `tests/verify_workspace.py`. It checks:
  - before opting in, queries and Ctrl+C behave as before;
  - the full system entry list alongside an application provider;
  - Keys shows the help panel (cells and bold help text), and the panel
    belongs to its screen (push and pop);
  - the Ctrl+C quit hint, both the toast cells and the bold chord;
  - Maximize and Minimize, with geometry;
  - Screenshot returns SVG spans, and the query is used up after one
    invocation;
  - Theme starts a theme query, the search filters themes, choosing one
    switches the theme, and cancelling ends the theme query;
  - Quit returns the quit outcome;
  - an application Ctrl+C binding wins over the hint;
  - opting out removes the entries.
- **All registered fixtures:** 169 of 169 passed natively through
  `dashboard_replay` on the branch. After the merge, 173 of 173 pass.
- **Native Rust tests:** [`system_commands.rs`](../../../../crates/termite/tests/system_commands.rs)
  added 8 tests on the branch, all passing, for rejections and edge cases:
  - the reserved provider name, in both directions;
  - publishing to `system` is rejected;
  - changing the configuration cancels the active query;
  - each invocation returns the right result;
  - a Maximize entry refuses to run if the focused component is gone by
    the time it is invoked;
  - the hint needs a winning quit binding, including through the legacy
    poll path;
  - the panel width clamp at 20, 60, 120 and 240 columns, and clicks
    still reach what is under it;
  - screen changes end theme choice;
  - closed sessions reject every new call.
- **Merge resolution:** the branch predates opt-in fuzzy ranking (ABI
  1.105). After the merge, system entries follow the query's mode. A
  fuzzy query ranks them together with application matches by score,
  with application matches first on equal scores, and reports their
  offsets. A ninth native test covers this. The binding literals in the
  branch's test and browser example gained the keymap `id` field. The
  live PTY check now clears the application providers first, because the
  earlier fuzzy check registers one named `system`.
- **Workspace tests:** `cargo test --workspace --all-targets --locked`
  passed on the branch (exit 0, 246 tests in 52 suites). One earlier
  attempt failed in log_view, probably from the shared target directory.
  That suite passed three times on its own. After the merge it passes
  with 55 suites, 268 passed and 0 failed.
- **Other checks:** `cargo fmt --all` is clean. `RUSTUP_TOOLCHAIN=1.88.0
  cargo check --workspace --all-features --all-targets --locked` is
  clean. `openspec validate --all --strict` passes 13 of 13.
  `verify_dependency_profiles.py` passes: the graph is Ratatui-free and
  the alloc-only profile is intact.
- **Live checks:** the 26x8 fullscreen Crossterm block of
  `verify_suspension` and the full `verify_browser.cjs` Chromium run
  (`verifySystemCommands`) both pass natively after the merge.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Item grid columns from a minimum width in ABI 1.108

Local native evidence on macOS (branch m6/item-grid, merged onto
verify/milestone-6-handoff). Installed-suite totals for the other APIs are
recorded at release. The branch marked the protocol entry "ABI 1.NEXT".
The merge assigned ABI 1.108.

- **Replay fixture:** [`item-grid.ndjson`](../../../../tests/fixtures/item-grid.ndjson)
  has 26 steps and is registered in `tests/verify_workspace.py`. The
  expectations come from a fresh Textual 8.2.8 probe: `ItemGrid` with
  `min_column_width=10`, five Statics, one of them two lines tall.
  Termite matches every probed region:
  - 25 cells: two columns of 12 and 13; the first row is 2 tall and the
    grid is 4 rows.
  - 30 cells: three columns of 10.
  - 52 cells: five columns of 10, 10, 11, 10 and 11.
  - 9 cells: one column.
  - `stretch_height` false at 25 cells: the short item keeps 1 row inside
    the 2-row cell.
  - `grid-gutter: 1 2` at 30 cells: columns 14 and 14 at x=0 and x=16,
    rows at y=0, 3 and 5.
- **Pointer hits** follow the fitted boxes: the stretched item takes the
  hit on its second row, and with stretching off that cell area falls to
  the grid.
- **Native Rust tests:** [`item_grid.rs`](../../../../crates/termite/tests/item_grid.rs)
  has 5 tests: rejections through the Rust API and the document API
  (label, scroll, a minimum of 0, a missing or unknown field, a negative
  value); an empty grid; rows and columns giving the same placement;
  stretching overriding authored heights; a scrollbar dropping a column;
  per-layer column counts. A unit test in `crates/termite/src/item_grid.rs`
  covers the column formula.
- **Branch gates:** `cargo fmt --all` ran clean. `cargo test --workspace
  --all-targets --locked` passed with 54 suites, 254 passed and 0 failed.
  All 171 registered fixtures passed natively. `RUSTUP_TOOLCHAIN=1.88.0
  cargo check --workspace --all-features --all-targets --locked` passed.
  `openspec validate --all --strict` passed 13 of 13.
  `verify_dependency_profiles.py` passed. The PTY fullscreen/crossterm
  suspension check and the full Chromium suite passed natively.
- **Merge resolution:** the browser example, `verify_browser.cjs` and
  `design.md` conflicted with the system commands unit only by position.
  Both `--system-commands` and `--item-grid` scenes and both
  `verifySystemCommands` and `verifyItemGrid` checks are kept.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passes with 56 suites, 274 passed
  and 0 failed. Native replay passes 174 of 174 registered fixtures.
  `openspec validate --all --strict` passes 13 of 13. The browser
  examples build with `--features browser`.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Responsive horizontal and vertical breakpoint classes in ABI 1.109

Local native evidence on macOS (branch m6/stylesheet-breakpoints, merged
onto verify/milestone-6-handoff). Installed-suite totals for the other APIs
are recorded at release. The branch marked the protocol entry "ABI 1.NEXT".
The merge assigned ABI 1.109. The branch added no capability flags.

Responsive breakpoint classes (section 2.3) are verified by the shared
replay [`stylesheet-breakpoints.ndjson`](../../../../tests/fixtures/stylesheet-breakpoints.ndjson):
56 requests, of which 13 are frame draws with cell assertions. The fixture
reproduces the pinned Textual 8.2.8 probe. With horizontal (0,-narrow),
(40,-normal), (80,-wide) and vertical (0,-short), (20,-tall), the screen
carries -narrow -short at 39x10, -normal -tall at 40x20 and -wide -short
at 120x5. At each size, `.-narrow #side { display: none }`,
`.-tall #main { padding-top: 1 }` and `.-short #foot { display: none }`
restyle and relayout the next frame. Queries for `.-narrow.-short.app`
return the root, so the root keeps its own class. The fixture also covers:

- a session with no breakpoints, which keeps its classes and matches
  nothing;
- a screen override that replaces the horizontal axis and inherits the
  vertical one;
- an empty screen axis that removes the session axis;
- restoring the session classes on pop;
- a modal with its own declaration painted over a screen that resolves the
  session classes;
- replacing the session declaration, which drops the omitted axis;
- a size below every threshold, which adds no class;
- clearing all breakpoints.

- **Native Rust tests:** four tests in
  [`breakpoints.rs`](../../../../crates/termite/tests/breakpoints.rs) cover
  the pinned sizes, seven rejected declarations (session and screen alike,
  previous declaration kept), five malformed JSON requests, per-screen
  declarations across push, pop and screen-mode switches, and thresholds
  above the current size.
- **Live terminal:** the crossterm PTY check (26x8) in
  `tests/verify_transport.py` resizes the real terminal to 20 and back to
  26 columns, asserting classes and committed cells with `inspect_cell`.
- **Chromium:** `tests/verify_browser.cjs` resizes the viewport across both
  axes (30x4, 20x4, 20x8, 30x8) and asserts frame rows.
- **Branch gates:** native replay of all 172 registered fixtures passed.
  `cargo test --workspace --all-targets --locked`, the Rust 1.88 check
  with all features, `openspec validate --all --strict` (13 passed) and
  `verify_dependency_profiles.py`, which builds the alloc-only renderer
  and the all-features workspace, passed.
- **Merge resolution:** `lib.rs`, `navigation.rs`, `stylesheet.rs`,
  `verify_transport.py` and `design.md` conflicted with the maximize and
  system commands units only by position. The selector context keeps both
  `maximized_view` and `screen`, each saved screen view keeps both
  `escape_restore` and `breakpoints`, the PTY check runs both
  `verify_live_system_commands` and `verify_live_breakpoints`, and the
  design keeps both the item grid and breakpoint notes.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passes with 57 suites, 278 passed
  and 0 failed. Native replay passes 175 of 175 registered fixtures. The
  crossterm PTY suspension check (26x8) passes. `openspec validate --all
  --strict` passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Click chains and screen text selection and copy in ABI 1.110

Local native evidence on macOS (branch m6/screen-text-selection at commit
ec406db, merged onto verify/milestone-6-handoff). Installed-suite totals for
the other APIs are recorded at release. The branch marked the protocol
entries in `dashboard-protocol.md` and `transport-protocol.md` "ABI 1.NEXT".
The merge assigned ABI 1.110. The branch added no capability flags.

The session option `set_screen_selection` (read with `screen_selection`;
in Rust `Session::set_screen_selection` and `Session::screen_selection`)
turns on these gestures for nodes marked `selectable`:

- a double click selects the clicked node's whole text;
- a triple click selects every selectable node in the clicked node's
  parent, skipping nodes that are not selectable;
- Ctrl+C copies a nonempty selection through `copy_to_clipboard` (the
  session clipboard, plus OSC 52 export when enabled), and otherwise keeps
  interrupting.

This matches the pinned Textual 8.2.8 probe:

- a double click gave `hello world`;
- a triple click gave `hello world\nsecond line`, which Ctrl+C copied;
- a drag from column 6 to column 5 of the next row gave `world\nsecon`;
- a single click cleared the selection.

- **Shared replay:** [`screen-text-selection.ndjson`](../../../../tests/fixtures/screen-text-selection.ndjson)
  has 145 requests and 30 injected interactions, each followed by a poll.
  It makes 14 `text_selection` checks, 13 `inspect_cell` checks and 4
  `draw` grid checks, presses Ctrl+C 6 times (2 copies, 4 interrupts) and
  checks the clipboard 5 times. It covers the option off by default;
  double, triple and fourth clicks; the drag; a node without `selectable`;
  a separate container; mismatched cells; right-button chains; and turning
  the option off again.
- **Native Rust tests:** six tests in
  [`screen_selection.rs`](../../../../crates/termite/tests/screen_selection.rs)
  cover Rust API counts and copy, a triple click on the root node, an
  application Ctrl+C binding taking precedence, chains broken by an expired
  interval or a drag, modal isolation with the covered screen's selection
  restored, and rejections on a closed session and for malformed requests.
- **Live terminal:** the fullscreen Crossterm 26x8 `verify_suspension`
  block in `tests/verify_transport.py` enables screen selection, sends live
  SGR double and triple clicks, checks the selection background with
  `inspect_cell`, sends a real Ctrl+C (`\x03`), and asserts the exact
  OSC 52 Base64 payload and the session clipboard. It passed natively 3 of
  3 runs on the branch. One earlier run failed at the existing scroll-motion
  `"y":1` wait, which comes before the new block.
- **Chromium:** the new `verifyScreenSelection` check (`--screen-selection`
  scene) passed in the full `verify_browser.cjs` run, and every other
  Chromium check still passed.
- **Branch gates:** `cargo fmt --all --check` was clean. `cargo test
  --workspace --all-targets --locked` passed with 56 result blocks, 271
  passed and 0 failed. Native replay of all 174 registered fixtures passed.
  `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed. `openspec validate --all --strict` passed
  13 of 13. `verify_dependency_profiles.py` passed (alloc-only renderer: 11
  packages; workspace with all features: 142 packages; Ratatui absent).
- **Merge resolution:** only `design.md` conflicted, by position with the
  item grid and breakpoint notes. Both sets of notes are kept.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passes with 58 suites, 284 passed
  and 0 failed. Native replay passes 176 of 176 registered fixtures. The
  crossterm PTY suspension check (26x8) passes. `openspec validate --all
  --strict` passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Editor cursor-line, bracket matching and caret blink in ABI 1.111

Local native evidence on macOS (branch m6/editor-cursor-decorations at
commit ea2094a, merged onto verify/milestone-6-handoff). Installed-suite
totals for the other APIs are recorded at release. The branch marked the
`dashboard-protocol.md` entry "ABI 1.NEXT". The merge assigned ABI 1.111.
The branch added no capability flags.

Editors accept `options.cursor_line` and `options.matching_bracket` text
styles and `options.caret_blink` (in Rust `Editor::set_cursor_decorations`
and `Editor::caret_blink`). Decorations change only cell styles.

- **Shared replay:** [`editor-cursor-decorations.ndjson`](../../../../tests/fixtures/editor-cursor-decorations.ndjson)
  has 90 steps and is registered in `tests/verify_workspace.py`. It covers:
  - An undecorated editor with the same text, showing only the caret as
    styled.
  - Re-submitting with the options: caret, text and geometry are kept, the
    cursor line fills to column 15, and the brace at (0,8) is matched to
    (2,0), as in the pinned Textual probe.
  - The caret hiding at 500 ms (the bracket style shows through) and
    returning at 1000 ms.
  - Input restarting the blink as visible.
  - Backward matching from a closing bracket, a nested pair within one
    line, and selection hiding both brackets.
  - Reduced motion keeping the caret steady.
  - A press on the filled part of the line still moving the caret.
  - An unmatched bracket staying unstyled, a read-only editor not blinking,
    and an unfocused editor keeping its cursor line and brackets without a
    caret.
  - A soft-wrapped line-numbered editor whose wrapped rows share the line
    style while the gutter stays unstyled.

  Every expectation was checked by hand against probe output.
- **Native Rust tests:** five new tests in
  [`editor_cursor_decorations.rs`](../../../../crates/termite/tests/editor_cursor_decorations.rs)
  cover scene rejections, Rust setter rejection that keeps the previous
  styles, Textual bracket nesting rules, blink with focus restart and
  reduced motion, and identical symbols and hit tests with and without
  decorations.
- **PTY:** `verify_live_editor_decorations` in the fullscreen crossterm
  block of `tests/verify_transport.py` (26x8) passed on 3 consecutive
  native runs.
- **Chromium:** the full suite passed in single-process mode, including the
  new `verifyEditorDecorations` in `tests/verify_browser.cjs`.
- **Branch gates:** native replay of all 175 registered fixtures passed.
  `cargo test --workspace --all-targets --locked` passed with 57 suites,
  279 tests and 0 failed. The Rust 1.88 check with all features, `cargo fmt
  --check`, `openspec validate --all --strict` (13 of 13) and
  `verify_dependency_profiles.py` (alloc-only renderer 11 packages,
  all-features 142 packages) passed.
- **Merge resolution:** the merge applied without conflicts.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passes with 289 passed and 0 failed.
  Native replay passes 177 of 177 registered fixtures. The crossterm PTY
  suspension check (26x8) passes. `openspec validate --all --strict` passes
  13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Styled widget labels in ABI 1.112

Local native evidence on macOS (branch m6/styled-labels at commit 274e2a9
with the review fix c4e6cec from m6/styled-labels-review-fixes, merged
onto verify/milestone-6-handoff). Installed-suite totals for the other
APIs are recorded at release. The branch marked the `dashboard-protocol.md`
entry "ABI 1.NEXT". The merge assigned ABI 1.112. The branch added no
capability flags.

Buttons, choice items, tree entries and pane captions accept an optional
`styled_label`, and selects accept `styled_prompt`, as spans or markup.
Inline targets in these labels report `text_activated` before the
control's own outcome. Focus, disabled and cursor colors replace span
colors and keep span attributes.

Branch evidence, as reported for the branch:

Checked at c4e6cec. Builds used
CARGO_TARGET_DIR=/Users/edvane/work/termite/target/worktrees with
CARGO_INCREMENTAL=0, and free disk stayed between 7.6 and 9.2 GB. Other
worktrees write to the same target dir, so I ran every replay, PTY and
Chromium check against private copies of the binaries in the scratchpad
(sl123/ and sl123/web/).

- Formatting: cargo fmt --check passes.
- Workspace tests: cargo test --workspace --locked exits 0 with 37 suites
  ok and no failures, including the styled_labels integration tests and
  the label unit test.
- Native replay: all 145 registered fixtures pass. styled-labels has 132
  replies and styled-choices 108.
- Before the fix, at 274e2a9, the replay painted the focused styled button
  fg 257 and bg 258. After the fix it paints fg 2, bg 0 and bold, the same
  as a plain focused button. The disabled styled button went from span fg
  257 to fg 0 and bg 0.
- PTY: verify_suspension at 26x8 with crossterm passes, and a wrapper
  confirmed the styled-label block actually ran.
- Chromium: verify_browser.cjs passes all scenes with
  --chromium-single-process. The screen overlay line now ends with "and
  styled label targets".
- The Rust 1.88 check (cargo check --workspace --all-features
  --all-targets --locked) is clean.
- verify_dependency_profiles.py passes: browser 73, alloc-only 11,
  all-features 142 packages. The thumbv7em alloc-only build succeeds.
- openspec validate specify-upstream-feature-parity --strict passes.
- Clippy reports no warnings in any file this unit touches.
- termite_abi_version and verify_capabilities.py are untouched, and the
  docs still say ABI 1.NEXT.

Evidence files: [`styled-labels.ndjson`](../../../../tests/fixtures/styled-labels.ndjson)
and [`styled-choices.ndjson`](../../../../tests/fixtures/styled-choices.ndjson)
(registered in `tests/verify_workspace.py`),
[`styled_labels.rs`](../../../../crates/termite/tests/styled_labels.rs),
`verify_live_styled_labels` in `tests/verify_transport.py`, and the styled
tree label in `verifyScreenOverlay` in `tests/verify_browser.cjs`.

- **Merge resolution:** conflicts in `panes.rs`, `view.rs`, `render.rs`,
  `routing.rs`, `document.rs`, `lib.rs`, the browser example and both live
  verifiers. Pane headers now count wrapped styled collapsible title rows
  plus the tab track row, and tab track ranges use the styled caption
  width. The header text keeps all wrapped rows unless a tab track
  scrolls it. Click-chain text selection runs before label target
  routing. Scene `select` keeps both `radio_mode` and `styled_prompt`.
  In the Chromium screen overlay scene the styled tree moved to key 15
  below the gradient progress bar, and the verifier grows the viewport to
  19 rows to reach it. The live styled-label PTY check runs right after the
  tooltip check, before later checks leave widget outcomes queued.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passes with 293 passed and 0 failed.
  Native replay passes 179 of 179 registered fixtures, including
  styled-labels (132 replies), styled-choices (108), tab-track (93) and
  collapsible-symbols (24). The crossterm PTY suspension check (26x8)
  passed twice. The Chromium suite passed in single-process mode against
  private binary copies. `openspec validate --all --strict` passes 13 of
  13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Loading indicators and component covers in ABI 1.113

This is local native evidence. Installed-suite totals are recorded at
release.

Branch m6/loading-covers at commit 07476b8, merged onto
verify/milestone-6-handoff. The branch marked the `dashboard-protocol.md`
entries "ABI 1.NEXT". The merge assigned ABI 1.113. It adds no capability
bit.

The scene gains a `loading_indicator` node whose dots advance on the
session clock and show a static `Loading...` label under reduced motion.
Any node accepts `loading`: `true` for the default indicator cover, or
`{"cover": node}` for a custom visual cover. `set_loading` and `loading`
change and read the state of a mounted key. A cover paints over the
owner's rectangle and blocks input to the covered subtree, which stays
mounted and keeps its field values and scroll offsets. Rust adds
`Node::loading_indicator`, `LoadingCover`, `Session::set_loading` and
`Session::loading`.

Branch evidence, as reported for the branch:

- cargo fmt --check is clean.
- cargo test --workspace --locked: all 44 test-result groups passed with
  0 failed. One termite-tui-ffi doctest run failed because a sibling
  worktree had deleted a shared rlib. A rerun of `cargo test -p
  termite-tui-ffi --doc` passed.
- The loading integration test file passes 9 of 9, including 3 new
  tests.
- Native replay: 161 of 161 registered fixtures pass, and loading-covers
  matches all 68 replies, including the new scroll_state check.
- The PTY suspension check (verify_suspension, fullscreen crossterm at
  26x8) passed natively.
- The Chromium check (verify_browser.cjs, single-process) passed,
  including "animated loading covers, blocked input, clearing and
  resize".
- The Rust 1.88.0 `cargo check --workspace --all-features --all-targets
  --locked` passed.
- `openspec validate specify-upstream-feature-parity --strict` reports
  the change as valid.
- verify_dependency_profiles.py passed: alloc-only renderer 11 packages,
  all-features workspace 142 packages.
- Free disk stayed between 6.4 and 8.1 GB.

Evidence files: [`loading-covers.ndjson`](../../../../tests/fixtures/loading-covers.ndjson)
(registered in `tests/verify_workspace.py`),
[`loading.rs`](../../../../crates/termite/tests/loading.rs),
`verify_live_loading` in `tests/verify_transport.py`, and
`verifyLoadingCover` in `tests/verify_browser.cjs`.

- **Merge resolution:** conflicts in `document.rs`, `lib.rs`,
  `navigation.rs`, `render.rs`, `routing.rs`, `view.rs`, the browser
  example and both live verifiers. Scene nodes keep `mount`,
  `stage_interval_ms` and `item_grid` next to `loading`. Sessions and
  saved screen views keep deferred mounts and the help panel next to
  loading covers. Unmounting clears component notifications and covers.
  Chrome measurements track the progress ETA and the loading animation.
  View validation checks mounts and item grids and then custom covers.
  The loading integration test sets the binding `id` field that HEAD
  added. The browser example's loading toggle moved from action 77,
  which the quit action already used, to action 97. Chromium runs both
  the chart presentation and loading cover scenes. The live loading PTY
  check runs right after the scroll motion check.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passed 304 tests in 61 result
  groups with 0 failures, including 9 of 9 in `loading.rs`. Native
  replay passes 180 of 180 registered fixtures, including all 68
  loading-covers replies. The crossterm PTY suspension check (26x8)
  passed. The Chromium suite passed in single-process mode. `RUSTUP_TOOLCHAIN=1.88.0
  cargo check --workspace --all-features --all-targets --locked` passed.
  `verify_dependency_profiles.py` passed: browser runtime 73 packages,
  alloc-only renderer 11 packages, all-features workspace 142 packages.
  `openspec validate --all --strict` passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Stylesheet transitions in ABI 1.114

This is local native evidence. Installed-suite totals are recorded at
release.

Branch m6/stylesheet-transitions at commit 2d6e58f, merged onto
verify/milestone-6-handoff. The branch marked the `dashboard-protocol.md`
entry "ABI 1.NEXT". The merge assigned ABI 1.114. It adds no capability
bit.

Stylesheets accept a `transition` declaration that lists `property
duration easing delay` entries. When a class, focus, hover, token, theme
or stylesheet change alters a listed property's winning value on a
mounted component, the next frame moves from the displayed value on the
session clock. Opacity, spacing, offsets, same-unit dimensions and
explicit RGB colors interpolate. Overshooting easings stay inside each
property's range. Reduced motion applies the targets at once. Only the
active screen moves; screens drawn beneath a modal resolve their raw
cascade.

Branch evidence, as reported for the branch:

- I rebuilt everything in the shared target dir
  (CARGO_TARGET_DIR=/Users/edvane/work/termite/target/worktrees,
  CARGO_INCREMENTAL=0) from this branch before testing. The
  dashboard_replay mtime was confirmed fresh, so no other branch's
  binary was used.
- cargo fmt --all --check is clean.
- cargo test --workspace --locked exits 0: 33 test binaries, 127 passed,
  0 failed. style_transitions has 16 tests and all pass (11 existing, 5
  new).
- The new suspended-screen test was checked against the unfixed code: it
  fails there with base row "BBBB" and passes with the fix.
- Native replay (native_replay.py with dashboard_replay) passes all 139
  of 139 registered fixtures, including stylesheet-transitions.
- The PTY verify_suspension fullscreen/crossterm check at 26x8 passes.
- The Chromium verify_browser.cjs run with --chromium-single-process
  passes all sections, including the hover stylesheet transition.
- RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked passes.
- verify_dependency_profiles.py passes: browser 73, alloc-only 11,
  all-features 142 packages, with Ratatui absent.
- The thumbv7em-none-eabihf embedded build passes.
- openspec validate specify-upstream-feature-parity --strict passes.
- Disk stayed at 5.5 GB free or more throughout.

Evidence files:
[`stylesheet-transitions.ndjson`](../../../../tests/fixtures/stylesheet-transitions.ndjson)
(registered in `tests/verify_workspace.py`),
[`style_transitions.rs`](../../../../crates/termite/tests/style_transitions.rs),
`verify_style_transitions` in `tests/verify_transport.py`, and the hover
transition in `verifyScreenOverlay` in `tests/verify_browser.cjs`.

- **Merge resolution:** conflicts in `lib.rs`, `motion.rs`,
  `navigation.rs`, `stylesheet.rs`, the browser example and both live
  verifiers. The selector context keeps the `ansi`, `no_color`,
  `maximized_view` and breakpoint `screen` fields next to the new
  `motion` flag, and transition sampling builds the same context.
  Frames sync capture notifications and then stylesheet transitions.
  Changing reduced motion settles scroll motion and applies pending
  stylesheet targets. The browser example's "After" label keeps text
  selection and gains the `after` id. Its base color changed from navy
  to green because navy is the selection highlight that the text
  selection check reads on the same cell. Chromium checks the hover
  transition before the text selection drag. The live transition PTY
  check runs after the color policy checks.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passed 320 tests in 62 result
  groups with 0 failures, including 16 of 16 in `style_transitions.rs`.
  Native replay passes 181 of 181 registered fixtures. The crossterm PTY
  suspension check (26x8) passed. The Chromium suite passed in
  single-process mode, including the hover stylesheet transition.
  `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` passed. `verify_dependency_profiles.py`
  passed: browser runtime 73 packages, alloc-only renderer 11 packages,
  all-features workspace 142 packages. `openspec validate --all
  --strict` passes 13 of 13. Concurrent builds in the shared target
  directory left stale `termite-render` artifacts twice; touching the
  sources and rebuilding cleared them.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Key and help binding tables in ABI 1.115

Branch `m6/binding-tables` adds binding tables to key and help panels
(`"table": true`), `register_binding` with display, description, tooltip
and system presentation, `enabled`, `listed` and `hidden` availability,
`set_binding_availability`, namespace headings with
`set_binding_heading`, and the `binding_table` query. The branch marked
the protocol entry "ABI 1.NEXT". The merge assigned ABI 1.115. This is
local native evidence; installed-suite totals are recorded at release.

Gate results on the committed branch tree:
- `cargo fmt --all --check` is clean.
- `cargo test --workspace --locked --no-fail-fast` ran 33 test binaries
  and doctest suites, including tests/binding_tables.rs: 115 passed, 0
  failed.
- Native replay through dashboard_replay passed all 142 registered
  fixtures, including binding-tables (49 steps), binding-table-scroll
  (35), binding-table-measure (31, new) and binding-footer-availability
  (26).
- The live PTY verify_suspension check (fullscreen, crossterm, 26x8)
  passed natively with the new binding-table wheel block. I confirmed the
  block can fail: expecting the wrong revealed row ('d' instead of 'c')
  makes it fail with the observed symbol 'c'.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` is clean (no warnings or errors) after forcing
  termite-tui to recompile.
- tests/verify_dependency_profiles.py passed (alloc-only renderer: 11
  packages; all features: 142 packages).
- The thumbv7em-none-eabihf build of termite-embedded-example passed.
- `openspec validate specify-upstream-feature-parity --strict` reports
  the change as valid.

Free disk stayed between 4.3 and 6 GB throughout.

Not run here: the six-API installed release replay (verify_workspace.py
with staged consumers) and the Chromium check.

Evidence files:
[`binding-tables.ndjson`](../../../../tests/fixtures/binding-tables.ndjson),
[`binding-table-scroll.ndjson`](../../../../tests/fixtures/binding-table-scroll.ndjson),
[`binding-table-measure.ndjson`](../../../../tests/fixtures/binding-table-measure.ndjson)
and
[`binding-footer-availability.ndjson`](../../../../tests/fixtures/binding-footer-availability.ndjson)
(registered in `tests/verify_workspace.py`),
[`binding_tables.rs`](../../../../crates/termite/tests/binding_tables.rs),
[`inline_chrome.rs`](../../../../crates/termite/tests/inline_chrome.rs), and
the binding-table wheel block in `verify_suspension` in
`tests/verify_transport.py`.

- **Merge resolution:** conflicts in `chrome.rs`, `document.rs`,
  `lib.rs`, `render.rs`, `shortcuts.rs`, `docs/workspace-protocol.md`
  and `tests/verify_transport.py`. Registrations keep the keymap
  identifier from the keymaps merge, so binding tables, footers and
  `key_hints` list a remapped binding under its effective chords, and
  `set_binding_availability` addresses the declared chord. The table,
  footer and dispatch winners share one ranking that applies the keymap,
  same-owner shadowing and availability. Styled footer runs (key and
  description styles) drop the action target of a listed unavailable
  hint and keep its muted foreground over a configured color. Binding
  table glyphs carry no text-selection source offset. The scene request
  enum and replies keep both the keymap and the binding-table
  operations, and the renderer keeps the rule, loading, formatted digits
  and system help painting next to the binding-table panel. The PTY
  wheel block now hides its global bindings when it finishes, because
  the system commands check that runs later reads the first key hint in
  the docked help panel.
- **Tests added in the merge:** `keymap_chords_reach_binding_tables_and_availability`
  in `binding_tables.rs` (remapped aliases share one table row, listed
  and hidden availability follow the declared chord) and
  `styled_footer_mutes_listed_unavailable_hints_without_targets` in
  `inline_chrome.rs`.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked --no-fail-fast` passed 326 tests in
  63 result groups with 0 failures, including 5 of 5 in
  `binding_tables.rs`. Native replay passes 185 of 185 registered
  fixtures, including the four binding-table fixtures and keymaps. The
  crossterm PTY suspension check (26x8) passed. `RUSTUP_TOOLCHAIN=1.88.0
  cargo check --workspace --all-features --all-targets --locked` passed
  with no warnings. `verify_dependency_profiles.py` passed: browser
  runtime 73 packages, alloc-only renderer 11 packages, all-features
  workspace 142 packages. The thumbv7em-none-eabihf embedded build
  passed. `openspec validate --all --strict` passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays and the
  Chromium check. They run in the release suite.

### Structured list items in ABI 1.116

Branch `m6/structured-list-items` lets `list` choices take items that
own mounted children. Items are measured at the allocated width, the
wheel pans the list over item buttons, a disabled item disables its
subtree, and focusing a descendant scrolls the list to show it. The
branch marked the protocol entry "ABI 1.NEXT". The merge assigned ABI
1.116. This is local native evidence; installed-suite totals are
recorded at release.

Checked at 503043a in worktree
`/Users/edvane/work/termite/.claude/worktrees/wf_4a4d05fa-ad6-141`:
- `cargo fmt --all --check` is clean.
- `cargo test --workspace --locked --no-fail-fast`: 179 tests passed, 0
  failed across 41 test binaries. This includes the 4 tests in
  `crates/termite/tests/structured_list.rs`, with the new
  `disabled_items_disable_descendants_and_focus_reveals_descendants` and
  the new syntax-class assertions.
- Native replay: all 155 registered fixtures pass.
  `structured-list-items` now has 161 replies; it was 133 lines before
  and gained 28. The new section asserts:
  - A click on button 622 inside disabled item 62 targets list 60. It
    emits no widget event and no action.
  - Tab skips 622 and focuses 632, and the viewport scrolls to
    Dead/Three/Go with scroll 2 while the cursor stays on 61.
  - Enter fires action 6.
  - Shift+Tab and Tab cycle over 60, 632 and 69 only.
  - The wheel over the disabled item pans the list.
  - A structured item accepts `"label": null`.
- PTY: `verify_suspension` at 26x8 (fullscreen, crossterm) passes
  natively, including the new live block for the disabled descendant and
  focus reveal.
- Chromium: `verify_browser.cjs` passes with the browser example and
  `--chromium-single-process`.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked` has no errors or warnings.
- `verify_dependency_profiles.py` passes: Ratatui is absent, and the
  alloc-only profile tree checks out.
- `openspec validate --strict --all`: 13 passed, 0 failed.

Expectations were derived from replies checked by hand with
explore.py.

Evidence files:
[`structured-list-items.ndjson`](../../../../tests/fixtures/structured-list-items.ndjson)
(registered in `tests/verify_workspace.py`),
[`structured_list.rs`](../../../../crates/termite/tests/structured_list.rs),
the structured list block in `verify_suspension` in
`tests/verify_transport.py`, and `verifyStructuredList` in
`tests/verify_browser.cjs`.

- **Merge resolution:** conflicts in `examples/browser.rs`,
  `document.rs`, `lib.rs`, `render.rs`, `routing.rs`, `view.rs`,
  `docs/dashboard-protocol.md`, `tests/verify_browser.cjs` and
  `tests/verify_transport.py`. The scene choice item keeps both the
  styled label from the styled labels merge and the optional children
  and nullable label from this branch. Plain choice items keep their
  styled labels. A structured list rejects an item `styled_label` as an
  invalid widget, because structured items take their styling from their
  children; `children` on another control stays a syntax error that now
  names `styled_label` among the expected fields. Pointer routing checks
  popovers first and then maps a hit inside a disabled list item to its
  list. Keyed retention keeps the progress bar, header clock and list
  state together. The live structured list check now drains widget
  outcomes left by earlier live checks before it starts, and runs last
  with its own 8 second budget.
- **Tests added in the merge:** `rejected_structured_list_configurations_keep_the_open_mount`
  in `structured_list.rs` also rejects `radio_mode` and an item
  `styled_label` on a structured list.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passed 330 tests in 64 result
  groups with 0 failures, including 4 of 4 in `structured_list.rs`.
  Native replay passes 186 of 186 registered fixtures, including
  `structured-list-items` (161 replies). The crossterm PTY suspension
  check (26x8) passed three times in a row. The Chromium check passed
  with `--chromium-single-process`. `RUSTUP_TOOLCHAIN=1.88.0 cargo check
  --workspace --all-features --all-targets --locked` passed with no
  warnings. `verify_dependency_profiles.py` passed: alloc-only renderer
  11 packages, all-features workspace 142 packages. `openspec validate
  --all --strict` passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### End-anchored scroll regions in ABI 1.117

This is local native evidence. Installed-suite totals are recorded at
release.

Branch `m6/scroll-anchor` adds the session operation `anchor_scroll` with
`key` and an optional `anchor` flag. An anchored region follows its
vertical end as content grows, releases when an offset change leaves the
end, and resumes following when an offset returns to the end.
`scroll_state` reports `anchor` as `following` or `released` for an
anchored region. Rust adds `Session::anchor_scroll`,
`Session::scroll_anchor` and `ScrollAnchor`. The operation is documented
in [`dashboard-protocol.md`](../../../../docs/dashboard-protocol.md).

Branch evidence, from the branch author:

I ran every check against copied snapshots of this branch's binaries in
the scratchpad (`dr-anchor` and `anchor-browser/`), so builds from other
worktrees in the shared target could not overwrite them. Results:

- `cargo fmt --check`: clean.
- [`scroll_anchor.rs`](../../../../crates/termite/tests/scroll_anchor.rs)
  native tests: 7 of 7 pass, including the 2 new ones. With the fix
  reverted, both new tests fail.
- `cargo test --workspace --locked`: 52 test binaries, 263 passed, 0
  failed.
- Native replay: all 172 registered fixtures pass, and
  [`scroll-anchor.ndjson`](../../../../tests/fixtures/scroll-anchor.ndjson)
  matches all 119 replies. I checked the new fixture expectations by
  hand:
  - 8 labels at 12x4 give max_y 4, and 9 labels give y=5, max_y=5,
    following.
  - Wide rows with a horizontal scrollbar give 3 visible rows. 6 rows
    give max_y 3, and 8 rows give x=5, y=5, following halfway through
    the motion.
  - 9 rows give x=10, y=6, following, with the cells showing rows 6 to 8.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: passes for the whole workspace, which the
  reviewer had not run.
- `openspec validate --all --strict`: 13 of 13 pass.
- `verify_dependency_profiles.py`: alloc-only 11 packages, all-features
  142 packages, Ratatui still absent.
- The thumbv7em-none-eabihf embedded build succeeds.
- clippy reports no warnings in the files I touched.
- The PTY fullscreen crossterm `verify_suspension` block, including
  `verify_live_scroll_anchor`, passes at 26x8.
- Chromium `verify_browser.cjs` passes in full, including
  `verifyScrollAnchor` ("Chromium verified an anchored feed following
  appends, releasing at A04 and resuming at the end").

Free disk went as low as 3.6 GB. I deleted
`target/worktrees/debug/incremental` once, as the task allows.

Integration into `verify/milestone-6-handoff`:

- **ABI:** the branch marked the protocol entries "ABI 1.NEXT" and did
  not touch `termite_abi_version`. The merge assigned ABI 1.117. It adds
  no capability bit.
- **Conflicts resolved:** `lib.rs`, `design.md`, `verify_browser.cjs` and
  `verify_transport.py`. The paint path runs the anchor follow pass
  first and then syncs structured list offsets, so the list offsets come
  from the final arranged frame. Both design notes, both Chromium checks
  and both live PTY checks are kept. The PTY check keeps the shared
  deadline that later checks extend.
- **Fix in the merge:** the browser example gave the anchored feed's
  append button action 97, which the loading cover toggle already used,
  so the toggle arm was unreachable. The append action is now 98.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passed 337 tests in 65 result
  groups with 0 failures. Native replay passes 187 of 187 registered
  fixtures, including `scroll-anchor` (119 replies). The crossterm PTY
  suspension check (26x8) passed. The Chromium check passed in full with
  `--chromium-single-process`, including the anchored feed and loading
  cover checks. `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
  --all-features --all-targets --locked` passed. `verify_dependency_profiles.py`
  passed: alloc-only renderer 11 packages, all-features workspace 142
  packages. `openspec validate --all --strict` passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### Widget part styles in ABI 1.118

This is local native evidence. Installed-suite totals are recorded at
release.

All checks ran on d1c86ef (the second merge) with a private target dir,
`/Users/edvane/work/termite/target/wps143`, using `CARGO_INCREMENTAL=0`
and debuginfo off. The shared `target/worktrees` was not used for
verification, because it produced the same false E0432 errors in
`termite_render` that the review described. 1.88 used its own target
dir, `wps143-188`.

- **Formatting:** `cargo fmt --all --check` passes.
- **Workspace tests:** `cargo test --workspace --locked`: 62 result
  groups, 335 passed, 0 failed.
- **Native fixtures:** all 186 registered fixtures pass, 10,140 replies
  in total.
  [`widget-part-styles`](../../../../tests/fixtures/widget-part-styles.ndjson)
  now has 333 replies and all match.
- **Handoff fixtures:** `editor-cursor-decorations` (90),
  `styled-choices` (108) and `styled-labels` (132) also match.
- **Native part tests:**
  [`widget_parts`](../../../../crates/termite/tests/widget_parts.rs) passes
  4 of 4, and
  [`widget_part_regions`](../../../../crates/termite/tests/widget_part_regions.rs)
  passes 5 of 5.
- **Rust 1.88:** `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
  --all-features --all-targets --locked` finishes with no warnings.
- **OpenSpec:** `openspec validate specify-upstream-feature-parity
  --strict` reports the change as valid.
- **Dependency profiles:** `verify_dependency_profiles.py` checked 11
  alloc-only and 142 all-features packages.
- **Alloc-only build:** `termite-embedded-example` builds for
  thumbv7em-none-eabihf.
- **Live terminal:** the 26x8 fullscreen crossterm PTY suspension check
  passes natively. That includes the widget-part and editor-decoration
  live checks.
- **Chromium:** `tests/verify_browser.cjs` exits 0 with 22 verified
  lines. Among them are "widget part paint for editor line, bracket and
  hover, separator rows and selected indicators" and "editor cursor
  line, bracket matching, caret blink".
- **Clippy:** it reports warnings, but none are in the merge-resolution
  regions. The `render.rs` warnings are at lines 1260, 1368 and 3402,
  outside them.

New fixture steps, each checked by hand against the design:

- The option supplies background 492 and bold, and the
  `cursor-line-color: red` part paints the text red. All of that fills
  to the right edge (col 13).
- `(a[b)c]` with the caret on `(` has no match, because `)` does not
  close the innermost `[`. The old byte scanner would have matched col 4.
- With the caret on `[`, the partner `]` at col 6 is matched. Both cells
  show the part's blue text over the option's 259 background, bold from
  the line.
- A field `g(y)` with the caret on `(` paints both brackets with the
  green `bracket-match-background`.

Five existing expectations in the fixture changed, all deliberately:

- Three gutter cells on the cursor line now keep background 0.
- The `#name` field's placeholder cell and its cell past the text now
  take the green cursor line.

Integration into `verify/milestone-6-handoff`:

- **Branch:** the merge took `m6/widget-part-styles-fix` (d1c86ef), the
  verified branch. It contains `m6/widget-part-styles` (35727a5) and the
  follow-up tree, table, Markdown, separator and suggestion parts.
- **ABI:** the branch marked the protocol entries "ABI 1.NEXT" and did
  not touch `termite_abi_version`. The merge assigned ABI 1.118. It adds
  no capability bit.
- **Conflicts resolved:** `document.rs` and `verify_transport.py`. The
  handoff's structured list items had reshaped the scene choice item, so
  the merge adds `separator` to that item instead of keeping the
  branch's copy. A separator item may still omit its label. A structured
  list rejects separator items, as it rejects styled labels; a new case
  in `widget_part_regions` checks that and that the same list mounts
  without the separator. The PTY check keeps the structured list check's
  own deadline and runs the widget-part check after it with its own
  bound.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passed 346 tests in 67 result
  groups with 0 failures. Native replay passes 188 of 188 registered
  fixtures, including `widget-part-styles` (333 replies). The crossterm
  PTY suspension check (26x8) passed. `openspec validate --all --strict`
  passes 13 of 13.
- **Not run:** the installed C, C++, Python, Go and Lua replays. They run
  in the release suite.

### TextArea syntax profiles in ABI 1.119

This is local native evidence. Installed-suite totals are recorded at
release.

Local evidence on macOS arm64 with Lua 5.5.1 (`LUA=lua`,
`LUA_PKG_CONFIG=lua`) and a scratchpad Go 1.24.4 toolchain:

- **cargo fmt --check:** clean.
- **cargo test --workspace --locked:** 221 passed, 0 failed. This includes
  the feature-free `syntax_profiles` tests and the FFI UNSUPPORTED path.
- **cargo test -p termite-tui --features syntax --test syntax_profiles:**
  10 passed, 4 of them new.
- **cargo test -p termite-tui-ffi --features syntax --lib:** 3 passed.
- **Native replay with the syntax-enabled dashboard_replay:** all 165
  registered fixtures passed, plus the 3 syntax fixtures
  ([`editor-syntax-catalog`](../../../../tests/fixtures/editor-syntax-catalog.ndjson)
  23 steps,
  [`editor-syntax-profiles`](../../../../tests/fixtures/editor-syntax-profiles.ndjson)
  97,
  [`editor-syntax-switching`](../../../../tests/fixtures/editor-syntax-switching.ndjson)
  41).
- **tests/verify-consumers.sh, plain:** exit 0. All consumers report syntax
  unavailable, and C, C++, Python, Go and Lua report grammar registration
  unsupported.
- **TERMITE_FEATURES=syntax tests/verify-consumers.sh:** exit 0, 1032
  "replies match" lines. All three syntax fixtures matched for Rust, C,
  C++, Python, Go and Lua. All six registered, painted, replaced and
  removed the separately built PowerShell grammar.
- **TERMITE_FEATURES=syntax tests/verify-consumers.sh --installed
  905105b:** exit 0, 1032 "replies match" lines, the same six-language
  grammar pass, and "Testing ABI 1.0 clients from source archive 8a1fe87…"
  passed against the syntax-enabled library.
- **PTY:** `verify_suspension` fullscreen crossterm at 26x8 with the syntax
  build passed, including `verify_live_syntax`.
- **Chromium:** `verify_browser.cjs` with browser and syntax builds passed,
  including "Chromium syntax profile paint, wide input, undo and resize
  verified".
- **Rust 1.88 check:** `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace
  --all-features --all-targets --locked` finished with no warnings.
- **Dependency profiles:** `verify_dependency_profiles.py` passed (ffi with
  syntax 92 packages, browser 79, alloc-only 11, all features 165). No
  Ratatui in any graph.
- **Alloc-only:** the thumbv7em-none-eabihf embedded build succeeded under
  1.88.
- **OpenSpec:** `openspec validate specify-upstream-feature-parity
  --strict` reports the change is valid.

Integration into `verify/milestone-6-handoff`:

- **Branch:** the merge took `m6/textarea-syntax` (905105b).
- **ABI:** the branch marked the protocol and header entries "ABI 1.NEXT"
  and did not touch `termite_abi_version`. The merge assigned ABI 1.119.
  It adds `termite_register_syntax_grammar` and no capability bit.
- **Conflicts resolved:** `editor.rs`, `render.rs`, `lib.rs` and
  `verify_transport.py`. The handoff had moved editor paint to widget part
  styles, with its own unwrapped editor arm in `render.rs`. The merge keeps
  that structure and passes profile paint through it: the unwrapped arm,
  the wrapped arm and tab-expanded rows all draw from the same profile
  runs. Profile paint composes over the cursor line; the caret and
  selection parts compose over the profile paint and drop its reverse
  flag; the bracket-match part paints over it. The branch's own span
  buffer and widget text painter were dropped in favor of the handoff's
  attributed spans. `submit` checks syntax profile names on the whole root
  before deferred nodes are held back, so a later deferred mount cannot
  fail on a profile name. The PTY check runs `verify_live_syntax` after the
  handoff's live checks.
- **After the merge:** `cargo fmt --all -- --check` is clean. `cargo test
  --workspace --all-targets --locked` passed 350 tests with 0 failures.
  Native replay passes 188 of 188 registered fixtures with both the plain
  and the syntax-enabled `dashboard_replay`, and the three syntax fixtures
  pass with the syntax build. `syntax_profiles` with the `syntax` feature
  passes 10 of 10, and the FFI library tests with the `syntax` feature pass
  4 of 4. The crossterm PTY suspension check (26x8) passed with the syntax
  build. `openspec validate --all --strict` passes.
- **Not run after the merge:** the installed C, C++, Python, Go and Lua
  replays and Chromium. They run in the release suite.

### Field input restrictions by type, pattern and maximum length in ABI 1.120

This is local native evidence. Installed-suite totals are recorded at
release.

Field input restrictions add the opt-in field option `restrict` with
`type` (`text`, `integer`, `number`), `pattern`, `max_length` (a positive
number of graphemes) and `bell`. Rust exposes `FieldRestriction`,
`FieldInputType`, `Editor::set_restriction` and `EditEvent::Restricted`.

The shared replay
[`field-restrictions.ndjson`](../../../../tests/fixtures/field-restrictions.ndjson)
has 171 requests over five fields and passes natively. It reproduces the
pinned Textual probe:

- `-1a2.5` typed into an integer field gives `-125` with 2 `restricted`
  events. Accepted characters still produce `changed` and
  `field_validation` events.
- `abcdef` with `max_length: 3` gives `abc` with 3 `restricted` events.
- The pattern `[a-c]*` rejects `x` and `d`, and the caret stays at its
  mid-value offset.

The replay also covers:

- undo skips rejected edits
- whole-paste rejection over a select-all selection, with the selection
  kept
- a Ctrl+V paste from the session clipboard
- `apply_editor_suggestion` returning `restricted` and then `changed`
- a masked number field combined with a pattern and a length limit
- Backspace, Delete and Ctrl+X rejected when the value must stay nonempty
- a headless `bell: true` field that reports the event without failing

The 11 native tests in
[`field_restrictions.rs`](../../../../crates/termite/tests/field_restrictions.rs)
pass. They cover the type expressions checked against Python `re` with the
pinned patterns, grapheme-counted length, and rejected Rust configurations
(document mode, template in either order). They also cover 8 rejected
scene options: document mode, template, `max_length` 0 or -1, unknown
type, invalid pattern, unknown field and a non-boolean bell. Each keeps
the previous field. The rest cover kept redo history, read-only taking
precedence, kept programmatic values, a restricted cut keeping the
clipboard, completion acceptance, and suggestions.

Branch gate results:

- `cargo test --workspace --all-targets --locked`: 56 suites, 279 passed,
  0 failed.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: clean.
- clippy: no warnings in the touched files.
- `tests/verify_dependency_profiles.py` passes.
- `openspec validate --all --strict`: 13 of 13 passed.

The live terminal (26x8 crossterm fullscreen) and Chromium checks both
passed natively on the branch.

- **ABI:** the branch marked the protocol entry "ABI 1.NEXT". The merge
  assigned ABI 1.120.
- **Merge resolution:** the unit merged after the TextArea syntax
  profiles. The PTY check runs `verify_live_field_restrictions` after the
  item grid, editor decoration, scroll anchor and syntax checks. Editor
  scene options keep the cursor decorations, caret blink and `restrict`
  together. In the Chromium overlay scene the styled tree label keeps key
  15 on row 17, and the restricted field moves to key 16 on row 18, so the
  check grows the viewport to 20 rows and counts `Restricted(key=16)`.
- **After the merge:** `cargo fmt --all -- --check` is clean. `RUSTUP_TOOLCHAIN=1.88.0
  cargo test --workspace --all-targets --locked` passes with 69 suites,
  361 passed and 0 failed. Native replay passes 189 of 189 registered
  fixtures.

### Milestone 6 release candidate

Local release evidence for `76a8be2` ("Merge Field input restrictions")
on macOS with Rust 1.88.0. Hosted Ubuntu and macOS results are recorded
by the pull request checks.

- `tests/verify-consumers.sh --installed 76a8be2` passes. Rust, C, C++,
  Python, Go and Lua each pass 193 replays with 10,935 replies. Every
  consumer passes the fullscreen text effect, suspension and terminal
  restoration checks and restores live terminal modes after Escape and
  Ctrl+C. ABI 1.0 C, C++, Python, Go and Lua clients built from
  `8a1fe877` match events and styled frames, and the C ABI check passes.
- `tests/verify_browser.cjs --chromium-single-process` passes, including
  the field input restriction check in the overlay scene.
- `cargo test --workspace --all-targets --locked`: 69 suites, 361
  passed, 0 failed. Native replay passes 189 of 189 registered fixtures.
- `openspec validate --all --strict` passes 13 of 13.
- The previous candidate `eb60664` also passed the optional termina,
  termion and termwiz PTY checks, the all-feature workspace check, the
  dependency profile check with no Ratatui package in any profile, and
  the `thumbv7em-none-eabihf` embedded build.

This run closes the installed-API verification for the units merged
since `d2cc4d3`: key and help binding tables, item grid columns,
end-anchored scroll regions, styled widget labels, widget part styles,
structured list items, loading covers and field input restrictions.

### Hosted release candidate on Ubuntu and macOS

The `Consumer conformance` workflow passed on `9776860` on the hosted
`ubuntu-24.04` and `macos-15` runners, in push run
[46879486747](https://github.com/vanedaltro/termite/actions/runs/46879486747)
and pull request run
[46879496985](https://github.com/vanedaltro/termite/actions/runs/46879496985).
On each host it passes strict OpenSpec validation, the Ratatui-free
dependency profiles, the Rust and FFI tests on Rust 1.88, the all-feature
workspace check, the optional syntax profile tests, the optional
fullscreen backends, the embedded rendering build, the Chromium browser
transport check, and the installed six-API consumer replays with and
without syntax profiles, including the ABI 1.0 clients and the live
terminal lifecycle.

`9776860` differs from the local candidate `76a8be2` only in
`tests/verify_transport.py`. The live PTY check had shared one 20 second
budget across the whole session, which the slower hosted macOS runner
exhausted part way through. Each chained crossterm check now has its own
bound, and every request has at least five seconds to answer.

### Static Markdown parts in ABI 1.121

Local evidence for `f4a0ed4` ("Give static Markdown text nodes the
viewer's widget parts") on macOS with Rust 1.88.0.

Static `markdown` scene nodes keep the Markdown region flags beside
their attributed spans, as the Markdown viewer does, and take
`markdown-strong`, `markdown-emphasis`, `markdown-strike`,
`markdown-code`, `markdown-table-header` and `markdown-table-line` in
that order over the rendered styles. Parts resolve on the node's own
selector and state through the same stylesheet cascade as the viewer,
and the viewer and the text node share one layering function. Parts
change paint only, so wrapping, resize and text targets use the rendered
text. A node without Markdown part declarations paints exactly as
rendered, and every existing fixture replies unchanged.

The shared replay
[`static-markdown-parts.ndjson`](../../../../tests/fixtures/static-markdown-parts.ndjson)
has 79 requests. It checks each region's painted cell before and after
the stylesheet, the layer order (emphasis over strong, code over strike,
the table header over code), an inline code span wrapped across rows at
14 and 7 columns, a reload that drops parts back to the rendered styles,
`:hover` on the node applying and clearing with the pointer,
`!important` over `:hover`, and a stylesheet that declares parts only on
another node.

The 6 native tests in
[`static_markdown_parts.rs`](../../../../crates/termite/tests/static_markdown_parts.rs)
cover the same regions, layering, wrapping across resize, reload,
`:hover` and `!important` precedence, and frame equality for nodes
without part declarations. With the paint change reverted, 5 of the 6
fail and the no-declaration parity test still passes.

Gate results:

- `cargo fmt --all -- --check` is clean.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo test --workspace --all-targets
  --locked`: 70 suites, 367 passed, 0 failed.
- `RUSTUP_TOOLCHAIN=1.88.0 cargo check --workspace --all-features
  --all-targets --locked`: clean.
- Native replay passes 190 of 190 registered fixtures.
- `openspec validate --all --strict` passes 13 of 13.
- `tests/verify-consumers.sh --installed f4a0ed4` passes. Rust, C, C++,
  Python, Go and Lua each pass 194 replays with 11,014 replies, including
  79 `static-markdown-parts` replies. Every consumer passes the
  fullscreen text effect, suspension and terminal restoration checks and
  restores live terminal modes after Escape and Ctrl+C. ABI 1.0 clients
  built from `8a1fe877` match events and styled frames, and the C ABI
  check passes.

No PTY or Chromium check was added for this unit; the part paint has no
transport-specific path.

## Release archive

The maintainer approved the release scope, the inventory review (1.1)
and the TextArea syntax design on 2026-12-02. The final active change
is recorded at `4751b7d` on `m6/archive-parity`, branched from `main` at
`d80fb62`, after PR #1 and the static Markdown parts (PR #2) merged.

OpenSpec 2.0.0 archived the change as
`openspec/changes/archive/2026-12-02-specify-upstream-feature-parity`.
It added 38 requirements and modified 12, creating the
`application-model`, `layout-and-scrolling` and `portability-contract`
baseline specifications. `python3 tests/rebase_openspec_archive_links.py
4751b7d` rebased links in 13 Markdown files and made zero changes on a
second run. A link check resolved all 1,859 local Markdown links; the
one failure was a link in the archived Milestone 5 proposal that had
pointed at a nonexistent sibling path before the archive, now pointed at
the archived inventory. `openspec validate --all --strict` passed all
15 baseline specifications, and `git diff --check` was clean. The hosted
`Consumer conformance` workflow gates the merge of this archive to
`main`.

## Archive rehearsal

OpenSpec 2.0.0 merged the parity change in a detached checkout of
`62bbf1b`. It added 30 requirements and modified nine across nine
capabilities. Strict validation passed on all 15 resulting baseline
specifications, including the three new capabilities.

The move changes the relative paths in the evidence documents and
the links to them from the roadmap, README and support matrix. The
rehearsal rebased the affected links in 12 Markdown files, preserving
their targets and fragments. Running the helper again made zero
changes. The helper rejected a document edited after the source
revision and preserved that edit.
[Archive link helper](../../../../tests/rebase_openspec_archive_links.py)

The ABI 1.75 rehearsal at local snapshot `d83f718` merged 32 added
and 12 modified requirements. The helper rebased links in 13 Markdown
files and made zero changes on a second run. Strict validation passed
all 15 baseline specs. A separate link check verified 1,199 local paths
and fixture line references across the archived parity and release
documents. The active change remained on the working branch.

At release time, record the final active change's commit before
archiving. Then pass that commit and the resulting archive path to
`python3 tests/rebase_openspec_archive_links.py`, and run strict
validation and `git diff --check` on the archived tree. The rehearsal
used an incomplete change in an isolated checkout. Release archive
and publication remain gated on the acceptance checks and hosted
verification in the task list.

## Isolated consumer installation

### Rendered tab stops

All six staged macOS arm64 consumers matched the 60 rendered-tab replies.
The cases verify automatic label width, one stop for plain and attributed
content, source line resets, wide and combining graphemes, rendered
attributes and links, and consistency with line padding, fold, clip and
ellipsis. They exercise plain and styled table cells, Markdown, retained
logs after resize, and unmodified editor source bytes.

Native tests compared hosted and alloc-only frame cells with an expanded
tab and verified rich-text behavior. The embedded example built for
`thumbv7em-none-eabihf` using Rust 1.88. The six fullscreen Crossterm
PTYs emitted the expanded tab as spaces at the expected stop. Chromium
on macOS arm64 in single-process mode matched both the logical tab
position and the corresponding DOM cell.
[Rendered-tab replay](../../../../tests/fixtures/rendered-tabs.ndjson) ·
[Alloc equivalence](../../../../crates/termite/tests/alloc_profile.rs) ·
[Terminal verifier](../../../../tests/verify_transport.py) ·
[Browser verifier](../../../../tests/verify_browser.cjs)

### Stylesheet line padding

The local working-tree consumer suite on macOS arm64 matched all
74 line-padding replies in Rust, C, C++, Python, Go and Lua. It checks
cascade and validation, intrinsic width with box padding, word wrapping,
nowrap folding, alignment, symmetric pad reduction, wide and combining
glyphs, retained row reservations, padded captions and link targets.
Markdown heading jumps and painting use the same inner width.
[Line-padding replay](../../../../tests/fixtures/stylesheet-line-padding.ndjson)

### Screen placement constraints

The working-tree consumer suite on macOS arm64 matched all 39 constraint
replies in Rust, C, C++, Python, Go and Lua. The cases verify independent
axes, cascade priority, reset, margins, oversized clipping, modal bounds,
ordinary sibling placement and pointer targeting. A native Crossterm PTY
also painted a constrained button and routed a physical mouse click to it.
[Constraint replay](../../../../tests/fixtures/stylesheet-constraints.ndjson)

The same six staged APIs matched all 57 screen-overlay replies. The cases
verify flow and grid footprints, nested scroll translation, focus,
overlap order, modal clipping, and capture release on suspension. The
fullscreen Crossterm checks activated a raised button outside its parent
through all six live consumers. Chromium checked scrolling, resize
constraints, and an outside-parent click on macOS arm64 in single-process
mode. A native replay verified application popover paint and input
precedence over a raised scene node.
[Overlay replay](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson) ·
[Terminal verifier](../../../../tests/verify_transport.py) ·
[Browser verifier](../../../../tests/verify_browser.cjs)

The current local candidate matched all 76 overlay replies across the
six staged APIs. The added checks cover zero-height ancestors, normal
flow and absolute positioning, automatic overflow, pointer activation,
and removing the overlay from paint and input by hiding an ancestor.
Chromium verified a raised button under a collapsed wrapper through
scroll, resize, and click. Fullscreen Crossterm routed an actual click
to the absolutely positioned variant in all six clients. The same run
passed the stream, grid, dock, constraint and scroll fixtures. The
Rust 1.88 all-feature workspace suite passed 101 tests, with two live
terminal checks exercised separately by the consumer suite.
[Collapsed overlay replay](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson#L58)

All six staged consumers matched 84 overlay replies after adding the
[ancestor opacity cases](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson#L77).
A mounted Textual 8.2.8 label outside its two ancestors' ordinary
clips reported 25% effective opacity when both parents were at 50%.
Setting the outer opacity to zero kept the label's arranged bounds.
Termite now blends against the raised backdrop at the effective
opacity, using its existing 8-bit color rounding. The shared replay
checks two collapsed parents and zero-opacity backdrop and hit geometry.
Chromium checked the raised text color with a translucent parent.

The local verification snapshot `3a600cf` passed all 94 overlay
checkpoints from a clean source archive with Rust 1.88. The
[focused editor case](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson#L85)
checks paint order over the caret, keyboard delivery to the focused
editor, and the visible caret after removing the cover. Across the
entire suite, each of the six installed APIs matched 6,205 replies
in 137 replays, and all five ABI 1.0 clients passed. Workspace
all-feature tests, native terminal profiles, Chromium, the embedded
build and all 11 dependency profiles also passed locally. The
verification branch is local pending GitHub write access.

### Stream layout and width expansion

The local consumer runner built and staged the working tree on macOS
arm64. Rust, C, C++, Python, Go and Lua matched all 38 stream replies and
all 130 flow-sizing replies. The stream cases cover width reflow,
collapsed margins, cell height bounds, layer reservations, pointer
targeting, append at the previous scroll end, focus reveal, and reset.
The native cache test checks prefix reuse after a sibling selector
changes and compares cached and uncached frames.
[Stream replay](../../../../tests/fixtures/stylesheet-stream.ndjson) ·
[Width expansion replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L106) ·
[Consumer runner](../../../../tests/verify-consumers.sh)

The local source snapshot `b677c46` passed 6,149 replies across 137
shared replays per installed API on macOS arm64. The 25 added
[stream checkpoints](../../../../tests/fixtures/stylesheet-stream.ndjson#L39)
promote a focused item by stylesheet reload, clamp scroll after it
leaves flow, reveal and click it as an overlay, and restore it to flow
with the same mount generation and focus. All five rebuilt ABI 1.0
clients passed their foundation and live terminal checks. All 11
resolved local dependency profiles remained Ratatui-free. The two
showcase scenes exported the same SVG frames as the screenshot capture
sources.

At `ed39bb7`, each installed API matched 5,377 replies across 124
fixtures. The 59 added replies cover cumulative flow edges and fractional
bounds, including resize, overflow and pointer hits. The terminal lifecycle
suite and all five rebuilt ABI 1.0 clients passed.
[Flow sizing replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L47)

At `04716ec`, the Rust workspace replay passed all 120 fixtures,
including the width expansion checks for nested auto widths, mixed
fractions, definite and fractional tracks, resize and reset.
[Width expansion replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L106)

At `783d95a`, the locked Rust 1.88 workspace suite passed 98 tests
across 32 compiled test targets on macOS 26.7 arm64. The two tests
marked for a live PTY passed through the installed consumer suite at
`3ce33ce`, which has identical runtime and test sources. All three
alloc-only rendering tests passed and the embedded consumer built for
`thumbv7em-none-eabihf`. The 1,048 local evidence links in the active
OpenSpec change and support matrix resolved at the tested revision.
[Native frame tests](../../../../crates/termite/tests/alloc_profile.rs) · [Embedded consumer](../../../../examples/embedded)

At `3ce33ce`, the six installed APIs matched 5,318 replies across 124
fixtures. The 13 added checkpoints verify that a viewport resize keeps
both cells of a wide caret glyph visible and styled, while preserving the
document and byte cursor. Twelve focused Rust tests, the all-features
workspace check, 11 locked dependency profiles, native terminal profiles,
local Chromium, and five rebuilt ABI 1.0 clients passed.
[Wide caret replay](../../../../tests/fixtures/editor-soft-wrap.ndjson#L144)

At `6c17a1c`, the six installed APIs matched 5,305 replies across 124
fixtures. The 24 added checkpoints cover unwrapped caret reveal on
resize, real selection preservation, wheel offset clamping, and
resumption of caret following after keyboard input. The focused
Rust tests, all-feature check, dependency graphs, terminal profiles,
local Chromium, and five rebuilt ABI 1.0 consumers passed.
[Editor resize replay](../../../../tests/fixtures/editor-soft-wrap.ndjson#L120) · [Upstream comparison](catalog-evidence.md#unwrapped-editor-resize)

The local Chromium run at `dbf0d5a` checks four browser pointer
cases. Leaving the screen clears the resolved cursor, cancellation
over a button emits no click, losing capture cancels the primary
gesture, and releasing left of the viewport cannot target its first
column. An ordinary click still dispatches the button action once.
The installed suite matched 5,281 replies across 124 fixtures in
all six APIs and passed the five rebuilt ABI 1.0 clients. The
all-feature check and 11 Ratatui-free dependency checks passed.
[Chromium verifier](../../../../tests/verify_browser.cjs)

At `04f5f0c`, the installed suite matched 5,281 replies across 124
fixtures in all six APIs. Fixed and inline PTYs verified that real
outside motion and release clear hover and that a later unmatched
release inside cannot activate the prior button. A native routing
test verified that a captured scrollbar follows the outside drag
and releases capture on mouse-up. The all-feature check, local
Chromium and optional terminal profiles, 11 Ratatui-free dependency
graphs, and five rebuilt ABI 1.0 clients passed.
[PTY verifier](../../../../tests/verify_transport.py) · [Native routing test](../../../../crates/termite/src/routing.rs)

At `7cc86a7`, the installed suite ran with Python 3.9.24 on
macOS 26.7 arm64. All six APIs matched 5,281 replies across 124
fixtures, including the installed capability check and five rebuilt
ABI 1.0 clients. The downloaded Python archive matched the published
SHA-256. [Python 3.9.24 distribution](https://github.com/astral-sh/python-build-standalone/releases/tag/20251028)

At `8ab0c55`, the installed Python, Go and Lua packages matched
all 63 names and bit values in the installed C header, including
dashboard and interaction documents. Each loaded mask matched the
same header. The archive-mode suite passed all 5,281 replies across
124 replays in six APIs and rebuilt all five legacy clients.
[Capability verifier](../../../../tests/verify_capabilities.py)

At `5ec8515`, all six installed APIs matched 5,281 replies across
124 replays. The attributed SVG case checks the wide continuation,
the concealed cell's logical attributes, and the exported document.
Chromium verified exact decoration colors and concealed backgrounds at
native resolution. The focused Rust tests, all-feature check, 11
Ratatui-free dependency graphs, local terminal profiles, and five
rebuilt ABI 1.0 clients passed.
[SVG evidence](catalog-evidence.md#svg-decoration-rasterization)

At `1d1d215`, all six installed APIs matched 5,277 replies across
124 replays. The 13 added alignment checkpoints show a mounted
multiline label grow on stylesheet reload, shrink after removal,
and grow and shrink again on hover transitions. They verify the
following label's position and pointer hit after reflow. All-feature
compilation, the 11 Ratatui-free dependency graphs, local terminal
and Chromium profiles, and five rebuilt ABI 1.0 clients passed.
[Content alignment replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L72)

At `cf76016`, all six installed APIs matched 5,264 replies across
124 replays. The 25 added text cases cover keyed static reflow, auto
width, paint-only and unchanged edits, and paragraph clipping and
wrapped offsets. Focused Rust tests, all-feature compilation, the
11 Ratatui-free dependency graphs, local terminal and Chromium
profiles, and the five rebuilt ABI 1.0 consumers passed.
[Static content and paragraph replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L47)

At `bebd0fe`, all six installed APIs matched 5,239 replies across
124 replays. The 39 new checkpoints exercise a log with fitting text
and with wide content, diagonal wheel handoff, preservation of a
vertical tail hold, and deliberate horizontal cropping. All 97
workspace tests, the bare-metal build, local Chromium, terminal
PTYs and the five rebuilt ABI 1.0 consumers passed. All 11 checked
dependency graphs exclude Ratatui.
[Log wheel replay](../../../../tests/fixtures/scroll-policy.ndjson#L128)

At `b0ce2df`, all six installed APIs matched 5,200 replies across
124 replays. The 42 new log checkpoints verify the newest entries
after shrinking, wheel and explicit scrolling, the per-write hold
override, animation completion in a resized viewport, and deferred
wrap and animation on reveal. The focused Rust tests, local terminal
PTYs, Chromium and all five rebuilt ABI 1.0 consumers passed.
[Log viewport replay](../../../../tests/fixtures/log-animated-scroll.ndjson#L43)

At `325f223`, all six installed APIs matched 5,158 replies across
124 replays. The 30 added tree checkpoints shrink a six-row tree
to two rows, reveal the last item, compare wheel and pointer hits,
retain a panned viewport under keyed replacement, and clamp the
offset after a second resize. Focused Rust checks, all-feature
compilation, Chromium, terminal PTYs, and five rebuilt ABI 1.0
clients passed locally. [Tree viewport replay](../../../../tests/fixtures/scroll-policy.ndjson#L98)

At `592eb2b`, all six installed APIs matched 5,128 replies across
124 replays. The 40 added wheel checkpoints cover list, tree,
Markdown, log and table handoff. They verify that an idle inner
viewport hands wheel input to its parent, that a table consumes
only the horizontal part of a diagonal event when its vertical
offset cannot move, and that a Markdown link selection survives
a wheel event consumed by the parent. The workspace and all-feature
Rust checks, Chromium, terminal PTYs and five rebuilt ABI 1.0
clients passed locally. [Collection wheel replay](../../../../tests/fixtures/scroll-policy.ndjson#L58)

At `dc3b542`, all six installed APIs matched 5,088 replies across
124 replays. The 24 added scroll checkpoints verify that a field
and a wrapped editor forward wheel input at their edges. An
unwrapped editor consumes the horizontal part of a diagonal event
and its enclosing region consumes the vertical part. An editor
emits a scroll outcome only on movement. The mounted Textual
probe also handed wheel input from a wrapped editor at its bottom
edge to its enclosing scroll region. The focused Rust tests,
all-feature compilation, terminal PTYs, Chromium, and compatible
ABI 1.0 clients passed locally.
[Editor wheel replay](../../../../tests/fixtures/scroll-policy.ndjson#L34) · [Pinned wheel routing](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L4777)

At `7a746c5`, all six installed APIs matched 5,064 replies across
124 replays. The 11 added checkpoints apply an ordered static
suggestion containing a wide glyph in a four-column field. The
field reveals its new caret, and undo restores the original visible
value and scroll bounds. The focused Rust tests, all-feature check,
Chromium, terminal PTYs and five rebuilt ABI 1.0 clients passed
locally. The [asynchronous provider design](design.md#proposed-field-completion-providers)
remains under review. [Field replay](../../../../tests/fixtures/editor-pointer-selection.ndjson#L46)

At `391fd30`, all six installed APIs matched 5,053 replies across
124 replays. The 18 new template checkpoints cover single-slot
deletion inside a required group, literal and later-slot retention,
the incomplete validation result, and restoration of the content
and caret on undo. The rebuilt ABI 1.0 clients and installed
terminal checks also passed. The [group keyboard proposal](design.md#proposed-template-group-commands)
remains open for review. [Template replay](../../../../tests/fixtures/input-template.ndjson#L105)

At `c3f6821`, all six installed APIs matched 5,035 replies across
124 replays. The 17 added template checkpoints verify that a
line-number setting leaves the template's pointer origin aligned
with its paint, including after a wide glyph. Clicking beyond the
stored value in an unfilled slot still addresses the insertion
point at the end. Twelve focused Rust tests, all-feature
compilation, Chromium, terminal PTYs and five rebuilt ABI 1.0
clients passed locally. [Template replay](../../../../tests/fixtures/input-template.ndjson#L88)

At `0aab1cb`, all six installed APIs matched 5,018 replies across
124 replays. The 17 added template checkpoints verify that a click
on a separator advances the caret to an editable slot. The reported
UTF-8 byte offset agrees with the painted caret after a wide glyph
and an accented character. Clicking the wide glyph's continuation
cell addresses its leading byte. A mounted Textual 8.2.8 probe also
advanced past the opening parenthesis and the closing punctuation.
Twelve focused Rust tests, all-feature compilation, Chromium,
terminal PTYs, and five rebuilt ABI 1.0 clients passed locally.
[Template replay](../../../../tests/fixtures/input-template.ndjson#L71) · [Pinned pointer handler](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_masked_input.py#L597)

At `d308561`, all six installed APIs matched 5,001 replies across
124 replays, including the deterministic SVG export. The rebuilt
ABI 1.0 clients, all-feature compilation, default and optional
terminal PTYs, and the 11 Ratatui-free dependency profiles passed.
[Shared SVG checks](../../../../tests/fixtures/transport.ndjson#L17)

At `c2b7380`, the live terminal verifier checked cyan on the same
wide glyph before enabling OSC 8 and while linked. It also checked
the attribute fallbacks while linked and after opt-out.
Termwiz used its default underline color and SGR 21 double underline
in both paint paths. Bold stayed active and the unsupported dim in
that combination and overline were omitted. The other terminal
adapters retained the full ANSI attributes. All six installed APIs
matched 5,001 replies across 124 replays, and the five rebuilt ABI
1.0 clients passed. [Terminal PTY verifier](../../../../tests/verify_transport.py)

At `c50c9a5`, all six installed APIs matched 5,001 replies across 124
replays. Five rebuilt ABI 1.0 clients, the default and optional terminal
PTY checks, all-feature compilation, and all 11 Ratatui-free dependency
profiles passed locally. The [Chromium run](#local-chromium-verification)
checks the updated browser blink behavior separately.

At `c1065b2`, the locked Rust 1.88 workspace suite across all targets
passed 97 tests on macOS 26.7 arm64. Two live-only PTY tests were
skipped by Cargo's test runner and passed through the separate
installed consumer verifier at `4cb5e00`. The commits have identical
runtime and test sources. The embedded consumer built for
`thumbv7em-none-eabihf`, and all three native alloc-only frame tests
passed in the workspace run. [Native frame tests](../../../../crates/termite/tests/alloc_profile.rs) · [Embedded example](../../../../examples/embedded) · [PTY runner](../../../../tests/verify-consumers.sh)

At `4cb5e00`, all six installed APIs matched 5,001 replies across 124
replays. The 12 added checkpoints verify that multi-select measures and
paints only the first line of each prompt. Clicking the continuation of
a wide first-row glyph toggles that item, and clicking the next visible
row toggles the item painted there. Five rebuilt ABI 1.0 clients, the
installed and optional terminal PTYs, all-feature compilation, Chromium
and browser-host checks, and 11 Ratatui-free dependency profiles passed
locally. [Choice viewport replay](../../../../tests/fixtures/choice-viewport.ndjson#L80)

At `58865f4`, all six installed APIs matched 4,989 replies across 124
replays. The 24 added checkpoints cover actions beneath explicit tooltips,
wide links beneath notifications, and popover stacking over the same cells.
The installed and optional fullscreen PTYs verified that OSC 8 output covers
only visible link glyphs. All-feature compilation, 18 focused Rust tests,
Chromium and browser-host checks, 11 Ratatui-free dependency graphs, and five
rebuilt ABI 1.0 clients passed locally. [Header fixture](../../../../tests/fixtures/header-action.ndjson#L74) · [Link fixture](../../../../tests/fixtures/standalone-link.ndjson#L29) · [PTY verifier](../../../../tests/verify_transport.py)

At `36aad7c`, all six installed APIs matched 4,965 replies across 124
replays. The 23 new [header overlay checkpoints](../../../../tests/fixtures/header-expansion.ndjson#L67)
verify that a popover can route a pointer event to its header owner
without triggering expansion, that mixed gestures cancel, and that a
transparent tooltip preserves ordinary title hits. Twelve focused Rust
tests, Chromium and browser-host checks, the installed PTYs, and five
ABI 1.0 clients passed locally.

At `689326c`, all six installed APIs matched 4,942 replies across 124
replays. The 29 added [pointer checks](../../../../tests/fixtures/pointer-defaults.ndjson#L73)
compare hit and cursor bounds after shrinking both viewport axes,
restoring a visible region, and clipping a popover to an active modal.
Twelve focused Rust tests, all-feature compilation, Chromium and
browser-host checks, the 11 Ratatui-free graphs, the installed PTY
suite, and five ABI 1.0 clients passed locally.

At `b3ea948`, Rust, C, C++, Python, Go and Lua matched 4,913 replies
each in 124 source-archive replays. The 24 added [drawing checks](../../../../tests/fixtures/drawing-markers.ndjson#L10)
cover wide attributed cells, ordered clearing, clipped resize, keyed
replacement and cursor bounds. The native custom-buffer test compared
both snapshot formats and cursor state with the shared drawing path.
The embedded build and nine focused lifecycle, message and reactive
tests passed on Rust 1.88. The current and legacy installed checks
used Go 1.24.13 on macOS arm64.

At `6fdaeae`, a detached checkout contained a deliberately failing
copy of the foundation verifier. Archive mode passed the current
client replays and all five ABI 1.0 clients using the verification
script in the selected archive. The legacy build still used the
historical client source, headers, and wrappers. The rerun used
Go 1.24.13 on macOS arm64.
[Installed runner](../../../../tests/verify-consumers.sh)

At `1a222cc`, the macOS arm64 source-archive suite passed with Go
1.24.13, a patch release in the version series configured in hosted CI.
All six consumers matched 4,889 replies each across 124 replays. The
live terminal checks and rebuilt ABI 1.0 clients also passed. A staged
workspace rerun at the same revision used Go 1.22.12 with automatic
toolchain upgrades disabled. It matched the same current-client replies
and passed the Go PTY checks. The staged run uses the working tree and
does not rebuild the legacy clients.
[Go version declaration](../../../../bindings/go/go.mod) ·
[Hosted toolchain configuration](../../../../.github/workflows/foundation.yml)

At `03200ae`, each of the six installed consumers matched 4,889
replies across 124 replays. The 22 added [modal boundary checks](../../../../tests/fixtures/stylesheet-opacity.ndjson#L25)
cover wide glyphs on both sides of a transparent modal, attribute and
target restoration, and normal erasure by an opaque modal. A separate
native check compared legacy and attributed snapshot bytes with the
uncovered frame across 192 transparent modal rectangles. Local checks
also passed for Chromium and the browser host, Crossterm and the optional
fullscreen adapters, the embedded build, the locked Rust workspace suite,
all-feature compilation and the 11 Ratatui-free dependency graphs.

At `2252a68`, Rust, C, C++, Python, Go and Lua each matched 4,867
replies across 124 replays. The 20 added [caption checks](../../../../tests/fixtures/border-captions.ndjson#L37)
verify CSS and span precedence, underline color on both cells of a wide
glyph, subtitle blink and overline overrides, absent hit targets and
attribute cleanup after clipping. Installed Crossterm PTY checks and
five rebuilt ABI 1.0 consumers also passed on macOS arm64.

At `0cdd3d4`, all six source-archive installs again matched 4,847 replies
across 124 replays, with five rebuilt ABI 1.0 clients passing against ABI
1.71. The [PTY verifier](../../../../tests/verify_transport.py) observed one
button action on left-button release in Crossterm, Termina, Termion, and
Termwiz fullscreen and in Crossterm's fixed and inline viewports. The
macOS arm64 run also passed the Chromium single-process and browser
protocol suites, the bare-metal build and three alloc-only host tests,
the all-feature workspace check, and the 11 Ratatui-free graphs with
Rust 1.88.

At `d20604f`, Rust, C, C++, Python, Go, and Lua each matched 4,847
replies across 124 replays. The 77 [button pointer checkpoints](../../../../tests/fixtures/button-pointer.ndjson)
cover focus, matching release, cancelled gestures, generation changes and
overlay routing. The Chromium client verified a single action on release,
and browser protocol checks passed. The installed Crossterm PTYs, five ABI
1.0 clients, and locked Rust workspace tests passed on macOS arm64 with
Rust 1.88.

At `62cbc59`, all six installed APIs matched 4,770 replies each across
123 replays. The 27 new [toggle selector checkpoints](../../../../tests/fixtures/stylesheet-states.ndjson#L65)
verify the disabled and focus-capable queries, painted and measured
state, suppressed activation, and keyed enablement. Installed terminal
profiles, five ABI 1.0 clients, 16 targeted Rust tests and the all-feature
workspace check passed on macOS arm64 with Rust 1.88.

At `5f3a963`, the installed suite matched 4,743 replies across 123
replays per API. Five new [trailing-space checks](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L42)
cover final-row overflow, whitespace-only and wide runs, normal word
breaks, and the absence of an action target on the generated ellipsis.
The installed terminal profiles, five ABI 1.0 clients, nine targeted
Rust tests, all-features check, and embedded build passed locally.

At `14ad227`, each installed API matched 4,738 replies across 123
replays. The 11 new [indentation checks](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L31)
cover clipped, ellipsized and folded text, measured row counts,
combining and wide glyphs, and visible action targets. The installed
terminal profiles, five ABI 1.0 clients, 15 targeted Rust tests,
all-features check, Chromium and browser host, and embedded build
passed on macOS arm64 with Rust 1.88.

At `157ba7e`, all six installed APIs matched 4,727 replies each
across 123 replays. The fullscreen, fixed, and inline PTYs and five
ABI 1.0 clients passed. The [PTY verifier](../../../../tests/verify_transport.py)
checks raw-mode local flags at startup and resume and logs the initial
and observed settings if exact restoration fails. All 128 follow-up
Python fullscreen cycles passed, and an injected flag mismatch confirmed
the diagnostic. The cause of the earlier one-off assertion remains
unconfirmed. The optional adapter PTYs, browser host, Chromium 145
single-process run, and embedded build also passed on macOS arm64.

At `1106b52`, each of the six installed APIs matched 4,727 replies
across 123 replays on macOS 26.7 arm64 with Rust 1.88. The 19 new
[display checkpoints](../../../../tests/fixtures/stylesheet-display.ndjson#L39)
cover `:empty` in queries and paint, child retention, conditional display,
and inactive panes. The first run failed Python's fullscreen restoration
assertion after all shared replays passed. A fresh run of the same archive
passed the entire suite, including that check, the two startup and
suspension probes, and the five ABI 1.0 clients. The locked workspace
passed 97 tests, the all-features check, and 11 Ratatui-free dependency
profiles.

At `e9cb115`, each of the six installed APIs matched 4,708 replies
across 123 replays on macOS 26.7 arm64 with Rust 1.88. The ten new
[visible sibling checkpoints](../../../../tests/fixtures/stylesheet-siblings.ndjson#L27)
cover sibling order, paint and visibility declarations based on parity.
The installed fullscreen, fixed and inline PTYs and five ABI 1.0
clients passed. The locked workspace suite passed 97 tests, and its
two PTY probes passed when run by the installed consumer suite. The
all-feature workspace check and 11 Ratatui-free dependency graphs passed.

At `7f9e0f9`, a fresh source archive passed the installed consumer suite
on macOS 26.7 arm64 using Rust 1.88, Go 1.27.4 and Lua 5.4.9. Each API
matched 4,698 expected replies across 123 shared replays. The installed
fullscreen PTYs, native inline and fixed PTYs, and five ABI 1.0 client
rebuilds also passed. The [consumer workflow](../../../../.github/workflows/foundation.yml)
includes strict OpenSpec and an all-feature workspace check. Actionlint
and both commands passed locally, along with the 11 Ratatui-free
dependency graphs. Hosted jobs remain pending for the parity candidate.

At `4949415`, all six installed consumers matched 4,698 replies each
across 123 replays. The 18 new [focus capability checkpoints](../../../../tests/fixtures/stylesheet-states.ndjson#L47)
verify disabled controls, custom recipient membership, layout changes
with focus unchanged and keyed replacement. The five ABI 1.0 clients,
installed terminal profiles, Chromium, browser host, optional terminal
backends, all-features check, embedded build and 11 Ratatui-free
dependency profiles passed.

At `b5ae9a0`, each of the six installed consumers matched 4,680 replies
across 123 shared replays. The [state replay](../../../../tests/fixtures/stylesheet-states.ndjson)
checks headless query and paint fallback. The [PTY verifier](../../../../tests/verify_transport.py)
checks inline matches and italic painting, inactive styles in fixed and
fullscreen modes, and query behavior while suspended. The five ABI 1.0
clients, Chromium, browser host, optional terminal backends, all
features, embedded build and 11 Ratatui-free dependency profiles passed.

At `5c72b11`, each of the six installed consumers matched 4,675
replies across 123 shared replays. The 14 new [relative sizing checkpoints](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L33)
match pinned Textual bounds for the tested parent-relative and viewport
units, minimum and maximum dimensions, resize and hit mapping. The
installed terminal and five ABI 1.0 clients passed. The fixture commit
changed no runtime code. [Sizing audit](catalog-evidence.md#relative-sizing-and-cell-rounding)

At `7e48dac`, all six installed consumers matched 4,661 replies each
across 123 shared replays. The 79 [choice viewport checkpoints](../../../../tests/fixtures/choice-viewport.ndjson)
verify enabled cursor reveal, resize, wheel panning, click mapping,
disabled pointer hints and inert padding in constrained choice controls.
The pinned Textual OptionList also scrolled from rows A/B to B/C when
Down skipped disabled option B. The installed terminal suites, five
ABI 1.0 clients, 97 workspace tests, Chromium, browser host, optional
terminal backends, all features, embedded build and 11 Ratatui-free
dependency profiles passed locally.

At `0ff37ec`, all six installed consumers matched 4,582 replies each
across 122 shared replays. The 55 [select dismissal checkpoints](../../../../tests/fixtures/select-dismissal.ndjson)
verify Escape, Tab, programmatic blur, pointer focus transfer, committed
selection, cursor restoration, layout reflow and event routing. The
installed terminals and five ABI 1.0 clients passed. The 97 workspace
tests, Chromium, browser host, three optional terminal backends,
all-features check, embedded build and 11 Ratatui-free graphs passed.

At `0fd68d0`, six installed consumers each matched 4,527 replies across
121 shared replays and passed the live PTY suite. The [editor replay](../../../../tests/fixtures/editor-soft-wrap.ndjson#L82)
matched the pinned Textual caret sequence across a wide grapheme and a
short row. It also checked selection extension and the reset after Home.
Five ABI 1.0 clients passed against ABI 1.71. Chromium, the browser host,
optional terminal backends, the embedded build, all features, and the
11 Ratatui-free dependency profiles passed.

At `ba6fc02`, six installed consumers each matched 4,489 replies across
121 shared replays. All 81 [soft-wrap and JSON editing checkpoints](../../../../tests/fixtures/editor-soft-wrap.ndjson)
passed. They cover a gutter hidden at five columns, restoration of the
complete number 10 on resize, selection at both widths, and JSON colors
through editing and undo. Five ABI 1.0 clients passed against ABI 1.71.
Terminal PTYs, Chromium, the browser host, the embedded build, all
features, and the 11 Ratatui-free dependency profiles passed.

At `48040cf`, six installed consumers each matched 4,451 replies across
121 shared replays and passed fullscreen text-effect PTYs. The native
fixed and inline viewports passed the same checks. Five legacy clients
passed against ABI 1.71. Local Chromium checked conceal without width
loss, both blink periods, reduced-motion fallback, and attributed frame
equality with headless Rust. The Termina, Termion, and Termwiz fullscreen PTY checks
verified attribute transitions and restoration. The
[display profile table](../../../../docs/transport-protocol.md#text-attributes-by-profile)
records the Termwiz intensity, overline, and underline-color fallbacks.
The locked workspace all-target suite passed 97 tests. The
SVG and alloc-profile checks, embedded build, all-features check, and
11 Ratatui-free dependency profiles also passed.

At `8e36ee0`, six independently installed consumers each matched 4,451
expected replies across 121 replays on macOS 26.7 arm64 with Rust 1.88.
All 55 [footer palette checkpoints](../../../../tests/fixtures/footer-palette.ndjson)
passed. The native workspace opened the palette from the pinned entry
under enhanced input reporting and restored terminal modes in both input
modes. Local Chromium, the browser host, three optional terminal adapters,
the embedded build, the all-features check, and all 11 Ratatui-free
dependency profiles passed. The locked workspace all-target suite passed
97 tests, with both PTY probes run separately by the installed suite.
The first installed run failed a fixed-viewport terminal restoration
assertion. The assertion passed in 65 isolated runs and on the full
installed-suite retry. Five ABI 1.0 clients passed against ABI 1.71.

At `420543c`, six independently installed consumers each matched 4,396
expected replies across 120 replays on macOS 26.7 arm64 with Rust 1.88.
All 54 [footer group checkpoints](../../../../tests/fixtures/footer-groups.ndjson)
passed. Chromium verified that a grouped shortcut dispatched its
individual action after scrolling. Five ABI 1.0 clients passed against
ABI 1.70. The browser host, optional terminal adapters, embedded build,
all-features check and all 11 Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 96 tests, and both PTY
probes passed separately in the installed suite.

At `c4687b5`, six independently installed consumers each matched 4,342
expected replies across 119 replays on macOS 26.7 arm64 with Rust 1.88.
All 73 [header action checkpoints](../../../../tests/fixtures/header-action.ndjson)
passed. The live workspace opened its command palette by clicking the
header and selected a filtered result. Five ABI 1.0 clients passed
against ABI 1.69. Local Chromium, the browser host, optional terminal
adapters, the embedded build, the all-features check, and all 11
Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 95 tests, and the
installed suite separately passed both PTY probes.

At `c75f8e3`, six independently installed consumers each matched 4,269
expected replies across 118 replays on macOS 26.7 arm64 with Rust 1.88.
All 48 [footer presentation checkpoints](../../../../tests/fixtures/footer-presentation.ndjson)
passed. Chromium verified compact shortcut styling and deduplication.
Five ABI 1.0 clients passed against ABI 1.68. The browser host, optional
terminal adapters, embedded build, all-features check and all 11
Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 94 tests. The installed
suite separately passed both PTY probes.

At `24a1eeb`, six independently installed consumers each matched 4,221
expected replies across 117 replays on macOS 26.7 arm64 with Rust 1.88.
All 73 [footer animation checkpoints](../../../../tests/fixtures/footer-animation.ndjson)
passed. Chromium verified wheel scrolling with animation enabled and
activation of the revealed binding. Five ABI 1.0 clients passed against
ABI 1.67. The browser host, optional terminal adapters, embedded build,
all-features check and all 11 Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 94 tests. Both separate
PTY probes passed in the installed suite.

At `260755a`, six independently installed consumers each matched 4,148
expected replies across 116 replays on macOS 26.7 arm64 with Rust 1.88.
All 66 [header expansion checkpoints](../../../../tests/fixtures/header-expansion.ndjson)
passed. Chromium verified expansion and collapse through pointer input.
Five ABI 1.0 clients passed against ABI 1.66. The locked workspace
all-target suite passed 94 tests and both separate PTY probes passed.
The all-features check, browser host, optional terminal adapters,
embedded build and all 11 Ratatui-free dependency profiles passed.
The first source-archive run stopped during the Go live resize probe.
A retry on the same commit and build settings passed the full suite.

At `ac12f9d`, six independently installed consumers each matched 4,082
expected replies across 115 replays on macOS 26.7 arm64 with Rust 1.88.
All 54 [footer scroll checkpoints](../../../../tests/fixtures/footer-scroll.ndjson)
passed. Chromium also verified a wheel event and binding activation
after the footer scrolled. Five ABI 1.0 clients passed against ABI 1.65.
The locked workspace all-target suite passed 94 tests. Both PTY probes
passed separately in the installed suite. The browser host check, local
terminal adapters, embedded build, all-features check and all 11
Ratatui-free dependency profiles passed.

At `e1d2c4b`, six independently installed consumers each matched 4,028
expected replies across 114 replays on macOS 26.7 arm64 with Rust 1.88.
All 53 [screen title checkpoints](../../../../tests/fixtures/screen-titles.ndjson)
passed. The Python and Lua version accessors reported support for ABI
1.64, and all five ABI 1.0 clients passed against the candidate.
The locked workspace all-target suite passed 94 tests. Both PTY probes
passed separately in the installed suite. Browser host and single-process
Chromium, Crossterm and optional terminal adapters, all features, the
embedded build and all 11 Ratatui-free dependency profiles passed.

At `729509c`, six independently installed consumers each matched 3,975
expected replies across 113 replays on macOS 26.7 arm64 with Rust 1.88.
All 53 [header and footer checkpoints](../../../../tests/fixtures/footer-actions.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.63. The browser replay
at `a04a038` additionally exercised footer pointer hints and activation.
Chromium in single-process mode, the browser host, Crossterm and optional
adapter PTYs, the embedded build, the all-features check, and all 11
Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 93 tests. The installed
suite separately passed both PTY probes.

At `3226586`, six independently installed consumers each matched 3,922
expected replies across 112 replays on macOS 26.7 arm64 with Rust 1.88.
The archive build disabled debug information and incremental compilation.
All 26 [sparkline checkpoints](../../../../tests/fixtures/sparkline-presentation.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.62. The local Chromium
single-process replay, browser host, Crossterm and optional-adapter PTYs,
embedded build, all-features check, and all 11 Ratatui-free dependency
profiles passed.
The locked workspace all-target suite passed 93 tests. Its two PTY
probes passed separately through the installed suite.

At `e91476a`, six independently installed consumers each matched 3,896
expected replies across 111 replays on macOS 26.7 arm64 with Rust 1.88.
All nine [drawing marker checkpoints](../../../../tests/fixtures/drawing-markers.ndjson)
passed, including the eight Braille positions, full occupancy, cell
replacement, clipping and the effect of resize on map projection.
The five ABI 1.0 clients and the installed terminal lifecycle checks passed.

At `4183c55`, six independently installed consumers each matched 3,887
expected replies across 110 replays on macOS 26.7 arm64 with Rust 1.88.
All 33 [chart and gauge checkpoints](../../../../tests/fixtures/chart-and-gauge.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.61. Local Crossterm and
optional-adapter PTYs, the browser-host protocol, the embedded build, the
all-features check, and all 11 Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 92 tests. The installed
suite separately passed the startup-failure and scoped-suspension PTY probes.

At `7ba6cff`, six independently installed consumers each matched 3,854
expected replies across 109 replays on macOS 26.7 arm64 with Rust 1.88.
All 35 [calendar presentation checkpoints](../../../../tests/fixtures/calendar-presentation.ndjson)
passed. They exercise both optional headers, date style precedence, compact
four-, five-, and six-week grids, navigation by adjacent date, and supported
date bounds. Five ABI 1.0 clients passed against ABI 1.60. Local Crossterm and
optional-adapter PTYs, the browser-host protocol, the embedded build, the
all-features check, and all 11 Ratatui-free dependency profiles passed.
The locked workspace all-target suite passed 91 tests. Its two separately
run PTY probes passed through the installed suite.

At `c256e98`, six independently installed consumers each matched 3,819
expected replies across 108 replays on macOS 26.7 arm64 with Rust 1.88.
All 20 [calendar event checkpoints](../../../../tests/fixtures/calendar-events.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.59. The local Crossterm and
optional-adapter PTYs, browser-host protocol, embedded build, all-features
check, and all 11 Ratatui-free dependency profiles passed. The locked workspace
all-target suite passed 91 tests. Its two PTY probes passed through the
installed suite.

At `1c9d6c2`, six independently installed consumers each matched 3,799
expected replies across 107 replays on macOS 26.7 arm64 with Rust 1.88.
All 28 [standalone link checkpoints](../../../../tests/fixtures/standalone-link.ndjson)
passed. The Crossterm and optional terminal PTYs verified OSC 8 opt-in,
style transitions between adjacent linked glyphs, a wide glyph, and style
retention after opt-out. Five ABI 1.0 clients passed against ABI 1.58. The
90-test workspace suite, two separately executed PTY probes, all-features
check, browser-host protocol, embedded build, and all 11 Ratatui-free
dependency profiles passed.

At `e586031`, six independently installed consumers each matched 3,771
expected replies across 106 replays on macOS 26.7 arm64 with Rust 1.88.
All 42 [list viewport checkpoints](../../../../tests/fixtures/list-viewport.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.58. Crossterm and optional
terminal PTYs, the browser-host protocol, the embedded build, and the
all-features check passed. The locked workspace all-target suite passed 90
tests. Its two PTY probes ran through the installed suite. The 11 dependency
profiles remained free of Ratatui.

At `974f98e`, six independently installed consumers each matched 3,729
expected replies across 105 replays on macOS 26.7 arm64 with Rust 1.88.
All 38 [tab strip checkpoints](../../../../tests/fixtures/tab-strip.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.58. The Crossterm and
optional terminal PTYs, browser-host protocol, embedded build, focused Rust
and FFI tests, and all-features check passed.

At `4b8d2fa`, six independently installed consumers each matched 3,691
expected replies across 104 replays on macOS 26.7 arm64 with Rust 1.88.
All 21 [table attribute checkpoints](../../../../tests/fixtures/data-table-text-attributes.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.57. Crossterm and optional
terminal PTYs, the browser-host protocol, the embedded build, focused native
tests, and the all-features check passed.

At `533a63b`, six independently installed consumers each matched 3,670
expected replies across 103 replays on macOS 26.7 arm64 with Rust 1.88.
All 26 [RichLog attribute checkpoints](../../../../tests/fixtures/log-attributes.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.57. The local Crossterm
and optional-adapter PTYs, browser-host protocol, embedded build, focused
Rust tests and all-features check passed. All 11 dependency profiles
remained free of Ratatui packages.

At `3da481e`, six independently installed consumers each matched 3,644
expected replies across 102 replays on macOS 26.7 arm64 with Rust 1.88.
All 21 [Markdown attribute checkpoints](../../../../tests/fixtures/markdown-attributes.ndjson)
and 13 [stylesheet inheritance checkpoints](../../../../tests/fixtures/stylesheet-text-inheritance.ndjson)
passed. Five ABI 1.0 clients passed against ABI 1.57. Crossterm and the
three optional fullscreen PTY suites, the browser host protocol, the
embedded build, focused Rust tests, and the all-features check passed.

At `e03de73`, six independently installed consumers each matched 3,610
expected replies across 100 replays on macOS 26.7 arm64 with Rust 1.88.
The [inline attribute replay](../../../../tests/fixtures/inline-text-attributes.ndjson)
passed all 20 checkpoints. Five ABI 1.0 clients passed against ABI 1.57.
Crossterm fullscreen, fixed and inline PTYs and the three optional
fullscreen adapters verified italic add and clear with unchanged legacy
snapshot bytes. The alloc-only embedded build, focused Rust and FFI tests,
and dependency verifier for all 11 profiles passed.

At `cb5d265`, six independently installed consumers each matched 3,590
expected replies across 99 replays on macOS 26.7 arm64 with Rust 1.88.
The [attributed snapshot replay](../../../../tests/fixtures/stylesheet-text-attributes.ndjson)
passed all 11 checkpoints, including exact legacy and attributed bytes.
Five ABI 1.0 clients passed against ABI 1.56, as did the Crossterm and
optional fullscreen PTY suites. Focused Rust tests passed for the
stylesheet cascade, SVG export, and the C two-pass snapshot routine.
The browser host served attributed frames and passed protocol checks.
The local Chromium process exited during Mach port registration before
page load, so browser rendering still needs the hosted Ubuntu run.

At `6bcb486`, six independently installed consumers each matched 3,579
expected replies across 98 replays on macOS 26.7 arm64 with Rust 1.88.
All 19 semantic theme paint checkpoints passed. Live Crossterm and five
ABI 1.0 client checks passed against ABI 1.55. Locked workspace tests and
the Rust 1.88 all-features check also passed. Termina, Termion and
Termwiz PTYs passed, as did browser host origin and protocol checks,
the embedded build for `thumbv7em-none-eabihf`, and three host-side
alloc-only equivalence tests. Cargo manifests, the lockfile, and the
all-feature, all-target workspace graph contained no Ratatui packages.

At `2a5e366`, six independently installed consumers each matched 3,560
expected replies across 97 replays on macOS 26.7 arm64 with Rust 1.88.
All 27 theme derivative checkpoints passed. Live Crossterm and five
ABI 1.0 client checks passed against ABI 1.55. Locked workspace tests
and the Rust 1.88 all-features check passed.

At `5324f0b`, six independently installed consumers each matched 3,533
expected replies across 96 replays on macOS 26.7 arm64 with Rust 1.88.
All 34 collapsed border checkpoints passed. Live Crossterm and five
ABI 1.0 client checks passed against ABI 1.55. Locked workspace tests,
the Rust 1.88 all-features check, optional fullscreen adapter PTYs,
the embedded build, three alloc-only equivalence tests, and browser
host origin and protocol checks passed.

At `308fec8`, six independently installed consumers each matched 3,499
expected replies across 95 replays on macOS 26.7 arm64 with Rust 1.88.
All 15 specialized edge color checkpoints passed. Live Crossterm
and five ABI 1.0 client checks passed against ABI 1.55. Locked workspace
tests and the Rust 1.88 all-features check passed.

At `f91476f`, six independently installed consumers each matched 3,484
expected replies across 94 replays on macOS 26.7 arm64 with Rust 1.88.
All 21 border and outline shorthand checkpoints passed. Live Crossterm
and five ABI 1.0 client checks passed against ABI 1.55. Locked workspace
tests and the Rust 1.88 all-features check passed.

At `349702b`, six independently installed consumers each matched 3,463
expected replies across 93 replays on macOS 26.7 arm64 with Rust 1.88.
All 59 animated table reveal checkpoints passed. The ABI 1.55 library
passed live Crossterm checks and five ABI 1.0 client checks. Locked
workspace tests and the Rust 1.88 all-features check passed.

At `3251866`, six independently installed consumers each matched 3,404
expected replies across 92 replays on macOS 26.7 arm64 with Rust 1.88.
All 61 pointer activation checkpoints passed. The ABI 1.54 library
passed the live Crossterm and five ABI 1.0 client checks. Locked workspace
tests, the Rust 1.88 all-features check, optional fullscreen adapter PTYs,
the embedded build and three alloc-only equivalence tests, and browser
host origin and protocol checks passed.

At `1682a2f`, six independently installed consumers each matched 3,343
expected replies across 91 replays on macOS 26.7 arm64 with Rust 1.88.
All 44 programmatic cursor movement checkpoints passed. The ABI 1.53
library passed the live Crossterm and five ABI 1.0 client checks.
Locked workspace tests and the Rust 1.88 all-features check passed.

At `c63ee36`, six independently installed consumers each matched 3,299
expected replies across 90 replays on macOS 26.7 arm64 with Rust 1.88.
All 23 cursor styling checkpoints passed. The ABI 1.52 library also
passed the live Crossterm and five ABI 1.0 client checks. Locked workspace
tests and the Rust 1.88 all-features check passed.

At `9e86ee3`, six independently installed consumers each matched 3,276
expected replies across 89 replays on macOS 26.7 arm64 with Rust 1.88.
All 72 table hover checkpoints passed, including light and dark themes.
The suite also passed the live Crossterm and ABI 1.0 client checks.
Locked workspace tests and the Rust 1.88 all-features check passed.

At `c0f70d2`, the six independently installed consumers each matched
3,204 expected replies across 88 replays on macOS 26.7 arm64 with Rust 1.88.
All 43 table cell geometry checkpoints passed. The ABI 1.51 library also
passed the live Crossterm and five ABI 1.0 client checks. Locked workspace
tests and the Rust 1.88 all-features check passed.

At `830b566`, the six independently installed consumers each matched
3,161 expected replies across 87 replays on macOS 26.7 arm64 with Rust 1.88.
All 56 table cursor navigation checkpoints passed. The suite also passed
the live Crossterm and ABI 1.0 client checks. With Rust 1.88, the same runtime
passed the all-features workspace check, optional fullscreen adapter PTYs,
the embedded build and three alloc-only equivalence tests, and browser
host origin and protocol checks.

At `c5f6bf4`, six independently installed consumers each matched 3,105
expected replies across 86 shared replays on macOS 26.7 arm64 with Rust
1.88, including all 24 grid span sizing checkpoints. The counter, dashboard,
terminal and ABI 1.0 compatibility checks passed against ABI 1.50.
The locked workspace tests and Rust 1.88 workspace all-target, all-feature
check also passed.

At `918fe93`, all six independently installed consumers passed 2,389
expected replies across 63 shared replays on macOS 26.7 arm64 with Rust
1.88. The full suite also passed the counter, dashboard, live PTYs and
all five legacy clients against ABI 1.29. See the [support matrix](../../../../docs/support-matrix.md)
for the tested profiles and case links.

The full consumer suite passed from the source archive of `25e013d` on
macOS 26.7 arm64 with Rust 1.88, Go 1.27.4, and Lua 5.4.9. All six
consumers passed 2,192 expected replies each across 57 shared fixtures,
as well as the separate foundation counter, dashboard contract, ABI probes,
and live terminal checks. Rust built as an independent Cargo project. C,
C++, and Go linked against the install prefix, Python imported from an
isolated virtual environment, and Lua loaded its module and authoring
helper from the prefix. The runner removed Cargo's build directory before
executing the clients. These results cover the source-archive installation
path. Final hosted runs are pending.

All six counter clients passed the exact action and styled-frame checks on macOS arm64 using a source archive of `71f14fd`. The shared library was built from the extracted archive with Cargo offline and locked. The archive, installation prefix and consumer working directory were separate. This verifies the paths below for the example. The release still needs to exercise the complete conformance suite using its declared distribution artifacts on both hosted targets.

| API | Verified installation or dependency path | Release check |
| --- | --- | --- |
| Rust | Independent Cargo project consumed the extracted runtime by path and resolved dependencies offline | Exercise the declared release source. The runtime and rendering crates currently set `publish = false` |
| C | C11 compiler linked the installed library and used the public header from the separate prefix | Verify the final headers and linker instructions on both hosted targets |
| C++ | C++20 compiler used the installed wrapper headers and linked the same shared library | Exercise the authoring wrapper from the final layout |
| Python | Fresh virtual environment imported the manually copied package and native library from site-packages | Exercise the declared Python distribution and import path with the full fixtures |
| Go | Separate Go module built offline via a local replacement, with cgo pointing at the installed headers and native library | Exercise the versioned release inputs and the documented cgo setup |
| Lua | Lua 5.4 loaded the compiled module from the prefix via `LUA_CPATH` | Exercise the authored module layout, helper discovery and the full fixtures |

### Documented source installation

The [source installation guide](../../../../docs/install.md) treats a
selected Git archive as the common input for the runtime, library,
headers, and bindings. All of its shell blocks ran against
`bbdb382` on macOS 26.7 arm64, with Rust 1.88, Go 1.24.13 and
Lua 5.4.9. The scratch path contained spaces. Each counter emitted
the same 14 lines, including exact styled frames, action outcomes,
resize, and quit. The run cleared inherited library and Python path
overrides.

On the same commit, the archive-mode suite used spaced install
prefixes for both current and legacy clients. All six installed
APIs matched 5,277 replies across 124 replays. Current and ABI 1.0
foreign clients passed the separate lifecycle and restoration checks.
Hosted Ubuntu 24.04 and macOS 15 runs remain pending.

### Loading the original library

The reverse pairing was probed on macOS 26.7 arm64 with the
current sources at `7cc86a7`. The library was built with Rust 1.88
from the original ABI 1.0 archive at `8a1fe87`. The current C, C++
and Python counters each produced the expected 14 action and frame
replies. C and C++ used only the original counter symbols.
The Python binding reported ABI `0x00010000` and a zero capability
mask. Dashboard and transport-option requests raised the expected
unavailable-operation errors.

The current Go and Lua clients failed to link to that original
library because it does not export `termite_capabilities`,
`termite_open_with_options`, `termite_runtime`, or
`termite_runtime_reply`. This records the boundary for newer
bindings loading older libraries. The supported ABI 1.0 client
direction uses the original bindings with the newer library and is
tested by the archive-mode suite.
[Original C header](https://github.com/vanedaltro/termite/blob/8a1fe877226a322fd0f538199b5d2c310c087dcc/crates/termite-ffi/include/termite.h)
