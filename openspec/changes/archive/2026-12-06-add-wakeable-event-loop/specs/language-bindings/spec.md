## ADDED Requirements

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
