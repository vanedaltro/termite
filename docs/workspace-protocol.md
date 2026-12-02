# Workspace input and navigation

Run the native workspace example from a terminal:

```sh
cargo run --locked -p termite-tui --example workspace
```

Use **Ctrl+K** for the command palette, **Ctrl+H** for key hints, **Ctrl+D** for the secondary screen, and **Ctrl+G** to toggle pointer capture. Type or paste into the editor or command search. **Tab**, **Shift+Tab**, and **Enter** navigate and activate choices. **Escape** dismisses the palette, returns from the secondary screen, or exits the workspace.

## Input and reports

C ABI 1.2 adds `TERMITE_CAP_INTERACTION_DOCUMENT` to `termite_capabilities`. It uses the same request and reply functions as the [dashboard document API](dashboard-protocol.md) and is accessible through the existing C++, Python, Go, and Lua runtime methods. Native Rust can use `Session::poll_interaction` directly. Legacy input codes, operations, and replies retain their ABI 1.1 meanings.

| Operation | Fields besides `op` | Reply |
| --- | --- | --- |
| `input_modes` | None | Active `mouse`, `paste`, `focus`, and `key_phases` flags |
| `configure_input_modes` | `modes` with desired flags | Effective flags |
| `inject_interaction` | `input` | `accepted`. Headless sessions only |
| `poll_interaction` | `timeout_ms` | Original `input`, nullable `target`, and semantic `outcome`, or `null` |
| `poll_interaction_with_pointer_boundaries` | `timeout_ms` | `routed` with the usual input reply and an ordered `pointer_boundaries` array, or `null` |
| `focus` | `key` | `null` |
| `poll_focus_events` | None | Ordered component and ancestor notifications for one focus transition, or `null` |
| `poll_click` | None | The next completed click with its `component`, `button`, `column`, `row`, `modifiers` and consecutive `count`, or `null` |
| `set_click_interval` | `interval_ms` greater than zero | `null` |
| `text_recipient` | `key`, `enabled` | `null` |
| `capture_pointer` | Nullable `owner` | `null` |
| `bind_key` | `scope`, `binding` | `null` |
| `key_hints` | None | Winning bindings in declaration order |
| `register_binding` | `scope`, `binding`, optional `presentation` and `availability` | `null` |
| `set_binding_availability` | `scope`, `shortcut`, `availability` | `null` |
| `set_binding_heading` | `scope`, nullable `heading` | `null` |
| `binding_table` | None | Binding-table sections with `heading` and `rows` |

For example, send a press with `{"kind":"key","key":{"character":"k"},"phase":"press","modifiers":{"control":true}}`. Named keys use strings such as `"tab"`, `"page_down"`, and `"escape"`. Function keys use `{"function":2}`. Modifiers include `shift`, `control`, `alt`, `super_key`, `hyper`, and `meta`. Key phases are `press`, `repeat`, and `release`. Terminal BackTab normalizes to Tab with Shift.

Pointer events carry `column`, `row`, `modifiers`, and a `pointer` value of `"move"`, `{"down":"left"}`, `{"up":"right"}`, `{"drag":"middle"}`, or `{"wheel":{"x":1,"y":0}}`. Coordinates are zero-based. Other inputs include `{"kind":"paste","text":"a\\nb"}`, `{"kind":"terminal_focus","focused":true}`, and `{"kind":"resize","columns":40,"rows":10}`.

ABI 1.5 advertises `TERMITE_CAP_POINTER_BOUNDARIES` for the extended poll. Rust applications can use `Session::poll_interaction_with_pointer_boundaries`. An uncaptured move between hit regions returns a `leave` for the previous component followed by an `enter` for the new one. Each event contains a `component` with its `key` and mount `generation`. Repeated moves within one component and captured moves produce an empty array. Removing a hovered component, disabling mouse reports, or losing terminal focus clears the corresponding hover state.

ABI 1.6 advertises `TERMITE_CAP_FOCUS_EVENTS`. Rust applications can use `Session::poll_focus_events`. Each transition reports `blur` on the previous component and `descendant_blur` up its ancestor chain, followed by `focus` on the new component and `descendant_focus` up its chain. Events carry the receiving `component` with its key and mount generation. Ancestor events also carry the focused or blurred `descendant`. Moving a retained focused component between parents notifies ancestors that lost or gained it. Editing a suspended screen produces no active focus events. The session retains the latest 64 complete transitions.

ABI 1.79 adds click chains. Rust applications can use `Session::poll_click`, `Session::click_interval` and `Session::set_click_interval`. A click completes when a pointer button is pressed and released over the same mounted component, with the same application capture owner. Polling the release with `poll_interaction` records the click. Existing routed inputs and button activation are unchanged. Successive clicks continue one chain when they use the same button, component mount `generation`, and release cell, and each follows the previous click within the interval. The interval defaults to 500 ms on the session clock, and a click exactly at the interval continues the chain. A drag, a release with another button or away from the component, a press that no component owns, a capture change, removal of the component, disabled mouse reports, terminal blur and a screen change clear the chain. Pointer moves between clicks do not. Each screen tracks its own chain, and a modal only counts clicks inside its bounds. The session retains the latest 64 completed clicks.

