# Transports and authoring tools design

## Session and terminal adapters

Keep view state, normalized input dispatch, and logical frames in the existing Rust session. A transport reports its capabilities and accepts viewport-local frames and cursor state. The session translates physical terminal geometry and pointer positions at the adapter boundary. Keep existing live constructors on fullscreen Crossterm and the existing headless constructor on the in-memory transport.

A fixed viewport clips through the current terminal bounds without entering the alternate screen. Inline rendering follows a terminal cursor anchor, tracks terminal resize, and uses supported terminal operations to insert lines above its current region. Keep cursor placement, clearing, and redraw scoped to the owned region. Validate requested viewport and backend combinations before acquiring terminal modes where possible. Release owned modes on normal close, initialization failure, or output failure. Report requested and effective capabilities and use a documented unsupported result when an operation cannot be supplied.

Use the pinned toolchain to evaluate Termina, Termion, and Termwiz adapters. Record the supported platform, viewport, input, and output combinations for each. Test compatible combinations directly and record verified incompatibilities in the profile matrix.

## ABI and browser transport

Use a versioned options constructor and capability bits for shared session configuration. Continue carrying shared operations through the document interface. Keep established constructor and snapshot layouts, event meanings, and session ownership rules. Foreign wrappers will expose the same viewport options and capability discovery through their normal session APIs.

The browser adapter hosts the existing runtime and translates browser input into normalized events. A versioned protocol carries a handshake, viewport changes, input, and ordered logical frames. The reference browser client renders terminal cells with explicit wide-cell occupancy and sends key, pointer, focus, paste, and resize events through negotiated capabilities. Use a loopback-only reference host with one client per session. Verify the client origin and require a short-lived session token during connection. Bound message sizes and pending work. A disconnect or unrecoverable protocol error closes the owner session and releases its resources. Hosted deployments can supply their own transport and access policy.

## Alloc-only rendering

Extract the agreed shared geometry, styles, cell-buffer operations, and selected renderers into an alloc-only Rust crate. Re-export compatible types through the hosted crate to preserve existing Rust entry points. Keep terminal I/O, hosted scheduling, and foreign runtimes out of this dependency graph. Start with styled text, progress, and sparklines. Give callers an owned frame and a documented output integration. Compile a consumer for a bare-metal target with an allocator and compare the selected widget outputs on a hosted test runner.

## Authoring and verification

Build replay on the existing document commands, normalized injection, and virtual clock. Inspect frames, geometry, component identities, and the scoped state exposed by each widget. Export SVG from logical cells and retain the binary snapshot contract. Keep diagnostic records structured and attributable to a component, stylesheet source, or runtime operation.

Watch stylesheets through a hosted file adapter. Apply a reload on the session owner thread and retain the last valid stylesheet if reading or parsing the replacement fails. Report a source location and message. Keep direct stylesheet submission available for other transports.

Build language-specific composition helpers over the shared document schema or native types. Compare equivalent layouts across installed consumers. Verify viewport and lifecycle behavior in PTYs on Linux and macOS, browser behavior in a real browser, and the alloc-only build on its declared target. Record expectations and results in the profile matrix.
