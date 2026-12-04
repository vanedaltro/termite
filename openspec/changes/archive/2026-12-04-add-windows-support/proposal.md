# Add Windows support

## Why

Termite builds and runs only on Linux and macOS, and the support matrix lists
Windows terminal drivers as outside the declared hosts. Most of the runtime is
already portable: Crossterm drives the Windows console, the headless session
needs no terminal, and the Unix-only code (the SIGWINCH handler patch for Go
hosts, the optional Termina, Termion and Termwiz adapters and `localtime_r`)
is already behind `cfg(unix)`. What is missing is a Windows header clock,
Windows names for the C library, a Windows wheel, release packaging, and,
above all, evidence: the maintainer develops on macOS, so every Windows
behaviour must be proven on hosted Windows runners.

## What Changes

- Support Windows 10 and 11 on x86_64 with the MSVC toolchain: live sessions on
  Windows Terminal and the console host through Crossterm (fullscreen, fixed
  and inline viewports, raw mode, keys, mouse capture and resize events from
  the console instead of SIGWINCH), and headless sessions.
- Require virtual terminal processing for a live session on Windows and return
  an I/O error when the console cannot enable it.
- Read the local UTC offset for header clocks with the C runtime's
  `localtime_s`; Windows clocks show the offset without a zone abbreviation.
- Document that terminal suspension on Windows releases and restores console
  modes for a host operation, with no job control equivalent to SIGTSTP.
- Ship the C ABI as `termite_ffi.dll` with its `termite_ffi.dll.lib` import
  library; the Python loader, wheel build and smoke test find the DLL, and the
  release adds an `x86_64-pc-windows-msvc` zip and a `win_amd64` wheel.
- Add a `windows` CI job on Windows Server 2025 that tests the workspace
  (including the Tree-sitter grammars compiled with MSVC), lints for Windows,
  builds and runs the C and C++ examples with MSVC and the Go examples with
  cgo and MinGW-w64, replays the shared fixtures through Rust, C, C++, Go and
  Python, drives live terminals in a pseudoconsole, and builds and installs
  the wheel.
- Check text out with LF line endings on every platform.
- Update the support matrix, installation guide, README, website and changelog.

No C ABI, protocol, reply, fixture or frame changes, and no change on Linux or
macOS.

## Capabilities

### Modified Capabilities

- **rendering-and-platforms** Add Windows console hosts.
- **language-bindings** Add the Windows library, import library and wheel.

## Impact

- `crates/termite`: `libc` becomes a Windows dependency too (for
  `localtime_s`); a Windows check for virtual terminal processing.
- Python packaging: `termite_ffi.dll` in the loader, `setup.py`,
  `pyproject.toml` and `build-wheel.sh` (run from Git Bash on Windows).
- `examples/c/dashboard.c` reads lines with `fgets` instead of POSIX `getline`
  so MSVC builds it.
- CI and release workflows, `.gitattributes`, new
  `tests/build-msvc-examples.cmd` and `tests/verify_windows_console.py`.
