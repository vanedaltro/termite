## 1. Runtime

- [x] 1.1 Add `Session::devtools` as an optional box with start, stop, status, events, timings, selection and inspect mode, and stop it on close and drop. [devtools.rs](../../../../crates/termite/src/devtools.rs)
- [x] 1.2 Record routed input, legacy poll outcomes, actions, focus changes and widget outcomes into a bounded ring buffer only while the inspector runs.
- [x] 1.3 Keep selector text and authored declarations on parsed rules, and explain matched rules, specificity, winning declarations and the painted cell. [stylesheet.rs](../../../../crates/termite/src/stylesheet.rs)
- [x] 1.4 Paint the selection outline and the inspect mode outline, label and banner on a presented copy of the frame, and toggle inspect mode with F12 in routing.
- [x] 1.5 Move watched-file reload into `reload_stylesheet` and apply inspector edits through it.
- [x] 1.6 Record frame timings with their pass in `draw`.
- [x] 1.7 Start the inspector for live sessions when `TERMITE_DEVTOOLS=1`, and write the URL to `TERMITE_DEVTOOLS_URL_FILE` with mode 0600.

## 2. Browser inspector

- [x] 2.1 Add the `devtools` feature with a tiny_http server thread on 127.0.0.1, a random token, and host, origin and token checks. [server.rs](../../../../crates/termite/src/devtools/server.rs)
- [x] 2.2 Forward API requests to the owner thread through a bounded queue, answer them while polling, drawing and in the browser transport loop, and end waits early when an answer changes the display.
- [x] 2.3 Serve a self-contained inspector page with the tree, computed style, widget state, stylesheet editor, filterable event log and frame timings. [index.html](../../../../crates/termite/src/devtools/index.html) · [devtools.js](../../../../crates/termite/src/devtools/devtools.js)
- [x] 2.4 Enable the feature in the C library by default and imply it from `browser`.

## 3. Protocol

- [x] 3.1 Add the `devtools_start`, `devtools_stop`, `devtools_status`, `devtools_tree`, `devtools_style`, `devtools_events`, `devtools_timings`, `devtools_select`, `devtools_inspect_mode`, `devtools_stylesheet` and `devtools_apply_stylesheet` operations, and restrict the browser API to these and `widget_state`.
- [x] 3.2 Add the [devtools fixture](../../../../tests/fixtures/devtools.ndjson) and register it in `tests/verify_workspace.py`. Existing fixtures replay unchanged.

## 4. Verification

- [x] 4.1 Native tests for the stopped inspector, the tree, computed style, the event ring buffer, widget and focus events, the overlay, inspect mode, stylesheet edits, timings, close, and the token-protected server and its thread lifecycle. [devtools.rs tests](../../../../crates/termite/tests/devtools.rs)
- [x] 4.2 Chromium check: open the inspector next to the running browser example, select a node, read its cascade, edit a style and observe the terminal frame. [verify_browser.cjs](../../../../tests/verify_browser.cjs)
- [x] 4.3 PTY check: start the inspector from `TERMITE_DEVTOOLS=1`, drive inspect mode with F12 and the mouse, and reach the server when built in. [verify_transport.py](../../../../tests/verify_transport.py)
- [x] 4.4 Show that the new tests fail with the overlay, capture, cascade explanation, stylesheet edit or interception disabled, or with capture always on.

## 5. Documentation

- [x] 5.1 Write the [live inspector guide](../../../../docs/devtools.md) with its security notes, and add it to the website guides.
- [x] 5.2 Update the document protocol, the transport and browser guides, the support matrix, the README, `SECURITY.md` and the changelog.
