# Dashboard document protocol

This page specifies the JSON scene protocol, also called the document
protocol: the requests every binding sends through `termite_runtime` to
build views, style them and drive widgets, timers, workers and motion.
Each section names the ABI minor version that added its operations.

Termite ABI 1.1 adds the `TERMITE_CAP_DASHBOARD_DOCUMENT` capability. Native Rust code can use the typed [dashboard example](../crates/termite/examples/dashboard.rs) or the `termite::document::execute` adapter. C uses the functions in [termite.h](../crates/termite-ffi/include/termite.h). C++, Python, Go, and Lua expose the same operation on their session wrappers.

## Send a request

A dashboard request is one UTF-8 JSON object. Call `termite_runtime` on the session's owner thread with the request bytes and length. Use `termite_runtime_reply` to query the required output size, then copy the last reply into a caller-owned buffer. Reading a reply again does not repeat the operation. Each request replaces the earlier reply. A failed ABI request returns its status and clears the available reply. A stylesheet parse failure instead returns a `diagnostic` with a byte offset and preserves the current rules.

Stylesheet rules accept comma-separated selector lists and nested blocks. Within `#dialog { … }`, a rule for `.item` targets descendants, `& > .item` targets direct children, and `&:focus` targets the dialog itself when focused. Each selector in a nested list expands under each enclosing selector. When several members of a list match the same node, the cascade uses the most specific match. Enclosing declarations precede nested rules in the cascade. Block comments are supported, and diagnostics use offsets in the original UTF-8 source.

The parser reports a diagnostic if the combined selector expressions exceed 8 MiB after expansion.

Define stylesheet variables at the top level with `$name: value;`. A newline can end a definition. Use `$name` in declaration values, including aliases such as `$size: $horizontal $vertical;`. A reference uses the latest preceding definition, or a registered runtime color token if there is no local definition. Runtime color references remain live, so a later token update changes the frame. Use `var(--name)` to reference a runtime color directly, including tokens registered after the stylesheet loads. Unknown dollar references produce a diagnostic at the reference and retain the current stylesheet. Variable substitutions share a separate 8 MiB expansion limit.

Stylesheets and component queries support `:focus`, `:blur`, `:focus-within`, `:hover`, `:disabled`, `:enabled`, `:empty`, `:inline`, `:ansi`, `:nocolor`, and, in ABI 1.106, `:maximized-view`. Focus-within matches the focused node and its ancestors. Empty matches nodes without displayed children, regardless of the node's text. A child with `visibility: hidden` still counts, while `display: none` and inactive panes exclude children. Hover follows the last uncaptured pointer move and clears when mouse reports are disabled, the terminal loses focus, or the target unmounts. Inline matches sessions configured with the inline terminal viewport, including while that terminal is suspended. `:ansi` and `:nocolor` follow the [color policy](#terminal-color-policies). `:maximized-view` matches while the screen presents a [maximized component](workspace-protocol.md#navigation-and-command-discovery). A state change reruns layout when a matching stylesheet rule can change scrollbar geometry.

`:can-focus` matches controls with built-in focus support, explicit scroll containers, and custom nodes registered as text recipients. A disabled button still matches `:can-focus:disabled`. Use `:focus` to query the current focus owner.

For a checkbox or switch, the single item's disabled flag sets the
control's `:disabled` and `:enabled` state. A disabled toggle still matches
`:can-focus` and stays out of keyboard focus traversal. In a group, each
item's disabled flag controls that item's availability.

Use `:first-child`, `:last-child`, `:first-of-type`, `:last-of-type`, `:odd`, and `:even` for sibling matching in stylesheets and queries. Positions start at one. First and last selectors use the displayed child order, and type selectors compare Termite component kinds. Parity counts displayed, visible children. A displayed child with `visibility: hidden` matches `:even` without advancing that count. A child with `display: none` is excluded from structural matches. An unparented root is first, last, and odd. Inactive pane roots are skipped when counting siblings and can still be returned by a query for `:even`.

Use integers for IDs and action values. Native components and tickets use unsigned 64-bit integers. Encode them without rounding when using intermediate JSON tooling. A request may contain up to 1 MiB of input, and the parser enforces a nesting limit.

