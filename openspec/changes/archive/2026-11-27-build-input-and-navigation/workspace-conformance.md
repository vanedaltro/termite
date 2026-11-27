# Workspace conformance

Replay these checkpoints through the native API and each staged foreign binding. Use a headless viewport of 32 columns by 10 rows, a base screen named Workspace, and a named secondary screen. The base screen contains a focusable editor, a disabled button, and a focusable commands button. Keep stable component keys so target and focus results can be checked at every checkpoint.

| Checkpoint | Input or operation | Expected evidence |
| --- | --- | --- |
| Focus and hints | Focus the editor, bind the same shortcut at editor and screen scopes with different priorities, and request hints. Press, repeat, then release the shortcut. Traverse forward and backward. | The hint shows the effective binding. Its press emits one action. Repeat and release follow the binding's declared policy. Traversal skips the disabled button. |
| Pointer capture | Capture the pointer on the commands button. Move over the editor, deliver horizontal and vertical wheel input, and paste a multiline payload while the editor still has focus. Release the capture and move again. | Captured movement and wheel events report the capture owner and their original coordinates and axes. Paste reaches the editor once with unchanged text. After release, movement uses hit testing again. |
| Overlays | Show a tooltip, popover, and notification, then open a modal over the editor. Traverse inside it and send a pointer event at a background cell. | Overlay geometry and stacking are inspectable. Background input cannot escape the modal. Focus stays in the modal. |
| Screen lifecycle | Close the modal with a result. Push and pop the named secondary screen. Repeat the return after removing the saved focus target. | The modal result is reported once. Screen events identify suspend and resume in order. Return restores prior valid focus or the first eligible control. Stale capture does not survive a transition. |
| Command discovery | Start a query, supersede it, deliver its late result, then deliver the current results. Request help and invoke an unavailable and an available entry. Cancel a subsequent query. | Results expose labels, descriptions, and availability in stable order. Superseded and cancelled results are ignored. Only the available invocation emits an action. Help agrees with the active context. |
| Capabilities | Replay with a limited transport profile and real terminal support where available. | Optional inputs advertise their support or fallback explicitly. Keyboard navigation works in both profiles. |

For each checkpoint, assert the expected event payloads and inspect current focus, screen state, and visible geometry. Compare complete replies and styled frame checkpoints across Rust, C, C++, Python, Go, and Lua. Also retain independent assertions so matching bindings cannot hide a shared routing bug.

Run a separate PTY check on Linux and macOS. Send representative keyboard, mouse, wheel, focus, resize, and bracketed-paste input, and observe the resulting workspace state. Verify that every reporting mode acquired by the session is released on normal exit and that the counter and dashboard still pass their existing replay and restoration checks.
