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
