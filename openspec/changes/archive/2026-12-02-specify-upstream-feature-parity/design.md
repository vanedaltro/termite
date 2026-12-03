# Design for upstream feature parity

## Context

The [foundation](../2026-11-27-establish-termite-foundation/design.md) defines a retained Rust runtime, private rendering adapter and versioned C ABI. This proposal specifies observable behavior at pinned upstream revisions. The [inventory](feature-inventory.md) links each feature family to a requirement.

## Decisions

### Compose retained components over a cell rendering interface

Keep stable node identity, input routing, widget state and layout in Termite. A measure and arrange pass computes integer boxes before paint. Scroll offsets and ordered layers affect both clipping and hit testing. The compositor resolves decorations and blends cells before handing a Termite-owned frame to the terminal adapter. Publish Termite-owned geometry, styled text, frame and custom drawing interfaces so applications can build on the same surface in every language.

### Replace the Ratatui terminal adapters

Use the existing Termite cell and frame types for diffs and route terminal output through a private adapter. Preserve wide-grapheme occupancy, stale-cell clearing, style reset, cursor and clipping behavior. Keep session ownership and input normalization in the existing runtime. Reimplement fullscreen, fixed and inline output with Crossterm and implement the existing opt-in Termina, Termion and Termwiz features using their terminal I/O APIs directly. Preserve backend identifiers, negotiation, documented unsupported results, and restoration after close and startup failure. Compare output and actions using the existing fixtures before removing Ratatui from the manifests and lockfile. Check default, optional, all-feature and alloc-only graphs for each declared target, including the foreign ABI crate.

### Resolve state, styles and motion before paint

Resolve selectors against the active component tree and semantic theme tokens. Preserve the last valid stylesheet on reload and use explicit invalidation for layout, paint and composition. A session time source drives animations, debounce and timers. Headless tests control time and input. Animated table reveals use the same clock as log scrolling, sample integer offsets from the last position, and resolve the destination from the selected keys and current viewport. Background work delivers results through the owner thread and uses owner and group identity to make cancellation and late completions observable.

### Arrange stylesheet grids and edge widgets

