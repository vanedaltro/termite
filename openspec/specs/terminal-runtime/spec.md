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
