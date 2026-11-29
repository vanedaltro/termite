# Termite Milestone 6 support matrix

This review records verified behavior against the pinned Textual 8.2.8 and
Ratatui 0.30.2 inventory. Each case establishes the behavior it exercises.
The [OpenSpec release audit](../openspec/changes/specify-upstream-feature-parity/release-audit.md)
tracks the remaining checks, and the
[widget and style index](../openspec/changes/specify-upstream-feature-parity/catalog-evidence.md)
lists finer-grained catalog cases. The final release claim depends on
closing those gaps and verifying the release commit on the declared hosts.

## Verified candidate and runtime profiles

The source archive at `c75f8e3` passed the [installed consumer suite](../tests/verify-consumers.sh)
on macOS 26.7 arm64 with Rust 1.88, Go 1.27.4, and Lua 5.4.9. Rust, C,
C++, Python, Go, and Lua each matched 4,269 expected replies across 118
shared replays. The separate counter, dashboard, ABI and live PTY checks
also passed. Five ABI 1.0 clients were rebuilt from their original
sources and passed against the candidate's ABI 1.68 library.

| Profile | Verification on the candidate | Behavior and fallback |
| --- | --- | --- |
| In-memory headless | Six independently installed language consumers on macOS arm64 | Deterministic clock, injected input, and styled logical frames. Live terminal operations require a live profile. [Transport replay](../tests/fixtures/transport.ndjson) |
| Crossterm fullscreen | Six installed language consumers in a macOS PTY at `c75f8e3` | Raw mode, alternate screen, resize, input, rendering, italic add/clear, styled OSC 8, suspend/resume and cleanup. Optional input reports are negotiated. [Foundation PTY](../tests/verify_foundation.py) · [Transport PTY](../tests/verify_transport.py) |
| Crossterm fixed and inline | Native Rust macOS PTY | Primary screen, viewport-local geometry, scrollback insertion above inline content, and mode restoration. Inline startup requires a cursor position report. [Transport PTY](../tests/verify_transport.py) |
| Termina, Termion and Termwiz fullscreen | Native Rust macOS PTY with Rust 1.88 at `c75f8e3` | Opt-in Unix adapters. Frame rendering, wide-cell clearing, input, italic add/clear, styled OSC 8, and suspension passed. Unsupported viewport combinations return `TERMITE_UNSUPPORTED`. [Backend PTY](../tests/verify_transport.py) · [Transport options](transport-protocol.md) |
| Browser server | Local macOS protocol verification with Rust 1.88 at `c75f8e3` | Attributed frames, origin handling and incompatible-version teardown. Use the verifier's `--host-only` mode. [Host-only verifier](../tests/verify_browser.cjs) |
| Chromium client on macOS 26.7 arm64 | Playwright 1.58.2 and Chromium 145.0.7632.6 in single-process mode at `c75f8e3` | Keyboard, clipboard, pointer routing, header expansion, animated footer scrolling and actions, resize, styled wide cells, full attributed frame equality with headless Rust, and disconnect passed. [Browser verifier](../tests/verify_browser.cjs) |
| Chromium client on Ubuntu 24.04 | Hosted candidate run pending | The archived Milestone 5 run verified browser input and frame equivalence. The candidate requires a new hosted run. [Chromium verifier](../tests/verify_browser.cjs) · [Baseline CI](https://github.com/vanedaltro/termite/actions/runs/46092292110) |
| Alloc-only Rust | Local `thumbv7em-none-eabihf` build and three host equivalence tests with Rust 1.88 at `c75f8e3` | Allocating renderer and cell buffers. The caller supplies platform services. [Embedded consumer](../examples/embedded) · [Equivalence tests](../crates/termite/tests/alloc_profile.rs) |
| Hosted Ubuntu 24.04 and macOS 15 | Candidate runs pending | CI defines both source-archive consumer runs and the legacy ABI checks. [Consumer workflow](../.github/workflows/foundation.yml) |
| Windows terminal drivers | Outside the declared candidate hosts | The pinned inventory records upstream Windows drivers. The current release targets are Ubuntu 24.04 and macOS 15. [Inventory](../openspec/changes/specify-upstream-feature-parity/feature-inventory.md#upstream-coverage-inventory) |

The default Chromium launch still exits during Mach port registration on
this macOS host. The verifier's `--chromium-single-process` option runs the
same browser assertions using a single process. The hosted Ubuntu job uses
the default launch.

Color depth can be forced to true color, indexed, or monochrome. The
[color replay](../tests/fixtures/stylesheet-colors.ndjson) verifies the
resulting cells. OSC 22 pointer hints, OSC 8 hyperlinks and scrolling
regions depend on the selected profile and terminal support. Use
`backend_profiles` and `transport_capabilities` to discover support.
[Transport options](transport-protocol.md)

## Capability evidence

“Six APIs” refers to the shared document or counter checks from the
source-archive suite above. Native and host-specific profiles are
identified in their rows. The names follow the
[pinned upstream inventory](../openspec/changes/specify-upstream-feature-parity/feature-inventory.md)
so every requirement has an entry.

| Inventory requirement | Verified behavior | APIs and evidence |
| --- | --- | --- |
| Component lifecycle and queries | Keyed mounts, scoped selector lists, breadth-first lookup, removal and remount generations | Six APIs in [component queries](../tests/fixtures/component-queries.ndjson). Native [lifecycle and query errors](../crates/termite/tests/components.rs) |
| Message routing and actions | Scoped handlers, bubbling, stopping propagation and suppressing defaults | Six APIs in [message replay](../tests/fixtures/messages.ndjson). Native [stale acknowledgement check](../crates/termite/tests/messages.rs) |
| Reactive updates | Atomic state, derived values, watcher actions, paint, layout and host recomposition | Six APIs in [reactive values](../tests/fixtures/reactive-state.ndjson) and [refresh requests](../tests/fixtures/reactive-refresh.ndjson). Native [geometry reuse and recomposition retry](../crates/termite/tests/reactive.rs) |
| Workers and timers | Exclusive groups, scoped cancellation, worker state notifications, progress, finite intervals, timer controls, missed-tick policies and timer diagnostics | Six APIs in [groups](../tests/fixtures/worker-groups.ndjson), [progress](../tests/fixtures/worker-progress.ndjson), [worker states](../tests/fixtures/worker-states.ndjson), [timer controls](../tests/fixtures/timer-control.ndjson), [missed ticks](../tests/fixtures/timer-missed-ticks.ndjson), and [timer diagnostics](../tests/fixtures/timer-diagnostics.ndjson). Native [thread and scheduler cases](../crates/termite/src/scheduler.rs) |
| Application helpers | Shared subtitle, host-forwarded log output and suspend/resume | Six APIs in [subtitle replay](../tests/fixtures/session-subtitle.ndjson), [output replay](../tests/fixtures/application-output.ndjson), and [fullscreen PTYs](../tests/verify_transport.py) |
| Cell geometry and nested layouts | Margins, padding, sizing, alignment and runtime layout changes | Six APIs in [spacing](../tests/fixtures/stylesheet-spacing.ndjson), [flow sizing](../tests/fixtures/stylesheet-flow-sizing.ndjson), and [layout switching](../tests/fixtures/stylesheet-layout-switch.ndjson) |
| Grid and docking | Track spans, gaps, weighted sizing, automatic track and span measurement, sized slots, docks and layers | Six APIs in [typed grid](../tests/fixtures/grid-and-docking.ndjson), [stylesheet grid](../tests/fixtures/stylesheet-grid.ndjson), [slot sizing](../tests/fixtures/grid-slot-sizing.ndjson), [span sizing](../tests/fixtures/grid-span-sizing.ndjson), and [layer layout](../tests/fixtures/stylesheet-layer-layout.ndjson) |
| Positioning and layer composition | Absolute and relative positioning, visibility, layout exclusion, clipping, and shadows | Six APIs in [positions](../tests/fixtures/stylesheet-position.ndjson), [layers](../tests/fixtures/stylesheet-layers.ndjson), [display](../tests/fixtures/stylesheet-display.ndjson), and [shadows](../tests/fixtures/stylesheet-shadows.ndjson) |
| Scrollable regions | Nested scroll, forced reveal, per-axis locks, gutters, thumb dragging | Six APIs in [scroll policy](../tests/fixtures/scroll-policy.ndjson), [overflow](../tests/fixtures/stylesheet-overflow.ndjson), and [scrollbars](../tests/fixtures/scrollbars.ndjson) |
| Stylesheet cascade | Combinators, nesting, specificity, state selectors, variables and reload | Six APIs in [nesting](../tests/fixtures/stylesheet-nesting.ndjson), [states](../tests/fixtures/stylesheet-states.ndjson), and [variables](../tests/fixtures/stylesheet-variables.ndjson) |
| Theme tokens and switching | Light/dark palettes, named tokens, alpha compositing and color fallback | Six APIs in [theme palettes](../tests/fixtures/theme-palettes.ndjson), [derived tokens](../tests/fixtures/theme-derivatives.ndjson), [paint roles](../tests/fixtures/theme-paint-tokens.ndjson), [color depth](../tests/fixtures/stylesheet-colors.ndjson), and [alpha colors](../tests/fixtures/stylesheet-alpha.ndjson) |
| Decorations and state styling | Per-edge borders, collapsed junctions, outline shorthands and backdrop colors, titles, keylines, tint, opacity, hatches, pointers, links and scrollbar colors | Six APIs, with individual properties linked from the [style cases](../openspec/changes/specify-upstream-feature-parity/catalog-evidence.md#style-cases) |
| Animation and transitions | Timeline samples and painted animation states | Six APIs in [gallery steps 86–100](../tests/fixtures/gallery-content.ndjson#L86). Native [timing and cancellation](../crates/termite/tests/motion.rs) |
| Input normalization | Keys, pointer targeting and boundaries, paste, resize and terminal focus | Six APIs in [workspace replay](../tests/fixtures/workspace.ndjson) and [transport replay](../tests/fixtures/transport.ndjson). [Native routing tests](../crates/termite/tests/input_routing.rs) |
| Key bindings and focus | Shortcut precedence, focus and descendant notifications | Six APIs in [workspace replay](../tests/fixtures/workspace.ndjson) and [focus replay](../tests/fixtures/focus.ndjson) |
| Screens and overlays | Modal stack, modes, focus restoration, result delivery and visible composition | Six APIs in [screen modes](../tests/fixtures/screen-modes.ndjson) and [workspace replay](../tests/fixtures/workspace.ndjson) |
| Command discovery | Command palette, provider matching and reusable help panels | Six APIs in [workspace replay](../tests/fixtures/workspace.ndjson) and [help panels](../tests/fixtures/help-panels.ndjson) |
| Styled text and wrapping | Styled spans, folding, wrapping, alignment and ellipsis | Six APIs in [text flow](../tests/fixtures/stylesheet-text-flow.ndjson). Native [grapheme cases](../crates/termite/tests/rich_text.rs) |
| Markup links and Markdown | Link activation, heading navigation, viewport reflow, italic emphasis, bold, strikethrough, and focused styled links | Six APIs in [Markdown viewport](../tests/fixtures/markdown-text-flow.ndjson), [Markdown attributes](../tests/fixtures/markdown-attributes.ndjson), [standalone link](../tests/fixtures/standalone-link.ndjson), and [gallery steps 102–116](../tests/fixtures/gallery-content.ndjson#L102) |
| Text fields and validation | Masking, suggestions, retained input and pointer selection | Six APIs in [gallery steps 7–14](../tests/fixtures/gallery-content.ndjson#L7) and [pointer editing](../tests/fixtures/editor-pointer-selection.ndjson). Native [validation cases](../crates/termite/tests/editor.rs) |
| Multiline editor | Soft wrap, caret and selection, history and syntax-colored cells | Six APIs in [soft wrap](../tests/fixtures/editor-soft-wrap.ndjson) and [gallery steps 121–144](../tests/fixtures/gallery-content.ndjson#L121) |
| Logs and structured values | Entry and line retention, tail following and per-write scrolling with optional animation, output routing, styled values, wrapping, width negotiation, deferred writes, markup, highlighting, inline attributes and rendered widget snapshots | Six APIs in [log operations](../tests/fixtures/log-operations.ndjson), [wrapped log entries](../tests/fixtures/log-wrap.ndjson), [line limits](../tests/fixtures/log-line-limit.ndjson), [output routing](../tests/fixtures/application-output.ndjson), [formatted writes](../tests/fixtures/log-text-format.ndjson), [log attributes](../tests/fixtures/log-attributes.ndjson), [representation highlighting](../tests/fixtures/log-repr-highlight.ndjson), [custom highlighting](../tests/fixtures/log-highlight-rules.ndjson), [renderable writes](../tests/fixtures/log-renderable.ndjson), [per-write scrolling](../tests/fixtures/log-write-scroll.ndjson), [width controls](../tests/fixtures/log-width-options.ndjson), [deferred writes](../tests/fixtures/log-deferred-writes.ndjson) and [animated scrolling](../tests/fixtures/log-animated-scroll.ndjson). Native [scrolling, snapshots and error recovery](../crates/termite/tests/log_view.rs) |
| Toggle and choice controls | Button activation, toggles, exclusive and multiple selection, and disabled options | Six APIs in [counter verifier](../tests/verify_foundation.py) and [gallery steps 145–171](../tests/fixtures/gallery-content.ndjson#L145) |
| Lists and trees | List activation, viewport scrolling, keyed selection retention, tree expansion and deferred directory results | Six APIs in [list viewport](../tests/fixtures/list-viewport.ndjson), [directory steps 38–51](../tests/fixtures/gallery-content.ndjson#L38), and [list and tree steps 185–204](../tests/fixtures/gallery-content.ndjson#L185) |
| Data tables | Keyed selection, programmatic cursor movement and animated reveal, axis-specific cursor navigation, configurable cursor color precedence, pointer activation and hover, configurable header height and cell padding, pinned bands, row labels, attributed multiline cells, paging, sort and measured widths | Six APIs in the [table cases](../openspec/changes/specify-upstream-feature-parity/catalog-evidence.md#widget-cases), [cell text attributes](../tests/fixtures/data-table-text-attributes.ndjson) |
| Tabs and content containers | Tabbed content, keyboard and pointer selection, configurable dividers and active underlines, collapsible regions, focus recovery and retained editing state | Six APIs in [gallery steps 73–84](../tests/fixtures/gallery-content.ndjson#L73) and [content switching](../tests/fixtures/stylesheet-display.ndjson). Native [pane cases](../crates/termite/tests/panes.rs), [tab strip](../tests/fixtures/tab-strip.ndjson) |
| Labels and structural widgets | Screen title and subtitle overrides, expandable headers, compact footer hints with alias deduplication, pointer activation and optional animated scrolling, labels, separators, placeholders, large digits and welcome text | Six APIs in [screen titles](../tests/fixtures/screen-titles.ndjson), [header expansion](../tests/fixtures/header-expansion.ndjson), [footer actions](../tests/fixtures/footer-actions.ndjson), [footer scrolling](../tests/fixtures/footer-scroll.ndjson), [footer animation](../tests/fixtures/footer-animation.ndjson), [footer presentation](../tests/fixtures/footer-presentation.ndjson), [structural sizing](../tests/fixtures/stylesheet-chrome-sizing.ndjson), [structural alignment](../tests/fixtures/stylesheet-chrome-alignment.ndjson), and [gallery steps 192–195](../tests/fixtures/gallery-content.ndjson#L192) |
| Progress and indicators | Determinate, inline and indeterminate progress, plus a responsive thin gauge with a labeled, independently styled track | Six APIs in [gallery steps 66–69](../tests/fixtures/gallery-content.ndjson#L66), [gauge cases](../tests/fixtures/gallery-content.ndjson#L174), and [line gauge](../tests/fixtures/chart-and-gauge.ndjson#L8) |
| Charts and sparklines | Clipped line plots, labeled axes, colored legends, grouped bars, and multi-row sparklines with missing values, styled samples, and custom fill glyphs | Six APIs in [gallery steps 66–71](../tests/fixtures/gallery-content.ndjson#L66), [chart resize and labels](../tests/fixtures/chart-and-gauge.ndjson), and [sparkline presentation](../tests/fixtures/sparkline-presentation.ndjson) |
| Canvas and drawing primitives | Points, line and shape drawing, clipped regions, clear, fill, mapped coordinates, single-cell markers and explicit 2×4 Braille dots | Six APIs in [gallery drawing cases](../tests/fixtures/gallery-content.ndjson#L172), [point checkpoints](../tests/fixtures/gallery-content.ndjson#L194), and [drawing marker replay](../tests/fixtures/drawing-markers.ndjson) |
| Calendar and decorative rendering | Leap-day selection, featured dates, per-date event styles, keyed event replacement, configurable headings, compact sizing, styled adjacent dates with pointer navigation, and decorative cell drawing | Six APIs in [calendar steps 61–65](../tests/fixtures/gallery-content.ndjson#L61), [calendar events](../tests/fixtures/calendar-events.ndjson), and [calendar presentation](../tests/fixtures/calendar-presentation.ndjson). Original decorative artwork uses the [drawing contract](../openspec/specs/visualization-widgets/spec.md) |
| Frame buffers and custom widgets | Keyed cell buffers, visual output, wide-cell ownership and native drawing | Six APIs in the [gallery drawing cases](../tests/fixtures/gallery-content.ndjson#L66). Native [allocator and drawable tests](../crates/termite/tests/alloc_profile.rs) compare custom buffer drawing with the document path |
| Terminal viewport modes | Headless replay, fullscreen lifecycle, fixed clipping and inline scrollback | Six APIs in [transport replay](../tests/fixtures/transport.ndjson). Native fixed/inline [PTY cases](../tests/verify_transport.py) |
| Backend selection | Capability discovery, unsupported profile handling and opt-in fullscreen adapters | Six APIs in [transport replay](../tests/fixtures/transport.ndjson). [ABI probe and native optional backend PTYs](../tests/verify_transport.py) |
| Browser transport | Session origin handling, pointer hints, input, resize, attributed frame parity and disconnect | Local Chromium client and browser host passed. The hosted Chromium candidate run is pending. [Browser verifier](../tests/verify_browser.cjs) |
| Alloc-only Rust profile | Allocating cell renderer, drawing and host frame equivalence | Native Rust [embedded example](../examples/embedded) and [equivalence tests](../crates/termite/tests/alloc_profile.rs) |
| Deterministic replay and snapshots | Input and resize replay, styled snapshots and deterministic SVG | Six APIs in [workspace replay](../tests/fixtures/workspace.ndjson) and [SVG export replay](../tests/fixtures/transport.ndjson#L17) |
| Live stylesheet and diagnostics | Valid reload, rejection with retained styles, and file diagnostics | Six APIs in the [dashboard contract](../tests/verify_dashboard.py). Native [file watcher tests](../crates/termite/tests/authoring.rs) |
| Authoring and integration helpers | Per-language view construction with matching frames | Six APIs in [authoring replay](../tests/fixtures/authoring.ndjson) and [public helper guide](transport-protocol.md#compose-a-view) |
| Feature and API coverage | Expected action, state and frame comparisons across independently built consumers | Six APIs in the [source-archive verifier](../tests/verify-consumers.sh). Full case-level release validation remains open in the [catalog evidence](../openspec/changes/specify-upstream-feature-parity/catalog-evidence.md) |
| Compatibility and installed artifacts | Original clients exercising ABI 1.29, unsupported status, and isolated installs | Five legacy foreign APIs in [foundation compatibility](../tests/verify_foundation.py). Six current APIs in [installed verification](../tests/verify-consumers.sh) |
| Upstream integrations and assets | Language helpers, native drawing composition and original example gallery | See [authoring equivalents](transport-protocol.md#compose-a-view) and [gallery](../README.md#screenshot-gallery). Upstream-specific integration mapping remains open in the [release audit](../openspec/changes/specify-upstream-feature-parity/release-audit.md) |

The workspace manifests, lockfile, and 11 locked Cargo graphs passed the
Ratatui exclusion check with Rust 1.88. The graphs cover default Rust and FFI,
each optional backend through both interfaces, browser, alloc-only, and the
all-feature workspace across all targets. The same verifier runs in the Ubuntu
and macOS jobs. [Dependency profile verifier](../tests/verify_dependency_profiles.py)
· [Consumer workflow](../.github/workflows/foundation.yml)
