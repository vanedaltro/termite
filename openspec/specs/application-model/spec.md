# application-model Specification

## Purpose
Define the mounted application model for keyed components, lifecycle and
message routing, reactive state, background work, and session services.

## Requirements

### Requirement: Component lifecycle and queries
Applications SHALL mount and unmount keyed nodes, observe lifecycle transitions, and query mounted nodes by type, ID, class, or selector in stable tree order.

#### Scenario: Component lifecycle and queries conformance
- GIVEN a parent containing two matching keyed children is mounted
- WHEN an update removes one child
- THEN the removed child emits one unmount event and the same query returns only the surviving child

#### Scenario: Query descendants and select the first match
- GIVEN deep and shallow mounted nodes match one or more selectors
- WHEN an application queries a subtree or asks for a single match
- THEN a list query reports unique matches in tree order, with an option to select immediate children
- AND a single query returns the first breadth-first match and can require its kind
- AND a removed node is absent until it mounts with a new generation

#### Scenario: Notify components of visibility, size and capture changes
- GIVEN an application opts in to component geometry notifications for a mounted node
- WHEN the node becomes displayed or hidden, its allocated or scrollable size changes, or it gains or loses pointer capture
- THEN the node SHALL receive one show or hide, resize, capture or release notification per transition with its key and mount generation
- AND a resize notification SHALL carry the allocated size and the scrollable content size
- AND unmounting SHALL discard pending notifications for that generation

#### Scenario: Defer mounting of a lazy subtree
- GIVEN an application marks a subtree as deferred or staged
- WHEN the parent paints its first frame
- THEN the deferred subtree SHALL mount after that frame, and staged children SHALL mount one at a time in order on successive session clock steps
- AND queries, focus and input SHALL ignore a subtree until it mounts

### Requirement: Message routing and actions
The runtime SHALL route typed events to the active target, bubble propagating events through ancestors, and expose named actions with scoped dispatch, explicit propagation control, and typed payloads.

#### Scenario: Message routing and actions conformance
- GIVEN a child consumes a bubbling event and a parent also binds that event
- WHEN the event is dispatched to the child
- THEN the parent action is suppressed for that event

#### Scenario: Suppress the default independently
- GIVEN a bubbling application message carries a structured payload and names a scoped default action
- WHEN the target prevents the default without stopping propagation
- THEN ancestor handlers receive the original payload in order and the named default action is skipped

### Requirement: Reactive updates
The runtime SHALL support validation, derived values, change notifications, and explicit invalidation of rendering, layout, and composition after state changes. It SHALL coalesce updates before a frame without dropping distinct action events.

#### Scenario: Reactive updates conformance
- GIVEN a changed value affects only color and a derived label
- WHEN the update is processed before the next frame
- THEN the rendered label and color reflect the new value and unaffected geometry is preserved

#### Scenario: Coalesce refresh requests without dropping watcher actions
- GIVEN watchers request repaint, arrangement or host recomposition
- WHEN multiple valid transactions are committed before a frame
- THEN the runtime applies the strongest rendering invalidation and queues at most one composition request per mounted generation
- AND the application can still read every distinct watcher action
- AND a failed view submission leaves the composition requests available for retry

### Requirement: Workers and timers
Applications SHALL schedule one-shot and repeating timers and background work, receive completion, cancellation, or failure, replace exclusive work within a group, and safely post messages to the owner thread. Unmount SHALL cancel owner-scoped work.

#### Scenario: Observe worker state transitions
- GIVEN an application requests notifications for a deferred worker
- WHEN the host starts the worker and it completes, fails, or is cancelled
- THEN the ordered notifications identify pending, running, and terminal states with the owner generation
- AND cancelled pending work cannot be started using its old ticket

