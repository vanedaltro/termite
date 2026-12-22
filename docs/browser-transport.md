# Browser transport

Build the optional Rust browser adapter and run the reference application.

```sh
cargo run --locked -p termite-tui --features browser --example browser
```

Open the printed session URL. The browser field supports typing and paste,
Tab moves focus, and Enter activates the button. The client uses the same
normalized events and logical frame rendering as a hosted headless session.
It preserves wide glyph occupancy and handles browser viewport changes.

Pass `-- --devtools` to also start the [live inspector](devtools.md). The
example prints a second URL for the inspector page, which selects
components, shows their style rules and edits the stylesheet of the session
shown in the first page.

Pass `-- --screen-overlays` after the same command to try a raised button.
Scroll over the left column to move its anchor, then narrow the browser to
see the button clamp to the viewport. The button accepts clicks outside
the column.

The reference host listens only on IPv4 loopback. A single client connects
using the short-lived token in the URL fragment. The browser removes the
fragment after reading it. Requests must match the server host and origin.
On page exit the client sends a disconnect message and the host closes the
session. A client that stops responding expires after 15 seconds, and a
session that no client connects to within 120 seconds expires too. Hosted
deployments can provide their own transport and access policy.

The version 1 JSON protocol accepts `connect`, `input`, `refresh`,
`preferences`, `accessibility_action` and `disconnect` messages on
`POST /session`. Each request body is one packet,
`{"version": 1, "message": {"kind": "refresh"}}`. Every message kind,
including `refresh` and `disconnect`, rejects keys it does not define with
`400 invalid browser message`. Version 1 is frozen for the life of ABI 1: an
incompatible change would add version 2 beside it. The live inspector's
`{"ok": ...}`/`{"error": ...}` envelope is internal to `termite-web` and
not part of this protocol. [Accessibility](#accessibility) describes
`preferences` and `accessibility_action`. Each successful connection,
input, or refresh reply includes an ordered sequence number, effective
input modes, the routed result, the current frame if it changed, and the resolved
`pointer` cursor name or null. A pointer change can arrive without a new frame.

An `input` message carries any interaction input of the
[workspace protocol](workspace-protocol.md), including, from ABI 1.141,
committed `text` and input-method `compose` steps, which a page or a
WebAssembly host can send for the focused field.

From ABI 1.144 a frame also carries `caret`, the screen cell of the
focused field or editor caret, as `{"column":4,"row":1,"width":2}`; the
key is absent when no field or editor has focus or its caret is clipped.
Inside an input-method composition it is the caret inside the preedit.
The bundled page (and so the WebAssembly demos) keeps a visually hidden,
`aria-hidden` `textarea` on that cell and moves the keyboard focus to it
while a field or editor is focused, because browsers attach an input
method only to an element that accepts text. Keys still bubble to the
screen's handlers. `compositionstart`, `compositionupdate` and
`compositionend` become `compose` inputs (`start`, `update` with the
preedit, `commit` with the result; the textarea's selection inside the
composition is sent as the preedit caret), and `beforeinput` text outside
a composition (`insertText`, `insertReplacementText`, such as a dead key's
result, the emoji picker or dictation) becomes a `text` input, as does a
key whose `key` value is several scalars. Keys with `isComposing`,
`Process` or `Dead` stay with the input method. A virtual keyboard's
`insertLineBreak` or `insertParagraph`, `deleteContentBackward` and
`deleteContentForward` arrive as Enter, Backspace and Delete. Focus moving between the screen and the textarea does not
report a terminal blur. Paste keeps its own path and limit.

The browser marks motion, drag, and release reports outside the
logical screen with `outside_viewport: true` on the input message.
An outside event can clear hover or complete a captured gesture
without selecting an in-screen cell. Canceling or losing primary
pointer capture sends an outside release, which cancels a pending
click.
Frame cells have a symbol, display width, foreground, background, and
bold state. Continuations report zero width. A `connect` or `resize`
larger than 240 columns or 120 rows, or with a zero dimension, is refused,
so the reference client clamps the viewport to that size. The server
accepts at most 128 KiB per request.

Cells carrying text flags also include an `attributes` object with dim,
italic, overline, reverse, hidden, and strike booleans, `underline`
(`none`, `single`, or `double`), `underline_color` (a CSS color or null),
and `blink` (`none`, `slow`, or `rapid`). The reference client dims the
foreground by blending 35% of the background into it. It shows blinking
text continuously when the operating system asks for reduced motion or
the frame response's `reduced_motion` is true (the session's
`set_reduced_motion` flag).

