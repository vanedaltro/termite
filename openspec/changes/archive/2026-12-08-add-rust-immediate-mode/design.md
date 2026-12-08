# Design: Rust immediate mode

## A frame is a buffer node in a session

`ImmediateTerminal` wraps a `Session`. Each `draw` resets a `Buffer` to the
session's size, runs the closure, submits the buffer as the session's only
node (`Node::cell_buffer` with a fixed key) and calls `Session::draw`.
Everything after that is the retained runtime's existing code: the painter
copies the cells through the color policy, the live terminal diffs the
frame against the previous one and writes only changed cells, and
snapshots, SVG export, the browser transport and the inspector see an
ordinary frame. Immediate mode needs no new output path, no ABI change and
no protocol change.

The size is refreshed from a live terminal before the closure runs (the
panel for inline and fixed viewports, the screen for fullscreen), so a
frame drawn after a resize but before the resize event is read already has
the new size.

`ImmediateRenderer` holds the buffer, the retained renderer and the frame
count without owning a session, so a transport that owns the session (a
`BrowserPage` in WebAssembly, a browser host) can present immediate frames
from its dispatch callback. `ImmediateTerminal` is a session plus a
renderer.

## The buffer is Termite's cell grid

`Buffer` wraps `termite_render::CellBuffer` with an area in absolute
coordinates (`Rect` has signed `x` and `y`, so areas can start off screen
and are clipped). Writes go through `CellBuffer::put_glyph`, which accepts
one grapheme with its display width and replaces every glyph it overlaps,
so the buffer never holds half a wide glyph. Style changes go through
`restyle`, which updates a glyph and its continuation cells together.
Styles are `CellStyle` patches (optional colors, bold and attribute
overrides) applied over the current cell.

## Layout rules

The solver is integer arithmetic in a fixed order instead of a general
constraint solver, so results are exact and easy to state: margins and
spacing first; then fixed sizes and minimums; overflow shrinks lengths,
percentages and ratios before minimums, proportionally; free space goes to
fills by weight, else minimums, else maximums up to their limits; leftovers
are placed by the flex mode. Shares use the largest-remainder method with
ties to the earlier segment, so they always sum exactly. Results may differ
from Ratatui's solver by a cell in rounding cases, which the porting guide
states.

## Widgets share the retained drawing code

Termite's data widgets already render to attributed rich text through pure
`display(width, height)` functions, and the retained painter paints that
text over the theme's base style. Their immediate implementations call the
same functions and paint into the buffer the same way, so the same state
draws the same cells in both modes. `Block` draws borders and titles the
way the stylesheet's `border` and border titles do (the title one column
in, padded by a space).

## Retained nodes in a frame, frames in a retained view

`Frame::render_node` lays out and paints a node with a private headless
session at the size of the target rectangle, using the terminal's theme and
stylesheet, and copies the cells with their attributes into the buffer.
Sessions are cached per size (eight at most), so a node submitted with
stable keys keeps its mounted state across frames. Copying cells keeps
paint order: drawing after the node paints over it. Graphics-protocol
images have no cell representation, so they use their cell fallback here;
that is the documented limitation.

`Node::immediate` adds a `Kind::Immediate` view kind holding an
`Arc<dyn Fn(&mut Frame) + Send + Sync>` and a natural size. The painter runs
the callback on a buffer the size of the laid-out bounds and paints it with
the same code as `Kind::Buffer`. Equality is pointer equality of the
callback, so a view rebuilt with a new closure repaints. The node mounts as
a `buffer` component, so routing, queries and the inspector need no new
kind.

## Events

`next_event` reads posted messages first, then routed input with the
timeout (`poll_interaction`, which a waker interrupts), then runtime
results. Resize reports become `Resized`; other input passes through as
`InteractionInput`. `next_event_async` maps the executor-agnostic
`Session::next_event`. Immediate apps get the waker, posting, Tokio and the
readiness handle without new event code.

## Proof of equivalence

`immediate_demo` builds one dashboard twice: with immediate widgets and
layouts, and as a retained node tree with a stylesheet. The test compares
the attributed snapshot bytes of both for every tab at three sizes and with
a scrolled list. That exercises the layout solver against retained layout
(fixed heights, `1fr`, `35%`), `Block` against stylesheet borders, the
shared data widgets and `render_node` (the process table).

## The Ratatui adapter stays outside

`crates/termite-ratatui-compat` declares its own `[workspace]` and is in
the root workspace's `exclude`, so it has its own `Cargo.lock`. The root
lockfile, workspace manifests and every release profile stay Ratatui-free.
The dependency verifier also asserts the exclusion, `publish = false`, the
separate workspace, and that the adapter's own lockfile does resolve
Ratatui, so the check cannot pass vacuously. The adapter depends on
`ratatui-core` (backend and widget traits) and, for tests, on
`ratatui-widgets`. `cargo deny` checks it in its own CI job with the
repository's `deny.toml`.

## Alternatives considered

- **A second output path writing the buffer straight to the terminal.**
  Rejected: it would duplicate diffing, color policy, capability
  fallbacks, inline viewports, the browser transport and snapshots.
- **Retained nodes as overlay layers above the immediate buffer.** Keeps
  graphics-protocol images but breaks paint order and hides the node's
  cells from the frame's buffer.
- **The adapter as a workspace member behind a feature.** Rejected: the
  workspace lockfile would list Ratatui, which the existing requirement
  forbids.