Resolve container layout and child placement through the stylesheet cascade before measuring tracks. For a stylesheet grid, assign displayed flow children to cells in authored order and skip slots occupied by earlier spans. Repeat the authored track sequence to the configured counts, derive the row count from placement when it is omitted, and clamp a span to the available tracks when computing its rectangle. Resolve cell, fractional, percentage and intrinsic tracks in the measurement pass. Reuse integer track placement where it gives the same observable geometry. Apply margins, child sizing and clipping within the resulting slots. [Textual 8.2.8 grid implementation](https://github.com/Textualize/textual/blob/v8.2.8/src/textual/layouts/grid.py)

Textual measures automatic tracks using single-track children. Termite also measures spanning children so they can contribute to a grid's intrinsic dimensions. In bounded axes, positive fractional tracks divide the space left by fixed and automatic tracks. The [span-sizing replay](../../../../tests/fixtures/grid-span-sizing.ndjson) records Termite's layout and clipping rules.

Reserve stylesheet splits sequentially, then position stylesheet docks against the remaining rectangle. Docks on a common edge contribute their maximum extent to the reservation for ordinary flow. Check mixed edges, same-edge overlap, layer order, and resize in the acceptance fixtures. Preserve explicit positions and sequential reservations supplied by the existing typed grid and dock nodes. [Textual 8.2.8 layout arrangement](https://github.com/Textualize/textual/blob/v8.2.8/src/textual/_arrange.py)

### Extend the shared ABI with data and capabilities

Every shared feature has a documented Rust entry point, C representation and idiomatic wrapper in C++, Python, Go and Lua. Prefer batched data for view submission, custom drawing and collection updates. Transport capabilities and integration profiles are discoverable. Rust's alloc-only profile covers cell rendering and alloc-compatible widgets. Rust macros and Python conventions get host-idiomatic equivalents. Native transport integrations may have platform constraints. Specify any alternate backend limitations and unsupported behavior in their acceptance matrices.

### Keep behavior consistent across transports

Terminal and browser adapters normalize inputs and emit frames through the same runtime. Live terminal modes require restoration checks. Browser transport needs its own protocol, session lifecycle and security review before implementation. Test logical rendering with a common headless fixture, real terminal behavior with pseudoterminals, and browser interaction with an installed client. The graphical parity claim refers to the pinned catalog and requires evidence for each applicable row.

## Sequencing and risks

Start after the reviewed foundation. Establish geometry, compositing and style before a large widget catalog. Add interaction and content once those contracts can support retained editing and focus. Deliver advanced visual widgets, tooling, transports and opt-in profiles when their prerequisites are in place. Define backend and browser limits before declaring those profiles supported. The initial implementation plan will set toolchain baselines, performance budgets and platform release gates using measured evidence.

## Milestone 6 implementation and verification

1. Close the application and navigation gaps in the retained session. Use keyed owner generations for typed messages, worker and timer ownership, and lifecycle events. Route pointer boundaries and focus notifications through the mounted tree, and validate saved focus when restoring a screen mode. Compute reusable help from the same winning bindings used by dispatch. Reuse the existing terminal session guard when suspending or routing background output.
2. Extend measure and arrange using Termite's integer geometry. Resolve child constraints, dock reservations, and scroll extents before paint. Use the arranged clips and layer order for hit testing. Keep viewport-relative geometry and logical scroll position distinct so focus reveal and resize clamp predictably.
3. Extend the existing stylesheet parser and resolver. Resolve variables, selectors, reset and precedence before applying typed paint values. Share the resolved geometry and state with the compositor for borders, titles, hatches, links and scrollbars. Compose overlapping pane edges using the existing margin and placement rules. The border merge modes combine directional strokes on the shared cells, with the later pane supplying style and retaining its geometry and input order. Check logical cells and terminal degradation separately where capabilities affect output.
4. For each shared behavior, implement it once in Rust and expose it through the versioned ABI and the five foreign APIs. Preserve existing symbols and semantics and use capability discovery for additive features. Rerun earlier replays with compatible consumers.
5. Reconcile the inventory with the pinned Textual documentation and built-in exports, then keep an evidence index keyed by individual upstream behavior. Each case records its public entry point, fixture or test, assertion, applicable languages and profiles, and verification result at a named revision. Use action and state assertions alongside styled cells where an interaction is involved. A single case may cover multiple catalog names when its assertions identify each one. A grouped passing suite without case references cannot satisfy the release check.
6. Stage clean consumers for Rust, C, C++, Python, Go and Lua on Ubuntu 24.04 and macOS 15. Check Rust through an isolated Cargo consumer and test bindings with the distribution artifacts and install instructions declared for each language. Retest the Milestone 5 PTY, Chromium and bare-metal profiles. Record capabilities, fallbacks and unsupported combinations in the public matrix. Use tagged upstream interface names to document behavioral equivalents.


## Maintainer review

The [inventory](feature-inventory.md), [requirements](specs), and [task list](tasks.md)
define the release scope. The table groups the remaining designs for
review. A group decision can include changes to any of its linked
designs. Implementation follows the recorded scope and the
case-level checks in the [catalog evidence](catalog-evidence.md).

| Group | Designs | Decisions to review |
| --- | --- | --- |
| Layout and placement | [Cumulative cell edges](#proposed-cumulative-rounding-for-stylesheet-flow), [fractional size bounds](#proposed-fractional-size-bounds), [width expansion](#proposed-optimal-width-expansion), [stream layout](#proposed-stylesheet-stream-layout), [screen overlays and constraints](#proposed-screen-overlays-and-placement-constraints), [aligned reveal and scroll motion](#proposed-aligned-reveal-and-scroll-motion) | Agree on rounding and fractional constraints, nested width measurement, stream append and retained scrolling, and active-screen bounds and hit order. |
| Text, styles and editor | [Line padding](#proposed-stylesheet-line-padding), [rendered tabs](#proposed-tab-stops-in-rendered-text), [paragraph trimming](#proposed-paragraph-wrap-trimming), [TextArea tabs and focus](#proposed-textarea-tab-stops-and-tab-key-modes), [TextArea grammars and themes](#proposed-textarea-syntax-profiles), [field completions](#proposed-field-completion-providers), [template placeholders](#proposed-template-placeholders), [template group commands](#proposed-template-group-commands), [stylesheet transitions](#proposed-stylesheet-transitions), [terminal color policy](#proposed-terminal-color-policies), [widget part styles](#proposed-widget-part-styles) | Agree on the measurement and source-offset rules, optional grammar catalog and trusted registration, transition timing and reduced motion, and final color conversion and snapshot compatibility. |
| Interaction and contextual help | [Radio modes](#proposed-standalone-radio-buttons-and-radio-sets), [floating Select](#proposed-floating-select-menu), [tab indicator and reveal](#proposed-animated-tab-track-and-active-tab-reveal), [KeyPanel and HelpPanel](#proposed-key-and-help-binding-tables), [styled widget labels](#proposed-styled-widget-labels), [structured list items](#proposed-structured-list-items), [inline chrome styles](#proposed-inline-header-and-footer-styles), [output subscriptions](#proposed-application-output-subscriptions), [clipboard export and bell](#proposed-clipboard-export-and-terminal-bell) | Agree on selection and dismissal, tab geometry, scoped metadata and availability, label action routing, capture delivery, and transport effects. |
| Pointer, screen and content | [Click chains](#proposed-click-chains), [maximize and restore](#proposed-screen-maximize-and-restore), [incremental Markdown](#proposed-incremental-markdown), [cross-widget selection](#proposed-cross-widget-selection-and-copy), [bulk tree expansion](#proposed-bulk-tree-sibling-expansion) | Agree on chain resets, retained focus and presentation, scroll anchoring, clipboard text order, and multiple directory requests. |
| Tooltips, notifications, loading and structural widgets | [Hover tooltips](#proposed-automatic-hover-tooltips), [timed notifications](#proposed-timed-notifications), [loading indicators and covers](#proposed-loading-indicators-and-component-covers), [header clock](#proposed-header-clock), [rules and digits](#proposed-oriented-rules-and-formatted-digits) | Agree on pointer routing, expiry and dismissal, cover blocking, wall-time replay, and rule and digit layout and selection. |
| Visualization | [Subcell raster](#proposed-subcell-raster-for-drawing-and-charts), [chart axes, legends and datasets](#proposed-chart-axes-legends-and-datasets), [sparkline summaries](#proposed-sparkline-bucket-summaries), [progress colors and statuses](#proposed-progress-bar-gradient-and-status) | Agree on occupancy and color composition, tick and legend layout, fractional projection, bucket reducers, gradient fill and status slots. |
| Capability discovery | [Named document features](#proposed-named-document-features) | Agree on a discovery path for features beyond the legacy mask and how older libraries report its availability. |
| Reconciled documentation behaviors | [Reconciliation follow-ups](#proposed-documentation-reconciliation-follow-ups) | Agree on the opt-in surfaces for breakpoints, maximization, text selection and click chains, input restrictions, keymaps, system commands, fuzzy ranking, component notifications, deferred mounting, item grids, scroll anchoring and editor cursor decorations. |

The proposed delivery order starts with layout and text geometry.
The maintainer approved the layout and placement group for implementation.
Overlay placement supports floating Select, rendered tab geometry
supports the editor, and the shared raster supports chart markers.
Independent work can proceed within the scope of each reviewed design.
The previously approved [text attribute design](#proposed-text-attribute-compatibility)
already has local implementation and profile evidence in the
[release audit](release-audit.md).

Review also covers the declared release hosts of Ubuntu 24.04 and
macOS 15, with Chromium on Ubuntu and a dedicated
`thumbv7em-none-eabihf` build. The [support matrix](../../../../docs/support-matrix.md)
records local checks separately from hosted results. Release and
archive depend on implemented acceptance cases, hosted verification,
and confirmation of the archived change on remote `main`.

## Proposed bulk tree sibling expansion

Use Shift+Space to expand all eligible siblings of the current node
when they are all collapsed. Otherwise collapse the siblings. Keep
the current node selected and reveal it after the layout changes.
Reuse individual branch state and let each unloaded directory
request its own provider ticket. Keep results keyed to each mounted
owner and reject stale tickets after removal or incompatible
replacement. Verify multiple pending requests, failure and retry,
mixed expanded state, resize, and mounted keyboard input.
[Mounted comparison](catalog-evidence.md#tree-branch-navigation-and-sibling-expansion)

Implementation notes:

- Shift+Space is always on, matching the pinned binding. Before this
  change the tree left the key unhandled, so no existing input changes.
- Termite trees have no single root node, so top-level entries are
  siblings of each other. Upstream returns early only for its root.
- The press emits the existing per-branch events, in sibling order,
  and only for branches whose state changes. Each unloaded or failed
  directory takes the next ticket. A collapsed pending directory
  reuses its outstanding ticket. No new event kind is needed.
- A sibling group with no branches leaves the key unhandled, as Space
  does on a leaf.
- [Replay](../../../../tests/fixtures/tree-sibling-expansion.ndjson) ·
  [Rust tests](../../../../crates/termite/tests/tree.rs)

## Proposed click chains

Track one in-progress press and the last completed chain in the
active screen's pointer routing state. Use the session clock and a
configurable interval defaulting to 500 ms. Match the button, mounted
target generation and release cell when counting consecutive clicks.
A wrong-button release, drag, release off the target, capture change
or screen teardown clears the chain.

Expose the completed click, including its count and mounted target,
through an additive Rust and document poll operation. Preserve
button activation and existing routed inputs. Validate consecutive
counts, exact threshold behavior, movement within a component,
different buttons, cancellation, keyed replacement and modal
isolation through the six APIs and live pointer input.
[Mounted comparison](catalog-evidence.md#consecutive-clicks-and-canceled-gestures)

Implementation notes:

- The document operations are `poll_click` and `set_click_interval`
  (`interval_ms`). Rust exposes `Session::poll_click`,
  `Session::click_interval` and `Session::set_click_interval`. A zero
  interval is rejected with the existing timing error. Each click reports
  its `component`, `button`, release `column` and `row`, release
  `modifiers` and `count`. The session keeps the latest 64 clicks, the
  same limit as focus transitions.
- The click owner is the application capture owner. Without one, it is
  the uncaptured hit at the cell, so editor and scrollbar drags do not
  redirect it. A release must find the same owner under the same
  application capture. The release with `poll_interaction` records the
  click, so routing and button activation are unchanged.
- Following the pinned upstream behavior, a click exactly at the interval
  continues the chain, and moves without a pressed button do not reset it.
  A press that no component owns, such as one outside a modal's bounds, also
  clears the chain. Disabled mouse reports, terminal blur and removal of
  the owner clear it through the existing pointer reset.
- Each screen's view keeps its own chain state. Pushing, popping or
  switching screens releases it, so a modal and the screen beneath it never
  share a chain.

## Proposed screen maximize and restore

Store a maximized component generation in the active screen. Expose
maximize and restore through Rust and the shared document. Allow
direct selection or selection of an eligible ancestor. Compose the
same retained subtree in the screen's presentation area and keep
docked footer chrome available. Limit hits and Tab traversal to the
displayed surface, and resolve the layout again on resize.

Restore normal layout without remounting widgets or clearing edits.
Keep focus if it is still valid and reconcile it when the maximized
owner leaves the view. Verify direct and ancestor requests, rejected
requests, hidden sibling hits, focus order, resize, modal isolation and
remembered state across installed APIs and live transports.
[Mounted comparison](catalog-evidence.md#screen-maximize-and-restore)

Implementation notes:

- Each screen view stores the maximized `ComponentId`. Rust exposes
  `Session::maximize`, `Session::maximize_container`,
  `Session::restore_maximized` and `Session::maximized`. The document
  adds `maximize` with an optional `container` flag, `restore_maximized`
  and `maximized`.
- Eligibility follows Textual's default and override. Focusable
  components qualify, but scroll containers do not, matching Textual's
  `ScrollableContainer`. The scene field `maximizable` and the
  `Node::maximizable` method set the eligibility explicitly. A container
  request requires an eligible component, then picks its nearest
  eligible ancestor or falls back to the component. Unmounted, hidden or
  ineligible requests return an error and leave the state unchanged.
  Textual returns `False` for these requests.
- The footer chrome that remains is the `footer` nodes that are children
  of the maximized component's ancestors. This corresponds to Textual's
  default `ALLOW_IN_MAXIMIZED_VIEW = "Footer"` for screen children. The
  footers keep their natural height at the bottom edge.
- The maximized component receives the remaining area in the same way as
  a screen root. Paint keeps its real ancestor path, so selectors resolve
  as they do in the normal layout. Textual keeps a configured height such
  as an Input's three rows. Termite has no comparable intrinsic height
  for the maximized root.
- Textual's `-maximized` classes and Escape-to-minimize binding were not
  part of this first step. The
  [reconciliation follow-up](#proposed-documentation-reconciliation-follow-ups)
  adds Escape restoration and the screen's maximized-view state.
- When the maximized mounting is unmounted, replaced or hidden, the
  normal layout returns. Restoring reveals the focused component, like
  Textual's `minimize`.

## Proposed incremental Markdown

Add append and finish operations for a mounted Markdown viewer.
Retain source in the viewer and parse successive writes as one
document. Recompute the unfinished suffix and any earlier content
whose meaning changes when new references or block syntax complete.
Keep earlier rendered blocks when their meaning stays stable.

Preserve the reader's scroll anchor. Advance an optional tail anchor
only while it remains engaged. Keep heading navigation, styled cells
and visible link targets in sync with the completed parse. Scope
updates to the viewer's mounted generation. Verify split emphasis
and links, headings, keyed replacement, reading away from the tail,
and completion across the installed APIs.
[Mounted comparison](catalog-evidence.md#streamed-markdown-and-split-inline-markup)

Implementation notes for ABI 1.81:

- `MarkdownDocument` retains its source. An append keeps the rendered
  spans and headings before a checkpoint and parses the rest again. The
  checkpoint is the line start of the last top-level block that begins
  at or before the last complete line. That block stays open because a
  later line can change its role, for example by making a paragraph
  line into a table header or by completing a table row. A
  document with link reference definitions is parsed again in full.
  Native tests compare every split of a corpus and 600 generated
  streams with a complete parse.
- `append_markdown` replies with `retained_bytes`, the length of the
  kept source prefix. `finish_markdown` replies with `changed`. An
  append after finish, or to a key that is not a mounted viewer, is
  rejected.
- The tail anchor is opt-in through `tail_anchor` on the viewer and
  `MarkdownView::with_tail_anchor`. It starts engaged. A heading jump
  or scrolling above the last row releases it, and keys or the wheel
  that reach the last row engage it again.
- A keyed resubmission whose authored source matches the streamed
  viewer's original source keeps the streamed document and its
  viewport. A changed source replaces it. Updates go to the viewer
  mounted under the key on the active screen.
- The streamed text shows incomplete markup literally until a later
  write completes it, as in the pinned upstream stream.

## Proposed cross-widget selection and copy

Allow read-only text components to opt into selection. Track the
active screen's pointer range by mounted component generation and
source grapheme boundaries. Resolve endpoints from the same clipping
and text layout used to paint. Highlight the selected visible
graphemes and serialize plain text in visible node order. Preserve
authored hard breaks, join successive nodes with a newline, and
preserve soft wraps as display geometry. Expose inspection and copy
through the existing clipboard state and an additive document operation.

Exercise styled and wide spans, wrapped rows, reversed drags, resize,
scroll clipping, and screen teardown. Keep editable selections and
ordinary link clicks routed through their existing owners. Verify
selection paint and copied text through installed APIs and live input.
[Mounted comparison](catalog-evidence.md#cross-widget-selection-and-copy)

Implementation notes:

- The opt-in is `selectable: true` on `label`, `rich_text` and `markup`
  nodes, or `Node::with_text_selection(true)` in Rust. Other nodes reject
  it at submit. Selection is per node, not per screen. The drag, double-click
  and triple-click screen selection in the follow-up design builds on it.
- Each end is a component generation and a source byte offset on a grapheme
  boundary. Rendered glyphs now carry the byte offset of their source
  grapheme (`TextGlyph::source`). Painting records the visible glyphs of
  selectable nodes, and the pointer maps to the caret before the grapheme
  under it. That follows the pinned probe, which ends at the fifth-cell
  boundary. Past the end of a row the caret follows the row's last
  grapheme, and on an empty row it moves to the next painted grapheme.
- Visible node order is the displayed pre-order of selectable nodes, so
  inactive panes are skipped. Nodes between the ends are copied even when
  scrolled or clipped out of view. Highlighting covers only painted cells.
  Selected cells use the existing editor selection style.
- Selection lives in the screen's routing state. A pushed screen starts
  empty, the covered screen keeps its selection, and a popped screen's
  selection is discarded. Unmounting an end clears it, and text updates
  clamp the ends.
- Selection never consumes pointer input. A press on a link still activates
  it and leaves an empty selection. A press on any other component, including
  an editor, clears the text selection.
- Inspection and copy are application operations: `text_selection`,
  `copy_text_selection`, which writes the session clipboard, and
  `clear_text_selection`. No key is bound to copy by default, because
  Ctrl+C already interrupts. The live checks copy on release from the host.

## Proposed documentation reconciliation follow-ups

The [documentation reconciliation](catalog-evidence.md#documentation-and-export-reconciliation)
found twelve pinned behaviors without an inventory entry. Each is
proposed as an opt-in scene, session or field option in the shared
document protocol, so sessions and fixtures that omit the option stay
byte-for-byte unchanged. Each implementation adds one shared replay
fixture, named in its task, that runs through all six installed APIs.

- **Breakpoints** are a session or screen declaration of ordered
  `(threshold, class)` pairs per axis. The resolver adds the matching
  class to the active screen before selector matching. A screen
  declaration replaces the session declaration for that axis.
- **Maximization** is a screen view state that holds one component key
  and its generation. Layout arranges only that subtree in the screen's
  content area. Painting and hit testing skip other nodes and keep their
  retained state. Escape restores the previous state unless the screen
  opts out. A component may maximize when it can take focus, unless its
  explicit permission overrides this.
- **Click chains** count completed primary clicks on the same
  component within a configurable interval on the session clock. The
  default interval is 500 ms. **Screen text selection** builds on the
  chain count. It reuses the rendered text of static content and its
  cell-to-source mapping and delivers copied text through the proposed
  clipboard effect.
- **Input restrictions** run before an edit is committed, so a rejected
  edit leaves the value, caret, undo history and validation state unchanged.
- **Keymaps** map binding identifiers to replacement chords and apply
  atomically through the existing scoped-binding resolution and key hints.
- **System commands** are a built-in command provider that is
  registered only on request. **Fuzzy ranking** is a per-query matching
  mode. The existing case-insensitive term matching stays the default.
- **Component notifications** for show, hide, resize, capture and
  release are subscribed per key and reported through a poll operation.
  They are not added to the existing focus or pointer-boundary replies.
- **Deferred mounting** mounts a marked subtree after the parent's
  first frame. Staged mounting adds one child per session clock step.
- **Item grids** and **scroll anchoring** reuse the stylesheet grid and
  the scroll-region offset state. Anchoring is released when the offset
  leaves the end of the region and restored when it returns there.
- **Editor cursor decorations** style the cursor row and the matching
  brackets in the paint pass only. Caret blinking uses the session clock
  and is suppressed by reduced motion.

### Implementation notes

- Textual rings the terminal bell for a restricted keystroke by default.
  Termite reports a `restricted` widget event instead and emits the bell
  only when the field requests it. This keeps restriction independent of
  the [bell transport effect](#proposed-clipboard-export-and-terminal-bell).
- Input restrictions are the field option `restrict` with `type`,
  `pattern`, `max_length` and `bell`, and Rust's `FieldRestriction`. Like
  Textual's `Input.replace`, each edit checks the value it would produce
  against length, then pattern, then the pinned `integer` and `number`
  expressions, so deletions, cuts, applied suggestions and accepted
  completions are restricted too. A paste is checked as one edit after the
  existing field normalization turns line breaks into spaces. Textual
  instead keeps the first pasted line.
- `max_length` counts graphemes, like the `length` validator and the
  caret. Textual counts code points, so the two differ only for combining
  sequences. Zero is rejected rather than meaning no limit.
- Textual's `type` also adds an Integer or Number validator. Termite
  keeps restrictions independent of validation, so applications pair
  `type` with an `integer` or `number` validator when they need one.
- Submitted values, undo and redo are not checked, as Textual does not
  check assigned values. A restricted cut leaves the session clipboard
  unchanged, while Textual copies before the rejected deletion. Templates
  already filter their slots, so a templated field rejects `restrict`.
  The replay case is `tests/fixtures/field-restrictions.ndjson`. The live
  terminal check verifies the bell byte only for a field that opts in.
- The event `Load`, `suspend_process`, process exit codes, URL opening,
  file delivery, signals and data binding belong to the host language.
  The [catalog evidence](catalog-evidence.md#mapped-documentation-families)
  records them as host-owned rather than as new runtime features.
- The fuzzy score is an ordering contract, not a numeric one. Release cases
  assert relative order and matched character offsets but not Textual's
  floating-point scores.
- Fuzzy ranking is `mode: "fuzzy"` on `begin_command_query`, and the default
  is `terms`. A terms query omits `mode` from its reply and `offsets` from
  its matches, so existing replies are unchanged. Like Textual's command
  palette, a fuzzy query trims the text and matches labels only, not
  descriptions. Matches are ranked by descending score across providers, and
  a stable sort keeps provider and entry order for equal scores, as
  Textual's `sorted` does.
- `fuzzy_match` reproduces `FuzzySearch.match`: the substring shortcut with
  its 1.5 and 2.0 boosts, the bounded candidate positions, word-start and
  group scoring, and the first offsets in enumeration order among equal
  scores. Textual enumerates every offset combination. Termite searches by
  query index, position and group count, which bounds repetitive labels to
  polynomial time. A one-off comparison against the pinned matcher on 7,824
  random query and label pairs (1,724 matches) with mixed case, spaces,
  punctuation and `é` agreed on every score and offset. Native tests keep the pinned probe values.
- Offsets are character positions in the lowercase label. They equal label
  positions unless lowercasing expands a character, as with `İ`, and Textual
  reports the same positions. Unlike Textual's highlight, the offsets keep a
  matched space, and the host decides how to paint it.
- An empty or blank fuzzy query returns every published entry with empty
  `offsets` in provider order. Termite providers publish entries for every
  query, so this is how they offer Textual's discovery hits.
- Component notifications use `component_notifications` with `key` and
  `enabled` to subscribe one mount, and `poll_component_notification`
  returns one notification at a time, like `poll_click`. Show, hide and
  resize are diffs of painted frames against the last reported state, as
  Textual derives Show and Hide from compositor reflows, so a hide and show
  between two frames report nothing. Capture and release are recorded at
  each capture change, and a moved capture reports `release` before
  `capture`, as Textual posts MouseRelease before MouseCapture.
- The first frame after subscribing reports `show` and `resize` for a
  displayed mount, which stands in for Textual's Resize at mount. Hidden
  mounts keep their last reported size, so showing one again reports
  `resize` only when the allocation changed.
- `size` is the allocation inside border and padding, and `virtual_size`
  is the scrollable extent. Both equal the content size outside scroll
  regions. Capture follows the application owner and the editor drag owner.
  Scrollbar drags are excluded, because Termite scrollbars are not
  components. Textual instead captures the separate ScrollBar widget.
- Mounts on a suspended screen are skipped rather than hidden, and their
  last reported state remains. Unsubscribing keeps notifications already
  queued, and unmounting discards them. The queue keeps the latest 256.
- Escape restoration follows Textual's `App.on_event` check, which runs
  before priority bindings. An unmodified Escape press or repeat restores
  the maximized component before bindings, widgets, Select dismissal and
  modal pop, and the routed outcome is `updated`. A modified Escape and a
  release keep their existing routing. The legacy `Input::Escape` also
  restores instead of reporting `quit` while something is maximized.
- The opt-out is per screen. `set_escape_to_restore` and
  `Session::set_escape_to_restore` change the active screen only, and
  every pushed screen, modal and mode starts enabled. Textual's
  application-wide `ESCAPE_TO_MINIMIZE` default has no separate session
  setting, because each screen already starts enabled.
- Termite has no screen node to carry Textual's `-maximized-view` class.
  The `:maximized-view` selector state matches every node of a screen
  while it presents a maximized component, so `#form:maximized-view`
  and `Footer:maximized-view` act like Textual's `Screen.-maximized-view`
  descendant rules. Textual's default maximized-view stylesheet (hatch,
  centering) and the widget's `-maximized` class are not added. A suspended
  screen under a modal resolves the state from its own maximized
  component. The replay case is `tests/fixtures/screen-maximize-escape.ndjson`,
  separate from the earlier `screen-maximize.ndjson`, which stays
  unchanged.
- Keymaps are session state that `set_keymap` replaces and `update_keymap`
  merges. Effective chords are resolved from the declared bindings on every
  lookup, so a whole keymap, including a swap of two chords, takes effect
  in one step and an empty keymap restores the declared chords. Entries
  can name identifiers that are registered later, and they survive
  unmounts. Textual takes keymap values as comma-separated key strings.
  Termite takes an array of structured shortcuts and rejects blank
  identifiers, empty entries and duplicate chords. A rejected keymap
  leaves the previous one in place.
- Textual drops a binding of the same node whose key a remapped binding
  takes and passes it to `handle_bindings_clash`, which does nothing by
  default. Termite shadows the declared chord of a same-owner binding in
  the same way and returns the shadowed bindings from both keymap
  operations. Across owners the usual priority and scope precedence
  applies. When remapped bindings of one owner share a chord, the earlier
  registration wins. Key hints list a remapped binding once per effective
  chord.
- Deferred and staged mounting is the node field `mount` (`deferred` or
  `staged`, with `stage_interval_ms`). Rust has `Node::deferred`,
  `Node::staged` and `Node::with_mount(MountMode)`. Pending nodes are held
  outside the active tree, so queries, focus, updates, task owners and hit
  testing treat them as unmounted. Validation still covers their keys.
  Only children of rows and columns can be deferred, and only rows and
  columns can stage. Other placements are rejected.
- Mounts after a submit are reported by `poll_deferred_mounts`, which also
  lists the pending keys. The submit reply reports only the nodes it mounts.
- Textual's Reveal mounts its first child right away and each later child
  20 ms after the previous one. Termite mounts the first staged child after
  the container's first frame, like a deferred node, so the empty container
  is painted once. Later children follow on clock steps at least the
  interval apart, which defaults to 20 ms. A step is `advance_clock` or any
  frame refresh, so live and browser sessions advance stages on their
  realtime clocks. A step mounts at most one child per stage, so each child
  arrives in order on its own step even after a long pause.
- A node that mounts when nothing has focus can receive the default focus,
  as with any submitted focusable node. Each screen keeps its own pending
  nodes. A suspended screen keeps them until it is shown and painted again.
- System commands use `set_system_commands` with `provider` and
  `quit_action`. Both are off by default and independent. The built-in
  provider is named `system`. The session fills its entries when a query
  begins, so hosts never publish for it, and an application provider
  cannot use the name while it is enabled. Entries use the pinned labels
  and descriptions in label order, which is Textual's discovery order, and
  carry action `0`. Search follows the query's mode: term matching over the
  label and description by default, and with a fuzzy query the system
  entries are ranked together with application matches, as Textual ranks
  all providers' hits together.
- Each system command runs an existing session operation. Quit reports the
  session quit outcome, Maximize and Minimize call `maximize` and
  `restore_maximized`, Screenshot returns `snapshot_svg` in the reply, and
  Theme starts a query over the registered themes, as Textual pushes a
  theme palette. Later searches filter themes until a theme is chosen, the
  query is cancelled or the screen changes. Textual's theme preview on
  highlight is not modeled, because the host renders the palette. The host
  saves the SVG, and Textual's 0.1 second capture delay is not needed for
  the same reason.
- Keys toggles a per-screen help panel. It reuses the help panel paint at a
  third of the width between 30 and 60 columns. It is painted above the
  screen with a left edge line instead of splitting the layout, and like
  toasts it does not take pointer input. The Keys description follows
  this panel only, not help panels the application mounts.
- Termite has no named quit action, so `quit_action` names the action that
  quits. The hint uses the first winning binding with that action, and the
  chord uses the key hint form `Ctrl+q` rather than Textual's `ctrl+q`. The
  interrupt key keeps quitting when no such binding wins, and an
  application binding on Ctrl+C still takes precedence.
- An item grid is the node field `item_grid` (`min_column_width`, optional
  `stretch_height`, default `true`) on a row or column. Rust has
  `Node::item_grid`, `Node::with_item_grid` and `ItemGrid`. It reuses the
  stylesheet grid's placement, track sizing, gutters, spans and layers. Its
  column count is computed from the content width wherever the grid is
  measured, painted or scrolled, so a vertical scrollbar can drop a column.
  The [item grid replay](../../../../tests/fixtures/item-grid.ndjson) matches
  the pinned Textual geometry at 25, 30, 52 and 9 cells, with and without
  stretching, and with `grid-gutter: 1 2`.
- Textual's formula adds `grid_gutter_horizontal`, which is the row gutter,
  to the column minimum. Termite adds the column gutter, so columns always
  meet the minimum. The two agree when the gutter has one value.
- Rows are automatic unless `grid-rows` is set, as in Textual's
  `height: auto` default. The stylesheet `layout` and `grid-size`
  declarations do not apply. An item grid also counts as an explicit layout
  for named layers, so each layer counts and places its own children.
- `max_column_width` and `regular` are not part of this unit. They can be
  added later as further optional fields.
- Breakpoints are `set_breakpoints` for the session and
  `set_screen_breakpoints` for the active screen, each with optional
  `horizontal` and `vertical` arrays of `[threshold, class]` pairs, as in
  Textual's class variables. Termite has no separate Screen node, so the
  classes match on the active screen's root node. They are resolved from
  the session size whenever selectors run rather than stored on the node,
  so the root keeps its own classes, submits and updates cannot remove
  them, and a resize restyles the next frame without an extra step.
- Like Textual's `_get_breakpoint_classes`, an axis adds no class when the
  size is below its smallest threshold, so "exactly one class" holds only
  when the axis starts at 0. Like `Screen.HORIZONTAL_BREAKPOINTS = []`, an
  empty screen axis removes the session axis, and a missing one inherits it.
- Textual sorts the pairs. Termite requires strictly ascending thresholds
  and unique identifier classes within one declaration, and rejects the
  whole declaration otherwise with `Error::InvalidBreakpoints`.
- Textual updates only the resized active screen, so a background screen
  keeps the classes of its last resize. Termite resolves a screen painted
  under a modal against the current size with its own declaration.
- Screen text selection is the session option `set_screen_selection`
  (`enabled`), read with `screen_selection`, and in Rust
  `Session::set_screen_selection` and `Session::screen_selection`. It is
  off by default and applies to every screen. It builds on the existing
  per-node `selectable` opt-in, so nodes without it are skipped, and the
  drag selection works with the option on or off.
- The completed click from the click chain drives it. A second click
  selects the clicked node's whole text, as Textual's `text_select_all`
  does. A third click selects every selectable node inside the clicked
  node's parent. Textual's `select_container` picks the nearest ancestor
  that `is_scrollable`, which is any widget with a layout or children and
  is therefore the parent. A root node selects only itself. Each press
  still starts a new selection, so the fourth and later clicks of a chain
  select nothing, as in Textual, where each MouseDown resets the selection.
- Ctrl+C copies a nonempty selection with `copy_to_clipboard`, following
  Textual's screen `copy_text` binding, which raises `SkipAction` without a
  selection so the key falls through to the quit handling. The copy runs
  after application bindings and widget routing and before the interrupt.
  The routed outcome is `updated` and the selection stays. Textual's
  `super+c` alternative and Escape clearing are not added.
- The browser host now marks a key press or pointer button as a gesture
  while it routes the input as well as during the application dispatch,
  so the Ctrl+C copy reaches `navigator.clipboard`. Before this change no
  routing step wrote a clipboard effect, so existing copies are unchanged.
- [Replay](../../../../tests/fixtures/screen-text-selection.ndjson) ·
  [Rust tests](../../../../crates/termite/tests/screen_selection.rs)
- Scroll anchoring is the session operation `anchor_scroll` with `key` and
  an optional `anchor` that defaults to `true`, like Textual's
  `anchor(anchor=True)`. It is not a scene field, so the same request covers
  explicit `scroll` nodes and stylesheet-scrolled rows and columns. Rust has
  `Session::anchor_scroll`, `Session::scroll_anchor` and `ScrollAnchor`.
  `scroll_state` adds `anchor` (`following` or `released`) only for an
  anchored region.
- The anchor state follows the stored offset rather than Textual's separate
  `release_anchor` call. Every explicit offset change records whether it
  rests at the end, so a scroll that stays at the end keeps following.
  Textual's `scroll_to` sets the release flag even when the offset does not
  change, which leaves the anchor released at the end. Termite keeps it
  following there. A layout that clamps a released offset to the end
  resumes following, as Textual's `scroll_y` watcher does.
- A following region is moved to the arranged end after layout, and the
  frame is arranged once more at that offset. Like Textual's compositor,
  this ignores overflow locks. Only one follow pass runs per paint, so a
  layout that does not honor the stored offset cannot repeat it. Anchors
  share their region's mount: unmounting drops them, and a region with the
  same key on another screen has its own anchor, so anchoring or clearing one
  leaves the other unchanged. A timed scroll sample is judged against the
  extent its motion was computed in, the last arranged layout, when it is
  taken. A sample that reaches that end keeps following, so content appended
  before the next paint is followed whether or not a paint ran in between.
  A sample that moves only the horizontal offset leaves the anchor as it
  was. When no layout exists yet, the check waits for the next one. An explicit
  `scroll` node keeps taking its submitted `y` while released, as before
  anchoring.

## Proposed named document features

The ABI 1 mask assigns bits 0 through 62. At most one bit remains in
the fixed-width result. Several outstanding additions need independent
feature discovery through the same API in all six languages.

- Add a read-only document operation, provisionally named
  `feature_capabilities`, that returns a sorted list of stable
  lowercase feature names. The shared Rust runtime owns the list,
  and the existing document request and reply functions expose it
  through all foreign bindings. Use the same catalog for document
  and browser clients.
- Publish the operation's first supported ABI minor so clients
  can probe safely. Keep all existing numeric mask values. Older
  consumers can continue to negotiate those bits, and newer
  consumers can use them when the loaded ABI predates the named
  operation.
- Advertise available document operations separately from live
  terminal and backend capabilities. Keep the existing per-session
  transport queries for options that depend on the active backend.
- Verify deterministic names, older-library fallback, independent
  installed consumers, and change detection for one feature with
  no legacy bit assignment.

Implementation notes:

- The operation is `feature_capabilities` and replies with
  `{"features": [...]}`. It takes no fields and does not read the
  session, so a closed, headless or browser-served session reports the
  same catalog. Rust exposes `document::feature_capabilities`,
  `LEGACY_FEATURES` (indexed by mask bit) and `NAMED_FEATURES`.
- Each legacy name is the lowercase C header constant without the
  `TERMITE_CAP_` prefix. A native test compares the names and bit values
  with the header, so a new mask name cannot drift from the catalog.
- The first feature without a legacy bit is `radio_modes` (ABI 1.93),
  which the radio design already discovered through the ABI minor.
  Other additions since ABI 1.64 stay discoverable through the ABI minor
  until each one is reviewed and given a name. `NAMED_FEATURES` records
  the first ABI minor of each name, which is the fallback for libraries
  that predate the operation.
- The reply lists feature names but not document operation names.
  Live terminal and backend options stay in `transport_capabilities`
  and `backend_profiles`, and the browser protocol is unchanged.
- The replay asserts the exact list, so adding or renaming a feature
  changes a checked fixture in all six installed APIs.

## Proposed text attribute compatibility

The current Rust cell and span styles expose foreground, background and
bold. The ABI 1 snapshot encodes bold in a single byte that existing
clients interpret as a boolean. Additional attributes need a separate
representation at the renderer and export boundary.

- Preserve the existing Rust style struct literals. Add opt-in attributed
  styles and spans, with conversions from the existing color and bold
  types. Style overrides distinguish inheritance, explicit enable and
  explicit disable. Underline shape and color can be overridden independently.
  Resolve these overrides through the existing cascade across markup, links,
  captions and selected widgets. Keep link targets attached to their runs.
- Keep ABI 1 snapshot bytes intact and add a discoverable extended
  snapshot and inspection path. Both views read the same completed frame
  and use the existing two-pass caller-owned buffer convention. Keep the
  legacy bold byte boolean. Carry attributes together with each grapheme,
  including continuation cells, clipping, hit targets and diffs. An
  attribute-only change must reach the backend's frame diff.
- Cover bold, dim, italic, single and double underline, reverse, strike,
  and blink from the [pinned Textual style](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/style.py).
  Include hidden text, slow and rapid blink, and optional underline color
  from the [pinned Ratatui style](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-core/src/style.rs).
  Record support and fallbacks per terminal backend, browser and SVG.
  Retain the logical attributes when a display degrades them.
- Verify the shared style scenarios with the six installed APIs and
  rebuild the pinned ABI 1 callers against the same candidate. Include
  explicit clears under higher-priority styles, wide graphemes on clipped
  edges, attribute removal in consecutive frames, and a link action over
  an attributed span.

The maintainer approved this compatibility design for implementation. The
implementation will document the public Rust types, extended snapshot
encoding and backend support table alongside the verified behavior.

## Proposed clipboard export and terminal bell

Add explicit Rust and shared operations for copying to a host clipboard
and requesting a terminal bell. The [pinned driver probe](release-audit.md#clipboard-export-and-terminal-bell)
identifies the emitted commands and the local clipboard behavior.

- Keep the existing `set_clipboard` operation and editor copy, cut and
  paste semantics. The new copy operation replaces the session clipboard
  and can export it on a capable transport. Allow applications to opt
  in before using terminal clipboard export. Send one OSC 52 command
  with the UTF-8 text encoded as Base64 and report whether it was
  written. An empty text value clears the session value's content.
  Unsupported or disabled export preserves the copied local text.
- Route both commands through the live terminal owner and the
  adapter's ordered output, including fullscreen, fixed and inline
  where supported. A bell emits one terminal bell byte. Suspended and
  closed sessions have no active transport for effects. A headless
  copy updates the session value, and a headless bell reports the
  unavailable display effect without altering the frame. Results
  distinguish an emitted command from an unavailable effect. Terminal
  emulator settings determine the visible or audible result.
- Keep bracketed paste as the existing clipboard input path. Expose
  clipboard export as a write-only effect, so a terminal response
  never alters the session's value. Browser clipboard export can
  use the browser client when a supported explicit user gesture
  permits the write. Advertise the remaining client fallbacks in
  capability discovery and the support matrix.
- Verify exact UTF-8 payload bytes, empty values, disabled export,
  local fallback, suspend and resume, and unchanged frame and editor
  state across all six consumers. Check actual command bytes in PTYs
  and browser routing on its supported gesture path.

### Implementation notes

- The operations are `set_clipboard_export`, `clipboard_export`,
  `copy_to_clipboard` and `bell`. Rust exposes the same methods on
  `Session`, returning `TransportEffect::Emitted` or
  `TransportEffect::Unavailable` with a `disabled`, `headless`,
  `suspended`, `gesture` or `unsupported` reason.
- OSC 52 ends with ST (`ESC \`) like the existing OSC 8 and OSC 22
  output, rather than Textual's BEL terminator. A BEL byte therefore
  always means a bell request, and the payload stays exact.
- Effects are written immediately after the last flushed frame rather
  than queued for the next draw. Termwiz flushes its own buffer first.
  The bell needs no opt-in, matching Textual's `bell()`.
- An empty copy leaves the session clipboard as an empty string, which
  is distinct from `set_clipboard` with `null`.
- `transport_capabilities` gains `clipboard_export` and `bell`, which
  are true only while the effect would be written.
- The browser host treats key presses and repeats and pointer
  presses and releases as gestures. A copy made during that dispatch is
  attached to the response and written with `navigator.clipboard`.
  Copies made at other times report `gesture`. The browser reports the
  bell as `unsupported`, because there is no audible fallback.
- Headless sessions cannot suspend, so the suspended case is verified
  in the PTY profiles rather than in the shared replay. Rejections for closed
  sessions and malformed requests are native Rust tests.

## Proposed application output subscriptions

Keep the existing `route_output`, `write_output` and Rust sender
contracts. The [pinned print probe](release-audit.md#captured-print-and-stream-routing)
shows that Textual captures Python-level writes, preserves write
boundaries, and delivers each write to every matching subscriber.

- Add explicit stdout and stderr subscriptions owned by mounted
  component generations. Each live subscription can request a typed
  nonbubbling output event or append the record to a log. Registering
  again for the same owner replaces that owner's filter. Cancelling or
  unmounting one owner leaves other subscribers and existing direct
  routes active.
- Submit each UTF-8 write once to the bounded output queue. Retain its
  stream and boundaries, and deliver in submission order to matching
  subscribers in registration order. Phase delivery through the
  owning session, reusing mounted-generation checks and existing
  queue-full reporting. Event payloads carry source text as data.
  Text written into a log uses the existing control-character handling.
- Provide a scoped Python capture helper around the host streams,
  with independent stdout and stderr options and a headless tee.
  Closing a capture scope or an exceptional exit restores the
  streams. A session close invalidates its capture writers. Rust,
  C, C++, Go and Lua expose writer, callback or logging adapters
  for their host interfaces. Source adapters feed the same document
  stream operation. Direct descriptor writes stay with the host.
- Verify fan-out, stream filtering, split writes, regular teardown,
  generation replacement, bounded backpressure and live terminal
  restoration. Run the shared checks across all six installed APIs
  and verify scoped Python capture without touching terminal protocol
  output.

Implementation notes:

- Subscriptions use `subscribe_output` (`key`, `streams`, `delivery`
  of `event` or `log`) and `unsubscribe_output`. Output events reuse the
  widget event queue as `{"kind":"output","stream","text"}` with the
  subscriber's key and mount generation. Widget events never bubble, so
  this queue gives the nonbubbling delivery. `poll_widget` delivers
  pending events without a draw. Log deliveries wait for the next draw,
  like the direct route.
- A record lists its destinations when it is submitted. The direct route
  comes first, followed by the subscribers in registration order. A
  replaced filter keeps the owner's position, as a Python dict update
  does upstream. Its pending records drop streams the owner no longer
  receives. `write_output` reports `accepted` when either a route or a
  subscriber matches. Rerouting removes only route deliveries, so pending
  subscriber deliveries stay queued.
- `OutputSender` keeps its route-bound contract and also feeds matching
  subscribers. The new `OutputWriter` is not bound to a route. It stays
  valid until the session closes, and it discards writes that have no
  destination. Its `io::Write` implementation submits the longest valid
  UTF-8 prefix, up to 16 KiB, so a character split at the end of one
  write waits for the next call.
- The Python helper submits on the session owner thread. Writes from
  worker threads wait in order until the next owner-thread write, flush,
  or scope exit, because the Python session is owned by one thread.
  Echoing to the replaced stream is the explicit `tee=True` option, not
  automatic for headless sessions. Captured streams expose no
  `fileno()`, so writes to descriptors 1 and 2 stay with the host.
- The C, C++, and Lua adapters build `write_output` requests. C++ also
  provides a flush-driven `std::streambuf`, and Lua provides a
  print-compatible function. Go provides a goroutine-safe `io.Writer`.
  The shared replay, Rust tests, and Python capture check run against
  the installed library. The C, C++, and Lua adapters have only local
  checks. No local Go toolchain was available to compile the Go adapter.

## Empty ContentSwitcher selection

Offer an opt-in empty selection on switchers, using the same mounted
panes and optional selection keys as collapsible content. Hiding a
child keeps it mounted, excludes it from layout and focus traversal,
and lets the application restore it by key. Ordinary switchers keep
the default first-item selection. [Mounted comparison](catalog-evidence.md#empty-contentswitcher-selection)

## Collapsible header symbols

Let applications supply optional printable collapsed and expanded
prefixes while using the pane's existing title, focus, and keyed
selection. Measure and paint the header through the current
grapheme-aware text path. A blank prefix removes its separator.
Keep the disclosure header's existing keyboard and pointer region.
[Mounted comparison](catalog-evidence.md#collapsible-title-and-symbols)

## Proposed styled widget labels

Use the existing attributed text core for opt-in labels in Button,
choice rows, tree entries, tab captions and Collapsible titles.
The [toggle label probe](catalog-evidence.md#toggle-labels-and-indicator-order)
also establishes first-line markup for Checkbox and RadioButton.
Label and Static can already
use an explicit markup node for styled standalone content. The
[mounted label probes](catalog-evidence.md#widget-label-markup) confirm
style, wide glyph hits, runtime replacement and inline click behavior.

- Keep existing plain-string fields and Rust struct literals. Add typed
  builders and a shared scene representation for labels supplied as
  attributed spans or explicit markup. An omitted styled label keeps
  using the plain field, including literal brackets. Validate candidate
  label content and associated keys before replacing retained data.
- Measure the resolved text through the shared grapheme layout in
  intrinsic width, row sizing and painting. Apply the same clip to
  paint and hit targets, including wide-glyph continuations. Keep box,
  selection and focus colors from the enclosing control's existing
  style policy. Resolve explicitly provided inline colors and attributes
  over the ordinary label base, then apply any foreground or background
  that the control reserves for an active state. Use the same label
  and measurement in the selected value preview, open option row, or
  active tab as applicable. Preserve tab padding, tree branch marks,
  selection indicators and disabled visuals.
- Preserve the indicator order in checkbox and radio labels, and the
  configured disclosure symbols on a Collapsible title. Use the first
  line for toggle labels and keep their visible attributes.
- In the opt-in caption path, keep a Tab on one row while measuring
  its label's widest authored line. A Collapsible title measures
  its wrapped rows at the available width and reserves their height
  before arranging the body. All visible title rows share one
  focus and toggle target. The configured symbol belongs to the
  first row. Plain tab and disclosure captions keep their existing
  first-line contract.
  [Mounted caption comparison](catalog-evidence.md#multiline-tab-and-disclosure-captions)
- Accept an optional plain or attributed prompt for the Select preview
  when there is no committed value. The existing default reads `Choose`.
  Updating the prompt under the same key refreshes the closed preview
  and the optional clear row. The clear row uses the same resolved
  prompt with subdued styling. In a multi-select,
  use the first line of the attributed prompt for width, paint and hit
  cells, preserving its per-run attributes on selection changes.
- Update label content under its existing component or item key. A
  content or width change can reflow and adjust the visible scroll
  range, while activation IDs, selection, focus and keyed state stay
  associated with the same item. Reuse the tab viewport and floating
  Select's anchored rows when those presentations are enabled.
- Keep the owning control's normal keyboard and pointer outcomes.
  A completed pointer click over an explicitly targeted inline run
  also queues the existing typed text activation outcome. Use the
  mounted owner, item key and visible target for press and release
  matching so dragging, clipping or replacing a label cannot activate
  an old target. Enqueue that outcome before any widget outcome from
  the owning control. A button keeps reporting its routed action on
  the interaction reply. Inline targets in a disabled button are inert.
  An explicit inline target on a disabled option remains available
  within an enabled list, while the row remains unselectable.
- Replay both legacy and styled labels, including disabled controls,
  state and span precedence, keys retained across replacement, resize,
  active and inactive tabs, wide and combining glyphs, and a click
  producing both its inline and enclosing outcomes. Verify all six
  installs plus mounted Chromium and terminal input paths. Also verify
  that a new Select commit replaces the preview's attributes, clearing
  selects the configured prompt, and multi-select toggles retain the
  first line's inline attributes.
- Editor cursor decorations are the editor options `cursor_line` and
  `matching_bracket`, which take text styles, and `caret_blink`. All are off
  by default, so existing editors paint as before. Textual enables all three
  by default. The release case is `tests/fixtures/editor-cursor-decorations.ndjson`.
- As in Textual's `_render_line`, the cursor line is the caret's source
  line, so every soft-wrapped row of it is styled. Its style extends from
  the end of the text to the editor's right edge. The extension is painted
  without hit targets, so pointer mapping is unchanged. Syntax colors paint
  over the line style. The line-number gutter keeps its own style, because
  Termite has no separate cursor-gutter style.
- Brackets follow `find_matching_bracket`. The bracket is the character
  after the caret, and the search skips nested pairs of any kind. A closing
  bracket that does not close the innermost opening one is ignored. Nothing
  is styled while text is selected. Like Textual, the cursor line and
  brackets also paint while the editor is unfocused. The visible caret and
  the selection paint over both.
- The caret blinks with Textual's 0.5 s interval. The phase is derived from
  a session-clock epoch that focus changes and editor input reset. A
  headless replay therefore steps the blink with `advance_clock`, and a live
  terminal wakes at each phase change. Textual hides the caret on a mouse
  press until release. Termite restarts the blink visible on both press and
  release. A read-only editor never blinks, as in Textual, and reduced
  motion keeps the caret steady.
- The styles are rejected on a masked field or a template field, where the
  cell positions would reveal the value's structure.

Implementation notes:

- The scene uses one optional `styled_label` field on buttons, choice
  items, tree entries and pane items, and `styled_prompt` on a select.
  Each accepts a plain string, attributed spans or `{"markup": ...}`.
  Rust keeps the existing struct literals; the labels are attached with
  `Node::with_styled_label`, `Node::with_pane_styled_label`,
  `Choice::with_styled_label`, `Choice::with_styled_prompt` and
  `Tree::with_styled_label`, keyed by item, entry or pane node key.
  A key that names no item is rejected at submit.
- A styled button paints its first line, like the plain button. A
  styled select prompt keeps the plain prompt's one-line contract.
  Styled labels on tree entries apply to configured entries, not to
  application-loaded directory listings.
- Choices, trees and pane captions emit their ordinary outcome on the
  primary press. To keep the text activation first and still require a
  completed click, a press over an explicit inline target in one of
  these labels defers the control's press outcome to the matching
  release, where the control handles it as before. Focus still moves
  to the control on the press, as for a plain press. Releasing over a
  different owner, item or target cancels both, matching the pinned
  click semantics. Buttons already act on release and need no deferral.
- The cursor, focus, active tab and disabled colors and weight replace
  span colors, including on a focused or disabled styled button; span
  attributes such as italic and underline remain. The active tab
  underline is added to the styled caption's runs.
- A styled collapsible title word-wraps. The floating Select menu now
  clears inherited inline targets under its surface before painting its
  own rows.
- Live checks: the crossterm fullscreen PTY profile clicks inline
  targets in a styled button and an unfocused styled tree through real
  SGR mouse reports, and the Chromium screen overlay scene clicks a
  styled tree entry's target; both observe the text activation before
  the control's own outcome.

## Proposed widget part styles

The [component class audit](catalog-evidence.md#widget-part-styling)
maps the pinned public widget parts to current Termite presentation
and open cases. Expose the equivalent paint and geometry in the
Termite stylesheet and shared scene without introducing mounted child
components for paint-only regions.

- Resolve a part's styles in its owner's active state, with existing
  color tokens, per-flag overrides and atomic stylesheet reload.
  Preserve widget-wide defaults when a part has no explicit style.
  Keep existing scoped designs for footer, tab track, progress,
  sparkline, binding panels and notifications.
- Add independent editor styles for caret, selection, placeholder,
  suggestion, gutter, active line and matching bracket. Derive matching
  and active line from the current document and cursor. Keep cursor
  and source offsets stable under style reload; use arranged editor
  geometry so soft wrap and tabs preserve the correct hit targets.
- Style toggle indicators and sliders, choice rows and selection
  markers, tree guides, directory labels, table band intersections,
  and Markdown inline and table regions. Specify each region's paint
  precedence, with text spans preserving their supported flags and
  cursor or hover states applying their configured part overrides.
  Include option separators in the same measurement and hit model.
- Replay defaults, overrides, style reload, hover and cursor changes,
  wrapped or clipped text, selection and resize across the six installed
  APIs. Verify representative styled frames in Chromium and terminal
  transports.

Implementation notes:

- Parts are stylesheet properties named `<part>-color`,
  `<part>-background` and `<part>-style`, not nested selectors. They
  resolve through the owner's selector cascade, so `:focus`, `:hover`
  and `!important` apply as they do for other properties, and a reload
  repaints without remounting. Declaring any part property is the opt-in.
  Without one, widgets paint through their existing paths unchanged.
- Part colors must be opaque. `auto` and alpha percentages, including
  a percentage on a token reference, are rejected because the parts
  paint inside widget text spans. A token resolves to its color without
  alpha.
- Editor parts are `caret`, `selection`, `placeholder`, `suggestion`,
  `gutter`, `cursor-line` and `bracket-match`. Caret and selection layer
  over the existing selection paint, and the caret layers over the
  effective selection. From bottom to top, a cell layers the cursor
  line, syntax, the bracket match, the selection and the caret.
- `cursor-line` and `bracket-match` do not add a second decoration
  mechanism. They are the stylesheet layer of the editor options
  `cursor_line` and `matching_bracket`: one resolved style per
  decoration, built from the part over the option field by field, with
  either one enabling it. The option is the widget's own default and the
  part is the cascade on top, the same way `selection` layers over the
  built-in selection paint. Both therefore share one cursor-line row
  range, one right-edge fill painted after the glyphs without hit
  targets, and one bracket search (Textual's `find_matching_bracket`,
  which skips nested pairs of any kind). Field editors take both parts,
  as they take the options. Masked and template fields never paint
  either, because their cells must not reveal the value's structure.
  The gutter keeps its own style on the cursor line, as with the option.
  The placeholder of an empty editor sits on the cursor line.
- `suggestion` layers over the muted completion preview that a focused
  field paints after its caret.
- Toggle and expanded choice parts are `indicator`, `slider`,
  `indicator-selected`, `option-highlight`, `option-disabled` and
  `option-separator`. A marker layers the selected indicator, then the
  slider on a switch, then the indicator, over its row's state style.
  Choices have no pointer hover row, so hover precedence comes from
  `:hover` on the owner. Termite switches paint an `on`/`off` marker
  rather than a sliding track, so `slider` styles that marker.
- Option and multi-select items accept `separator: true` without a
  label. Separator rows reuse the disabled-row rules, so arrow keys,
  paging, search and clicks skip them through the same row index the
  paint uses. They measure zero columns and paint a muted rule across
  the allocated width. Other controls, labels and selected separators
  are rejected. The scene field is backward compatible, but the
  public Rust `ChoiceItem` struct gains a `separator` field, so Rust code
  that builds it as a struct literal must add `separator: false`.
  `ChoiceItem::new` and `ChoiceItem::separator` build items without
  naming every field, and the release notes for this ABI bump must list
  the source change.
- Tree parts are `tree-guide`, `tree-folder`, `tree-file`,
  `tree-extension` and `tree-hidden`. A declared guide replaces each
  two-cell indentation unit, so measurement and row hits do not move.
  Directory parts apply to provider-listed entries and to entries whose
  children come from a directory path. Plain branch trees keep their
  labels unstyled by these parts.
- Table parts are `table-header-cursor`, `table-header-hover`,
  `table-fixed-cursor` and `table-fixed-hover`. They cover where the
  header and row-label band, or the pinned rows and columns, meet the
  cursor or the hovered cells. The existing stripe, pinned-row, cursor
  and hover styles stay underneath, and cursor parts win over hover.
- Markdown parts are `markdown-strong`, `markdown-emphasis`,
  `markdown-strike`, `markdown-code`, `markdown-table-header` and
  `markdown-table-line`, layered in that order. The Markdown viewer
  keeps region flags beside its rendered spans across streamed appends.
  Since ABI 1.121, static `markdown` text nodes carry the same flags
  beside their attributed spans and take the same parts, resolved on the
  node's own selector and state, so `:hover` on the node and
  `!important` follow the viewer's rules. Parts change paint only, so
  wrapping, resize and text targets use the rendered text, and a node
  without Markdown part declarations paints exactly as rendered.
- `widget-part-styles` replays defaults, focus precedence, caret and
  line movement, unmatched brackets, selection with and without
  matching, reload, soft wrap with resize, placeholders, completion
  suffixes, choice state, `:hover` precedence on an editor and on
  toggles, `!important` over `:hover`, separator navigation and clicks,
  tree guides with a directory listing, table band intersections under
  the cursor and pointer, and Markdown inline and table regions. It also
  layers the parts over an editor's `cursor_line` and `matching_bracket`
  options, checks the cross-kind bracket rule that leaves `(a[b)c]`
  unmatched, and matches a field's brackets. A native test keeps styled
  choice and tree labels' own attributes under the choice and tree
  parts. The
  fullscreen PTY check moves an editor caret, expands a tree and steps
  over a separator with real key reports. The Chromium check follows
  the editor line, bracket and hover parts with real keys and pointer
  moves and clicks a separator row and an option.

## Proposed structured list items

Add an opt-in list item with retained children. Keep the existing
plain item keys, labels, and one-row geometry available through the
current Rust and scene APIs. The [mounted ListView probe](catalog-evidence.md#structured-list-item-content)
covers styled descendants, variable height and item activation.

- Model each item as a keyed owner under the list. Lay out its children
  with the existing container and stylesheet paths, and measure its
  full height at the allocated width. Use the same item rectangles
  for clipping, cursor reveal, click routing, and scroll extent.
- Keep list cursor and activation events keyed by item. Skip disabled
  items and suppress activation within them. A press on ordinary
  content can activate the containing item. A descendant with its own
  focus or pointer action handles the interaction through normal routes.
- Retain selected keys and matching mounted children when items move
  or reflow. Validate a replacement before applying it and tear down
  removed owners and their descendants through the existing lifecycle.
- Verify resize and scroll with styled children, disabled rows, both
  item and descendant actions, and selection and focus under replacement.
  Replay through all six installed APIs and exercise live pointer and
  key input in Chromium and PTYs.

Implementation notes:

- The opt-in is an item `children` array on a `list` choice. A list
  with any such item becomes a structured list. Its plain items become
  one-row label owners, so mixed lists keep one cursor model. Each
  item's owner node takes the item key, so the view's key uniqueness,
  lifecycle and stylesheet paths apply to items unchanged.
- The list stays a `choice` component and reuses the `cursor`,
  `activated` and `scrolled` outcomes. Up and Down wrap like the plain
  list. Home and End were added because items can be tall. Left and
  Right and paging are not bound, so they continue to bubble.
- The cursor highlight (focused only) is a fixed background painted
  before the item, so children inherit it unless they set their own
  background. Disabled items take a dim foreground after painting.
  A frame whose predecessor laid out any structured list takes the
  full layout path instead of the paint-only repaint path. A paint-only
  change keeps the tree, so the previous frame's list layouts are an
  exact record without walking the tree every frame.
- `widget_state` reports the measured `[key, top, height]` rows so
  replays can check reflow directly.
- Presses on a button, control or scroll container inside an item go to
  that descendant. The wheel goes to the list unless a scroll container
  sits between the target and the list, because buttons and controls
  have no wheel route and widgets that do consume the wheel are routed
  before the list. Textual likewise scrolls a `ListView` over its
  items' buttons.
- A disabled item disables its whole subtree, as a disabled Textual
  `ListItem` disables its descendants. Nothing inside it is focusable,
  so Tab skips its buttons and controls. Pointer hit tests inside it
  retarget to the list: presses do nothing and the wheel still pans.
- Focus that lands on an item descendant, by Tab or otherwise, scrolls
  the list by the fewest rows that show the descendant's arranged
  rectangle before any enclosing scroll container reveals it. The list
  cursor does not move, and cursor reveal stays suspended until the
  next key move, as after a wheel pan.
- `children` on a non-list control and a plain item without `label`
  keep the serde syntax error they produced before structured items, so
  API consumers see the same error class. The `children` check runs
  before select-only option checks, as the field error did. A plain item
  with `"label": null` keeps serde's `invalid type: null` message,
  while a structured item treats a null label as absent.
- As for other choices, retained selection wins over a replacement's
  `selected` key, which applies only when the list first mounts.
- The wheel pans by rows and suspends cursor reveal until the next key
  move or activation, which reveals the whole item again. A press that
  activates a partly visible item therefore scrolls before the release
  is routed, so the release can land on another row of the same item.
- Replacement keeps the previous scroll offset, clamped to the new
  extent. A followed cursor stays revealed after a reorder, and a
  cursor that falls back to another item because its key was removed
  or disabled is revealed. A wheel-panned list keeps its offset.

## Proposed inline header and footer styles

The [mounted chrome probe](catalog-evidence.md#header-and-footer-inline-style)
separates literal titles and descriptions from opt-in presentation.
Preserve default title inheritance, compact settings, bindings, and
existing Rust and scene inputs.

- Allow opt-in attributed title and subtitle content through the shared
  rich text representation. Reuse screen title inheritance and resolve
  content through the existing header alignment and slot geometry.
  Measure narrow and expanded headers using the painted spans.
- Allow the footer to style the chord and description independently
  and configure their horizontal padding. Measure the styled runs
  before computing scroll limits. Preserve alias and grouping behavior.
  Share measured run extents with hit testing, including colored padding
  attached to a binding and clipped wide glyphs.
- Replay title inheritance, scoped hints, compact and regular footer
  spacing, resize, and pointer clicks through all six installed APIs.

Implementation notes:

- Header styling attaches to the header node (`title_style` and
  `subtitle_style`), not to the title values. Session and screen titles
  stay plain strings, so `screen_titles` replies, inheritance and empty
  suppression are unchanged. This mirrors the upstream formatter, which
  styles the resolved strings and never parses them as markup. Each style
  is laid over the default bold title or normal-weight subtitle. The
  separator takes the subtitle colors without its inline attributes.
- Footer `key_style` and `description_style` each take a style,
  attributes and `padding` (one count or `[left, right]`), so the
  asymmetric upstream defaults can be expressed. Padding cells take the
  run colors and action but not inline attributes. The description drops
  the leading space of the plain layout, and an empty first line skips
  the description run and its padding. The gaps between hints and between
  grouped shortcuts stay as in the plain footer and remain inert. Group
  labels use the description style without an action, and the pinned
  palette entry uses both styles.
- A wide glyph that a styled footer edge cuts is painted as blank cells
  that keep the glyph's colors and action, so the clickable extent matches
  the measured run. The plain footer keeps its existing inert clipping.
- No rejection rule was added beyond scene validation: unknown fields,
  invalid colors and out-of-range or malformed padding fail to parse.

## Proposed standalone radio buttons and radio sets

The existing radio choice auto-selects an enabled item and commits on
arrow movement. [Pinned probes](catalog-evidence.md#radio-buttons-and-radio-sets)
found separate boolean and navigate-then-commit behavior in Textual.

- Add an opt-in radio interaction option to the existing Rust choice
  builder and shared document scene. Offer standalone and radio-set
  modes with capability discovery. Keep the existing radio constructor
  and document field defaults. Reuse keyed widget state and events to
  report cursor movement and committed selections.
- In standalone mode require one item. Default its value to false and
  let Space, Enter, and pointer activation toggle it. Arrow keys leave
  the value unchanged. Report a committed change with the item key and
  the resulting empty or one-element selection.
- In radio-set mode keep one focus stop with an enabled cursor and a
  separate optional committed key. Arrow keys wrap and skip disabled
  items on both axes. Space or Enter commits the cursor, and a click on
  an enabled row moves the cursor and commits that row. Selecting the
  committed row again keeps the value and emits no change. Use existing
  scroll and hit geometry and give the cursor a visual treatment
  independent of the checked marker. Allow compact presentation.
- Resolve multiple initial checked keys by keeping the first in display
  order, including a disabled checked member. On keyed replacement
  retain the committed key while it still exists and reconcile the
  cursor against enabled rows. Scope both to the component generation
  and interaction mode. Provide a typed value update for standalone and
  group members. In a group, checking a member replaces the committed key
  and unchecking the committed member preserves it. Invalid or stale
  updates leave the current state intact.
- Exercise untouched legacy radio, both new modes, empty selections,
  repeated commits, programmatic updates, preselected disabled members,
  group navigation, clipped clicks and keyed updates. Verify decorated
  cells, outcomes and focus across the six installed APIs.

Implementation notes:

- The scene field is `radio_mode` (`legacy`, `standalone` or `set`)
  and Rust uses `RadioMode` with `Choice::with_radio_mode`. The builder
  order does not matter. Discovery uses the ABI minor that introduces
  the field because the named document feature list is not available
  yet. `widget_state` reports `radio_mode` only for opt-in radios.
- The typed update is the `set_radio_value` operation and
  `Session::set_radio_value`, with an optional mount `generation`. A
  stale generation returns `changed: false`. An unknown item, a legacy
  radio or another control is rejected and leaves state unchanged.
  Checking a disabled member programmatically commits it, as in the
  pinned probe, and leaves the cursor on its enabled row.
- The cursor starts on the committed row when it is enabled and
  otherwise on the first enabled row. Pinned Textual always starts on
  the first enabled row. A click on the committed row while the cursor
  is elsewhere emits only a `cursor` outcome. Arrow keys that leave the
  cursor in place emit nothing.
- The focused cursor reuses the existing cyan, bold choice cursor style
  and the marker shows the committed value. Choices draw no frame, so
  the radio set is always compact and needs no separate option.
- When a keyed replacement disables the committed item, the item stays
  committed and the cursor moves to the first enabled row. A standalone
  radio whose only item is disabled is not focusable and uses the
  `:disabled` style like a checkbox.

## Proposed automatic hover tooltips

Keep the explicit tooltip overlay API and add an automatic tooltip
using the same input-transparent presentation. The
[pinned tooltip probe](catalog-evidence.md#tooltip-hover-behavior)
checks delay, ancestor fallback, live updates and edge placement.

- Allow a component to declare optional styled tooltip content in
  Rust and the shared scene. On an uncaptured pointer move, use the
  active screen's routed hover path and take the nearest tooltip
  content from the hovered component or its ancestors. Keep the
  tooltip tied to the mount generations of both the hit component and
  the source of the content.
- Use the session clock to show the tooltip after a configurable dwell,
  defaulting to 500 ms. Maintain at most one pending automatic tooltip
  per active screen. Movement over another eligible owner replaces the
  pending request. Leaving the hover path, capture, terminal blur,
  disabled mouse reporting, screen suspension, or owner removal cancels
  its schedule and clears the visible tooltip. Content changes on a
  visible tooltip update its next frame.
- Measure and wrap styled content before choosing the viewport-local
  position, using a default 40-cell width cap and available space.
  Place it below the pointer when it fits, try above if the bottom
  would overflow, then clamp and clip to the active viewport. Restyle
  through the existing palette and a stylesheet rule scoped to the
  automatic tooltip surface. Resize recomputes the current footprint.
- Keep the surface out of normal layout, focus traversal and pointer
  hits. Pinned Textual returned the displayed tooltip as the top hit in
  its rectangle. The proposed Termite behavior keeps nearby controls
  reachable and matches the existing explicit tooltip contract.
- Verify the delay, queued-owner replacement, ancestor fallback,
  changing visible content, narrow and edge placement, pointer
  transparency and teardown through all six APIs. Include live terminal
  and Chromium checks for input and paint.

Implementation notes:

- Scenes declare content with the node `tooltip` field and the `tooltip`
  update property. Rust uses `Node::with_tooltip` and
  `Property::Tooltip`. `tooltip_options` sets the dwell and width cap,
  and the `tooltip` query reports the target, source, visibility,
  bounds and remaining dwell. A cap below three cells is rejected.
- The request stores the mount identities of the target and the source.
  Moving within the same target and source keeps the request. Until the
  tooltip appears, its anchor follows the pointer. Afterward, the
  visible surface stays in place. After a submit or update, a request
  is cancelled if the target or source is remounted, or if the nearest
  content now comes from another component. Clearing a visible owner's
  content does not fall back to an ancestor until the next pointer move.
- Any screen transition discards the request, and resuming a screen does
  not restore it. A pointer press leaves the tooltip visible. Capture
  through the API, scrollbars or editor selection still clears it.
- The surface adds one padding column on each side and no vertical
  padding. The 40-cell cap includes the padding. The surface starts at
  the pointer column, shifted left to fit, and is placed below, then
  above, and is otherwise clamped to the active screen or modal bounds.
- With a theme palette, the default style is `foreground` on `panel`.
  Otherwise, it is black on white. Only rules whose whole selector is a
  `Tooltip` type, optionally with `:dark`, `:light` or `:inline`,
  style the surface. Universal, class, id, descendant and interaction
  selectors do not apply.
- Hosts get due tooltips from frames. A pending tooltip appears on the
  first frame at or after its due time. Live hosts can use `remaining`
  to schedule a draw. The browser host already advances the clock on
  its 120 ms heartbeat.

## Proposed timed notifications

Add a managed notification API alongside the existing explicit
notification overlay. The [mounted toast probe](catalog-evidence.md#application-notification-lifecycle)
verifies timeout, stack order, inline actions and screen transitions.

- Accept a title, information, warning or error severity, and a
  body supplied as plain text, attributed spans or explicit markup.
  Return a session-local ID and expose dismissal by ID and clear-all.
  Use an application-wide rack by default. If an explicit owner is
  supplied, tie its lifetime to that mounted generation. Expose
  the same operations to all six languages, with native workers
  able to submit through a session queue for owner-thread delivery.
- Schedule expiry using the session clock, with a five-second
  default and an optional timeout per notification. Prune expired
  records during polling and drawing. Use the normal live deadline
  and browser refresh paths so notifications disappear without
  input. Screen changes retain unexpired application notifications
  and never extend their deadlines. Dismissal and teardown cancel
  the corresponding records and pending pointer gestures.
- Paint from the lower-right of the active viewport, with the
  newest entry lowest. Measure and wrap the body through the
  shared grapheme-aware text layout. Use the existing success,
  warning and error theme colors for the severity accent and title.
  Bound width and height to the viewport and prioritize the newest
  entries in the visible stack. Recompute painted and hit regions
  together on resize, expiry and dismissal.
- Keep managed notifications outside focus traversal and route a
  matched primary click to the visible toast. Dispatch any typed
  inline action or link and dismiss that toast once. Consume the
  gesture over the toast so content beneath it receives no click.
  The existing explicit overlay keeps its input-transparent behavior.
- Verify deadline boundaries and idle expiry, size constraints,
  ordering, severity and styled spans, click and action delivery,
  focus retention, clear-all, screen and owner lifecycle, and
  compatibility with explicit overlays. Compare cells and outcomes
  in installed replays and exercise live PTY and browser input.

Implementation notes:

- The rack follows the pinned probe geometry. It leaves one column at
  each side of the frame. Each toast takes half the rack width, at most
  60 columns, with a left accent bar, one cell of padding and one blank
  row between toasts. A titled one-line toast takes four rows, so the
  newer toast starts five rows below the older one. Every toast has the
  same width rather than shrinking to its content. A viewport whose
  toast would be narrower than four columns paints no toast but keeps
  the records.
- The stack is placed in the whole frame rather than a modal's bounds,
  since notifications belong to the application. Toast cells consume
  pointer input even outside the modal bounds. Only whole toasts are
  stacked, and only the newest toast is clipped to the viewport height.
- Information uses the `success` token, warning `warning`, and error
  `error`. The background uses `panel` and the text uses `foreground`.
  Without a theme palette, the accents fall back to indexed green,
  yellow and red and the base colors come from the session theme.
- Expiry is inclusive. A record disappears once the session clock reaches
  its deadline. Pruning runs on `poll`, `poll_interaction`, each frame
  refresh and the listing, dismissal and clear operations. Live hosts
  and the browser heartbeat therefore remove it without input. A zero
  timeout or an unknown owner is rejected.
- A click needs a primary press and release on the same toast. The
  dispatched target is the action or link under both cells, and links are
  reported only through `poll_notification` with the toast ID. Pointer
  capture takes precedence over toasts. The click and hover state of the
  scene beneath sees no component there. The `inspect_cell` reply gains
  a `notification` object. OSC 8 output is not emitted for toast links.
- `NotificationSender` is the native-worker queue. It allocates IDs from
  the same counter as `Session::notify` and is delivered at the next poll
  or draw. A missing owner at delivery drops the record. Foreign
  languages use the document operations on the owner thread.

## Proposed oriented rules and formatted digits

The [mounted structural widget probe](catalog-evidence.md#rules-and-formatted-digits)
checks orientation changes, blank styles, live value updates and
selection. Keep existing `separator` and integer `digits` calls as
the legacy presentations.

- Add typed Rust constructors and shared scene forms for a rule with
  orientation and stroke. Support horizontal and vertical ASCII,
  dashed, double, heavy, solid, thick, and blank presentation.
  Accept `blank`, `hidden` and `none` as blank aliases. Default
  to a horizontal rule with one row and full allocated width. A
  vertical rule uses one column and the allocated height. Supply
  the orientation-specific margin defaults through the normal
  stylesheet cascade. A blank rule retains its box and uses its
  background. Replace stroke or orientation under the same key.
  Reflow when orientation changes the measurement.
- Add a formatted string mode for Digits. Retain the source text
  including leading zeros and signs. Use Termite's own light and
  heavy stroke forms for the numeric and supported punctuation,
  operators, hexadecimal characters and currency symbols. Render
  unsupported graphemes literally on the bottom row, with the
  corresponding blank cells above. Use grapheme widths consistently
  for all three rows, including wide literal fallback, and apply
  stylesheet alignment and clipping through that measurement.
- Allow validated keyed updates for the string and preserve
  component identity. Invalidate layout when measured width
  changes. Selection and copy return the original value. Keep
  the view's normal focus traversal.
- Verify both rule orientations and style updates, blank retention,
  margins, clipping and paint across installed APIs. Verify Digits
  with signed decimals, leading zeros, literal wide graphemes,
  stroke weight, alignment, live reflow, and source-value selection.

Implementation notes:

- The scene uses a new `rule` node with `orientation` and `stroke`,
  and a new `rule` component and stylesheet type. Rust adds
  `Node::rule` with `Rule::horizontal` and `Rule::vertical`. The
  orientation glyphs match the pinned upstream tables.
- Margin defaults are one row above and below a horizontal rule and
  two columns beside a vertical one. A default applies to each side
  that no matching declaration sets. When a session first mounts a
  rule, margins take part in layout even without an authored margin.
  Without authored margins, the margin-aware layout gives the same
  geometry, so all earlier fixtures are unchanged.
- A vertical rule measures one row, so it does not grow its parent
  row. It fills whatever height the container allocates. In a row of
  equal slots, it paints the first column of its slot. `width: auto`
  shrinks the box to one column. A horizontal rule stays in the first
  row of a taller slot.
- Formatted Digits uses `text` beside the legacy integer `value`.
  Exactly one is required. Neighboring graphemes are separated by one
  blank column, as in the legacy display, so an integer string paints
  the same strokes as the integer value. The supported set covers
  digits, `A`–`F` in either case, `+ - = × x * / %`, `$ € £ ¥`,
  parentheses, `. , :` and space. Punctuation and space are one column
  wide. Control characters and zero-width graphemes are rejected.
- Heavy strokes follow the resolved bold text style, as with the
  upstream bold stylesheet. The integer form keeps its bold light
  strokes. Keyed updates use `set_digits`, which switches an integer
  display to the formatted form. Selection maps every painted cell of a
  form to its source grapheme.

## Proposed header clock

Add an optional clock slot to the header in Rust and the shared scene.
The [mounted header probe](catalog-evidence.md#header-clock) verifies
the reserved slot, time refresh, format changes, and narrow geometry.

- Keep the existing Rust header constructors and `HeaderOptions` shape.
  Add a clock configuration for a blank slot or displayed time, with
  ten columns by default and a configurable positive width. An absent
  configuration preserves the legacy header's layout and snapshot.
  A shared operation changes the active header's slot or format by key.
  Validate a replacement before committing it, and clear its state
  on unmount.
- Use a wall-time source distinct from the scheduler's monotonic time.
  A live terminal and the browser host sample local host date, time
  and UTC offset. A headless session starts at the Unix epoch in UTC
  unless the caller supplies a fixed start time with numeric offset.
  In headless replays, advance wall time from that start using the
  existing `advance_clock` operation. A new start time resets the
  wall-time mapping at the current scheduler instant so elapsed timers,
  animations and prior advances stay intact.
- Accept a parsed, documented `strftime` format with literals, clock,
  date, week and zone fields, including `%H`, `%I`, `%M`, `%S`,
  `%p`, `%X`, `%z` and `%Z`. Use the documented fixed locale for
  deterministic textual fields, and define `%X` as `%H:%M:%S` by default.
  Live zone display uses the host's zone abbreviation when available.
  Headless zone display derives from the supplied offset. Expose the
  accepted directives in the protocol guide and reject unsupported or
  malformed formats before changing the clock.
- Reserve the right-hand slot at its configured width before measuring
  the title, keeping the same title bounds for visible and blank
  clocks. On shortage, clip the slot to the allocated header and keep
  the leading action's paint and hit cells disjoint from it. The title
  uses the remaining cells and may collapse entirely. Use grapheme-aware
  clipping, with a single-line ellipsis for a title that still has space.
  Center the clock text in its slot and use the middle row for a tall
  header. Its cells are eligible for normal header expansion and carry
  no action target.
- Use the existing frame cache and paint invalidation. In terminal
  sessions with a displayed clock, a due clock refresh repaints during
  normal polling even when the terminal is idle. Bound a long wait by
  the next clock boundary without synthesizing a user input or action.
  The browser host uses the existing refresh heartbeat, and headless
  snapshots sample controlled time on the next draw. Refresh once after
  suspension or refocus using the current sample, without replaying
  missed seconds. Slots with the same content need no repeated writes.
- Verify midnight and date rollover, time-zone offset, format changes,
  malformed updates, preserved legacy snapshots, blank slots, narrow
  content, wide graphemes, expansion, active screen changes and keyed
  removal through all six installed APIs. Include an idle live PTY and
  Chromium check and confirm that Rust alloc-only callers can render a
  supplied clock value without platform time services.

Implementation notes:

- The scene adds `clock` with `format` (default `%X`), `width` (default
  10) and `show` (default `true`) to `header`. The document operations
  are `header_clock`, `set_header_clock` (an object or `null`, which
  removes the slot), `wall_time` and `set_wall_time`. Rust exposes
  `HeaderClock` with `new`, `blank`, `with_format`, `with_width` and
  `shown`, `Node::with_header_clock`, and the matching session methods.
  `HeaderOptions` and the existing constructors are unchanged.
- A runtime clock change persists across keyed submissions that supply
  the same clock as the mounted one, like the header height mode, and a
  different submitted clock replaces it.
- `WallTime` and `ClockFormat` live in `termite-render`, so the
  alloc-only profile formats a supplied value. A fixed start uses
  `YYYY-MM-DDTHH:MM:SS±HH:MM` with whole seconds; `Z` and fractional
  seconds are rejected, and local dates stay within years 1 to 9999.
  Headless `%Z` is `UTC` for a zero offset and `UTC±HH:MM` otherwise.
  Live zone data comes from `localtime_r` on Linux, Android, Apple
  platforms and FreeBSD; other hosts use UTC.
- The directive set is `%a %A %b %h %B %c %C %d %D %e %F %g %G %H %I %j
  %k %l %m %M %p %r %R %S %T %u %U %V %w %W %x %X %y %Y %z %Z %%`.
  `%n`, `%t` and other control characters are rejected because the slot
  is one line.
- With a slot, the title line uses ellipsis overflow, including when the
  slot is blank, so both report the same title cells. The clock text is
  clipped at the slot's right edge when it is wider than the slot.
- A live poll that waits longer than the next second boundary wakes at
  it and redraws only when the sampled time differs from the painted
  one. A refocus report redraws a stale clock before it is returned.

## Proposed key and help binding tables

Add a binding-table presentation to both panels. Keep existing panel
constructors, flat rendering, and the legacy key-hints reply as the
default. The [mounted probe](catalog-evidence.md#key-panel-binding-tables)
captures the table behavior and distinguishes inline binding help from
the automatic hover tooltip.

- Add optional presentation metadata through a typed Rust registration
  and a shared document operation. Keep the existing `KeyBinding` shape.
  Support a custom chord label, an attributed description defaulting to
  the existing label, plain inline tooltip text, and a system flag.
  Supply an optional heading for a global, screen or component binding
  namespace. Scope screen and component metadata to their mount
  generations. Drop it with the corresponding bindings on teardown.
- Reuse Termite's shortcut precedence and stable winner order. Keep the
  registration owner with each winner. Within each consecutive run of
  one namespace, render its heading and combine equal action IDs in one
  row. Display each chord label once, in order, and use the first alias's
  description and tooltip. System rows are excluded from the table.
  Optional application-controlled binding availability supports enabled,
  listed unavailable, and hidden unavailable. Skip unavailable
  registrations when dispatching. Skip hidden registrations when looking
  for a display winner. A listed unavailable registration remains visible
  if it wins discovery precedence. Update availability on the registered
  owner and chord without discarding its presentation or changing its
  registration order.
- Lay out the attributed descriptions and dim inline tooltip text
  within the allotted terminal cells. Keep the chord column distinct from
  wrapped descriptions and measure with the shared grapheme-aware layout.
  Use the same measured layout for both panels, retaining HelpPanel's
  contextual Markdown. Give the table a bounded vertical scroll region
  with pointer-wheel and scrollbar routing. Clamp the offset on resize
  or list shrink, and keep focus on the active control while scrolling.
- Verify winning priority, interleaved namespaces, duplicate display
  labels, separate same-action namespaces, attributed cells, tooltip-only
  rows, binding availability and keyboard fallback, focus changes and
  modal restoration. Include narrow layout and wheel overflow in the
  shared replay across the six installed APIs, plus a live pointer check.

### Implementation notes

- The table is opt-in with `"table": true` on `key_panel` and
  `help_panel`, which builds the new `Chrome::BindingTable { rows, help }`
  variant. `Chrome::KeyPanel` and `Chrome::HelpPanel` keep their flat
  rendering, and the component kinds stay `key_panel` and `help_panel`.
- Registration uses `register_binding` with a nested `presentation`
  object and a top-level `availability`; Rust uses `BindingRegistration`
  builders. `bind_key` is the same registration with default metadata, so
  re-binding an owner and shortcut replaces its metadata in place.
  Headings are a separate `set_binding_heading` per owner rather than a
  per-registration field. A `binding_table` query returns the computed
  sections with plain descriptions for replay assertions.
- Namespaces are registration owners. Rows with neither a description
  nor a tooltip are omitted, so empty-label bindings stay out of the
  table as they stay out of the flat panels. A hidden registration is
  skipped by `key_hints` and footers as well, since they share the
  display winner. A listed winner never dispatches from any surface:
  footers draw it muted (indexed color 8) with no action target, so a
  click on it emits nothing, and table rows with `available` false are
  drawn dim. The `key_hints` reply and the flat panels carry no
  availability signal; `binding_table` reports it per row.
- Headings are bold. Inline action targets in attributed descriptions
  are not routed inside the table.
- The table scrolls as a vertical scroll region with an automatic
  scrollbar that takes one column only when rows overflow. In a help
  panel, contextual help keeps at most half the rows, as in the flat
  panel, and the region covers only the table rows.
- A merged row is available when any of its aliases is enabled, since
  one of its chords dispatches; it is dim only when every alias is
  listed unavailable.
- Chord and description columns are measured in terminal cells, so wide
  and combining display labels align. When the chord column fills the
  panel, chords clip and descriptions are omitted rather than wrapped
  into zero columns.
- `Chrome` is now `#[non_exhaustive]`, so adding `BindingTable` is the
  last variant addition that breaks exhaustive downstream matches.
- Protocol gap: `key_hints` carries no availability, so a client that
  builds its own footer from it cannot tell that a listed hint is inert.
  Only `binding_table` and the built-in footer report availability.
- Live check: the 26x8 fullscreen crossterm PTY case in
  `tests/verify_transport.py` sends SGR wheel reports over an
  overflowing table, then asserts the scroll offset, the revealed row
  and unchanged focus for all six consumers.

## Proposed sparkline bucket summaries

Add an opt-in summary presentation for a full time series. Partition
the samples using the allocated track width and recompute the buckets
on resize. The [pinned Sparkline cases](catalog-evidence.md#sparkline-bucket-summaries)
exercise maximum, minimum and mean. Preserve exact fractional means
until scaling and use the available source samples for the shared
numeric extent, subject to explicit bounds.

- Keep the existing windowing modes for applications that want visible
  individual samples. In summary mode, distinguish an empty source,
  a singleton, and a wider viewport than the data. Define missing-sample
  and bucket styling rules alongside the existing absent-sample behavior.
- Expose the documented reducers through Rust and the versioned
  document API. Define the bucket ranges so applications with custom
  reduction logic can produce matching per-bucket values.
- Compare the pinned rows at two widths. Cover fractional means,
  missing samples, right-to-left paint, configured bounds, and keyed
  changes through all six installed APIs.

Implementation notes:

- The opt-in is `presentation.summary` (`maximum`, `minimum` or `mean`).
  Rust adds `Sparkline::summary`, `Sparkline::with_summary`,
  `SparklineSummary` and `sparkline_buckets`. Without `summary`, both
  the legacy one-row path and the enhanced sample window are unchanged.
- The bucket count is `min(width, samples)`, where `width` is the
  allocated width limited by `columns`. Bucket `i` of `k` covers
  `floor(i * n / k)..floor((i + 1) * n / k)`, so every bucket is
  non-empty. The pinned bucket edges are the same when the series is
  at least as long as the width. A wider viewport shows one sample per
  column and leaves the remaining columns blank. Upstream repeats the
  samples across the width. An empty series paints nothing (upstream
  paints the lowest bar), and a singleton fills one column at the
  height of that value on the shared scale. Upstream fills every
  column.
- Bars use the existing nine-level Termite scale with multiple rows
  and a range that includes zero. Termite does not use the pinned
  eight-glyph scale, where the lowest bar is always painted. On the
  pinned data the bucket values match upstream. The maximum rows also
  match (`▂▄█`, `▂▄██`). The mean rows are `▁▂▅` and `▁▁▄▅`, and the
  minimum rows are `  ▂` and `▁ ▁▂`, because a zero minimum uses the
  empty symbol.
- Missing samples are ignored by the reducers. A bucket with only
  missing samples uses the absent symbol and style. Maximum and minimum
  use the style of the first sample with the chosen value, and mean uses
  the style of the last numeric sample in the bucket. The mean is
  computed exactly over the unclamped values in 128-bit integers. Only
  the final value is clamped to explicit bounds, and the bar height is
  rounded down.
- Live profiles were not required. The plot already paints through the
  shared rich-text path that the terminal and browser checks cover.

## Proposed progress bar gradient and status

Add an opt-in progress presentation with independent track, percentage
and ETA slots. Reuse the existing progress and line-gauge rendering
primitives where their cell geometry applies. Preserve the current
integer progress scene and caller-supplied phase.

- Accept finite fractional positions and totals. Use an indeterminate
  track for an absent total and a complete track for an explicit zero.
  Resolve partial-cell fill and label reservations from the current
  viewport width.
- Allow a gradient across the track, sampling its configured stops for
  filled and partially filled cells. Keep the unfilled track style and
  pass resolved colors through the display profile's color conversion.
- Make percentage and ETA visibility independent of the track and each
  other. Display unknown placeholders when the available data cannot
  determine the values. Sample progress on the shared clock and clear
  the ETA estimate when the total changes or becomes indeterminate.
- Verify mounted replacement, resize, color precedence, subcell fill,
  optional slots, and timed ETA with a controlled clock through all
  six installed APIs. Verify terminal and browser presentation.

The [mounted probe](catalog-evidence.md#progress-bar-gradient-and-status)
records gradient color precedence, status slots, and total handling.

Implementation notes:

- The presentation is a new `progress_bar` scene and Rust `ProgressBar`
  node. The integer `progress` scene is unchanged. It uses a dedicated
  renderer rather than the line gauge because the track has no label and
  needs half-cell fill. Status slots have the upstream widths: five cells
  for the percentage and nine for the ETA. The track takes the remaining
  width, so narrow viewports reserve the slots first.
- Fill and gradient sampling follow the pinned `Bar` renderer. The fill
  rounds to half cells. The leading filled cell takes the first stop, and
  each earlier cell moves one step along the gradient per track cell.
  Channels are blended in RGB and truncated. Indexed and named stops
  resolve through the fixed export palette. Negative or non-finite values
  are rejected instead of clamped, and stops cannot use the terminal
  default color.
- The indeterminate track uses the caller-supplied `phase`. Automatic
  clock-driven motion belongs to the
  [loading indicator](#proposed-loading-indicators-and-component-covers)
  work. An omitted total is indeterminate, as upstream.
- The ETA uses the upstream estimator constants: a 60-second window,
  30-second extrapolation, and a one-second minimum span. Samples are
  taken on submit only when the completed fraction changes, because each
  scene replacement repeats the progress value. Mounting a bar, changing
  or removing its total, a decreasing fraction, and replacing its key with
  another kind reset the samples. A counting-down ETA invalidates paint
  when the session clock moves and wakes an idle live poll once per
  second.

## Proposed loading indicators and component covers

Termite's busy progress display takes a caller-supplied phase. The
[pinned loading probe](catalog-evidence.md#loading-indicator-and-component-cover)
also found an automatically animated indicator and a component-level
cover that follows the covered widget's allocated rectangle.

- Add a standalone indicator that samples the session clock. Center a
  themed sequence of dots in the clipped content box and use a static
  loading label under reduced motion. Share this renderer with the
  default component cover. Reuse the runtime's paint scheduling and
  stop scheduling refreshes when every indicator is hidden or static.
- Expose initial loading state and updates through the Rust API and the
  capability-gated shared document API. Attach updates to the mounted
  component generation. Allow a caller-supplied visual subtree as a
  replacement cover and validate it before changing state. Render custom
  content in the same clipped box, with its own internal layout.
- Paint the cover in the owner's existing layer and clip. Keep the
  owner and siblings in their allocated layout, suppress the covered
  paint and scrollbar targets, and retain descendant state and scroll
  offsets. Apply updates and resize to the retained scene so clearing
  the cover reveals the current content. Outer covers suppress nested
  cover paint and scheduling until visible again.
- Block routed pointer and keyboard input for the covered subtree,
  including capture and focused descendants. Keep other components and
  application-level escape or cancellation bindings usable. Reconcile
  focus using the existing hidden-focus rules. The stronger subtree
  input rule is a proposed Termite behavior based on the probe, which
  found that a focused descendant in Textual could still activate.
- Exercise direct controls and nested scroll regions, pre-mount covers,
  reduced motion, styles sampled at fixed times, custom content, resize,
  screen changes, and keyed replacement across installed clients and the
  live terminal and browser profiles.

Implementation notes:

- Focused descendants. Covered components are not focusable. When a cover
  appears over the focused component, focus moves to the first eligible
  component outside, as it does for hidden focus. It does not return when
  the cover clears. Pointer capture by a covered component is released.
  An explicit focus request for a covered component is rejected. This
  replaces the pinned behavior in which Enter still activated the focused
  child.
- Phases follow the absolute session clock rather than each indicator's
  start time, so all visible indicators move together and replays stay
  deterministic. The head dot advances every 250 ms, giving Textual's
  1.25 second cycle. Themed means fixed terminal-safe colors: bold cyan for
  the head, cyan behind it, and color 8 for the rest, as the tab track
  uses. The phase is computed in the paint path. A frame records whether
  it painted an animated indicator. Idle live polls then wait for the next
  phase boundary, the same way the header clock waits for the next second.
- The cover box is the owner's border box clipped by its ancestors. The
  standalone indicator centers in its clipped content box. The owner's
  subtree is still painted beneath the cover so that layout, scroll
  regions and retained state stay current. The cover then repaints the
  clipped box. Hit testing treats the cover as above every geometry entry
  recorded before it, which is the owner and its subtree. Later siblings
  and overlays remain reachable, except that a popover owned by a covered
  component still paints but consumes pointer input with no target.
  Appearing covers also clear a covered hover and its tooltip. Covered
  descendants promoted with `overlay: screen` are not raised above their
  cover.
- A custom cover is drawn as a separate scene sized to the clipped box and
  copied into the frame. Its keys never enter the hit geometry or
  component registry. Validation allows only visual nodes.
- The `loading` node field sets the initial state of each new mounted
  generation. A retained generation keeps its runtime state, as retained
  editor values do. Covers are stored per screen and dropped when their
  generation unmounts.

## Proposed stylesheet transitions

Use the session motion clock for changes to winning stylesheet values.
The [pinned transition probes](catalog-evidence.md#stylesheet-triggered-transitions)
cover mounted class changes, sampling, delay, interruption and reduced
motion. Termite currently exposes explicit transitions and motion bindings.

- Parse comma-separated property, duration, easing and delay entries.
  Accept seconds, milliseconds and bare seconds, with the pinned
  defaults of one second, linear easing and zero delay. Resolve
  hyphenated CSS property names through the same property registry used
  for declarations. Use the last entry for a repeated property, and
  support `none` and `initial` to clear the winning list. Reject invalid
  entries atomically with source diagnostics. Support the pinned easing
  names while keeping the existing explicit motion easing API.
- Use the transition list in the new winning cascade. Start on a
  mounted component when the target value changes because of class,
  focus, hover, theme, token or stylesheet changes. Initial mount uses
  the resolved value immediately. Inherited animated values flow
  through the normal style path. Key transitions by component
  generation and property, replacing any active or scheduled entry
  for that pair. Sample the previous interval at the current session
  time before retargeting. During a new delay hold that starting value.
  A zero-duration transition applies its target when its delay ends.
  Dropping the transition declaration applies the current target and
  drops queued work.
- Interpolate opacity, text opacity, offsets, padding, margins,
  dimensions and extrema, line padding, and the pinned foreground,
  background, tint, scrollbar and link colors. Resolve lengths in
  their real layout context, and use the sampled geometry for both
  paint and input. Retain symbolic destination rules after completion.
  Interpolate explicit color and alpha channels before profile
  conversion. When values are discrete or no continuous representation
  is available, keep the current value until the end and then apply
  the target. This covers position mode, text wrap and overflow,
  scrollbar visibility, and automatic-color state.
- Reuse session repaint scheduling and invalidate layout when a sample
  changes geometry. Reduced motion immediately applies the current
  winning target, including a delayed one. Unmount and screen
  replacement discard work tied to the old generation. Preserve
  explicit transition handles and their existing events. Stylesheet
  transition scheduling does not consume public IDs.
- Verify simultaneous property entries, exact clock samples, delay
  and interruption, pseudo-class and stylesheet updates, reduced
  motion, discrete steps, clipped hit areas, malformed reloads and
  unmount cleanup. Run the shared cases through the six installed
  APIs and compare terminal and browser frames.

The pinned parser keeps transition property names literally. The
hyphenated text-wrap case skipped animation, and animating a discrete
position value raised an error. Termite's proposed property resolution
and discrete behavior address those cases explicitly.

Implementation notes:

- The cascade stays stateless. Before each frame the session walks the
  mounted tree, compares each node's winning values for every property
  named by any transition declaration, and stores sampled values that
  the cascade overlays while the frame is drawn. A change therefore
  starts its interval on the first frame that observes it, the same way
  a browser waits for its next style recalculation. Replays draw after
  the change before advancing the clock.
- Easing names accept the pinned underscore spellings and hyphenated
  equivalents. Shorthand names such as `padding`, `margin`, `offset`
  and `border` expand to their longhands. Naming `transition` itself,
  an empty entry, a negative duration or unknown unit, or more than
  four fields rejects the stylesheet.
- Lengths interpolate when both endpoints share a unit, so a percentage
  or viewport width still resolves in its real layout context. Mixed
  units, `auto` and fractional dimensions are discrete. Interpolated
  integer channels truncate as in the pinned color blend. Overshooting
  easings stay inside each property's parsed range: dimensions and
  extrema stop at zero, padding stops at zero unless an endpoint is
  already negative (as the pinned spacing blend does), and line padding
  stops at one. Margins and offsets may overshoot freely.
- Inherited text flags and underline color read each ancestor's sampled
  values, so a moving ancestor reaches its descendants during motion.
- A missing background, background tint, tint or link background fades
  from or to the transparent form of the other color. A missing
  foreground or other color is discrete. Theme tokens resolve to their
  current color for comparison and interpolation, and the symbolic rule
  wins again after completion.
- Only the active root is tracked, including an active modal. Suspended
  screens drawn beneath a modal from the navigation stack are not
  tracked and resolve their raw cascade without motion samples, even
  when their node keys repeat keys on the active screen. Pushing,
  popping or switching screens gives the restored or mounted tree a new
  generation, so interrupted work is discarded and the resolved value
  applies immediately.
- Because changes are detected when a frame is prepared, a change made
  between draws starts, and a retarget samples the previous interval,
  at the first draw that observes it rather than at the moment of the
  change. This deviates from sampling at the session time of the change
  and is invisible to replays that draw before advancing the clock.
- While any rule declares a transition, the pre-frame pass resolves the
  cascade for every mounted node on every draw, even when no interval is
  active. Large trees pay that cost per frame; a stylesheet without
  transition declarations skips the pass.
- Explicit transitions keep their handles, values and events, and
  stylesheet intervals are keyed internally by component generation and
  property, so they emit no motion events and consume no public
  transition IDs.

## Proposed terminal color policies

Termite already preserves indexed colors at truecolor and indexed depths.
Its monochrome depth maps all colors to terminal defaults. The pinned
Textual app makes ANSI palette handling and no-color preference separately
observable. The [selector and filter probe](catalog-evidence.md#pseudo-class-reconciliation)
records the four combinations.

- Add a typed Rust session policy and an additive, capability-gated shared
  document operation. Set palette handling to native or resolved RGB, and
  set the no-color preference explicitly or sample `NO_COLOR` on request
  from the host environment. An empty value counts as present. Sample once
  per policy update and leave the process environment untouched. Existing
  callers start with native palette handling and no explicit no-color
  preference. Explicit monochrome depth also activates `:nocolor`.
- Match `:ansi` when native palette handling is selected, independently of
  the depth and `:nocolor` match. Match `:nocolor` when the explicit or
  sampled preference is active or depth is monochrome. Use those states
  for queries, cascade, and suspended screens. Apply the policy atomically
  and recompute affected layout, focus, and paint before exposing the frame.
  Reject invalid shared requests before changing policy or frame state.
- Convert colors after layout, blending, and compositing, using the
  completed-frame color projection. In RGB mode, resolve explicit indexed
  colors through Termite's export palette, with an optional 16-entry RGB
  override for the first 16 slots. Keep terminal-default colors implicit.
  With no-color enabled, native mode uses terminal defaults and RGB mode
  uses luminance grayscale (0.2126 red, 0.7152 green, 0.0722 blue, rounded
  to the nearest integer). Apply the same policy to foreground, background,
  and underline color. Preserve glyphs, text attributes, and hit regions.
- Apply the configured depth to the resulting colors. At indexed depth,
  map grayscale to the closest supported neutral xterm entry, including
  black and white. Explicit monochrome depth always uses terminal
  defaults. The legacy snapshot encoding and the existing color-depth
  operation remain available with their original behavior.
- Compare both snapshot encodings, browser cells, SVG, and terminal draws
  against the same staged policy. Verify consecutive transitions to catch
  stale foreground, background, and underline colors. Include explicit
  policy and opt-in environment cases in native terminal PTYs, and report
  any backend-level suppression separately from logical frame results.

Implementation notes:

- The shared operation is `color_policy`. Each request replaces the whole
  policy, so omitted fields return to native handling, no preference, and
  no override. `color_policy_state` reads the policy without changing it.
  Both replies report the explicit or sampled preference and the current
  `:ansi` and `:nocolor` matches. The operation is documented for
  ABI 1.91. It adds no capability bit.
- The 16-entry override uses RGB color codes from the protocol's color
  encoding. It is stored in either mode but only applies to RGB handling.
  Named white and cyan resolve through slots 15 and 14, matching the
  export palette and the bright ANSI colors that backends emit for them.
- Grayscale uses integer arithmetic with halves rounded up. At indexed
  depth it maps to the nearest neutral among the cube diagonal (16, 59,
  102, 145, 188, 231) and the gray ramp (232 to 255), preferring the lower
  index on ties. Slots 0 to 15 are skipped because their RGB values depend
  on the terminal palette.
- `set_color_depth` also reconciles selector states when switching into or
  out of monochrome changes the `:nocolor` match. The conversion then
  reaches the frame in the same draw.
- Termite's RGB handling uses its fixed export palette, so native red
  becomes `#800000` instead of the Textual theme's `#f4005f`. The native
  test supplies `#f4005f` through the override and reproduces the pinned
  `#3b3b3b` and `#b6b6b6` no-color shades.
- The live Crossterm check samples an empty `NO_COLOR` value, which
  Crossterm does not act on. A second run with `NO_COLOR=1` verifies that
  Crossterm drops SGR colors itself while `inspect_cell` still reports the
  projected grayscale.

## Proposed TextArea syntax profiles

The pinned TextArea offers an optional language catalog, caller-provided
grammar registration, highlight-query replacement and named themes. Termite
currently has Rust and JSON lexical highlights. Keep the legacy
`options.syntax` choices and `Editor::syntax` with their existing behavior.
Add a separate opt-in syntax profile that selects an installed grammar,
its highlight query and a theme. [Pinned Textual TextArea](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L1057)

Provide an optional native syntax build and test a pinned Tree-sitter
runtime against Rust 1.88. Tree-sitter 0.25.10 is a candidate based on its
declared Rust floor of 1.82 and the [15-grammar probe](release-audit.md#textarea-grammar-feasibility).
Resolve the dependency graph in the Termite workspace before selecting
the release versions. Reconcile the packaged optional
catalog with the 15 pinned languages before claiming parity. Keep parsing
in the hosted crate. The alloc-only renderer takes styled cells and has no
parser dependency. [Tree-sitter 0.25.10 manifest](https://github.com/tree-sitter/tree-sitter/blob/v0.25.10/Cargo.toml#L24) · [Tree-sitter parser ABI compatibility](https://github.com/tree-sitter/tree-sitter/blob/master/docs/src/using-parsers/7-abi-versions.md)

Register built-in and caller-provided grammars by name with the host
session. The Rust entry point takes a typed language. The versioned C ABI
registers the language returned by a trusted generated parser entry point.
The host keeps any native module and its grammar storage alive for the
registration's lifetime. C++, Python, Go and Lua use the same ABI and
document the native grammar build and ownership contract. The scene
document and browser client can select installed names. Registration of
native code occurs through an explicit host call outside the scene and
browser protocols.

Treat a profile as a named grammar, compiled query and theme. A theme
maps query capture names to shared text attributes and colors. Different
profiles can use the same installed grammar so editors can have independent
queries and themes. Compile and validate candidate updates before publishing
them. An invalid query, incompatible parser ABI or unknown name leaves
mounted editors and their previous profiles intact. Reject removal while a
grammar, theme or selected profile is referenced. Switching a profile or updating its query
or theme invalidates paint for its mounted users and preserves the text,
selection, scroll, focus and undo history. Capability discovery reports
whether the installed library supports grammar-backed highlighting.

Cache parser output by text revision, grammar and query generation. Edits
and undo/redo invalidate stale highlights. Theme changes reuse capture
ranges. Normalize captures into UTF-8 byte ranges and compose their style
fields at whole-grapheme boundaries. Apply broad ranges before narrower
ones and later query patterns last for equal ranges. A narrower capture
that sets only color keeps compatible attributes from its ancestors.
Keep the editor's selection background and caret style visible over syntax
paint. Reuse the editor's existing wrapping and hit geometry.
Verify multiline captures, nested ranges, wide cells, grammar switching,
live theme and query replacement, malformed setup rollback, and independent
profiles through six independently installed consumers. The pinned queries
use equality, regex and membership predicates. The [upstream paint probe](release-audit.md#pinned-textarea-paint-behavior)
shows how overlap and metadata affect representative JSON and Python
cases. Verify equivalent syntax paint and preserve Termite's editing
state on profile changes. Record remaining query behavior per language.
[Tree-sitter highlighting](https://tree-sitter.github.io/tree-sitter/3-syntax-highlighting.html)

### Implementation notes

- The Cargo feature `syntax` on `termite-tui` and `termite-tui-ffi` pins
  Tree-sitter 0.25.10, `tree-sitter-language` 0.1.7 and the 15 grammar
  versions from the feasibility probe. The lockfile resolves them under
  Rust 1.88. Markdown uses the block grammar with default features off and
  XML uses its XML entry point. The packaged queries are the unchanged
  Textual 8.2.8 files in `crates/termite/src/syntax_queries` with a `NOTICE`
  that reproduces Textual's MIT license. The runtime and grammar crates
  declare MIT licenses. The feature is off by default, so default installs
  and the alloc-only renderer resolve no Tree-sitter package.
- Discovery is the `syntax_catalog` document operation and
  `Session::syntax_catalog`, not a capability bit. A feature-free library
  reports `available: false` and empty lists, returns
  `UnsupportedOperation` for syntax mutations and rejects scenes that
  select a profile. `termite_register_syntax_grammar` exists in both builds
  and returns `TERMITE_UNSUPPORTED` without the feature.
- The registry ships one named theme, `termite`. Profiles are explicit.
  Omitting `query` uses the packaged query for a packaged grammar. Caller
  grammars have no packaged query. Packaged grammars cannot be replaced or
  removed. Registering an existing caller name replaces the grammar only
  after every dependent profile query compiles against it.
- Selection is by resubmitting a keyed scene with `options.syntax_profile`,
  which cannot be combined with the legacy `syntax` option. Profile removal
  checks the active view and every suspended screen and inactive mode.
- Paint is cached per editor key by text, profile query generation and
  theme generation. A theme change recomposes cached capture ranges. Each
  grapheme takes the composed style at its first byte. Selection and caret
  cells take the editor selection's set fields (background and bold) over
  syntax fields and drop syntax `reverse`. Syntax foreground and attributes
  remain visible. Upstream lets a syntax background replace the selection
  background. Termite keeps the selection visible, as the acceptance case
  requires.
- Query text predicates are evaluated by the Rust runtime. Directives such
  as `#set!` and Textual-specific `#is?` predicates do not affect paint.
  The packaged SQL query matches integers with the Lua pattern `%d`, which
  the regex engine does not treat as a digit class. SQL integer literals
  therefore use the query's later `@string` capture.
- Pinned Textual's parser read callback ends every line, including the
  last, with the document newline. Termite likewise parses the text with
  one trailing newline and clips captures to the text. Without it the
  Markdown block grammar parses a heading at the end of the text as an
  `ERROR` node, and no heading capture matches. With it,
  `(atx_heading (inline) @heading)` matches, so the packaged theme makes
  the heading marker and text bold, with or without a final newline.
- A separately built caller grammar is verified with the PowerShell parser
  0.26.4, outside the packaged catalog. Rust tests register it through the
  typed API and the C entry point. `tests/verify_syntax_grammar.py`
  compiles it as a shared module. A client per language in
  `tests/syntax_grammar` and the `syntax_grammar` Rust example load that
  module with `dlopen` (Lua through a small host module that returns the
  entry point as light userdata) and register it through their own
  bindings. The verifier requires identical replies from all six for
  registration, paint, replacement, rejected removal and removal. Against
  a feature-free library the five foreign clients report
  `TERMITE_UNSUPPORTED`.
- `tests/verify-consumers.sh` accepts `TERMITE_FEATURES=syntax` for a
  feature-enabled install. The syntax fixtures run when every consumer
  reports the feature available. Otherwise the verifier checks that every
  consumer reports it unavailable. The syntax fixtures are listed in
  `SYNTAX_FIXTURES` rather than registered with `verify_replay`, because
  they need the optional feature.

## Proposed stylesheet line padding

The [pinned line padding probe](catalog-evidence.md#stylesheet-line-padding)
shows that wrapped content reserves space beside each line and expands
its intrinsic width. Termite currently supports padding around the
component box. Add the separate `line-pad` declaration to the shared
stylesheet rules used for rich-text layout.

- Accept a positive cell count in the renderer's supported coordinate
  range and support `initial` to clear it. Use the existing cascade,
  including importance and specificity, and report invalid declarations
  with source offsets. The declaration applies to a matched text
  surface and its own lines.
- Wrap within the text width after reserving both pads. Align and
  justify within that inner width, retaining separate box padding and
  border geometry. When the declaration is present, use word wrapping
  unless the resolved stylesheet explicitly selects `nowrap`.
  In nowrap mode, measure and draw with zero line padding, including
  when overflow folding produces additional rows.
- Add both pads to intrinsic width in wrap mode. At a constrained
  width, reduce the pads symmetrically, leaving at least one content
  column when the viewport has cells. Use the same inner width for
  row measurement, clipping and paint. Keep explicit rich-text row
  reservations and avoid emitting part of a wide grapheme.
- Paint the pad as surrounding text-surface background. Padding cells
  carry the component's ordinary geometry and no inline action or
  link. Apply the same origin to painted glyphs and their pointer
  targets. Keep existing public Rust flow types and snapshot formats.
- Verify left, center, right and justified lines, intrinsic size,
  nested component padding, nowrap folding, wide and combining
  glyphs, resize, clipped links, and stylesheet reload across the
  common text surfaces. Exercise equivalent installed APIs and
  compare their cells and interaction results.

The proposed nowrap and narrow-width behavior is explicit. The pinned
nowrap fold probe reserved an unused row, and the narrow clip probe
painted the full left pad even when the right pad did not fit.

## Proposed paragraph wrap trimming

Offer an opt-in wrap-trimming policy for paragraph content in Rust and
the shared scene API. Keep the default indentation-preserving behavior.
Resolve trimming during line composition so measurement, visual row
offsets, styled snapshots, and inline hit targets use the same lines.
Preserve the authored spans and apply the policy only when word wrapping
is enabled. Strip leading breakable whitespace before fitting a row.
Keep one visible row for an authored blank or whitespace-only hard
line and preserve nonbreaking spaces. Enabling the policy enables
word wrapping for the default fold overflow, subject to stylesheet
wrap overrides.

Verify the [pinned Paragraph case](catalog-evidence.md#static-content-and-paragraph-viewports)
in all six installed APIs. Compare leading spaces, continuation
whitespace, whitespace-only lines, and nonbreaking spaces against the
pinned wrapper. Include a wide grapheme, a linked span, and a resize
that changes which visual lines the viewport shows.

## Proposed tab stops in rendered text

The [pinned rendered-text probe](catalog-evidence.md#literal-tabs-in-rendered-text)
found eight-column expansion for ASCII. Wide and combining text used
different stops depending on its spans, and an auto-width label
measured the unexpanded source. Termite currently shows a replacement
glyph for each literal tab in this display path.

- Expand a tab into spaces through the next eight-cell stop from the
  start of the current hard line. Count display cells in both plain and
  styled content. Consecutive tabs each advance a stop, and a newline
  resets the column. Compute stops before soft wrapping, alignment,
  scrolling and clipping. Explicit spaces retain their current behavior.
- Share the expansion rule across intrinsic width, row measurement and
  painting in the common renderer. This lets an auto-width box account
  for its expanded content and gives a tab the same position when a
  style is added or removed. Use the existing rich-text representation,
  document operations and snapshot formats. Apply the rule throughout
  labels, attributed content, Markdown, table cells and retained logs
  wherever they use the shared text path.
- Keep tab bytes in source and serialized values. Every painted padding
  cell inherits the source tab's style and semantic target. Resolve
  targets only on visible cells and leave generated ellipses inert.
  Continue escaping other control glyphs and keep TextArea caret and
  input behavior in its separate design.
- Exercise ASCII, wide and combining glyphs, adjacent tabs, explicit
  line breaks, styled tab spans, resize and wrap, auto width, clipping
  and retained rows. Compare plain and attributed snapshots and hit
  targets through all six APIs. Verify equivalent host and alloc-only
  cells and exercise terminal and browser output.

## Proposed TextArea tab stops and Tab key modes

Expand document tabs to configurable stops measured in terminal cells
from the beginning of each hard line. Use four columns by default and
take wide graphemes into account. Document values, UTF-8 offsets, undo,
clipboard and syntax captures keep the original tab bytes. Keep the
existing field, input template and masked display behavior. The
[pinned Textual tab probe](release-audit.md#pinned-textarea-tab-behavior)
records the observed source, paint and routing cases.

Use the same display widths for measuring, wrapping, painting, caret
reveal and pointer mapping. Compute each tab's width before wrapping so
resize and soft breaks preserve its logical stop. Treat the tab as one
source grapheme. Whole or clipped padding cells hit the tab's start,
the next source glyph has its own offset, and a selection paints all
visible cells of the tab. A tab wider than a visual row paints the
available padding on one row and lets subsequent text start on the next
row. Keep gutter cells outside the tab calculation. Limit padding work
to visible cells so a document with many tabs stays practical at large
configured widths.

Add optional document settings for tab width and for what Tab does.
Support inserting a literal tab, inserting spaces to the next stop, and
moving focus. The default Tab action still inserts the existing
`indent` string. A configured literal or spaces-to-stop action acts as
one undoable edit. Focus mode routes Tab and Shift+Tab through the
ordinary focus system. Validate the tab width before mounting or
reconfiguring an editor. A width change reflows paint and remaps the
caret without changing document offsets or undo history. Expose the same
settings through Rust and the versioned document API for C, C++, Python,
Go and Lua.

## Proposed aligned reveal and scroll motion

The [mounted scroll probe](catalog-evidence.md#aligned-reveal-and-scroll-motion)
distinguishes nearest-edge reveal, centered and leading-edge reveal,
and clock-driven motion for an ordinary scroll owner. Keep the current
immediate commands and their defaults.

- Let a new reveal option select nearest, center, or start on each
  enabled axis. Use the target's arranged rectangle and the effective
  viewport after fixed edges, gutters, and clipping. When the target is
  larger than the viewport, keep its leading edge visible by default.
  Honor overflow locks unless forced. For nested owners, calculate the
  final inner placement first and use it for the outer owner's destination.
- Let callers opt into absolute, relative, and reveal motions with an
  easing curve, duration or speed, and optional completion action.
  Reuse the session clock and reduced-motion policy. Keep each requested
  axis independent so replacing one destination leaves the other
  moving. Use the sampled cell offset for painting, pointer routing,
  inspection, and scrollbar state.
- Bind motion to the mounted owner. Clamp each destination after
  resize and keep it within the new extent. Scrollbar drag and direct
  scrolling supersede motion on the affected axes. Dropping the owner
  cancels its pending completion.
- Verify centered and leading-edge reveal, nearest defaults, nested
  clipping, locked axes, intermediate and final frames, interruption,
  resize, completion and reduced motion through all six installed APIs.
  Check pointer targets during movement in Chromium and PTYs.

Implementation notes:

- `reveal_component` accepts `align` with `x` and `y` placements, and
  `scroll_to`, the new `scroll_by` and `reveal_component` accept `motion`.
  Rust exposes `reveal_component_with`, `scroll_to_with` and `scroll_by`
  with `ScrollOptions`, `ScrollMotion` and `RevealAlignment`. The existing
  operations and replies are unchanged.
- Centering floors half-cell remainders, so an odd gap leaves the target
  one cell nearer the leading edge. The pinned probe had an even gap.
- Animated reveal calculates every owner's final offset with the
  immediate inner-to-outer algorithm. It then restores the current
  offsets and moves each changed axis.
- Motion is owned by mounted scroll regions and sampled once per clock
  reading before layout. Sampling is also run by `poll_runtime`, so
  completion does not require drawing. A region on an inactive screen is
  not sampled until it returns.
- The completion action is reported once through `poll_runtime` as
  `scroll_complete`, with the requesting owner: the region for
  absolute or relative scrolling, or the revealed component. One request
  can cover several owners and axes. Replacing or stopping any of its
  axes discards the action, as does unmounting the owner or a moving
  region. A request with nothing to move completes immediately.
- `scroll_by` starts from the current sampled offset. Speed timing uses
  the largest change across the request, so all axes finish together.

## Proposed stylesheet stream layout

Add `layout: stream` as a vertical layout for a long sequence of
unequal-height children. The [mounted stream probes](catalog-evidence.md#stylesheet-stream-layout)
record sizing, resizing, layer, and append behavior in the pinned app.

- On a container that supports stylesheet layout, arrange its displayed
  children in authored order. Reserve existing docks and splits before
  streaming ordinary children within each named layer. Collapse adjacent
  top and bottom margins. Fill the remaining width minus the child's
  horizontal margins, and derive its height from content and its box
  insets. Apply cell-valued min and max height and ignore ordinary child
  width, height, relative extrema, and absolute offsets in stream flow.
- Measure using the width left after margins and insets, and paint and
  route hits from those placements. This keeps all wrapped rows
  available to scrolling. The pinned margin probe clipped a row
  because its height was measured before deducting side margins.
  Use the existing scrollbars, nested viewport, and focus reveal rules.
- Retain placement records in content coordinates per mounted
  container and layer. Reuse the unchanged prefix on append and
  remeasure from the first affected child when content size, selectors,
  layout inputs or keyed order change. Invalidate on width, layer or
  screen changes and discard records on unmount. Use the current clip
  to bound visible paint and hit work. Mounted components remain
  available to queries and focus traversal off screen.
- Preserve the existing offset on append when it still fits, even when
  it was the prior end. Use ordinary explicit scroll and reveal
  operations to reach the new tail. On stylesheet reset, restore the
  authored layout and clamp scrolling to the new content extent.
- Verify mixed heights, relative and fixed sizing, margins, layer
  reservations, append at multiple offsets, width reflow, keyed
  replacement, focus reveal and pointer hits across the installed APIs.
  Add a native assertion that records before an unchanged append are
  reused, with equivalent output after invalidating a cached row.

## Proposed optimal width expansion

Add `expand: optimal` and `expand: greedy` to the stylesheet cascade.
The [pinned expansion probes](catalog-evidence.md#optimal-width-expansion)
show that the declaration affects a child's contribution to auto-width
measurement. The child's final fractional allocation can still be
larger or smaller once the parent width is known.

- During intrinsic width measurement, use an optimal fractional
  child's measured content and insets as its contribution. Propagate
  that result through auto-width ancestors using the existing sizing and
  margin rules. A greedy fractional child may instead request the
  available width, including when an auto-width container wraps it.
  Hidden children and footprints excluded from flow contribute nothing.
- Apply the rule on the width axis. Keep existing definite and
  viewport-relative dimensions, percentage reference rules, and
  min/max bounds. After resolving the parent width, allocate all
  fractional positions and tracks through the same weighted solver.
  An optimal child continues to share space with greedy siblings.
- Use existing grid track sizing to aggregate measured children, gaps
  and cell-valued tracks. Compute positive intrinsic contributions for
  fractional tracks containing visible content, and keep the full
  reservation of definite tracks. The pinned grid probes measured
  zero for one fractional grid and a parent smaller than its fixed
  tracks in another case. Termite's proposed geometry keeps the
  measured track extent consistent with paint and scrolling.
- Leave absent declarations and `initial` on Termite's existing
  intrinsic rules. Resolve explicit overrides, specificity and
  important declarations through the same stylesheet cascade.
  Recompute placement when an applicable policy, viewport, or
  content size changes and preserve mounted widget state.
- Verify auto and definite parents, nested optimal and greedy
  contributions, mixed siblings, constrained boxes, auto and
  fractional grid tracks, vertical dimensions, resize and reset
  through all six installed APIs.

## Proposed cumulative rounding for stylesheet flow

Keep stylesheet lengths fractional while solving the main axis of a row
or column. Resolve percentages, parent and viewport units, and existing
fixed min/max limits before conversion to cells. Preserve the current
measurement of intrinsic lengths, the reservation of collapsed margins
and content-box insets, and the redistribution of space among bounded
`fr` siblings. Feed the same resolved lengths to flow measurement and
placement. [Measured main-axis cases](catalog-evidence.md#stylesheet-flow-rounding-cases)

Walk the children in authored order and convert each accumulated leading
and trailing edge to cells using floor. Derive a child's extent from the
two edges. Integer gaps participate in the same positions, and the final
edge determines the occupied extent for alignment and scrolling. Use
bounded finite arithmetic and stabilize results that differ from an
integer only by floating-point roundoff. Preserve deliberate overflow
when the declared sizes exceed the container. Apply clipping and map
pointer hits from the final arranged rectangles.

Keep authored integer geometry in typed scenes and the existing rounding
for signed visual offsets. The change covers the main axis of stylesheet
rows and columns. Independent cross-axis lengths and existing CSS grid
track placement keep their current rules. Review fractional extrema as
a separate behavior contract. The pinned runtime probe measured
overflow for some fractional extrema and rejected all four `auto`
extrema. [Sizing audit](catalog-evidence.md#relative-sizing-and-cell-rounding)

Verify horizontal and vertical layouts, odd halves, equal fractions,
mixed relative and flexible sizes, fixed bounds, collapsed margins,
deliberate overflow, resize, clipping and hit order across all six
installed APIs. Compare changes to existing fixture geometry against
the pinned implementation before updating expected values.

## Proposed fractional size bounds

Accept a finite nonnegative fractional value for stylesheet
`min-width`, `max-width`, `min-height` and `max-height`.
Use the existing cascade, reset rules and box sizing. The
[mounted probes](catalog-evidence.md#relative-sizing-and-cell-rounding)
measure fixed, flexible and cross-axis bounds, margins and grid slots.

- For a child whose preferred size participates in ordinary flex flow,
  use the same fractional unit for its preferred size and fractional
  bounds on that axis. Resolve the unit against the remaining room
  after margins and fixed allocations. Evaluate lower bounds before
  upper bounds, retaining the current maximum-wins rule for conflicts.
  Leave surplus space free when finite caps leave no child that can
  grow. Preserve overflow required by fixed allocations or hard cell
  minimums.
- For a fixed or intrinsic preferred size, an independent cross axis,
  or a child fitted in an already allocated grid or dock slot, use
  the available extent after that child's margins as the fractional
  basis. Apply content-box or border-box insets once. Unresolved
  fractional limits in intrinsic measurement resolve against the
  available finite extent once the box is fitted. Placement and hit
  geometry share the resolved sizes. The stream layout keeps its
  separately specified treatment of child size declarations.
- Resolve and clamp exact sizes before converting to cells. In a
  24-cell row with children of `3fr` and `1fr`, a `1fr` maximum
  on the first child yields 12 and 12. A `0fr` maximum yields
  zero and 24 on undecorated boxes. The 12/12 allocation is an
  explicit Termite decision. Pinned Textual measured 23/23 by
  evaluating the caps against different units in its two passes.
  Keep the existing rejection of `auto` extrema.
- Verify both flow axes, cross-axis and fixed slots, box sizing,
  contradictory limits, zero room, hard-minimum overflow,
  key-preserving resize, reset and pointer hits across all six
  installed consumers. Keep the existing cell-valued and percentage
  extrema replays as compatibility checks.

## Proposed screen overlays and placement constraints

The [pinned overlay and constraint probes](catalog-evidence.md#screen-overlays-and-placement-constraints)
exercise ordinary mounted children. Add the stylesheet equivalents to
the existing placement and render pipeline.

- Resolve `overlay: screen` as a raised surface owned by its mounted
  node. Keep its size and anchor in the containing layout's coordinates.
  Use its candidate position in the layout and omit its footprint from
  sibling flow, track sizing and scroll extent. Translate the anchor with
  its scrolling ancestors. Clip raised content to the active screen or
  modal viewport so it can extend beyond the original parent clip.
  Traverse collapsed layout ancestors to keep the anchor when they
  have no ordinary footprint. Absolute placement retains the raised
  box's measured height inside a collapsed parent.
  Blend raised paint against the screen backdrop using the opacity
  of its mounted ancestors, including collapsed parents.
- Paint raised subtrees after ordinary content in the active scope.
  Use authored paint order to break ties, with later overlays on top.
  Route input to the same visible cells and keep component, focus and
  event ancestry intact. Preserve the existing order of application
  popovers and commands above scene content. Teardown and screen
  suspension remove hit regions and pointer capture for inactive
  overlays. Reset `overlay` to `none` or `initial` to restore normal
  layout and clipping.
- Resolve `constrain` as one value for both axes or two values in x,
  y order. Independent `constrain-x` and `constrain-y` declarations
  participate in the same cascade and perform their named operations.
  The pinned parser stored the hyphenated longhands without applying
  them to the resolved axes. Use `none` as the initial axis value.
- Apply screen-coordinate constraints after positioning, offsets and
  scroll translation. `inside` translates the margin box into the
  active viewport. `inflect` first shifts an overflowing axis toward
  the interior by the widget extent plus the larger margin on that
  axis, then applies the inside clamp. A too-large box starts at the
  leading interior margin and clips in paint. The constraint preserves
  box size and the original sibling footprint. Normal components keep
  their ancestor clip. A raised overlay uses the active viewport clip.
- Verify per-axis cascade and reset, signed offsets, margins, oversized
  boxes, overlap order, visibility changes, nested scrolling and active
  screen boundaries. Compare geometry, focus, styled cells, and pointer
  routing across the installed APIs and terminal and browser profiles.

The [floating Select design](#proposed-floating-select-menu) owns
menu-specific anchoring, highlighting, dismissal and value commitment.
Its placement may reuse the screen projection and clipping primitives.

## Proposed field completion providers

Preserve static suggestions and explicit index-based acceptance.
Add an opt-in host provider for field completions. Offer an asynchronous
request and result path across the six APIs using the same lifecycle
model as custom field validation. Each request identifies the mounted
field generation, provider and value revision. Queue at most one
request per current revision and reject results after edit, provider
replacement or remount. An empty match clears the current preview.

When enabled, match with case-sensitive or case-folded comparison.
Keep the canonical completion separate from the displayed suffix
and derive that suffix at a grapheme boundary. An optional bounded
cache scoped to provider identity and normalized value records hits
and misses. In a focused field, paint the suffix as subdued preview
text, leaving the underlying value and its validation intact.
Keep password masking in preview, cursor mapping and inspection of
rendered cells.

Right with a collapsed caret at the end of the current value accepts a
visible completion when ordinary routing leaves the key unclaimed.
Treat it as one undoable edit and reveal the new caret. Keep explicit
static acceptance through the existing operation. Verify rapid edits, a
late result after returning to an earlier value, remount, cache
hits and misses, Unicode case folding, resize, masking, and
application shortcut precedence. [Pinned completion probe](catalog-evidence.md#field-completion-providers)

Implementation notes:

- The provider is a field `completion` option with a `provider` ID,
  `case_sensitive` (default true) and a `cache` size (default 0, at most
  256). Hosts pull requests with `begin_field_completion`, as with custom
  validation. The call returns the same ticket until the value changes,
  which limits each revision to one request. An empty value makes no
  request.
- A ticket carries the mount generation, provider ID and value revision.
  Every value change, including undo and redo, starts a new revision.
  Changing the provider options on resubmission starts a later revision
  and clears the cache, so tickets from a replaced provider stay stale.
- Case folding uses full Unicode folding, so `STRASSE` matches `Straße`.
  The suffix starts at the first grapheme boundary of the completion
  whose folded prefix equals the folded value. A completion with no
  remaining suffix clears the preview.
- The cache is keyed by the folded value when matching is
  case-insensitive. It stores empty and nonmatching results as misses,
  evicts the least recently used entry, and records only accepted
  results. `widget_state` reports whether the current result is cached.
- Templates and document editors reject the option, because template
  slots already own the cells after the value.
- The caret at the end of the value covers the first suffix cell. Plain
  Right accepts. Shift+Right, a read-only field and a caret before the
  end keep ordinary movement. Shortcuts already route before focused
  widgets, so a Right binding takes precedence without extra handling.

## Proposed template placeholders

Use the existing field placeholder option as positional display text
when a template is active. Index it by template position, including
literal separators. Paint a placeholder grapheme only for an empty
editable slot, using the template blank marker when the placeholder
does not reach that position. Keep literal separators from the
template and apply the subdued placeholder style to empty slots.
[Pinned template probe](catalog-evidence.md#masked-input-placeholders)

Share one display mapping for measurement, paint, horizontal scroll
and caret placement, so wide placeholders follow the same cell
boundaries. Pointer hits beyond the stored value still address its
end. Updating the placeholder on a mounted field retains the value,
UTF-8 cursor and selection, validation state and undo history.
Verify partial values, short and wide placeholders, live replacement,
narrow or scrolled fields, and continued edits across all six APIs.

Implementation notes:

- The opt-in is a non-empty `placeholder` on a template field. Without
  one, the display, cell styles and hit mapping match the previous
  template behavior, so no new option or Rust builder is added; Rust
  callers set `Editor::placeholder` as before.
- The subdued style is the foreground `Indexed(8)` already used by
  placeholder chrome. It applies to every empty slot, including blank
  markers, only while a placeholder is set. The caret and selection
  styles still take precedence.
- Interior slots cleared to the stored space also count as empty, so a
  value such as `12- 4` with placeholder `ab-cd` displays `12-c4`.
- A placeholder grapheme that is a control character or has no width
  shows the blank marker. If any shown placeholder grapheme would join
  a neighbouring value or separator into one grapheme, the whole field
  falls back to blank markers so each display grapheme still addresses
  one template position.
- Pointer hits on a template field now walk the shared display instead
  of the stored text, so clicks after a wide placeholder in an interior
  empty slot land on the painted position.
- [Placeholder replay](../../../../tests/fixtures/template-placeholders.ndjson)
  covers the pinned `12-` probe, interior empty slots, wide placeholders
  in a scrolled four-cell field, live replacement and undo. The protocol
  entry is documented as ABI 1.88.

## Proposed template group commands

A separator run divides a template into editable groups. Derive each
group's start from the compiled slots and map it to a UTF-8 byte offset
in the stored field. Default Ctrl+Left and Ctrl+Right move to the
previous or next boundary, clamped to the stored value. A run of
adjacent separators contributes one boundary. Propose extending the
selection on Ctrl+Shift+Left or Ctrl+Shift+Right for consistency with
the existing Shift+Arrow behavior. Resolve registered application
shortcuts first through the current key dispatch.

Ctrl+W clears editable slots back to the current group's start, or
clears the previous group when already at a group start. Ctrl+Backspace
and Alt+Backspace clear editable slots to the end of the current
group. A selected range takes precedence over either group range.
Reuse the template replacement operation so one command retains
separators and unrelated slots, invalidates stale validation and makes
one undo entry. Place the caret at the start of the affected editable
range. Preserve the read-only guard and ordinary single-slot keys.

Verify both directions, adjacent separators, wide input, partial
values, selection extension, application binding precedence,
read-only, validation, and one-step undo across the installed APIs.
[Pinned group probe](catalog-evidence.md#masked-input-group-commands)

Implementation notes:

- Group commands apply to every template field without a new option.
  Fields without a template still leave these modified keys unclaimed.
- Navigation boundaries also include offset 0, as the pinned field
  does when no earlier separator exists. A leading separator therefore
  has a boundary before it.
- Ctrl+Left and Ctrl+Right start from the caret and collapse an
  unextended selection. Ctrl+Alt, Super, Meta and Hyper combinations,
  Ctrl+Shift+W and Ctrl+Shift+Backspace stay unclaimed.
- From a separator, forward clearing covers the following group.
  When nothing applies, the commands reuse the single-slot deletion
  result and leave the value unchanged.
- No scene field or capability is added. The shared document path
  reaches the behavior through the existing editor key routing.
  [Group replay](../../../../tests/fixtures/input-template-groups.ndjson)

## Proposed floating Select menu

Add an opt-in floating presentation to the existing single-select
control. Keep the current inline presentation as the default for
existing Rust and scene callers. The floating menu draws over the
active screen from an arranged anchor. Offer compact and bordered
appearances with the same menu behavior. Compact uses a one-row
anchor and a borderless menu. The bordered appearance adds one cell
on each side of both surfaces. Both keep neighboring layout stable
when the menu opens. Reuse the choice model for selected keys, disabled options, cursor,
scrolling and typed outcomes. [Pinned Select overlay](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_select.py#L324)

Use the arranged anchor width and its bottom edge as the desired
placement. Constrain the surface vertically to the active viewport by
shifting it upward when needed, including across the anchor if required.
Clip the visible width to the viewport. Limit its height to the
configured row budget and available viewport, using a 12-row surface
by default in floating mode. The neighboring controls keep their
arranged bounds. Recompute from the visible anchor after resize or
scroll and clamp the popup offset to its actual visible rows. If the
anchor leaves the visible view, dismiss its popup with the committed
selection intact. [Pinned geometry probe](release-audit.md#pinned-select-overlay-geometry)

The existing public popover stores absolute bounds and a plain text
body. Use an internal transient surface for the choice popup so each
row retains its style, selected state and stable option key. Draw and
route input from the same clipped rectangle in the composed frame.
Resolve ownership with the mounted component generation. Only the
visible popup intercepts option input, and a click on a disabled row,
border or unoccupied padding cannot commit a value. Use the existing
screen and modal ordering for transient surfaces. Keep explicit
tooltip and notification overlays input-transparent.

Keep keyboard focus on the logical Select while open. Arrow keys
move and reveal the eligible cursor. Wheel scrolling stays within
the popup while its offset can advance. Enter or a visible enabled
row commits through the current choice outcome. Escape, focus loss,
screen suspension and unmount remove the surface. Preserve the
committed item and restore its highlight after cancellation.
Offer opt-in type-to-search in both select presentations. While the
menu is open, append printable character input without command
modifiers to a case-insensitive substring query over displayed
option labels. Skip disabled options and rank matches by their
character offset, then by menu order. Reveal the matching cursor
using the existing scroll range and keep the committed value until
ordinary activation. A query with no match leaves the cursor in
place. Reset the query after 700 ms on the session clock or when the
menu closes. Search starts fresh on reopen and shares the choice's
mounted generation. Use resolved text from attributed labels when
available. [Pinned keyboard search probe](release-audit.md#pinned-select-type-to-search)

Offer two opt-in empty-value policies for both menu presentations.
The clearable policy inserts a navigable first row using the prompt
with subdued styling and allows a clear-only menu. A committed clear
removes the selected key and closes the menu. Distinguish the clear
row from an absent cursor internally and report a cleared value with
an optional key through an additive event interface. Keep existing
keyed choice outcomes available. Selecting clear again closes the
menu without emitting another value change. Search traverses keyed
options.

The required policy begins with the requested enabled option or the
first enabled option when no key is requested. Reject clearing or
replacing the choices with an empty or fully disabled list. Keep a
valid committed key on replacement. If it disappears or becomes
disabled, select the first enabled option in required mode or clear
the value in clearable mode. The legacy value policy remains the
default. [Pinned compact and blank behavior](release-audit.md#pinned-select-compact-and-empty-value-behavior)

Verify narrow and short viewports, overlapping siblings, nested
scrolling, resize with a pending cursor, modal isolation and both
presentations through six installed APIs and the live profiles.
Include ranked matches, accented text, disabled and missing matches,
timeout boundaries, reopen, and explicit commit in keyboard replays.
Verify compact and bordered layout, clear-only menus, repeat clearing,
required-value errors and keyed updates through the same profiles.

Implementation notes for ABI 1.78:

- The session composes the menu after drawing the active screen and
  before explicit overlays, so it appears in terminal, browser, snapshot
  and SVG frames. The frame records the menu rectangle, which hit
  testing checks before arranged geometry.
- A floating `rows` value is the surface height including borders. A
  bordered surface shorter than three rows drops its border.
- Up or Down opens a closed floating select. Clicking the open control
  closes it without committing.
- Wheel input over the open menu never scrolls the content beneath,
  even when the menu cannot move further.
- Space adds to a non-empty search query and otherwise activates.
- A cleared value emits `select_cleared`. Keyed commits keep the
  existing `chosen` outcome.

## Proposed animated tab track and active-tab reveal

Add an optional indicator row beneath the existing tab labels. An active
tab beyond the horizontal viewport should be revealed by key. The pinned
Textual implementation draws an animated range, reveals active tabs after
selection and resize, and maps clicks on the track to the tab above.
[Textual tabs](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tabs.py)

- Extend the capability-gated `tab_strip` options with an indicator row and
  animation settings. The current single-row strip remains the default.
- Resolve label, divider and indicator ranges once in terminal columns.
  Share the visible ranges across drawing, pointer hits and pointer hints.
  Keep the tab selection keyed when the viewport scrolls or items reorder.
- Use the session clock for the indicator transition and resolve reduced
  motion immediately. Retarget from the current displayed range and clamp
  the track and content reservation on resize.
- Replay keyboard and pointer selection, wide labels, horizontal reveal,
  interrupted transitions, resize, and reduced motion through the six APIs.
  Record PTY and browser behavior against the same candidate.

Maintainer review is pending for the additional row, viewport scrolling,
and animation contract.

Implementation notes:

- The opt-in is `tab_strip.track` with `duration_ms` (default 300, as
  in Textual, capped at 60000) and `easing` (default `ease_in_out`).
  Rust adds `TabTrack` and `Node::with_tab_track` so `TabStrip` struct
  literals keep compiling. A track on a switcher or collapsible pane is
  rejected. Horizontal reveal belongs to the same option: strips without
  a track keep their single clipped row.
- The indicator covers the label inside its one-column padding, like the
  Textual highlight. Track cells use a dim bar and the indicator uses the
  active label color. Cells next to the indicator use the Textual
  half bars. Positions are whole cells.
- Reveal centers the active tab's padded range and clamps the offset to
  the strip, following Textual's `scroll_to_center`. The offset is
  derived from the active key and width at paint and pointer time, so
  the strip scrolls at once. It has no state of its own, so reordering
  or relabeling cannot lose the selection. Only the indicator animates:
  it starts from the displayed range in strip columns, which may be
  off screen after the strip scrolls.
- A resize shows the destination at once, like Textual's `_on_resize`.
  The initial indicator is drawn in place.

## Proposed subcell raster for drawing and charts

The pinned Ratatui Canvas and Chart use the same marker catalog. Dot,
Block, Bar and Custom occupy one cell. HalfBlock occupies two vertical
positions and can encode two independently colored halves. Quadrant,
Sextant, Braille and Octant use occupancy patterns with a single foreground
per cell. [Pinned marker catalog](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-core/src/symbols/marker.rs) · [Pinned canvas probe](catalog-evidence.md#canvas-subcell-occupancy-and-color)

- Add an opt-in marker batch to drawing. A batch has one marker mode and
  combines the subcells painted by ordered points, lines, rectangles,
  circles and projected map data. A batch composites into the existing
  cell frame at its position in the drawing command sequence. A later
  ordinary drawing command or clear uses the existing cell replacement
  rules. Keep the existing literal marker and Braille commands available.
- Let chart datasets use a named marker mode. Project line, scatter and
  bar data in the selected subcell resolution using the visible plot
  dimensions. Preserve the existing axis and legend layout. Render series
  in order, with later occupancy winning within each subcell and existing
  cell-layer ordering between incompatible modes.
- Use sparse visible cell occupancy and clipped integer coordinates.
  For dense pattern modes, combine the occupied positions and take the
  latest painted subcell color in each cell. In HalfBlock, retain the most
  recent color independently for each half and encode both colors when
  both are present. Treat the one-cell Block marker as a filled background
  when used in a marker batch, so a later foreground mark can show on top.
- Add Rust entry points and a scene representation gated on ABI 1.72
  or later for C, C++, Python, Go and Lua. Preserve the existing Rust
  struct literals and foreign document shapes. Document the font dependency for
  Sextant and Octant and let applications select another mode when needed.
- Verify the character maps independently against Unicode, then replay
  all modes through mounted drawing and chart nodes. Include clipping,
  resize, equal and mixed half-block colors, overlapping datasets,
  transparent unoccupied cells, and clearing an occupied cell.

The approved shared raster, batching and cross-language API are
verified in the [subcell release audit](release-audit.md#subcell-raster-and-chart-markers).

## Proposed chart axes, legends and datasets

Add an opt-in chart presentation through a typed Rust constructor and
the shared scene. Preserve existing `Chart`, `ChartRange` and
`ChartSeries` struct literals and document shapes. Reuse Termite's node
decoration and border APIs for the chart's outer frame. The
[pinned chart probe](catalog-evidence.md#chart-axes-legends-and-datasets)
records layout, style precedence and plot geometry.

- Accept independent X and Y axis titles, tick-label lists, alignment
  and styles. Allocate tick space before projection. Place ticks in data
  order from minimum to maximum and preserve their grapheme widths and
  attributed spans. Measure both axes together so a long label cannot
  eliminate the data plot. At small sizes, suppress labels or titles
  before drawing text beyond the chart's clip. An empty tick list
  leaves that axis's gutter and rule absent in the new presentation.
- Place named datasets in a measured overlay legend at any corner or
  edge center. Omit unnamed datasets from the legend and keep them in
  the plot. Distinguish an absent name from an empty name on a dataset.
  Support hiding the legend explicitly and independent width and height
  limits in cells or as fractions of the plot, with a quarter of each
  dimension as the default. Support an uncapped dimension and hide an
  overlay that cannot fit without clipping its entries or covering an
  axis title. Apply the dataset style over each separately styled name.
- Accept finite fractional bounds and samples in the opt-in scene.
  Normalize against each ordered range before projecting and clip in
  plot space before rasterization. Preserve complete legacy integer
  behavior, including grouped bar offsets. Support explicit dataset
  styles and markers on scatter, line, bar and area series. Area fills
  the visible segment towards a configurable Y baseline, defaulting to
  zero, and visits only cells or subcells within the clip. Reuse the
  proposed subcell raster for named marker modes. Preserve per-marker
  compositing and projected color, sharing one plot rectangle across
  datasets even when legend visibility changes.
- Validate input before replacing the current scene. Verify wide styled
  ticks, all supported alignments and endpoints, named and unnamed datasets,
  legend placement and independent suppression, fractional geometry,
  nonzero area baselines, clipped crossings, overlapping colors,
  invalid bounds and old snapshots. Compare cells and styles across all
  six installed consumers, then check PTY and browser output.

Implementation notes:

- The scene selects the presentation with a `presentation` object on the
  existing `chart` node, in place of `chart`. The two are exclusive, and
  `marker_modes` stays with the legacy chart because each presentation
  dataset names its own `marker`. Switching between them at one key keeps
  the mounted chart. Rust exposes `ChartPresentation`, `ChartAxis`,
  `ChartDataset`, `ChartDatasetKind`, `ChartLegend`, `ChartLegendLimit`,
  `ChartLegendPosition`, `ChartAlignment` and `Node::chart_presentation`.
- Tick placement refines Ratatui's. Every tick, including a single one,
  sits at its evenly spaced position. Alignment anchors X labels to the
  tick and Y labels within the gutter. X labels are pulled inside the
  chart, and a label that would touch the previous one is omitted, as is
  a label wider than its space. The gutter is capped at a third of the
  width, like Ratatui. The X tick row needs three rows and the rule two.
- Titles follow the probe and sit inside the plot. The legend is a
  bordered box listing each named dataset's full marker glyph before its
  name. A legend at a top or bottom position steps one row inward to
  clear a title, as Ratatui does, and is hidden if it still covers one.
- Lines are split at midpoints in data space until each piece near the
  plot is within a thousand plot extents, then clipped in plot space.
  This keeps the direction of segments with extreme finite endpoints.
  Bars use the dataset baseline, and presentation bars are not grouped.
  The area fill extends each rasterized line position toward the baseline,
  so only visible segments are filled.
- Without an explicit style, datasets use the legacy chart's palette by
  index. An explicit style replaces it.
