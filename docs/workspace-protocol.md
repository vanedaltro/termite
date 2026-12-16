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
| `set_headless_input_modes` | `modes` with the flags a headless session reports | `null`. Headless sessions only; a live session is rejected with an invalid-argument status. On a headless session it sets the same flags as `configure_input_modes`, which also works live and replies with the effective flags |
| `inject_interaction` | `input` | `accepted`. Headless sessions only |
| `poll_interaction` | `timeout_ms` | Original `input`, nullable `target`, and semantic `outcome`, or `null` |
| `poll_interaction_with_pointer_boundaries` | `timeout_ms` | `routed` with the usual input reply and an ordered `pointer_boundaries` array, or `null` |
| `focus` | `key` | `null` |
| `poll_focus_events` | None | Ordered component and ancestor notifications for one focus transition, or `null` |
| `poll_click` | None | The next completed click with its `component`, `button`, `column`, `row`, `modifiers` and consecutive `count`, or `null` |
| `set_click_interval` | `interval_ms` greater than zero | `null` |
| `text_recipient` | `key`, `enabled` | `null` |
| `capture_pointer` | Nullable `owner` | `null` |
| `component_notifications` | `key`, `enabled` | `null` |
| `poll_component_notification` | None | The next `show`, `hide`, `resize`, `capture` or `release` notification, or `null` |
| `bind_key` | `scope`, `binding` | `null` |
| `key_hints` | None | Winning bindings in declaration order |
| `set_keymap` | `keymap` object from binding `id` to an array of shortcuts | `shadowed` declared bindings, in registration order |
| `update_keymap` | `keymap` entries to merge | `shadowed` declared bindings, in registration order |
| `keymap` | None | The current keymap |
| `register_binding` | `scope`, `binding`, optional `presentation` and `availability` | `null` |
| `set_binding_availability` | `scope`, `shortcut`, `availability` | `null` |
| `set_binding_heading` | `scope`, nullable `heading` | `null` |
| `binding_table` | None | Binding-table sections with `heading` and `rows` |

For example, send a press with `{"kind":"key","key":{"character":"k"},"phase":"press","modifiers":{"control":true}}`. Named keys use strings such as `"tab"`, `"page_down"`, and `"escape"`. Function keys use `{"function":2}`. Modifiers include `shift`, `control`, `alt`, `super_key`, `hyper`, and `meta`. Key phases are `press`, `repeat`, and `release`. Terminal BackTab normalizes to Tab with Shift.

Pointer events carry `column`, `row`, `modifiers`, and a `pointer` value of `"move"`, `{"down":"left"}`, `{"up":"right"}`, `{"drag":"middle"}`, or `{"wheel":{"x":1,"y":0}}`. Coordinates are zero-based. Other inputs include `{"kind":"paste","text":"a\nb"}`, `{"kind":"terminal_focus","focused":true}`, and `{"kind":"resize","columns":40,"rows":10}`.

### Committed text and composition

