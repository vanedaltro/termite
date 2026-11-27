## 1. Review

- [x] Review the proposal, state contracts, ABI strategy, and [gallery checkpoints](gallery-conformance.md) with the maintainer.

## 2. Implement content and editing

- [x] Implement styled text, wrapping, markup, hyperlinks, and Markdown navigation. The gallery verifies grapheme boundaries, escaped markup, heading jumps, and semantic link activation.
- [x] Implement logs and structured values, forms, validation, and multiline editing. The gallery exercises field submission, editor state and highlighting, and log retention.

## 3. Implement widgets and motion

- [x] Implement choice controls, lists, trees, tables, tabs, and structural widgets. Keyed state and focus recovery are exercised through navigation and tree and table fixtures.
- [x] Implement indicators, charts, canvas primitives, calendar navigation, and decorative cell art. Native tests cover progress updates, chart clipping, layered drawing, and leap-day placement.
- [x] Implement timed and speed-based transitions, easing, reduced motion, interruption, and cancellation. Controlled clock tests verify rendered cells, color, and geometry.

## 4. Verify and deliver

- [x] Build the live gallery and share its operations through the additive ABI and all six APIs. ABI 1.3 advertises the content document capability.
- [x] Run staged gallery replays and live PTY checks on Linux and macOS. Rerun the earlier milestone regressions.
- [x] Validate OpenSpec, verify the delivered revision on remote main, and archive the completed change.

The 191-step gallery replay matched independent event, widget state, and styled-cell expectations through Rust, C, C++, Python, Go, and Lua. Ubuntu 24.04 and macOS 15 also passed live gallery paste, submission, visualization navigation, OSC 8 output, and terminal mode restoration, as well as the counter, dashboard, and workspace regressions. The tested [implementation revision](https://github.com/vanedaltro/termite/commit/309edfacb0428d895b123dd6c31177e7a5732050) was verified on remote main. [Consumer CI](https://github.com/vanedaltro/termite/actions/runs/46080975623)
