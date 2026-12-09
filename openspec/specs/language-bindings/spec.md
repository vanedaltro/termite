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

### Requirement: Event-loop ABI
The C ABI SHALL add, without changing earlier calls, an owner-thread call that enables wakeups and returns a waker id, any-thread calls that wake a session and post a tagged message through that id, owner-thread calls for the readiness handle and the next deadline in milliseconds, a feature query and a queue-full status. A waker id SHALL report an invalid handle after its session closes.

#### Scenario: A C thread wakes a blocking poll
- GIVEN a C program with a headless session, its waker id and a second thread (POSIX or Win32)
- WHEN the second thread wakes the session during a 30-second `termite_poll` and then posts 200 messages
- THEN the poll SHALL return idle early and `poll_posted` SHALL return the messages in order

#### Scenario: Reject invalid posts
- GIVEN a valid waker id
- WHEN a post passes a null payload with a nonzero length or invalid UTF-8
- THEN the call SHALL fail with an invalid-argument or invalid-UTF-8 status and queue nothing

### Requirement: Event-loop protocol and bindings
The scene protocol SHALL add `post`, `poll_posted`, `wake` and `next_deadline` operations whose replies match across the six language APIs, and the C++, Python, Go and Lua bindings SHALL wrap the event-loop calls.

#### Scenario: A Python thread wakes a blocking poll
- GIVEN a Python session whose waker was obtained on the owner thread
- WHEN a `threading.Thread` wakes it during a 30-second `poll`, or several threads post messages
- THEN the poll SHALL return idle early and every message SHALL be read once in each thread's order

#### Scenario: Shared event-loop replay
- GIVEN the `event-loop` fixture with posts, a wake, timers, input and a transition
- WHEN it is replayed through the Rust, C, C++, Python, Go and Lua consumers
- THEN every reply SHALL match, and a wake or pending post SHALL end a 20-second poll immediately

### Requirement: Text handling in the protocol and ABI
Under a new ABI minor version, the document and workspace protocols SHALL add a text width setting and state reply, the `direction` style property, a `bidi` session setting, an editor `caret_movement` option, the `text` and `compose` inputs, editor state with grapheme, column and preedit positions beside the byte offsets, and an optional caret in browser and WebAssembly frames, each discoverable by feature name.

#### Scenario: Feature discovery
- GIVEN a library with this change
- WHEN a client requests `feature_capabilities`
- THEN the reply SHALL include `text_width_profiles`, `text_width_probe`, `bidi_text`, `text_input` and `input_composition`

### Requirement: Additive text handling ABI
The text handling additions SHALL be additive: existing requests and replies, the binary snapshot layout and ABI 1.0 clients SHALL keep working, and no capability bit SHALL be required.

#### Scenario: Old clients unaffected
- GIVEN every existing replay fixture
- WHEN it replays against the new library
- THEN every reply SHALL be unchanged

### Requirement: Corpus in every language
The C, C++, Python, Go and Lua consumers SHALL replay a fixture that paints every corpus line in a label and a field and SHALL receive the same cells, widths and editor state as Rust.

#### Scenario: Six-language corpus replay
- GIVEN the corpus replay fixture
- WHEN the consumer suite replays it in all six languages
- THEN every language SHALL report identical replies

### Requirement: Accessibility in every language API
The accessibility node overrides, the `announce`, `accessibility_tree`, `accessibility_text`, `accessibility_events`, `theme_contrast` and `contrast_audit` operations, the `accessibility` open option and the reduced-motion getter SHALL be reachable from Rust, C, C++, Python, Go and Lua through the scene protocol without a new exported C function. Each delivered package that adds protocol SHALL bump the ABI minor version, and ABI 1.0 clients SHALL keep working.

#### Scenario: Six languages see the same tree
- GIVEN the accessibility replay fixture
- WHEN it is replayed through Rust, C, C++, Python, Go and Lua
- THEN every reply SHALL match the expected replies

### Requirement: Accessibility in the application layers
The Python application layer SHALL offer accessible name, description, role, live and hidden options on widgets, `App.announce`, a reduced-motion property and a screen-reader option on `run`. The Go application layer SHALL offer matching widget options, `App.Announce`, a reduced-motion accessor and a screen-reader option.

#### Scenario: App layers name a widget
- GIVEN a Python app and a Go app that each label an icon-only button "Refresh" through the accessible-name option
- WHEN their accessibility trees are read in a test pilot
- THEN each SHALL contain a `button` named "Refresh"
