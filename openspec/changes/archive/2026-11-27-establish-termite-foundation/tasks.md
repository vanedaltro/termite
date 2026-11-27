## 1. Confirm the public foundation

- [x] 1.1 Review the proposal, design, and specs with the maintainer. Foundation approved to develop for Linux and macOS with staged consumer builds. Confirm the project license before distribution.
- [x] 1.2 Create the Rust workspace and document public crate boundaries and dependency licenses.

## 2. Build the native Rust slice

- [x] 2.1 Implement headless and live sessions, normalized input, terminal setup and restoration, and a deterministic frame snapshot.
- [x] 2.2 Implement typed nodes, row and column layout, theme styles, focus traversal, action delivery, and atomic tree replacement.
- [x] 2.3 Build the interactive Rust counter and cover resize, idle polling, Unicode clipping, focus recovery, and session teardown.

## 3. Prove the C ABI

- [x] 3.1 Implement the versioned header and shared library, checked handles, input copies, output buffers, status codes, and unwind containment.
- [x] 3.2 Build the C counter and compile and run it against the installed native artifact. Test version discovery, repeated close, invalid handles, wrong-thread calls, undersized buffers, invalid UTF-8, and panic recovery.

## 4. Add language wrappers

- [x] 4.1 Ship the C++ move-only wrapper and counter example.
- [x] 4.2 Ship the Python facade, native library loader, context manager, and counter example.
- [x] 4.3 Ship the Go package with an owner-thread lifecycle and counter example.
- [x] 4.4 Ship the Lua module, explicit close, and counter example.

## 5. Verify the integrated slice

- [x] 5.1 Run the [shared counter fixture](counter-conformance.md) through all six language APIs and compare action streams and cell snapshots.
- [x] 5.2 Exercise live terminal setup, input, rendering, and restoration in pseudoterminals on the agreed target platforms. Test application shutdown on interrupt.
- [x] 5.3 Build and run each example from clean consumer environments. Record measured frame timing, packaging instructions, and supported targets.
- [x] 5.4 Run strict OpenSpec validation and the Rust, C ABI, and wrapper checks before archiving.

The staged counter, C ABI, and pseudoterminal checks passed on arm64 macOS and x86-64 Linux in [CI](https://github.com/vanedaltro/termite/actions/runs/46039020185). The examples built or loaded from a temporary consumer directory on both hosts.

Final staged verification used Rust 1.88 on x86-64 Linux and arm64 macOS. Counter input-to-frame smoke samples ranged from 0.16 to 0.63 ms on Linux and 0.31 to 1.08 ms on macOS. The reference C example's headless checkpoint workflow makes 41 ABI calls, including version, open, input, draw, snapshot queries and copies, and close. These samples characterize the fixture. [Consumer CI](https://github.com/vanedaltro/termite/actions/runs/46055443385)