ABI 1.141 adds two inputs, advertised by the `text_input` and
`input_composition` feature names (see
[document features](dashboard-protocol.md#discover-document-features)); an older library
rejects them as unknown input kinds.

- `{"kind":"text","text":"👋🏽"}` is committed text that is not tied to one
  key: an input-method commit, a key that types more than one scalar,
  dictation or an emoji picker. It goes to the focused text recipient like
  a paste, inserts like typing (a field folds newlines into spaces) and
  produces one `changed` event. Custom widgets receive it as a `text`
  event.
- `{"kind":"compose","phase":"update","text":"かん","caret":3}` is one step
  of an input-method composition for the focused field or editor. `phase`
  is `start`, `update`, `commit` or `cancel`; `text` defaults to empty and
  `caret` is a UTF-8 byte offset into `text` (the end when omitted, and an
  offset inside a grapheme cluster moves back to its start). `start` and
  `update` set the preedit, which the field shows at its caret in place of
  the selection, underlined and styled by the `preedit` part, with the
  caret inside it. The value, undo history, validation and widget events
  do not see the preedit. `commit` drops it and inserts `text` as one
  edit: one undo step and one `changed` event (an empty commit only ends
  the composition, and a template field rejects a commit that does not fit
  its slots). `cancel` drops it. Escape also cancels, and so do a focus
  change, a screen change and unmounting the editor. While a composition
  is open, every key is consumed without reaching the editor, bindings or
  focus traversal, so an input method that also forwards keys cannot
  trigger them. Masked fields show the preedit as mask characters, and a
  template field shows the slots it would fill. Read-only editors ignore
  composition, and other widgets are never its target.

The preedit is measured with the session's
[text width](dashboard-protocol.md#text-width) profile, like the rest of the field:
under `ambiguous: wide`, for example, `①` takes two cells in the preedit
as it does in the value. A field scrolls to keep the caret inside the
preedit visible, and a soft-wrapped document wraps the preedit onto the
following rows. ABI 1.144 (feature name `frame_caret`) reports the open
composition and the caret:

- `widget_state` of a field or editor adds
  `"preedit":{"text":"かん","caret":3}` while a composition is open
  (`caret` is a UTF-8 byte offset into `text`) and leaves the key out
  otherwise.
- `frame_state` replies with the frame's `columns` and `rows`, the
  application `cursor` (or null) and the `caret`: the screen cell of the
  focused field or editor caret as `{"column":4,"row":1,"width":2}`, or
  null when no field or editor has focus or its caret is clipped. Inside a
  preedit it is the preedit caret, and `width` is the cells of the
  cluster under it (1 at the end of the text). Browser and WebAssembly
  frames carry the same `caret` object, and the binary `termite_snapshot`
  layout is unchanged. Rust reads it with `RenderedFrame::caret`. The
  [input-preedit replay](../tests/fixtures/input-preedit.ndjson) checks
  both in all six languages.

The binding helpers build these inputs: Python `compose(phase, text,
caret)` and `text(text)` on `SessionPilot` in `termite_tui.testing` and on
the `App.run_test` pilot (with `caret` as a character index), and the
`preedit` property of `Input` and `TextArea`; Go `tui.Compose`,
`tui.Text`, `App.Preedit` and the tuitest `Pilot.Compose` and
`Pilot.Text`; C `termite_document_compose` and
`termite_document_text_input` in `termite_authoring.h`; C++
`termite::authoring::compose` and `text_input`; Lua
`termite_authoring.compose` and `text_input`.

Live terminals deliver committed text themselves: the emulator runs the
input method, draws its preedit and sends the committed text. On Unix,
when key phases are enabled, Termite requests Kitty progressive
enhancement flag 16 (report associated text) next to flags 1, 2 and 8 and
reads the terminal input itself, because Crossterm does not parse that
field. A key report whose associated text is one scalar arrives as that
character (Shift, AltGr and dead keys type what the layout shows), longer
associated text arrives as one `text` input, and plain UTF-8 between
reports arrives as one key per scalar as before. Mouse, paste, focus,
resize and the other key reports decode as they did through Crossterm.
Windows consoles keep Crossterm's reader.

`set_terminal_caret` with `{"mode":"follow"}` makes every draw of a live
terminal move the hidden terminal cursor to the caret cell of the focused
field or editor, including inside a preedit, so terminal input methods put
their preedit and candidate window there. `{"mode":"off"}`, the default,
leaves terminal output unchanged, and a cursor set by the application
keeps priority. `terminal_caret` replies with the current `mode`. Rust
uses `Session::set_terminal_caret` with `TerminalCaret::Follow`.

ABI 1.5 advertises `TERMITE_CAP_POINTER_BOUNDARIES` for the extended poll. Rust applications can use `Session::poll_interaction_with_pointer_boundaries`. An uncaptured move between hit regions returns a `leave` for the previous component followed by an `enter` for the new one. Each event contains a `component` with its `key` and mount `generation`. Repeated moves within one component and captured moves produce an empty array. Removing a hovered component, disabling mouse reports, or losing terminal focus clears the corresponding hover state.

ABI 1.6 advertises `TERMITE_CAP_FOCUS_EVENTS`. Rust applications can use `Session::poll_focus_events`. Each transition reports `blur` on the previous component and `descendant_blur` up its ancestor chain, followed by `focus` on the new component and `descendant_focus` up its chain. Events carry the receiving `component` with its key and mount generation. Ancestor events also carry the focused or blurred `descendant`. Moving a retained focused component between parents notifies ancestors that lost or gained it. Editing a suspended screen produces no active focus events. The session retains the latest 64 complete transitions.

ABI 1.79 adds click chains. Rust applications can use `Session::poll_click`, `Session::click_interval` and `Session::set_click_interval`. A click completes when a pointer button is pressed and released over the same mounted component, with the same application capture owner. Polling the release with `poll_interaction` records the click. Existing routed inputs and button activation are unchanged. Successive clicks continue one chain when they use the same button, component mount `generation`, and release cell, and each follows the previous click within the interval. The interval defaults to 500 ms on the session clock, and a click exactly at the interval continues the chain. A drag, a release with another button or away from the component, a press that no component owns, a capture change, removal of the component, disabled mouse reports, terminal blur and a screen change clear the chain. Pointer moves between clicks do not. Each screen tracks its own chain, and a modal only counts clicks inside its bounds. The session retains the latest 64 completed clicks.

ABI 1.102 adds opt-in component notifications. Rust applications can use `Session::set_component_notifications` and `Session::poll_component_notification`. `component_notifications` with `enabled: true` subscribes the current mount of a mounted `key`, and `enabled: false` ends the subscription without discarding notifications already queued. An unknown key is rejected. Each notification carries `kind` and a `component` with its `key` and mount `generation`. Show, hide and resize compare each painted frame with the last reported state, so changes between frames coalesce. A component is shown while it has a nonempty, visible allocation in the active screen, including when it is scrolled out of its viewport. `display: none`, `visibility: hidden`, maximizing another component and a zero allocation hide it. A `resize` carries `size`, the content size inside border and padding, and `virtual_size`, the scrollable extent. Both are `columns` and `rows`, and for a scroll region `size` is the viewport inside its scrollbars. The first frame after subscribing reports `show` and `resize` for a displayed component. A shown component reports `resize` only when either size differs from the last report. `capture` and `release` follow the application capture owner and the editor drag owner as each change happens, and a moved capture reports `release` before `capture`. Scrollbar drags are not component capture. Components on a suspended screen keep their last reported state. Unmounting discards the subscription and its queued notifications, and a remount starts unsubscribed. Polling refreshes the frame first. Existing focus, pointer boundary and click replies are unchanged. The session retains the latest 256 notifications.

Live sessions request mouse, bracketed paste, and focus reporting only when configured. The corresponding flags record which modes Termite enabled. Individual reports depend on the emulator. Key-phase support is probed, with ordinary press-only keyboard handling as the fallback. Termite restores acquired modes on exit. Headless sessions can simulate a limited transport by disabling flags. A captured pointer takes precedence over hit testing, and terminal focus loss, unmount, or a screen transition releases capture.

A shortcut binding has `shortcut` containing `key` and optional `modifiers`, plus `action`, `label`, optional `priority`, and optional `repeat`. Scopes are `"global"`, `"screen"`, and `{"component":2}`. Higher priority wins, and nearest scope breaks a tie. Only the winning binding can emit an action. Releases do not emit actions. Paste goes to the focused registered text recipient as one payload. Applications can use the same recipient for text editing.

ABI 1.103 adds keymaps. A binding can carry an optional `id`. `set_keymap` replaces the whole keymap in one step, for example `{"op":"set_keymap","keymap":{"ring":[{"key":{"function":2}}]}}`. Every registration whose `id` has an entry then responds only to the entry's chords, in any scope, and keeps its action, label, priority and repeat flag. Bindings without an entry keep their declared chord. `update_keymap` merges entries into the current keymap, and an empty `set_keymap` restores every declared chord. Entries may name identifiers that are registered later, and the keymap survives unmounts and screen changes. A remapped chord follows the usual priority and scope precedence across owners. Within one owner, a binding that keeps its declared chord loses that chord to a remapped binding that takes it. The reply lists those `shadowed` bindings. When two remapped bindings of one owner share a chord, the earlier registration wins. `key_hints`, footers and key panels report a remapped binding once per effective chord, carrying that chord. A rejected keymap leaves the previous one in place. Identifiers must not be blank, and each entry needs at least one chord without duplicates. Registering the same owner and declared chord again still replaces the earlier registration. Rust applications use `KeyBinding::with_id`, `Keymap::with_entry`, `Session::set_keymap`, `Session::update_keymap` and `Session::keymap`.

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
| `push_screen` | `name`, `screen`, `root`, optional `titles` | `null` |
| `replace_screen` | `name`, `root` | `null`. Can replace a suspended view |
| `pop_screen` | Optional modal `result` | `null` |
| `screen_stack` | None | Screen names from base to active |
| `add_screen_mode` | `name`, `root`, optional `titles` | `null`. Register an independent stack with a root screen named after the mode |
| `switch_screen_mode` | `name` | `null`. Restore that mode's stack and remembered focus |
| `remove_screen_mode` | `name` | `null`. Remove an inactive custom mode and unmount its saved stack |
| `active_screen_mode` | None | Active mode name |
| `screen_modes` | None | Registered mode names in sorted order |
| `poll_navigation` | None | One `suspended`, `resumed`, or `modal_result` event, or `null` |
| `maximize` | Component `key`, optional `container` | `maximized` key |
| `restore_maximized` | None | `restored` key, or `null` when nothing was maximized |
| `maximized` | None | Maximized key on the active screen, or `null` |
| `set_escape_to_restore` | `enabled` | `escape_to_restore` boolean |
| `escape_to_restore` | None | Whether Escape restores on the active screen |
| `show_overlay` | `id`, `overlay`, `bounds`, `text`, `style`, optional `owner` | `null` |
| `dismiss_overlay` | Overlay `id` | `removed` |
| `overlays` | None | Active overlays in paint order |
| `notify` | Optional `body`, `title`, `severity`, `timeout_ms`, and `owner` | Managed notification `id` |
| `dismiss_notification` | Notification `id` | `removed` |
| `clear_notifications` | None | `cleared` count |
| `notifications` | None | Unexpired notifications, oldest first, with `id`, `title`, `severity`, `owner`, and `remaining_ms` |
| `poll_notification` | None | One click-dismissed notification `id` with its inline `target`, or `null` |
| `tooltip_options` | Optional `delay_ms` and `max_width` | Effective `delay_ms` and `max_width` |
| `tooltip` | None | The automatic tooltip's `target`, `source`, `visible`, `bounds`, and `remaining` milliseconds, or `null` |
| `set_command_providers` | Ordered `providers` | `null` |
| `begin_command_query` | Search `text`, optional `mode` (ABI 1.105) | Query `ticket`, `text`, and requested `providers`, plus `mode` for a fuzzy query |
| `publish_commands` | `ticket`, `provider`, `entries` | `accepted`. False for a stale or cancelled ticket |
| `command_matches` | None | Ordered matches with provider and entry, plus `offsets` for a fuzzy query |
| `invoke_command` | `provider`, command `id` | One action event for an available match, or `null`. System entries add the details below |
| `cancel_command_query` | None | `cancelled` |
| `set_system_commands` | Optional `provider` and `quit_action` | `null` |
| `system_commands` | None | `provider` and `quit_action` |
| `set_help_panel` | `shown` | `null` |
| `help_panel` | None | `shown` for the active screen |

The `screen` value is `"screen"` or `{"modal":{"bounds":{"x":4,"y":1,"width":20,"height":4}}}`. A modal draws over the suspended frame while pointer targeting and focus traversal use the active view. Dismissing it restores the suspended view's last valid focus, with the first eligible control as fallback. Escape dismisses an unbound modal. Overlays use the same rectangle fields and a kind of `popover`, `tooltip`, or `notification`. Tooltips and notifications are input-transparent. A popover can route pointer input to its mounted owner.

Inline actions and links remain available to input beneath tooltips and
notifications. The `inspect_cell` reply can report an overlay glyph and the
underlying semantic target in the same cell. With terminal hyperlinks
enabled, OSC 8 sequences apply only to visible link glyphs.

ABI 1.82 adds managed, timed notifications beside the explicit
notification overlay. `notify` accepts a `body` given as plain text, an
array of attributed spans, or `{"markup":"..."}`. `severity` is
`information` (the default), `warning`, or `error`, and selects the theme's
`success`, `warning`, or `error` color for the accent bar and bold title.
Each notification expires `timeout_ms` after submission on the session
clock, five seconds by default. Expired notifications disappear during the
next poll or draw, so a live host or browser refresh removes them without
input. Notifications belong to the application, so screen pushes, pops,
and mode switches keep unexpired ones without extending their deadlines.
An `owner` ties one to that component's mount generation instead, and
unmounting or closing the owner's screen removes it. A zero timeout or an
unknown owner rejects the request.

Toasts stack from the lower-right corner of the frame, newest lowest, one
blank row apart and one column from the right edge. Each is half the
frame width minus two columns, at most 60 columns, with an accent bar and
one cell of padding. Bodies word-wrap. When the stack does not fit, the
newest whole toasts stay visible and the newest is clipped to the viewport
height. Toasts take no focus. Their cells consume pointer input, so the
scene beneath receives no hit, hover, or click there, even outside a
modal's bounds. A primary press and release on the same toast dismisses it
once. When both land on the same inline action or link, the release
reports that `action` outcome, and `poll_notification` reports the target.
Pointer capture keeps routing to its owner. `inspect_cell` adds a
`notification` field with the toast `id` and inline `target`. Rust exposes
`Session::notify`, `dismiss_notification`, `clear_notifications`,
`notifications`, `poll_notification`, `RenderedFrame::notification_at`, and a
thread-safe `NotificationSender` from `Session::notification_sender` that
delivers on the owner thread at the next poll or draw.
ABI 1.84 adds automatic hover tooltips alongside these explicit overlays. A node's optional `tooltip` field holds a literal string or styled spans, and the `tooltip` update property replaces or clears it. An uncaptured pointer move takes content from the hovered component or its nearest ancestor that has one. After a dwell on the session clock, 500 ms by default, the surface appears one row below the pointer. When the bottom edge would overflow, it appears above the pointer instead. If neither side fits, it is clamped to the active screen or modal bounds. Content is word-wrapped within `max_width`, 40 cells by default including one padding column on each side, and the available width. A move over another target or source restarts the dwell, and moves within the same target keep a visible surface in place. Leaving the content's path, capture, terminal blur, disabled mouse reports, any screen transition, removing or remounting the target or source, or clearing the source's content cancels a pending tooltip and removes a visible one. Resuming a screen does not restore it. Content updates and resizes repaint the visible surface on the next frame. Like explicit tooltips, the surface is input-transparent and stays out of layout and focus traversal. It uses the palette's `foreground` on `panel` when a theme palette is active, and black on white otherwise. Stylesheet rules apply only when their selector is a lone `Tooltip` type, optionally with `:dark`, `:light`, or `:inline`. Such rules can set `color`, `background`, `text-style`, and `underline-color`. Rust applications use `Node::with_tooltip`, `Property::Tooltip`, `Session::set_tooltip_options`, and `Session::tooltip`. Live hosts draw after the dwell elapses, for example after the `remaining` time reported by `tooltip`.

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
`Node::with_maximizable`.

ABI 1.106 adds Escape restoration and the `:maximized-view` selector
state. While a component is maximized, an Escape press or repeat without
modifiers restores the normal arrangement before key bindings, widgets
or modal dismissal see the key. The routed outcome is `updated`, and
focus is kept as with `restore_maximized`. `set_escape_to_restore` with
`enabled: false` leaves Escape to the active screen's bindings and
widgets instead. Each pushed screen, modal and mode starts with Escape
restoring and remembers its own choice while suspended. A modified
Escape, a key release, and Escape with nothing maximized behave as
before. Stylesheet rules and component queries can use `:maximized-view`,
which matches every node of a screen while that screen presents a
maximized component, so `Footer:maximized-view` styles the retained
footer. A suspended screen beneath a modal keeps its own state. Rust
exposes `Session::set_escape_to_restore` and
`Session::escape_to_restore`.

ABI 1.8 advertises `TERMITE_CAP_HELP_PANELS`. Mount a `key_panel` or `help_panel` node with a reserved `rows` count. Both automatically show the labeled bindings returned by `key_hints`, one per line. `help_panel` also shows the nearest nonempty `help` Markdown from the focused node or its ancestors. The panels follow focus and binding changes and clip to their available rows. Rust applications use `Chrome::KeyPanel`, `Chrome::HelpPanel`, and `Node::with_help`.

ABI 1.115 adds binding tables. Set `"table": true` on a `key_panel` or `help_panel` node to group the active bindings instead of listing one line per hint; panels without it keep the flat rendering. `register_binding` accepts the usual `binding` plus an optional `presentation` with `display` (chord text replacing the formatted shortcut), `description` (a string or attributed spans, defaulting to the label), plain `tooltip` text shown dim after the description, and `system` (dispatch normally, never listed). `availability` is `enabled` (the default), `listed`, or `hidden`. Unavailable registrations never dispatch, so a key press falls through to the next enabled binding on that key. A `listed` registration still wins discovery precedence, while a `hidden` one is skipped, which also removes it from `key_hints` and footers. Footers draw a listed winner in a muted color with no action target, so clicking it emits no action, and binding-table rows with `available` false are drawn dim. `set_binding_availability` changes the registration for one owner and declared shortcut without discarding its presentation or moving it. Registering the same owner and shortcut again with `bind_key` or `register_binding` replaces its metadata in place. `set_binding_heading` names the global, screen, or component namespace; screen and component headings belong to the mounted owner and are dropped with it.

The table walks the winning bindings in `key_hints` order, so a binding remapped by the keymap is listed under its effective chords. Each consecutive run of one owner starts a section with that owner's heading, or none. Within a section, bindings with the same action share one row that lists their distinct chord labels in order and uses the first alias's description and tooltip. A shared row is available, and drawn normally, when any of its chords dispatches. Rows with neither description nor tooltip are omitted. `binding_table` returns the same sections, each row with `action`, `keys`, plain `description`, nullable `tooltip`, and `available`. Headings render bold across the panel, chords occupy their own column measured in terminal cells (wide and combining graphemes included), and descriptions wrap beside it. When the chord column fills the panel width, chords clip and descriptions are omitted. The `key_hints` reply carries no availability, so a client drawing its own footer from it should read `binding_table` to tell which hints dispatch. When the rows exceed the panel, the table becomes a vertical scroll region with an automatic scrollbar: the wheel and scrollbar move it without changing focus, `scroll_state` reports its offset, and the offset is clamped when a resize or binding change shortens the table. In a `help_panel`, contextual help keeps at most half of the rows above the table. Rust applications use `Chrome::BindingTable`, `Session::register_binding` with `BindingRegistration`, `Session::set_binding_availability`, `Session::set_binding_heading`, and `Session::binding_table`.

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

ABI 1.105 adds an opt-in fuzzy matching mode. Set `mode` to `fuzzy` on `begin_command_query`. The default `terms` mode keeps the behavior above, and its replies are unchanged. A fuzzy query trims the text and matches it against labels only, ignoring case. An entry matches when every query character appears in its label in order, and other entries are excluded. Matches are ranked by descending score across all providers. Equal scores keep provider and entry order. The score follows the Textual 8.2.8 matcher, which favors contiguous runs, word starts and exact labels, but replies report the order rather than the number. Each fuzzy match has `offsets`, the character positions of the matched characters in the lowercase label, ready for highlighting. Matching compares whole grapheme clusters (ABI 1.143), so a combining mark never matches on its own and `e` does not match an accented `e`; the offsets then list every character of each matched cluster. An empty or blank fuzzy query keeps every published entry in provider and entry order with empty `offsets`, so providers can publish their discovery entries. Rust exposes `CommandMatchMode`, `Session::begin_command_query_with` and `fuzzy_match`. `mode` accepts only `terms` and `fuzzy`.

ABI 1.107 adds the opt-in system commands. `set_system_commands` with `"provider":true` registers the built-in `system` provider after the application providers. The session fills its entries when a query begins, so `begin_command_query` does not list it in `providers` and hosts never publish for it. While it is enabled, an application provider cannot be named `system`. Its entries carry action `0` and appear in label order: Keys, Maximize or Minimize, Quit, Screenshot and Theme, with the pinned Textual labels and descriptions. Maximize is offered when the focused component may be maximized, and Minimize replaces it while a component is maximized. Search uses the query's mode, like application entries. A fuzzy query ranks system entries together with application matches, and equal scores keep application matches first. Changing the configuration cancels the active query.

Invoking a system entry runs its session operation and replies with the routed event plus `system`, the command name:

| Command | Operation | Reply |
| --- | --- | --- |
| `keys` | Toggle the active screen's help panel | `{"kind":"updated","system":"keys","help_panel":true}` |
| `maximize` | `maximize` the focused component | `{"kind":"updated","system":"maximize","maximized":3}` |
| `minimize` | `restore_maximized` | `{"kind":"updated","system":"minimize","maximized":null}` |
| `quit` | Report the session quit outcome | `{"kind":"quit","system":"quit"}` |
| `screenshot` | Capture the current frame like `snapshot_svg` | `{"kind":"updated","system":"screenshot","svg":"<svg ...>"}` |
| `theme` | Start a theme query | `{"kind":"updated","system":"theme","query":{"ticket":10,"text":"","providers":[]}}` |
| `theme:<name>` | `switch_theme` | `{"kind":"updated","system":"theme","theme":"light"}` |

The Theme command starts a new query that offers one `theme:<name>` entry per registered theme, in name order. Later `begin_command_query` calls search the themes until a theme is chosen, the query is cancelled, or the screen changes. The host saves the screenshot SVG, because file delivery belongs to the host.

The help panel is per screen. It is docked to the right edge above the screen, takes a third of the width between 30 and 60 columns, and shows the focused component's contextual help followed by the winning key bindings. It does not take pointer input. `set_help_panel` shows or hides it directly.

`quit_action` names the application action that quits. When a winning binding invokes that action, the interrupt key (Ctrl+C) no longer quits. It shows the notification "Do you want to quit?" with the text "Press **Ctrl+q** to quit the app", using the first such binding's chord, and the routed outcome is `updated`. Without such a binding, Ctrl+C quits as before. An application binding on Ctrl+C still wins. The [system command replay](../tests/fixtures/system-commands.ndjson) covers each command through the six APIs.

The [shared replay](../tests/fixtures/workspace.ndjson) checks expected replies, styled snapshots, and routing through all six language APIs. The [consumer harness](../tests/verify-consumers.sh) also drives the live workspace on a pseudoterminal.
