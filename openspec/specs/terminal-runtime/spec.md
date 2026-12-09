# terminal-runtime Specification

## Purpose
Define terminal session ownership, input polling, rendering, teardown, and deterministic headless operation.

## Requirements

### Requirement: Caller-driven session
The runtime SHALL expose bounded polling, rendering, and explicit shutdown. A live session SHALL normalize key and resize input and enforce exclusive terminal ownership within the process.

#### Scenario: Idle wait
- GIVEN an open session with no pending input
- WHEN the caller polls with a positive timeout
- THEN the call SHALL wait for input up to the requested deadline and return an idle result if the wait expires

#### Scenario: Terminal resize
- GIVEN an open live session
- WHEN the terminal reports new dimensions and the caller renders the next frame
- THEN the runtime SHALL render within those dimensions

### Requirement: Terminal restoration
The runtime SHALL restore terminal modes it changed on shutdown and SHALL attempt rollback after a partially completed startup.

#### Scenario: Running application shuts down
- GIVEN a live session that acquired terminal modes
- WHEN the caller closes the session normally or after a runtime error
- THEN the runtime SHALL attempt each applicable restoration step and report any failed restoration

#### Scenario: Startup fails after switching modes
- GIVEN startup changed raw mode
- WHEN a later setup operation fails
- THEN the runtime SHALL attempt to restore raw mode before returning the startup failure

### Requirement: Headless execution
The runtime SHALL expose headless rendering into inspectable cells and SHALL accept injected normalized input without requiring a terminal.

#### Scenario: Controlled replay
- GIVEN two headless sessions initialized with the same view, size, and theme
- WHEN the same sequence of input and view submissions is replayed
- THEN both sessions SHALL produce the same actions and cell contents, including styles

### Requirement: Cross-thread wakeups
A session SHALL provide a cloneable, thread-safe waker. Waking from any thread SHALL end a blocking poll of the session early with an idle result, and a wake before the poll SHALL be kept until an idle poll observes it. Until the application requests a waker, a wait handle or the event future, polls SHALL behave as before.

#### Scenario: Wake a blocking poll from another thread
- GIVEN a headless or live session with a waker and an owner blocked in a 30-second poll
- WHEN another thread wakes the session after 50 ms
- THEN the poll SHALL return idle well before its timeout

#### Scenario: Keep an early wake once
- GIVEN a session woken twice before the owner polls
- WHEN the owner polls twice with timeouts
- THEN the first poll SHALL return idle at once and the second SHALL wait its full timeout

### Requirement: Posted messages
Posting from any thread SHALL queue a message with a 64-bit tag and an optional UTF-8 payload of at most 1 MiB, and SHALL wake the session. The owner SHALL read posted messages once each, in the order each thread posted them. A full queue of 65,536 messages, an oversized payload and a closed session SHALL be rejected.

#### Scenario: Post from many threads
- GIVEN eight threads that each post 4,000 tagged messages while the owner polls and drains
- WHEN all posts complete
- THEN the owner SHALL read every message exactly once and each thread's messages in its posting order

#### Scenario: Close rejects late posts
- GIVEN a waker whose session was closed or dropped
- WHEN a thread wakes or posts
- THEN the wake SHALL report a closed session and the post SHALL fail with a closed error

### Requirement: Service deadlines
A session SHALL report how long an external loop may sleep before it needs servicing: zero while work is pending, otherwise the time until the earliest timer, animation frame, toast expiry, tooltip reveal or live clock repaint, and nothing when no deadline is scheduled. Headless sessions SHALL measure it on their manual clock. A finished animation SHALL ask for one final frame and then stop.

#### Scenario: Timers on the manual clock
- GIVEN a headless session with a timer due in 250 ms
- WHEN the clock advances by 100 ms
- THEN the deadline SHALL be 150 ms, a paused timer SHALL report none and a due timer SHALL report zero until the runtime poll delivers it

#### Scenario: Animation frames
- GIVEN a running 100 ms transition that was just drawn
- WHEN the deadline is queried, then the clock passes the end of the transition
- THEN the deadline SHALL be the 16 ms frame interval, then zero once, and none after the final draw

### Requirement: OS readiness handle
A session SHALL provide an opt-in readiness handle, a file descriptor on Unix and a waitable event on Windows, that is ready while input, a posted message, a wake, a finished worker or a due deadline needs servicing. Once the application drains the non-blocking polls until each reports nothing, the handle SHALL stop being ready until new work arrives. Spurious readiness SHALL be allowed.

#### Scenario: Level-triggered readiness
- GIVEN a headless session's readiness handle
- WHEN another thread posts a message
- THEN the handle SHALL become ready, stay ready until the message is read and the posted poll reports nothing, and then stop being ready

