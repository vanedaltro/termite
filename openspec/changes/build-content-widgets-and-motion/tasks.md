## 1. Review

- [x] Review the proposal, state contracts, ABI strategy, and [gallery checkpoints](gallery-conformance.md) with the maintainer.

## 2. Implement content and editing

- [ ] Implement styled text, wrapping, markup, hyperlinks, and Markdown navigation. Native tests cover styled cells, trusted and escaped markup, Markdown headings, and semantic link activation. Full viewer navigation and gallery coverage remain open.
- [ ] Implement logs and structured values, forms, validation, and multiline editing. Mounted fields, editors, logs, and structured values use the shared document protocol. Syntax styling and live gallery coverage remain open.

## 3. Implement widgets and motion

- [ ] Implement choice controls, lists, trees, tables, tabs, and structural widgets. Choices, lists, provider-backed trees, and keyed tables emit typed events and retain keyed state. Tabs and structural widgets remain open.
- [x] Implement indicators, charts, canvas primitives, calendar navigation, and decorative cell art. Native tests cover progress updates, chart clipping, layered drawing, and leap-day placement.
- [ ] Implement timed and speed-based transitions, easing, reduced motion, interruption, and cancellation. The timeline uses the existing clock through the native and document APIs. Gallery rendering remains open.

## 4. Verify and deliver

- [ ] Build the live gallery and share its operations through the additive ABI and all six APIs. The staged content fixture covers links, fields, choices, logs, motion, directories, tables, and visual widgets.
- [ ] Run staged gallery replays and live PTY checks on Linux and macOS. Rerun the earlier milestone regressions.
- [ ] Validate OpenSpec, verify the delivered revision on remote main, and archive the completed change.
