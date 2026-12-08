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

Termite SHALL render terminal sessions using Termite-owned frame, diff and adapter code. No release profile, directly, optionally or transitively, and no workspace lockfile SHALL contain Ratatui or its component crates. A Ratatui compatibility crate MAY exist only outside the workspace, unpublished, with its own lockfile. The replacement SHALL preserve the public Rust and C ABI contracts, the declared backend capabilities, and the existing viewport and restoration behavior.

#### Scenario: Build release profiles without Ratatui

- GIVEN the release workspace, declared targets and Cargo feature profiles
- WHEN the default, optional backend, browser, alloc-only and all-feature dependency graphs and the workspace lockfile are inspected
- THEN no resolved package is Ratatui, a Ratatui component crate or the Ratatui compatibility crate

#### Scenario: Keep the compatibility crate outside

- GIVEN the Ratatui compatibility crate in the repository
- WHEN the dependency verifier inspects the workspace members, the root manifest, the crate's manifest and the crate's lockfile
- THEN the crate SHALL be excluded from the workspace, declare a workspace of its own and `publish = false`, and its own lockfile SHALL resolve Ratatui and Termite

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

### Requirement: Terminal graphics protocol images
A live terminal SHALL show an image's real image over its cell fallback with the Kitty graphics protocol, iTerm2 inline images or Sixel when that protocol is detected from the environment or forced for the session or the node, and SHALL show only cells otherwise. The image SHALL be drawn at its visible cells without moving the cursor or reading terminal replies.

#### Scenario: Forced protocols reach a live terminal
- GIVEN a fullscreen session in a pseudo-terminal with no detected protocol and an image below a label
- WHEN `image_options` forces Kitty and the frame is drawn twice
- THEN the first draw transmits the image once at its first cell with its cell size and the second draw sends no graphics
- AND forcing iTerm2 deletes the Kitty image and sends an inline PNG of the same cell size, and forcing Sixel clears and repaints the screen before sending Sixel data

#### Scenario: Encoders emit exact sequences
- GIVEN a one pixel and a two by two pixel image
- WHEN they are encoded
- THEN the Kitty, iTerm2 and Sixel sequences match the expected bytes, and Kitty data longer than 4096 bytes is split into chunks

### Requirement: Graphics image lifecycle
A protocol image SHALL be shown only while every visible cell still holds what the image painted. When an image moves, resizes, is covered or unmounts, Termite SHALL delete a Kitty image by its id or repaint the cells under an iTerm2 or Sixel image. Suspension and close SHALL delete Kitty images and resuming SHALL draw them again. A Sixel image SHALL never be drawn on the last screen row.

#### Scenario: Covering, resizing and suspension manage the image
- GIVEN a Kitty image is shown
- WHEN a tooltip covers one of its cells, the tooltip is dismissed, the terminal resizes, or the terminal suspends and resumes
- THEN the image is deleted while covered and `widget_state` reports it covered, a new image replaces it afterwards and after the resize, and suspension deletes it before resuming draws it again

### Requirement: Image export and browser image layer
SVG export SHALL embed each unobstructed image that does not force cells as an SVG image with a data URI, fitted and clipped to its visible cells. The browser transport SHALL draw the same images as an image layer above the cells, sending each image's data once, letting input reach the cells, refitting on resize and removing the layer while anything covers the image.

#### Scenario: SVG embeds the image
- GIVEN a mounted image that does not force cells
- WHEN the frame is exported as SVG
- THEN the document contains one image element with the PNG data URI, its fitted rectangle and its alt text as title
- AND a covered image or one forcing cells exports only cells

#### Scenario: Chromium shows and refits the image
- GIVEN the browser transport shows a square image in a twenty by five cell area
- WHEN the page loads, the viewport grows, and a label covers one image cell and is removed
- THEN an image layer shows the decoded picture fitted and centered, refits to the larger area, disappears while covered with the cell fallback visible, and returns afterwards

### Requirement: Windows console hosts
Termite SHALL run live and headless sessions on Windows 10 and 11 (x86_64, MSVC toolchain) through the Crossterm backend in Windows Terminal and the console host, with fullscreen, fixed and inline viewports, raw mode, key input, mouse capture and resize reported by the console.

#### Scenario: Draw, read keys and resize in a pseudoconsole
- GIVEN a live fullscreen, fixed or inline session in a Windows pseudoconsole
- WHEN the console delivers a key and then a resize, and the user presses Escape
- THEN the session SHALL draw the view, report the key once, report the resized dimensions and quit with a successful exit status

#### Scenario: Equivalent replies on Windows
- GIVEN the shared replay fixtures and the Rust, C, C++, Go and Python dashboard consumers built on Windows
- WHEN each consumer replays every fixture
- THEN every consumer SHALL match the fixture expectations and the native Rust replies

### Requirement: Windows console modes
A live session on Windows SHALL require virtual terminal processing and SHALL return an error before changing console modes when the console cannot enable it. Terminal suspension SHALL release and restore console modes for a host operation without job control. Header clocks SHALL show the local UTC offset.

#### Scenario: Restore console modes after a failed startup or a suspension
- GIVEN a live session in a Windows pseudoconsole
- WHEN startup fails after raw mode was enabled, or a host operation panics while the terminal is suspended
- THEN raw mode SHALL be restored and terminal ownership released or resumed as on Unix

#### Scenario: Show the local offset in a header clock
- GIVEN a live session on Windows
- WHEN it samples the host wall time
- THEN the time SHALL carry the local UTC offset reported by the C runtime and no zone abbreviation
