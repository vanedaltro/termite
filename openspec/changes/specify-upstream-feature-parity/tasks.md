## 1. Review the coverage contract

- [ ] 1.1 Review the pinned feature inventory, architecture and scenarios. Confirm the supported platform and runtime profiles. [Maintainer review](design.md#maintainer-review)
- [x] 1.2 Accept and implement the foundation change before exposing dependent features. [Foundation verification](../archive/2026-11-27-establish-termite-foundation/tasks.md)
- [x] 1.3 Plan focused implementation changes and preserve a link from each inventory entry to its acceptance fixtures. [Sequencing](design.md#milestone-6-implementation-and-verification) · [Inventory acceptance links](feature-inventory.md) · [Traceability audit](release-audit.md#inventory-acceptance-traceability)
- [ ] 1.4 Reconcile the inventory against Textual 8.2.8's terminal UI documentation and built-in exports. Add any omitted observable behaviors and link each to an implementation task and release case.
  - [x] Compare pinned click timing, cell and button changes, canceled gestures, maximize eligibility, focus, resize and restoration. [Click probe](catalog-evidence.md#consecutive-clicks-and-canceled-gestures) · [Maximize probe](catalog-evidence.md#screen-maximize-and-restore)
  - [x] Review the [click chain design](design.md#proposed-click-chains), then implement and verify it across installed APIs and live pointer input. [Click chain replay](../../../tests/fixtures/click-chains.ndjson) · [Native routing tests](../../../crates/termite/tests/input_routing.rs) · [Verification](release-audit.md#click-chains-in-abi-179)
  - [x] Review the [maximize and restore design](design.md#proposed-screen-maximize-and-restore), then implement and verify it across installed APIs and display profiles. [Maximize replay](../../../tests/fixtures/screen-maximize.ndjson) · [Native maximize tests](../../../crates/termite/tests/maximize.rs) · [Verification](release-audit.md#screen-maximize-and-restore-in-abi-180)
  - [x] Compare pinned split Markdown fragments and cross-widget clipboard order, including soft wrapping and retained scroll. [Stream probe](catalog-evidence.md#streamed-markdown-and-split-inline-markup) · [Selection probe](catalog-evidence.md#cross-widget-selection-and-copy)
  - [x] Review the [incremental Markdown design](design.md#proposed-incremental-markdown), then implement and verify it across the installed APIs. [Markdown stream replay](../../../tests/fixtures/markdown-stream.ndjson) · [Native stream tests](../../../crates/termite/tests/markdown_stream.rs) · [Verification](release-audit.md#incremental-markdown-in-abi-181)
  - [x] Review the [cross-widget selection design](design.md#proposed-cross-widget-selection-and-copy), then implement and verify it across installed APIs and live input. [Selection replay](../../../tests/fixtures/cross-widget-selection.ndjson) · [Native selection tests](../../../crates/termite/tests/text_selection.rs) · [Verification](release-audit.md#cross-widget-selection-and-copy-in-abi-183)
  - [x] Cross-check all 42 pinned public widget exports against the named evidence table. [Widget cases](catalog-evidence.md#widget-cases)
  - [x] Measure automatic tooltip delay, inherited content, live updates and edge placement. [Tooltip probe](catalog-evidence.md#tooltip-hover-behavior)
  - [x] Review the [automatic tooltip design](design.md#proposed-automatic-hover-tooltips), then implement and verify the lifecycle across installed APIs and displays. [Tooltip lifecycle](../../../tests/fixtures/tooltip-lifecycle.ndjson), [tooltip placement](../../../tests/fixtures/tooltip-placement.ndjson), [native tooltip tests](../../../crates/termite/tests/tooltips.rs), [release audit](release-audit.md#automatic-hover-tooltips-in-abi-184)
  - [x] Preserve underlying inline hit targets under explicit transparent overlays without exporting hyperlinks on overlay glyphs. [Tooltip routing audit](catalog-evidence.md#tooltip-hover-behavior)
  - [x] Measure pinned Toast stacking, expiry, action handling, clear-all, and modal behavior. [Notification probe](catalog-evidence.md#application-notification-lifecycle)
  - [x] Review the [timed notification design](design.md#proposed-timed-notifications), then implement and verify it across installed APIs and display profiles. [ABI 1.82 evidence](release-audit.md#timed-notifications-in-abi-182) · [Notification replay](../../../tests/fixtures/notifications.ndjson) · [Native tests](../../../crates/termite/tests/notifications.rs)
  - [x] Compare namespace headings, aliases, inline binding help, and panel scroll behavior against mounted KeyPanel and HelpPanel. [Binding table probe](catalog-evidence.md#key-panel-binding-tables)
  - [ ] Review the [binding table design](design.md#proposed-key-and-help-binding-tables), then implement and verify panel rendering, scoped registration metadata, availability, and scrolling across installed APIs.
  - [x] Verify that ordinary Button clicks use the keyboard action and that cancelled gestures do not activate the button. [Button replay](../../../tests/fixtures/button-pointer.ndjson) · [Chromium verifier](../../../tests/verify_browser.cjs)
  - [x] Compare the 65 documented style properties and all 103 pinned declaration handlers against the Termite parser. Record supported names separately from verified behavior. [Declaration reconciliation](catalog-evidence.md#stylesheet-declaration-reconciliation)
  - [x] Observe pinned stylesheet transition sampling, delay, reversal, reduced motion and discrete declarations. [Mounted transition probes](catalog-evidence.md#stylesheet-triggered-transitions)
  - [ ] Review the [stylesheet transition design](design.md#proposed-stylesheet-transitions), then implement and verify cascade-triggered motion across installed APIs and display profiles.
  - [x] Compare pinned line padding behavior across width, alignment, nowrap, and intrinsic measurement. [Mounted probes](catalog-evidence.md#stylesheet-line-padding)
  - [x] Review the [line padding design](design.md#proposed-stylesheet-line-padding), then implement and verify line padding across installed APIs. [Consumer evidence](release-audit.md#stylesheet-line-padding)
  - [x] Reconcile the 19 pinned pseudo-class names and verify inline query and paint behavior in terminal PTYs and headless replays. [Selector reconciliation](catalog-evidence.md#pseudo-class-reconciliation)
  - [x] Verify `:can-focus` for disabled controls and registered text recipients, including geometry updates and generation cleanup. [State replay](../../../tests/fixtures/stylesheet-states.ndjson)
  - [x] Verify disabled checkbox and switch selectors, geometry, activation and keyed enablement. [Toggle selector replay](../../../tests/fixtures/stylesheet-states.ndjson#L65)
  - [x] Verify visible parity independently of displayed sibling order, including query and paint behavior after stylesheet reload. [Sibling replay](../../../tests/fixtures/stylesheet-siblings.ndjson#L27)
  - [x] Verify `:empty` against displayed child counts, including hidden visibility, excluded children and inactive panes. [Display replay](../../../tests/fixtures/stylesheet-display.ndjson#L39)
  - [x] Compare pinned `:ansi` and `:nocolor` query states and filter output for all four combinations, including empty and nonempty `NO_COLOR`. [Selector reconciliation](catalog-evidence.md#pseudo-class-reconciliation)
  - [x] Reconcile the pinned guides, event and API pages, containers, built-in actions, default bindings and system commands with the inventory. Classify each behavior as mapped, host-owned or omitted. [Documentation reconciliation](catalog-evidence.md#documentation-and-export-reconciliation)
  - [x] Review the [terminal color policy design](design.md#proposed-terminal-color-policies) before implementing the session policy, shared operation, selectors, and final frame conversion. [Color policy replay](../../../tests/fixtures/color-policy.ndjson) · [Native color policy tests](../../../crates/termite/tests/color_policy.rs) · [Verification](release-audit.md#terminal-color-policies-in-abi-191)
  - [x] Verify policy changes, malformed requests, display depth fallbacks, both snapshot formats, and the terminal and export profiles through the installed APIs. [Color policy replay](../../../tests/fixtures/color-policy.ndjson) · [Live PTY check](../../../tests/verify_transport.py) · [Verification](release-audit.md#terminal-color-policies-in-abi-191)

## 2. Extend the runtime and compositor

- [ ] 2.1 Implement component lifecycle, queries, actions, reactive updates, timers and worker cancellation.
  - [x] Request paint, layout and host recomposition explicitly or from watchers while retaining distinct actions. [Shared reactive refresh replay](../../../tests/fixtures/reactive-refresh.ndjson)
  - [x] Verify coalescing, phase-preserving skipping, and catch-up for overdue timers. [Shared missed-tick replay](../../../tests/fixtures/timer-missed-ticks.ndjson)
  - [x] Inspect named timers and optional tick details across pause, reset, skipped slots, completion, and unmount. [Shared timer diagnostic replay](../../../tests/fixtures/timer-diagnostics.ndjson)
  - [x] Verify pending, running and terminal worker states, deferred start and owner-scoped notifications. [Shared worker state replay](../../../tests/fixtures/worker-states.ndjson)
  - [x] Verify lifecycle and query order, selector lists, scoped descendants, breadth-first lookup, and remount generations. [Shared component replay](../../../tests/fixtures/component-queries.ndjson)
  - [x] Expose a shared session subtitle and update measured headers across screen changes. [Shared subtitle replay](../../../tests/fixtures/session-subtitle.ndjson)
  - [x] Suspend and resume live terminal modes with a retained view and verify transitions in a PTY. [Transport verification](../../../tests/verify_transport.py)
  - [x] Route captured stdout and stderr into mounted logs through the shared document API and thread-safe native senders. [Shared output replay](../../../tests/fixtures/application-output.ndjson)
  - [x] Measure pinned Textual stream capture, write boundaries, subscriber fan-out, scope and stream restoration. [Capture probe](release-audit.md#captured-print-and-stream-routing)
  - [x] Review the [output subscription design](design.md#proposed-application-output-subscriptions), then implement and verify stream filters, host capture and generation-safe delivery. [Output subscriptions replay](../../../tests/fixtures/output-subscriptions.ndjson), [native output tests](../../../crates/termite/tests/application_output.rs), [Python capture check](../../../tests/verify_workspace.py), [release audit](release-audit.md#application-output-subscriptions-in-abi-185)
  - [x] Measure pinned clipboard export, local fallback and terminal bell through a recording driver. [Terminal effects probe](release-audit.md#clipboard-export-and-terminal-bell)
  - [x] Review the [clipboard export and bell design](design.md#proposed-clipboard-export-and-terminal-bell), then verify explicit transport effects and fallback across the supported profiles. [Clipboard and bell replay](../../../tests/fixtures/clipboard-bell.ndjson), [native effect tests](../../../crates/termite/tests/clipboard_bell.rs), [PTY verifier](../../../tests/verify_transport.py), [Chromium verifier](../../../tests/verify_browser.cjs), [release audit](release-audit.md#clipboard-export-and-terminal-bell-in-abi-186)
  - [x] Expose initially paused timers, finite intervals, and pause, resume, and reset operations with generation-scoped cleanup. [Shared timer replay](../../../tests/fixtures/timer-control.ndjson)
  - [x] Manage nonexclusive and exclusive worker groups, list active tickets, and cancel workers by group or owner. [Shared worker replay](../../../tests/fixtures/worker-groups.ndjson)
  - [x] Report known and indeterminate worker progress from hosts and native threads and reject updates after completion or cancellation. [Shared progress replay](../../../tests/fixtures/worker-progress.ndjson)
  - [x] Route structured application messages through active mounted components and expose scoped default actions with explicit propagation control. [Shared message replay](../../../tests/fixtures/messages.ndjson)
  - [x] Add atomic validated state transactions, computed values, and mounted watcher actions. [Shared reactive replay](../../../tests/fixtures/reactive-state.ndjson)
  - [x] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then report show, hide, per-component resize, pointer capture and release notifications with generation cleanup across installed APIs. Planned release case: `tests/fixtures/component-notifications.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors). Evidence: [component-notifications replay](../../../tests/fixtures/component-notifications.ndjson), [component notification tests](../../../crates/termite/tests/component_notifications.rs), [release audit](release-audit.md#show-hide-resize-and-pointer-capture-notifications-in-abi-1102).
  - [x] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then mount deferred subtrees after the parent's first frame and staged children one per clock step, and verify queries, focus and input before mount. Planned release case: `tests/fixtures/deferred-mount.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors) Verified in ABI 1.104: [replay](../../../tests/fixtures/deferred-mount.ndjson), [native tests](../../../crates/termite/tests/deferred_mount.rs), [audit](release-audit.md#deferred-lazy-and-staged-reveal-subtree-mounting-in-abi-1104).
  - [x] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then remap identified bindings through atomic keymaps and verify dispatch and key hints across installed APIs. Planned release case: `tests/fixtures/keymaps.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors) · [Replay](../../../tests/fixtures/keymaps.ndjson) · [Native tests](../../../crates/termite/tests/keymaps.rs) · [Local evidence](release-audit.md#identified-bindings-remapped-through-atomic-keymaps-in-abi-1103)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then offer the opt-in system command provider and the interrupt-key quit hint, and verify each command against its session operation. Planned release case: `tests/fixtures/system-commands.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
  - [x] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then add opt-in fuzzy command ranking with matched character offsets and verify ordering and exclusion across installed APIs. Planned release case: `tests/fixtures/command-fuzzy.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors) · [Replay](../../../tests/fixtures/command-fuzzy.ndjson) · [Native tests](../../../crates/termite/tests/command_fuzzy.rs) · [Local evidence](release-audit.md#opt-in-fuzzy-command-ranking-with-match-offsets-in-abi-1105)
- [ ] 2.2 Define and implement integer geometry, layout constraints, docking, layers and scroll behavior. [Layout release evidence](release-audit.md#screen-placement-constraints)
  - [x] Observe optimal width expansion separately from final fractional allocation in pinned flow and grid layouts. [Mounted sizing probes](catalog-evidence.md#optimal-width-expansion)
  - [x] Implement the approved [expansion design](design.md#proposed-optimal-width-expansion) and verify nested widths, resize, mixed fractions and grid measurements in Rust. [Width expansion replay](../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L106)
  - [x] Verify width expansion across all six installed APIs. [Installed consumer evidence](release-audit.md#stream-layout-and-width-expansion)
  - [x] Observe generic screen promotion, overlap routing, scroll translation, and per-axis constraints in pinned Textual. [Mounted overlay and constraint probes](catalog-evidence.md#screen-overlays-and-placement-constraints)
  - [x] Implement the approved [overlay placement design](design.md#proposed-screen-overlays-and-placement-constraints) and verify geometry and hit routing across installed APIs and display profiles. [Placement and overlay verification](release-audit.md#screen-placement-constraints)
  - [x] Observe stream sizing, layer reservations, resize and append in pinned Textual. [Mounted stream probes](catalog-evidence.md#stylesheet-stream-layout)
  - [x] Implement retained placements from the approved [stream layout design](design.md#proposed-stylesheet-stream-layout) and verify geometry and routing across installed APIs. [Installed consumer evidence](release-audit.md#stream-layout-and-width-expansion) · [Raised item reload and reveal](../../../tests/fixtures/stylesheet-stream.ndjson#L39)
  - [x] Route wheel and keyboard scrolling, reveal descendants through nested viewports, and persist resize-clamped offsets. [Shared scroll replay](../../../tests/fixtures/scroll-regions.ndjson)
  - [x] Support forced programmatic offsets and reveal across locked overflow axes, and route diagonal wheel axes independently through nested viewports. [Shared scroll policy replay](../../../tests/fixtures/scroll-policy.ndjson)
  - [x] Compare pinned aligned reveal and general scroll motion, and verify existing nearest reveal and explicit offsets across installed APIs. [Mounted scroll probe](catalog-evidence.md#aligned-reveal-and-scroll-motion)
  - [x] Review the [aligned reveal and scroll motion design](design.md#proposed-aligned-reveal-and-scroll-motion), then verify aligned and timed movements through installed APIs and display profiles. [Aligned reveal replay](../../../tests/fixtures/aligned-reveal.ndjson), [scroll motion replay](../../../tests/fixtures/scroll-motion.ndjson), [native scroll tests](../../../crates/termite/tests/scroll_regions.rs), [PTY verifier](../../../tests/verify_transport.py), [Chromium verifier](../../../tests/verify_browser.cjs), [release audit](release-audit.md#aligned-reveal-and-scroll-motion-in-abi-187)
  - [x] Route unused wheel axes from fields and wrapped or unwrapped editors to their enclosing scroll regions. [Editor wheel replay](../../../tests/fixtures/scroll-policy.ndjson#L34)
  - [x] Forward unused wheel axes from lists, trees, Markdown views, logs, and tables. Verify diagonal table input and preserve the selected Markdown link when its viewport stays put. [Collection and viewer wheel replay](../../../tests/fixtures/scroll-policy.ndjson#L58)
  - [x] Bound a log's horizontal wheel to the retained cell width. Verify parent handoff, independent diagonal axes, explicit horizontal crop, and persistence of the vertical tail state. [Log wheel replay](../../../tests/fixtures/scroll-policy.ndjson#L128)
  - [x] Use the allocated viewport for tree cursor reveal, wheel offsets, keyed retention, and pointer hits across resize. [Collection viewport evidence](catalog-evidence.md#collection-viewport-height)
  - [x] Use the allocated viewport for log paint, scroll state, deferred writes, tail following and animation samples. [Collection viewport evidence](catalog-evidence.md#collection-viewport-height)
  - [x] Measure collection controls, tab headers and document content for horizontal overflow, and reflow after tree or log updates. [Shared widget overflow replay](../../../tests/fixtures/stylesheet-widget-overflow.ndjson)
  - [x] Verify typed grid spans, weighted tracks, gaps, and dock reservations on resize through every consumer API. [Shared grid and docking replay](../../../tests/fixtures/grid-and-docking.ndjson)
  - [x] Place stylesheet splits and docks in rows and columns, keeping them fixed during automatic scrolling. [Shared edge placement replay](../../../tests/fixtures/stylesheet-flow-edges.ndjson)
  - [x] Place stylesheet grids with spans, implicit rows, repeating tracks, and measured sizes. Verify grids in nested flow and with fixed edges around a scrolling viewport. [Shared stylesheet grid replay](../../../tests/fixtures/stylesheet-grid.ndjson)
  - [x] Apply box sizing and min/max limits to grid and edge children, align stylesheet grids, and align static text with its hit targets. [Shared box sizing replay](../../../tests/fixtures/stylesheet-box-sizing.ndjson)
  - [x] Resolve bounded fractional sizing and group alignment in rows and columns, with viewport-relative sizing during scroll. [Shared flow sizing replay](../../../tests/fixtures/stylesheet-flow-sizing.ndjson)
  - [x] Change mounted flow between horizontal, vertical, and grid layout with retained state and clamped scroll offsets. [Shared layout switching replay](../../../tests/fixtures/stylesheet-layout-switch.ndjson)
  - [x] Arrange stylesheet grids, linear flow, and edge reservations independently within named layers. [Shared layer layout replay](../../../tests/fixtures/stylesheet-layer-layout.ndjson)
  - [x] Align interactive text and data widgets with pointer routing and viewport limits. [Shared widget alignment replay](../../../tests/fixtures/stylesheet-widget-alignment.ndjson)
  - [x] Align structural widgets and route pane captions through their rendered header geometry. [Shared structural alignment replay](../../../tests/fixtures/stylesheet-chrome-alignment.ndjson)
  - [x] Measure structural text and update intrinsic layout when the title, shortcuts, or contextual help change. [Shared structural sizing replay](../../../tests/fixtures/stylesheet-chrome-sizing.ndjson)
  - [x] Verify nested parent and viewport units, min/max dimensions and resized hit targets. [Relative sizing replay](../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L33)
  - [x] Compare fixed caps, deliberate overflow, equal fractions, mixed sizing and margins on both stylesheet flow axes. [Rounding cases](catalog-evidence.md#stylesheet-flow-rounding-cases)
  - [x] Implement the approved [cumulative cell-edge design](design.md#proposed-cumulative-rounding-for-stylesheet-flow) and verify geometry, overflow and pointer hits in Rust. [Flow sizing replay](../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L47)
  - [x] Verify cumulative cell edges across all six installed APIs. [Installed layout verification](release-audit.md#isolated-consumer-installation)
  - [x] Measure fractional and automatic extrema on both axes with fixed and flexible children. [Sizing audit](catalog-evidence.md#relative-sizing-and-cell-rounding)
  - [x] Implement the approved [fractional bounds design](design.md#proposed-fractional-size-bounds) and verify shared units, explicit overflow, zero caps and hit geometry in Rust. [Fractional bounds replay](../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L75)
  - [x] Verify fractional bounds across all six installed APIs. [Installed layout verification](release-audit.md#isolated-consumer-installation)
  - [x] Measure multi-track children with fixed contributions, gutters, automatic tracks and intrinsic fractional sizing. [Shared span-sizing replay](../../../tests/fixtures/grid-span-sizing.ndjson)
  - [x] Size automatic grid tracks from definite child boxes and fit styled children within explicit track and dock reservations. [Shared slot-sizing replay](../../../tests/fixtures/grid-slot-sizing.ndjson)
  - [x] Render proportional scrollbars with configurable thickness, visibility, stable gutters, and track paging. [Shared scrollbar replay](../../../tests/fixtures/scrollbars.ndjson)
  - [x] Support thumb dragging and separate hover and active track and thumb styles. [Shared scrollbar replay](../../../tests/fixtures/scrollbars.ndjson)
  - [x] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then maximize and restore a focused component and verify layout, paint, hit routing, Escape restoration and refusal across installed APIs and display profiles. Planned release case: `tests/fixtures/screen-maximize.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors) · [Maximize replay](../../../tests/fixtures/screen-maximize.ndjson) · [Escape restoration replay](../../../tests/fixtures/screen-maximize-escape.ndjson) · [Native maximize tests](../../../crates/termite/tests/maximize.rs) · [Verification](release-audit.md#maximize-and-restore-a-focused-component-in-abi-1106)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then derive item grid columns from a minimum width and verify distributed widths, row stretching and resize across installed APIs. Planned release case: `tests/fixtures/item-grid.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then anchor scroll regions to their end and verify following, release and re-anchoring across installed APIs. Planned release case: `tests/fixtures/scroll-anchor.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
- [ ] 2.3 Finish style resolution, themes, and decorations. Verify a responsive themed dashboard. [Milestone 4 delivered deterministic motion](../../specs/styling-and-motion/spec.md).
  - [x] Apply stylesheet visibility, gutter, thickness, and interaction colors to scrollbars. [Shared scrollbar stylesheet replay](../../../tests/fixtures/scrollbar-styles.ndjson)
  - [x] Expand nested selectors and selector lists with correct specificity, source order, and atomic reload diagnostics. [Shared stylesheet nesting replay](../../../tests/fixtures/stylesheet-nesting.ndjson)
  - [x] Resolve focus-within, blur, hover, enabled, and empty in styling and queries, including hover and focus changes that resize scrollbar gutters. [Shared selector state replay](../../../tests/fixtures/stylesheet-states.ndjson)
  - [x] Resolve structural sibling selectors after keyed reordering and pane switches. [Shared sibling selector replay](../../../tests/fixtures/stylesheet-siblings.ndjson)
  - [x] Resolve top-level stylesheet variables, aliases and live theme token references with atomic reload diagnostics. [Shared stylesheet variable replay](../../../tests/fixtures/stylesheet-variables.ndjson)
  - [x] Resolve semantic widget colors and automatic or translucent theme roles against the painted background. [Shared theme paint replay](../../../tests/fixtures/theme-paint-tokens.ndjson)
  - [x] Derive lightness shades, themed background shades, and muted accents from the resolved palette. [Shared theme derivative replay](../../../tests/fixtures/theme-derivatives.ndjson)
  - [x] Review the attributed-text source and wire compatibility design before implementation.
  - [x] Carry text modifiers through shared rendering, the stylesheet cascade, and the capability-gated snapshot. Verify the snapshot through six installed APIs and rebuild the legacy clients. [Shared replay](../../../tests/fixtures/stylesheet-text-attributes.ndjson)
  - [x] Complete typed rich-text and markup spans and verify live terminal attribute transitions. [Inline attributes replay](../../../tests/fixtures/inline-text-attributes.ndjson) · [PTY verifier](../../../tests/verify_transport.py)
  - [x] Distinguish Markdown emphasis, strong emphasis and strikethrough in content and help, and inherit widget text flags through stylesheet ancestry. [Markdown attributes](../../../tests/fixtures/markdown-attributes.ndjson) · [Stylesheet inheritance](../../../tests/fixtures/stylesheet-text-inheritance.ndjson)
  - [x] Preserve RichLog inline attributes and targets through highlighting, wrapping, deferred writes, retained history, and rendered frames. [Log attributes](../../../tests/fixtures/log-attributes.ndjson)
  - [x] Preserve inline attributes in styled table cells through automatic measurement, wrapping, sorting, selection and clipping. [Table text attributes](../../../tests/fixtures/data-table-text-attributes.ndjson)
  - [x] Verify title and subtitle inline flag overrides, wide continuation cells and styled clipping in all six installed consumers. [Attributed captions](../../../tests/fixtures/border-captions.ndjson#L37)
  - [x] Verify terminal output and documented fallbacks for double underline, conceal, blink, overline, and underline color. Verify Chromium conceal and reduced-motion behavior locally. [Terminal harness](../../../tests/verify_transport.py) · [Chromium harness](../../../tests/verify_browser.cjs)
  - [x] Verify both browser blink rates reach their visible and invisible phases during consecutive editor repaints. [Chromium harness](../../../tests/verify_browser.cjs)
  - [x] Rasterize an SVG snapshot and verify italic and wide glyph ink stays within its allocated cells. [Chromium harness](../../../tests/verify_browser.cjs)
  - [x] Verify exact SVG decoration colors at native resolution across blank and wide cells, and retain concealed backgrounds. [Attributed SVG replay](../../../tests/fixtures/transport.ndjson#L23) · [Chromium raster harness](../../../tests/verify_browser.cjs)
  - [ ] Verify attributed Chromium rendering on the hosted profile.
  - [x] Compare mounted inline label markup in Textual Button, Label, Static, OptionList, Tree and Tab against the corresponding Termite scene fields. [Widget label probe](catalog-evidence.md#widget-label-markup)
  - [x] Compare mounted Select preview, option, and empty prompt attributes and SelectionList first-line attributes across selection changes. [Choice label probe](catalog-evidence.md#widget-label-markup)
  - [ ] Review the [styled widget label design](design.md#proposed-styled-widget-labels), then implement and verify measurement, state, and inline and enclosing actions across all six installed APIs.
  - [x] Audit named component styles in the pinned widget catalog and track covered and open paint regions. [Widget part evidence](catalog-evidence.md#widget-part-styling)
  - [ ] Review the [widget part styling design](design.md#proposed-widget-part-styles), then verify independent regions, state precedence, and editor bracket and active-line paint across installed consumers.
  - [x] Compare pinned Header and Footer inline style and verify one-line footer hints. [Mounted chrome probe](catalog-evidence.md#header-and-footer-inline-style)
  - [x] Review the [inline chrome design](design.md#proposed-inline-header-and-footer-styles), then verify styled title runs and independently spaced shortcut and description regions. [Header replay](../../../tests/fixtures/inline-header-styles.ndjson) · [Footer replay](../../../tests/fixtures/inline-footer-styles.ndjson) · [Native tests](../../../crates/termite/tests/inline_chrome.rs) · [Release audit](release-audit.md#inline-header-and-footer-styles-in-abi-192)
  - [x] Compare pinned toggle and disclosure labels and verify opt-in trailing indicators, clipping, and retained activation across the six installed APIs. [Toggle evidence](catalog-evidence.md#toggle-labels-and-indicator-order)
  - [x] Verify keyed static-text reflow under wrapping and automatic sizing, and document styled paragraph viewports. [Static content and paragraph replay](../../../tests/fixtures/stylesheet-text-flow.ndjson#L47)
  - [x] Recompute measured text bounds and pointer hits when a stylesheet reload or hover changes content alignment. [Content alignment replay](../../../tests/fixtures/stylesheet-text-flow.ndjson#L72)
  - [x] Review the [paragraph wrap-trimming design](design.md#proposed-paragraph-wrap-trimming), then verify it against the [pinned comparison](catalog-evidence.md#static-content-and-paragraph-viewports). [Installed replay](release-audit.md#paragraph-wrap-trimming)
  - [x] Add selectable light, dark and custom palettes, appearance selectors and theme state serialization. [Shared theme palette replay](../../../tests/fixtures/theme-palettes.ndjson)
  - [x] Resolve opaque CSS, ANSI and indexed color forms and automatic foreground contrast. [Shared stylesheet color replay](../../../tests/fixtures/stylesheet-colors.ndjson)
  - [x] Composite stylesheet alpha colors on painted cells across layers, modal backdrops and scrollbar interaction states. [Shared stylesheet alpha replay](../../../tests/fixtures/stylesheet-alpha.ndjson)
  - [x] Fill clipped widget backgrounds and apply background and whole-widget tints. [Shared stylesheet surface replay](../../../tests/fixtures/stylesheet-surfaces.ndjson)
  - [x] Paint clipped per-edge outlines and preset or custom background hatches. [Shared stylesheet decoration replay](../../../tests/fixtures/stylesheet-decorations.ndjson)
  - [x] Merge overlapping border cells into exact or fuzzy Unicode junctions, with later-pane style and clipped geometry. [Shared collapsed borders replay](../../../tests/fixtures/stylesheet-collapsed-borders.ndjson)
  - [x] Composite specialized edge and caption colors from widget and backdrop roles. [Shared edge colors replay](../../../tests/fixtures/stylesheet-edge-colors.ndjson)
  - [x] Parse border and outline fields in any order and apply color opacity and edge resets. [Shared edge shorthands replay](../../../tests/fixtures/stylesheet-edge-shorthands.ndjson)
  - [x] Reserve and paint per-edge borders with separate content geometry, pointer routing and scroll layout. [Shared stylesheet border replay](../../../tests/fixtures/stylesheet-borders.ndjson)
  - [x] Paint styled and aligned border titles and subtitles with cell-aware truncation and paint-only updates. [Shared border caption replay](../../../tests/fixtures/border-captions.ndjson)
  - [x] Join thin, heavy and double keylines around visible children without changing layout. [Shared keyline replay](../../../tests/fixtures/stylesheet-keylines.ndjson)
  - [x] Composite widget opacity and fade content foreground independently, including nested widgets and modals. [Shared opacity replay](../../../tests/fixtures/stylesheet-opacity.ndjson)
  - [x] Preserve whole attributed glyphs at transparent modal edges and keep backdrop links inactive until dismissal. [Modal boundary replay](../../../tests/fixtures/stylesheet-opacity.ndjson#L25)
  - [x] Resolve base and hover styles over inline action runs with cell-level pointer routing. [Shared link style replay](../../../tests/fixtures/stylesheet-links.ndjson)
  - [x] Match popover hit targets and cursor hints at viewport and modal edges after resize. [Pointer bounds replay](../../../tests/fixtures/pointer-defaults.ndjson#L73)
  - [x] Verify standalone URL link styling and activation. Preserve resolved text attributes in OSC 8 draws and repainting after opt-out. [Standalone link replay](../../../tests/fixtures/standalone-link.ndjson) · [Transport PTY](../../../tests/verify_transport.py)
  - [x] Verify Termwiz uses the same cyan and attribute fallbacks when drawing ordinary cells, enabling OSC 8, and repainting after opt-out. [Transport PTY](../../../tests/verify_transport.py)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then apply responsive horizontal and vertical breakpoint classes to the active screen and verify restyling and relayout on resize across installed APIs. Planned release case: `tests/fixtures/stylesheet-breakpoints.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
- [x] 2.4 Expose custom components and batched drawing through the shared frame and buffer contracts.
  - [x] Verify native buffer painting and shared drawing produce the same legacy and attributed snapshots and cursor through keyed updates. [Native equivalence](../../../crates/termite/tests/alloc_profile.rs)
  - [x] Verify styled wide cells, ordered clearing, generation retention and cursor bounds through the six installed APIs. [Drawing replay](../../../tests/fixtures/drawing-markers.ndjson#L10)
  - [x] Complete the [subcell drawing and dataset work](#proposed-canvas-and-chart-marker-work).

## 3. Build the application and widget catalog

- [x] 3.1 Extend the delivered navigation with pointer enter and leave events, component and descendant focus notifications, separate screen modes, and reusable help panels.
  - [x] Add ordered uncaptured pointer enter and leave events to the native and shared document APIs. [Workspace protocol](../../../docs/workspace-protocol.md)
  - [x] Report ordered component and descendant focus changes, including retained reparenting and screen restoration. [Shared focus replay](../../../tests/fixtures/focus.ndjson)
  - [x] Add independent named screen modes with saved stacks and focus, including modal restoration and inactive-mode cleanup. [Shared screen mode replay](../../../tests/fixtures/screen-modes.ndjson)
  - [x] Render reusable key and contextual help panels from the active shortcut scope. [Shared help panel replay](../../../tests/fixtures/help-panels.ndjson)
- [ ] 3.2 Implement styled text, Markdown, logs, text input and the multiline editor.
  - [x] Keep the display column across short unwrapped rows and wide graphemes, with the same mapping for Shift selection and a reset on Home. [Editor replay](../../../tests/fixtures/editor-soft-wrap.ndjson#L82)
  - [x] Keep a keyboard-moved caret visible after an unwrapped resize, clamp manual wheel offsets, and preserve selection. [Editor resize replay](../../../tests/fixtures/editor-soft-wrap.ndjson#L120)
  - [x] Keep both styled cells of a wide caret glyph visible after an unwrapped resize. [Wide caret replay](../../../tests/fixtures/editor-soft-wrap.ndjson#L144)
  - [x] Verify that a soft-wrapped editor hides a gutter that cannot fit, restores complete line numbers after resizing, and keeps pointer offsets aligned. Verify JSON colors during editing and selection recovery on undo. [Editor soft-wrap replay](../../../tests/fixtures/editor-soft-wrap.ndjson)
  - [x] Append structured and batched entries, clear history, and render log offsets beyond 65,535 lines. [Shared log replay](../../../tests/fixtures/log-operations.ndjson)
  - [x] Wrap styled log entries at write time using the content width or a caller-supplied width. Preserve visual scroll offsets and targets. [Shared wrap replay](../../../tests/fixtures/log-wrap.ndjson)
  - [x] Retain the newest rendered lines with partial-entry eviction, live limit changes, and scroll anchoring. [Shared line-limit replay](../../../tests/fixtures/log-line-limit.ndjson)
  - [x] Format log writes using trusted markup and Rust or JSON highlighting, preserving links and wrapping. [Shared formatted-write replay](../../../tests/fixtures/log-text-format.ndjson)
  - [x] Highlight general representations in diagnostic text and preserve explicit formatting. [Shared representation replay](../../../tests/fixtures/log-repr-highlight.ndjson)
  - [x] Apply ordered application-defined log highlighting rules with atomic validation. [Shared rules replay](../../../tests/fixtures/log-highlight-rules.ndjson)
  - [x] Append styled snapshots of renderable nodes with retained targets and no changes to the mounted component tree. [Shared renderable replay](../../../tests/fixtures/log-renderable.ndjson)
  - [x] Override tail scrolling per write while preserving horizontal offset and the following policy. [Shared scroll-override replay](../../../tests/fixtures/log-write-scroll.ndjson)
  - [x] Negotiate write widths for wrapped text and rendered nodes using expand, shrink, minimum, and explicit-width controls. [Shared width replay](../../../tests/fixtures/log-width-options.ndjson)
  - [x] Defer width-dependent writes in order and clear them with log history or unmount. [Shared deferred-write replay](../../../tests/fixtures/log-deferred-writes.ndjson)
  - [x] Animate tail scrolling on the session clock and honor cancellation and reduced motion. [Shared animated-scroll replay](../../../tests/fixtures/log-animated-scroll.ndjson)
  - [x] Support ordered field validators, numeric bounds and structured validation failures. [Shared validation replay](../../../tests/fixtures/field-validation.ndjson)
  - [x] Accept raw and formatted edits in template-based fields with required and optional slots. [Shared input template replay](../../../tests/fixtures/input-template.ndjson)
  - [x] Compare masked-field pointer placement over separators and verify byte offsets and visible caret placement across wide input. [Pointer case](../../../tests/fixtures/input-template.ndjson#L71)
  - [x] Compare trailing unfilled-slot input and positional placeholders in pinned Textual. Verify that the Termite template's painted origin governs pointer hits with line numbers enabled. [Template evidence](catalog-evidence.md#masked-input-placeholders)
  - [x] Review the [template placeholder design](design.md#proposed-template-placeholders), then implement and verify positional placeholders across installed APIs. [ABI 1.88 evidence](release-audit.md#template-placeholders-in-abi-188) and [shared placeholder replay](../../../tests/fixtures/template-placeholders.ndjson)
  - [x] Compare pinned separator-delimited keyboard movement and deletion, and verify existing Termite single-slot deletion, validation and undo. [Template keyboard evidence](catalog-evidence.md#masked-input-group-commands)
  - [x] Review the [template group command design](design.md#proposed-template-group-commands), then implement and verify group movement and deletion across the installed APIs. [ABI 1.89 evidence](release-audit.md#template-group-commands-in-abi-189) and [shared group replay](../../../tests/fixtures/input-template-groups.ndjson)
  - [x] Publish optional field validation diagnostics on edits, blur and submission attempts. [Shared validation event replay](../../../tests/fixtures/field-validation-events.ndjson)
  - [x] Validate whole-field regular expressions and absolute URL syntax. [Shared pattern validation replay](../../../tests/fixtures/field-patterns.ndjson)
  - [x] Accept application-defined field validation results for the current mounted value. [Shared custom validation replay](../../../tests/fixtures/host-field-validation.ndjson)
  - [x] Compare asynchronous completion ordering, cache hits and misses, case folding, and explicit acceptance in pinned Textual. Verify static-suggestion caret reveal and undo. [Field completion evidence](catalog-evidence.md#field-completion-providers)
  - [x] Review the [field completion provider design](design.md#proposed-field-completion-providers), then implement and verify it across the installed APIs. [ABI 1.90 evidence](release-audit.md#field-completion-providers-in-abi-190) and [shared completion replay](../../../tests/fixtures/field-completion.ndjson)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then reject restricted field edits by type, pattern and maximum length, and verify values, carets, restricted events and paste across installed APIs. Planned release case: `tests/fixtures/field-restrictions.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then count click chains and select and copy screen text by drag, double-click and triple-click. Verify the cases across installed APIs and Chromium. Planned release case: `tests/fixtures/screen-text-selection.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
  - [ ] Review the [follow-up design](design.md#proposed-documentation-reconciliation-follow-ups), then paint cursor-line and matching-bracket styles and a clock-driven caret blink, and verify reduced motion and unchanged geometry across installed APIs. Planned release case: `tests/fixtures/editor-cursor-decorations.ndjson`. [Pinned probe](catalog-evidence.md#omitted-observable-behaviors)
- [ ] 3.3 Implement choice controls, lists, trees, tables, tabs and structural widgets.
  - [x] Dismiss a select on Escape, Tab, programmatic focus or pointer focus transfer. Verify committed value, restored cursor, reflow and event routing. [Select dismissal replay](../../../tests/fixtures/select-dismissal.ndjson)
  - [x] Reveal the choices within allocated rows. Verify OptionList, multi-selection, expanded Select and radio hit testing, wheel panning and disabled cursor hints. [Choice viewport replay](../../../tests/fixtures/choice-viewport.ndjson)
  - [x] Verify OptionList and SelectionList endpoint and page keys, disabled targets, retained selection, and nested scroll routing across installed APIs, Chromium and terminal input. [Paging evidence](release-audit.md#choice-paging-and-abi-175-installation)
  - [x] Compare standalone radio and radio-set behavior against the existing radio choice. [Radio interaction evidence](catalog-evidence.md#radio-buttons-and-radio-sets)
  - [x] Review the [radio interaction design](design.md#proposed-standalone-radio-buttons-and-radio-sets) before implementing the opt-in modes. [Radio modes protocol](../../../docs/dashboard-protocol.md), [release audit](release-audit.md#standalone-radio-buttons-and-radio-sets-in-abi-193)
  - [x] Verify both modes and the legacy radio contract through the six installed APIs with keyboard, pointer, programmatic and keyed updates. [Radio modes replay](../../../tests/fixtures/radio-modes.ndjson), [native rejections](../../../crates/termite/tests/radio_modes.rs), [release audit](release-audit.md#standalone-radio-buttons-and-radio-sets-in-abi-193)
  - [x] Verify title and subtitle refresh and dispatch visible footer bindings without moving focus. [Footer action replay](../../../tests/fixtures/footer-actions.ndjson)
  - [x] Verify screen title inheritance, suspended and modal headers, and layout refresh on override. [Screen title replay](../../../tests/fixtures/screen-titles.ndjson)
  - [x] Verify wheel and programmatic footer scrolling, clipped action targets, and scroll propagation at the edge. [Footer scroll replay](../../../tests/fixtures/footer-scroll.ndjson)
  - [x] Verify compact and tall headers with keyed retention, click cancellation, modal isolation, and reflow. [Header expansion replay](../../../tests/fixtures/header-expansion.ndjson)
  - [x] Keep header expansion separate from pointer routing on an owned popover. [Popover gesture replay](../../../tests/fixtures/header-expansion.ndjson#L67)
  - [x] Verify animated footer offsets, pointer targets, accumulated wheel input, resize, cancellation, and reduced motion. [Footer animation replay](../../../tests/fixtures/footer-animation.ndjson)
  - [x] Verify compact footer density, visible alias selection, keyboard behavior, intrinsic sizing, and scroll hit regions. [Footer presentation replay](../../../tests/fixtures/footer-presentation.ndjson)
  - [x] Verify the header command action, expansion isolation, wide and clipped hit targets, and live command palette invocation. [Header action replay](../../../tests/fixtures/header-action.ndjson)
  - [x] Measure the pinned clock refresh, format changes, compact and tall slot geometry, and narrowing. [Header clock probe](catalog-evidence.md#header-clock)
  - [x] Review the [header clock design](design.md#proposed-header-clock), then implement and verify wall-time sources, formatting, clock geometry, input and idle refresh across installed APIs and display profiles. [Header clock replay](../../../tests/fixtures/header-clock.ndjson), [native tests](../../../crates/termite/tests/header_clock.rs), [live PTY check](../../../tests/verify_transport.py), [Chromium check](../../../tests/verify_browser.cjs), [release audit](release-audit.md#header-clock-in-abi-195)
  - [x] Measure pinned rule orientation and line styles, and formatted Digits measurement, live updates and selection. [Structural widget probes](catalog-evidence.md#rules-and-formatted-digits)
  - [x] Review the [rule and Digits design](design.md#proposed-oriented-rules-and-formatted-digits), then implement and verify both presentations across the installed APIs. [Rule orientation replay](../../../tests/fixtures/rule-orientation.ndjson), [formatted Digits replay](../../../tests/fixtures/digits-formatted.ndjson), [native tests](../../../crates/termite/tests/rules_digits.rs), [release audit](release-audit.md#oriented-rules-and-formatted-digits-in-abi-194)
  - [x] Verify named footer groups, single-member fallback, alias behavior, and independent click targets after scrolling. [Footer group replay](../../../tests/fixtures/footer-groups.ndjson)
  - [x] Verify the pinned footer palette action across scope changes, scrolling, clipping, and live pointer invocation. [Footer palette replay](../../../tests/fixtures/footer-palette.ndjson)
  - [x] Verify divider sizing, active underline, wraparound keys and pointer routing in the configurable single-row strip. [Tab strip replay](../../../tests/fixtures/tab-strip.ndjson)
  - [x] Verify custom collapsible title symbols, keyed title updates, wide-cell clipping and keyboard and pointer toggling across the six installed APIs. [Collapsible replay](../../../tests/fixtures/collapsible-symbols.ndjson)
  - [x] Compare mounted multiline captions and verify Termite's plain one-row behavior. [Tab and disclosure probe](catalog-evidence.md#multiline-tab-and-disclosure-captions)
  - [x] Verify an opt-in empty switcher, keyed additions without reveal, focus recovery, and retained edits across the six installed APIs. [Empty switcher replay](../../../tests/fixtures/switcher-empty.ndjson)
  - [x] Keep long-list cursor reveal and wheel panning within the allocated viewport. Verify retained and removed selection keys after replacement. [List viewport replay](../../../tests/fixtures/list-viewport.ndjson)
  - [x] Compare mounted ListItem children and multiline geometry against Termite. [Structured item probe](catalog-evidence.md#structured-list-item-content)
  - [ ] Review the [structured list item design](design.md#proposed-structured-list-items), then implement mounted children and verify measured heights, selection and live input across the release profiles.
  - [x] Verify tree paging, parent and sibling movement, branch toggling, and lazy directory tickets in all six APIs and live Chromium and terminal input. [Tree verification](release-audit.md#tree-navigation-in-abi-177)
  - [x] Review the [bulk tree expansion design](design.md#proposed-bulk-tree-sibling-expansion), then verify Shift+Space and multiple directory tickets across installed APIs. Evidence: [tree sibling expansion replay](../../../tests/fixtures/tree-sibling-expansion.ndjson), [native tree tests](../../../crates/termite/tests/tree.rs) and the [release audit](release-audit.md#bulk-tree-sibling-expansion-in-abi-196).
  - [x] Review the [animated tab track and active-tab reveal design](design.md#proposed-animated-tab-track-and-active-tab-reveal), then verify it across the release profiles. Evidence: [tab track replay](../../../tests/fixtures/tab-track.ndjson), [native tab track tests](../../../crates/termite/tests/tab_track.rs) and the [release audit](release-audit.md#animated-tab-track-and-active-tab-reveal-in-abi-197).
  - [x] Verify data table paging, width-aware scroll limits, and pinned rows and columns after resize. [Shared table replay](../../../tests/fixtures/data-table.ndjson)
  - [x] Activate the current table cursor coordinate by pointer when enabled. [Shared click activation replay](../../../tests/fixtures/data-table-click-activation.ndjson)
  - [x] Animate table reveal on the shared clock with resize, interruption, and reduced motion. [Shared animated table replay](../../../tests/fixtures/data-table-animated-reveal.ndjson)
  - [x] Move and reveal keyed table selections programmatically. [Shared cursor movement replay](../../../tests/fixtures/data-table-cursor-movement.ndjson)
  - [x] Verify row and column cursor navigation, orthogonal scrolling, keyed activation, and resize. [Shared cursor navigation replay](../../../tests/fixtures/data-table-cursor-navigation.ndjson)
  - [x] Provide keyed row labels and a selection cursor that can be hidden without disabling scrolling. [Shared table label replay](../../../tests/fixtures/data-table-labels.ndjson)
  - [x] Set table cursor style and verify independent foreground and background precedence. [Shared cursor styling replay](../../../tests/fixtures/data-table-cursor-style.ndjson)
  - [x] Render styled table cells with grapheme clipping and keyed selection. [Shared table style replay](../../../tests/fixtures/data-table-styles.ndjson)
  - [x] Lay out fixed and content-measured table rows and page through wrapped content. [Shared row-height replay](../../../tests/fixtures/data-table-heights.ndjson)
  - [x] Highlight hovered cells, rows and columns using the same geometry as table clicks. [Shared hover replay](../../../tests/fixtures/data-table-hover.ndjson)
  - [x] Render configurable header height and cell padding with matched drawing and hit geometry. [Shared cell geometry replay](../../../tests/fixtures/data-table-cell-geometry.ndjson)
  - [x] Style alternating and pinned rows and report keyed header clicks. [Shared header and stripe replay](../../../tests/fixtures/data-table-header-and-stripes.ndjson)
  - [x] Measure table columns and sort rows stably while preserving selection by key. [Shared table sort replay](../../../tests/fixtures/data-table-sort.ndjson)
- [ ] 3.4 Implement progress, charts, canvas and calendar. Verify each pinned built-in family in the gallery.
  - [x] Verify keyed calendar event styling, updates and rollback of invalid dates. [Calendar events](../../../tests/fixtures/calendar-events.ndjson)
  - [x] Verify optional calendar headers, adjacent-month dates and compact sizing. [Calendar presentation](../../../tests/fixtures/calendar-presentation.ndjson)
  - [x] Verify the responsive thin gauge and named chart axes and legend. [Chart and gauge replay](../../../tests/fixtures/chart-and-gauge.ndjson)
  - [x] Audit Ratatui chart axes, legend visibility, dataset paint and fractional line and area series. [Chart probe](catalog-evidence.md#chart-axes-legends-and-datasets)
  - [x] Review the [chart axes, legends and datasets design](design.md#proposed-chart-axes-legends-and-datasets), then implement and verify the opt-in presentation across installed APIs and display profiles. [Chart presentation](../../../tests/fixtures/chart-presentation.ndjson), [ticks](../../../tests/fixtures/chart-presentation-ticks.ndjson), [legend](../../../tests/fixtures/chart-presentation-legend.ndjson), [geometry](../../../tests/fixtures/chart-presentation-geometry.ndjson), [Rust tests](../../../crates/termite/tests/chart_presentation.rs), [audit](release-audit.md#chart-axes-legends-and-datasets-in-abi-199)
  - [x] Verify cell markers and explicit Braille occupancy through all six installed consumers. [Drawing marker replay](../../../tests/fixtures/drawing-markers.ndjson)
  - [x] Verify multi-row sparkline scaling, direction, styled and absent samples, custom glyphs, and the legacy one-row path. [Sparkline presentation](../../../tests/fixtures/sparkline-presentation.ndjson)
  - [x] Compare the pinned Sparkline's bucket reducers, sparse data and resize against the current Termite sample-window modes. [Mounted sparkline probe](catalog-evidence.md#sparkline-bucket-summaries)
  - [x] Review the [sparkline summary design](design.md#proposed-sparkline-bucket-summaries), then implement and verify bucket reducers, scaling and resize through all six installed APIs. [Sparkline buckets](../../../tests/fixtures/sparkline-buckets.ndjson), [visuals tests](../../../crates/termite/tests/visuals.rs), [audit](release-audit.md#sparkline-bucket-summaries-in-abi-198)
  - [x] Compare the pinned progress bar's gradient, fractional fill, independent status slots and missing or zero totals. [Mounted progress probe](catalog-evidence.md#progress-bar-gradient-and-status)
  - [x] Review the [progress presentation design](design.md#proposed-progress-bar-gradient-and-status), then implement and verify configured gradients, status slots and determinate states through all six APIs and display profiles. Evidence: [progress-presentation replay](../../../tests/fixtures/progress-presentation.ndjson), [progress bar tests](../../../crates/termite/tests/progress_bar.rs), [release audit](release-audit.md#progress-bar-gradient-and-status-in-abi-1101).
  - [x] Probe the pinned indicator's repaint, reduced-motion, custom cover, geometry and input behavior. [Loading indicator evidence](catalog-evidence.md#loading-indicator-and-component-cover)
  - [ ] Review the [loading cover design](design.md#proposed-loading-indicators-and-component-covers), including input behavior for already focused descendants.
  - [ ] Implement standalone loading and owner-bound covers through all six APIs. Verify deterministic phases, clipped resize, input blocking, retained state and generation teardown across profiles.

The [Milestone 4 verification](../archive/2026-11-27-build-content-widgets-and-motion/tasks.md)
records staged gallery and terminal results for the widget families.

## 4. Deliver transports and tooling

- [x] 4.1 Implement full, fixed and inline terminal viewports, scrollback and backend capability negotiation. Test declared platform profiles in pseudoterminals.
  - [x] Route fixed and inline viewport exit motion and release. Verify hover leave, click cancellation and scrollbar capture cleanup. [Terminal PTY verifier](../../../tests/verify_transport.py)
- [x] 4.2 Specify and implement the browser transport and native Rust alloc-only rendering profiles. Verify clean builds and transport equivalence within each profile.
  - [x] Route browser pointer exits, capture loss and outside releases without stale hover or false clicks. [Chromium verifier](../../../tests/verify_browser.cjs)
- [x] 4.3 Implement deterministic replay, snapshot export, inspection, live stylesheet reload and language-specific authoring helpers.
- [x] 4.4 Replace Ratatui cell conversion, diffs and backend adapters with Termite-owned terminal output. Preserve fullscreen, fixed and inline modes and the supported Crossterm, Termina, Termion and Termwiz profiles.
- [ ] 4.5 Run comparable output and lifecycle checks for the replacement adapters. Remove Ratatui dependencies and enforce zero Ratatui packages in manifests, the lockfile and the resolved graphs for all declared release profiles.
  - [x] Verify workspace declarations, lockfile, and 11 resolved dependency profiles. Run the replacement adapter PTYs and bare-metal build on the local candidate. [Rendering profile evidence](release-audit.md#termite-owned-terminal-output)
  - [ ] Verify the final candidate on the hosted Ubuntu and macOS runners.

The [Milestone 5 profile results](../archive/2026-11-27-build-transports-and-authoring-tools/acceptance.md) describe the tested and unsupported combinations.

## 5. Verify the parity claim

- [ ] 5.1 Expose each shared feature through public Rust, C, C++, Python, Go and Lua entry points.
- [ ] 5.2 Compare actions, state and styled cells for each documented Textual terminal UI capability in the reconciled inventory using installed consumer artifacts. Record terminal and language profile results.
  - [x] Run the shared consumer suite from a committed source archive with independent installs and record local evidence. [Installation verification](release-audit.md#isolated-consumer-installation)
  - [x] Document and run the source-archive install commands in all six languages using independent consumers on the local host. [Install guide](../../../docs/install.md) · [Command verification](release-audit.md#documented-source-installation)
  - [x] Verify the installed Python, Go and Lua capability names, bit values, and loaded mask against the public C and C++ header. [Capability verifier](../../../tests/verify_capabilities.py)
  - [x] Verify the documented Python 3.9 series and measure current bindings against the original ABI 1.0 library. [Python installation evidence](release-audit.md#isolated-consumer-installation) · [Original-library probe](release-audit.md#loading-the-original-library)
  - [x] Review the [named document feature design](design.md#proposed-named-document-features) before assigning discovery identifiers to capabilities beyond the existing mask. Evidence: [feature-capabilities replay](../../../tests/fixtures/feature-capabilities.ndjson), [native catalog tests](../../../crates/termite/tests/feature_capabilities.rs), and [release audit](release-audit.md#named-document-features-in-abi-1100).
  - [x] Rebuild the pinned ABI 1.0 clients against the candidate in archive-mode CI and record local compatibility evidence. [Backward compatibility](release-audit.md#backward-compatibility)
- [ ] 5.3 Validate the OpenSpec artifacts, publish the support matrix and archive the change only after the applicable acceptance checks pass.
  - [x] Configure strict OpenSpec validation and an all-feature workspace compilation check in the [consumer workflow](../../../.github/workflows/foundation.yml). Run the workflow linter and both commands locally.
  - [x] Rehearse the archive merge, strict validation and evidence-link relocation in a detached checkout. [Archive rehearsal](release-audit.md#archive-rehearsal)
  - [ ] Confirm strict OpenSpec and all-feature checks on the hosted release revision and verify the archived change on remote main.
  - [x] Link each inventory requirement to available cases and record the candidate profile results. [Support matrix](../../../docs/support-matrix.md)
  - [x] Map upstream-specific interfaces and assets to documented Termite profiles and applicable acceptance cases. [Integration profiles](../../../docs/support-matrix.md#upstream-integration-profiles)

## Milestone 6 execution order

- [x] Audit the inventory rows against the five delivered milestones. [First-pass audit](release-audit.md)
- [ ] Review the [release scope, design and task order](design.md#maintainer-review) with the maintainer. Confirm the declared host profiles.
- [x] Replace Ratatui terminal output and verify dependency removal before the release conformance run. [Local rendering profiles](release-audit.md#termite-owned-terminal-output)
- [ ] Close application model and navigation gaps and verify routed events, owner teardown, mode restoration and help through staged consumers.
- [ ] Close geometry, scrolling, cascade, theme and decoration gaps and verify constrained, overlapping and resized scenes on all six APIs.
- [ ] Index named catalog cases and add missing assertions for widget behavior, visual properties, capability fallbacks and upstream equivalents.
- [ ] Verify the isolated consumer installs, older compatible clients, and platform profiles. Publish the support matrix and validate the completed change on the release commit.

### Proposed canvas and chart marker work

- [x] Review the [subcell raster design](design.md#proposed-subcell-raster-for-drawing-and-charts) and confirm drawing batch and chart dataset semantics.
- [x] Implement marker occupancy and Unicode mapping, including independently colored half-block positions and compositing with existing cells. [Pinned probe](catalog-evidence.md#canvas-subcell-occupancy-and-color)
- [x] Expose drawing batches and dataset marker modes through Rust and the versioned shared scene. [ABI 1.72](../../../docs/dashboard-protocol.md#content-choice-controls-and-motion)
- [x] Verify marker output, colors, clipping, resizing and clearing through installed consumers and the terminal and browser renderers. [Release audit](release-audit.md#subcell-raster-and-chart-markers)

### Proposed TextArea syntax work

- [ ] Review the [grammar, query, theme and ownership design](design.md#proposed-textarea-syntax-profiles).
- [x] Verify the candidate runtime and 15 grammar packages in isolation with Rust 1.88. Record parser ABIs, candidate versions and sample captures. [Grammar feasibility](release-audit.md#textarea-grammar-feasibility)
- [x] Compare pinned Textual's JSON and Python paint for nested captures, query metadata, Unicode ranges and selection. [Upstream paint evidence](release-audit.md#pinned-textarea-paint-behavior)
- [ ] Resolve the optional runtime in the Termite workspace and confirm release query attribution, licenses and notices.
- [ ] Implement the session syntax registry, named themes, query hot replacement, and shared paint behavior with editor state and geometry preserved.
- [ ] Expose discovery, trusted host grammar registration and profile selection through Rust, C, C++, Python, Go and Lua. Verify grammar lifetime, failed updates, and clean feature discovery.
- [ ] Replay packaged languages and a separately built caller-provided grammar. Verify syntax after Unicode edits and undo, during resize, and through browser and PTY frames.
- [ ] Verify feature-enabled and feature-free installs on the declared hosts, ABI 1.0 compatibility, and the alloc-only and Ratatui-free graphs. Record the evidence in the support matrix.

### Proposed tab stops in rendered text

- [x] Compare literal tab expansion, styling and auto-width sizing in pinned Textual and Termite. [Mounted probes and native replay](catalog-evidence.md#literal-tabs-in-rendered-text)
- [x] Review the [rendered-tab design](design.md#proposed-tab-stops-in-rendered-text), including consistent widths for styled and plain text. [Rendered-tab verification](release-audit.md#rendered-tab-stops)
- [x] Share tab expansion across intrinsic width, row measurement, paint and hit testing. Verify retained content and all six installed APIs, plus alloc-only, terminal and browser profiles. [Rendered-tab verification](release-audit.md#rendered-tab-stops)

### Proposed document tab behavior

- [x] Verify literal tab painting, pointer mapping and Tab key modes in pinned Textual. [Upstream tab evidence](release-audit.md#pinned-textarea-tab-behavior)
- [x] Review the [tab stop, wrap and input design](design.md#proposed-textarea-tab-stops-and-tab-key-modes).
- [x] Reuse common tab geometry for paint, scrolling, wrap, navigation and hits. Expose the width and input modes through Rust and the versioned document API. [Document tab evidence](release-audit.md#document-tab-geometry-and-input)
- [x] Verify wide graphemes, tabs wider than the viewport, tab selection and clipboard, focus routing, undo and retained state across all six installed APIs. [Shared editor replay](../../../tests/fixtures/editor-tabs.ndjson)

### Proposed floating Select menu

- [x] Verify the pinned Select overlay's anchor geometry, vertical clamping, width clipping and resize while open. [Upstream popup evidence](release-audit.md#pinned-select-overlay-geometry)
- [x] Verify the pinned Select search ranking, Rich label matching, timeout, opt-out, dismissal and commit. [Upstream keyboard evidence](release-audit.md#pinned-select-type-to-search)
- [x] Verify the pinned compact and bordered geometry, clear-row changes, and required-value validation. [Upstream presentation and value evidence](release-audit.md#pinned-select-compact-and-empty-value-behavior)
- [x] Review the [floating Select specification and input design](design.md#proposed-floating-select-menu). [Implementation notes](design.md#proposed-floating-select-menu)
- [x] Share popup rows and owner generations across composition, anchor tracking, keyboard reveal, scrolling and pointer routing. [Floating select replay](../../../tests/fixtures/select-floating.ndjson)
- [x] Expose floating select mode through Rust and the versioned scene API. Verify inline compatibility and floating geometry across installed clients, Chromium and PTYs. [ABI 1.78 evidence](release-audit.md#floating-select-in-abi-178)
- [x] Expose opt-in search in both presentations and verify ranking, enabled rows, Unicode, idle reset, and commit through all six installed APIs and live keyboard input. [Search replay](../../../tests/fixtures/select-search.ndjson)
- [x] Expose compact and bordered floating appearances and opt-in clearable and required value policies. Verify clear-only menus, keyed replacement, rejected updates and live activation across the release profiles. [Value replay](../../../tests/fixtures/select-values.ndjson) · [Native rejections](../../../crates/termite/tests/select_menu.rs)