#### Scenario: Handle missed recurring timer deadlines
- GIVEN timers select coalescing, skipping, or catch-up behavior
- WHEN the session clock advances beyond multiple scheduled ticks
- THEN coalescing delivers one tick and restarts the interval from the current clock
- AND skipping delivers the newest due slot, counts older slots against a finite budget, and keeps the original schedule
- AND catch-up delivers overdue ticks in deadline and ticket order

#### Scenario: Inspect a timer and its delivered tick
- GIVEN a named timer belongs to a mounted component
- WHEN the application inspects the timer or requests details on a delivered tick
- THEN it can read the owner generation, timer deadline and delivery counters
- AND passive inspection leaves scheduling unchanged
- AND reset clears the counters and unmount removes the pending timer

#### Scenario: Control a finite timer on its mounted owner
- GIVEN a mounted owner schedules a finite interval that starts paused
- WHEN the application resumes it, pauses it again, and resets it
- THEN the timer emits no events while paused and reset restores the initial delay and tick limit
- AND a late poll coalesces overdue ticks into one delivered event
- AND an unmounted owner or an expired ticket cannot be resumed

#### Scenario: Workers and timers conformance
- GIVEN two exclusive jobs share a mounted owner and group
- WHEN the second job supersedes the first and the owner unmounts
- THEN neither cancelled job can mutate the released UI and completion status is observable

#### Scenario: Manage grouped workers without affecting other owners
- GIVEN multiple nonexclusive workers share an owner and group
- WHEN the application submits an exclusive worker in that group or cancels the group
- THEN the application observes cancellation for every replaced or cancelled ticket in creation order
- AND unrelated groups, timers, and other mounted owners remain active
- AND a replaced host ticket frees capacity for its replacement

#### Scenario: Observe worker progress while work is active
- GIVEN an application starts an owner-scoped worker
- WHEN the worker reports completed steps and changes its total
- THEN the owner can read completed steps, the current total, and a percentage clamped to the valid range
- AND the worker may report an indeterminate total
- AND completion, replacement, cancellation, and unmount prevent stale updates

### Requirement: Application helpers
Applications SHALL configure title and subtitle, start and stop a session, manage window focus and suspend/resume, and display background output without corrupting the active interface.

#### Scenario: A session subtitle follows its headers
- GIVEN a session displays an intrinsically sized header
- WHEN the application updates or clears its subtitle
- THEN the header displays the current title and optional subtitle across screen changes
- AND intrinsic sibling geometry and scroll limits reflect the combined text width

#### Scenario: Suspend and resume a live terminal
- GIVEN a live session has mounted content and terminal modes enabled
- WHEN the host suspends it, uses the terminal, and then resumes
- THEN the terminal's prior modes are available while suspended and the session retains exclusive ownership
- AND resume reapplies requested modes and redraws the retained view at the current size
- AND closing while suspended releases ownership

#### Scenario: Display captured output in a mounted log
- GIVEN an application has routed captured stdout or stderr to a mounted log
- WHEN a worker or host submits a record while the alternate screen is active
- THEN the next frame appends the record as text to the configured log and retains the surrounding interface
- AND embedded terminal controls cannot change terminal modes or styles
- AND unmounting disconnects the route and prevents queued records from reaching a reused key

#### Scenario: Deliver a captured write to its stream subscribers

- GIVEN two mounted components subscribe to stderr and only one subscribes to stdout
- WHEN a scoped capture receives separate writes on both streams
- THEN each matching subscriber SHALL receive one record per write with its stream tag in submission order
- AND removing a subscriber SHALL stop its delivery while preserving delivery to the other mounted subscriber
- AND exiting the host capture scope SHALL restore the previous host streams

#### Scenario: Copy text and ring a bell through the active transport

- GIVEN an application requests a clipboard copy with Unicode text and a terminal bell
- WHEN the active transport supports the enabled effects
- THEN the session SHALL retain the copied value and the transport SHALL receive one clipboard write and one bell command
- AND on a headless or unsupported profile the local value SHALL stay available while the response reports the unavailable transport effect
