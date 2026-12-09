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

### Requirement: Browser text input and composition
The browser and WebAssembly transports SHALL attach a hidden text input at the caret cell reported by each frame, SHALL send `compose` inputs for composition start, update and end, SHALL send `text` inputs for committed text from `beforeinput` and for keys whose value has more than one scalar, and SHALL NOT forward key events that belong to a composition or a dead key.

#### Scenario: Composition in Chromium
- GIVEN the browser transport with a focused field
- WHEN synthetic composition start, update and end events with `にほん` and then `日本` are dispatched
- THEN the session SHALL receive matching `compose` inputs and the field value SHALL become `日本` only after the end event

#### Scenario: Emoji picker text
- GIVEN the browser transport with a focused field
- WHEN a `beforeinput` event inserts `👍🏽` without key events
- THEN the field value SHALL end with `👍🏽`

### Requirement: Alloc-only text module
The shared text module (segmentation, width profiles, bidi reordering) SHALL be available in the alloc-only rendering crate without the standard library, and SHALL add only dependencies that build without the standard library under the existing license policy.

#### Scenario: Embedded build
- GIVEN the alloc-only consumer build
- WHEN it lays out a bidirectional corpus line
- THEN it SHALL build without the standard library and paint the same cells as the full runtime

### Requirement: Browser accessibility protocol
When a browser or WebAssembly page connects with accessibility enabled, the host SHALL send the semantic tree in the frame response whenever it changes, and pending announcements with every response. Pages that do not enable accessibility SHALL receive unchanged responses.

#### Scenario: Unchanged responses without accessibility
- GIVEN a page that connects without enabling accessibility
- WHEN frames are exchanged
- THEN the responses SHALL contain no accessibility tree or announcements and SHALL match the responses before this change

### Requirement: Browser accessible mirror
The painter SHALL hide painted cells from assistive technology and keep a visually hidden DOM mirror with one element per semantic node carrying its ARIA role, name, description, value and states, positioned over the node's cell bounds without intercepting pointer input and reconciled by key. It SHALL expose the focused node with `aria-activedescendant` on the focused screen element and write announcements into polite and assertive live regions.

#### Scenario: Chromium sees roles and names
- GIVEN the widget gallery served over the browser transport with accessibility enabled, opened in Chromium
- WHEN the page's accessibility tree is queried by role
- THEN a checkbox, a combobox, a tab list with a selected tab and a button SHALL be found with their labels as names
- AND no painted cell glyph SHALL appear in the accessibility tree

#### Scenario: Focus follows the app
- GIVEN the gallery with accessibility enabled and the first control focused
- WHEN Tab is pressed in the page
- THEN the screen element's `aria-activedescendant` SHALL name the mirror element of the newly focused control

#### Scenario: Notifications reach the live region
- GIVEN the gallery with accessibility enabled
- WHEN the app shows an information notification
- THEN the polite live region SHALL contain the announcement text

#### Scenario: The WebAssembly demos get the mirror
- GIVEN the website playground's counter demo
- WHEN it is opened in Chromium
- THEN its increment button SHALL be found by role `button` and its name

### Requirement: Accessibility actions from the page
The browser frame protocol SHALL accept an `accessibility_action` input packet with a node key and an action (`focus`, `activate`, `increment`, `decrement`, `expand`, `collapse` or `select`) and SHALL route it through the session's existing focus, activation and key handling. An action for a key that is not in the current semantic tree SHALL be ignored without error.

#### Scenario: Activating a button from assistive technology
- GIVEN the counter demo with accessibility enabled
- WHEN the page sends `accessibility_action` with the increment button's key and `activate`
- THEN the count SHALL increase by one, as for a key press on the focused button

### Requirement: Host accessibility preferences
The browser painter SHALL report the page's `prefers-reduced-motion`, `prefers-contrast` and `forced-colors` media queries in its connect packet and when they change, and the session SHALL expose them as host preferences. A session SHALL apply them only when the application opted in to following host preferences. The painter's blink animation SHALL stop when either the operating system or the session requests reduced motion.

#### Scenario: Reduced motion from the page
- GIVEN an app that follows host preferences, opened in Chromium emulating `prefers-reduced-motion: reduce`
- WHEN the page connects
- THEN the session's reduced-motion state SHALL be true

#### Scenario: Session flag stops browser blink
- GIVEN a page whose operating system does not request reduced motion, showing blinking text
- WHEN the session enables reduced motion
- THEN the painter SHALL show the text steadily
