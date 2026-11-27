# Runtime, layout, and styles design

## Context

The dashboard uses a docked header and footer, a grid of panels, a scrollable activity panel, a layered status badge, a theme switch, and a custom-drawn meter. Its activity panel receives timer ticks and worker results.

## Decisions proposed for review

- Validate each submitted tree before reconciliation. Preserve compatible nodes by key and type. Emit removals child-first and mounts parent-first. Tie worker and timer ownership to the lifetime of a particular mounted node, so reusing a key cannot revive a stale completion.
- Keep all UI mutations on the session owner. Use an injectable monotonic clock and a worker completion queue. Poll takes a bounded batch in queue order. Fixtures inject worker completions and clock advances in a prescribed order so they can exercise races without wall-clock sleeps. Replace an exclusive job by cancelling its owner/group token and dropping any late result for that token.
- Measure and arrange in integer cells. Reserve docked regions first in declaration order. Allocate grid tracks and gutters within the remainder, assigning any fractional rounding remainder by track order. Intersect the clips for each nested scroll region. Use layer and paint order for both rendering and targeting.
- Resolve theme defaults, stylesheet rules, and inline properties before measurement and paint. Apply importance, specificity, and source order consistently. Validate a replacement stylesheet before activating it. Use the same token resolution and color fallbacks in all language APIs.
- Submit custom drawing as clipped, ordered batches of Termite-owned cell operations. Keep foreign callbacks outside the paint loop. Extend the C ABI with additive capability discovery and use the same dashboard test inputs through all wrappers.

## Foundation for implementation

- Use CSS-style blocks and declarations. Resolve important rules before normal declarations, then compare specificity and source order. Inline declarations take the highest specificity among declarations of the same importance.
- Cap concurrently running native workers at 32 per session. Cancellation is cooperative and occupies a worker slot until the task returns. Expose one ready runtime event per poll. Repeating timers coalesce missed intervals and schedule the next tick from the time of dispatch.
- Put timed visual transitions and the full decorative catalog in the later widget and motion milestone. Keep controlled time in this slice for reactive updates and timers.
