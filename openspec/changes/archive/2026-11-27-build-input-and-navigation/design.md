# Input and navigation design

## Dispatch and terminal ownership

Normalize reported terminal events at the transport boundary. Represent modifiers, press/repeat/release, pointer coordinates and buttons, wheel direction, focus, resize, and bracketed paste explicitly. Use the same dispatch path for injected events. Enable only requested terminal reporting modes and restore those modes on session shutdown. Expose the modes a transport supports and preserve usable keyboard navigation when optional modes are unavailable.

Target a pointer event by capture owner first, then visible hit order. Route paste to the focused paste recipient as one payload. Keep capture and focus scoped to mounted component generations, and release capture when its owner leaves the active screen or unmounts.

## Focus, screens, and commands

Resolve bindings from active scopes by priority, with the nearest scope breaking ties. Take key hints from the same resolution path. Keep traversal inside the active modal and restore the prior valid focus on pop. Give screens stable names and report suspend, resume, and modal result events. Reuse the existing compositor for popovers, tooltips, and notifications, with the modal taking input precedence.

Keep command entries data-driven and expose a provider update contract. Search labels and descriptions in stable order, report availability, and emit one semantic action on invocation. Cancel or supersede a query before applying late provider results. Expose the palette, help, and key hints through the same active context.

## Compatibility and verification

Add capabilities and document operations without changing existing ABI layouts or event meanings. Replay a shared workspace workload across all six APIs, covering shortcut priority and hints, captured drag and paste routing, modal containment and result delivery, focus restoration, and unavailable or cancelled commands. Run live PTY checks for terminal mode negotiation, input, and restoration on Linux and macOS.

## Implemented protocol and fixtures

ABI 1.2 advertises an interaction-document capability while retaining the ABI 1.1 operations. Both live and injected inputs enter the same enriched dispatcher, with the original input, delivery target, and semantic outcome reported separately. Screen view state is retained across transitions. Component generations stay unique across the entire stack. Transient overlays are tied to the owner generation and are visible only in their screen's scope.

The [protocol](../../../../docs/workspace-protocol.md) documents the operations. The [workspace replay](../../../../tests/fixtures/workspace.ndjson) and [consumer harness](../../../../tests/verify_workspace.py) check expected outcomes, six-language equivalence, terminal modes, and live interaction.