| Operation | Request fields besides `op` | Reply |
| --- | --- | --- |
| `submit` | `root` | `lifecycle` array. Each entry has `event` and `component` |
| `query` | `selector`, optional `parent` key and `children_only` | `keys` in tree order |
| `query_one` | `selector`, optional `parent` key, `expect_kind`, and `optional` | First matching `component` in breadth-first order, or `null` inside the reply when allowed |
| `update` | `changes` | Changed `keys` and `invalidation` of `none`, `paint`, or `layout` |
| `stylesheet` | `css` | `null` or `diagnostic` with `offset` and `message` |
| `theme` | `theme` with `text`, `button`, `focused_button`, and `disabled_button` styles | `null` |
| `register_theme` | `name`, `appearance` of `light` or `dark`, `styles` in the same format as the `theme` operation, optional `tokens` map | `null` |
| `switch_theme` | `name` of a built-in or registered palette | `null` |
| `theme_names` |  | `names` of the registered palettes (`dark`, `light` and custom ones) in sorted order |
| `theme_state` |  | Current `name`, `appearance`, `styles`, and effective `tokens` |
| `theme_contrast` | `theme` name of a built-in or registered palette, optional `level` (`aa` default, or `aaa`) | ABI 1.139. `theme`, `level`, `pass`, every checked pair and the severity `separation` ([contrast checks](#contrast-checks)) |
| `contrast_audit` | optional `level` (`aa` default, or `aaa`) | ABI 1.139. `level`, `pass`, low-contrast `findings` and `unknown` runs of the arranged frame ([contrast checks](#contrast-checks)) |
| `syntax_catalog` |  | ABI 1.119. `available`, installed `grammars` with `name`, `abi`, `packaged` and `packaged_query`, and sorted `themes` and `profiles`. See [editor syntax profiles](#editor-syntax-profiles) |
| `define_syntax_theme` | `name`, `styles` mapping capture names to style fields | `null` |
| `define_syntax_profile` | `name`, `grammar`, `theme`, optional `query` source | `null` |
| `remove_syntax_profile`, `remove_syntax_theme`, `remove_syntax_grammar` | `name` | `null` |
| `token` | `name` without leading dashes, `color`, optional `fallback` (ABI 1.137) | `null`. A fallback token sits below the selected palette ([theme palettes](#theme-palettes)) |
| `color_depth` | `depth` of `true_color`, `indexed`, or `monochrome` | `null` |
| `color_policy` | Optional `palette` of `native` or `rgb`, `no_color` of `true`, `false`, or `"environment"`, and `ansi_palette` | Applied [color policy](#terminal-color-policies) state |
| `color_policy_state` | None | Current color policy state |
| `text_width` | Optional `profile` of `unicode`, `grapheme`, `codepoints` or `fallback`, `ambiguous` of `narrow` or `wide`, `overrides` mapping cluster classes to cells or `"codepoints"`, `probe`, `probe_timeout_ms` and `resync` | Applied [text width](#text-width) state (ABI 1.142) |
| `text_width_state` | None | Current text width state (ABI 1.142) |
| `set_bidi` | `mode` of `off`, `on`, or `auto` | Applied [bidi](#bidirectional-text) state (ABI 1.145) |
| `bidi` | None | Current bidi state (ABI 1.145) |
| `advance_clock` | `millis` | `null`. Headless sessions only |
| `wall_time` |  | `time` as `YYYY-MM-DDTHH:MM:SS±HH:MM` and its `zone` abbreviation |
| `set_wall_time` | `time` as `YYYY-MM-DDTHH:MM:SS±HH:MM` | `null`. Headless sessions only |
| `timer` | `owner` node key, `delay_ms`, `action`, optional `repeat_ms`, `ticks`, `paused`, `missed_ticks`, and `name` | `ticket` |
| `timer_state` | `ticket` | Pending timer details or `null` |
| `control_timer` | `ticket`, and `control` of `pause`, `resume`, `continue` (ABI 1.148), or `reset` | `changed` |
| `begin_worker` | `owner` node key, optional `group`, `exclusive`, `deferred`, and `notify` | `ticket` |
| `start_worker` | `ticket` | `started` |
| `worker_state` | `ticket` | Active worker state or `null` |
| `poll_worker_state` | None | One worker state transition or `null` |
| `workers` | None | Active `workers` in ticket order, each with `ticket`, `owner` identity, and `group` |
| `worker_progress` | `ticket` | `completed_steps`, `total_steps`, and `percent`, or `null` |
| `update_worker_progress` | Host worker `ticket`, optional `advance` and `total` | `accepted` |
| `cancel_workers` | `owner` node key and optional `group` | Cancelled `tickets` in ticket order |
| `finish_worker` | `ticket`, and `outcome` of `{"kind":"completed","value":42}` or `{"kind":"failed","message":"reason"}` | `accepted`. False means that ticket can no longer publish |
| `cancel_task` | `ticket` | `cancelled` |
| `poll_runtime` | Optional `timer_details` | One timer, worker or scroll completion event, or `null` |
| `input` | `input` object with `kind` and its fields | `null`. Headless sessions only |
| `poll` | `timeout_ms` | One input event |
| `draw` | None | `snapshot`, `geometry`, `components`, and `focus` |
| `snapshot_text` | None | `version` (`1`) and `text`, the current frame as [snapshot text](#snapshot-testing) (ABI 1.127) |
| `frame_state` | None | `columns`, `rows`, the application `cursor` and the focused field or editor `caret` cell (`column`, `row`, `width`), each or null ([committed text and composition](workspace-protocol.md#committed-text-and-composition), ABI 1.144) |
| `snapshot_diff` | `expected`, optional `actual` and `name` | `equal`, `differing_cells`, the readable `diff`, and the HTML `report` (ABI 1.127) |
| `feature_capabilities` | None | `features`, the sorted names of the supported [document features](#discover-document-features) |
| `append_chart_points` | `key` of a chart presentation, `dataset` index or legend name, `points` with `x` and `y` | `length` and `dropped` ([live series](#live-series), ABI 1.132) |
| `append_sparkline_samples` | `key` of a sparkline presentation, `samples`, optional `capacity` | `length` and `dropped` ([live series](#live-series), ABI 1.132) |
| `set_big_text` | `key` of a `big_text` node and `text` | `changed` ([big-digit text](#big-digit-text), ABI 1.132) |
| `set_chart_view` | `key`, optional `view` with any of `x_min`, `x_max`, `y_min` and `y_max`, or `null` | `changed` and the applied `view` of an [interactive chart](#interactive-charts) (ABI 1.133) |
| `post` | `tag` (unsigned 64-bit) and optional UTF-8 `payload` of at most 1 MiB | `null`. Queues a message as a cross-thread post would ([event loop](#event-loop), ABI 1.136) |
| `poll_posted` | None | The oldest posted message as `tag` and optional `payload`, or `null` ([event loop](#event-loop), ABI 1.136) |
| `wake` | None | `null`. The next poll returns at once ([event loop](#event-loop), ABI 1.136) |
| `next_deadline` | None | `deadline_ms`, the milliseconds (rounded up) until the session needs servicing, or `null` ([event loop](#event-loop), ABI 1.136) |

### Naming

New operations follow one naming rule, so a client can guess what an
operation does from its name:

- `x` reads a value or a state, such as `input_modes` or `keymap`;
- `set_x` writes one, such as `set_keymap` or `set_click_interval`;
- `x_state` reports the state of one component key, such as
  `scroll_state` or `widget_state`;
- `poll_x` drains a queue and replies `null` when it is empty, such as
  `poll_click` or `poll_posted`;
- an option is a field of an existing operation, not a new operation.

A few operations predate the rule and keep their names for the life of
ABI 1: `color_depth`, `color_policy`, `text_width` and `theme` write a
setting without a `set_` prefix, and `poll_interaction_with_pointer_boundaries`
is an option spelled as an operation.

## What ABI 1 freezes

Termite 1.0 continues ABI 1. Everything below keeps its meaning for every
ABI 1.N library, and a new minor only adds. ABI 2 is not planned for the
1.x releases.

**The C ABI** ([termite.h](../crates/termite-ffi/include/termite.h)):

- the exported functions, their signatures and the platform's default C
  calling convention;
- the layouts of `TermiteNode`, `TermiteStyle` and `TermiteEvent`;
- status codes 0 to 11. Codes 12 to 255 are reserved. A function returns
  only codes that existed in the ABI minor that added it, so a code added
  in ABI 1.N comes only from functions and operations added in 1.N or
  later. Treat any other nonzero code as a failure;
- capability mask bits 0 to 62, which cover the features of ABI 1.1 to
  1.63. The mask is complete: bit 63 is reserved and always zero, and no
  bit is added. Later features have a name in
  [`feature_capabilities`](#discover-document-features);
- the `TERMITE_LOOP_*` bits of `termite_event_loop_features`;
- the handle, waker, thread-ownership and reply-lifetime rules;
- the `status`, `kind` and `op` of a
  [`termite_last_error`](#error-details) detail, and each kind's meaning;
- the formats with their own version: the `termite_snapshot` encoding,
  the attributed snapshot, snapshot text version 1 and the transport
  options document version 1;
- the `TERMITE_ABI_MAJOR` and `TERMITE_ABI_MINOR` macros, which give the
  version the header describes. Compare them with `termite_abi_version()`
  at run time, because the loaded library can be older or newer.

**The scene protocol:**

- every operation name, request field, enum value and reply key that a
  release has documented, and each `feature_capabilities` name with its
  first ABI minor;
- whether an existing reply key is omitted or `null` in a given state;
- replies may gain keys in a later minor. A client ignores reply keys it
  does not know, and does not depend on the order or the number of keys
  in a reply;
- request keys an operation does not define are rejected. Since Termite
  0.7 this holds everywhere: on operations that take no fields (such as
  `{"op":"draw","extra":1}`), on the kinds of the legacy `input`
  operation, and on scene nodes, where a misspelled field such as
  `"toltip"` fails the `submit`. Termite 0.6 ignored those keys and, from
  ABI 1.149, logged them as a `protocol` inspector event; 0.7 no longer
  records that event. The shared fixture `tests/fixtures/unknown-fields.ndjson`
  replays the rejected requests through every language;
- the descriptive defaults `radio_mode: "commit_on_move"` and
  `value_policy: "sticky"`. ABI 1.149 added these names, and `widget_state`
  reports the mode of every radio and the policy of every select. Termite
  0.7 removed the old value `legacy` for both.

**Not frozen:** error message text, the order of keys in a reply, the
browser inspector's `{"ok": ...}`/`{"error": ...}` envelope, which is
internal to `termite-web`, and the inspector's records (the `devtools_*`
replies and events), which are declared unstable. The browser transport's
version 1 message protocol (`connect`, `input`, `refresh`, `preferences`,
`accessibility_action` and `disconnect`) is frozen like the other
versioned formats: an incompatible change would add version 2 beside it.

### Legacy surface

The basic view of ABI 1.0 is labeled legacy and frozen, not deprecated:
it works and is tested for the life of ABI 1, but it never gains fields,
kinds or values. New code uses the replacements.

| Legacy | Use instead |
| --- | --- |
| `termite_submit` and the `TermiteNode` tree | the `submit` operation through `termite_runtime` |
| `termite_inject` and the `input` operation | `inject_interaction` |
| `termite_poll` and the `poll` operation | `poll_interaction`, or `poll_interaction_with_pointer_boundaries` for hover enter and leave |
| `termite_snapshot` | `termite_snapshot_attributed` or `snapshot_text` |
| the `chart` field | the `presentation` object (ABI 1.99) |
| the `theme` operation | `register_theme` and `switch_theme` |

## Event loop

ABI 1.136 lets other threads and external event loops drive a session.
The [async and event-loop guide](async.md) covers the model, the Rust
futures and the language wrappers; this section lists the protocol and C
surface.

- `post` queues a message with an opaque `tag` and an optional UTF-8
  `payload`, exactly like `termite_post` from another thread. Messages
  from one thread arrive in the order that thread posted them. The queue
  holds 65,536 unread messages; a full queue reports
  `TERMITE_QUEUE_FULL` from `termite_post` and an invalid argument from
  the operation.
- `poll_posted` returns the oldest message once, as
  `{"tag": 7, "payload": "…"}` (no `payload` key when the post had none),
  or `null`.
- `wake` makes the next poll return at once, like `termite_wake`. Wakes
  coalesce, and a poll that reports idle consumes the pending wake.
- `next_deadline` replies `{"deadline_ms": n}` or
  `{"deadline_ms": null}`. Zero means input, a posted message, a wake or a
  runtime result is pending; otherwise it is the time until the next
  timer, animation frame (16 ms while motion runs), toast expiry, tooltip
  reveal or live clock repaint. Headless sessions count on their manual
  clock, so the value is how far `advance_clock` must move.

After the session receives a post or a wake, or after `termite_waker`,
a blocking `poll`, `poll_interaction` or `termite_poll` also returns
early (idle) when another thread wakes or posts, or a worker finishes.
Without them, polls behave exactly as before.

| C function | Thread | Purpose |
| --- | --- | --- |
| `termite_event_loop_features()` | Any | `TERMITE_LOOP_WAKE`, `_POST`, `_WAIT_FD` (Unix), `_WAIT_HANDLE` (Windows) and `_NEXT_DEADLINE` bits |
| `termite_waker(handle, &waker)` | Owner | Enables wakeups and writes the session's waker id. It is valid until `termite_close` |
| `termite_wake(waker)` | Any | Interrupts a blocking poll and readies the wait handle. `TERMITE_INVALID_HANDLE` after close |
| `termite_post(waker, tag, payload, length)` | Any | Queues a message. `payload` is `NULL` with length 0, or UTF-8 copied before the call returns |
| `termite_wait_handle(handle, &intptr)` | Owner | The OS readiness handle: a file descriptor on Unix, an event `HANDLE` on Windows |
| `termite_next_deadline_ms(handle, &ms)` | Owner | The `next_deadline` value, or -1 for none |

The wait handle is level-triggered: it stays ready while work is pending.
After it becomes ready, call the non-blocking polls until each reports
nothing (`poll_posted` until `null`, `poll` or `poll_interaction` with
`timeout_ms: 0` until idle, and `poll_runtime` until `null`); the idle
polls re-arm it. Spurious readiness is allowed. The session owns the
handle, so never read, reset or close it, and stop waiting on it after
the session closes. Live sessions start one helper thread that watches
the terminal input, resize signals and the deadline.

The [event-loop fixture](../tests/fixtures/event-loop.ndjson) replays
these operations through all six APIs. Its two 20-second polls return at
once because a post and a wake are pending.

## Error details

ABI 1.150 (feature name `error_details`) explains a failed call. A status
code says only that a request was rejected; `termite_last_error` says why.
It copies one UTF-8 JSON object with the same two-pass buffer contract as
`termite_runtime_reply`: query the size with `output = NULL` and
`capacity = 0`, then copy into a buffer of that size.

```json
{"status":1,"kind":"invalid_request","op":"submit","message":"unknown variant `lable`, expected one of ..."}
```

| C function | Thread | Reports |
| --- | --- | --- |
| `termite_last_error(handle, output, capacity, required)` | Owner | The last call on the session other than `termite_last_error` |
| `termite_last_error(0, output, capacity, required)` | Any | The calling thread's last `termite_open`, `termite_open_with_options` or `termite_close` |

- Each reported call replaces the detail: a failure records it and a
  success clears it, so after a successful call `required` is 0 and
  nothing is written. Read it right after the failed call. Reading does
  not change it.
- Calls from a thread that does not own the session, calls with a handle
  no session has, and `termite_wake` and `termite_post` record nothing;
  their status says all there is. `termite_close` reports on handle 0,
  because it releases the handle even when it fails.
- A session that is close-only after `TERMITE_PANIC` still reports the
  panic, and then `kind: "closed"` for each later call.
- The function returns `TERMITE_OK`, `TERMITE_INVALID_ARGUMENT` (a null
  `required`, or a null `output` with a nonzero capacity),
  `TERMITE_INVALID_HANDLE`, `TERMITE_WRONG_THREAD` or
  `TERMITE_BUFFER_TOO_SMALL`.

`status` is the code the call returned. `op` is the operation of a failed
`termite_runtime` request when the request names one, otherwise the C
function, such as `termite_draw`. `kind` names the cause:

| Kind | Cause |
| --- | --- |
| `invalid_request` | the request or options document is not valid JSON, or does not match the protocol (an unknown operation, node kind or field, a bad value) |
| `invalid_markup`, `invalid_color`, `invalid_pattern` | markup text, a color code or a log highlight pattern in the request |
| `invalid_view`, `invalid_style`, `invalid_theme`, `invalid_size`, `invalid_task`, `invalid_motion`, `invalid_focus`, `invalid_screen`, `invalid_command`, `invalid_keymap`, `invalid_breakpoints`, `invalid_reactive`, `invalid_syntax`, `invalid_image`, `worker_limit`, `not_headless`, `terminal_in_use`, `no_terminal`, `io`, `unsupported_operation` | the runtime rejected the operation; each is the snake_case name of a `termite::Error` variant |
| `invalid_argument`, `invalid_handle`, `buffer_too_small`, `invalid_utf8`, `unsupported`, `panic`, `closed`, `terminal_error`, `queue_full` | an argument the C function checks, or the status itself when there is no more to say; `panic` carries the panic message |

`status`, `kind` and `op` are frozen, and a later minor may add kinds:
treat an unknown kind like its status. The message text is not frozen,
and a later minor may add keys.

The bindings read the detail after every failed session call, so their
errors explain themselves: Python sets `TermiteError.details` and
`message`, Go returns a `*termite.ErrorDetail` that wraps the
`termite.Error` code, C++ fills `termite::Error::op`, `detail` and
`what()`, and Lua adds `op` and `detail` to the error table and its
`message`. A rejected request reads `Termite error 1 (invalid argument)
in submit: unknown variant ...` in every language.

## Discover document features

ABI 1.100 adds the read-only `feature_capabilities` operation. It replies
with `features`, a sorted list of stable lowercase names. The shared
runtime owns the list, so every language and every session reports the
same names, including sessions served to a browser. The list does not
depend on the backend, viewport or terminal. Use `transport_capabilities`
and `backend_profiles` for options that depend on the active backend. The
operation takes no other fields, and extra fields are rejected.

The list contains each name of the ABI 1 capability mask, written in
lowercase without the `TERMITE_CAP_` prefix. For example,
`TERMITE_CAP_LINE_GAUGE` is listed as `line_gauge`. The mask keeps its
values, so older consumers can continue to negotiate those bits. A
feature added without a mask bit is listed by name only. The table gives
each such name and the ABI minor that first supported it.

| Name | First ABI | Covers |
| --- | --- | --- |
| `screen_titles` | 1.64 | `set_screen_titles` and `screen_titles` |
| `footer_scrolling` | 1.65 | horizontal footer scrolling by wheel |
| `header_options` | 1.66 | header `options` with `tall` and `expand_on_click` |
| `footer_animated_scroll` | 1.67 | footer `options.animated_scroll` |
| `footer_compact_hints` | 1.68 | footer `compact` and `deduplicate_actions` |
| `header_actions` | 1.69 | the header `action` |
| `footer_groups` | 1.70 | footer `options.groups` objects |
| `footer_palette_hint` | 1.71 | footer `options.palette` |
| `paragraph_trimming` | 1.72 | `trim_wrap` on `rich_text` |
| `editor_tab_width` | 1.72 | editor literal tabs and `options.tab_width` |
| `chart_marker_modes` | 1.72 | chart `marker_modes` |
| `collapsible_symbols` | 1.73 | `collapsible_symbols` of collapsible panes |
| `switcher_empty_selection` | 1.74 | `allow_empty_selection` of switcher panes |
| `option_list_paging` | 1.75 | Home, End and paging in option lists |
| `choice_indicator_position` | 1.76 | `button_first` on checkbox and radio controls |
| `tree_navigation` | 1.77 | tree Space toggling, paging and Shift navigation |
| `select_presentation` | 1.78 | `select` `presentation` and its options |
| `click_chains` | 1.79 | click chains, `poll_click` and the click interval |
| `screen_maximize` | 1.80 | `maximize`, `restore_maximized` and `maximizable` |
| `incremental_markdown` | 1.81 | `append_markdown` |
| `notifications` | 1.82 | managed, timed `notify` notifications |
| `selectable_text` | 1.83 | `selectable` text nodes |
| `tooltips` | 1.84 | node `tooltip` and hover tooltips |
| `output_subscriptions` | 1.85 | `subscribe_output` |
| `transport_effects` | 1.86 | clipboard export, `copy_to_clipboard` and `bell` |
| `aligned_reveal` | 1.87 | reveal `align` and timed scrolling |
| `template_placeholders` | 1.88 | positional template field placeholders |
| `template_groups` | 1.89 | template field group commands |
| `completion_providers` | 1.90 | host completion providers |
| `color_policy` | 1.91 | `color_policy` |
| `footer_key_styles` | 1.92 | footer `key_style` and `description_style` |
| `header_title_styles` | 1.92 | header `title_style` and `subtitle_style` |
| `radio_modes` | 1.93 | `radio_mode` on radio choices |
| `oriented_rules` | 1.94 | rule `orientation` and `stroke` |
| `formatted_digits` | 1.94 | formatted `digits` and `selectable` digits |
| `header_clock` | 1.95 | the header `clock` |
| `tree_sibling_expansion` | 1.96 | Shift+Space sibling expansion in trees |
| `tab_strip_track` | 1.97 | `tab_strip.track` |
| `chart_bucket_summary` | 1.98 | chart `presentation.summary` |
| `chart_presentation` | 1.99 | the chart `presentation` object |
| `progress_bar` | 1.101 | the `progress_bar` presentation |
| `component_notifications` | 1.102 | component notifications |
| `keymaps` | 1.103 | binding `id`, `set_keymap` and `keymap` |
| `mount_modes` | 1.104 | node `mount`: `immediate`, `deferred` or `staged` |
| `fuzzy_command_search` | 1.105 | the `fuzzy` command query mode |
| `maximize_escape` | 1.106 | Escape restoration and `:maximized-view` |
| `system_commands` | 1.107 | `set_system_commands` |
| `item_grids` | 1.108 | `item_grid` rows and columns |
| `breakpoint_classes` | 1.109 | `set_breakpoints` classes |
| `screen_selection` | 1.110 | `set_screen_selection` and `screen_selection` |
| `editor_cursor_decorations` | 1.111 | editor cursor line, column and bracket decorations |
| `styled_labels` | 1.112 | `styled_label` and `styled_prompt` |
| `loading_indicators` | 1.113 | `loading_indicator` and node `loading` |
| `style_transitions` | 1.114 | stylesheet `transition` |
| `binding_tables` | 1.115 | `table` on key and help panels |
| `structured_list_items` | 1.116 | structured `list` items |
| `anchor_scroll` | 1.117 | `anchor_scroll` |
| `widget_parts` | 1.118 | widget part properties |
| `option_separators` | 1.118 | option `separator` items |
| `syntax_highlighting` | 1.119 | grammar syntax highlighting and `syntax_catalog` |
| `input_restrictions` | 1.120 | field `restrict` |
| `markdown_parts` | 1.121 | Markdown parts on static `markdown` nodes |
| `tree_expanded_keys` | 1.122 | tree `expanded` |
| `syntax_token_parts` | 1.123 | editor `syntax-*` token parts |
| `cursor_parts` | 1.124 | tab, tree and table cursor parts |
| `suggestion_menus` | 1.125 | field suggestion menus |
| `focusable_containers` | 1.126 | container `focusable` |
| `snapshot_testing` | 1.127 | `snapshot_text` and `snapshot_diff` |
| `live_inspector` | 1.128 | the `devtools_*` operations |
| `images` | 1.129 | the `image` node |
| `split_panes` | 1.130 | the `split` node |
| `bar_charts` | 1.131 | `bar_chart`, `histogram` and `heatmap` |
| `live_series` | 1.132 | `append_chart_points` and `append_sparkline_samples` |
| `big_text` | 1.132 | `big_text` and `set_big_text` |
| `interactive_charts` | 1.133 | interactive charts and `set_chart_view` |
| `chart_annotations` | 1.134 | axis scales, value ticks and annotations |
| `candlestick_charts` | 1.135 | `candlestick` and `box_plot` datasets |
| `pie_charts` | 1.135 | the `pie` chart |
| `event_loop` | 1.136 | `post`, `poll_posted`, wakers and deadlines |
| `fallback_tokens` | 1.137 | `fallback` on `token` |
| `custom_widgets` | 1.138 | the `custom` node |
| `contrast_checks` | 1.139 | `theme_contrast`, `contrast_audit` and accessible palettes |
| `accessibility_tree` | 1.140 | `accessibility_tree` and node `accessible` |
| `text_input` | 1.141 | the `text` interaction input |
| `input_composition` | 1.141 | `compose`, `preedit` and the terminal caret |
| `text_width_probe` | 1.142 | the text width probe |
| `text_width_profiles` | 1.142 | text width profiles |
| `cluster_editing` | 1.143 | cluster and column units in editor state, `word_movement` |
| `frame_caret` | 1.144 | `frame_state` and the frame caret |
| `bidi_text` | 1.145 | bidirectional text |
| `screen_reader_mode` | 1.146 | the screen-reader mode |
| `unicode_line_breaks` | 1.147 | `text-wrap: unicode` |
| `timer_continue` | 1.148 | the `continue` timer control |
| `choice_mode_names` | 1.149 | `commit_on_move`, `sticky` and the default modes in `widget_state` |
| `protocol_warnings` | 1.149 | the `protocol` inspector event for ignored request keys (no longer recorded since 0.7, which rejects them) |
| `error_details` | 1.150 | `termite_last_error` and the error details of every binding |

Every user-visible feature since ABI 1.64 has a name, so a client can
test for it by name instead of comparing ABI minors; ABI 1.100 added the
operation itself. The names for ABI 1.64 to 1.140 were added in ABI
1.149 and report the minor that first shipped each feature, so a library
from ABI 1.100 to 1.148 supports these features without listing their
names: compare the ABI minor with the table there. A name is never
removed or renamed within ABI 1, and `tests/verify_docs.py` fails when a
page introduces an ABI minor that has no name here.

`text_input` covers the `text` interaction input, and
`input_composition` covers the `compose` input, the `preedit` part and
the `terminal_caret` and `set_terminal_caret` operations; the
[workspace protocol](workspace-protocol.md#committed-text-and-composition)
describes them. `frame_caret` covers the `frame_state` operation, the
`caret` key of browser and WebAssembly frames and the editor
`widget_state` `preedit`. `screen_reader_mode` covers the `accessibility` open option
and the `screen_reader` and `screen_reader_transcript` operations of the
[screen-reader mode](#screen-reader-mode). `timer_continue` covers the
`continue` value of `control_timer`, described with the timer
controls below.

A library older than ABI 1.100 rejects the operation as an unknown
request and reports an invalid argument. Check `termite_abi_version`
before you send the request. With an older library, test the capability
mask for legacy names and compare the ABI minor with the table for the
other names. Native Rust code can read the same catalog from
`termite::document::feature_capabilities`, `LEGACY_FEATURES` and
`NAMED_FEATURES`.

ABI 1.46 advertises `TERMITE_CAP_COMPONENT_QUERIES`. Both query
operations accept comma-separated selectors. Each matching component
appears once. Supplying a parent limits results to descendants. With
`children_only: true`, `query` selects immediate children of the
supplied parent or of the root when omitted. A missing parent is an
error. `query_one` reports an error on no match unless `optional` is
true. If the first match differs from `expect_kind`, the request
reports an error. Successful lookups report the current mount generation.

For host workers, start a ticket before scheduling background work and call `finish_worker` on the session owner after receiving the result. The runtime cancels outstanding tickets when their owner unmounts or an exclusive job replaces them. Timer events return `kind: "timer"`, `ticket`, `owner`, `generation`, and `action`. Worker events return `kind: "worker"`, the same identity fields, and an `outcome` of `completed`, `failed`, or `cancelled`. Native Rust additionally supports `Session::spawn_worker` with cooperative cancellation.

ABI 1.22 advertises `TERMITE_CAP_TIMER_CONTROL`. An interval can set a
positive `ticks` limit on delivered events. With no limit, a timer with
`repeat_ms` repeats until cancelled. A timer created with `paused: true`
starts its initial delay on first resume. Pausing an already scheduled
timer holds its next event until resume. If it is overdue, the next poll
delivers one event and schedules any repeat from that poll. Reset starts
the initial delay again and restores the original tick limit. Paused timers
remain bound to the same mounted owner and are removed on unmount. Rust
exposes the same behavior through `Session::schedule_timer_with` and
`TimerOptions`, and `Session::control_timer`.

ABI 1.47 advertises `TERMITE_CAP_TIMER_MISSED_TICKS`. The `timer`
request accepts an optional `missed_ticks` policy for repeating timers.

- `coalesce` is the default. It delivers one overdue tick and schedules
  the next interval from the current clock time.
- `skip` delivers the newest due slot and keeps the original interval
  schedule. Older skipped slots count toward a finite `ticks` limit.
- `catch_up` preserves every scheduled tick. Poll repeatedly to receive
  overdue ticks in deadline order, with ticket order breaking ties.

One-shot timers deliver once when due. Pause and resume retain a
scheduled deadline. Reset restores the initial delay and tick limit.
Rust exposes these policies through `TimerOptions::with_missed_ticks` and
`Session::schedule_timer_with`.

`resume` restores the deadline saved at the pause, so after a pause
longer than the time that was left, the next tick is due at once. ABI
1.148, advertised as `timer_continue`, adds the `continue` control. It
restarts a paused timer with its saved deadline moved later by the time
the timer spent paused, so the timer continues the time it had left: a
10 ms interval paused 4 ms after it was scheduled ticks 6 ms after
`continue`, however long the pause lasted. A timer that was already
overdue when it was paused stays overdue. A timer created with
`paused: true` has no saved deadline, so `continue` starts its initial
delay, like `resume`. On a timer that is not paused, `continue` reports
`changed: false`.

```json
{"op": "control_timer", "ticket": 1, "control": "continue"}
```

A library older than ABI 1.148 rejects `continue` as an invalid
argument. Rust exposes it as `TimerControl::Continue`.

ABI 1.48 advertises `TERMITE_CAP_TIMER_DIAGNOSTICS`. A timer may have
an optional `name`. Use `timer_state` to inspect its owner and generation,
pause state, stored deadline, missed-tick policy, delivered count,
skipped slots, and remaining budget. The query leaves scheduling alone.
An initially paused timer has no deadline until its first resume.
Unbounded intervals report `remaining: null`; finished, cancelled, and
unmounted timers return `null`. Reset restarts the counters.

Set `timer_details: true` when polling to include a `timer` object on
timer events. It reports the scheduled `deadline`, the `observed` time
at delivery, and the counters after that delivery. Both times are
relative to the session clock and encoded as `{secs, nanos}`.
The skipped counter covers slots discarded by the `skip` policy.
Rust exposes these details with `Session::timer_info` and
`Session::poll_runtime_with_timer_tick`.

ABI 1.23 advertises `TERMITE_CAP_WORKER_GROUPS`. By default, supplying a
group to `begin_worker` replaces pending work in that group for the same
mounted owner. Set `exclusive: false` to run several workers in one
group. Set `exclusive: true` without a group to replace that owner's
unnamed workers. `cancel_workers` cancels the specified owner's members
of a group, or all its workers when the group is omitted. Timers use
`cancel_task`. Each cancelled ticket still produces a runtime outcome,
and late results cannot publish. Hosts handle cancellation of their
underlying jobs. Native Rust exposes the same controls through
`WorkerOptions`, `Session::workers`, and `Session::cancel_workers`.

ABI 1.49 advertises `TERMITE_CAP_WORKER_STATES`. Host workers start
as running by default. Pass `deferred: true` to register a pending
worker and call `start_worker` when the host begins it. Pending workers
accept cancellation. Progress updates and completion require a running
worker. Pass `notify: true` to queue changes in order for
`poll_worker_state`. Events carry the ticket, owner key and generation,
group, and state. States are `pending`, `running`, `success`, `error`,
and `cancelled`. Terminal outcomes are also available through
`poll_runtime`. Worker lookup returns active tickets. Unmount discards
queued non-cancellation notifications for that generation.

ABI 1.24 advertises `TERMITE_CAP_WORKER_PROGRESS`. An update may add
completed steps with `advance` and set the total in the same operation.
Use `{"kind":"known","steps":80}` for a known total or
`{"kind":"indeterminate"}` to clear it. Completed steps saturate at the
maximum unsigned 64-bit value. The percentage is capped at 100 and is
zero for unknown or zero totals. The session reads progress while the
worker is active. Cancelled, replaced, or finished tickets reject later
updates. Progress reports do not enqueue completion events. Native
threads can call `WorkerContext::update_progress` using the context from
`Session::spawn_worker_with`.

The input kinds are `tab`, `back_tab`, `enter`, `escape`, `interrupt`, `resize` with `columns` and `rows`, and `pointer` with zero-based `column` and `row`. Poll replies use `idle`, `updated`, `resized` with dimensions, `action` with its ID, `targeted` with the topmost visible component key, or `quit`. Dashboard replay uses injected pointer events. Live terminal pointer, key and paste input uses the [interaction inputs](workspace-protocol.md#input-and-reports) instead.

`draw` returns the ABI 1 frame bytes as a lowercase hexadecimal string. Geometry entries contain `key`, `bounds`, and `clip`. Both rectangles are `[x, y, width, height]`. Only visible entries are listed, in paint order. Each mounted component has `key`, `generation`, `kind`, and its nullable `parent` key.

Stylesheet `padding` and `margin` accept one cell count for all edges, two for vertical and horizontal pairs, or four in top, right, bottom, left order. The per-edge declarations use the same cascade, including `!important` and `initial`. Counts are signed integers from −32,768 through 32,767. Padding combines with border insets and moves the content clip. Margins change the widget's outer bounds. Adjacent margins along a row or column collapse to the larger value, and negative margins can overlap widgets. A margin cell belongs to the surrounding region, while padding is part of the widget surface.

`offset` takes a horizontal and vertical value, and `offset-x` and `offset-y` can override each axis independently. Offsets can use cells, axis-relative percentages, `w` and `h` for percentages of the widget dimensions, or `vw` and `vh` for percentages of the session dimensions. Resolved values round to cells and saturate at ±65,535. An offset changes painted bounds and hit testing while the widget keeps its original layout reservation.

`position: relative` applies the offset to the widget's normal placement. `position: absolute` applies it from the top left of the parent's content area, including the widget's own margin. Absolute children leave row, column, and dock flow. In rows and columns they use the available width and their measured height. In a grid or a typed overlay they keep their configured slot dimensions. The parent clips the result, and named layers still determine stacking.

`visibility: hidden` keeps layout space while suppressing the widget's drawing, hit targets, and keyboard focus. Descendants inherit visibility and can use `visibility: visible` to show themselves. Hiding a focused widget allows focus to move to a visible control.

`display: none` removes an entire subtree from layout, painting, and input while keeping its mounted state and selector identity. Rows and columns redistribute the released space and a hidden dock releases its reservation. Grid tracks retain their explicit sizes. `display: block` restores the widget's configured layout. Structural selectors and `:empty` evaluate `display` against the active child list before stylesheet exclusions. This keeps rules like `:first-child { display: none; }` stable. Parity selectors that determine `visibility` use the displayed sibling order. Painting and queries use the resulting visible parity and displayed child count.

Declare `layers` as a space-separated list from back to front and use `layer` to assign a widget to one name. Names can be quoted. The outermost declared layer list applies to sibling groups in that subtree. An omitted assignment uses `default`, and unlisted names share the first rank. If a name appears more than once, its last position wins. Widgets at the same rank retain their authored paint order. Layers affect painting and hit testing while each widget continues to use its configured layout.

On a row or column with stylesheet layout or edge placement, each named layer arranges its own flow and reserves space for its own splits and docks. When overflow is enabled, layers share a scroll offset and each layer clips its scrolling content to the area inside its fixed edges. The scroll extent covers the layer that needs the most space, and programmatic reveal uses the target layer's viewport.

Use `overlay: screen` to raise a mounted widget above ordinary scene content.
Its anchor follows the surrounding layout and scrolling, and its paint and
hit regions can extend to the active screen or modal clip. Sibling flow and
scroll extents exclude the raised widget. An auto-sized ancestor can collapse
to zero rows while its raised child stays visible, including with absolute
positioning. Raised paint combines the mounted ancestors' opacity over
its screen backdrop. Later authored overlays paint and receive hits first at overlaps.
`overlay: none` or `initial` restores ordinary
placement. [Screen overlay replay](../tests/fixtures/stylesheet-screen-overlays.ndjson)

Use `constrain: inside` to keep a widget's margin box inside the active screen
or modal. `inflect` shifts an overflowing axis inward by the widget's size plus
the larger margin before applying the same clamp. Supply one value for both
axes or two values in horizontal and vertical order. `constrain-x` and
`constrain-y` can override either axis. `none` and `initial` clear the constraint.
Constraints apply after offsets and scrolling and preserve the widget's size
and flow space. Ordinary widgets keep their ancestor clip, and raised widgets
use the active viewport clip. [Placement replay](../tests/fixtures/stylesheet-constraints.ndjson)

Use `shadow: 2 1 #000000 50%` to tint the cells below and to the right of a widget. The shadow paints the translated box outside the widget's own bounds and clips to its containing viewport. A quoted single-cell glyph before the color, as in `shadow: 2 1 "░" #000000`, paints a symbol fill. Tinting preserves the underlying glyphs and text targets, including complete wide glyphs. Symbol fill replaces covered glyphs and their text targets. Shadows follow layer order and widget opacity. `shadow: none` or `initial` clears the effect.

On a `scroll` node, `overflow` accepts one mode for both axes or two modes in horizontal, vertical order. `overflow-x` and `overflow-y` can override each axis. The `auto` mode shows a scrollbar when content overflows, and `scroll` reserves a bar even if content fits. `hidden` removes the bar and locks that axis at its current, clamped offset. Wheel, keyboard, focus reveal, and ordinary programmatic scroll respect that lock. `scroll_state` reports the geometric extent. Use `scrollbar-visibility: hidden` to hide the indicators while allowing scrolling.

A `row` or `column` also becomes a scroll region when a matching stylesheet declares overflow. Its allocated box stays the viewport, and vertical extent comes from child measurements. Horizontal extent uses the natural widths of text, fixed drawables, choice labels, expanded tree rows, table columns, calendars, Markdown, logs, and pane headers. Rows default to equal-width child allocation. Expanding a tree or changing log history recomputes the extent and clamps the offset. Editors and charts use their allocated widths. A flexing column can use a grid or an explicit scroll node when it needs a fixed viewport. Stylesheet-driven regions use the same `scroll_state`, `scroll_to`, focus reveal, and scrollbar interactions as explicit scroll nodes.

Children of stylesheet rows and columns can use `split` or `dock` with `top`, `right`, `bottom`, or `left`. Splits take strips in child order. Docks use the remaining rectangle and reserve the largest dock on each edge. Ordinary content and automatic scrollbars use the inset viewport. Split and dock children stay fixed when it scrolls. `initial` and `none` clear the corresponding placement. Absolute positioning takes precedence over edge placement.

For these edge children, `width` and `height` accept cells, percentages, and viewport-relative lengths. The edge thickness defaults to the child's measured extent. A split fills its strip across the other axis, and a dock can specify its size along both axes.

The `layout` declaration can change any mounted row or column to `horizontal`, `vertical`, `grid`, or `stream`. The same keyed children keep their widget state and focus. Scroll offsets clamp to the new extent. Use `layout: initial` to restore the authored direction.

Use `layout: stream; overflow-y: auto;` for a long sequence of content-sized
children. Each child fills the width after side margins. Adjacent vertical
margins collapse. Content and box insets determine the height, bounded by
cell-valued `min-height` and `max-height`. Docked and split children reserve
space before stream rows. Appending keyed children retains the current
offset, including at the previous end. Use `scroll_to` or `reveal_component`
to reach a new entry, or [anchor the region](#end-anchored-scroll-regions) to
follow new entries. [Stream replay](../tests/fixtures/stylesheet-stream.ndjson)

A stylesheet grid places its flow children in authored order. `grid-size` takes a column count and an optional row count. Omitting the row count lets placement determine it. `grid-columns` and `grid-rows` take repeating lists of cell lengths, fractional weights, percentages, viewport lengths, or `auto` tracks. `grid-gutter` takes a row gap and an optional column gap. With one value it sets both. Set `column-span` or `row-span` on children to occupy multiple tracks. Their margins and explicit dimensions apply within the grid cell. Edge children reserve space before grid placement, and overflow moves the grid while keeping those edges fixed.

For stylesheet grid and edge children, `width` and `height` also accept `auto` to measure content. The `min-width`, `max-width`, `min-height`, and `max-height` declarations constrain those dimensions. The default `box-sizing: border-box` includes borders and padding in the declared dimensions. Use `content-box` to add borders and padding outside those dimensions. Grid containers use `align` to position their tracks within the available space. Labels, buttons, and rich text use `content-align` to position their rendered content inside the widget. Both alignment declarations take a horizontal value of `left`, `center`, or `right` followed by a vertical value of `top`, `middle`, or `bottom`. Inline hit targets move with the text.

Ordinary row and column children accept the same sizing declarations. Fractions such as `1fr` and `2fr` share remaining space along the flow direction after fixed and intrinsic sizes and collapsed margins. Min and max limits redistribute that space among other fractional children. Stylesheet flow rounds down each cumulative child edge. In a 31-cell row, two children at `50%` occupy 15 and 16 cells. Row children without an explicit width share the remainder equally. Column children without an explicit height use their measured height. Set `align` on the container to position the group. In a scrolling row or column, percentage sizes use the scroll viewport as their reference.

Automatic stylesheet grid tracks measure a single-track child's definite width
or height with its sizing limits and box model. Explicit grid tracks and dock
lengths reserve space first. A child can size itself inside that slot with
`width`, `height`, and their limits. Hit testing follows the child's fitted box.

Size limits also accept fractional values. A flexible child uses the same
unit for its preferred size and fractional limits. For example, a 24-cell
row with `3fr` and `1fr` children divides into 12 cells each when the first
child has `max-width: 1fr`. Fixed and intrinsic children, independent axes,
and fitted grid or dock slots use the space after the child's margins as
the fractional basis. Upper limits take precedence when limits conflict.

Use `expand: optimal` on a fractional-width child to contribute its
measured content width to an auto-width ancestor. `expand: greedy` can
request the available width for that ancestor. After the parent is
measured, children share space according to their fractions and bounds.
The policy affects width measurement and also applies to stylesheet grids.
The units `w` and `h` reference the available parent dimensions. The units
`vw` and `vh` reference the viewport dimensions.

### Item grids

In ABI 1.108, a `row` or `column` can set
`item_grid: {"min_column_width": n, "stretch_height": true}` to arrange
its children as a stylesheet grid whose column count follows its width.
Nodes that omit it lay out as before.

- The column count is the largest count whose columns are at least
  `min_column_width` cells wide, counting the stylesheet column gutter
  between them. It is at least one and at most the number of placed
  children. A resize or a scrollbar recomputes it from the content width.
- Children fill rows in authored order. Columns use the stylesheet
  `grid-columns` tracks, one `1fr` each by default, so leftover cells are
  spread across the columns. With a minimum of 10, five children form two
  columns of 12 and 13 cells at 25 cells and five columns of 10, 10, 11, 10
  and 11 cells at 52 cells.
- Rows take the height of their tallest child unless `grid-rows` is set,
  and the grid's own height is the sum of its rows and row gutters.
  `stretch_height` defaults to `true` and gives every child the full row
  height, even when the child declares a smaller height. With `false`, a
  child keeps its declared or measured height inside the cell, and the
  rest of the cell belongs to the grid.
- `grid-gutter`, `grid-columns`, `grid-rows`, spans, margins and layers
  apply as in a stylesheet grid. The `layout` and `grid-size` declarations
  do not apply to an item grid. Each layer counts its own children.

`min_column_width` must be at least 1. An item grid on another node kind
is rejected. In Rust, use `Node::item_grid(min_column_width)` or
`Node::with_item_grid(ItemGrid::new(min).stretch_height(false))`.

### Focusable containers

In ABI 1.126, a `row`, `column` or `grid` can set `focusable` to take
keyboard focus itself, like a Textual container with `can_focus = True`.
Use `"focusable": true`, or an object that also makes the container
focusable: `{"action": n}` reports activation as an action, and
`{"disabled": true}` keeps the option but takes the container out of the
focus order. `"focusable": false` or an absent field leaves the node as
before. Unknown option fields are rejected, and `focusable` on any other
node kind is rejected as an unsupported property.

- The container joins the Tab and Shift+Tab order in tree order, before
  its descendants. Focusable descendants keep their own stops, so a card
  holding a button takes two stops. The first focusable component in tree
  order still takes focus when nothing has it, so a leading container gets
  initial focus.
- A left press inside the container focuses it when no focusable
  component lies between the pressed node and the container. A press on a
  focusable descendant, such as a button or field, focuses that
  descendant as before. The pointer outcome is unchanged: `targeted` with
  the hit key.
- While it has focus, the container matches `:focus`, its ancestors match
  `:focus-within`, it matches `:can-focus`, and `poll_focus_events`
  reports `focus`, `blur` and the descendant notifications for it like any
  other component. Focusing it scrolls it into view inside scroll regions.
- Enter or Space without modifiers on the focused container reports
  `{"kind":"action","action":n}` when it has an action, or
  `{"kind":"targeted","key":k}` with its own key when it has none. Key
  bindings run first, so a global Enter binding keeps Enter and leaves
  Space to the container.
- A disabled, hidden, covered or unmounted container is skipped by Tab,
  pointer focus and `focus`, which fails because the component cannot
  receive focus. A disabled container matches `:disabled`. Modal screens keep focus within their own
  containers, and a maximized view keeps it within the maximized subtree.
- A focusable container is not maximizable by default; set `maximizable`
  to allow it.

The flat node arrays of the C, Python, Go and Lua bindings describe only
rows, columns, labels and buttons with the disabled and style flags; they
reach focusable containers through this scene protocol. In Rust, use
`Node::with_focusable(true)` and `Node::with_activation(action)`, and call
`Node::disabled()` after them to disable the container.

### Custom widgets

ABI 1.138 adds the `custom` node kind: a third-party widget that the
application paints with [drawing commands](#content-choice-controls-and-motion)
and whose input it handles itself, so widgets can be published from Python,
Go, C, C++ and Lua as well as Rust. The [writing widgets guide](writing-widgets.md)
covers the Rust contract and the language layers.

```json
{"kind": "custom", "key": 3, "widget": "knob", "columns": 5, "rows": 1,
 "can_focus": true,
 "accessibility": {"role": "slider", "label": "Volume", "value": "3"},
 "commands": [{"geometry": {"shape": "text", "at": {"x": 0, "y": 0}, "text": "(o) 3"}}]}
```

- `widget` is the widget's type name: lowercase ASCII letters, digits, `-`
  and `_`, starting with a letter, at most 64 bytes. Type selectors match
  it (`knob { color: red; }`), and the type selector `custom` and the
  component kind `custom` match every custom widget. An invalid name, or a
  zero `columns` or `rows`, rejects the update.
- `columns` and `rows` are the natural size, which layout uses when the
  stylesheet sizes nothing. `commands` takes the same steps as a `drawing`
  node, including `marker_batch`, and paints clipped to the laid-out area.
- `can_focus` (default `false`) puts the widget in the Tab order and makes a
  left press focus it. It then matches `:focus` like other components.
- `accessibility` is optional placeholder metadata with `role` (`generic`,
  `button`, `slider`, `progress_bar`, `meter`, `chart`, `list`, `table`,
  `image` or `text`), `label` and `value`. It is reported to Rust
  (`Session::custom_accessibility`) and, since ABI 1.140, joins the
  [accessibility tree](#accessibility-tree).

The runtime routes input to the widget and queues each input as a
`custom_event` outcome for `poll_widget`:

| `event.kind` | Fields | When |
| --- | --- | --- |
| `key` | `key`, `modifiers`, `repeat` | A key press or repeat while the widget has focus. |
| `pointer` | `column`, `row` (relative to the widget's top-left cell), `pointer`, `modifiers` | A pointer report over the widget. |
| `paste` | `text` | A paste while the widget has focus. |
| `focus` | `focused` | The widget gained or lost focus. |

A focused custom widget takes every key press, so `poll_interaction`
reports `updated` and the key does nothing else, except Tab and Shift+Tab
(which move focus and are not reported), and Escape and Ctrl+C (which are
reported and keep their usual meaning). Key bindings run first. The
application updates its state and submits new commands at the same key;
the widget keeps its focus. The
[custom widget replay](../tests/fixtures/custom-widgets.ndjson) checks
painting, type selectors, focus, keys, pointer presses and blur across the
bindings.

Rust builds the same node with `Node::custom_drawing`. A Rust
`CustomWidget` mounted with `Node::custom_widget` handles its own input
instead; its messages arrive as `custom_message` outcomes with a `message`
string.

### Split panes

In ABI 1.130, a `split` node arranges two or more panes along one axis
with a one-cell divider between neighbours, and the user resizes the panes
by dragging a divider or with the keyboard. Nodes of other kinds lay out
as before.

```json
{"kind": "split", "key": 1, "orientation": "horizontal", "step": 2, "panes": [
  {"node": {"kind": "tree", "key": 2, "rows": 20, "entries": []},
   "size": {"cells": 30}, "min": {"cells": 20}, "max": {"fraction": 0.5},
   "collapsible": true},
  {"node": {"kind": "log", "key": 3, "rows": 20}}
]}
```

- `orientation` is `horizontal` (the default: panes side by side,
  vertical dividers) or `vertical` (panes stacked, horizontal dividers).
  `panes` is a non-empty list. Each pane has a `node` and optional
  `size`, `min` and `max` lengths, `collapsible` and `collapsed`. A
  length is `{"cells": n}` or `{"fraction": f}` with `f` from 0 to 1 of the
  cells the panes share once the dividers are reserved. Panes without a
  `size` share what the sized panes leave equally, with leftover cells
  going to the first of them. `min` defaults to one cell and `max` is
  unlimited. `step` (default 1) is the cells one arrow key moves a
  divider, and `keyboard: false` keeps the split out of the focus order.
  An empty pane list, a fraction outside 0 to 1, a cell `min` above a cell
  `max`, `collapsed` without `collapsible`, a zero `step` or an unknown
  pane field is rejected.
- Pane sizes are fitted to their limits and the available space: panes
  below their maximum grow first to last, panes above their minimum
  shrink last to first, and when every pane is at its minimum the last
  panes give up cells. Space that every maximum leaves free stays empty.
  Children are laid out, clipped and hit tested inside their pane
  rectangles; a divider cell belongs to the split.
- Each divider is a line (`│` or `─`) with a heavy grip (`┃` or `━`) at its
  middle. The grip becomes `▸` or `◂` (`▾` or `▴` for a vertical split) when
  the pane before or after it is collapsed. Dividers paint dim gray, bright
  cyan under the pointer, and bright cyan and bold while dragged or while the split has
  focus and the divider is its active one. The `splitter-divider`,
  `splitter-divider-hover` and `splitter-divider-active` widget parts
  (`-color`, `-background` and `-style`) layer over that paint in turn, so
  an active divider also takes the hover part.
- Pointer: hovering a divider reports the `ew-resize` (horizontal) or
  `ns-resize` (vertical) pointer shape. A left press on a divider
  captures the pointer for the split, focuses it and makes the divider
  active; moves and drags then resize the two neighbouring panes within
  their limits, wherever the pointer is, and the release ends the capture.
  Dragging a collapsed neighbour open past its minimum expands it. A
  double click on a divider collapses or expands its pane (below).
  Overlays, popovers and notifications above a divider take its cells.
- Keyboard, on the focused split without modifiers: Left and Right
  (Up and Down for a vertical split) move the active divider by `step`,
  Home and End move it as far as the limits allow, the cross-axis arrows
  select the previous or next divider, and Enter or Space collapses or
  expands its pane. The split joins the Tab order before its panes, and as
  the first focusable component it takes initial focus. Splits are not
  maximizable by default.
- Collapse: a divider toggles a collapsed neighbour first, then the
  collapsible pane before it, then the one after it. A collapsed pane takes
  no cells, gives its cells to the next expanded pane (or the previous
  one), leaves the focus traversal like an inactive tab, and stays mounted.
  Expanding restores its size from before the collapse, or its `size` or
  minimum.
- Resizing: until the user or `set_split_sizes` resizes a split, its
  panes follow their declared lengths at every size, so a cell size stays
  fixed. Afterwards the sizes scale in proportion with the split, within
  the limits, from the size they were set at, so returning to that size
  restores them exactly. A keyed resubmission with the same orientation
  and pane keys keeps the sizes, collapsed panes and active divider.
- `widget_state` on a split returns `{"kind": "split", "orientation",
  "sizes", "collapsed", "dividers", "active", "dragging", "hovered"}`:
  pane sizes in cells, a collapsed flag per pane, the screen column (or
  row) of each displayed divider, the active divider, and the divider
  being dragged or hovered or null. A drag that changed the sizes, a
  keyboard resize, a collapse or expansion and the two operations below
  queue `{"kind": "split_resized", "sizes": [...], "collapsed": [...]}`
  from `poll_widget`; a drag reports once, on release.
- `{"op": "set_split_sizes", "key": k, "sizes": [length, ...]}` sets one
  length per pane, fitted to the limits, and returns `{"changed": bool}`.
  Collapsed panes keep their state. `{"op": "set_split_collapsed",
  "key": k, "pane": p, "collapsed": bool}` collapses or expands the
  collapsible pane whose node key is `p` and returns `{"changed": bool}`.
  A wrong number of lengths, an invalid fraction, an unknown pane or one
  that is not collapsible is rejected as an invalid widget.

The flat node arrays of the C, Python, Go and Lua bindings reach splits
through this scene protocol. In Rust, use `Node::split(key, Split::horizontal(panes))`
with `SplitPane::new(node).with_size(SplitLength::Cells(30))`,
`with_min`, `with_max`, `collapsible` and `collapsed`, `Split::with_step`
and `Split::with_keyboard`, and `Session::split_state`,
`Session::set_split_sizes` and `Session::set_split_collapsed`.

`content-align` also positions the rendered content of editors, choice controls, trees, tables, calendars, Markdown viewers, and logs. Pointer selection follows the aligned rows and columns. Editors keep a cell for the caret so moving focus leaves the text in place. Aligned editors, Markdown viewers, and logs keep their configured visible row limits.

Headers, footers, key panels, help panels, welcome text, digits, placeholders, separators, and rules also support `content-align`. Contextual help and key hints align as one block. Tab and collapsible captions align horizontally within their reserved header row, and pointer input follows the displayed captions.

Structural text widgets use the measured width of their displayed content for `width: auto` and horizontal overflow. Mounted headers remeasure when the title changes. Footers and key or help panels remeasure when their shortcut hints or contextual help change. A separator spans its allocated box. A horizontal rule spans its allocated width and a vertical rule measures one column.

## Snapshot testing

ABI 1.127 adds two read-only operations for snapshot tests. They change
nothing in the session, and every other reply is unchanged.

`snapshot_text` replies with `version` (`1`) and `text`, the current logical
frame in the stable snapshot text format described in the
[testing guide](testing.md#the-snapshot-format): a header with the frame
size, one `|`-wrapped line of symbols per row, one style letter per cell, and
a legend that names each letter's colors and text attributes. Letters follow
first appearance in row-major order, so a frame always encodes to the same
bytes. The color policy applies, as for the other snapshot encodings.

`snapshot_diff` compares the snapshot text in `expected` with `actual`, or
with the current frame when `actual` is omitted. It replies with `equal`,
`differing_cells` (cells whose symbol or resolved style differs, counting
cells outside the smaller frame when the sizes differ), `diff`, the readable
text diff that the Rust, Python and Go assertions print, and `report`, a
self-contained HTML page that shows both frames side by side with the
differing cells outlined. `name` titles the report and defaults to
`snapshot`. When either text is not a version 1 snapshot, `diff` says so and
falls back to a line diff, and `differing_cells` is zero.

```json
{"op":"snapshot_text"}
{"op":"snapshot_diff","expected":"termite snapshot v1 8x3\n-- text\n…","name":"greeting"}
```

Rust exposes the same encoder as `RenderedFrame::snapshot_text` and the comparison as
`termite::testing::compare_snapshots` and `snapshot_report`. The
[testing guide](testing.md) covers the assertion helpers built on them.

## Terminal color policies

ABI 1.91 adds a session color policy. `color_policy` replaces the whole
policy, and omitted fields use their defaults. Sessions that never set a
policy keep native palette handling and no no-color preference, so their
frames are unchanged.

- `palette: "native"` keeps indexed and named colors for the terminal
  palette and matches `:ansi`. `palette: "rgb"` resolves explicit indexed
  colors and the named colors, including codes `1` (bright white) and `2`
  (bright cyan), through the fixed export palette. `ansi_palette` can
  replace the first 16 slots with 16 RGB color codes. A named color uses
  its ANSI slot, so codes 1 and 2 use slots 15 and 14. Terminal default
  colors stay implicit.
- `no_color: true` or `false` sets the preference explicitly.
  `"environment"` samples `NO_COLOR` from the host process once, when the
  request is applied. A present variable counts even with an empty value.
  The sample stays in effect until the next `color_policy` request, and the
  environment is left untouched.
- `:nocolor` matches while the preference is active or the depth is
  `monochrome`. `:ansi` follows palette handling only. Queries, the
  cascade, and screens suspended beneath a modal use both states. A change
  reconciles visibility, focus, and layout before the next frame.
- Conversion runs on the completed frame, after layout, blending, and
  compositing, and applies to foreground, background, and underline color.
  With the preference active, native handling uses terminal defaults and
  RGB handling uses luminance grayscale (`0.2126` red, `0.7152` green,
  `0.0722` blue, rounded). The configured depth then applies. At
  `indexed` depth, grayscale maps to the closest neutral entry of the
  6×6×6 cube or the gray ramp (indices 16 to 255). `monochrome` depth always
  uses terminal defaults. Glyphs, text attributes, and hit regions are unchanged.

The reply and `color_policy_state` report `palette`, `no_color`,
`ansi_palette` (or `null`), the explicit or sampled `no_color_preference`,
and the current `ansi` and `nocolor` selector matches. An unknown value,
an unknown field, a palette without exactly 16 entries, or a palette entry
that is not an RGB color code is rejected before the policy or frame
changes. Both snapshot encodings, `inspect_cell`, SVG export, and terminal
draws report the converted colors. Rust exposes `Session::set_color_policy`,
`Session::color_policy`, `ColorPolicy`, `PaletteHandling`, and
`NoColorPreference`. Crossterm also drops SGR colors on its own when the
process has a nonempty `NO_COLOR`, and other backends can apply their own
`NO_COLOR` handling. That backend behavior is separate from the logical
frame, which always reflects the session policy.

## Text width

ABI 1.142 adds session width profiles: how many cells each grapheme
cluster occupies when text is measured, wrapped and painted, and whether
the terminal writer re-synchronises the cursor after clusters terminals
draw differently. The [text handling guide](text-handling.md) explains the
profiles, the fallback table and the probe. The default setting draws and
writes exactly as earlier versions. Check the `text_width_profiles` and
`text_width_probe` feature names before sending these requests to an
older library.

`text_width` replaces the whole setting. Every field is optional:

| Field | Values | Default |
| --- | --- | --- |
| `profile` | `unicode`, `grapheme`, `codepoints`, or `fallback` (the fallback table row for the terminal) | `unicode` |
| `ambiguous` | `narrow` or `wide` (East Asian ambiguous characters) | `narrow` |
| `overrides` | Object from a cluster class (`emoji_vs16`, `emoji_vs15`, `emoji_zwj`, `emoji_modifier`, `flag`, `lone_regional`, `keycap`, `emoji_tag`, `hangul_jamo`, `indic_spacing`, `indic_conjunct`, `ambiguous`) to 0 to 8 cells or `"codepoints"` | `{}` |
| `probe` | Measure the terminal first (live Crossterm sessions on Unix) | `false` |
| `probe_timeout_ms` | The one deadline for every probe reply, 1 to 5000 | `100` |
| `resync` | `true`, `false`, or `null` (on for every setting except the default) | `null` |

An unknown field, class or value, a width above 8 or a timeout outside the
range is rejected and leaves the setting unchanged. The effective profile is
the base or the fallback row, then `ambiguous`, then the probe's
measurements, then `overrides`.

The reply, also returned by `text_width_state`:

```json
{"base": "unicode", "ambiguous": "narrow", "overrides": {}, "default": true,
 "resync": false, "fallback": null, "terminal": null, "probe": null,
 "setting": {"profile": "unicode", "ambiguous": "narrow", "overrides": {},
             "probe": false, "probe_timeout_ms": 100, "resync": null}}
```

- `base`, `ambiguous` and `overrides` are the effective profile; `default`
  is true when it measures exactly as the default.
- `fallback` names the fallback row when the setting uses the table
  (`modern`, `iterm2`, `windows_terminal`, `vte`, `tmux`, `screen`,
  `xterm_js` or `unknown`); headless and browser sessions use `unknown`.
- `terminal` is `null` without a terminal, otherwise `term_program`,
  `term`, `vte`, `windows_terminal` and `xtversion` (the XTVERSION reply,
  after a probe).
- `probe` is `null` unless the setting asked for one. It has `ran`,
  `skipped` (why it did not run), `widths` per measured class, `missing`
  classes, `mode_2027_before` and `mode_2027` (`unknown`, `not_recognized`,
  `set`, `reset`, `permanently_set` or `permanently_reset`),
  `mode_2027_enabled` (the session switches it off on close) and
  `timed_out`.
- `setting` echoes the applied request.

Rust exposes `Session::set_text_width`, `Session::text_width_state`,
`Session::width_profile`, `TextWidth`, `TextWidthState` and the
`termite::text` module. Live sessions also read `TERMITE_TEXT_WIDTH`.

## Bidirectional text

ABI 1.145, advertised as `bidi_text`, lays out right-to-left text in
visual order when a session opts in. The [text handling
guide](text-handling.md#bidirectional-text) describes what is reordered and
how fields and editors behave. Values, offsets, selections, the clipboard
and `widget_state` stay in logical order.

`set_bidi` takes a `mode`: `off` (the default; logical order, unchanged
output), `on` (reorder lines with right-to-left text and ask a live
terminal for explicit bidi mode, `CSI 8 l`, written back as `CSI 8 h` on
suspend and close) or `auto` (like `on`, but logical order in Konsole,
detected by `KONSOLE_VERSION`). The reply, also returned by `bidi`:

```json
{"mode": "on", "reorders": true, "explicit_mode": false}
```

`reorders` is whether layout reorders now and `explicit_mode` whether a
live terminal was asked for explicit mode. An unknown mode is rejected.
Live sessions also read `TERMITE_BIDI`. Rust exposes `Session::set_bidi`,
`Session::bidi_state`, `BidiMode`, `BidiState` and the `termite::bidi`
module.

The `direction` stylesheet property (`auto`, `ltr` or `rtl`, inherited)
sets the paragraph direction of labels, buttons, rich text, table cells,
fields and editors; `auto` uses the first strong character. In a
right-to-left paragraph, `text-align: start` and `end` swap sides. Editors
take `options.caret_movement`: `visual` (the default) moves Left and Right
by screen cell on lines with right-to-left text, `logical` by logical
cluster.

## Line breaking

ABI 1.147, advertised as `unicode_line_breaks`, adds the `unicode` value
of the `text-wrap` stylesheet property. It word-wraps like `wrap`, but a
line may end only at the line-break opportunities of the Unicode Line
Breaking Algorithm (UAX #14): between CJK ideographs and kana, after a
space unless closing punctuation follows, after U+200B ZERO WIDTH SPACE,
U+00AD SOFT HYPHEN and hyphens, and never at U+2060 WORD JOINER or a
no-break space. A fullwidth comma, a closing bracket or a Japanese
prolonged sound mark never starts a line.

```json
{"op": "stylesheet", "css": "#notes { text-wrap: unicode; }"}
```

It applies to labels, button captions, rich text, markup and Markdown
views. A segment wider than the line is still split between clusters, and
when no opportunity precedes the overflow, the last run of spaces is used.
Fields and editors treat `unicode` like `wrap` (soft wrap after spaces).
Thai, Lao, Khmer and Burmese words need a dictionary that UAX #14 does not
have, so they break only at spaces, as with `wrap`. Nodes without the value
wrap exactly as before. An older library reports `text-wrap: unicode` as an
invalid style declaration, so check the feature name first. The
[text handling guide](text-handling.md#line-breaking) has examples per
language, and the [line-break replay](../tests/fixtures/line-breaks.ndjson)
checks the CJK and U+200B corpus lines across the bindings. Rust exposes
`TextFlow::line_breaks`, `text::LineBreaks` and
`text::line_break_opportunities`.

## Responsive breakpoints

ABI 1.109 adds breakpoint classes. `set_breakpoints` takes optional
`horizontal` and `vertical` arrays of `[threshold, class]` pairs, for
example `{"op":"set_breakpoints","horizontal":[[0,"-narrow"],[40,"-normal"],[80,"-wide"]],"vertical":[[0,"-short"],[20,"-tall"]]}`.
The root node of the active screen then carries, per axis, the class of
the largest threshold that does not exceed the session width or height.
The class is added before selector matching, so `.-narrow #side` and
queries for `.-narrow` restyle and relayout in the frame that follows a
resize. The root keeps its own classes. A size below every threshold of
an axis adds no class for that axis. Each `set_breakpoints` replaces the
whole session declaration, and an omitted axis has no breakpoints.
`set_screen_breakpoints` takes the same fields for the active screen.
A declared axis replaces the session axis while that screen is active,
an empty array removes that axis, and an omitted or null axis inherits
the session axis. Each screen keeps its declaration while it is
suspended, a pushed screen starts with none, and a screen under a modal
resolves its own classes against the current size. Both operations reply
with the active `classes`. `breakpoint_classes` reads them, horizontal
first, and `breakpoints` and `screen_breakpoints` read the declarations.
Thresholds must be strictly ascending, and classes must be identifiers
that are unique within one declaration. A rejected declaration leaves
the previous one in place. Sessions without breakpoints keep their
existing classes. [Breakpoint replay](../tests/fixtures/stylesheet-breakpoints.ndjson)
Rust exposes `Breakpoints::with_horizontal`, `Breakpoints::with_vertical`,
`Breakpoint`, `Session::set_breakpoints`, `Session::set_screen_breakpoints`,
`Session::breakpoints`, `Session::screen_breakpoints` and
`Session::breakpoint_classes`.

## Theme palettes

ABI 1.15 advertises `TERMITE_CAP_THEME_PALETTES`. Use `switch_theme` with `dark` or `light` to apply a built-in palette. Sessions start with the caller-supplied styles and a null palette name and appearance. A selected palette sets the frame background, widget styles, and semantic colors such as `accent`, `surface`, and `foreground`. Stylesheets can use `:dark` or `:light` and reference palette colors through `$accent` or `var(--accent)`. Switching themes updates those references without reloading the stylesheet.

Custom names and token names use ASCII letters, digits, underscores, or hyphens. A custom palette supplies its own token map. The `token` operation defines a session override that takes precedence across palette switches.

ABI 1.137 adds `"fallback": true` to the `token` operation. A fallback token resolves like an override while no palette defines its name, but it sits below the selected palette: `switch_theme` replaces it with the palette's value, and switching back to a palette without the name shows it again. Explicit overrides still take precedence over both. Application layers that start without a theme register their default colors this way, so a later switch to `light` or `dark` changes every token instead of keeping the defaults (the Python app layer's `DEFAULT_TOKENS` and Go's `tui.DefaultTokens` do). Without the field, `token` behaves exactly as before. Rust exposes `Session::set_fallback_color_token`. The [fallback token replay](../tests/fixtures/theme-fallback-tokens.ndjson) switches between palettes with fallback and explicit tokens. The `theme` operation still replaces the four widget styles and preserves the selected palette's name, appearance, and tokens. Registering a custom palette again replaces it and refreshes the active frame if selected. The built-in names are reserved.

ABI 1.139 adds four accessible built-in palettes with the same twelve base tokens as `dark` and `light`, so every stylesheet works unchanged: `high-contrast-dark` and `high-contrast-light`, where every text token reaches WCAG AAA (7:1) on `background`, `surface` and `panel`, and `colorblind-dark` and `colorblind-light`, where every text token reaches AA (4.5:1) and `success`, `warning` and `error` are blue, yellow and reddish purple so they stay apart under protanopia, deuteranopia and tritanopia. `switch_theme` selects them without registration, and their names are reserved like `dark` and `light`. `theme_names` keeps listing the registered palettes only, so its reply is unchanged. The default `dark` and `light` palettes are unchanged; `light` misses AA for `accent` (4.44:1) and `muted` (4.46:1) on `panel`, so applications that need AA in a light appearance select `high-contrast-light`. Rust exposes `ThemePalette::high_contrast`, `ThemePalette::colorblind`, `ThemePalette::named` and `BUILT_IN_THEMES`.

### Contrast checks

ABI 1.139 adds two read-only checks. Ratios follow WCAG 2.x: sRGB channels are linearized with the 0.04045 threshold and the 2.4 exponent, weighted 0.2126, 0.7152 and 0.0722 into a relative luminance, and the ratio is `(lighter + 0.05) / (darker + 0.05)`, rounded to two decimals in replies. Text needs 4.5:1 for `aa` and 7:1 for `aaa`; terminal cells are never large text. Colours are measured after the session's palette handling and colour depth, so an `indexed` session measures the xterm cube colours the terminal receives. Colours that come from the terminal's own palette (the default colour, named colours and indexed 0 to 15 with native palette handling) are unknown: their `ratio` and `pass` are `null` and they never pass. Colours use the usual encoding.

`theme_contrast` checks a palette: every text token (`foreground`, `primary`, `secondary`, `accent`, `success`, `warning`, `error`, `muted`) on each fill token (`background`, `surface`, `panel`), `foreground` on `boost`, and the palette's widget styles, named `text.foreground` on `text.background` and so on for `button`, `focused_button` and `disabled_button`. Each pair has `foreground`, `background`, `foreground_color`, `background_color`, `ratio` and `pass`; the disabled button is reported with `"exempt": true` and never fails the palette. `pass` is true when every pair that is not exempt is known and meets the level. `separation` gives the closest pair of severity colours under the three colour-vision deficiencies, simulated with the Machado, Oliveira and Fernandes (2009) matrices at full severity, as its OKLab `distance`, `deficiency` and `pair`; the colourblind palettes keep it at 0.09 or more.

```json
{"op":"theme_contrast","theme":"light"}
{"theme":"light","level":"aa","pass":false,"pairs":[{"foreground":"accent","background":"panel","foreground_color":16808299,"background_color":31845363,"ratio":4.44,"pass":false}, ...],"separation":{"distance":0.02,"deficiency":"deuteranopia","pair":["success","error"]}}
```

`contrast_audit` walks the arranged frame and reports every run of non-blank text below the level, one row at a time and split by component and colours: `key` (or `null` for runtime surfaces such as notifications), `rect` as `[x, y, width, height]`, `foreground`, `background`, `ratio` and `text`. Reverse video is applied before measuring. Hidden, dim and disabled text is skipped. Runs with a colour from the terminal's palette are listed under `unknown` with a `null` ratio, except text in the terminal's own default foreground and background. `pass` is true when there are no findings. The audit is how an application checks a custom theme or stylesheet; the [contrast replay](../tests/fixtures/contrast-themes.ndjson) checks palettes, selects an accessible palette and audits a deliberately faint label. Rust exposes `Session::theme_contrast`, `Session::contrast_audit` and the `termite::contrast` module (`ratio`, `luminance`, `level`, `check_palette`, `oklab_distance`).

Semantic palette colors generate `-darken-1` through `-darken-3` and
`-lighten-1` through `-lighten-3` shades. The runtime also derives
`primary-background`, `secondary-background` and muted variants of
`primary`, `secondary`, `accent`, `success`, `warning` and `error`
from the effective palette. For example, `color: $primary-darken-2`
and `background: var(--accent-muted)` update when the theme or a base
token changes. Explicit derivative tokens take precedence over generated
values. Indexed and terminal default shades keep their terminal colors.
`theme_state` includes these values before color-depth quantization.

Named palettes also provide widget color roles such as `border`,
`scrollbar-active`, `footer-foreground`, and `markdown-h1-color`.
The `text`, `text-muted`, and `text-disabled` tokens select a
contrasting foreground against the painted background and apply the
role's opacity. `foreground-muted` and `foreground-disabled` use the
palette foreground with reduced opacity. Generated selection fills,
blurred cursors, link colors, and transparent background roles use the
same resolver. A percentage following a role multiplies its opacity.
Palette or session color tokens with the same names take precedence.

The `theme_state.tokens` color map contains the opaque values and
override inputs. Registering that palette regenerates its automatic
and translucent roles.

`theme_state` returns colors before terminal quantization. To register a saved state with a non-null appearance, pass its `appearance`, `styles`, and `tokens` to `register_theme` under a name. The saved token map includes any session overrides. Rust exposes the same operations through `Session` and uses `ThemePalette` for custom definitions.

Stylesheet colors accept CSS names, RGB and RGBA hex, `rgb()`, `rgba()`, `hsl()`, `hsla()`, and `transparent`. A trailing percentage multiplies the color's opacity. Named ANSI colors such as `ansi_bright_blue` and `indexed(0)` through `indexed(255)` retain their index when opaque. `default` and `ansi_default` use the terminal default.

Stylesheet backgrounds cover the widget's clipped area, including blank cells. Translucent fills blend against the colors already painted by lower layers or screens. A nonzero background fill clears glyphs it covers completely, while a transparent fill leaves them visible. Descendants can paint over this surface, and a rich-text span or animation can replace a color channel.

`background-tint` blends into the background before the widget draws its content. `tint` blends into both channels after drawing, including the visible subtree. Fills and tints leave wide glyphs that cross the clip boundary intact. A newly painted wide glyph uses the backdrop under its leading cell for every occupied column. Text targets are removed when their glyphs are covered and kept when their glyphs are tinted.

Use `hatch: cross cyan 25%` to texture blank cells. Presets are `cross`, `horizontal`, `vertical`, `left`, and `right`. A quoted grapheme that occupies one terminal cell can replace a preset. Use `none` or `initial` to clear a hatch. Hatches preserve nonblank glyphs and text targets.

`outline: round cyan` draws over the widget's edges without taking layout space. Set individual edges with `outline-top`, `outline-right`, `outline-bottom`, and `outline-left`. The shorthand and longhands follow the ordinary cascade. `none`, `hidden`, and `initial` clear an edge. `blank` covers it with spaces. A color by itself uses a solid line. A line style by itself uses green. Where enabled edges meet, the horizontal edge supplies the corner glyph and color. Hatches are painted before outlines, and the widget's final tint applies to both.

`border: round cyan`, `outline`, and their per-edge forms accept a line family, a color, and a percentage in any order. The default is a solid bright green line when those fields are omitted. For example, `border-top: 50% #ff0000 double` blends a double red line over the widget background. The percentage multiplies the optional alpha in the color. The `none`, `hidden`, and standalone `initial` values clear an edge. Each enabled border edge reserves one cell on that side, including a `blank` border. A border takes precedence over an outline on the same edge. Widgets lay out their content, children, and scrollbars inside the remaining area. A border cell targets the owning widget, while its text links and widget-specific pointer controls use the inner area. When borders consume the available space, the content area can have zero columns or rows.

The `inner`, `block`, `panel`, `tall`, `wide`, and `tab` edge
styles use the widget and underlying frame colors in different parts
of the border. Their line color blends against the backdrop. A panel
uses reversed colors for its default title, while tab uses reversed
colors for both captions. An explicit caption color or background
overrides the respective default.

Use `border-merge: exact` on panes whose border cells overlap. Matching
negative margins, an offset, or explicitly positioned overlays can create
the one-cell overlap. Exact merging uses the Unicode glyph that
matches the combined strokes when one exists. `border-merge: fuzzy`
also converts incompatible strokes to a supported junction, using
the incoming weight where Unicode lacks that combination. The
default `replace` uses the later border glyph, and `initial` restores
that behavior. The later border supplies the cell style. Merge
decisions affect the painted glyph and leave layout and pointer
routing to the existing pane order.

The `inspect` and `draw` operations report outer `bounds` and `clip`, with `content_bounds` and `content_clip` for bordered entries. Rust callers can also use `RenderedFrame::content_geometry`.

ABI 1.16 advertises `TERMITE_CAP_BORDER_CAPTIONS`. A node can specify `border_title` for its top edge and `border_subtitle` for its bottom edge. Each accepts a literal string or an array of styled text spans. Rust uses `Node::with_border_title` and `Node::with_border_subtitle` with `RichText`. Use the corresponding `update` properties to change captions without changing layout or component identity. A null value clears the caption.

ABI 1.84 accepts an optional `tooltip` on any node, either a literal string or an array of styled text spans, and a matching `tooltip` update property. The content appears in an automatic hover tooltip. Its lifecycle, placement, and styling are described in the [workspace protocol](workspace-protocol.md).

Set `border-title-align` or `border-subtitle-align` to `left`, `center`, or `right`. Titles default to left alignment, subtitles to right. The `-color`, `-background`, and `-style` properties set each caption's defaults, including alpha colors, automatic foreground contrast, and `bold` or `none`. Span styles override those defaults. Captions use the first content line, truncate with an ellipsis when space permits, and leave room for corners and adjacent spaces on enabled sides. The border glyphs remain when the caption cannot fit. Captions are decorative and carry no text targets.

Set `keyline: thin cyan` on a container to draw lines one cell outside its displayed children's bounds. The lines join in existing gaps and clip to the container's content area, including its scroll viewport when applicable. Use grid gaps to make room for lines between adjacent children. Where another child occupies a cell, that child covers the keyline. Supported weights are `thin`, `heavy`, and `double`. Use `none` or `initial` to clear a keyline. Keylines use the container's geometry for hit testing and reserve no layout space.

`opacity` blends a widget, its descendants, and their decorations as a group against the backdrop. `text-opacity` blends the widget's own content foreground into its background and leaves decorations unchanged. Both accept a fraction or percentage, clamp to the range from 0 to 100%, and default to fully opaque. Zero widget opacity reveals the backdrop while retaining layout and pointer ownership. Zero text opacity leaves background-colored spaces and removes the hidden text's link targets. At partial opacity, a terminal-default foreground uses white when its actual RGB value is unavailable. Color blending precedes terminal quantization, so partial fades depend on the terminal's color capabilities.

Use `link-color`, `link-background`, and `link-style` to style inline action targets. Their `-hover` variants override the corresponding properties over the action under the last uncaptured pointer move. Consecutive glyphs for that action share the hover style, including wide glyph continuations and wrapped spans. Each link style declaration overrides the matching span attribute, and `initial` restores the span default or regular link style. The style properties support `bold` and `none`. Ordinary text and external URL targets keep their span styles. Pointer and keyboard activation still report the original target.

ABI 1.118 adds widget part properties. Each part takes `-color`, `-background`, and `-style` declarations, such as `cursor-line-background` or `bracket-match-style`. Part colors accept named colors, hex values, and tokens, but not `auto` or alpha percentages. The style properties accept the `text-style` flags, including `not` and `none`. Each part resolves in its owner's current state, so `#doc:focus { caret-background: red; }` styles the caret only while the editor has focus. A stylesheet reload repaints parts and keeps the mounted widget and its cursor, selection, and scroll position. A part without declarations keeps the widget's default paint, and an unset property leaves the corresponding value of the layer below unchanged.

- Editors support `caret`, `selection`, `placeholder`, `suggestion`, `gutter`, `cursor-line`, and `bracket-match`, and fields with a suggestion menu also take `suggestion-menu` and `suggestion-menu-highlight` (ABI 1.125) for its rows and its highlighted row. `suggestion` layers over the muted default of a provider completion suffix shown after the caret of a focused field. `selection` layers over the default selection paint, and `caret` layers over the effective selection paint. `gutter` styles the line-number column, which keeps its own style on the cursor line. `cursor-line` and `bracket-match` are the stylesheet layer of the editor's `options.cursor_line` and `options.matching_bracket` decorations described below: they cover the same cells, follow the same bracket rules, and declaring either part turns its decoration on even when the option is absent. Each part property layers over the matching field of the option's style, so `options.cursor_line: {"background": 492}` with `cursor-line-color: red` paints red text on color 492. `cursor-line` covers every display row of the caret's line, including soft-wrapped rows, and extends from the end of the text to the editor's right edge. `bracket-match` styles the bracket after the caret and its partner while the selection is empty. As in the pinned TextArea, both also paint while the editor is unfocused; use `:focus` rules to limit them to the focused editor. From bottom to top, text cells layer the cursor line, syntax colors, the bracket match, the selection, and the caret. Field editors take both parts like document editors. Masked fields and fields with a `template` never paint either part, as with the options. These parts change paint only, so line wrapping, tab expansion, pointer hits, and the caret position use the same geometry with or without them.
- ABI 1.123 gives editors with the built-in lexical `syntax` option (`rust` or `json`) the token parts `syntax-keyword`, `syntax-string`, `syntax-key`, `syntax-number`, `syntax-comment`, and `syntax-punctuation`, so a stylesheet themes the lexical colors without the optional `syntax` library feature. Each part layers over its token's default paint: keywords use indexed color 5 (Rust keywords, and `true`, `false` and `null` in JSON), strings indexed color 2, numbers indexed color 3, and Rust `//` and nested `/* */` comments indexed color 8. `syntax-key` styles a JSON object key, a string whose next non-space character is `:`, and defaults to the string color, so `syntax-key-color: cyan` tells keys from string values while an editor without the part paints exactly as before. Rust strings are never keys. `syntax-punctuation` styles brackets and delimiters (`{ } [ ] , :` in JSON, plus `( ) ; .` in Rust) and has no default paint. The names follow the `keyword`, `string`, `number`, `comment`, and `punctuation` capture names of [syntax themes](#editor-syntax-profiles), and `syntax-key` corresponds to the `json.label` and `property` captures. The parts resolve in the editor's current state, so `#doc:focus { syntax-keyword-color: red; }` applies only while it has focus and `!important` wins over a state rule. They take the place of the syntax colors in the editor layer order above, under the bracket match, selection, and caret. A `syntax_profile` paints from its theme and ignores these parts, masked fields never paint syntax, and formatted log `highlight` keeps its default colors.
- Toggles and expanded choice lists support `indicator`, `indicator-selected`, `option-highlight`, and `option-disabled`. `option-highlight` layers over the focused cursor row's default paint, and `option-disabled` layers over a disabled row. `indicator` styles the `[ ]`, `( )`, or `on`/`off` marker over its row. `slider` layers over `indicator` on a switch's `on`/`off` marker, and `indicator-selected` styles a selected marker on top. `option-separator` layers over the muted rule of a separator row. Row text and widths stay the same.
- Trees support `tree-guide`, `tree-folder`, `tree-file`, `tree-extension`, and `tree-hidden`. Declaring a `tree-guide` property replaces each two-cell indentation unit with `├─`, `└─`, `│ `, or blank guide cells in that style; without one, trees keep their space indentation. Guides use the same cells as the indentation, so labels, markers, row hits, and measured widths stay the same. The directory parts style entries listed by a directory provider and entries whose children come from a directory path. `tree-folder` styles a branch's marker and label, and `tree-file` a leaf's. `tree-extension` styles a file label from its last `.` when that is not the first character, and `tree-hidden` styles a label starting with `.`. From bottom to top, a label layers the row's cursor paint, the folder or file part, the extension, and the hidden part. Status suffixes keep the row paint.
- Tables support `table-header-cursor`, `table-header-hover`, `table-fixed-cursor`, and `table-fixed-hover`. Header parts apply to the column header of the cursor's column in cell or column selection, to the row label of the cursor's row in cell or row selection, and to hovered header and label cells. Fixed parts apply to body cells in pinned rows or pinned columns that are under the cursor or hovered. Cursor parts require a focused table with a visible cursor and layer over hover parts, which layer over each cell's resolved paint, including padding. Footer cells keep their paint.
- ABI 1.124 adds cursor parts for tabs, trees and tables. `tab-active` layers over the active tab's caption, including its padding and any `active_underline`, in a `tabs` pane header. Its default paint is bright cyan and bold, with an indexed color 4 background while the panes have focus, so `#tabs:focus { tab-active-background: #000080; }` replaces only the focused background. `tab-track` layers over the dim bar of a tab track, and `tab-indicator` over the bright cyan run under the active tab. `tree-cursor` layers over the bright cyan, bold paint of the focused tree's cursor row, under the directory parts. `table-cursor` overrides the table's `cursor_style` field by field, so its colors still follow the cursor's `foreground_priority` and `background_priority` against cell colors, and its text flags layer over the cursor cells' spans, under the header and fixed band parts. These parts appear only where the default cursor paint appears: an unfocused tree or table shows no cursor and so paints neither part. Collapsible pane titles keep their paint.
- ABI 1.133 gives [interactive charts](#interactive-charts) `chart-crosshair`, `chart-cursor`, `chart-tooltip` and `chart-selection`. They layer over the crosshair guides, the cursor point marker, the tooltip box and the drag selection band.
- ABI 1.134 gives chart presentations `chart-threshold`, `chart-band` and `chart-annotation` for [annotation](#chart-axes-and-annotations) lines, bands and labels. An annotation's own `style` layers over its part.
- ABI 1.130 gives [split](#split-panes) dividers `splitter-divider`, `splitter-divider-hover` and `splitter-divider-active`. The first layers over every divider's default paint, the hover part over a divider under the pointer, and the active part over a dragged divider or the focused split's active divider, which also takes the hover part.
- ABI 1.131 gives [bar charts and histograms](#bar-charts-histograms-and-heatmaps) `bar-axis` (the value rule, its tick marks and labels, and the category rule), `bar-label` (category and bin edge labels) and `bar-legend` (legend names; markers keep their series colors), and heatmaps `heatmap-label` (row and column labels), `heatmap-legend` (the color bar's minimum and maximum) and `heatmap-missing` (the blank cells of missing values, which otherwise keep the frame background). Each layers over the default text style. Bars and heatmap cells keep their series and scale colors.
- ABI 1.132 gives [big-digit text](#big-digit-text) the `glyph` part. It styles the ink cells of the large glyphs, and of the plain fallback text, and leaves blank cells with the node's own colors.
- ABI 1.135 gives chart presentations the candlestick parts `candle-rising`, `candle-falling` and `candle-volume` and the box plot parts `box-plot`, `box-median` and `box-outlier`, and gives `pie` nodes `pie-center`, `pie-legend` and `pie-other`. Each layers over the default paint described under [content, choice controls, and motion](#content-choice-controls-and-motion).
- ABI 1.141 gives fields and editors the `preedit` part for an open [input-method composition](workspace-protocol.md#committed-text-and-composition). It layers over the default single underline of the preedit cells, which sit over the text paint; the caret inside the preedit keeps the underline unless the part replaces it.
- Markdown viewers support `markdown-strong`, `markdown-emphasis`, `markdown-strike`, `markdown-code`, `markdown-table-header`, and `markdown-table-line`. They layer in that order over each span's rendered style, so `markdown-strike-style: not strike` removes the strike. `markdown-code` styles inline code, and `markdown-table-line` styles the ` │ ` cell separators. Wrapping, heading rows, link targets, and streamed appends use the same rendered text. ABI 1.121 gives static `markdown` text nodes the same six parts in the same order, resolved in the node's own state, so `#notes:hover { markdown-code-color: blue; }` applies while the pointer is over the node and `!important` wins over `:hover`. Wrapping, resize and stylesheet reloads repaint the parts, and a node without Markdown part declarations keeps its rendered styles.

Labels, rich text, markup, and button captions support `text-align` with `start`, `left`, `center`, `end`, `right`, or `justify`. Use `text-wrap: wrap` to break between words, `unicode` to break at Unicode line-break opportunities ([ABI 1.147](#line-breaking)), and `nowrap` to skip word wrapping. Leading spaces remain part of the first line's text. `text-overflow` selects grapheme-aware `fold`, `clip`, or `ellipsis` for long lines or words. Ellipsis mode also marks overflow caused by spaces at the end of a paragraph. Soft-wrapped lines can justify, and the final line of a paragraph starts at the left. A matching alignment declaration overrides the text value's alignment, and `initial` restores it. An explicit rich-text row reservation still controls the widget height. Text targets follow their painted cells, and an ellipsis has no target.

ABI 1.72 adds `trim_wrap: true` on a `rich_text` node to word-wrap a paragraph and remove leading breakable whitespace from each displayed line. This preserves authored line breaks, nonbreaking spaces, and the styles and targets on visible text. An explicit `text-wrap: nowrap` skips trimming. In Rust, use `AttributedRichText::with_wrap_trim(true)` with `Node::attributed_text`.

Use `line-pad: 2` to leave two cells on both sides of each wrapped line
in a label, button caption, rich-text surface, or Markdown view. The pads
contribute to intrinsic width alongside box padding and borders. At
narrow widths the pads shrink symmetrically to leave a content column.
The inner width controls wrapping, alignment, and Markdown heading jumps.
Inline links and actions use painted glyph cells. `text-wrap: nowrap`
removes line padding for that surface, and `line-pad: initial` clears the
declaration. [Line-padding replay](../tests/fixtures/stylesheet-line-padding.ndjson)

ABI 1.114 adds stylesheet transitions. A `transition` declaration lists
comma-separated `property duration easing delay` entries, for example
`transition: opacity 200ms linear 50ms, width 1s out_cubic`. Durations
and delays accept `s`, `ms` or bare seconds; omitted fields default to one
second, `linear` and no delay. Property names use the declaration names,
including shorthands such as `padding` and `offset`, and the last entry
for a property wins. Easing names follow the pinned table (`none`,
`round`, `linear`, and the `in_`, `out_` and `in_out_` forms of `sine`,
`quad`, `cubic`, `quart`, `quint`, `expo`, `circ`, `back`, `elastic` and
`bounce`); hyphens may replace underscores. `none` or `initial` clears
the list, and a malformed entry rejects the whole stylesheet at its
source offset. When a class, focus, hover, token, theme or stylesheet
change alters a listed property's winning value on a mounted component,
the next frame starts a transition on the session clock from the value
it currently displays. Opacity, text opacity, padding, margins, line
padding, scrollbar sizes, offsets and dimensions in the same unit, and
explicit RGB colors with their alpha interpolate; an unset background or
tint fades from transparent. Easings that overshoot, such as `back` and
`elastic`, never sample a dimension, extremum or non-negative padding
below zero, or line padding below one. Other values, including automatic colors,
`auto` dimensions and mixed units, keep their current value until the
interval ends. Paint and hit testing use the same sample. A new target
restarts from the current sample, reduced motion applies every target
immediately, a dropped declaration applies its target, and unmounting
or changing screens discards the work. Only the active screen moves;
screens drawn beneath a modal show their resolved values. The first frame of a newly mounted component uses
its resolved values. Stylesheet transitions do not use transition IDs
or produce motion events. [Transition replay](../tests/fixtures/stylesheet-transitions.ndjson)

Literal tabs in rendered text advance to the next eight-cell stop on the
source line. Wide graphemes count by display width, and a hard line break
resets the stop. Wrapping, alignment and clipping use the expanded positions.
Visible tab cells carry the source tab's style and inline target.
[Rendered-tab replay](../tests/fixtures/rendered-tabs.ndjson)

Markdown viewers use these rules for their viewport and scroll limits. A heading jump remains anchored through reflow until the user scrolls. Keyboard link navigation follows the visible links in reading order, so a clipped or hidden link cannot take focus.

Multiline editors can enable soft wrapping with `options.soft_wrap: true` or a matching `text-wrap: wrap` declaration. A matching `nowrap` declaration overrides the option. Wrapping preserves the document's original newlines and byte offsets. Up and Down use display cells and keep the preferred column across short rows in either wrapping mode. With soft wrap, Page Up and Page Down also move through visual rows. Clicks and drags map visible cells back to grapheme boundaries. If line numbers are enabled, continuations leave the gutter blank. When space is too narrow for complete line numbers and a text cell, the soft-wrapped editor hides the gutter. Widening the editor restores the gutter and updates pointer mapping. Soft wrapping defaults to false for existing document configurations.

In ABI 1.72, document editors display literal tabs at four-cell stops by default. Set `options.tab_width` to an integer from 1 through 65,535 to change the spacing. Stops are measured from the start of each source line, including on wrapped rows. A tab wider than a wrapped row is clipped to that row. Carets, selection, clicks and scrolling use these same cells. The document value, byte offsets, clipboard and undo history retain literal tabs.

Set `options.tab_mode` to `indent` (the default) to insert the configured indent, `literal` to insert a tab byte, `spaces` to insert spaces through the next stop, or `focus` to move focus with Tab and Shift+Tab. In the Rust API, use `Editor::set_document_tabs` with a positive width and a `DocumentTabMode`.

In ABI 1.111, editors accept three optional cursor decorations, all off by default:

- `options.cursor_line` is a text style (`foreground`, `background`, `bold`) for the caret's source line. It covers every visible row of that line, including soft-wrapped continuations, and extends from the end of the text to the editor's right edge. The line-number gutter keeps its own style. Syntax colors paint over the cursor-line style.
- `options.matching_bracket` is a text style for a `(`, `[` or `{` (or its closing partner) directly after the caret and for its matching partner. The search skips nested pairs of any kind and ignores a closing bracket that does not close the innermost open one, like Textual's TextArea. It styles nothing while text is selected or when the bracket has no partner.
- `options.caret_blink: true` hides and shows the focused caret every 500 ms on the session clock. Focusing the editor, key presses, pastes, and pointer presses and releases over it restart the blink with the caret visible. A read-only editor and a session with reduced motion keep the caret steady.

The selection and the visible caret paint over both styles, so a bracket under the caret shows its bracket style while the caret is hidden or the editor is unfocused. Decorations change only cell styles. Symbols, scroll offsets, hit targets and pointer mapping stay the same. A `cursor_line` or `matching_bracket` style on a masked field or a field with a `template` is rejected. A blinking caret is allowed on any editor. In the Rust API, set the styles with `Editor::set_cursor_decorations` and the blink with `Editor::caret_blink`. The `cursor-line` and `bracket-match` stylesheet parts layer over these styles field by field and can enable a decoration without the option.

After keyboard caret movement or an edit, an unwrapped editor keeps
the caret visible when its viewport changes size. Horizontal scrolling
reveals every cell of the caret glyph when it fits. Wheel panning keeps
the chosen view until the next edit or keyboard movement. Resizing
clamps the panned offsets to the available content and leaves the
document, caret, and selection intact.

Field and document editors support click-to-position and Shift-click to extend selection. A left-button drag stays with the editor when the pointer leaves its visible area. Each drag report beyond an edge scrolls toward that edge while extending the selection. Releasing the button, losing terminal focus, or disabling mouse input ends the drag.

ABI 1.17 advertises `TERMITE_CAP_POINTER_SHAPES`. Use `pointer` in a stylesheet to select a named shape such as `pointer`, `text`, or `crosshair`. The cascade resolves the capture owner or the component at the last tracked pointer position. Widgets supply their default shape when a matching declaration is absent. `default` and `initial` skip the current widget's default and continue through its displayed ancestors. Buttons, checkboxes, switches, radio items, closed selects, pane headers, and inline link or action cells provide a pointing hand where active. Disabled buttons and disabled choice items use `not-allowed`, editors use `text`, and a captured scrollbar thumb uses `grabbing` until release. The `pointer_shape` request returns `{"shape":null}` when the transport should use its own cursor. `set_terminal_pointer_shapes` with `{"enabled":true}` opts a live session into Kitty OSC 22 output on subsequent draws. Browser sessions apply the resolved hint to the screen element.

A translucent foreground blends with the resulting background. For partial blends against an unknown terminal default, Termite uses black as the RGB fallback. Use `color: auto` to select black or white against the known background, falling back to the widget's default foreground when the background is unknown. Output quantizes after composition, and monochrome uses terminal defaults.

## Reactive state

ABI 1.10 advertises `TERMITE_CAP_REACTIVE_STATE`. A session can define validated inputs, read-only computed values, and watcher actions owned by mounted components.

| Operation | Fields besides `op` | Reply |
| --- | --- | --- |
| `define_reactive` | `name`, `value`, optional `rule` | `null` |
| `derive_reactive` | `name`, `expression` | `null` |
| `reactive_value` | `name` | The current value |
| `set_reactive` | `edits` with `name` and `value` per edit | `changed` names once each, in definition order |
| `watch_reactive` | Component `owner`, `name`, numeric `action`, optional `refresh` | `null` |
| `poll_reactive` | None | Next active watcher event or `null` |
| `refresh_component` | Component `key` and `refresh` | `null` |
| `pending_recomposition` | None | Active component identities awaiting a new view submission |

Rules accept any JSON value by default. Use `{"kind":"boolean"}`, `{"kind":"integer","min":0,"max":100}`, or `{"kind":"text","min_length":1,"max_length":12}` to constrain inputs. Bounds are inclusive and optional. Text length counts grapheme clusters, as the field `length` validator does (before ABI 1.143 it counted Unicode scalar values).

Expressions use `copy` with a `value` term, `sum` or `concat` with `terms`, `equals` with `left` and `right` terms, or `choose` with a boolean `condition` name and literal `when_true` and `when_false` results. A term is `{"name":"count"}` or `{"value":1}`. References resolve to earlier definitions. A failed validation or calculation rolls back the full batch.

Watcher events carry the owner key and generation, `action`, `name`, `previous`, and `value`. Repeated edits within one transaction generate at most one notification per changed definition and watcher. Successive transactions preserve their distinct action events. Watchers can apply `update` batches before the next frame to combine paint or layout invalidation. Unmounting an owner clears its registrations and queued notifications.

ABI 1.50 advertises `TERMITE_CAP_REACTIVE_REFRESH`. Use the optional
`refresh` field on a watcher, or request it directly on a mounted
component. `paint` requests repaint, `layout` requests arrangement and
repaint, and `recompose` asks the host to build and submit a new keyed
view. The default `none` registers the watcher action alone. Paint and
layout requests coalesce before the next frame. Composition requests
coalesce per mount generation and remain visible to the active screen
until a successful `submit` or unmount. Invalid transactions and unchanged
values generate no refresh work.

## Describe the view

Each node has a unique numeric `key`, a `kind`, and optional `id`, `classes`, and `style`.
In ABI 1.80, any node can also set `maximizable` to allow or forbid [screen maximize](workspace-protocol.md#navigation-and-command-discovery).

| Node kind | Fields |
| --- | --- |
| `row`, `column` | `children`, optional `item_grid` and `focusable` ([focusable containers](#focusable-containers), ABI 1.126) |
| `label` | `text` |
| `rich_text` | `spans`, optional `align`, `overflow`, `scroll_x`, `scroll_y`, and `rows` |
| `markup` | trusted `source` and optional `rows` |
| `button` | `text`, `action`, optional `disabled` |
| `grid` | `columns`, `rows`, optional `column_gap`, `row_gap` and `focusable`, and `children` containing `column`, `row`, `node`, optional `column_span` and `row_span` |
| `dock` | `content` node and `docks` containing `edge`, `length`, and `node` |
| `layers` | `base` node and `overlays` containing `x`, `y`, `columns`, `rows`, and `node` |
| `scroll` | `columns` and `rows` of the content extent, optional `x` and `y` offsets, and `content` node |
| `split` | `panes` containing `node`, optional `size`, `min`, `max`, `collapsible` and `collapsed`, and optional `orientation`, `step` and `keyboard` ([split panes](#split-panes), ABI 1.130) |
| `canvas` | `commands` containing `x`, `y`, `text`, and `style` |
| `big_text` | `text`, optional `font` (`block` or `half`) and `align` (`start`, `center` or `end`) ([big-digit text](#big-digit-text), ABI 1.132) |

A grid track is `{"cells": 4}` or `{"fraction": 1}`. The grid reserves gutters first, then allocates fixed tracks in declaration order. It divides the remaining cells by fractional weight and assigns leftover cells to the first positive fractional tracks in declaration order. A child spanning multiple tracks occupies the intervening gutters. Dock edges are `top`, `right`, `bottom`, and `left`. Each dock reserves its length from the area remaining after earlier docks, and the content receives the final rectangle.

Update records have `key` and `property`. Use a `value` for text or style changes, and `x` and `y` for scroll changes. A null style removes the inline override. The batch is atomic, and a paint-only update reuses the arranged geometry.

Use `label` for literal static text and `markup` or `rich_text` for
styled content. Update a mounted label or button with the `text`
property. Layout-sensitive styles can trigger remeasurement, so
wrapped text and automatic sizes reposition siblings before the
next frame. To replace styled content, submit the new `markup` or
`rich_text` at the same key and node kind.

Changing `content-align` through a stylesheet reload or state selector
recomputes measured text bounds before painting and hit testing.

A `rich_text` node can act as a paragraph viewport. Set `rows` to
reserve its height. `scroll_y` skips rendered lines after wrapping,
and `scroll_x` crops display columns. Use stylesheet padding, border
and caption options for a framed paragraph. Span styling and targets
follow the visible cells.

### Deferred and staged mounting

In ABI 1.104, a node can set `mount` to `immediate` (the default),
`deferred` or `staged`. Nodes that omit it mount as before.

- A `deferred` child of a `row` or `column` stays out of the active tree
  until a frame has been painted without it. It mounts right after that
  frame, so the next frame includes it. A deferred root, or a deferred
  child of any other node kind, is rejected.
- A `staged` `row` or `column` mounts with its parent, but its children
  mount one at a time in authored order. The first child mounts after the
  container's first frame. Each later child mounts on a later clock step,
  at least `stage_interval_ms` after the previous one. The interval
  defaults to 20 ms and must be nonzero. A step is an `advance_clock` or
  any frame refresh, which also covers the realtime clock of live and
  browser sessions. A step mounts at most one child per stage, however far
  the clock moves. `stage_interval_ms` without `staged` is rejected.

A pending node takes part in key validation, but queries, focus, layout,
hit testing, updates, timers and workers ignore it until it mounts. Its
submit reply omits it. A later `submit` keeps nodes that are already
mounted, and keeps a stage's timing while its container stays mounted.
Removing the parent discards its pending nodes. Each screen keeps its own
pending nodes, and a suspended screen resumes them when it is shown again.
A node below a released subtree that is itself deferred or staged waits for
its own frame or step.

`{"op":"poll_deferred_mounts"}` returns
`{"lifecycle": [...], "pending": [keys]}`. `lifecycle` holds the mount
events since the previous poll, in the same shape as the `submit` reply.
`pending` lists the keys still waiting on the active screen, in the order
they became pending. A `draw` reply lists the components after the frame,
so it can already include nodes that the drawn frame left out.

## Scroll regions

ABI 1.11 advertises `TERMITE_CAP_SCROLL_REGIONS`. A `scroll` node lays out its child against the configured content extent and clips it to the allocated viewport. Wheel input and arrows reach the nearest enclosing region that can move after the target widget has handled its own input. Editors, choice lists, trees, tables, Markdown views, and logs forward each wheel axis that leaves their own offset unchanged. Page Up and Page Down move by one viewport height. Home and End move to the vertical limits. Focus on a descendant reveals it through nested regions. A caller can also explicitly focus the scroll node to scroll content that contains no controls. Scroll nodes leave ordinary Tab traversal to their descendants.

| Operation | Fields besides `op` | Reply |
| --- | --- | --- |
| `scroll_state` | Scroll node `key` | Effective `x`, `y`, `max_x`, `max_y` and viewport `columns` and `rows`, plus `anchor` for an anchored region |
| `anchor_scroll` | Scroll region `key`, optional `anchor` (ABI 1.117) | `null`. Anchors the region to its vertical end, or clears the anchor when `anchor` is `false` |
| `scroll_to` | Scroll node `key`, `x`, `y`, optional `force` and `motion` | `null`. Sets the absolute offset within the current limits |
| `scroll_by` | Scroll node `key`, optional signed `x` and `y`, `force` and `motion` | `null`. Moves relative to the current offset |
| `reveal_component` | Descendant `key`, optional `force`, `align` and `motion` | `changed`. Whether an enclosing region moved or will move |

Offsets clamp after an arranged viewport grows or content shrinks. The clamped position is retained on later resizes. Public frame geometry continues to report visible entries, including clipped edges.

ABI 1.18 advertises `TERMITE_CAP_FORCE_SCROLL`. The `force` boolean defaults to `false`. Set it to `true` to move along locked axes within their geometric limits while keeping the stylesheet overflow policy in effect. Native Rust passes `ScrollOptions::default().forced()` to `Session::scroll_to_with` and `Session::reveal_component_with`. A diagonal wheel event routes each axis to the nearest enclosing region whose offset can move in that direction.

Reveal works from the inner owner outward. Each outer owner reveals the
part of the target that can fit within the inner viewports. A target fully
clipped by a locked inner viewport leaves the outer offset alone.

ABI 1.87 adds aligned reveal and timed scrolling. `align` sets `x` and
`y` to `nearest`, `center`, or `start`; both default to `nearest`, which
is the existing reveal. Placement uses the target's arranged bounds and
each owner's effective viewport. A target larger than the viewport keeps
its leading edge visible. Centering rounds a half-cell remainder toward
the leading edge. With nested owners, the inner destination is computed
first and the outer owner places the part of the target that remains
visible. Locked axes stay put unless `force` is set.

In `scroll_to` and `scroll_by`, `x` and `y` are optional, and an omitted
axis is left unchanged. `scroll_by` adds signed deltas to the current
offset, including the sampled offset of a moving axis.
Add `motion` to move over time on the session clock:
`{"timing": {"millis": 300}}` or `{"timing": {"speed": 20}}` in cells per
second over the largest axis change, with an optional `easing` (`linear`,
`ease_in`, `ease_out`, or `ease_in_out`) and an optional `action`. Each
axis moves independently: a new request replaces only the axes it
names, and any other axis continues. Paint, pointer targets,
`scroll_state` and scrollbars use the sampled offset. A resize or
content change clamps destinations to the new extent. Wheel, keyboard
and scrollbar input, an immediate `scroll_to` or `scroll_by`, and a reveal
that moves an axis stop motion on the axes they change. Reduced motion or
a zero duration moves immediately.

When every axis started by a request reaches its destination, the
`action` is queued once for `poll_runtime` as
`{"kind":"scroll_complete","owner":...,"generation":...,"action":...}`.
The owner is the scroll node for `scroll_to` and `scroll_by`, and the
revealed descendant for `reveal_component`. A request that moves nothing
completes immediately. If any of its axes is replaced or stopped, or its
owner or a moving region unmounts, the action is discarded. A region on
an inactive screen is not sampled. When the screen returns, its motion
continues on the session clock. Native Rust provides
`Session::scroll_to_with`, `Session::scroll_by`, and
`Session::reveal_component_with`, using `ScrollOptions`, `ScrollMotion`,
`RevealAlignment` and `RevealPlacement`. Completion arrives as
`RuntimeEvent::ScrollComplete`.

ABI 1.12 advertises `TERMITE_CAP_SCROLLBARS`. A `scroll` node can include a `scrollbars` object. It accepts `horizontal` and `vertical` settings with `visibility` of `hidden`, `auto`, or `always` and a `thickness` in cells. The default hides both scrollbars. `stable_gutter: true` reserves space for an enabled axis even when its automatic bar is hidden. Right and bottom gutters reduce the reported content viewport, and occupied cells are clipped to that viewport. A small viewport always retains at least one content cell per axis.

The optional `track`, `thumb`, and `corner` values use the same style format as nodes. Thumbs show the visible fraction and move with the offset. Pressing a track outside its thumb scrolls by one viewport. Native Rust uses `Node::scroll_with_scrollbars` with `Scrollbars`.

ABI 1.13 advertises `TERMITE_CAP_SCROLLBAR_INTERACTION`. A primary-button press on a thumb captures the pointer for that scrollbar. Dragging beyond a track reaches the corresponding scroll limit. Release, loss of terminal focus, and explicit application capture end the drag. The optional `hover_track`, `hover_thumb`, `active_track`, and `active_thumb` styles override the base styles. An omitted active style falls back to hover, then base.

ABI 1.14 advertises `TERMITE_CAP_SCROLLBAR_STYLESHEET`. Stylesheets can override scrollbar geometry with `scrollbar-visibility: visible | hidden`, `scrollbar-gutter: auto | stable`, and `scrollbar-size` followed by horizontal and vertical cell counts. `scrollbar-size-horizontal` and `scrollbar-size-vertical` target one axis. Stylesheet stable gutters reserve the vertical gutter. A hidden scrollbar still allows scrolling.

Use `scrollbar-background` for the track, `scrollbar-color` for the thumb, and `scrollbar-corner-color` for the intersection. Track and thumb colors also accept the `-hover` and `-active` variants. The cascade applies selector specificity, source order, and `!important`. Color declarations support theme tokens and terminal color fallbacks. `initial` returns to the node's configured setting. Hiding a scrollbar ends any drag on its thumb.

Styles contain `foreground`, `background`, and `bold`. Color codes match the C header. Stylesheet declarations support `color`, `background`, and `bold`, with type, universal, ID, class, focus and disabled selectors, and child and descendant combinators. Color values include `default`, `white`, `cyan`, `#RRGGBB`, and `var(--token)`. Missing tokens let the next valid declaration apply. `initial` restores the theme property. Indexed mode maps RGB to the xterm color cube.

The [shared fixture](../tests/fixtures/dashboard.ndjson) contains a complete dashboard replay that uses this protocol. Run it with the [staged consumer check](../tests/verify-consumers.sh).

### End-anchored scroll regions

ABI 1.117 adds `anchor_scroll` for chat logs, feeds and other regions that
grow at the end. It accepts an explicit `scroll` node or a row or column that
a stylesheet makes scrollable. `anchor` defaults to `true`. Anchoring moves the
region to its vertical end at once and stops vertical motion. While it
follows, each layout keeps the offset at the new end when children are
appended or grow, the content extent grows, or the viewport shrinks. A wheel,
keyboard, scrollbar, `scroll_to`, `scroll_by`, reveal or timed scroll that
leaves the end releases the anchor and keeps the position. An offset that
returns to the end, including through a clamp after content shrinks, resumes
following. A scroll that stays at the end keeps following. `scroll_state`
reports `"anchor": "following"` or `"anchor": "released"` for an anchored
region and omits the field otherwise, so other replies are unchanged.
`{"anchor": false}` clears the anchor and keeps the offset. Unmounting the
region drops its anchor. A region with the same key on another screen has its
own anchor, so anchoring or clearing one leaves the other unchanged. A timed
scroll judges each vertical sample against the extent it was computed in, so a
sample that reaches the end keeps following even when content grows before the
next paint; a sample that moves only the horizontal offset leaves the anchor
unchanged. The anchor follows the geometric end even when stylesheet
overflow locks the vertical axis. An explicit `scroll` node still takes its
submitted `y` on each submit while released. The horizontal offset is
unchanged. `anchor_scroll` rejects unknown keys and components that are not
scroll regions. Native Rust provides `Session::anchor_scroll`,
`Session::scroll_anchor` and `ScrollAnchor`.
[Anchor replay](../tests/fixtures/scroll-anchor.ndjson)

## Content, choice controls, and motion

ABI 1.3 adds `TERMITE_CAP_CONTENT_DOCUMENT` (bit 2) to
`termite_capabilities`. C++ exposes `Session::capabilities()`, Python
`Session.capabilities`, Go `termite.Capabilities()`, and Lua
`termite.capabilities()`. The same document request and reply functions
carry these operations.

Use the named flags when checking for dashboard and interaction
documents. C and C++ use `TERMITE_CAP_DASHBOARD_DOCUMENT` and
`TERMITE_CAP_INTERACTION_DOCUMENT`. Python and Lua expose the same
names without the `TERMITE_` prefix. Go uses
`CapabilityDashboardDocument` and `CapabilityInteractionDocument`.
The [C header](../crates/termite-ffi/include/termite.h) lists the
bit values returned by the loaded library.

Use `poll_interaction` to dispatch input to mounted controls. `poll_widget`
returns the next widget event as `{"key": 3, "generation": 7, "outcome": {...}}`, or `null`.
Common outcome kinds are `edit`, `scrolled`, `cursor`, `chosen`, and
`activated`; the sections below add the outcomes of other widgets. Cursor and activation outcomes contain `item`. A choice
outcome includes the selected keys in view order.

- An `editor` node takes `mode` (`field` or `document`), an optional
  `value` and `rows`, and an optional `options` object with `read_only`,
  `validation`, `placeholder`, `mask`, `line_numbers`, `indent`,
  `suggestions`, the built-in lexical `syntax` profiles `rust` and
  `json`, and a grammar-backed `syntax_profile` name (see
  [editor syntax profiles](#editor-syntax-profiles)). Validation accepts `none`, `required`, `digits`, or
  `{"length":{"min":1,"max":5}}`. `widget_state` takes `key` and returns
  the editor value, cursor and selection as UTF-8 byte offsets, scroll offsets
  and matching suggestions, plus `preedit` (`text` and a byte-offset
  `caret`) while an input-method composition is open (ABI 1.144).
  Masking applies to rendered cells.
- ABI 1.143 adds cluster and column units to the editor `widget_state`:
  `cursor_grapheme` (the number of grapheme clusters before the cursor),
  `selection_graphemes` (the selection as `[start, end]` cluster indices)
  and `cursor_column` (the caret's column on its source line in cells under
  the session's width profile, with document tabs expanded, mask glyphs for
  a masked field and the formatted display for a template field; the
  line-number gutter and soft-wrapped rows are not counted). The byte
  offsets are unchanged.
- ABI 1.143 adds the editor option `word_movement` (default `false`). When
  it is `true`, Ctrl or Alt (not both) with Left or Right moves the caret to
  the previous word start or the next word end, crossing line breaks, and
  Shift extends the selection; Ctrl or Alt with Backspace or Delete deletes
  to the same place (or deletes the selection). Alt+B, Alt+F and Alt+D, which
  macOS terminals send for Option+Left, Option+Right and Option+Delete, do the
  same. Words are UAX #29 word segments with a letter, digit or symbol;
  spaces, punctuation and invisible format characters are skipped, and
  Chinese, Japanese and Thai text steps one cluster at a time. A masked
  field moves and deletes to the start or end of the value, and a field
  with a `template` keeps its group keys. Without the option these keys
  stay unclaimed, so application bindings receive them as before. Each
  deletion is one undo step.
  `apply_editor_suggestion` applies a current match by widget `key` and
  zero-based `index`, then scrolls the field to reveal the caret.
- ABI 1.30 advertises `TERMITE_CAP_FIELD_VALIDATORS`. A field can specify
  an ordered `validators` array. Rule kinds are `required`, `digits`,
  `length`, `integer`, and `number`. Length counts graphemes.
  Length, integer, and number rules accept optional inclusive `min`
  and `max` bounds. Integer rules use signed 64-bit values, and number
  rules accept finite double-precision values. Set `allow_empty: true`
  to accept an empty value. The original `validation` rule runs first.
  `validate_field` takes a field `key` and returns `valid` and an ordered
  `failures` array with `code` and `message`. Enter submits on success
  or emits the first failure's existing `validation_error` event.
  Rust exposes `Editor::set_validators` and `Session::validate_field`.
- ABI 1.31 advertises `TERMITE_CAP_INPUT_TEMPLATES`. Set a field's
  `template` option to a pattern such as `>(AA)-99h;_`. Required and
  optional slots use `A/a` for ASCII letters, `N/n` for alphanumeric
  characters, `X/x` for printable non-space graphemes, `9/0` for
  digits, `D/d` for nonzero digits, `H/h` for hexadecimal, and
  `B/b` for binary. `#` optionally accepts a digit or sign.
  Use `>`, `<`, and `!` to switch to uppercase, lowercase, and
  unchanged input. Other characters are separators. A backslash escapes
  a literal, and an optional semicolon suffix picks a one-cell blank
  marker. Unfilled trailing slots appear on screen as blanks without
  being added to the submitted value.

  The field accepts raw or formatted paste. Typing and pointer caret
  placement skip separators. Invalid edits preserve text and history.
  Enter checks required slots before other validators. Use either a
  template or the password `mask` option. Rust exposes
  `InputTemplate::parse` and `Editor::set_template`.

  ABI 1.88 shows a template field's `placeholder` by position. Its
  graphemes are indexed by template position, counting separators, and
  each empty editable slot shows the grapheme at its position in a
  subdued color. Separators always come from the template, and slots
  beyond the placeholder show the blank marker. Control or zero-width
  graphemes also show the blank marker, as does the whole field when a
  placeholder grapheme would join a neighbouring cell. Measurement, paint,
  scrolling, caret placement and pointer hits use the same display, so
  wide placeholder graphemes take two cells. A click past the stored
  value places the cursor at its end. Submitting a new placeholder for a
  mounted field keeps its value, cursor, selection, validation state and
  undo history. Without a placeholder, template fields paint as before.

  ABI 1.89 adds group commands to template fields. A run of
  separators divides the template into editable groups. Ctrl+Left and
  Ctrl+Right move between the start of the value, each group start,
  and the end of the stored value. Add Shift to extend the selection.
  Ctrl+W clears slots back to the current group start, or clears the
  previous group from a group start. Ctrl+Backspace and Alt+Backspace
  clear slots to the end of the current group. A selection is cleared
  instead when present. Each deletion keeps separators, makes one undo
  entry and respects `read_only`. Registered key bindings for the same
  shortcut take precedence.
- ABI 1.32 advertises `TERMITE_CAP_VALIDATION_EVENTS`. Set a field's
  `validate_on` to any combination of `changed`, `blur`, and
  `submitted`. The next `poll_widget` events include
  `field_validation` with the trigger, `valid`, and the ordered
  `failures` array. Change and submit diagnostics follow their edit
  events. Blur reports the value of the field leaving focus, including
  when its screen is suspended. Omitting `validate_on` keeps the
  existing edit event stream. Enter continues to validate before
  submission regardless of which events the field publishes.
- ABI 1.33 advertises `TERMITE_CAP_PATTERN_VALIDATORS`. Use a
  `{"kind":"regex","pattern":"[A-Z]{2}[0-9]{3}"}` rule to match the
  entire field. Patterns use Rust regex syntax and are compiled when
  the view is submitted. Invalid patterns reject the view. Use a
  `{"kind":"url"}` rule for an absolute URL with a host. URL validation
  checks syntax, including Unicode identifiers and IPv6 literals.
  Both rules report through the same validation query and events.
  Rust exposes `FieldPattern::new` for compiled patterns.
- ABI 1.34 advertises `TERMITE_CAP_HOST_VALIDATORS`. Add a
  `{"kind":"host","id":7}` rule to run app-defined validation. Use
  `begin_field_validation` with the field key to read a ticket,
  a snapshot of the field value, and the ordered validator IDs.
  The operation returns null when no host results are pending.
  The application evaluates the snapshot and sends
  `finish_field_validation` with the `key`, `ticket`, and `results`, one
  per validator ID. A result has a `validator` and optional `error` string.
  A missing or null error accepts the value. Invalid result batches
  leave the pending request intact. Stale or already used tickets
  return `accepted: false`.

  Enter waits for pending validators to accept the current revision.
  Rejections appear in ordinary validation diagnostics with the
  validator ID and supplied detail. Edits, undo, and validator changes
  invalidate earlier results. Host calls use the session owner thread
  and may evaluate the snapshot on a separate worker.
- ABI 1.90 adds host completion providers. Set a field's `completion`
  option to `{"provider":7}`, optionally with `case_sensitive` (default
  `true`) and `cache`, the number of values to remember (default `0`,
  at most 256). Static `suggestions` and `apply_editor_suggestion`
  are unchanged. `begin_field_completion` takes the field key and
  returns `{"ticket":{"generation":2,"provider":7,"revision":3},"value":"ab"}`
  for the current nonempty value, or null when nothing is pending.
  Repeated calls return the same ticket until the value changes, so each
  revision has at most one request. Send `finish_field_completion` with
  the key, ticket and `completion` text, or null for no completion.
  Results from an earlier value revision, provider or mount return
  `accepted: false` and leave the current preview intact.

  The runtime compares the completion with the value exactly or with
  full Unicode case folding. A match must end on a grapheme boundary of
  the completion. A result that does not match, or equals the value,
  clears the preview. Line breaks in the completion become spaces, and
  text over the field limit is rejected without consuming the ticket.
  A focused field paints the remaining suffix in subdued text after its
  value, with the caret on the first suffix cell. Masked fields paint
  the mask for each suffix grapheme. The stored value and its
  validation are unchanged. With a cache, results for a value,
  including empty results, are reused for any later value with the same
  normalized text, so `begin_field_completion` returns null.
  `widget_state` adds `completion` with `provider`, `revision`,
  `pending`, the canonical `completion`, the painted `suffix`, and
  whether the result is `cached`.

  Right with a collapsed caret at the end of the value accepts a visible
  completion and stores its canonical text as one undoable edit. The
  field reveals the new caret. An application shortcut bound to Right
  takes precedence. Shift+Right, a read-only field, or a caret before
  the end keep ordinary caret movement. Resubmitting a field with the
  same provider options keeps the pending ticket and cache. Changing
  them starts a new revision. A field with a `template` or in document
  mode rejects the option. Rust exposes `FieldCompletion`,
  `Editor::set_completion`, `Session::begin_field_completion`, and
  `Session::finish_field_completion`.
- ABI 1.120 adds input restrictions. Set a field's `restrict` option to
  an object with any of `type` (`text`, `integer` or `number`, default
  `text`), `pattern`, `max_length` and `bell` (default `false`). The
  `integer` type accepts an optional sign and digits with single
  underscores between them, and `number` also accepts a fraction and an
  exponent. Both accept partial values such as `-` or `1e`. `pattern` is
  a Rust regex that must match the whole value, and `max_length` is a
  positive number of graphemes. Each typed character, paste, deletion,
  cut, applied suggestion and accepted completion is checked against the
  value it would produce. A rejected edit keeps the value, cursor,
  selection, undo and redo history, and validation state, and reports one
  `restricted` edit event instead of `changed`. No `field_validation`
  event follows it. A paste is accepted or rejected as a whole. With
  `bell: true`, each rejection also rings the bell on a live terminal. A
  headless or browser session reports the event without a bell.
  Submitted values, undo and redo are not checked, so an existing value
  is kept until an edit changes it. Restrictions are independent of
  `validators`. Pair `type: "integer"` with an `integer` validator to
  check the submitted value. A field with a `template` or in document
  mode rejects the option, as do `max_length: 0`, an unknown `type` and
  an invalid pattern. Rust exposes `FieldRestriction`, `FieldInputType`,
  `Editor::set_restriction` and `EditEvent::Restricted`.
- ABI 1.125 adds field suggestion menus. Set a field's
  `suggestion_menu` option to `true`, or to an object with `rows` (a
  positive number of visible candidate rows, default 6), to list the
  field's candidates in a floating menu while it has focus. The menu uses
  the floating select's surface, so it paints over the screen below
  popovers, tooltips and notifications, owns pointer input over its rows,
  and has one cell of padding on each side. It is as wide as the field
  and sits on the rows below it, or above it when the rows below would
  leave the screen, then clamps to the screen. Candidates are the
  provider's visible `completion` first, then the matching static
  `suggestions` (case-sensitive prefix up to the caret) in their order,
  without duplicates or the current value. An edit that changes the value
  (typing, paste, deletion, cut, undo and redo) opens the menu with its
  first candidate highlighted, and an edit that empties the field closes
  it. The menu shows only while at least one candidate matches, so a
  provider result that arrives later shows it. Down opens a closed menu
  that has candidates, including on an empty field. While the menu is
  open, Up and Down move the highlight without wrapping and scroll it into
  view, Enter or Tab accepts it, and Escape closes the menu without
  changing the value. These keys without modifiers win over application
  shortcuts only while the menu is open (or, for Down, while it can
  open); otherwise Enter submits, Tab moves focus and shortcuts apply as
  usual. A primary press on a row accepts that row, the wheel scrolls the
  rows without moving the highlight, a press on the field moves the caret
  and keeps the menu, and a press anywhere else closes it. Losing focus
  closes the menu. Accepting replaces the whole value as one undoable
  edit, puts the caret at its end, closes the menu and reports the same
  `changed` edit and `field_validation` events as typing. A candidate the
  field's `restrict` option rejects reports `restricted` like
  `apply_editor_suggestion`, keeps the value and keeps the menu open with
  that candidate highlighted. Masked fields, fields with a `template` and
  document editors reject the option; a field that is later masked or
  read-only keeps its menu closed. `widget_state` adds `suggestion_menu`
  with `open`, the `highlighted` candidate index (null while closed),
  `scroll`, the current `candidates` and the painted `bounds` (`x`, `y`,
  `width`, `height`, or null). Rows report the `pointer` shape and the
  field keeps `text`. The `suggestion-menu` part styles every row and
  `suggestion-menu-highlight` styles the highlighted row over a default
  bright cyan bold highlight. Rust exposes `FieldSuggestionMenu`,
  `Editor::set_suggestion_menu`, `Editor::suggestion_menu_candidates`,
  `Session::field_suggestion_menu` and `FieldSuggestionMenuState`.
- A `choice` node takes `control` (`checkbox`, `switch`, `radio`, `select`,
  `options`, `multi_select`, or `list`), `items` with a unique numeric
  `key`, `label`, and optional `disabled`, and an optional `rows`.
  ABI 1.118 lets `options` and `multi_select` items set
  `separator: true` with no label. A separator occupies one row and
  paints a muted horizontal rule across the control. Like a disabled
  row, it is skipped by arrow keys, paging, Home, End and search,
  ignores clicks, and cannot be selected. It measures zero columns.
  Other controls, labeled separators, and selected separator keys are
  rejected. Rust exposes `ChoiceItem::new`, `ChoiceItem::separator`,
  and the public `separator` field.
  `widget_state` returns the cursor key, selected keys, and expanded state.
  A select menu closes on Escape or when focus moves to another control.
  Dismissal keeps the committed selection and restores its cursor.
  Visible choices use the allocated viewport when it is shorter than
  `rows`. Arrow keys skip disabled items and reveal the cursor. The
  wheel pans without moving the cursor or changing selection. A click
  uses the displayed row and blank rows do not activate hidden items.
  A plain label uses its first line for measurement and paint, including
  the committed Select preview. Additional lines do not consume choice rows.
  Replacing a mounted choice retains enabled cursor and selection keys.
  In ABI 1.75, option lists and multi-select lists use Home and End to
  highlight the first and last enabled options. Page Up and Page Down
  advance by the allocated row count and skip disabled options in the
  direction of travel. If no enabled option remains in that direction,
  the highlight clears and the committed selection is retained. The
  next Page Up or Page Down starts at the first or last enabled option.
  ABI 1.76 lets checkbox and radio controls set `button_first: false`
  to put the indicator after the first line of the label. It removes
  trailing whitespace from that line and keeps the entire row
  clickable. Rust exposes `Choice::with_button_first`.
- ABI 1.78 adds optional fields for `select` choices. Other controls
  reject them. The default `presentation: "inline"` keeps the existing
  reflowing menu. `presentation: "floating"` keeps the arranged control
  in place and draws the open menu over the active screen, starting
  below the control. The menu uses the control's width. It shifts up,
  across the control if needed, to stay inside the screen or modal and
  is clipped to it horizontally. For a floating select, `rows` is the
  menu height including any border and defaults to 12. The same visible
  rectangle receives clicks, wheel movement and pointer shapes. Clicks
  on borders or disabled rows do not commit, and a click on the control
  closes the menu. The menu closes without committing when focus moves,
  the control scrolls out of view, its screen is suspended or the
  control is unmounted. `widget_state` reports the visible `menu` bounds
  or `null`.
  `appearance: "bordered"` draws a one-cell border around the floating
  control and its menu, making the control three rows tall. The default
  `compact` uses one row and no borders.
  `search: true` works in both presentations. While the menu is open,
  printable keys without Control, Alt or Super extend a case-insensitive
  substring search of option labels. The cursor moves to the enabled
  match that starts earliest in its label (counted in grapheme clusters),
  then the first in menu order.
  A query with no match leaves the cursor in place. The committed value
  changes only on Enter or click. Space adds to a non-empty query and
  otherwise activates. The query resets 700 ms after its last key on the
  session clock, and whenever the menu opens or closes. `widget_state`
  reports the active `query`.
  `prompt` replaces the "Choose" text shown when no value is committed.
  `value_policy: "clearable"` adds a first menu row that shows the
  prompt in a subdued color. Committing it removes the value, closes the
  menu and emits one `select_cleared` outcome. Committing it again only
  closes the menu. A clearable select with no options opens with just
  that row. `widget_state` reports `blank_highlighted` when the cursor is
  on it. `value_policy: "required"` commits the requested option, or the
  first enabled one, and offers no clear row. A required select rejects
  an explicit empty `selected` and option lists without an enabled
  option. Replacing the options keeps a committed key while it is still
  enabled. Otherwise a required select commits its first enabled
  option and a clearable select clears its value. Rust exposes
  `Choice::with_presentation`, `with_appearance`, `with_search`,
  `with_prompt` and `with_value_policy`.
  The default policy is `sticky`: the select starts empty and keeps a
  committed value once one is chosen. ABI 1.149 names it; before, the
  default was called `legacy`, which Termite 0.7 no longer accepts.
  `widget_state` reports the `value_policy` of every select from ABI
  1.149, including the default.
- ABI 1.93 adds `radio_mode` to `radio` choices. Other controls
  reject it. The default `commit_on_move` keeps the existing contract:
  an enabled item is always committed and arrow keys commit as they move.
  ABI 1.149 names it; before, the default was called `legacy`, which
  Termite 0.7 no longer accepts.
  Both opt-in modes start unchecked unless `selected` names keys, accept
  an empty `selected`, and may commit a disabled item. `widget_state`
  reports the `radio_mode` of every radio from ABI 1.149, and of an
  opt-in radio before.
  `standalone` requires exactly one item. Space, Enter and a click on
  the enabled item toggle it and emit one `chosen` outcome with the item
  key and the resulting `[]` or one-key selection. Arrow keys leave the
  value unchanged.
  `set` is one focus stop with an enabled cursor and an optional
  committed key. Arrow keys move the cursor, wrap, skip disabled rows
  and emit `cursor` outcomes without committing. Space or Enter commits
  the cursor row. A click on an enabled row moves the cursor and commits
  that row. Committing the committed row again emits nothing, so a click
  on it only reports any cursor movement. When focused, the cursor row is
  drawn in the cursor style, independent of the `(*)` marker. If
  `selected` names several keys, the first in display order is
  committed, even when disabled. The cursor starts on the committed row
  when it is enabled and otherwise on the first enabled row. Replacing a
  set under the same key keeps the committed key while that item still
  exists and keeps the cursor while its row is enabled. Changing
  `radio_mode` starts from the replacement's own state.

  `set_radio_value` takes `key`, `item`, `value` and an optional
  `generation` and returns `{"changed": bool}`. A standalone radio
  takes the requested value. In a set, `true` commits the item and moves
  the cursor to it when it is enabled, and `false` on the committed item
  keeps it. A change queues one `chosen` widget event. A `generation`
  that is not the current mount of `key` changes nothing. Unknown items,
  `commit_on_move` radios and other controls are rejected without changing state.
  Rust exposes `RadioMode`, `Choice::with_radio_mode` and
  `Session::set_radio_value`.

- ABI 1.116 adds opt-in structured items to `list` choices. An item
  may carry `children`, an array of scene nodes, in place of `label`.
  When any item has children, the list mounts each item as a keyed
  owner whose children are laid out as a column, and plain items in the
  same list become one-row owners that use the first line of their
  label. Every item needs exactly one of `label` or non-empty
  `children`. Item keys are node keys and share the view's uniqueness
  rule. `button_first`, select options, an item `styled_label` and more
  than one `selected` key are rejected as an invalid widget. `children` on any other
  control, and a plain item without `label` in a list with no
  structured items, stay syntax errors as before. `rows` is the viewport height and
  defaults to 1. Each item is measured at the allocated width, so
  wrapping children grow their item when the list narrows. The same
  measured rectangles place items, clip them to the viewport, reveal
  the cursor, address clicks and bound the wheel. Up and Down step
  through enabled items and wrap, Home and End move to the first and
  last enabled item, and Enter or Space activates the cursor item.
  Each move emits `cursor` and activation emits `activated` with the
  item key and selects it. A click on a non-interactive descendant of
  an enabled item activates that item and focuses the list. A disabled
  item disables everything inside it: its buttons and controls cannot
  take focus, Tab skips them, and a click anywhere in the item does
  nothing, while the wheel over it pans the list. Buttons, controls, links and scroll
  containers inside an enabled item handle their own clicks without activating
  the item. When focus moves to a descendant of an item, the list
  scrolls by the fewest rows that show the descendant, and the cursor
  stays where it was. Only a scroll container inside an item takes the wheel; over
  a button or another control the wheel still pans the list. The wheel
  pans by rows, emits `scrolled` with the row
  offset, and leaves the cursor and selection in place until the next
  key move reveals the cursor again. The focused cursor item paints a
  blue background under children that have no background of their own,
  and disabled items use a dim foreground. `widget_state` adds
  `structured: true`, the retained `scroll` offset, and `items` as
  `[key, top, height]` rows in content coordinates. Replacing the list
  keeps the cursor and selected key while they still name enabled
  items, and children keep their keyed state when items move. As with
  other choices, the retained selection wins over a `selected` key in
  the replacement: the replacement's `selected` applies only to the
  first mount, and a replacement drops the selection when the retained
  key is gone or disabled. A structured item may also give
  `"label": null` to mean no label. Rust
  exposes `StructuredList`, `ListItem::new`, `ListItem::label`,
  `ListItem::disabled`, `Node::structured_list` and
  `Session::structured_list`.

ABI 1.112 adds opt-in styled labels. A `button`, each `choice` item,
each `tree` entry and each `panes` item accept an optional
`styled_label`; a `select` accepts an optional `styled_prompt`. Each
value is a plain string, a list of attributed spans as in `rich_text`,
or `{"markup": "..."}`. Without it, the plain `text`, `label` or
`prompt` field is shown literally, brackets included. Intrinsic width,
row sizing, painting and hit cells use the same grapheme layout, and a
clipped wide glyph is neither painted nor hit. Explicit span colors and
attributes apply over the control's base style; the colors and weight a
control reserves for its cursor, focus, active tab or disabled state
replace span colors while keeping span attributes.
Buttons paint their first line. Choice rows, the select preview, the
clear row, the open menu row and tree entries use the first line;
checkbox and radio labels with `button_first: false` drop trailing
whitespace before the indicator. A styled tab paints its first line in
a slot as wide as its widest line plus padding and keeps one row. A
styled collapsible title word-wraps at the content width, reserves all
its rows ahead of the body, and every title row toggles the pane; the
configured symbol leads the first row. A styled prompt is one line.
Labels with control characters other than tab and line breaks, an
empty link target or invalid markup reject the submission and keep
the retained state. A keyed replacement updates a label while focus,
selection, cursor, open state and the active pane stay with the key.
A primary press and release on the same explicit inline target in a
styled label, under the same mounted owner and item, queue a
`text_activated` widget outcome. A button still returns its action on
that release. For choices, trees and pane captions, such a press
defers the control's own press outcome to the matching release, after
the `text_activated` outcome, while focus moves to the control on the
press; releasing elsewhere cancels both.
Disabled buttons report neither. An inline target on a disabled
option of an enabled list still reports, while the row stays
unselectable. Rust exposes `Node::with_styled_label` for buttons,
`Node::with_pane_styled_label`, `Choice::with_styled_label`,
`Choice::with_styled_prompt` and `Tree::with_styled_label`.

| Motion operation | Request fields besides `op` | Reply |
| --- | --- | --- |
| `start_transition` | `id`, `from`, `to`, `timing`, optional `delay_ms` and `easing` | `null` |
| `transition_value` | `id` | Current value or `null` |
| `cancel_transition` | `id` | `cancelled` |
| `reduced_motion` | optional `enabled` | `null` when `enabled` is set; without it (ABI 1.139), `enabled` with the current state |
| `poll_motion` | None | Event with `kind` (`completed` or `cancelled`), `id`, and `value`, or `null` |

Reduced motion settles every runtime animation at once: programmatic and
stylesheet transitions, animated scrolling, table cursor reveals, log
appends, footer key strips, tab tracks, loading dots and the editor caret
blink. In ABI 1.139 it also keeps SGR slow and rapid blink out of the
terminal output of every backend and viewport; the frame, its snapshots and
`inspect_cell` keep the attribute. `{"op":"reduced_motion"}` without
`enabled` reads the state (Rust `Session::reduced_motion`), so applications
can stop their own decorative animation, such as an indeterminate progress
highlight they advance. Earlier libraries reject the request without
`enabled`.

Motion values are `{"number":10}`, `{"position":{"x":4,"y":2}}`, or
`{"rgb":{"red":20,"green":150,"blue":255}}`. Both endpoints use the
same value type. Timing is `{"millis":200}` or `{"speed":40}` units per
second. Easing is `linear`, `ease_in`, `ease_out`, or `ease_in_out`.

`markup` takes a trusted `source` and optional `rows`. Tags use
`[bold]`, `[fg=#rrggbb]`, `[bg=#rrggbb]`, `[link=url]`, or
`[action=id]` with a closing `[/]`. Escape `[` and backslash with
a leading backslash to render them literally. `markdown` accepts `source`,
optional `rows`, and an optional zero-based `heading` with
`viewport_columns`. `markdown_headings` takes `source` and returns
heading levels and titles. `text_at` reports a visible target at
`column`, `row`. Clicking an inline target, or pressing Enter on a
focused text node, queues a `text_activated` outcome with its `target`.
Enter activates the first visible target in the focused node.

For a standalone link, submit a `rich_text` node with one span whose
`target` is `{"link":"https://example.com"}`. Apply widget selectors for
its default, hover, and focus appearance. The activation outcome carries
the URL to the application. Terminal OSC 8 presentation is available
through `set_hyperlinks` and preserves the visible text attributes.

A `log` takes an optional entry retention `limit`, optional `follow_tail`, and optional
`rows`. `append_log` takes the log's `key` and `spans` for one entry.
`scroll_log` takes the `key` and offsets `x`, `y`. Returning to the tail
resumes following when configured. `widget_state` reports entry count,
tail-following state, and scroll offsets. When layout allocates fewer
rows than configured, the log uses the allocated rows for painting,
scroll limits, and tail reveal. The horizontal wheel scrolls within the
retained content width without changing vertical tail behavior. At a
wheel limit the unused axis reaches the enclosing scroll region. Use
`scroll_log` to set an explicit horizontal crop. A `value` node takes structured
JSON in `value` and optional `rows`, `scroll_x`, and `scroll_y`.

ABI 1.45 advertises `TERMITE_CAP_LOG_ANIMATED_SCROLL`. Set
`animate: true` on a log write that follows the tail or requests
`scroll_end: true`. The viewport moves vertically to the tail over
200 milliseconds on the session clock. Manual scrolling cancels
the animation, and reduced motion uses an immediate jump. If a
queued write requested animation, it starts when the write is applied.
Resizing during the animation updates its destination to the tail in
the new viewport.

ABI 1.44 advertises `TERMITE_CAP_LOG_DEFERRED_WRITES`. If a mounted
log has no usable content width, a width-dependent write waits for
layout. Subsequent writes to that log wait in arrival order. Layout
refresh applies the queued writes, including their scroll overrides.
`widget_state` counts retained entries. Clearing or unmounting a log
discards its pending writes. If a deferred snapshot exceeds the
renderer's size limit once its width is known, `poll_widget` reports
`log_write_failed` with a message and later queued writes proceed.

ABI 1.43 advertises `TERMITE_CAP_LOG_WIDTH_OPTIONS`. A log may set a
positive `min_width`. Wrapped text and node snapshots may supply
`expand` and `shrink`. When any of these controls is present, the
write starts with the content's preferred width in terminal cells.
`expand` defaults to false and grows narrower content to the viewport
when enabled. `shrink` defaults to true and fits wider content to the
viewport when enabled. The minimum is applied afterward and may
leave the entry horizontally scrollable. An explicit positive
`width` takes precedence over all three controls. For `write_log`,
explicit width, expand, or shrink requests enable wrapping.

ABI 1.42 advertises `TERMITE_CAP_LOG_WRITE_SCROLL`. Log append and
`write_log` requests take an optional `scroll_end`. Set it to true to
reveal the tail after the write, or false to keep the prior vertical
position as far as retention allows. Horizontal scroll stays in place.
The next write without an override uses the log's normal tail-following
policy again. `widget_state.following` reports that policy.

ABI 1.41 advertises `TERMITE_CAP_LOG_RENDERABLE`. Send
`append_log_node` with the log `key`, a dashboard `node`, positive
`rows`, and an optional positive `width`. Omit `width` to use the log's
current content width. Termite renders the node in an isolated headless
view with the active theme and stylesheet, then retains its styled
cells and inline targets as one entry. Targets belong to the log.
Later stylesheet or viewport changes leave the captured layout and
cell styles in history. Entry and line retention apply to snapshots.

ABI 1.37 advertises `TERMITE_CAP_LOG_LINE_LIMIT`. Set `max_lines` to
bound the history by rendered rows, including hard and wrapped lines.
The log drops the oldest rows first. A partially retained entry still
counts as one entry. Both limits apply when supplied together, and zero
for either limit retains no history. Omit both limits for unbounded
history. Resubmitting a log with the same key applies new limits to
its retained history.

ABI 1.38 advertises `TERMITE_CAP_LOG_TEXT_FORMAT`. Set `markup: true`
on a log to parse trusted Termite markup for `write_log` requests.
Formatted writes recognize inline attributes such as `[italic]` and
`[uu]`. `append_log` and `append_wrapped_log` spans accept the same
`attributes` object as rich-text spans. Highlighting, write-time
wrapping and retained-history clipping preserve those attributes and
their targets. `append_log_node` preserves the resolved attributes of
the rendered cells. See the [attribute contract](transport-protocol.md#attributed-snapshots-and-stylesheet-flags).
Set `highlight` to `"rust"` or `"json"` to apply lexical highlighting
while preserving explicit markup colors. Send `write_log` with `key`
and `text`. Optional `wrap: true` uses the current content width, and a
positive `width` requests wrapping at that width. Format changes apply
to future writes. Malformed markup rejects the write and preserves the
log history. Use `append_log_lines` for verbatim lines, including application
output or untrusted input.

ABI 1.39 advertises `TERMITE_CAP_LOG_REPR_HIGHLIGHT`. Set `highlight`
to `"repr"` to color quoted strings, numbers, boolean and null literals,
attribute names, brackets, paths, URLs, UUIDs, and common address
formats in diagnostic text. Highlighting changes foreground color
and preserves explicit colors and targets.

ABI 1.40 advertises `TERMITE_CAP_LOG_HIGHLIGHT_RULES`. A log can supply
`highlight_rules`, an array of objects with a Rust regular-expression
`pattern` and a span `style`. A nonempty array replaces the built-in
profile for subsequent `write_log` calls. Where matches overlap, the
first rule in the array supplies the style. Explicit markup overrides
the rule for any style attributes it sets. Empty matches are ignored,
and an invalid rule rejects the submitted view.

ABI 1.36 advertises `TERMITE_CAP_LOG_WRAP`. Send `append_wrapped_log`
with `key`, `spans`, and an optional positive column `width` to wrap an
entry at word boundaries. Omitting `width` uses the mounted log's
current content width and requires a nonzero layout. Styled text,
links, and explicit line breaks carry over to the wrapped lines.
The log retains those line breaks through later resizes and counts
the write as one entry.

ABI 1.35 advertises `TERMITE_CAP_LOG_OPERATIONS`. Send
`append_log_lines` with the log `key` and a `lines` array to retain each
string as a separate entry. Send `append_log_value` with `key` and a
JSON `value` to retain a single pretty-printed entry, including its
styled object keys. Both use the log's normal retention policy.
`clear_log` removes retained entries, resets both offsets, and
restores the configured follow-tail preference. Use the corresponding
`Session` methods or native `LogView` methods in Rust.

A `tree` takes `entries` and optional `rows`. Every entry has `key`, `label`,
and optional `children`, either `"leaf"`, `{"branch":[...]}`, or
`{"directory":"path"}`. Left and Right collapse, expand, and move between a
parent and child. Enter toggles a branch or activates a leaf. Expanding an
unloaded directory reports `directory_requested` with its item, path, and
ticket. The application supplies the result using `finish_directory` with the
tree's `key`, the `ticket`, and `result` of `{"entries":[...]}` or
`{"error":"message"}`. The result is accepted once on the active tree.
To retry an error, collapse and expand the directory again. The tree uses its allocated rows for painting, cursor reveal, wheel offsets, and pointer hits. Each entry label and directory error summary displays its first line, so each visible entry occupies one row.

ABI 1.77 adds Space to toggle the current branch, plus Page Up and
Page Down to move through visible nodes with one row of overlap.
Shift+Left moves to the parent, Shift+Up moves to the previous
sibling or parent, and Shift+Down moves to the next sibling or the
parent's next sibling. Shift+Right moves directly to the parent's
next sibling. A missing branch destination returns the cursor to the
first visible node when the navigation resolves through a parent.

ABI 1.96 adds Shift+Space to expand or collapse the current node's
siblings, including the node itself. Top-level entries are siblings
of each other. When none of the expandable siblings is expanded, each
one expands; otherwise every expanded sibling collapses. Each changed
branch reports its own `tree_expanded` event in sibling order, and
each unloaded or failed directory reports its own
`directory_requested` with a distinct ticket. A collapsed directory
whose request is still pending expands again without a new ticket.
Results are accepted per ticket in any order, and tickets for a
removed entry or a changed directory path are rejected. The cursor
stays on the current node and is revealed after the layout changes.
A sibling group without branches leaves the key unhandled.

ABI 1.122 adds an optional `expanded` array of entry keys to a `tree`,
such as `"expanded":[10,30]`, to start those branches open. Each key must
name a configured `branch` or `directory` entry; a missing key, a leaf, or
an entry that only a directory result supplies rejects the submission as an
invalid widget and keeps the previous mount. The declaration applies when
the tree first mounts. A keyed resubmission keeps the user's current
expansion, so a branch the user collapsed stays collapsed, and only opens
declared entries that the previous tree did not have as branches. A
declared static branch opens without reporting `tree_expanded`. A declared
directory reports `directory_requested` as a user expansion would, one
ticket per directory in tree order, queued when the submission mounts.
Declared entries on a suspended screen open, and report their requests,
when that screen becomes active. The cursor stays on the first row. A tree
without `expanded` starts with every branch closed. Rust uses
`Tree::with_expanded`. C, C++, Python, Go, and Lua reach trees only
through the JSON `submit` document, so they need no new functions.

A `table` takes `columns` with `key`, `header`, `width`, and optional
`footer`, plus `rows` with `key` and a `cells` object keyed by column ID.
Table `options` include `height`, `pinned_rows`, `pinned_columns`, `header`,
`footer`, and `selection` (`cell`, `row`, or `column`). Left, Right, Home,
and End move the cursor in cell and column modes and scroll horizontally
in row mode. Up, Down, Page Up, and Page Down move the cursor in cell and
row modes and scroll vertically in column mode. Page movement uses the
visible unpinned body lines. Enter activates the selection.

Cursor operations emit `table_selected` with the selected position and an
activation flag. The cursor is revealed only along its active axes.
Scrolling emits `scrolled` with offsets measured in terminal lines and
data columns after the pinned bands. `widget_state` reports the effective
offsets for the current table viewport. Wheel scrolling, mouse selection,
and drawing use those same bounds after resizing.

Pointer hover follows the cursor mode and uses the same cell geometry
as clicks, including pinned bands, padding and content alignment. A
hovered header or row label uses a separate highlight from data cells.
Hover colors adapt to the active light or dark appearance.
Hover preserves the selection keys and explicit span backgrounds.
Keyboard navigation clears the hover highlight until the next pointer
move, and a hidden selection cursor suppresses hover.

ABI 1.25 advertises `TERMITE_CAP_TABLE_LABELS`. A table can set
`row_labels` with a `labels` object keyed by row ID and an optional
positive `width` in terminal cells. The default width fits the longest
label. Labels stay pinned before the data columns while scrolling and
use the same row order as the data. Set `visible: false` inside
`row_labels` to hide the band. Clicking a visible label emits
`table_row_label_selected` with the row key.

Set `show_cursor: false` on a table to hide the selection highlight and
use arrows, Page Up, Page Down, or the wheel to scroll. Home and End jump
to the top and bottom of the table while the cursor is hidden. Data
cells do not select or activate while the cursor is hidden. An update that
shows the cursor again restores its retained row and column keys when
they still exist.

ABI 1.26 advertises `TERMITE_CAP_STYLED_TABLE_CELLS`. A table can include
`styled_cells`, an array of entries with a `row` key, a `column` key, and
`spans` containing `text` and optional `style`. A styled entry replaces the
plain cell text at those keys. Single-line rows clip the first line to
the column width at grapheme boundaries. Selection applies the table's highlight
foreground and bold while preserving explicit span backgrounds. Use
`Table::with_styled_cells` in native Rust.

With `TERMITE_CAP_ATTRIBUTED_TEXT`, styled cell spans also accept the
optional `attributes` object from the [attribute contract](transport-protocol.md#attributed-snapshots-and-stylesheet-flags).
Those attributes follow the keyed cell through row wrapping, selection,
and sorting. Use `Table::with_attributed_cells` in Rust.

ABI 1.27 advertises `TERMITE_CAP_TABLE_ROW_HEIGHTS`. Each entry in
`row_heights` names a `row` key and optionally a positive `lines` count.
Omit `lines` to fit the tallest wrapped cell or row label. Unspecified
rows keep their single-line height. Multiline cells wrap to their column
width and clip to their row height. The vertical scroll offset counts
terminal lines after the pinned rows, so wheel and page navigation can
move within a row taller than the viewport. Native Rust uses
`Table::with_row_heights` and `TableRowHeight`.

ABI 1.28 advertises `TERMITE_CAP_TABLE_ROW_STYLES`. Set `row_styles` with
`even`, `odd`, and `pinned` text style overrides. Even and odd refer to
the zero-based position in the table's row order. All lines of a row
share its style. Explicit cell spans take precedence over the row style,
and selection applies its highlight over the text.

Clicking a visible column header emits `table_header_selected` with the
column key as `column`, its zero-based `index`, and its `label`. Header
clicks leave the selection intact and work with the cursor hidden.
Click a body cell to change the selected column.

ABI 1.29 advertises `TERMITE_CAP_TABLE_SORT_AND_WIDTHS`. Omit a column's
`width` to measure it from its header, footer, and effective cell text
in terminal cells. An explicit positive width stays fixed. Table
`widget_state` returns the resolved `column_widths` in display order.

Send `sort_table` with the table's `key` and an ordered `columns` list.
Each entry takes a `column` key and optional `descending` and `numeric`
flags. Text sorting uses lexicographic order. Numeric sorting uses
finite double-precision values. Missing or invalid values come last
for that sort key in either direction. Equal rows retain their relative
order. The operation returns `changed` and reveals the retained keyed
selection when the cursor is visible. To apply a custom sort key, submit
the resulting row order. Rust exposes `Table::with_auto_columns`,
`Table::sort_rows`, and `Session::sort_table`.

ABI 1.51 advertises `TERMITE_CAP_TABLE_CELL_GEOMETRY`. Set a table's
`header_height` to a positive line count to wrap its labels in a fixed
header band. The band reduces the scrolling body height and every
visible header line reports the same keyed column on click. A table
with `options.header: false` uses the full space before the footer for
its body.

Set `cell_padding` to the number of terminal cells on each side of
headers, footers, data cells, and row labels. Zero joins the cell
content with no extra space. Column widths and row label widths measure
content, with padding added to the painted and clickable area. Existing
documents use one header line and a single trailing space when the new
fields are omitted. Rust exposes `Table::with_header_height` and
`Table::with_cell_padding`.

ABI 1.52 advertises `TERMITE_CAP_TABLE_CURSOR_STYLE`. A table can set
`cursor_style` with a `style` object containing any of `foreground`,
`background`, and `bold`. These fields apply to the selected cell, row,
or column. An omitted field inherits from the cell and its row. An
omitted `style` object uses the default bright cyan, bold cursor.

Set `foreground_priority` and `background_priority` inside
`cursor_style` to `cursor` or `cell` independently. Defaults are
`cursor` for the foreground and `cell` for the background. Each
priority applies when both the cursor and a cell span supply that color.
Rust exposes `Table::with_cursor_style`, `TableCursorStyle`, and
`TableCursorPriority`.

ABI 1.53 advertises `TERMITE_CAP_TABLE_CURSOR_MOVEMENT`. Send
`move_table_cursor` with the table's `key` and optional `row` and
`column` keys. Omitted coordinates keep their current keys. Both
coordinates are validated before either changes. The default
`reveal: true` scrolls the selected region into view immediately,
respecting the active cursor axes and pinned bands. Use
`reveal: false` to preserve the viewport or omit both coordinates
to reveal the current selection.

The reply is `{"changed": true}` when a retained key or visible scroll
offset changes. Changes to the visible selection emit
`table_selected` with `activated: false`. Moving a hidden cursor
updates its retained keys without scrolling. Rust exposes
`Session::move_table_cursor` with a `TablePosition`.

ABI 1.54 advertises `TERMITE_CAP_TABLE_CLICK_ACTIVATION`. Set
`activate_on_cursor_click: true` to emit `table_selected` with
`activated: true` when a left press hits the existing cursor
coordinate. In row and column modes, that coordinate still includes
both the row and column keys. Pressing a different cell moves the
cursor and emits a non-activating event. Header and row label presses
retain their own events. The option defaults to `false`, so existing
tables activate through Enter. Rust exposes
`Table::with_cursor_click_activation`.

ABI 1.55 advertises `TERMITE_CAP_TABLE_ANIMATED_REVEAL`. Set
`animate: true` on `move_table_cursor` to reveal the selection
over 200 ms using the session clock. Selection changes immediately.
The scroll destination follows viewport size and pinned bands.
Wheel and cursor navigation interrupt the animation at the current
offset, and a new animated move starts there. Reduced motion reveals
the destination immediately. `reveal: false` preserves the current
viewport. Rust exposes `Session::move_table_cursor_animated`.

- `progress` takes `label`, optional `position`, `total`, `phase`, `columns`,
  and `indicator` (`bar`, `gauge`, `inline`, or `busy`). Omitted and zero totals
  use an indeterminate display driven by the integer phase.
- ABI 1.113 adds `loading_indicator`, which takes no fields. It centers
  five dots in its clipped content box and samples the session clock: the
  leading dot advances every 250 ms and is bold bright cyan, the dot behind
  it is bright cyan, and the rest use indexed color 8. Under reduced motion it shows a static
  `Loading...` label. A live terminal repaints a visible animated indicator
  while it waits for input; hidden, covered and static indicators schedule
  no repaints. Rust exposes `Node::loading_indicator`.
- ABI 1.113 also accepts `loading` on any node: `true` for the default
  indicator cover, `false` for none, or `{"cover": node}` for a custom
  visual cover. The field is the initial state of each new mounted
  generation. A retained generation keeps its current state, so use
  `set_loading` with `key` and the same `loading` value to change it, which
  returns `changed`. `loading` with `key` returns `{"loading": bool}`. Both
  requests reject keys that are not mounted. A cover replaces the paint of
  the owner's clipped rectangle, including borders and scrollbars, in the
  owner's layer, while the owner and its siblings keep their layout. The
  owner's subtree stays mounted and receives scene updates and resizes, and
  it keeps its field values and scroll offsets, so clearing the cover
  reveals the current content. Pointer input over the cover reaches no
  component (`target` is `null`), and neither does pointer input over a
  popover whose owner is covered. A cover clears hover state and the
  tooltip of a covered hovered component. Covered components leave the
  focus order.
  Focus inside them moves on using the hidden-focus rules, and pointer
  capture by them is released. Screen-level key bindings keep working. A
  cover inside another cover is not painted and does not animate until the
  outer cover clears. A custom cover is laid out in the covered rectangle as
  its own scene. It is rejected, before any state changes, if it contains
  editors, choices, trees, tables, calendars, Markdown viewers, logs,
  buttons, panes, scroll regions, headers, footers, selectable text, nested
  `loading`, or duplicate keys. Covers belong to the active screen and are
  dropped when the owner unmounts or its key is remounted. Rust exposes
  `LoadingCover`, `Node::with_loading`, `Session::set_loading`, and
  `Session::loading`.
- `line_gauge` displays a one-row track sized to the allocated width after
  a left-aligned label and a one-cell gap. It takes `position` (default 0)
  and `total` (default 100). The fill clamps at the total, and a zero total
  displays an empty track. If omitted, `label` displays the rounded
  percentage. A custom label accepts a string or styled spans and uses its
  first line. Optional `filled` and `unfilled` objects set each segment's
  single-cell `symbol`, `style`, and text `attributes`. Invalid symbols
  reject the scene update. ABI 1.61 advertises `TERMITE_CAP_LINE_GAUGE`.
  Rust exposes `LineGauge`, `LineGaugeSegment`, and `Node::line_gauge`.
- ABI 1.101 adds `progress_bar`, an opt-in one-row presentation beside the
  integer `progress` scene. It takes finite, non-negative `progress`
  (default 0) and `total`. An omitted or null `total` displays an
  indeterminate track, `--%` and `--:--:--`; a zero total displays a
  complete track and `100%`. The track fills the width left after the
  status slots and rounds the fill to half cells: `━` for whole cells, `╸`
  for a trailing half cell, and `╺` to start the unfilled part after a whole
  cell. `show_bar`, `show_percentage` (five right-aligned cells) and
  `show_eta` (nine right-aligned cells) default to `true` and are
  independent. `bar` and `track` objects take `style` and `attributes` for
  the filled and unfilled cells (defaults bright cyan and indexed 240). `gradient`
  takes two or more color codes spaced evenly, or `{position, color}` stops
  from 0 to 1 in non-decreasing order. Stops cannot mix the two forms or use
  the terminal default color. The gradient replaces the filled cells'
  foreground, including the half cell, while unfilled cells keep the track
  style. As upstream, the leading filled cell takes the first stop and
  earlier cells advance along the gradient by one step per track cell.
  Colors pass through the session's color depth and policy. Without a total
  the bar highlights a quarter of the track in the `bar` style, starting at
  the caller-supplied integer `phase`. The percentage rounds half to even.
  The ETA samples the session clock when a mounted bar's completed fraction
  changes. It needs at least one second of samples within the last 60,
  extrapolates for at most 30 seconds after the latest sample, shows at
  least one second until complete, and shows `00:00:00` once complete. It
  formats `HH:MM:SS`, whole hours past 99, and `+999999h` beyond that.
  Mounting, a changed or missing total, and a decreasing fraction reset the
  estimate. A displayed countdown repaints after `advance_clock` and, in a
  live terminal, once per second while idle. Invalid values or stops reject
  the scene update. Rust exposes `ProgressBar`, `ProgressBarSegment`,
  `GradientStop` and `Node::progress_bar`.
- `sparkline` takes integer `samples`, `columns`, and optional `bounds` as
  an inclusive minimum-maximum pair. Samples outside the bounds are clamped.
  Numeric samples without a `presentation` object keep the original one-row
  display of the newest samples. ABI 1.62 advertises
  `TERMITE_CAP_SPARKLINE_PRESENTATION`. The enhanced plot is selected by
  providing `presentation`, a null sample, or a sample object with `value`
  and optional `style` and `attributes`. It places the first samples from
  the left or right edge of the plot. `presentation` accepts `rows` (default
  one), `direction` (`left_to_right` or `right_to_left`), and `symbols`
  (nine single-cell glyphs from empty to full). Missing samples fill their
  column with `absent_symbol` (default `░`), `absent_style` and
  `absent_attributes`. Without explicit bounds, the range includes zero
  and the extremes of the full sample list. The plot scales to its visible
  height. Rust exposes `Sparkline`, `SparklineSample`,
  `SparklineDirection`, and `Node::sparkline`.
  ABI 1.98 adds an opt-in bucket summary. Set `presentation.summary` to
  `maximum`, `minimum`, or `mean` to summarize the full sample list instead
  of showing its first samples. The plot uses `min(width, samples)` buckets,
  where `width` is the allocated width limited by `columns`. Bucket `i` of
  `k` covers the samples from `floor(i * samples / k)` up to, but not
  including, `floor((i + 1) * samples / k)`. Buckets are recomputed when
  the allocated width changes. Applications with custom reducers can use the
  same ranges and submit one value per bucket. Every bucket contains at
  least one sample. When the plot is wider than the series, each sample
  takes one column and the remaining columns are blank. An empty series
  paints nothing. The reducers ignore missing samples. A bucket with only
  missing samples uses the absent symbol, style, and attributes. Maximum
  and minimum use the style and attributes of the first sample with that
  value. Mean uses the style and attributes of the last numeric sample in
  the bucket. The arithmetic mean is exact, and only the scaled bar height
  is rounded down. The range is computed from the full source as for the
  enhanced plot. With explicit `bounds`, the reduced value (including a
  mean of unclamped samples) is clamped to the bounds. `direction` places
  the first bucket at the left or right edge, and `rows` and `symbols`
  apply as usual. In Rust, set `Sparkline::summary` or call
  `Sparkline::with_summary` with a `SparklineSummary`, and use
  `sparkline_buckets` to obtain the bucket ranges.
- `chart` takes a `chart` object with integer `x` and `y` ranges as objects
  with `min` and `max`, `rows`, optional `x_label`, `y_label`, and `legend`,
  and `series`. Each series contains `name`, `kind` (`bar`, `line`, or
  `scatter`), `points` with `x` and `y` coordinates, and optional `marker`
  using a single-width cell glyph. Labels require five visible rows and
  legends require six. Closely spaced bars share a group offset for each
  bar series. Out-of-range segments clip to the plot. Extreme
  integer coordinates clip in data space before projection so they
  retain the line's direction when entering or leaving the plot.
  ABI 1.72 adds optional `marker_modes` on the node alongside `chart`.
  Each entry selects the marker mode for the corresponding dataset.
  Use `null` or omit trailing entries to retain the dataset's existing
  cell marker. Each dataset is projected at its selected resolution.
  Grouped bars with different marker widths share a cell column before
  their series offsets are applied. A subcell bar retains its position
  within the assigned cell.
  Compatible datasets combine occupied positions in the same cell.
  Later incompatible marks replace the cell's glyph and can leave an
  earlier filled background visible. In Rust, use `Node::chart_with_markers`.
  ABI 1.99 accepts an opt-in `presentation` object in place of `chart`.
  A node supplies exactly one of them, and `marker_modes` belongs to the
  legacy `chart`. Existing `chart` requests render as before.
  `presentation` takes `rows`, `x` and `y` axes, `datasets`, and `legend`.
  Each axis has finite `min` and `max` numbers with `min` below `max`, an
  optional `title`, a `ticks` list, an `alignment` (`start`, `center`, or
  `end`), and a `style` for its rule. Titles and ticks accept a string or
  styled spans with attributes and keep each grapheme's cell width. The
  axis style is applied beneath their span styles. Ticks are placed in order
  from the minimum to the maximum. X ticks start at, center on, or end at
  their positions and are pulled inside the chart's edges. A tick that would
  touch the previous label is omitted. Y ticks use the left gutter, aligned
  to its start, center, or end next to the rule. An empty tick list omits
  that axis's rule and gutter. The gutter covers the widest Y tick and any
  part of the first X tick that falls left of the plot, up to a third of the
  width. The chart reserves the X tick row before the rule and keeps a plot
  of at least one cell. Ticks that do not fit, titles that do not fit the
  plot, and titles in a plot shorter than two rows are omitted. The Y title
  is drawn at the plot's top left and the X title at its bottom right.
  Each dataset takes `kind` (`line`, `scatter`, `bar`, or `area`), `points`
  as finite `x` and `y` numbers, optional `name`, `style`, `marker` (a
  marker mode, with `{"custom": "x"}` for a single-cell glyph), and
  `baseline` (default 0). Values are normalized against each range before
  projection, and line segments are clipped in plot space before they are
  rasterized. Scatter points outside either range and bars outside the X
  range are omitted. A bar extends from the baseline, and an area fills
  each visible column of its line toward the baseline. Both baselines are
  clamped to the Y range. Without a style, datasets use the existing
  palette. Without a marker, lines use `·`, scatter `●`, and bars and
  areas `█`. Marker modes compose as described for `marker_modes`.
  `legend` defaults to an overlay at `top_right` and `null` hides it.
  An object accepts `position` (`top_left`, `top`, `top_right`, `left`,
  `right`, `bottom_left`, `bottom`, or `bottom_right`) and `width` and
  `height` limits as `{"cells": n}`, `{"fraction": f}` with `f` from 0 to 1
  of the plot dimension, or `"uncapped"`. Each limit defaults to a quarter.
  The legend boxes one row for each named dataset, showing its marker and
  name with the dataset style over the name's spans. Datasets without a
  `name` are omitted, while an empty name keeps a row with only the marker.
  The legend is hidden when either limit or the plot is too small. A top or
  bottom legend that covers a title moves one row inward, and a legend that
  still covers a title is hidden. The legend never changes the plot area.
  Invalid bounds, values, limits, markers, or text with control characters
  reject the update. In Rust, use `ChartPresentation`, `ChartAxis`,
  `ChartDataset`, `ChartLegend`, and `Node::chart_presentation`.
  ABI 1.134 adds [axis scales, value ticks, annotations and a second Y
  axis](#chart-axes-and-annotations) to `presentation`.
  ABI 1.135 adds the `candlestick` and `box_plot` dataset kinds, which
  draw at cell resolution over the other datasets in dataset order. A
  `candlestick` dataset takes `candles`, each with finite `x`, `open`,
  `high`, `low` and `close` and an optional `volume` that is finite and not
  negative; the low must not exceed the open or close and the high must not
  be below either. Each candle takes the plot column of its `x`, and candles
  outside the X range are omitted. The wick spans the high and low with `│`.
  A rising candle (close above open) has a hollow `║` body and a falling
  candle a filled `█` body, so the direction reads without color. A doji
  (open equal to close) draws `┼`, `┴`, `┬` or `─` as its wicks require.
  Rising candles default to indexed color 2 (green) and falling candles to
  indexed color 1 (red), and a
  dataset `style` replaces both. When any visible candle has a volume, the
  volumes draw dim eighth-block bars (`▁` to `█`) scaled to the largest
  volume in the bottom quarter of the plot (at least one row), under the
  candles. A `box_plot` dataset takes `boxes` and an `orientation`
  (`vertical`, the default, or `horizontal`). Each box has a finite
  `position` on the category axis (X for vertical boxes, Y for horizontal
  ones), an optional `label`, and either raw `samples` or the precomputed
  `min`, `q1`, `median`, `q3`, `max` and optional `outliers`, which must be
  finite and ordered. Samples are summarized with linearly interpolated
  quartiles (the default of R and NumPy): the whiskers reach the most
  extreme samples within 1.5 interquartile ranges of the box, and samples
  beyond those fences are outliers. A whisker never ends inside the box.
  Empty or non-finite samples reject the update. A box is three to seven
  cells across when each box has at least four cells of the category axis,
  and one cell across otherwise: `┌─┴─┐` edges with a `╞═╡` median, or a
  `█` column with a `━` median (`┃` horizontally), between `┬` and `┴` (or
  `├` and `┤`) whisker caps. Outliers are `○` markers. Boxes use the
  dataset style or palette color, with a bold median. When the category
  axis has no ticks, box labels are drawn centered under vertical boxes in
  the X tick row or right-aligned in the Y gutter beside horizontal boxes,
  and a label that would overlap an earlier one is omitted. Points on these
  kinds, and candles or boxes on other kinds, reject the update. Candles
  and boxes follow a [logarithmic axis](#chart-axes-and-annotations) and
  measure against the left Y axis, so `y_axis: "right"` on these kinds
  rejects the update. The stylesheet parts `candle-rising`, `candle-falling`
  and `candle-volume`, and `box-plot`, `box-median` and `box-outlier`, layer over this paint.
  `widget_state` on a chart presentation reports each dataset's `kind`; a
  candlestick adds its `candles`, `rising`, `falling` and `doji` counts, a
  box plot its `orientation` and the statistics each box draws, and other
  kinds their `points` count. In Rust, use `ChartDataset::candlestick`
  with `Candle`, and `ChartDataset::box_plot` with `ChartBox`, `BoxStats`
  and `ChartOrientation`.
- ABI 1.131 adds `bar_chart`, `histogram` and `heatmap`. See
  [bar charts, histograms and heatmaps](#bar-charts-histograms-and-heatmaps).
- ABI 1.133 makes a chart presentation interactive with an opt-in
  `interactive` field beside `presentation`: `true`, `false` (the plain
  presentation), or an object with `crosshair` (`vertical` by default,
  `both`, or `none`), `tooltip` (default `true`), `zoom` (`x` by default,
  `y`, `both`, or `none`), `drag` (`pan` by default, `select`, or `none`)
  and `max_zoom` (default 64, a finite number of at least 1). Unknown
  fields, a `max_zoom` below 1, `interactive` on a legacy `chart` and
  `interactive` on a presentation with a [`live`](#live-series) policy, whose
  X axis follows its data, reject the update. See
  [interactive charts](#interactive-charts).
- ABI 1.135 adds `pie`, a pie or donut chart. It takes `rows` and
  `slices`, each with a `label`, a finite positive `value` and an optional
  `style`; zero, negative or non-finite values reject the update. Slices
  start at `start_angle` degrees clockwise from twelve o'clock (default 0)
  and continue clockwise. `hole` (from 0 to less than 1, default 0) makes a
  donut whose hole radius is that fraction of the outer radius, and
  `center_label` is drawn bold in the middle of the hole when it fits.
  `marker` selects the raster: `braille` (the default), `octant`,
  `sextant`, `quadrant`, `half_block` or `block`. The circle is measured
  with each row `cell_aspect` cell widths tall (default 2, from 0.25 to 8),
  so it stays round in terminal cells. Each subcell dot belongs to the
  slice under its center, and a cell takes the color of the slice that owns
  most of its dots; half blocks show two slices in one cell. `fill` is
  `auto` (the default), `solid` or `pattern`. Pattern fill gives each slice
  one of six distinct dot patterns (shades for half blocks and blocks), and
  `auto` uses patterns while the session has no color (`NO_COLOR` or
  monochrome depth). `legend` is `right` (the default), `bottom` or
  `none`. Each legend row shows the slice marker, its label and its
  percentage with one decimal. A right legend that leaves fewer than four
  columns for the pie moves below it, and a legend below that leaves fewer
  than two rows is hidden. With `other_threshold` above 0, slices whose
  share is below it merge into one slice named `other_label` (default
  `Other`, indexed color 8) when at least two qualify. The stylesheet parts
  `pie-center`, `pie-legend` and `pie-other` layer over the center label,
  the legend text and the merged slice. The node reports the `chart`
  component kind, and `widget_state` reports `kind` `pie`, the resolved
  `fill`, the `total`, and each drawn slice's `label`, `value`, `fraction`
  and `merged` count. In Rust, use `PieChart`, `PieSlice`, `PieFill`,
  `PieLegendPosition` and `Node::pie_chart`.
- `calendar` takes `date` and optional `featured` dates as `year`, `month`,
  and `day`. Arrow keys move by day or week, Page Up and Page Down change
  month, and Enter activates the selected date. Date changes queue
  `date_selected`, and `widget_state` reports the selected date.
  ABI 1.59 advertises `TERMITE_CAP_CALENDAR_EVENTS`. Each `events` entry
  takes a `date`, optional `style`, and optional text `attributes`. The
  last entry for a date takes precedence. A focused selection keeps its
  selection background and uses the event's other style values. Resubmitting
  a calendar at the same key replaces its events while retaining the current
  date. In Rust, use `Calendar::with_event_styles` and `CalendarEventStyle`.
  ABI 1.60 advertises `TERMITE_CAP_CALENDAR_PRESENTATION`. The optional
  `presentation` object retains both bold headers, six weeks of space,
  and blank adjacent dates by default. Set `month_header` or
  `weekday_header` to null to hide it, or supply an object with optional
  `style` and `attributes` to style it. A `surrounding` style object shows
  dates in the adjacent months that share a week with the displayed month.
  Clicking one selects that date and switches months. `compact: true`
  sizes the grid to the weeks that intersect the month. `day_style` sets
  common date styles, and surrounding-date and event styles override
  those values. Featured and selected dates keep their highlight unless
  an event overrides it. A focused selection uses the selection background.
  Rust exposes the same options through `Calendar::with_presentation`
  and `CalendarPresentation`.
- `drawing` takes `columns`, `rows`, and ordered `commands`, each with a
  `geometry` object, optional single-width `marker`, and optional `style`
  overrides. Geometry has a `shape` of `point`, `points`, `line`, `rectangle`,
  `fill`, `clear`, `circle`, `text`, `pattern`, `map`, or `braille`. Positions are
  objects with signed `x` and `y` values. A line takes `from` and `to`, a
  circle takes `center` and `radius`, and the rectangular operations take
  `at`, `width`, and `height`. A point, text, and pattern take `at`. Text
  takes `text` and patterns take `lines`. Scattered points use `points`
  and Braille uses `dots`, with two horizontal and four vertical
  subcells per terminal cell. Point commands default to `•` and accept
  a single-cell glyph such as `█` or `▄`. Braille dots in one command
  combine into a cell glyph. Later commands replace the cells they cover.
  A map projects `points` in world coordinates
  between `min` and `max`, with world y increasing upward.
  ABI 1.72 adds `marker_batch` as an entry in the same command sequence.
  Set its `mode` to `dot`, `block`, `bar`, `half_block`, `quadrant`,
  `sextant`, `braille`, `octant`, or an object such as `{"custom":"+"}`.
  The `shapes` array takes `geometry` and optional `style` for each point,
  point list, line, rectangle, circle or map. Coordinates start at the
  upper-left subcell, with the same upward world y projection for maps.
  Half blocks use 1 × 2 positions, quadrants 2 × 2, sextants 2 × 3,
  and Braille and octants 2 × 4. Half blocks can retain one color per
  half. Other subcell modes combine occupied positions and use the
  latest shape's foreground. A block fills the cell background, so
  later markers can paint over it. A later ordinary clear erases the
  batch's cells. Terminals and browsers need fonts with sextant and
  octant glyphs for those modes. Rust exposes `Node::drawing_with_steps`,
  `DrawingStep`, `MarkerBatch`, `MarkerShape`, and `MarkerMode`.
- ABI 1.129 adds `image`, which shows a PNG or JPEG raster image. See
  [inline images](#inline-images).

### Bar charts, histograms and heatmaps

ABI 1.131 adds three chart nodes that paint whole and fractional cells.
They report the `chart` component kind, accept the `bar-*` and `heatmap-*`
[widget parts](#theme-palettes), and export to SVG and the browser like any
other cells. Without color (`NO_COLOR` through the
[color policy](#terminal-color-policies), or monochrome depth) bar series
switch to fill patterns and heatmaps to shade glyphs, so no chart depends
on color alone. Invalid values reject the scene update before any state
changes.

`bar_chart` takes `rows`, `categories` (labels), and `series`, each with
`values` (one finite number per category; missing trailing values are
zero) and optional `name`, `style` and `fill` (a single-width glyph). The
chart has as many categories as the longer of `categories` and the longest
series. `layout` is `grouped` (series side by side, the default),
`stacked` (positive values stack up from zero and negative values stack
down from zero, each in series order) or `percent` (stacked, each category
scaled so its absolute values sum to 100). `orientation` is `vertical`
(the default) or `horizontal`. `range` (`{"min": a, "max": b}`, finite,
`min` below `max`) fixes the value axis; without it the axis spans zero and
every bar end, or 0 to 100 (and -100 with negative values) for `percent`,
and an all-zero chart spans 0 to 1. Bars beyond the range are clipped to it.
`bar_width` sets the cells across each bar (otherwise bars share the plot
evenly, at least one cell), `bar_gap` (default 0) the cells between the bars
of a group, and `group_gap` (default 1) the cells between categories. The
groups are centered and clip at the plot's far edge. `axis` (default `true`)
draws the value rule with labels for the range ends and, inside the range,
zero: in the left gutter for vertical charts, and in a row under the plot
for horizontal ones. Vertical charts label categories centered under their
group, truncated to the group and its gap; horizontal charts label them in
the left gutter, right-aligned, on the group's middle row. The gutter takes
at most a third of the width. `legend` (default `true`) draws one row with
each named series' fill glyph and name. Rows below the plot are given up
from the legend upward when the height is short, keeping at least one plot
row.

Each bar resolves eight steps per cell along its value axis. A bar
growing up or right ends in a lower (`▁` to `▇`) or left (`▏` to `▉`)
eighth block. The zero baseline snaps to the nearer cell edge. A bar that
grows down or left, or starts inside a cell, ends in `▔` or `▕` (one or two
eighths), `▀` or `▐` (three to five) or a full block. In a stacked cell
shared by two solid series, the glyph takes the lower series' color and the
cell background the next series' color. Without color each series without
a `fill` uses `█`, `░`, `▓` and `▒` by series index, and a cell shared by
patterned series shows the series covering most of it, when at least half
the cell is covered. Series without a `style` use the existing chart
palette.

`histogram` takes `rows` and `samples` and bins them into adjacent bars.
`bins` sets a bin count and `bin_width` a bin width (not both); without
either it uses Sturges' rule, `ceil(log2(n)) + 1` bins for `n` samples.
Width bins start at the range minimum and the last may end past the
maximum. A histogram has at most 4,096 bins. `range` fixes the binned
range; without it the range spans the samples, a single distinct value `v`
spans `v - 0.5` to `v + 0.5`, and no samples span 0 to 1. Each bin includes
its lower edge, and the last bin also includes its upper edge. Samples
outside an explicit range are not counted. `cumulative: true` shows running
totals. It also takes `orientation`, `name` (a legend row), `style`, `fill`,
`bar_width`, `gap` (default 0) and `axis`. The category axis shows the
first and last bin edges. `widget_state` reports `kind: "histogram"`,
`edges` (one more than the bins), `counts`, `skipped`, `outside`,
`cumulative` and `orientation`. Rust skips and counts non-finite samples
in `skipped`; JSON cannot carry them. For a bar chart `widget_state` reports
`kind: "bar_chart"`, `layout`, `orientation`, `categories`, `series` and
the resolved `range`.

`heatmap` takes `values`, rows of numbers or `null` (missing). Rows may
differ in length. Instead of `values`, `calendar` takes `first_weekday`
(0 for Monday through 6 for Sunday, default 0) and `days`, one value or
`null` per day, and lays them out as seven weekday rows (labelled `Mon`,
`Wed` and `Fri`) by week columns; days before the first and after the last
are missing. Optional fields: `row_labels`, `column_labels`, `scale` (color
stops as for a `progress_bar` gradient: two or more color codes spaced
evenly, or `{position, color}` stops from 0 to 1; default dark blue `#440154`,
teal `#21918c` and yellow `#fde725`), `range` (default: the present values,
widened to include zero when they are all equal, and 0 to 1 without
values), `cells` (`full`, one value row per terminal row, or `half_block`,
two value rows per row drawn as `▀` with the upper value as foreground and
the lower as background), `cell_width` (columns per value, default 2),
`show_values` with `decimals` (0 to 6) to print each value centered in a
full cell wide enough for it, in black or white for contrast, `legend`
(default `true`), `shading` and `rows`. Values are normalized against the
range and clamped. A missing value leaves its cells blank. Column labels
start at their column and are omitted when they would touch the previous
label; row labels sit right-aligned in a gutter of at most a third of the
width. The legend row shows the range ends around a color bar of up to 16
cells. Without `rows` the height fits the column labels, grid and legend;
a shorter height gives up the legend, then the column labels.

`shading` is `auto` (the default: shade glyphs only without color),
`always` (shade glyphs, colored through the scale when color is
available) or `never` (colored cells; the color policy then strips the
color). Shade glyphs are ` `, `░`, `▒`, `▓` and `█` for the fifths of the
range, and a half-block cell shades by the mean of its two values. Because
the lowest fifth is a space, a missing value and a value in the lowest
fifth look the same without color. `widget_state` reports
`kind: "heatmap"`, `rows`, `columns`, the resolved `range`, `cells` and
whether `shading` is active.

```json
{"kind": "bar_chart", "key": 2, "rows": 8, "layout": "stacked",
 "categories": ["Mon", "Tue", "Wed"],
 "series": [{"name": "read", "values": [2, 3.5, 1]},
            {"name": "write", "values": [1, -1, 2.25]}]}
{"kind": "histogram", "key": 3, "rows": 6, "bins": 4, "samples": [1, 2, 2, 3, 8]}
{"kind": "heatmap", "key": 4, "values": [[0, 1], [2, null]],
 "row_labels": ["db", "web"], "cells": "half_block"}
```

Rust exposes `BarChart`, `BarSeries`, `BarLayout`, `BarOrientation`,
`Histogram`, `HistogramBins`, `HistogramBinning`, `Heatmap`,
`HeatmapCells`, `HeatmapShading`, `PlotContext`, and
`Node::bar_chart`, `Node::histogram` and `Node::heatmap`. The
[plots example](../crates/termite/examples/plots.rs) shows each of them.

### Live series

ABI 1.132 adds rolling buffers, so a streaming chart or sparkline grows by
appending points instead of resubmitting the scene. The request carries only
the new points, and the work is proportional to the retained window.

A chart `presentation` accepts an optional `live` object:

- `capacity` keeps at most that many points per dataset, dropping the
  oldest first. Zero is rejected.
- `window` keeps the X span behind each dataset's newest point. One older
  point stays so a line still enters from the left edge. It must be
  positive and finite.
- `follow: true` slides the X axis so its maximum is the newest point of
  any dataset, keeping the declared span, so the right edge always shows
  "now". Before any point arrives the declared range is shown. Without a
  `window`, a following chart trims at its own span.
- `time_labels` replaces the X ticks with `tick_count` (default 3, at least
  2) labels evenly spaced from the axis minimum to its maximum. X values are
  read as seconds: `clock` shows `HH:MM:SS` of the value modulo one day,
  `clock_minutes` shows `HH:MM`, and `elapsed` shows the time before the
  right edge, such as `-1m30s`, `-30s` and `now`. Pass local seconds (Unix
  seconds plus the UTC offset) for local clock labels. The axis `alignment`
  and `style` apply to the generated labels.

`append_chart_points` takes the chart's `key`, a `dataset` given as its
index or the plain text of its legend name (the first match wins), and
`points` as finite `x` and `y` numbers. X values must not decrease within
the batch or before the dataset's last point. The window is trimmed first,
then the capacity, and the reply reports the retained `length` and the
`dropped` count. An unknown dataset, a non-finite value or a decreasing X
value rejects the request without a change, as does a key that is not a
chart presentation. The component keeps its identity and only paint is
invalidated, so the terminal rewrites only the chart's changed cells. An
empty `points` list succeeds without a change. `widget_state` on a chart
presentation reports `kind: "chart"`, the displayed `x` range and, for each
dataset, its `points` count and `newest` point (or `null`).

`append_sparkline_samples` takes the `key` of a sparkline with a
`presentation` (or one with null or styled samples), and `samples` as
integers, `null` for absent samples, or objects with `value`, `style` and
`attributes`. It keeps the newest `capacity` samples, the sparkline's
`columns` by default, so the newest sample is always in view. A zero
capacity is rejected, and a plain integer sparkline, which is static text,
rejects appends.

Rust exposes `ChartLive`, `ChartTimeLabels`, `ChartPresentation::with_live`,
`Session::append_chart_points` with a `ChartDatasetSelector` (an index or a
name), `Session::append_sparkline_samples`, the `SeriesAppend` reply and
`ChartPresentation::displayed_x_axis`. The alloc-only renderer exposes
`Sparkline::push_samples`.

```json
{"op":"append_chart_points","key":20,"dataset":"cpu","points":[{"x":1712.5,"y":63}]}
```

### Big-digit text

ABI 1.132 adds `big_text`, which draws short text such as a clock or a
headline number as large block-character glyphs. `font` selects `block`
(default), a 3 by 5 pixel font with one full block per pixel that measures
five rows, or `half`, a 5 by 7 pixel font drawn with upper and lower half
blocks that measures four rows. Digits, `A` to `Z` (lower case is drawn as
upper case), space and `: . , - + % / = ! ? ( ) ' _` have large forms;
colons, periods and commas are one column wide. One blank column separates
glyphs, and any other grapheme is painted literally on the bottom row with
blank cells above. The node measures the large form, so `width: auto`
fits it. `align` places the rows at the `start`, `center` or `end` of the
area. When the area is narrower than the large form or shorter than the
font, the text is painted as one row of plain text with the same style and
alignment. Glyph shapes never depend on color, so they stay legible with
`NO_COLOR` and monochrome palettes. The `glyph` widget part styles the ink
cells. Text with control characters is rejected.

`set_big_text` replaces the text of a mounted `big_text` node and returns
`{"changed": bool}`. It validates before committing, keeps the component
identity and relayouts only when the measured width changes. `widget_state`
reports `kind: "big_text"`, `text`, `font`, the large form's `columns` and
`rows`, and `fallback` when the plain text is showing. Its stylesheet type
is `big_text`. Rust exposes `BigText`, `BigTextFont`, `Node::big_text`,
`Session::set_big_text` and `Session::big_text`; `BigText` lives in the
alloc-only `termite-render` crate.

```json
{"kind":"big_text","key":10,"text":"10:42:07","font":"half","align":"center"}
```

### Interactive charts

ABI 1.133 adds opt-in interaction to the [chart presentation](#content-choice-controls-and-motion):
a crosshair with a tooltip, and zoom and pan. Send
`"interactive": true` (or an options object) beside `presentation` on a
`chart` node. In Rust, use `Node::interactive_chart` with a
`ChartInteraction`. Without the field, and with `false`, the chart renders
and behaves exactly as before. An interactive chart at its authored range
paints the same cells as the plain presentation until a cursor, tooltip or
selection is drawn over it. [Interactive chart replay](../tests/fixtures/chart-interaction.ndjson)

**Cursor and snapping.** The chart keeps a cursor on one data point,
identified by its dataset (`series`) and point `index`. A pointer move
over the chart maps the pointer column to a data X in the current view and
selects the point nearest to it by X among every dataset's points inside
the view's X range. A tie takes the earlier dataset, then the earlier
point. Rows do not affect the choice. With `crosshair: "none"` and
`tooltip: false`, hovering tracks no cursor. Datasets with no points in
the view are skipped, so an empty chart never has a cursor.

An interactive chart joins the focus order, and a left press focuses it.
With focus, Left and Right move the cursor to the previous or next X of
its dataset. When X zooms, the cursor can step to points outside the view,
and the view pans by the smallest amount that shows them. Up and Down
select the previous or next dataset that has a point, keeping the X and
picking that dataset's nearest point. The first arrow press without a
cursor selects the point nearest the start (Right, Up, Down) or end (Left)
of the view. Escape clears a cursor; without one, Escape is left to the
application. Keys with Control, Alt, Super, Meta or Hyper are ignored.

**Crosshair and tooltip.** The cursor shows while the chart is focused
or under the pointer, and hides (but is kept) otherwise. A dim `┊` guide
runs through the cursor's column on blank plot cells, a `┈` guide crosses
the plot at its row with `crosshair: "both"`, and a bold `◆` in the
dataset's color marks the point. The tooltip is a box beside the guide,
on its right when it fits and otherwise on its left or against the plot
edge. Its first row shows `x` and the cursor X, and each dataset with a
point in the view adds a row with its legend marker, name and the Y of its
point nearest to the cursor X, using the same tie rule. A `›` marks the
cursor's dataset. A tooltip that does not fit the plot is omitted.
Numbers show integers in full, other values with up to two decimals, and
magnitudes from 10⁹ up or below 10⁻³ in scientific notation. Glyphs carry
the meaning, so the crosshair stays legible in monochrome and `NO_COLOR`
sessions.

**Zoom and pan.** The view is a data range within the authored axis
ranges (`home`). Zooming changes the axes named by `zoom`, and panning
moves them. A view never extends past `home` and never spans less than
`home` divided by `max_zoom`; a pan that reaches an edge stops there and
keeps the span. While an axis is zoomed its tick labels are replaced by
the same number of evenly spaced values formatted as above.

- The wheel over the plot zooms in (up) or out (down) by a factor of 0.75
  per step and keeps the value under the pointer in place. Zooming out to
  the full range restores `home` exactly. A horizontal wheel pans X by an
  eighth of the view. Wheel input over a chart with `zoom: "none"` is left
  to enclosing scroll regions.
- With `drag: "pan"`, a left drag that starts in the plot captures the
  pointer and moves the view with it, recomputed from the press so it does
  not drift. With `drag: "select"`, the drag paints a band over the
  selected columns (or rows for Y) and the release zooms to it; a release
  in the press cell keeps the view. The capture ends on release, unmount,
  focus changes and the other pointer capture release paths.
- With focus, `+` or `=` zooms in and `-` or `_` zooms out around the
  cursor point (or the view center), `h` and `l` or Shift+Left and
  Shift+Right pan X by a quarter of the view, `k` and `j` or Shift+Up and
  Shift+Down pan Y, and `0` or Home restores `home`.

**Events and state.** `poll_widget` reports `chart_cursor` with
`cursor` (`series`, `index`, `x`, `y`, or `null` once cleared) when the
cursor point changes, and `chart_view` with `view` (`x_min`, `x_max`,
`y_min`, `y_max`) and `zoomed` when the user changes the view. A drag
reports one `chart_view` on release. Apps can forward a `chart_view` to
`set_chart_view` on other charts to keep them in sync. `widget_state`
returns `kind: "chart"`, `interactive: true`, `view`, `home`, `zoomed`,
`cursor`, and `dragging`. Plain charts keep `{"kind":"chart"}`.

`set_chart_view` takes `key` and `view`. Omitted bounds keep the current
view, and `null` restores `home`. The view is clamped to `home` and the
zoom limit like a user change, and the reply holds `changed` and the
applied `view`. Programmatic changes queue no event. Non-finite or
reversed bounds and keys of other nodes are rejected. Rust exposes
`Session::set_chart_view` and `Session::chart_state`.

Keyed resubmission keeps the view and the cursor. A zoomed view is clamped
to the new authored ranges, and an unzoomed chart follows them, so a
growing time range stays in view. A cursor whose point no longer exists is
cleared.

**Parts.** `chart-crosshair` layers over the guides, `chart-cursor` over
the point marker, `chart-tooltip` over the tooltip box (dataset markers
keep their colors), and `chart-selection` over the select band, whose
default paint is reversed. The SVG export and the browser transport show
the same cells, and the browser forwards hover, wheel and drag input.

### Chart axes and annotations

ABI 1.134 adds logarithmic axes, value ticks with formatted labels,
reference lines and bands, and a second Y axis to a chart `presentation`.
Every field is optional, and a presentation without them renders exactly as
before. The legacy integer `chart` does not take them: its ranges are
integers and it has no tick labels, so the features live on the
presentation, which has both.

```json
{"op": "submit", "root": {"kind": "chart", "key": 1, "presentation": {
  "rows": 12,
  "x": {"min": 0, "max": 86400, "alignment": "center",
        "value_ticks": {"format": {"number": "time_of_day"}}},
  "y": {"min": 1, "max": 10000, "scale": "log10",
        "value_ticks": {"format": {"number": "si", "suffix": " ms"}, "minor": true}},
  "y2": {"min": 0.99, "max": 1, "title": "avail",
         "value_ticks": {"format": {"number": "percent", "decimals": 1}}},
  "annotations": [
    {"kind": "horizontal_line", "value": 300, "label": "SLO p99 300 ms", "line": "dashed"},
    {"kind": "horizontal_band", "from": 0.99, "to": 0.999, "y_axis": "right"},
    {"kind": "vertical_line", "value": 53000, "label": "deploy", "label_position": "start"}
  ],
  "datasets": [
    {"name": "p99", "kind": "line", "points": [{"x": 0, "y": 120}, {"x": 86400, "y": 180}]},
    {"name": "avail", "kind": "line", "y_axis": "right",
     "points": [{"x": 0, "y": 0.9998}, {"x": 86400, "y": 0.9991}]}
  ]}}}
```

- **Scales.** An axis takes `scale`: `linear` (the default), `log10` or
  `log2`. A logarithmic axis needs a positive `min`, or the update is
  rejected. Samples at or below zero cannot sit on it: scatter points and
  bars at those values are skipped, and a line or area is split into runs
  at them, so it breaks there instead of dropping to the bottom and a lone
  sample between them is drawn as a point. A bar or area baseline at or
  below zero extends to the axis minimum. Lines are straight between samples in the scale's space.
- **Value ticks.** `value_ticks` places ticks at data values and labels them
  from those values. It takes an optional `format`, a `values` list and a
  `minor` flag, and the axis's `ticks` list must then be empty. Without
  `values` the axis chooses round values that fit: steps of 1, 2 and 5
  times a power of ten on a linear axis (whole seconds, minutes and hours
  for time labels), and whole powers on a logarithmic one, thinned to every
  second, third and so on power when they would crowd. Labels stay at least
  two rows apart on a Y axis and one blank cell apart on the X axis. A
  logarithmic range without a whole power inside it uses round linear
  values. Explicit `values` outside the axis, or at or below zero on a
  logarithmic axis, are dropped. `minor: true` marks unlabelled minor ticks
  on the rule: 2 to 9 times each power on a base-10 axis whose powers are
  all labelled, and half steps on a linear axis. Value ticks mark the rule
  with `┤`, `├` or `┬` at each label, and with minor ticks the labelled
  ones become `┥`, `┝` and `┰`. Y labels use the gutter and its
  `alignment` as explicit ticks do; X labels sit at their projected column
  with the axis `alignment` and are pulled inside the chart.
- **Formats.** `format` takes `number`: `plain` (the default), `si` (`1`,
  `10`, `100`, `1k`, `1.5M`, `2m`, from nano to exa), `percent` (the value
  times 100, so `0.999` is `99.9%`), `time_of_day` (`HH:MM` of the value in
  seconds, UTC, so Unix timestamps work), or `time_of_day_seconds`
  (`HH:MM:SS`). `decimals` (0 to 9) fixes the decimals of `plain`, `si` and
  `percent` labels; without it, `plain` and `percent` labels show enough
  decimals for the tick step and `si` labels trim trailing zeros. `prefix`
  and `suffix` add text such as `$` or ` ms` around each label.
- **Second Y axis.** `y2` is an axis object like `y`, drawn on the right
  with its own rule, ticks, scale, `style` and `title`. The title sits at
  the plot's top right, clear of the Y title. A dataset or horizontal
  annotation takes `y_axis: "right"` to use it; that is rejected without a
  `y2`. Its rule and labels take columns from the right while at least one
  plot column remains, and its gutter is capped at a third of the width.
  While any dataset uses the right axis, every legend entry ends in `(L)`
  or `(R)`, so the binding reads without colour.
- **Annotations.** Each entry in `annotations` takes `kind`
  (`horizontal_line`, `vertical_line`, `horizontal_band` or
  `vertical_band`). Lines take a finite `value` and bands finite `from` and
  `to` in either order; a missing or misplaced coordinate rejects the
  update. Optional fields are `label` (a string or styled spans), `line`
  (`solid` `─`/`│`, `dashed` `╌`/`╎` or `dotted` `┈`/`┊`), `label_position`
  (`start`, `center` or `end`, the default), `y_axis` (`left` or `right`,
  for horizontal kinds only) and `style`. Bands and lines are drawn beneath
  the datasets, in order, and labels above them. Bands fill their cells
  with `░`, and data drawn over a band keeps the band's background. A line
  outside its axis is not drawn; a band is clipped to the plot, and a band
  edge at or below zero on a logarithmic axis reaches the axis minimum. A
  horizontal label sits on its line (or the band's top row) at the left,
  middle or right with a blank either side, keeping one line cell at the
  near edge when there is room. A vertical label sits beside its line (or
  inside the band) on the top, middle or bottom row. Labels that do not fit
  the plot are omitted. The titles and the legend draw over annotations.
- **Parts.** Stylesheet widget parts `chart-threshold`, `chart-band` and
  `chart-annotation` (each with `-color`, `-background` and `-style`)
  paint lines, bands and labels. An annotation's own `style` layers over
  its part. Glyphs, not colour, tell lines, bands and styles apart, so
  `NO_COLOR` and monochrome terminals keep every annotation readable.
- **State.** `widget_state` on a presentation reports `kind: "chart"`,
  `presentation: true`, the `plot` rectangle (`x`, `y`, `width`, `height`
  relative to the chart), `axes` with `x`, `y` and, when present, `y2`,
  each with its `scale`, `min`, `max` and the resolved value `ticks`
  (`value`, `label` and the cell `offset`: a column for X, a row for Y),
  and `annotations` in order with their `kind`, `visible`, and `row`,
  `column`, `rows` or `columns`. Ticks and placement follow the last
  painted size, and the [live series](#live-series) fields are reported
  beside them.
- **With live and interactive charts.** On a [live](#live-series) chart,
  `time_labels` replace X value ticks, and a following logarithmic X axis
  keeps its ratio instead of its span, so it stays positive. An
  [interactive](#interactive-charts) chart keeps the right axis gutter;
  zoom and pan act on `x` and `y`, while `y2` keeps its range.

In Rust, use `ChartAxis::with_scale` and `with_value_ticks` with
`ChartScale`, `ChartTicks` and `ChartTickFormat` (whose `format` method
formats one value), `ChartPresentation::with_y2` and `with_annotation`
with `ChartAnnotation`, `ChartMark` and `ChartLineStyle`, and
`ChartDataset::with_axis` with `ChartAxisSide`. See the shared [chart axes
and annotations fixture](../tests/fixtures/chart-axes-annotations.ndjson)
and the [`chart_axes` example](../crates/termite/examples/chart_axes.rs).

### Inline images

An `image` node takes exactly one source: `data`, the base64 PNG or JPEG
bytes, or `path`, a file inside the session's image directory. File paths
are off by default. `image_options` with `file_root` enables them for one
existing directory; a relative `path` resolves against it, and a path that
leaves the directory, by `..` or as an absolute path, is an error. One
request line is at most 1 MiB, so larger images use `path`. Encoded images
are limited to 32 MiB and 16 megapixels, with at most 16384 pixels per side.

```json
{"op": "submit", "root": {"kind": "image", "key": 1, "data": "iVBORw0KGgo…",
  "fit": "cover", "align": "start", "vertical_align": "center",
  "alt": "Release chart", "fallback": "half_block"}}
```

The image fills the area its layout gives it. `fit` is `contain` (the
default: scale to fit, keeping the aspect ratio), `cover` (scale to cover
and crop), `fill` (stretch) or `none` (natural size, cropped). `align` and
`vertical_align` are `start`, `center` (the default) or `end`. Without a
layout size, the node asks for one column per eight pixels and the rows that
keep its aspect ratio at its width; `columns` and `rows` set that preferred
size. Fitting uses eight by sixteen pixel cells.

Every image paints a subcell fallback into the frame, so headless snapshots,
`inspect_cell`, attributed snapshots and terminals without graphics show the
picture as text cells. `fallback` is `half_block` (the default: two pixels
per cell, each in its own color), `quadrant` (two by two pixels in two
colors) or `braille` (two by four dots in one color). Subcells with alpha
below one half are transparent and keep the cell's background.

A live terminal shows the real image over those cells with a graphics
protocol: `kitty` (the Kitty graphics protocol), `iterm2` (iTerm2 inline
images) or `sixel`. The session detects one from the environment:
`TERMITE_IMAGE_PROTOCOL` (`kitty`, `iterm2`, `sixel` or `cells`) wins, then
Kitty, Ghostty and WezTerm use Kitty, iTerm2 and VS Code use iTerm2, foot,
mlterm, contour and `TERM` values containing `sixel` use Sixel, and tmux,
screen and every other terminal use cells. A node's `protocol` (`auto`, the
default, `kitty`, `iterm2`, `sixel` or `cells`) forces one for that image.
`{"op": "image_options", "protocol": "kitty"}` forces one for every `auto`
image in the session; omitting `protocol` returns to the detected one. The
reply reports the session `protocol`, the `detected` one and `file_access`.
`image_options` replaces both settings, so send `file_root` again to keep
file access.

The graphics image is rendered at the terminal's cell size in pixels (or
8 × 16 when the terminal reports none) and drawn without moving the cursor.
It is shown only while every visible cell still holds what the image
painted: an overlay, tooltip, notification or selection over any of its
cells withdraws it, and the cell fallback shows with the cover on top. A
scroll region or clip shows only the visible part. When the image changes,
moves, resizes, is covered or unmounts, Termite deletes its Kitty image by
id, or repaints the screen for iTerm2 and Sixel, whose pixels replace the
cells. Suspending the terminal and closing the session delete Kitty images,
and resuming draws them again. Sixel images never touch the last screen row,
where drawing one would scroll the terminal, and use cells there instead.

`widget_state` for an image reports `kind: "image"`, the resolved `protocol`
and the `requested` one, `graphics` (whether the protocol draws the image
now), `covered`, `fallback`, `fit`, `format` (`png`, `jpeg` or `rgba`),
`image` (the decoded `[width, height]`), `cells` (the laid-out
`[columns, rows]`), `visible` (the visible rectangle in frame cells),
`cell_pixels`, `pixels` (the rendered size of the whole area: pixels for a
protocol, subcells for cells) and `alt`. A headless session reports `cells`
unless a protocol is forced, and the browser transport reports `browser`.

`snapshot_svg` embeds each unobstructed image that does not force `cells` as
an SVG `<image>` with a data URI over its cells, clipped to its visible cells,
with the `alt` text as its title. The browser transport draws the same images
as an image layer over the cells. Rust exposes `Node::image`, `Image`,
`ImageView`, `Session::set_image_protocol`, `Session::set_image_file_root`
and `Session::image_state`. The alloc-only `termite-render` crate paints
decoded pixels with `CellBuffer::paint_image`.

A `panes` node takes `mode` (`tabs`, `switcher`, or `collapsible`) and
`items` with `label` and `node`. Set `active` to a child node's key. A
collapsible has one child and accepts `null` for the closed state. Left and
Right select tabs. Enter or Space toggles the focused disclosure. Use
`set_pane` with the container's `key` and `pane` to change its selection
and `active_pane` with `key` to inspect it. Changes queue `pane_changed`.
Inactive content retains its state and leaves the focus traversal.
Plain tab captions and collapsible titles use the first line of each
label for their single-row headers.

ABI 1.74 adds `allow_empty_selection: true` for `mode: "switcher"`.
With this option, omitting `active` or setting it to `null` initially
shows no child. `set_pane` with a null pane hides the current child.
Hidden items stay mounted and retain their state. An empty item list
is valid and can be populated by a keyed scene replacement. Without
the option, a switcher still opens the first item by default. In Rust,
use `Node::switcher_allowing_empty`.

ABI 1.73 adds optional `collapsible_symbols` for `mode: "collapsible"`.
Set `collapsed` and `expanded` to printable single-line strings. An
empty string removes the prefix for that state. Omitted fields use
the existing arrow symbols. A keyed replacement updates the title
and symbols while retaining the pane's open state. Rust exposes
`Node::with_collapsible_symbols` and `CollapsibleSymbols`.

ABI 1.58 advertises `TERMITE_CAP_TAB_STRIP`. For `mode: "tabs"`, set
`tab_strip.divider` to place a printable separator between labels and
`tab_strip.active_underline` to `single` or `double` to underline the active
label. The divider occupies its display width and leaves selection untouched
when clicked. Left and Right wrap between tabs. Home and End select the
first and last tabs. Rust exposes `Node::tabs_with_strip` and `TabStrip`.

ABI 1.97 adds optional `tab_strip.track` for `mode: "tabs"`. A track
reserves a second header row and draws a bar beneath the labels, with a
highlighted run under the active label. `duration_ms` sets the indicator
transition on the session clock (default 300, at most 60000, 0 moves it
immediately) and `easing` takes the transition easing names (default
`ease_in_out`). A new selection starts from the currently displayed
range, so an interrupted transition retargets without jumping. Reduced
motion and terminal resizes show the destination immediately. When the
labels are wider than the strip, the label row and track scroll
horizontally to center the active tab, clamped at both ends, and a
partly visible wide glyph is left blank. A click on the track row
selects the tab above it, and divider columns still leave the selection
unchanged. A keyed replacement keeps the active tab and an in-flight
transition while items are added, relabeled or reordered. With fewer
than two rows the track is clipped, and the child content receives the
rows below the header. Rust exposes `Node::with_tab_track` and
`TabTrack`; other pane modes reject a track.

Structural nodes include `header`, `footer`, `separator`,
`placeholder` with `text`, `digits` with an integer `value`, and
`welcome` with `title` and `subtitle`. `set_title` changes the title
shown in headers. Footers display the current winning keyboard bindings.

ABI 1.94 adds oriented rules and formatted digits. A `rule` node takes
`orientation` (`horizontal` by default, or `vertical`) and `stroke`
(`solid` by default, `ascii`, `dashed`, `double`, `heavy`, `thick`, or
`blank` with the aliases `hidden` and `none`). Its stylesheet type is
`rule`. A horizontal rule measures one row and repeats its stroke across
the allocated width. A vertical rule measures one column and one row and
repeats its stroke down whatever height its container allocates, such as
a row's height. A blank rule keeps its box and paints only its
background. Unless a stylesheet declaration sets that side, a horizontal
rule has a margin of one row above and below, and a vertical rule has two
columns on each side. Submitting the same key with a different
orientation or stroke keeps the component mounted and reflows it. The
legacy `separator` is unchanged.

`digits` also accepts `text` in place of `value`. The string is kept
exactly, including leading zeros and signs. Digits, `A` to `F` in either
case, `+`, `-`, `=`, `×`, `x`, `*`, `/`, `%`, `$`, `€`, `£`, `¥`,
parentheses, `.`, `,`, `:` and spaces use three-row forms. Any other
grapheme is painted literally on the bottom row with blank cells of the
same width above. One blank column separates neighboring graphemes, so
every row has the same display width, including wide literals. That
width drives `width: auto`, `content-align` and clipping. Formatted
digits use light strokes, and heavy strokes when the resolved text style
is bold. The integer form keeps its legacy bold light strokes. Exactly
one of `value` and `text` is required, and text with control characters
is rejected. `set_digits` with `key` and `text` replaces the string on a
mounted `digits` node, switching an integer display to the formatted
form, and returns `{"changed": bool}`. It validates before committing,
keeps the component identity and relayouts only when the measured width
changes. `selectable: true` is accepted on `digits`. Selection maps
every painted cell of a three-row form to its source grapheme, so
`text_selection` and `copy_text_selection` return the source string.
Rust exposes `Node::rule`, `Rule`, `RuleOrientation`, `RuleStroke`,
`Node::formatted_digits`, `Chrome::Rule`, `Chrome::FormattedDigits` and
`Session::set_digits`.

ABI 1.63 advertises `TERMITE_CAP_FOOTER_ACTIONS`. A primary-button press
on a visible footer hint returns the binding's `action` as the routed
input outcome. The current focus stays in place, including when the
chosen binding is scoped to that component. Hint separators and clipped
glyphs have no action, except in the styled hints described below. Applications can use `text_at` to inspect the
action target on a visible hint.

ABI 1.65 adds horizontal scrolling to footers. A horizontal wheel event
moves the footer across its hints. A vertical wheel event over the footer
moves it horizontally when there is room, then can reach an enclosing
scroll region once it reaches an edge. `scroll_state` and `scroll_to`
also accept the footer key. By default, offsets apply immediately.
Offsets survive keyed updates and clamp when the footer grows or its
hints change.

ABI 1.67 adds `options.animated_scroll` to the footer. Set it to
`true` to ease wheel-driven motion over 200 ms on the session clock.
Wheel steps accumulate against the pending destination and continue from
the displayed offset. Reduced motion moves directly to the destination.
A programmatic `scroll_to` cancels the animation, and a new extent clamps
the pending destination. Rust exposes `FooterOptions` and `Node::footer`.

ABI 1.68 adds two independent footer options. `compact` uses one
separator cell between hints and draws the shortcut in bold.
`deduplicate_actions` displays the first visible hint for each action
while every registered shortcut retains its keyboard behavior. Hint
widths, scroll limits and pointer targets use the resulting layout.
The footer displays the first line of each binding description and
keeps the remaining hints on the same row.
Rust exposes `FooterPresentation` and `Node::footer_with_presentation`.

ABI 1.70 lets `footer.options.groups` contain objects with a single-line
`label`, at least two distinct `actions`, and optional `compact` spacing.
Each action can belong to one group. A group uses the first visible
shortcut for each member and displays consecutive members together,
followed by an unlinked group label. A member that appears alone uses
its own hint. Each shortcut retains its own pointer action and keyboard
aliases. Rust exposes `FooterGroup` and `Node::footer_with_groups`.

ABI 1.71 adds `footer.options.palette`. Set `shortcut` to the command
palette binding and optionally override its `label` or `key_display`.
The footer pins the winning binding at the right edge, including when
its normal label is empty. An empty binding label defaults to `palette`.
Other hints scroll in the remaining space, while aliases of the pinned
action remain available from the keyboard. The separator between the
two regions is inert. Rust exposes `FooterPalette` and
`Node::with_footer_palette`.

ABI 1.92 adds `footer.options.key_style` and
`footer.options.description_style`. Supplying either one opts the footer
into styled hints. Each object takes an optional `style` with
`foreground`, `background` and `bold`, `attributes` like an attributed
rich-text span, and `padding` as one cell count for both sides or a
`[left, right]` pair. Unset style fields keep the default presentation,
so compact shortcuts stay bold. The description shows the first line of
the binding label without the usual leading space, and its padding is
omitted when that line is empty. Padding cells use the run's colors
but not its inline attributes, and they share the hint's pointer action.
Group labels use the description style without an action, and the
pinned palette entry uses both styles. Hint widths, scroll limits and
`text_at` use the padded runs. When a styled hint's wide glyph is cut by
either footer edge, its visible cell stays blank but keeps the hint's
colors and action. The separators between hints and between grouped
shortcuts stay inert. [Inline footer replay](../tests/fixtures/inline-footer-styles.ndjson)
Rust exposes `FooterHintStyles`, `FooterRunStyle`, `ChromeTextStyle`
and `Node::with_footer_hint_styles`.

ABI 1.19 advertises `TERMITE_CAP_SESSION_SUBTITLE`. Send `set_subtitle`
with a `subtitle` string to update it and `subtitle` to read it back.
The subtitle is shared by session headers across screens. Headers display
it in normal weight after an em dash. An empty value clears the subtitle
and separator. Updates remeasure intrinsic header widths and scroll
extents. Native Rust exposes `Session::set_subtitle` and `Session::subtitle`.

ABI 1.64 adds per-screen overrides. `set_screen_titles` replaces the active
screen's `titles` object with optional `title` and `subtitle` strings.
`screen_titles` reads the overrides. A missing or null value inherits the
corresponding session value, while an empty string suppresses it. Pass
`titles` to `push_screen` or `add_screen_mode` to set overrides before the
first frame. Each screen keeps its overrides when suspended, and a modal
uses its own titles alongside the underlying screen's header.
Native Rust exposes `ScreenTitles` and the corresponding session methods.
C uses `termite_abi_version()`. C++, Python, Go, and Lua expose the same
packed version through `Session::abi_version()`, `Session.abi_version`,
`ABIVersion()`, and `termite.abi_version()`.

ABI 1.66 lets a `header` take `options` with `tall` and
`expand_on_click` booleans. The tall presentation reserves three rows
and centers the title vertically by default. A completed primary click
on an expandable header toggles its height and leaves keyboard focus in
place. The mounted state survives a keyed update with the same options.
A click routed from a popover to its header owner leaves header height unchanged.
`header_tall` with the header `key` reads the state, and
`set_header_tall` with `key` and `tall` sets it and reports `changed`.
Rust exposes `HeaderOptions`, `Node::header`, and the two session methods.

ABI 1.92 lets a `header` take `title_style` and `subtitle_style`.
Each object takes an optional `style` with `foreground`, `background`
and `bold`, and `attributes` like an attributed rich-text span.
Supplying either one opts the header into styled fields. The styles apply
to the resolved session or screen values, so inheritance, empty-string
suppression and literal text are unchanged, and markup-like titles are
never parsed. Unset fields keep the default bold title and normal-weight
subtitle. The em dash separator takes the subtitle colors without its
inline attributes. Glyphs keep their attributes when the header clips,
expands, or moves its line to the middle row of a tall header.
[Inline header replay](../tests/fixtures/inline-header-styles.ndjson)
Rust exposes `HeaderTitleStyles`, `ChromeTextStyle` and
`Node::with_header_title_styles`.

ABI 1.69 adds an optional header `action` with a single-line `label`
and an action ID. The label appears before the title. Pressing and
releasing the primary button on it dispatches that action and keeps
the current focus and height. A header can use the same action ID as a
keyboard binding and footer hint, as the workspace demo does for its
command palette. Rust exposes `HeaderAction` and
`Node::header_with_action`.

ABI 1.95 adds an optional header `clock` that reserves a right-hand
slot. It takes `format` (default `%X`), a positive column `width`
(default 10), and `show` (default `true`). A slot with `show: false`
stays blank. Without `clock`, a header keeps its previous layout and
snapshot. The slot is reserved before the title is measured, so the
title and leading action keep the same bounds with a blank or visible
clock. When the header is narrower, the slot is clipped to the header and
the title and action use the remaining cells, possibly none. With a slot,
a title that no longer fits ends in an ellipsis. The clock is centered in
its slot on the row the title uses, which is the middle row of a tall
header. Its cells carry no action target, and a click on them follows
the header's `expand_on_click` behavior. `header_clock` with `key`
returns the active screen's header clock or `null`. `set_header_clock`
with `key` and `clock` (an object or `null`) replaces it and reports
`changed`. The change lasts until the header unmounts or a keyed update
supplies a different clock. A request with an unsupported format, a zero
width, or an unknown field fails before anything changes.

Formats use a fixed English locale. Supported directives are `%a`, `%A`,
`%b`, `%h`, `%B`, `%c`, `%C`, `%d`, `%D`, `%e`, `%F`, `%g`, `%G`, `%H`,
`%I`, `%j`, `%k`, `%l`, `%m`, `%M`, `%p`, `%r`, `%R`, `%S`, `%T`, `%u`,
`%U`, `%V`, `%w`, `%W`, `%x`, `%X`, `%y`, `%Y`, `%z`, `%Z`, and `%%`.
`%c` is `%a %b %e %H:%M:%S %Y`, `%D` and `%x` are `%m/%d/%y`, `%F` is
`%Y-%m-%d`, `%r` is `%I:%M:%S %p`, `%R` is `%H:%M`, and `%T` and `%X` are
`%H:%M:%S`. `%p` is `AM` or `PM`, `%z` is `±HHMM`, `%V`, `%G`, and `%g`
use ISO 8601 weeks, and `%U` and `%W` count weeks from the first Sunday
or Monday. Other directives, a trailing `%`, and control characters are
rejected.

Clocks read the session's wall time, which is separate from the
scheduler clock. Live terminals and the browser host sample the host's
local date, time, UTC offset, and zone abbreviation. A live terminal
whose frame shows a clock repaints it at each second boundary while a
poll waits, without delivering an input, and samples the current time
when it resumes or regains focus. The browser host refreshes on its
existing heartbeat. A headless session starts at
`1970-01-01T00:00:00+00:00` and follows `advance_clock`. `set_wall_time`
restarts the headless wall time from the given value at the current
scheduler instant, so timers, animations, and earlier advances keep
their elapsed time. Headless `%Z` is `UTC` for a zero offset and
`UTC±HH:MM` otherwise. Rust exposes `HeaderClock`, `ClockFormat`,
`WallTime`, `Node::with_header_clock`, and the `header_clock`,
`set_header_clock`, `wall_time`, and `set_wall_time` session methods.
Alloc-only callers can format a supplied `WallTime` with the
`termite-render` `ClockFormat`.

ABI 1.20 advertises `TERMITE_CAP_TERMINAL_SUSPENSION`. On a live session,
`suspend_terminal` releases terminal input and display modes so the host
can run a command or interactive program. `resume_terminal` reapplies the
requested modes and redraws the mounted view at the current terminal size.
Both reply with `changed`. `terminal_suspended` reports the current state.
Headless and browser sessions have no live terminal to suspend.

The session retains exclusive ownership during suspension. Input polls
return no terminal input. Document `draw` can return a snapshot without
writing the terminal frame. A resumed inline viewport starts at the
current cursor position. Rust applications can wrap a host callback with
`Session::with_suspended_terminal`, which attempts restoration even if the
callback panics.

ABI 1.21 advertises `TERMITE_CAP_OUTPUT_ROUTING`. Send `route_output`
with a `stream` of `stdout` or `stderr` and the `key` of a mounted log.
Use a null key to disconnect the route. Send `write_output` with the
stream and a UTF-8 `text` record from the session owner thread. The reply
reports `accepted: false` when the stream has no route. Hosts can capture
worker and subprocess output and forward it through these operations.
Rust workers can clone a `Session::output_sender` and call `send` directly
from a background thread.

The next draw appends queued records in submission order to active logs.
A saved screen receives its queued output when it becomes active and draws
again. Rerouting a stream or unmounting its log discards its pending records
and invalidates the affected senders. CRLF becomes a newline, and the log
renders embedded terminal controls as inert text. The session accepts up
to 128 pending records of 16 KiB each.
When the queue is full, drain it by drawing the destination and retry.

ABI 1.85 adds output subscriptions beside the direct route. Send
`subscribe_output` with the `key` of a mounted component, a nonempty
`streams` list, and an optional `delivery` of `event` (default) or `log`.
Event delivery queues a nonbubbling widget event for the subscriber,
`{"kind":"output","stream":"stderr","text":"..."}`, with the subscriber's
`key` and mount `generation`. The text is the submitted data, controls
included. Log delivery requires a mounted log and appends the record with
the route's control handling. Subscribing the same component again
replaces its streams and delivery and keeps its place in the delivery
order. `unsubscribe_output` with a `key` replies `removed` and discards
that component's pending records. Unmounting a subscriber cancels its
subscription. Other subscribers and the direct routes stay active.

Each `write_output` call is one record. It is queued once, counts once
against the 128-record limit, and goes to the stream's route followed by
matching subscribers in registration order. `accepted` is true when the
stream has a route or a subscriber. `poll_widget` and `draw` deliver
pending events in submission order, and `draw` also appends log
deliveries. A record waits while its destination is on a saved screen and
never reaches a component remounted at the same key. Rerouting a stream
discards only the route's pending deliveries.

Rust exposes `Session::subscribe_output` with `OutputSubscription` and
`OutputDelivery`, `Session::unsubscribe_output`, and
`Session::output_writer`. An `OutputWriter` is a thread-safe
`std::io::Write` adapter. Each write call becomes one record of at most
16 KiB, ending on a character boundary. The writer stays valid across
reroutes until the session closes. Python provides
`termite_tui.capture_output(session, stdout=True, stderr=True, tee=False)`.
It replaces `sys.stdout` and `sys.stderr` within a `with` block, sends
each write as one record, and restores the previous streams when the
block exits, including by an exception. Writes from other threads wait
until the next owner-thread write, flush, or exit. With `tee`, each write
is also echoed to the replaced stream. After the session closes, a
captured write raises `BrokenPipeError`. Writes with no destination are
discarded. Go provides `NewOutputWriter`, an `io.Writer`. C provides
`termite_document_write_output`. C++ provides `authoring::write_output`
and `authoring::OutputBuffer`, a stream buffer that submits each flush.
Lua provides `authoring.write_output` and `authoring.output_printer`.
Writes to file descriptors 1 and 2 still go directly to the host.

An `animated` node takes a numerical `transition` ID, a `child`, and a
`property` of `position`, `x`, `y`, `width`, `height`, `foreground`,
or `background`. `position` takes a position sample. The other geometry
properties take number samples. Both colors take RGB samples. Position
and size changes affect the child within the allocated clip. Draws sample
the session clock and use the same geometry for pointer targeting.

A `markdown_viewer` takes `source` and `rows`. Up, Down, Page Up, Page Down,
Home, and End scroll. Left and Right select a visible link, and Enter
activates it. `widget_state` returns headings and the scroll position.
`jump_markdown` with `key` and zero-based `heading` brings a heading into
view using the current viewport width.

ABI 1.81 adds incremental Markdown. `append_markdown` with `key` and a
`source` fragment appends to the mounted viewer's retained source and parses
it as one document, so emphasis, links and headings split across writes
render once they complete. The reply's `retained_bytes` counts the leading
source bytes whose rendered blocks were kept. The block holding the last
complete line and everything after it are parsed again, and a document with
link reference definitions is parsed again in full. `finish_markdown` with `key` marks
the stream complete and replies with `changed`; later appends are rejected.
`widget_state` reports `finished`. Appends keep the reader's scroll position,
heading anchor and still-present selected link. A viewer with
`tail_anchor: true` starts engaged and reports `tail_engaged`. While engaged
it keeps the last row in view as content grows. Scrolling away from the end
releases it and scrolling back to the last row engages it again. A keyed
resubmission with the same authored `source` keeps the streamed document,
and a different `source` replaces it.

Editors optionally highlight Rust or JSON tokens with the `syntax` option.

### Editor syntax profiles

ABI 1.119 adds grammar-backed highlighting as an optional library feature.
Build `termite-tui` or `termite-tui-ffi` with the Cargo feature `syntax` to
include the Tree-sitter 0.25.10 runtime and the packaged grammars `bash`,
`css`, `go`, `html`, `java`, `javascript`, `json`, `markdown`, `python`,
`regex`, `rust`, `sql`, `toml`, `xml` and `yaml`. Each packaged grammar
carries the matching highlight query from Textual 8.2.8. `syntax_catalog`
reports `"available": true` with the installed grammars, their parser ABI,
and the theme and profile names. A library built without the feature replies
`{"available": false, "grammars": [], "themes": [], "profiles": []}`, rejects
every syntax mutation as unsupported, and rejects a scene that selects a
profile. The legacy `syntax` option keeps its lexical highlighter and its
[token parts](#theme-palettes) in both
builds.

A theme maps exact capture names to style fields: `foreground` and
`background` color codes, and `bold`, `dim`, `italic`, `strike` and `reverse`
booleans, and `underline` (`none`, `single` or `double`). The packaged theme
is `termite`. A profile names an installed grammar, a theme, and an optional
query. Without `query`, a packaged grammar uses its packaged query. Profile
names, theme names and capture names use 1 to 64 ASCII letters, digits, `-`,
`_` or `.`.

```json
{"op":"define_syntax_theme","name":"warm","styles":{"string":{"foreground":258,"italic":true}}}
{"op":"define_syntax_profile","name":"strings","grammar":"json","theme":"warm","query":"(string) @string"}
{"op":"submit","root":{"kind":"editor","mode":"document","key":1,"value":"[\"a\"]","options":{"syntax_profile":"strings"}}}
```

An editor selects a profile with `options.syntax_profile`. It cannot be
combined with `syntax`. A submit that names an unknown profile is rejected
and the previous view stays mounted. Defining a profile compiles its query
before publishing it. An invalid query, unknown grammar or unknown theme is
rejected and leaves the previous profile in use. Redefining a theme or a
profile repaints its mounted editors on the next draw. Switching an editor's
profile by resubmitting the keyed scene keeps its text, focus, selection,
scroll and edit history. Removing a profile that any screen's editor selects,
a theme that a profile uses, or a grammar that a profile uses is rejected.
Packaged grammars cannot be removed or replaced.

Paint is cached by editor, text, profile query and theme. As in Textual,
the parser sees the text with its last line terminated by a newline, so a
final Markdown heading parses as a heading. Captures become UTF-8 byte
ranges within the text. Each grapheme takes the composed style at its first byte.
Broader captures apply first. For equal ranges, later query patterns apply
last, so a later capture wins conflicting fields while compatible fields
from other captures remain. Text predicates such as `#eq?`, `#match?` and
`#any-of?` filter captures. Other directives, such as `#set!`, do not change
paint. Selection and caret cells keep the editor selection background and
bold over syntax paint, including syntax backgrounds, while the syntax
foreground and attributes remain. Literal tab cells take the style of the
capture around the tab. Redefining a mounted profile with another grammar
reparses and repaints its editors. Wrapping, scrolling and pointer positions
use the editor's normal geometry.

Native grammars are registered outside the scene protocol through
`termite_register_syntax_grammar`, Rust's
`Session::register_syntax_grammar` with a `SyntaxLanguageFn`, C++
`Session::register_syntax_grammar`, Python
`Session.register_syntax_grammar(name, entry)`, Go
`Session.RegisterSyntaxGrammar` and Lua
`session:register_syntax_grammar(name, lightuserdata)`. The entry is the
generated parser function, such as `tree_sitter_json`. Only register trusted
parser code. The host keeps the parser module loaded until
`remove_syntax_grammar` succeeds or the session closes. Registering a caller
grammar under an existing caller name replaces it after every dependent
profile query compiles against the new grammar. Rust exposes the same
operations as `Session::syntax_catalog`, `define_syntax_theme`,
`define_syntax_profile` and the removal methods, with `SyntaxTheme`,
`SyntaxStyle` and `SyntaxProfile` builders.

### Session clipboard

Copy and cut from unmasked fields populate the session clipboard. The host
can read it with `clipboard` or set it with `set_clipboard` and a
`value` of text or `null`. Ctrl+V pastes session clipboard text. Terminal
paste reports deliver pasted text directly. In ABI 1.86,
`copy_to_clipboard` also replaces the session clipboard and, after
`set_clipboard_export`, exports it to the host. `bell` requests a terminal
bell. See [clipboard export and terminal bell](transport-protocol.md#clipboard-export-and-terminal-bell).

Use `set_hyperlinks` with `enabled: true` to emit OSC 8 on a known capable
terminal. `hyperlinks` reports the setting. Semantic link events remain
available with the setting on or off. Targets with control characters remain
semantic-only.

### Text selection across components

ABI 1.83 adds `selectable: true` on `label`, `rich_text` and `markup`
nodes. ABI 1.94 also accepts it on `digits`. Submitting it on any other node is rejected; `false` is accepted
everywhere and is the default, so existing scenes are unchanged. Pressing the
primary button on a selectable node starts a selection, and dragging moves
its end over any selectable node on the active screen. Nodes without the
option are skipped and do not move the end. Each end is the caret before the
grapheme under the pointer. Beyond the end of a row, the caret follows that
row's last grapheme, and on a row without text it moves to the next painted
grapheme. A release without movement, or a press anywhere else, clears the
selection. Selection never consumes the input, so links, editors, buttons and
scrollbars still receive it.

Selected graphemes use the editor selection style (indexed background color 4, bold)
without changing geometry. Ends are stored as source offsets of mounted
component generations, so resizing, scrolling and stylesheet changes repaint
the same text. Only visible cells are highlighted.

`text_selection` returns `{"selection": null}` or `{"selection": {"start":
{"component": {"key", "generation"}, "offset"}, "end": {...}, "text"}}`.
Offsets count graphemes in the node's source text, and `start` precedes `end`
in visible node order whichever way the drag went. The text keeps authored
line breaks and tabs, adds nothing at soft wraps, and joins successive nodes
with one newline. Clipped and scrolled-out text between the ends is included.
`copy_text_selection` writes that text to the session clipboard and returns
`{"text": ...}`, or `{"text": null}` without changing the clipboard.
`clear_text_selection` returns `{"cleared": true}` when text was selected.

Each screen keeps its own selection. A pushed screen starts empty, the
covered screen's selection returns when the screen above it is popped, and
popping a screen discards its selection. Unmounting either end clears the
selection, and later text updates clamp the ends to the new text. In Rust, use
`Node::with_text_selection`, `Session::text_selection`,
`Session::copy_text_selection` and `Session::clear_text_selection`.

### Screen text selection

ABI 1.110 adds `set_screen_selection` with `enabled`, which replies
`{"screen_selection": enabled}`, and `screen_selection`, which returns the
setting. It is off by default, so existing sessions are unchanged, and it
applies to every screen of the session. While it is on, completed primary
clicks counted by [click chains](workspace-protocol.md) act on selectable nodes:

- The second click of a chain selects all text of the clicked node.
- The third click selects from the start of the first to the end of the last
  selectable node inside the clicked node's parent, skipping nodes without
  `selectable`. A root node has no parent and selects only itself.
- Every press still starts a new selection, so the first click and the fourth
  and later clicks of a chain leave nothing selected. Dragging is unchanged.

A Ctrl+C press with a nonempty selection copies its text with
`copy_to_clipboard`, so the session clipboard is replaced and, after
`set_clipboard_export`, the text is exported. The routed outcome is
`updated` and the selection stays. Without a selection, or with the option
off, Ctrl+C keeps interrupting. Application bindings on Ctrl+C and widgets
that handle the key still take precedence. In Rust, use
`Session::set_screen_selection` and `Session::screen_selection`.

## Live inspector

ABI 1.128 adds the opt-in live inspector. Send `devtools_start` to record
an event log and frame timings, turn on terminal inspect mode with F12, and
serve a token-protected browser inspector on `127.0.0.1` when the library
includes the `devtools` feature. The C library includes it by default.
Send `{"op": "devtools_start", "server": false}` to capture events without
a server. `devtools_tree` lists the mounted components with their selector
identity and bounds. `devtools_style` lists the stylesheet rules that match
a component, with their specificity and the winning declarations.
`devtools_events`, `devtools_timings`, `devtools_select`,
`devtools_inspect_mode`, `devtools_stylesheet`, `devtools_apply_stylesheet`
and `devtools_stop` complete the set. ABI 1.139 adds
`devtools_contrast_overlay` with a `level` (`aa` or `aaa`, or `null` to
clear): the presented frame marks each run that
[`contrast_audit`](#contrast-checks) reports at that level on a highlighted
background, and `devtools_status` reports it as `contrast_overlay`. A session that never starts the
inspector keeps no inspector state and runs no thread, and its replies do
not change. Setting `TERMITE_DEVTOOLS=1` starts the inspector for every
live terminal session. The [live inspector guide](devtools.md) describes
each reply and the security model.

## Accessibility tree

ABI 1.140 adds a semantic accessibility tree that a session derives from
the arranged frame of its active screen, an optional `accessible` object on
every scene node, and four operations. The tree is derived only when asked:
a session that never sends these operations derives and keeps nothing, and
its replies do not change. The [accessibility guide](accessibility.md)
describes the role mapping, the [screen-reader mode](#screen-reader-mode)
and the browser mirror.

`accessibility_tree` returns the nodes in depth-first order, the screen root
first. An optional `root` key returns the subtree of one component; send
`"bounds": false` to leave out cell bounds.

```json
{"op": "accessibility_tree", "bounds": false}
{"focus": 4, "active": "4", "nodes": [
  {"id": "screen", "role": "application", "name": "Settings", "parent": null, "depth": 0},
  {"id": "4", "key": 4, "role": "checkbox", "name": "Reduce motion",
   "states": {"checked": false, "focusable": true, "focused": true}, "parent": "screen", "depth": 1},
  {"id": "5", "key": 5, "role": "combobox", "name": "Theme", "value": {"text": "dark"},
   "states": {"expanded": false, "focusable": true}, "parent": "screen", "depth": 1}]}
```

- `id` is unique in the tree: the component key, `"<key>:<item>"` for a
  synthetic child such as a tree item, an option, a tab, a toolbar button
  or a table row, `"<key>:<row>:<column>"` for a table cell,
  `"<key>:header"` for a table header row, `"<key>:panel"` for the panel a
  tab list or collapsible pane controls, `"<key>:menu"` for an open select
  menu, and `"screen"` for the root. `key` is the owning component and
  `item` the item key of a synthetic child.
- `role` is a WAI-ARIA 1.2 role. The root is `application`, or `dialog` with
  the `modal` state when a modal screen is active; nodes covered by the
  modal are left out. Unnamed layout containers fold into their parent.
- `name`, `description`, `role_description`, `value` (`text`, `now`, `min`,
  `max`), `states`, `level`, `position` (`[position, set size]`),
  `orientation`, `live` (`polite` or `assertive`), `relations`
  (`labelled_by`, `described_by`, `controls` and `active_descendant`, by id)
  and `bounds` (`[x, y, width, height]`) are left out when they do not
  apply. `states` lists only `true` flags and the optional `selected`,
  `expanded`, `checked` (`true`, `false` or `"mixed"`) and `pressed` states.
- `focus` is the focused component; `active` is the id of the node that has
  focus: the component itself or its active descendant, such as the current
  tree item, option, tab or table cell.

Tables, trees and structured lists expose only their arranged rows, each
with its index in `position`, so a 100,000-row table produces about as many
nodes as it shows. Charts, sparklines and plots carry a textual description
(series names, axis ranges and the latest values) instead of glyphs, and
text drawn only from box, block or braille characters is left out.

`accessibility_text`, with an optional `width` to wrap at, returns the
linear rendering a screen reader would hear: the screen title, one line per
landmark, heading and control in reading order, and the focus line.

```json
{"op": "accessibility_text"}
{"text": "Screen: Settings\nbanner: Settings\ncheckbox Reduce motion, not checked\ncombobox Theme, dark, collapsed\nbutton Save\nFocus: checkbox Reduce motion, not checked, 1 of 3 controls\n"}
```

`accessibility_events` returns what changed since the previous call. The
first call starts the comparison: from then on the session keeps the last
tree and compares each painted frame with it.

```json
{"op": "accessibility_events"}
{"events": [{"kind": "focus", "id": "5", "role": "combobox", "name": "Theme"},
            {"kind": "name", "id": "9", "from": "Ready", "to": "Busy"},
            {"kind": "state", "id": "4", "state": "checked", "value": true}],
 "announcements": [{"text": "Warning: Disk. 90% full", "politeness": "polite", "time_ms": 0}]}
```

Event kinds are `focus` (`id`, `role`, `name`), `name` and `value` (`id`,
`from`, `to`), and `state` (`id`, `state`, `value`, `null` when the state no
longer applies). Progress bars report a value change only when it crosses a
tenth of the range or completes.

`announce` queues a message: `{"op": "announce", "text": "Saved",
"politeness": "assertive"}` (`polite` by default) replies `null`; empty text
is refused. Managed notifications are announced when shown as `"<Severity>:
<title>. <body>"`, assertively for `error`; field validation failures are
announced assertively with their messages and mark the field `invalid`. A
node with `live` set announces its new name or value; changes to one node
are coalesced to one announcement per 500 ms of session clock carrying the
latest text. Logs and loading indicators are live (`polite`) by default.
The session keeps the last 50 announcements whether or not anything polls.

The `accessible` node field overrides the built-in mapping:

```json
{"kind": "drawing", "key": 6, "columns": 4, "rows": 1, "commands": [],
 "accessible": {"role": "img", "name": "Network map"}}
{"kind": "rule", "key": 7, "accessible": {"hidden": true}}
```

Its fields are `role` (an ARIA role name), `name`, `description`,
`value_text`, `live` (`off`, `polite`, `assertive`), `role_description`,
`labelled_by`, `described_by` and `controls` (component keys) and `hidden`
(drop the node and its subtree). An absent or `null` field keeps the
derived value. A present string replaces it, and an empty string `""`
replaces it with empty text, so `"name": ""` gives an unnamed node.
Helpers that build the object follow the same rule: leave a field out to
derive it, and send an empty string as is. An unknown role or live value, an unknown
field, or a relationship to a key that is not in the submitted view rejects
the update as an invalid view and keeps the previous scene. Rendering never
changes. `custom` nodes' `accessibility` metadata, and a Rust
`CustomWidget::accessibility`, map into the tree (`generic` to `group`,
`progress_bar` to `progressbar`, `chart` to `figure` with the role
description `chart`, `image` to `img`, the others by name).

The browser inspector may run `accessibility_tree` and
`accessibility_text`, and shows them on its Accessibility tab. Rust exposes
`Session::accessibility_tree`, `accessibility_subtree`,
`accessibility_text`, `poll_accessibility_event`,
`stop_accessibility_events`, `announce`, `announcements` and
`Node::with_accessible`. The
[accessibility replay](../tests/fixtures/accessibility.ndjson) checks the
tree, the text, events, announcements, overrides and a modal screen across
the bindings.

### Screen-reader mode

ABI 1.146 adds the terminal screen-reader mode, advertised as
`screen_reader_mode`. A session in this mode writes a linear transcript
for screen readers instead of painting cells. It is opt-in: the
`accessibility` object of the [open options](transport-protocol.md) turns
it on, and nothing changes for sessions that leave it out.

```json
{"version": 1, "options": {"backend": "crossterm", "viewport": {"kind": "fullscreen"},
 "accessibility": {"screen_reader": true}}}
```

`accessibility` takes `screen_reader`, `reduced_motion` (start with reduced
motion on) and `environment`, all `false` by default. With
`"environment": true` the session also applies `TERMITE_SCREEN_READER`
(`1`, `true`, `yes` or `on`) and `TERMITE_ACCESSIBILITY` (a comma-separated
list; `screen-reader` and `reduced-motion` are read) when it opens; the
environment is never read otherwise. Unknown fields are rejected.

In a live terminal, with the fullscreen, fixed or inline viewport, the mode
uses neither the alternate screen nor cursor positioning, colour or SGR
attributes, and leaves the cursor visible after the last line. Every line
ends with CR LF. The viewport only sizes the layout. The transcript holds:

- the outline when the first screen appears, a screen is pushed or popped,
  a mode switches or a modal opens, and after the terminal resumes: the
  `accessibility_text` lines without wrapping. The first outline waits
  until the screen has content, so a frame painted before the first
  `submit` (an `inspect` to measure the screen) does not use it up;
- one line per focus move, the focus line without its `Focus:` prefix
  (`button Save, 2 of 2 controls`);
- one line per value or state change of the focused item with only what
  changed (`checked`, `Theme: light`); typed text is not echoed, since the
  terminal reader echoes keys;
- one line per announcement, with `Alert: ` before an assertive one.
  Assertive announcements come first, polite ones after the lines of the
  current key.

Control characters become spaces and box-drawing, block element and
braille characters are left out. Reduced motion stays on while the mode is
active; `reduced_motion` with `enabled: false` is remembered and applies
when the mode ends.

Three global review bindings are registered and listed in the help panel's
binding table: `ctrl+alt+r` rereads the focused item with its description,
`ctrl+alt+s` writes the outline again, and `ctrl+alt+n` replays the last ten
announcements (`No announcements` when there are none). Their keymap
identifiers are `screen-reader.reread-focus`, `screen-reader.read-screen`
and `screen-reader.replay-announcements`, so `set_keymap` and
`update_keymap` move them. A binding in any scope whose action is one of
the reserved review actions, the three largest action ids
(`18446744073709551613` rereads, `18446744073709551614` reads the screen,
`18446744073709551615` replays), also reviews; a global binding on the same
chord replaces the default one.

| Operation | Fields and reply |
| --- | --- |
| `screen_reader` | Without `enabled`, returns `{"enabled": bool}`. With `enabled`, turns the mode on or off in a headless session and replies `null`; a live session chooses it when it opens and refuses a change as unsupported |
| `screen_reader_transcript` | Returns `{"lines": [{"kind": ..., "text": ...}]}`, the lines written since the previous call (at most the last 1024), after writing what is due. `kind` is `screen`, `outline`, `focus`, `change`, `announcement`, `alert`, `review` or `output`. Unsupported outside the mode |

```json
{"op": "inject_interaction", "input": {"kind": "key", "key": "tab", "phase": "press"}}
{"op": "poll_interaction", "timeout_ms": 0}
{"op": "screen_reader_transcript"}
{"lines": [{"kind": "focus", "text": "combobox Theme, dark, collapsed, 2 of 3 controls"}]}
```

Rust exposes `AccessibilityOptions` (`from_environment`, `from_values` and
builders) as `SessionOptions::accessibility`, and `Session::screen_reader`,
`set_screen_reader`, `review`, `take_screen_reader_lines` and
`set_announcement_sink`, which sends the lines to an `AnnouncementSink`
instead of the terminal. The
[screen-reader replay](../tests/fixtures/screen-reader.ndjson) checks the
outline, focus and change lines, announcements, the review keys and the
forced reduced motion across the bindings, and
[`verify_screen_reader.py`](../tests/verify_screen_reader.py) checks the
terminal bytes in a pseudo-terminal.
