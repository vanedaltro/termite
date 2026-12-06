# Design: Python application layer

## Layers

The layer is pure Python over `Session.runtime()`. Nothing in the runtime,
the protocol or the C ABI changes, so every behavior the layer shows is one
the shared runtime already verifies through the six-language replay.

```
App / Screen / Widget  (compose, reactive, messages, bindings)
        |  scene JSON, keyed updates, document operations
EventDriver            (poll(timeout) -> routed input, wake())
        |
Session.runtime()      (termite_runtime / termite_runtime_reply)
```

## Keys and identity

Widgets are addressed by string ids and classes. Each widget receives an
integer key from an app-wide counter when it mounts and keeps it while it
stays mounted, so keyed resubmission preserves runtime state (focus,
cursors, scroll offsets, field values). Buttons use their key as their
action number; bindings, commands and timers draw action numbers from a
separate range starting at 2^40, so the two never collide.

Recomposition (`recompose()` or a `reactive(..., recompose=True)` change)
builds new widgets and hands each one the key of an old child with the same
type and id, recursively, so the runtime sees the same keyed nodes.

The runtime keeps a mounted control's value across a resubmission, which is
what preserves typing during unrelated re-renders. Assigning a value to a
mounted `Input`, `TextArea`, `Checkbox`, `Switch`, `RadioSet`, `Select` or
`ListView` from Python therefore remounts that control under a fresh key
(focus is restored), the same technique `todo.py` uses to clear its field.

## Rendering

Each widget renders one node: `_shallow_node()` holds its kind-specific
fields, `_build()` adds its children (or panes, tab items, split panes).
The app records the last shallow node sent for every widget. A widget's
`refresh()` (called by reactive changes, `Label.update`, class changes and
so on) queues it; at the next flush the app compares the new shallow node
with the recorded one:

- no difference: nothing is sent;
- only `text` (labels and buttons), `border_title`, `border_subtitle` or
  `tooltip` differ on the active screen: one entry in a single `update`
  batch for the whole flush;
- anything else: the widget's screen is marked dirty and resubmitted once
  (`submit` for the active screen, `replace_screen` for a suspended one).

Operations with their own protocol requests bypass resubmission:
`Log.write_line` (`append_log_lines`), `BigText.update` (`set_big_text`),
`Digits.update` (`set_digits`), `Chart.append` (`append_chart_points`) and
`TabbedContent.active` (`set_pane`).

A flush loops until stable: send stylesheet and scene changes, complete
pending mounts (component bindings, `init` watchers, pending timers,
`on_mount`), then drain queued messages, which may change the tree again.

## Stylesheets

The stylesheet is the concatenation, in cascade order, of a base rule for
hidden widgets, the `DEFAULT_CSS` of every widget class in use (base
classes first), the `CSS_PATH` files, `App.CSS` and the `CSS` of installed
screens. Termite type selectors compare runtime component kinds, so every
node carries the names of its public Python widget classes as stylesheet
classes, and a selector-position identifier that names a registered Python
widget class is rewritten to the class selector (`Input` becomes `.Input`).
The rewrite walks the source tracking comments, strings and the text before
each `{`, so declarations and `$variable` definitions stay as written.

Each source is rewritten separately so a diagnostic offset maps back to
the source label, line and column (`StylesheetError`). With
`App(watch_css=True)` the app polls the `CSS_PATH` modification times and
resends the stylesheet; the runtime keeps the last valid rules when a
reload fails, and the app shows the diagnostic as an error notification.
The runtime's `watch_stylesheet` operation is not used, because it would
replace the combined, rewritten stylesheet with the raw file.

Without a `THEME`, the app registers a small set of color tokens (accent,
primary, secondary, foreground, background, surface, panel, boost,
success, warning, error, muted) from the dark palette so `$accent` works;
with `THEME` it calls `switch_theme` instead. Tokens only affect rules
that reference them, so an app without such rules draws exactly what the
hand-written scene draws.

