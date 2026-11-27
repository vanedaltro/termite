## 1. Review

- [x] Review the scope, dispatch rules, ABI strategy, and [shared fixture](workspace-conformance.md) with the maintainer.

## 2. Implement

- [x] Implement normalized events, terminal reporting and teardown, capability fallback, input targeting, and capture.
- [x] Implement focus, traversal, shortcut precedence, and key hints.
- [x] Implement screen stack and overlay lifecycles, modal result delivery, and focus restoration.
- [x] Implement command providers, search, cancellation, palette, and help.
- [x] Deliver a live Rust workspace and additive operations usable through the foreign bindings.

## 3. Verify and deliver

- [ ] Run the interaction fixture through all six APIs and verify live PTY behavior on Linux and macOS.
- [ ] Run the existing counter and dashboard regression gates and strict OpenSpec validation.
- [ ] Deliver and verify on the remote, then archive the OpenSpec change.
