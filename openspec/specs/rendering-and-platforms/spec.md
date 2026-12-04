# rendering-and-platforms Specification

## Purpose
Define Termite frame operations, transports, viewport modes, and the alloc-only rendering profile.

## Requirements

### Requirement: Frame buffers and custom widgets
Termite SHALL expose safe cell, buffer, rectangle and frame operations such as composition, clipping, diffing and cursor placement, plus custom stateless and stateful components. Managed bindings SHALL be able to submit batched custom draw commands.

#### Scenario: Frame buffers and custom widgets conformance
- GIVEN a custom widget draws the same styled cells and cursor through native and foreign APIs
- WHEN both frames are committed
- THEN equivalent cells, cursor and wide-character occupancy are observable

### Requirement: Terminal viewport modes
Sessions SHALL support fullscreen alternate-screen, fixed-rectangle and inline modes, cursor visibility and positioning, explicit clear and redraw, scrollback insertion and capability-aware scrolling regions. Terminal teardown SHALL restore owned modes.

#### Scenario: Terminal viewport modes conformance
- GIVEN an inline session receives a log insertion and a terminal resize
- WHEN the caller redraws and then closes
- THEN inserted text remains in scrollback, the view adapts, and terminal modes are restored

### Requirement: Backend selection
Termite SHALL support the Crossterm backend and opt-in Termina, Termion and Termwiz adapters where compatible, plus an in-memory backend. Backend capabilities SHALL be discoverable and unsupported combinations SHALL return a documented error.

#### Scenario: Backend selection conformance
- GIVEN a requested backend lacks a platform feature used by the application
- WHEN the session opens and renders
- THEN the backend uses the declared fallback or returns a documented unsupported result without corrupting terminal state

### Requirement: Browser transport
Termite SHALL support a browser session through an opt-in transport carrying normalized input and frame updates, with resize and disconnect handling. Transport selection SHALL preserve shared UI semantics.

#### Scenario: Browser transport conformance
- GIVEN a browser client and a headless client submit the same input and viewport sequence
- WHEN frames are replayed and the browser disconnects
- THEN logical frames and actions match and the disconnected session releases its resources

### Requirement: Alloc-only Rust profile
Termite SHALL provide a native Rust alloc-only rendering profile for geometry, style, cells and compatible widgets, with a documented caller-provided output integration. Hosted terminal sessions and foreign runtimes require their supported host environments.

#### Scenario: Alloc-only Rust profile conformance
- GIVEN a supported embedded target has an allocator and lacks std and native terminal I/O
- WHEN a consumer builds and renders using the alloc-only profile
- THEN selected widgets produce a frame without linking a hosted terminal or foreign runtime

### Requirement: Ratatui-free terminal rendering

Termite SHALL render terminal sessions using Termite-owned frame, diff and adapter code. Every release profile SHALL exclude Ratatui and its component crates as direct, optional and transitive dependencies. The workspace lockfile SHALL contain no Ratatui packages. The replacement SHALL preserve the public Rust and C ABI contracts, the declared backend capabilities, and the existing viewport and restoration behavior.

#### Scenario: Build release profiles without Ratatui

- GIVEN the release workspace, declared targets and Cargo feature profiles
- WHEN the default, optional backend, browser, alloc-only and all-feature dependency graphs and the workspace lockfile are inspected
- THEN no resolved package is Ratatui or a Ratatui component crate

#### Scenario: Preserve terminal output and lifecycle

- GIVEN comparable fullscreen, fixed and inline sessions using their supported backends
- WHEN a session draws wide glyphs, replaces them, resizes, moves the cursor and closes
- THEN the visible cells and cursor match the profile's documented behavior
- AND adjacent regions and supported scrollback are preserved
- AND normal close and failed startup restore owned terminal modes

### Requirement: WebAssembly sessions

The Rust runtime SHALL compile for `wasm32-unknown-unknown` without terminal I/O dependencies. Headless sessions SHALL run there with the same layout, styling, input routing, timers and animations as native headless sessions. Opening a live terminal SHALL return the documented unsupported-operation error. Native builds SHALL keep their dependencies and behavior.

#### Scenario: Build the runtime for WebAssembly

- GIVEN the runtime with the `web` feature
- WHEN it is built for `wasm32-unknown-unknown`
- THEN the build succeeds without Crossterm, `libc` or the HTTP host
- AND the resulting module imports nothing from its host page

#### Scenario: Live terminals are unavailable in WebAssembly

- GIVEN a WebAssembly build of the runtime
- WHEN an application opens a live terminal session
- THEN the call returns an unsupported-operation error
- AND headless sessions open and draw normally

### Requirement: In-process browser page

With the `web` feature, the runtime SHALL answer the version 1 browser packets in-process for a headless session, without a socket. Accepted packets SHALL produce the HTTP host's frame responses. Refused packets SHALL report the HTTP host's status and message and leave the session open. A disconnect or unsupported version from a connected client SHALL close the page. The session clock SHALL advance by the caller's time between accepted packets.

#### Scenario: Answer packets without a server

- GIVEN a headless session wrapped in a browser page
- WHEN the client connects, presses a key that activates a button, and refreshes
- THEN each reply is a frame response with the next sequence number
- AND the dispatch callback sees the routed action before the frame is produced
- AND the refresh after an unchanged screen carries no frame

#### Scenario: Refuse invalid packets like the HTTP host

- GIVEN a browser page whose client has not connected
- WHEN it receives input, malformed JSON, an impossible viewport, an oversized packet or a future protocol version
- THEN each packet is refused with status 409, 400, 409, 413 or 400 and the host's message
- AND a valid connect still succeeds afterwards

#### Scenario: Advance the clock with page time

- GIVEN a connected browser page whose session wall time is set
- WHEN accepted packets arrive 2.5 seconds apart in the caller's time
- THEN the session clock and wall time advance by that interval
- AND refused packets do not advance it

### Requirement: Page-provided painter transport

The browser page painter SHALL send packets through a transport the page provides, and otherwise through the HTTP host as before.

#### Scenario: Keep the HTTP host unchanged

- GIVEN the HTTP browser host after the protocol moved to the shared core
- WHEN Chromium runs the existing browser transport verifier
- THEN origin checks, attributed frames, input, clipboard, disconnect and protocol teardown behave as before

#### Scenario: Paint a session that runs in the page

- GIVEN a page that installs its own transport before loading the painter
- WHEN the painter connects and the visitor clicks and types
- THEN its packets go to that transport and the replies are painted
- AND the page keeps focus until the visitor clicks the screen
