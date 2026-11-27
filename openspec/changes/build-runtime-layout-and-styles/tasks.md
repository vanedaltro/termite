## 1. Review and prerequisites

- [x] 1.1 Proposal, design, and tasks approved. Record the cascade and scheduler behavior in the design.
- [ ] 1.2 Verify completion of the foundation and select the dashboard fixture and target matrix.

## 2. Runtime and geometry

- [ ] 2.1 Implement keyed reconciliation, lifecycle events, queries, and reactive invalidation. Native keyed reconciliation and ordered lifecycle tests pass.
- [ ] 2.2 Implement injectable time, timers, worker completion, cancellation, and owner-thread dispatch. Native scheduler and stale completion coverage are in place.
- [ ] 2.3 Implement cell geometry, grids and docking, layer ordering, hit testing, and scrolling. Native layout and clipping replay covers resizing a docked dashboard.

## 3. Styling and rendering

- [ ] 3.1 Implement selector parsing and precedence, theme tokens, diagnostics, and terminal color fallbacks. Native focus, token replacement, and indexed-color coverage are in place.
- [ ] 3.2 Implement batched custom drawing and clipping against the shared frame interface. The native dashboard exercises clipped text commands.

## 4. Integration and verification

- [ ] 4.1 Build the resizable themed dashboard and extend the C ABI and wrappers for the milestone. The native preview runs in live and headless modes.
- [ ] 4.2 Verify ownership, erroneous inputs, stale completions, rounding, clipping, cascade, and replay with controlled time.
- [ ] 4.3 Build clean consumers and run the same dashboard fixture through all six APIs. Record results against the parity inventory and run strict OpenSpec validation.
