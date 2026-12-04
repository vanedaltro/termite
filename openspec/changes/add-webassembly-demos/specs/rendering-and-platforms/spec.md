## ADDED Requirements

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
