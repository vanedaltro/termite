## 1. Review

- [x] Review the scope, dispatch rules, ABI strategy, and [shared fixture](workspace-conformance.md) with the maintainer.

## 2. Implement

- [x] Implement normalized events, terminal reporting and teardown, capability fallback, input targeting, and capture.
- [x] Implement focus, traversal, shortcut precedence, and key hints.
- [x] Implement screen stack and overlay lifecycles, modal result delivery, and focus restoration.
- [x] Implement command providers, search, cancellation, palette, and help.
- [x] Deliver a live Rust workspace and additive operations usable through the foreign bindings.

## 3. Verify and deliver

- [x] Run the interaction fixture through all six APIs and verify live PTY behavior on Linux and macOS.
- [x] Run the existing counter and dashboard regression gates and strict OpenSpec validation.
- [x] Deliver and verify on the remote, then archive the OpenSpec change.

The 95-step workspace replay matched independent expectations and complete replies across Rust, C, C++, Python, Go, and Lua. Linux x86-64 and macOS arm64 passed the live enhanced and fallback input checks, mode restoration, and the counter and dashboard regression suites. [Consumer CI](https://github.com/vanedaltro/termite/actions/runs/46060410540)
