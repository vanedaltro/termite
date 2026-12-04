# Design for resizable split panes

## Context

Layout in Termite is a pure function of the retained node tree, the stylesheet and the viewport: the painter walks `&Node` and records geometry that input routing reads back. Interactive containers such as `panes` keep their state in the node and retain it on keyed resubmission, and pointer interactions that outlive one event, such as scrollbar thumb drags, keep per-screen state in `Routing`. A split container follows both patterns.

## Goals and non-goals

- Goals: two or more panes along one axis, nesting, pointer and keyboard resizing, limits, collapse, proportional resizing, persistence hooks, and identical behavior in all six APIs.
- Non-goals: dividers wider than one cell, cascading a drag across more than the two neighbouring panes, animated collapse, and splits sized by stylesheet `width` or `height` on their panes. Applications that need those can set sizes with `set_split_sizes`.

## Decisions

### A new container kind with its state in the node

`Kind::Split(Box<Split>)` holds the orientation, the panes with their sizing and the runtime state: the user's sizes with the space they were resolved for (`basis`), the collapsed flags, the sizes to restore on expansion, and the active divider. Retaining these on keyed resubmission when the orientation and pane keys match keeps the user's layout across application updates without a separate store, the same way `panes` keeps its selection. A change of pane keys starts from the declared lengths again.

### Layout is pure, so every pass agrees

`Split::sizes(extent)` derives the pane sizes from the node alone: without user sizes it resolves the declared lengths, sharing the remainder between unsized panes; with user sizes it scales them from `basis` to the current space with a largest-remainder rounding that preserves the total. A fitting pass then clamps to each pane's limits, grows panes below their maximum first to last, shrinks panes above their minimum last to first, and finally takes overflow from the last panes when every minimum cannot fit. Because the state is scaled from the stored basis rather than rewritten on every resize, a shrink and a grow back return the exact user sizes. Painting, intrinsic measurement, `desired_rows`, hit testing and `widget_state` all call the same function on the split's content box.

### Dividers belong to the split

Divider cells are the gaps between pane rectangles, so the frame's hit test already returns the split there and its children everywhere else; overlays and popovers above a divider win as they do for any component. Dividers paint in the leaf pass of the split (`paint_leaf_content`), so paint-only repaints, which replay leaf painting over recorded geometry, redraw them with the current hover and focus state.

### Pointer capture through routing

`Routing::split` records the hovered divider and an active drag: the owner component, the divider, the pointer origin, the sizes and collapsed flags at the press and the basis. The drag is part of `capture_owner`, so pointer moves anywhere route to the split, scrollbar and click handling stand aside, component capture notifications report it, and screen changes, terminal focus loss, unmount, application capture and covered or hidden owners release it through the existing paths. Each move recomputes the two neighbouring sizes from the press state, so the result does not drift. The release reports one `split_resized` event when the drag changed anything. A completed click chain with a count of two on the same divider toggles collapse. The paint state reads the routing record, so a suspended screen never shows a stale hover.

### Keyboard focus is opt-out

A split with at least one divider joins the focus order unless `keyboard` is false, matching other interactive containers; it is not maximizable by default because it is layout. Arrows along the axis move the active divider by `step`, Home and End move it to its limit, cross-axis arrows select a divider, and Enter or Space toggles collapse. Modified keys are left to bindings and the application.

### Collapse gives cells to a neighbour

Collapsing records the pane's size and hands its cells to the next expanded pane, or the previous one; expanding takes the recorded size back, falling back to the declared size or the minimum. Collapsed panes are skipped by `visit_displayed_children`, so they leave the focus traversal and visibility like inactive tabs while staying mounted. Dragging a collapsed neighbour open past its minimum expands it.

## Risks and trade-offs

- Initial focus can land on a split that precedes other focusable components. Applications that prefer another first stop call `focus` or set `keyboard: false`.
- Fractions are `f32` in the API and resolved with rounding to whole cells, so a fraction may differ by one cell from a host's own rounding; the fitting pass keeps totals exact.
- Hover state is revalidated after each paint; a frame painted just after a resize can show a hover that the next frame drops.

## Verification

- Native tests cover layout, nesting, drags with capture, limits, keyboard, collapse, resizing, retention, rejections, scroll regions, overlays, maximize and parts.
- The `split-panes` fixture replays the protocol through every binding.
- A live Crossterm PTY sends SGR press, motion and release reports, and Chromium drags, hovers and double-clicks a divider through the browser transport.
