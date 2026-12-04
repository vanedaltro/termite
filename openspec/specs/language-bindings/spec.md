# language-bindings Specification

## Purpose
Define the shared ABI and equivalent consumer behavior across Rust, C, C++, Python, Go, and Lua.

## Requirements

### Requirement: Versioned C ABI
Termite SHALL expose a versioned C header and shared library with explicit ownership, a status result for fallible calls, and an ABI version query. The ABI SHALL keep Rust implementation types private.

#### Scenario: Check compatibility
- GIVEN a compiled C client and a loaded Termite library
- WHEN the client queries the ABI version before creating a session
- THEN it SHALL receive the ABI major and minor versions for its compatibility check

#### Scenario: Released handle
- GIVEN a handle to a closed session
- WHEN the client attempts to render using that handle
- THEN the ABI SHALL return a documented error without accessing the released session

#### Scenario: Rust unwind during an exported call
- GIVEN an exported operation that encounters an unwinding Rust panic
- WHEN the call reaches the ABI boundary
- THEN it SHALL return a documented failure status without propagating the unwind
- AND the caller SHALL be able to attempt cleanup on the owner thread

#### Scenario: Wrong session owner
- GIVEN a session created on one thread
- WHEN the client attempts to render using that handle from another thread
- THEN the ABI SHALL return a documented error and leave the session accessible to its owner

#### Scenario: Output buffer is too small
- GIVEN a caller requests a snapshot into an undersized output buffer
- WHEN the ABI evaluates the buffer capacity
- THEN it SHALL report the required capacity without writing a partial snapshot

### Requirement: Equivalent language examples
Termite SHALL expose the foundation workflow through native Rust, C, C++, Python, Go, and Lua. Each language SHALL provide a runnable counter using the shared runtime.

#### Scenario: Counter parity
- GIVEN the example is open in headless mode in each language
- WHEN the same focus, activation, resize, and quit inputs are supplied
- THEN each example SHALL produce the same semantic action sequence and equivalent styled cells at each fixture checkpoint

### Requirement: Windows library and wheel
Termite SHALL build the C ABI on Windows as `termite_ffi.dll` with the `termite_ffi.dll.lib` import library, and SHALL release them with the C and C++ headers as an `x86_64-pc-windows-msvc` zip archive with a SHA-256 checksum. The Python binding SHALL load `termite_ffi.dll` from its package directory or from `TERMITE_LIBRARY`, and the release SHALL include a `win_amd64` wheel that bundles the DLL.

#### Scenario: Build C and C++ clients with MSVC
- GIVEN the packaged headers and import library
- WHEN the C and C++ counter, quick start and dashboard examples are compiled with MSVC at warning level 4 with warnings as errors
- THEN they SHALL build and, with the DLL beside them, run headless with the expected actions

#### Scenario: Install the Windows wheel
- GIVEN the `win_amd64` wheel and a fresh virtual environment for Python 3.9 or 3.13 on Windows
- WHEN the wheel is installed and run without `TERMITE_LIBRARY`
- THEN it SHALL load its bundled `termite_ffi.dll` and run the headless counter with the expected actions