Bind a host with `BrowserHost::bind`, then call `serve` with a hosted
in-memory session on that session's owner thread. Its dispatch callback can apply
application actions before the next frame is sent. The reference host
advances the existing virtual clock between client updates. Chromium
conformance compares the resulting cells to an independent headless replay.

The protocol does not need the server. With the `web` feature,
`BrowserPage` answers the same packets in-process and reports the status
and message this host would refuse a packet with. A page can install its
own transport as `window.termiteTransport` before loading the painter;
the [WebAssembly guide](webassembly.md) uses this to run sessions inside
the page.

## Accessibility

The bundled page connects with `accessibility: true` and the page's
display preferences (the `message` of the packet):

```json
{"kind": "connect", "input": {"mouse": true}, "columns": 80, "rows": 24,
 "accessibility": true,
 "preferences": {"reduced_motion": false, "contrast": "no_preference", "forced_colors": false}}
```

`contrast` is `more`, `less` or `no_preference`. When a media query
changes the page sends `{"kind": "preferences", "preferences": {...}}`.
The session records the values for `Session::host_preferences`; it does
not change its own reduced-motion flag or palette, which stays the
application's decision.

Every frame response has `reduced_motion`. With `accessibility: true` it
also has:

- `accessibility`: the [`accessibility_tree`](dashboard-protocol.md#accessibility-tree)
  reply (`focus`, `active` and `nodes`) plus a `revision` number, sent on
  connect and afterwards only when the tree changed;
- `announcements`: `[{"text": "...", "politeness": "polite" | "assertive"}]`,
  the notifications, validation failures, live-node changes and
  `announce` messages since the previous response, when there are any.

A client without `accessibility` gets neither, and the session derives no
tree for it.

An `{"kind": "accessibility_action", "key": "13", "action": "activate"}`
packet acts on the node with that id (a component key is accepted as a
number). `focus` focuses the node's component; `activate` also presses
Enter; `increment` and `decrement` press an arrow key along the node's
orientation; `expand` and `collapse` press Right or Left on a tree item,
Escape to close a select and Enter otherwise, only when the node's
expanded state differs; `select` steps the component's cursor to an item
such as a tab or an option (and checks a radio button). An item is
reached by arrow keys from the active item. These keys are routed like
input, so the dispatch callback sees them. An unknown node, or one whose
component cannot take focus, is ignored; an unknown action is refused
with 400.

The painter turns `#screen` into `role="application"` with
`aria-roledescription="terminal application"` and the screen title as
its name, moves the painted cells into an `aria-hidden` child and keeps a
second child with one element per semantic node (`id="a11y-<node id>"`),
carrying the ARIA role, name, value and states. Elements are reconciled
by id, so unchanged nodes keep their identity, and each lies over its
node's cells with transparent text and no pointer events: the page looks
the same and the pointer still reaches the cells. `aria-activedescendant`
on `#screen` names the focused node. A screen reader's press on a mirror
element arrives as a click and becomes an `accessibility_action`
(`select` for tabs, tree items and rows, `activate` otherwise); a page
can send any action by dispatching
`new CustomEvent("termite:accessibility-action", {detail: {key, action}})`
on `#screen`. Announcements fill two visually hidden live regions,
`role="status"` (polite) and `role="alert"` (assertive), which the
painter clears and refills so a repeated message is read again. A custom
transport can set `accessibility: false` on `window.termiteTransport` to
connect without the mirror. Try it with
`cargo run --locked -p termite-tui --features browser --example browser -- --accessibility`.
See the [accessibility guide](accessibility.md).
