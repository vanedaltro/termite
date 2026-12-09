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
session. A client that stops responding expires after 15 seconds. Hosted
deployments can provide their own transport and access policy.

The version 1 JSON protocol accepts `connect`, `input`, `refresh`, and
`disconnect` messages on `POST /session`. Each successful connection,
input, or refresh reply includes an ordered sequence number, effective
input modes, the routed result, the current frame if it changed, and the resolved
`pointer` cursor name or null. A pointer change can arrive without a new frame.

An `input` message carries any interaction input of the
[workspace protocol](workspace-protocol.md), including, from ABI 1.141,
committed `text` and input-method `compose` steps, which a page or a
WebAssembly host can send for the focused field.

From ABI 1.NEXT a frame also carries `caret`, the screen cell of the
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
bold state. Continuations report zero width. Clamp the viewport to 240
columns and 120 rows. The server accepts at most 128 KiB per request.

Cells carrying text flags also include an `attributes` object with dim,
italic, overline, reverse, hidden, and strike booleans, `underline`
(`none`, `single`, or `double`), `underline_color` (a CSS color or null),
and `blink` (`none`, `slow`, or `rapid`). The reference client dims the
foreground by blending 35% of the background into it. It shows blinking
text continuously when reduced motion is requested.

Use `BrowserHost::bind` with a hosted in-memory session and call
`serve` on that session's owner thread. Its dispatch callback can apply
application actions before the next frame is sent. The reference host
advances the existing virtual clock between client updates. Chromium
conformance compares the resulting cells to an independent headless replay.

The protocol does not need the server. With the `web` feature,
`BrowserPage` answers the same packets in-process and reports the status
and message this host would refuse a packet with. A page can install its
own transport as `window.termiteTransport` before loading the painter;
the [WebAssembly guide](webassembly.md) uses this to run sessions inside
the page.