Live sessions request mouse, bracketed paste, and focus reporting only when configured. The corresponding flags record which modes Termite enabled. Individual reports depend on the emulator. Key-phase support is probed, with ordinary press-only keyboard handling as the fallback. Termite restores acquired modes on exit. Headless sessions can simulate a limited transport by disabling flags. A captured pointer takes precedence over hit testing, and terminal focus loss, unmount, or a screen transition releases capture.

A shortcut binding has `shortcut` containing `key` and optional `modifiers`, plus `action`, `label`, optional `priority`, and optional `repeat`. Scopes are `"global"`, `"screen"`, and `{"component":2}`. Higher priority wins, and nearest scope breaks a tie. Only the winning binding can emit an action. Releases do not emit actions. Paste goes to the focused registered text recipient as one payload. Applications can use the same recipient for text editing.

Pressing the primary pointer button on an enabled button moves focus
to it. Releasing over the same mounted button emits its action once.
Drag, capture, terminal blur, screen changes, and removal cancel the
gesture. The release also checks that the button is visible and its
action has stayed the same. Tooltips remain input-transparent and
owner-routed popovers do not activate the button beneath them.

## Navigation and command discovery

| Operation | Fields besides `op` | Reply |
| --- | --- | --- |
| `name_screen` | `name` | `null` |
| `push_screen` | `name`, `screen`, `root` | `null` |
| `replace_screen` | `name`, `root` | `null`. Can replace a suspended view |
| `pop_screen` | Optional modal `result` | `null` |
| `screen_stack` | None | Screen names from base to active |
| `add_screen_mode` | `name`, `root` | `null`. Register an independent stack with a root screen named after the mode |
| `switch_screen_mode` | `name` | `null`. Restore that mode's stack and remembered focus |
| `remove_screen_mode` | `name` | `null`. Remove an inactive custom mode and unmount its saved stack |
| `active_screen_mode` | None | Active mode name |
| `screen_modes` | None | Registered mode names in sorted order |
| `poll_navigation` | None | One `suspended`, `resumed`, or `modal_result` event, or `null` |
| `maximize` | Component `key`, optional `container` | `maximized` key |
| `restore_maximized` | None | `restored` key, or `null` when nothing was maximized |
| `maximized` | None | Maximized key on the active screen, or `null` |
| `show_overlay` | `id`, `overlay`, `bounds`, `text`, `style`, optional `owner` | `null` |
| `dismiss_overlay` | Overlay `id` | `removed` |
| `overlays` | None | Active overlays in paint order |
| `set_command_providers` | Ordered `providers` | `null` |
| `begin_command_query` | Search `text` | Query `ticket`, `text`, and requested `providers` |
| `publish_commands` | `ticket`, `provider`, `entries` | `accepted`. False for a stale or cancelled ticket |
| `command_matches` | None | Ordered matches with provider and entry |
| `invoke_command` | `provider`, command `id` | One action event for an available match, or `null` |
| `cancel_command_query` | None | `cancelled` |

The `screen` value is `"screen"` or `{"modal":{"bounds":{"x":4,"y":1,"width":20,"height":4}}}`. A modal draws over the suspended frame while pointer targeting and focus traversal use the active view. Dismissing it restores the suspended view's last valid focus, with the first eligible control as fallback. Escape dismisses an unbound modal. Overlays use the same rectangle fields and a kind of `popover`, `tooltip`, or `notification`. Tooltips and notifications are input-transparent. A popover can route pointer input to its mounted owner.

Inline actions and links remain available to input beneath tooltips and
notifications. The `inspect_cell` reply can report an overlay glyph and the
underlying semantic target in the same cell. With terminal hyperlinks
enabled, OSC 8 sequences apply only to visible link glyphs.

Uncaptured pointer hits and cursor hints respect the viewport and the
active modal's bounds. A resize clears the cursor hint when the last
reported pointer position falls outside the viewport, even when a
popover still spans those coordinates.

ABI 1.7 advertises `TERMITE_CAP_SCREEN_MODES`. Every session starts in the `default` mode. Each mode holds its own screen names, stack, and focus. A switch can suspend a modal and restores it on return. The switch emits the existing screen suspend and resume events, releases pointer capture, and cancels the active command query. Adding an inactive mode leaves the visible screen and focus in place. Removing one releases its owners, shortcuts, and timers. Existing screen commands address the active mode.

ABI 1.80 adds screen maximize and restore. `maximize` presents a
mounted component in the active screen's whole presentation area, or the
modal's bounds on a modal. Footer nodes that are children of the
component's ancestors stay at the bottom edge in their natural height.
The component keeps its stylesheet ancestry, so selectors resolve as in the
normal layout. Other components leave pointer hits and Tab traversal, and
focus outside the maximized subtree moves to its first eligible control.
Resizing rearranges the maximized view. By default a focusable component
other than a scroll container may be maximized. Set `maximizable` on any
scene node to `true` or `false` to override that. With `container: true`,
an eligible component selects its nearest eligible ancestor instead, or
itself when no ancestor qualifies. An unmounted key, a hidden component,
or an ineligible component rejects the request and leaves the current
state unchanged. `restore_maximized` returns the normal arrangement
without remounting, keeps valid focus, and reveals it. Each screen
remembers its maximized component while suspended, so a modal cannot
maximize the screen beneath it. Removing, replacing, or hiding the
maximized component restores the layout. Rust exposes
`Session::maximize`, `Session::maximize_container`,
`Session::restore_maximized`, `Session::maximized`, and
`Node::maximizable`.