#### Scenario: Injected headless input
- GIVEN a headless session's idle readiness handle
- WHEN the owner injects input
- THEN the handle SHALL be ready until the input is polled and a poll reports idle

### Requirement: Live terminal watching
A live session SHALL make its readiness handle ready for terminal input, resize signals and the armed deadline through a helper thread, and SHALL end a blocking poll on a resize signal once wakeups are enabled.

#### Scenario: Live deadline
- GIVEN a live session on a pseudoterminal with its readiness handle and a timer due in 100 ms
- WHEN the owner drains its polls and waits on the handle
- THEN the handle SHALL become ready when the timer is due and the runtime poll SHALL deliver the timer

#### Scenario: Resize ends a live wait
- GIVEN a live session with wakeups enabled and the owner blocked in a 30-second routed poll
- WHEN the terminal is resized and the process receives the resize signal
- THEN the poll SHALL return the resize promptly

### Requirement: Asynchronous event stream
A session SHALL offer an executor-agnostic future and stream of events that yields routed input, posted messages, runtime events, wakes and due frames without blocking the thread, rotates between sources so that none starves the others, and ends when the session closes. An optional Tokio integration SHALL spawn tasks that receive a waker for posting results back. Neither feature SHALL enter the default, alloc-only or WebAssembly dependency profiles.

#### Scenario: Tasks post to the stream
- GIVEN a Tokio runtime with sixteen tasks that each sleep and post fifty messages
- WHEN the session's event stream is consumed
- THEN it SHALL yield all 800 messages with each task's messages in order

#### Scenario: Input is not starved
- GIVEN 100 posted messages and one injected input
- WHEN events are read
- THEN the input SHALL be delivered within the first three events

#### Scenario: Async dashboard in a terminal
- GIVEN the Tokio dashboard example in a pseudoterminal
- WHEN its fetch tasks post responses from the loopback HTTP server and `q` is typed
- THEN the status line SHALL repaint for the posted responses and the example SHALL exit promptly with terminal modes restored

### Requirement: Real-network Tokio dashboard
The Tokio dashboard example SHALL fetch its samples over real TCP from an HTTP/1.1 server it starts on the loopback interface, or from a plain `http://` URL the user provides, and SHALL refuse `https://` URLs because it has no TLS.

#### Scenario: Loopback HTTP server and client
- GIVEN the example's server bound to an ephemeral port on 127.0.0.1
- WHEN the client requests `/service/search?request=7`, eight concurrent requests and an unknown path
- THEN the first reply is status 200 with the service, request and latency as JSON after at least that latency, the concurrent requests all succeed and the unknown path is status 404

#### Scenario: A refused external URL
- GIVEN `--url` naming a loopback port where nothing listens
- WHEN the headless dashboard runs for three samples
- THEN the hint names the URL and the status line reports the connection error

#### Scenario: Plain HTTP only
- GIVEN the URL `https://example.com`
- WHEN the example parses it
- THEN it refuses the URL with a message that there is no TLS and exits with status 2

### Requirement: Committed text and composition input
The interaction input SHALL include a `text` input carrying committed text not tied to one key and a `compose` input with a phase (`start`, `update`, `commit`, `cancel`), preedit text and a caret byte offset into it. Both SHALL route to the focused widget. Live terminals SHALL deliver terminal-committed text so that the editor receives whole grapheme clusters.

#### Scenario: Multi-scalar commit from a terminal IME
- GIVEN a focused field and a terminal that sends the UTF-8 bytes of `👨‍👩‍👧` as committed text
- WHEN the input is read
- THEN the field value SHALL end with the single cluster `👨‍👩‍👧`

### Requirement: Kitty associated text
When Kitty key reporting with all keys as escape codes is active, the session SHALL also request associated text and SHALL deliver the associated text of a key press as text instead of the base-layout key.

#### Scenario: Kitty associated text
- GIVEN Kitty key reporting with all keys as escape codes and associated text
- WHEN a key press reports base key `e` with associated text `é`
- THEN the focused field SHALL insert `é`

### Requirement: Terminal cursor follows the caret
When the `terminal_caret` setting is `follow`, a field or editor has focus in a live terminal session and the application has not set a cursor position, the session SHALL move the terminal cursor to the caret's cell after each frame, keeping it hidden unless requested, so terminal input methods place their preedit and candidate window at the caret. The setting SHALL default to `off`, which SHALL leave terminal output unchanged.

#### Scenario: Cursor at the caret
- GIVEN `terminal_caret` set to `follow` and a focused editor whose caret is at column 12, row 3
- WHEN a frame is drawn in a pseudo-terminal
- THEN the last cursor position written SHALL be column 12, row 3

#### Scenario: Caret following off by default
- GIVEN a focused editor and the default `terminal_caret` setting
- WHEN an unchanged frame is drawn again in a pseudo-terminal
- THEN no cursor position SHALL be written
