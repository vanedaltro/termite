# Design: third-party widget contract

## One trait, two hosts

`CustomWidget` is a single object-safe trait with two required methods
(`type_name`, `render`) and defaulted ones for everything else. A single
trait keeps the widget usable as `dyn CustomWidget` inside the retained
tree, and defaulted methods are how the contract grows without breaking
crates: a later revision adds a method with a default.

`render` draws into the immediate-mode `Buffer`, the same cell grid that
immediate frames use. The retained painter allocates a buffer of the
node's laid-out size with its top-left cell at (0, 0), calls `render` and
copies the cells through the existing `paint_cell_buffer` path that
`Node::immediate` regions already use. Immediate mode renders into a
temporary buffer covering the target area and merges it into the frame,
so cells drawn outside the area are discarded in both modes. Because
both modes run the same `render` with the same theme and focus, a widget
draws identical cells in both, which the example crates and
`widget_api::testing::assert_modes_match` check.

## State lives in the widget, shared through a handle

Retained nodes are values the application rebuilds on every render, but a
widget's state changes when the session routes an input to it. The node
therefore holds an `Arc<Mutex<dyn CustomWidget + Send>>` that the
application also holds through `WidgetHandle<W>`, typed so it can read the
concrete widget. Access is through `read` and `update` closures only, so
an application cannot keep a lock across a session call and deadlock the
painter. A poisoned lock is recovered rather than propagated: a widget
that panicked once still paints.

Node equality decides whether a resubmitted view repaints. Two custom
nodes are equal when they share the widget allocation and the handle's
revision counter, which `update` and every consumed input bump, so a view
rebuilt after `update` repaints and one rebuilt without changes does not
force extra work.

## Routing reuses the session's existing paths

- Focus: `focusable_in_layout` asks the custom node, so Tab order, modal
  scoping, hidden and covered checks and `focus()` work unchanged.
  `set_focus` notifies the previous and next custom widgets with
  `WidgetInput::Focus` after it records the change.
- Input: `route_custom` runs first in the per-target routing chain, after
  shortcuts and container activation. Keys and pastes need focus;
  pointer reports need the hit test (or capture) to name the node and are
  made relative to its bounds. A left press on a focusable widget focuses
  it, as for focusable containers.
- Outcome: a consumed input invalidates layout (the preferred size may
  change) and the routed outcome becomes `updated`; an ignored input falls
  through to the existing handlers, so Enter, Escape and Ctrl+C keep their
  meaning unless the widget takes them.
- Messages: `EventContext::emit` collects strings that the session queues
  as `custom_message` widget outcomes, read with `poll_widget` like every
  other widget outcome. Strings keep the outcome serializable and stable;
  widgets that need structured data expose it through their handle.

## Styling without new stylesheet properties

The stylesheet's widget parts are a fixed set of properties, which a
third-party widget cannot extend. Instead a part is styled like a child
element with the class `<type_name>--<part>`, the convention Textual uses
for component classes. Resolving a part builds a virtual label node with
that class and the widget's key (so `:focus` and `:hover` follow the
widget), appends it to the painter's selector path and reads only the
declared foreground, background, bold and text attributes
(`Styles::declared_patch`). The widget layers that patch over its own
default, so an unstyled part keeps the widget's look.

Type selectors compare against the component kind name; for custom nodes
they also compare against the widget's type name, and class matching also
consults the node's state classes. The state classes are a snapshot taken
when the node is built and refreshed after every consumed input, so
selector matching never locks the widget.

Type names are restricted to lowercase identifiers so they cannot collide
with selector syntax and remain valid in both the stylesheet and the scene
protocol.

## Scene-protocol custom widgets

Foreign languages cannot run code inside the runtime, so a scene `custom`
node carries the paint as drawing commands (the existing `drawing` steps)
and the runtime queues input instead of handling it. The node shares the
Rust node's layout, focus, routing and selector behaviour; only delivery
differs. Because the application cannot answer synchronously whether it
used a key, a focused scene widget takes every key except Tab and
Shift+Tab (focus movement, never reported) and Escape and Ctrl+C (reported
but left to their usual meaning, so modals close and applications quit).

Python and Go wrap the node in their component layers: a subclass (or a
painter) renders onto a `Canvas` that builds the commands, and the
layer's existing `poll_widget` dispatch hands `custom_event` outcomes to
`on_event`/`HandleEvent`, which returns whether to repaint.

## Template and out-of-tree check

The template is a cargo-generate template, so its sources contain Liquid
placeholders and are not a workspace member. The CI check does what
cargo-generate does for the template's placeholders (without requiring
cargo-generate on the runner), writes the copy to a temporary directory
outside the repository, points `termite-tui` at the checkout and reuses the
repository's lockfile so dependency versions match. It runs the template's
own format, lint and test steps with `CI=true`, so the template must ship
its snapshots; the snapshot text does not depend on the chosen names.

## Alternatives considered

- A separate `termite-widget` crate. It would have to re-export
  `Buffer`, `Rect`, `Theme` and input types from `termite-tui` anyway and
  would version in lockstep, so a module with its own contract version is
  simpler for authors.
- Several small traits (render, measure, events). Splitting them would
  make the retained node hold several trait objects or require a blanket
  combination trait; defaulted methods on one trait give the same
  flexibility.
- Synchronous foreign callbacks for scene widgets. They would need the
  C ABI to call back into each language during painting and routing; the
  queued-event design keeps the ABI request/response only.
