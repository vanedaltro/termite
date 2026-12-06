# Terminal compatibility

Termite talks to real terminals through escape sequences, and terminals
differ. This page lists what is checked automatically in real terminal
software, and the manual checklist for the graphical terminals that CI
cannot run, with the results recorded so far.

## Automated checks

`just real-terminals` (and the `real-terminals` CI job on Ubuntu) runs four
examples inside real terminal software, not just a bare pseudo-terminal:

| Terminal | How it is driven | Checks |
| --- | --- | --- |
| tmux | A private tmux server; keys with `send-keys`, a bracketed paste with `paste-buffer -p`, SGR mouse clicks, `resize-window`, and the screen read back with `capture-pane`. tmux's own state is read too: the alternate screen and the mouse modes, while the example runs and after it exits. | Quick start, gallery, image fallback, system monitor |
| GNU Screen | A detached session; keys with `stuff`, the screen read with `hardcopy`. | Quick start, gallery |
| xterm.js 5.5 | The example runs in a PTY whose output feeds an xterm.js terminal in Chromium. Keys are typed with Playwright, a paste goes through `term.paste`, clicks are real Chromium clicks that xterm.js encodes as mouse reports, and the screen is read from xterm.js's buffer. | Quick start, gallery, image fallback, system monitor |

What each example proves:

- **Quick start** (`examples/quickstart.rs`): the first frame renders on the
  alternate screen, Tab moves focus, Enter activates a button, Ctrl+C exits
  with status 0 and the normal screen comes back.
- **Gallery** (`examples/gallery.rs`): mouse tracking and bracketed paste are
  requested, arrow keys and F4 switch pages, a pasted string reaches the
  focused field and Enter submits it, a mouse click on a tab switches to it, a
  resize narrower than the key footer redraws the footer clipped to the new
  width, and Escape exits with every mode released.
- **Image fallback** (`examples/image_viewer.rs`): inside tmux and xterm.js
  the viewer detects no graphics protocol and draws half-block, quadrant and
  braille cells. In xterm.js the output is also checked for the absence of
  any Kitty, iTerm2 or Sixel sequence.
- **System monitor** (`examples/system_monitor.rs`): the wide layout shows
  every panel, resizing to 72x32 hides the side panels, and `q` exits.

The bare pseudo-terminal checks in [`tests/verify_transport.py`](../tests/verify_transport.py)
cover far more behaviour (text effects, hyperlinks, viewports, suspension,
backends, image protocols on a recording PTY), and the Windows job drives a
real pseudoconsole with [`tests/verify_windows_console.py`](../tests/verify_windows_console.py).

## Manual release checklist

Graphical terminals need a person. Before each release, run these steps in
each terminal below, from a release build of the examples:

```sh
cargo build --release -p termite-tui --example quickstart --example gallery \
    --example image_viewer --example system_monitor
```

1. **Quick start.** `target/release/examples/quickstart`. Press Tab, then
   Enter twice: the count reads 2. Ctrl+C restores the prompt and the
   scrollback.
2. **Gallery.** `target/release/examples/gallery --hyperlinks`. Switch pages
   with F1 to F5 and with mouse clicks on the tabs; scroll the table with the
   wheel; paste text into the editable field (Editors page) and press Enter;
   Ctrl+click the repository link; resize the window; press Escape and check
   the prompt, cursor and mouse are back to normal.
3. **Images.** `target/release/examples/image_viewer`. The title names the
   detected protocol: `kitty` in Kitty, Ghostty and WezTerm, `iterm2` in
   iTerm2, `cells` elsewhere. The picture must be a real image where a
   protocol is detected, and half-block cells otherwise. Press `f` to cycle
   the fit and resize the window: the image must follow without leftovers.
   Repeat with `TERMITE_IMAGE_PROTOCOL=cells` to see the fallback.
4. **System monitor.** `target/release/examples/system_monitor`. Watch it for
   ten seconds (charts scroll, no flicker or tearing), narrow the window until
   the side panels hide, and quit with `q`.
5. **Keyboard.** In the gallery's editor, check Shift+arrows, Ctrl+Z and
   Ctrl+Y, Home and End, and a non-ASCII key (for example `é`).

Record a row per terminal and release below: the terminal version, the
operating system and the result of each step, with a short note for any
deviation.

### Results

| Terminal | Version and OS | Quick start | Gallery | Images | System monitor | Keyboard | Release | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Windows Terminal | — | Not yet run | Not yet run | Not yet run | Not yet run | Not yet run | — | Expected images: cells (no protocol detected). CI covers the console host through ConPTY. |
| Kitty | — | Not yet run | Not yet run | Not yet run | Not yet run | Not yet run | — | Expected images: Kitty graphics protocol. |
| iTerm2 | — | Not yet run | Not yet run | Not yet run | Not yet run | Not yet run | — | Expected images: iTerm2 inline images. |
| WezTerm | — | Not yet run | Not yet run | Not yet run | Not yet run | Not yet run | — | Expected images: Kitty graphics protocol. |
| Alacritty | — | Not yet run | Not yet run | Not yet run | Not yet run | Not yet run | — | Expected images: cells (Alacritty has no image protocol). |

### Automated results

| Terminal | Version and OS | Result | Commit |
| --- | --- | --- | --- |
| tmux | 3.8, macOS 26 arm64 (local) | Quick start, gallery, image fallback and system monitor passed | `feat/fuzzing-real-terminals` |
| GNU Screen | 4.00.03, macOS 26 arm64 (local) | Quick start and gallery passed | `feat/fuzzing-real-terminals` |
| xterm.js | 5.5.0 in Chromium (Playwright 1.58.2), macOS 26 arm64 (local) | Quick start, gallery, image fallback and system monitor passed | `feat/fuzzing-real-terminals` |
| tmux, GNU Screen, xterm.js | Ubuntu 24.04 packages, CI | Runs on every push in the `real-terminals` job | — |