ABI 1.8 advertises `TERMITE_CAP_HELP_PANELS`. Mount a `key_panel` or `help_panel` node with a reserved `rows` count. Both automatically show the labeled bindings returned by `key_hints`, one per line. `help_panel` also shows the nearest nonempty `help` Markdown from the focused node or its ancestors. The panels follow focus and binding changes and clip to their available rows. Rust applications use `Chrome::KeyPanel`, `Chrome::HelpPanel`, and `Node::with_help`.

ABI 1.NEXT adds binding tables. Set `"table": true` on a `key_panel` or `help_panel` node to group the active bindings instead of listing one line per hint; panels without it keep the flat rendering. `register_binding` accepts the usual `binding` plus an optional `presentation` with `display` (chord text replacing the formatted shortcut), `description` (a string or attributed spans, defaulting to the label), plain `tooltip` text shown dim after the description, and `system` (dispatch normally, never listed). `availability` is `enabled` (the default), `listed`, or `hidden`. Unavailable registrations never dispatch, so a key press falls through to the next enabled binding on that key. A `listed` registration still wins discovery precedence, while a `hidden` one is skipped, which also removes it from `key_hints` and footers. Footers draw a listed winner in a muted color with no action target, so clicking it emits no action, and binding-table rows with `available` false are drawn dim. `set_binding_availability` changes the registration for one owner and shortcut without discarding its presentation or moving it. Registering the same owner and shortcut again with `bind_key` or `register_binding` replaces its metadata in place. `set_binding_heading` names the global, screen, or component namespace; screen and component headings belong to the mounted owner and are dropped with it.

The table walks the winning bindings in `key_hints` order. Each consecutive run of one owner starts a section with that owner's heading, or none. Within a section, bindings with the same action share one row that lists their distinct chord labels in order and uses the first alias's description and tooltip. A shared row is available, and drawn normally, when any of its chords dispatches. Rows with neither description nor tooltip are omitted. `binding_table` returns the same sections, each row with `action`, `keys`, plain `description`, nullable `tooltip`, and `available`. Headings render bold across the panel, chords occupy their own column measured in terminal cells (wide and combining graphemes included), and descriptions wrap beside it. When the chord column fills the panel width, chords clip and descriptions are omitted. The `key_hints` reply carries no availability, so a client drawing its own footer from it should read `binding_table` to tell which hints dispatch. When the rows exceed the panel, the table becomes a vertical scroll region with an automatic scrollbar: the wheel and scrollbar move it without changing focus, `scroll_state` reports its offset, and the offset is clamped when a resize or binding change shortens the table. In a `help_panel`, contextual help keeps at most half of the rows above the table. Rust applications use `Chrome::BindingTable`, `Session::register_binding` with `BindingRegistration`, `Session::set_binding_availability`, `Session::set_binding_heading`, and `Session::binding_table`.

## Application messages

ABI 1.9 advertises `TERMITE_CAP_MESSAGE_ROUTING`. A message has a `name`, a structured JSON `payload`, optional `bubbles` (true by default), and an optional `default_action` name. Register a handler on a mounted component and dispatch each returned action on the session owner thread.

| Operation | Fields besides `op` | Reply |
| --- | --- | --- |
| `bind_message` | Component `owner`, message `name`, numeric `action` | `null` |
| `bind_named_action` | Binding `scope`, action `name`, numeric `action` | `null` |
| `begin_message` | `message`, optional component `target` | First delivery or `null`. The target defaults to the focused component or the screen root |
| `advance_message` | Delivery `ticket`, `sequence`, optional `control` | Next delivery or `null` |
| `cancel_message` | `ticket` | Whether a pending route was cancelled |

Deliveries identify the target and recipient by mount generation and carry the original message and action ID. After running a handler, set `control.stop` to skip the remaining ancestors or `control.prevent_default` to suppress the default action. Either flag can be used independently. A named default resolves from the target through its ancestors, then the screen, then the global scope. Old acknowledgements cannot consume the next delivery. The session keeps up to 64 pending routes and releases a route when its target is unmounted.

Each command entry has `id`, `label`, `description`, `available`, and `action`. Providers may finish asynchronously and publish results on the session owner. Search matches all the case-insensitive query terms across the label and description. Provider registration order and entry order determine display order. Successful invocation consumes the query. Screen transitions also clear the active query.

The [shared replay](../tests/fixtures/workspace.ndjson) checks expected replies, styled snapshots, and routing through all six language APIs. The [consumer harness](../tests/verify-consumers.sh) also drives the live workspace on a pseudoterminal.
