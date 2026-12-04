## 1. Runtime

- [x] 1.1 Require virtual terminal processing for a live session on Windows and keep every Unix path unchanged. [Terminal](../../../../crates/termite/src/terminal.rs)
- [x] 1.2 Drop the key releases the Windows console reports unless the session enabled key phases, so a key acts once. [Terminal](../../../../crates/termite/src/terminal.rs)
- [x] 1.3 Read the local UTC offset for header clocks with `localtime_s`, with a civil-date day count tested on every platform. [Wall clock](../../../../crates/termite/src/wall_clock.rs)
- [x] 1.4 Lint the Windows build with `-D warnings`, where Crossterm is the only scrolling device. [Backend output](../../../../crates/termite/src/backend_output.rs)

## 2. C ABI and examples

- [x] 2.1 Build and run the C and C++ counter, quick start and dashboard examples with MSVC at `/W4 /WX`. [Build script](../../../../tests/build-msvc-examples.cmd)
- [x] 2.2 Read dashboard input with `fgets` so the C example builds without POSIX `getline`. [C dashboard](../../../../examples/c/dashboard.c)
- [x] 2.3 Build the Go examples with cgo and MinGW-w64 against the DLL and run them headless and in a pseudoconsole. [Workflow](../../../../.github/workflows/foundation.yml)

## 3. Python

- [x] 3.1 Load `termite_ffi.dll` from the package or `TERMITE_LIBRARY`, and bundle it in the wheel. [Loader](../../../../bindings/python/termite_tui/__init__.py) · [Wheel build](../../../../bindings/python/build-wheel.sh)
- [x] 3.2 Smoke-test the `win_amd64` wheel in fresh Python 3.9 and 3.13 environments. [Wheel check](../../../../tests/verify_python_wheel.sh)

## 4. Verification and release

- [x] 4.1 Add `--consumer` to fixture replay and replay every fixture through Rust, C, C++, Go and Python on Windows. [Replay](../../../../tests/replay_fixtures.py)
- [x] 4.2 Drive fullscreen, fixed and inline sessions, the counters and the terminal probes in a pseudoconsole. [Console verifier](../../../../tests/verify_windows_console.py)
- [x] 4.3 Add the `windows` CI job: tests with the syntax grammars, all-feature check, clippy, MSVC examples, replay, pseudoconsole and wheel. [Workflow](../../../../.github/workflows/foundation.yml)
- [x] 4.4 Release an `x86_64-pc-windows-msvc` zip, tested by building the examples from its files, and a `win_amd64` wheel, in the GitHub release and PyPI upload. [Release workflow](../../../../.github/workflows/release.yml)
- [x] 4.5 Check text out with LF line endings on every platform and batch files with CRLF. [Attributes](../../../../.gitattributes)

## 5. Documentation

- [x] 5.1 Update the support matrix, installation guide, README, website and changelog, and archive this change. [Support matrix](../../../../docs/support-matrix.md) · [Install](../../../../docs/install.md)