## Messages

`Message.__init_subclass__` derives `handler_name` from the qualified
name: `Button.Pressed` becomes `on_button_pressed`. A message posted by a
widget is queued; draining delivers it to the widget, then each container,
the screen and the app, calling `@on` handlers whose selector matches the
message's `control` (and keyword selectors on other widget attributes)
followed by the naming-convention handler. `stop()` ends bubbling;
unless `prevent_default()` was called, the posting widget's
`_message_default` runs afterwards (a `Button` with `action=` runs its
action there).

Runtime outcomes become messages: `poll_interaction` action outcomes for
buttons, bindings and commands; `poll_widget` edits, choices, cursors,
activations, table and tree selections, pane changes, split resizes and
chart cursors; `poll_focus_events` for `Focus`, `Blur` and `App.focused`;
unconsumed key presses as `Key` on the focused widget; resizes as `Resize`.

## Bindings, actions and the palette

`BINDINGS` of the app (global scope), the active screen (screen scope) and
mounted widgets (component scope) are registered with `register_binding`;
`show=False` registers an empty label so the footer omits it. Action
strings (`"app.quit"`, `"set_color('red')"`) are parsed with
`ast.literal_eval` for arguments and resolved on the namespace or the
binding's owner and its ancestors.

The runtime dispatches a binding before the focused control sees the key.
To let an `Input` receive printable characters that the app binds (Textual
gives the focused input those keys), the app hides its printable,
unmodified app and screen bindings with `set_binding_availability` while a
text control has focus, and restores them when focus leaves.

The command palette (`ctrl+p` by default) is a `ModalScreen` that starts a
fuzzy `begin_command_query` per keystroke, publishes `App.get_commands()`
under the `app` provider and runs the chosen entry's action through
`invoke_command`.

## Screens

The base screen is the runtime's `root` screen. `push_screen` composes the
screen and sends `push_screen` (with modal bounds computed from
`MODAL_WIDTH`/`MODAL_HEIGHT` and the terminal size), then registers its
screen bindings. `pop_screen(result)` sends `pop_screen`, unmounts the
screen and calls the push callback with the result. When the runtime pops
a screen itself (Escape on a modal), `poll_navigation` events trigger a
reconciliation with `screen_stack` and the callback receives `None`. A
`quit` outcome from Escape on a pushed screen pops it; otherwise `quit`
exits the app.

## Timers

`set_interval` and `set_timer` create session-clock timers with the
`timer` operation, owned by the widget (the base screen for app timers), so
the runtime cancels them on unmount; `poll_runtime` events call the
callbacks. Headless tests advance the clock with `advance_clock`, and the
headless `run()` driver advances it by the real time that passed.

## Event drivers and the async stage

`App._run_with(driver)` is the synchronous loop: flush, draw, then
`driver.poll(timeout)` and `App._process(routed)`. An `EventDriver`
provides `poll(timeout)` (one routed `poll_interaction` reply or `None`),
`wake()` (thread-safe interruption, used by `call_later` and
`call_from_thread`) and `draw()`. `TerminalDriver` polls in 25 ms slices so
`wake()` takes effect; `HeadlessDriver` advances the virtual clock with
real time; `ManualDriver` serves tests.

The asyncio stage replaces only the loop and the driver: it waits on the
runtime's wake handle, then calls `poll` with a zero timeout and
`App._process`. Handler return values pass through `App._handle_result`,
which the synchronous app rejects for awaitables and the asyncio app will
schedule. Widgets, messages and rendering do not change.

## Testing

`App.headless(size)` mounts the app on a headless session and yields an
`AppPilot` whose `press`, `type`, `paste`, `click`, `resize`, `advance` and
`pause` inject input and run one app step, so handlers run before the next
assertion. `App.operation_log` records every request the app sends, which
the minimal-update tests inspect. Snapshot assertions reuse
`termite_tui.testing`.
