# Milestone 5 acceptance checkpoints

| Profile | Checkpoint | Evidence |
| --- | --- | --- |
| Existing hosted APIs | Run the counter, dashboard, workspace, and gallery suites with existing constructors and bindings | Prior actions, frame bytes, and terminal lifecycle checks still pass |
| Fullscreen and fixed | Open both modes, draw and move the cursor, resize a fixed viewport over the terminal edge, and click inside and outside it | The logical frame clips at the physical boundary, coordinates are translated once, and the terminal preserves adjacent cells and restores owned modes |
| Inline | Insert output before the current region, resize, cause a startup failure, and close a working session | Inserted output remains in scrollback, input tracks the current region, and both close and startup rollback restore terminal modes |
| Optional backends | Exercise claimed combinations and request an unsupported mode | Supported profiles pass the same actions and frame checks, and unsupported requests produce the documented result without acquiring terminal modes |
| Browser | Use a real browser to edit a field, navigate, send pointer input, resize, and disconnect | Actions and cells match an independent logical replay, wide cells retain occupancy, and disconnect releases the session |
| Alloc-only Rust | Build a bare-metal consumer and compare shared widget output in a host test | The embedded dependency graph excludes hosted I/O and the paired frame fixtures match |
| Replay and inspection | Replay resize, input, a timer, and a transition using explicit time, then inspect and export | The six hosted APIs agree on state, actions, and cells, and the SVG reproduces visible styled glyphs |
| Stylesheet watch | Replace a watched file with invalid CSS, then with valid CSS | The first reload reports the source location and keeps the previous style, and the second changes the intended cells |
| Authoring helpers | Build equivalent scenes using each language API | Text, table rows, layout, geometry, and styling match across the six staged consumers |

Record the target, backend, effective capabilities, and verification command for each supported profile. Track untested and unsupported combinations explicitly.

## Proposed verification profiles

| Target | Planned verification |
| --- | --- |
| Ubuntu 24.04 and macOS 15 | Crossterm and in-memory runs, the six staged language APIs, and live terminal viewport tests |
| Optional Termina, Termion, and Termwiz adapters | Build with Rust 1.88 and run each compatible backend and viewport combination on its declared platform |
| Chromium on Ubuntu 24.04 | Real-browser input, resize, frame rendering, and disconnect against the reference host |
| Bare-metal Rust | Build the alloc-only consumer for `thumbv7em-none-eabihf` and compare logical frames on the hosted runner |
