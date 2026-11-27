## 1. Review

- [x] Review the proposal, state contracts, ABI strategy, and [gallery checkpoints](gallery-conformance.md) with the maintainer.

## 2. Implement content and editing

- [ ] Implement styled text, wrapping, markup, hyperlinks, and Markdown navigation. Styled-cell layout, structured spans, Markdown headings, and visible link targets now have native tests.
- [ ] Implement logs and structured values, forms, validation, and multiline editing. The text buffer, field validation and suggestions, and bounded logs now have native tests. Widget mounting and syntax styling remain open.

## 3. Implement widgets and motion

- [ ] Implement choice controls, lists, trees, tables, tabs, and structural widgets.
- [ ] Implement indicators, charts, canvas primitives, calendar navigation, and decorative cell art.
- [ ] Implement timed and speed-based transitions, easing, reduced motion, interruption, and cancellation. The session timeline uses the existing clock and has deterministic tests. Gallery rendering and wire operations remain open.

## 4. Verify and deliver

- [ ] Build the live gallery and share its operations through the additive ABI and all six APIs.
- [ ] Run staged gallery replays and live PTY checks on Linux and macOS. Rerun the earlier milestone regressions.
- [ ] Validate OpenSpec, verify the delivered revision on remote main, and archive the completed change.
