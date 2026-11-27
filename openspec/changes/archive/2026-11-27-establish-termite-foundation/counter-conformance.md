# Foundation counter conformance

This is the proposed shared acceptance fixture for the [counter parity requirement](specs/language-bindings/spec.md#requirement-equivalent-language-examples). Replay it from each consumer API using a headless session, with no terminal or timing dependencies.

## Demo view

Start at 16 columns by 3 rows and a count of zero. Submit a column containing a one-row label and a one-row horizontal container. The label reads `Count: 0`. The horizontal container has enabled buttons labeled `[-]` and `[+]`, anchored at the starts of equal-width tracks. Use stable keys for the label, row, and both buttons. The decrement action is 1 and the increment action is 2. The demo owns the counter value and resubmits the view after an action.

Use default foreground and background on empty cells. Use white foreground on the label and unfocused buttons. Use cyan and bold on the focused button. All glyphs and styles below are logical cells before terminal color quantization.

## Replay and expected checkpoints

Coordinates are zero-based. Verify the entire frame at each checkpoint. All cells outside the indicated label and buttons must be blank with default style. The label starts at column 0 on row 0. Buttons start on row 1 at columns 0 and half the viewport width.

| Checkpoint | Input | Expected event | Count | Width | Focus on row 1 |
| --- | --- | --- | --- | --- | --- |
| A | Initial submission and draw | None | 0 | 16 | Decrement at column 0 |
| B | Tab | None | 0 | 16 | Increment at column 8 |
| C | Enter | Action 2 | 1 | 16 | Increment at column 8 |
| D | Resize to 12 columns by 3 rows | No application action | 1 | 12 | Increment at column 6 |
| E | Shift+Tab | None | 1 | 12 | Decrement at column 0 |
| F | Enter | Action 1 | 0 | 12 | Decrement at column 0 |
| G | Shift+Tab | None | 0 | 12 | Increment at column 6 |
| H | Escape | Quit request | 0 | 12 | Last frame is G |

The driver captures a snapshot after processing each input and applying any application action. Press once per step and consume events before taking the snapshot. The application shuts the session down after H, and the replay asserts that the quit request occurs exactly once.

## Boundary checks

- Submit duplicate keys while focus is on the increment button. Verify that submission returns an error and the preceding frame and focus survive. Then remove the increment button in a valid tree and verify focus falls back to decrement.
- Render a label containing a combining grapheme and a width-two grapheme. Verify the combining grapheme occupies one cell and the width-two grapheme is omitted if it would start in the last visible column. Verify a subsequent redraw clears the former trailing cell.
- For live mode, observe the pseudoterminal before and after Escape and the demo's raw-mode Ctrl+C shortcut. Verify terminal modes return to their recorded state and the program exits. Inject a startup failure after raw mode acquisition to exercise rollback.
- Compile the C consumer against staged artifacts. Exercise unsupported ABI compatibility, invalid and released handles, owner-thread checks, short snapshot buffers, and unwinding failure recovery. Replay the same counter from installed or staged C++, Python, Go, and Lua consumers.
