# Accessibility

> **Status: in progress.** Most of this page describes work planned for
> 0.6.0 (roadmap Milestone 10). The accessible palettes, the contrast
> checker, the reduced-motion coverage, the semantic tree with its query
> operations, the browser ARIA mirror, the terminal screen-reader mode and
> the Python, Go, C, C++ and Lua accessibility APIs are on `main` (not yet
> released). The [current state](#current-state)
> section lists what works today. The full design is the active OpenSpec change
> [`add-accessibility`](../openspec/changes/add-accessibility/proposal.md)
> ([design](../openspec/changes/add-accessibility/design.md),
> [tasks](../openspec/changes/add-accessibility/tasks.md)).

## Current state

What you can rely on in 0.4.1 and on `main`:

- **Semantic tree (on `main`, unreleased).** `Session::accessibility_tree`
  and the `accessibility_tree` scene operation return the active screen's
  WAI-ARIA roles, names, values and states;
  `accessibility_text` returns the linear screen-reader rendering, and
  `accessibility_events` the focus, name, value and state changes and the
  announcements (notifications, validation failures, live nodes and
  `announce`). `Node::with_accessible` and the scene `accessible` field
  override the mapping. Nothing is derived until something asks. The
  [document protocol](dashboard-protocol.md#accessibility-tree) describes
  the replies. The [terminal screen-reader mode](#terminal-screen-reader-mode)
  writes it as plain lines.
- **Browser and WebAssembly ARIA mirror (on `main`, unreleased).** The
  browser transport's painter, which the website's WebAssembly demos also
  use, hides the painted cells from assistive technology and mirrors the
  semantic tree as ARIA elements over the cells: `#screen` is
  `role="application"` named after the screen title, the focused node is
  its `aria-activedescendant`, notifications, validation failures and
  `announce` messages reach polite and assertive live regions, and a
  reader's press on a mirror element focuses, activates or selects the
  widget through the application's normal input routing. The page looks
  the same. Try it with
  `cargo run -p termite-tui --features browser --example browser -- --accessibility`;
  the [browser transport](browser-transport.md#accessibility) describes
  the protocol. Chromium's accessibility tree is checked automatically; no
  screen reader has been tried on it yet.
- **Reduced motion.** `Session::set_reduced_motion(true)`, or the
  `reduced_motion` scene operation, makes transitions, stylesheet
  transitions, animated scrolling, table and log motion, footer and tab
  motion jump to their end state. Loading indicators show a static label and
  the editor caret stops blinking. The [document
  protocol](dashboard-protocol.md) describes each case.
- **No colour.** `ColorPolicy` honours `NO_COLOR` when you ask it to sample
  the environment, and monochrome depth turns on the `:nocolor` selector so
  stylesheets can add non-colour cues.
- **Themes.** The built-in `dark` and `light` palettes and any palette you
  register. Semantic paint roles pick a contrasting foreground automatically.
- **Browser blink.** The browser painter stops blinking text when the
  operating system asks for reduced motion and, on `main`, when the
  session's reduced-motion flag is on. The page reports its
  `prefers-reduced-motion`, `prefers-contrast` and `forced-colors` media
  queries; `Session::host_preferences()` returns them, and the application
  decides whether to follow them.

New on `main` (ABI 1.139, not yet released):

- **Accessible palettes.** `switch_theme` selects `high-contrast-dark`,
  `high-contrast-light`, `colorblind-dark` or `colorblind-light` without
  registering them (see [themes and contrast](#themes-and-contrast)). In
  Rust, `session.switch_theme("high-contrast-light")`; in any language,
  `{"op":"switch_theme","name":"high-contrast-light"}`. The default `dark`
  and `light` palettes are unchanged, so an application that needs WCAG AA
  in a light appearance selects `high-contrast-light`.
- **Contrast checks.** `{"op":"theme_contrast","theme":"light"}` lists
  every text and fill pair of a palette with its WCAG ratio, and
  `{"op":"contrast_audit"}` lists the text runs of the current frame below
  AA (or `"level":"aaa"`). Both measure the colours the terminal receives
  after palette handling and colour depth, and report colours from the
  terminal's own palette as unknown. In Rust they are
  `Session::theme_contrast` and `Session::contrast_audit`, and
  `termite::contrast::ratio` computes a single ratio. The live inspector's
  Contrast panel shows the audit and marks each finding in the terminal
  ([guide](devtools.md#the-browser-inspector)).
- **Blink and the reduced-motion flag.** With reduced motion on, no
  terminal backend writes SGR slow or rapid blink; the text stays and the
  frame keeps the attribute for snapshots. Applications read the flag with
  `Session::reduced_motion()` or `{"op":"reduced_motion"}` (without
  `enabled`) and stop their own decorative animation, such as an
  indeterminate progress highlight they advance.
- **No colour keeps states visible.** Under the no-colour preference, focus,
  selection and checked state stay visible in every built-in widget; a
  focused tab strip and a focused calendar now mark their active tab or date
  with reverse video. A collapsed select shows no built-in focus cue in any
  mode; style `select:focus` (or `#id:focus`) to add one.

New on `main` (no ABI change, not yet released):

- **Accessibility in every language.** The Python and Go application
  layers name widgets for screen readers, announce messages, read and set
  reduced motion, run in the screen-reader mode and assert accessibility
  snapshots in tests; C, C++ and Lua have request helpers. Host preferences
  stay opt-in in every layer
  ([overrides in each language](#overrides-in-each-language)).

New on `main` (ABI 1.146, not yet released):

- **Terminal screen-reader mode.** Opt in with
  `SessionOptions { accessibility: AccessibilityOptions::new().with_screen_reader(true), .. }`,
  the open option `"accessibility": {"screen_reader": true}`, or
  `AccessibilityOptions::from_environment()` and `TERMITE_SCREEN_READER=1`.
  The session then writes a plain transcript instead of painting cells
  ([details below](#terminal-screen-reader-mode)).

Known gaps, which the planned work closes:

- Without the screen-reader mode, a screen reader in a terminal reads the
  cell grid as it is drawn, including borders and chart glyphs. The mode
  has not yet been checked by hand with Orca, NVDA or VoiceOver (see the
  [checklist](#manual-audit-checklist)).
- The browser mirror has not been checked by hand with VoiceOver or NVDA
  yet; the manual audit below is still open.
- While a text field or editor is focused in the browser painter, keyboard
  focus sits on the hidden input-method textarea rather than on the screen,
  so `aria-activedescendant` on the screen is not what the reader follows
  there. Exposing the focused field through that textarea is part of the
  manual audit.
- In the built-in `light` palette, `accent` and `muted` text on the `panel`
  colour is about 4.4:1, just under the WCAG AA ratio of 4.5:1. This
  includes the focused button's label. The palette stays as it is so
  existing output does not change; use `high-contrast-light` instead. The
  `dark` palette meets AA for every text token on `background`, `surface`
  and `panel`.

## The planned model

### A semantic tree

*Available on `main` (unreleased).* On request the session derives an accessibility tree from the
component tree. Each node has a role (named as in WAI-ARIA 1.2: `button`,
`checkbox`, `combobox`, `tab`, `treeitem`, `grid` and so on), a name, an
optional description and value, and states such as focused, selected,
expanded, disabled and checked. It also carries its position in a set, its
level, its live-region setting and its relations to other nodes. Layout
containers without a name fold away. Large tables, trees and structured lists
expose only their visible rows, each with its index and the total count.

Every widget gets a built-in mapping. A checkbox choice becomes a
`checkbox`, panes in tab mode become a `tablist`, a chart becomes a `figure`
described in words, and a progress bar becomes a `progressbar` with its
value. Names come from the label or prompt, then the border title, the
tooltip and the help text. You can override any of it:

```rust
use termite::accessibility::{Accessible, Role};

Node::drawing(7, map)
    .with_accessible(Accessible::new().role(Role::Img).name("Network map"));
```

```json
{"kind": "drawing", "key": 7, "accessible": {"role": "img", "name": "Network map"}}
```

### Overrides in each language

*Available on `main` (unreleased).* An icon-only button draws a glyph that
means nothing to a screen reader, so give it a name. Nothing else about the
widget or its rendering changes.

```python
from termite_tui.widgets import Button, Static

Button("▶", id="play", accessible_name="Play",
       accessible_description="Starts the current track")
Static("Ready", id="status", live="polite")        # announce its changes
Static("────", accessible_hidden=True)             # decorative
app.query_one("#play").accessible_name = "Pause"   # properties update the tree
app.announce("Saved")                              # or assertive=True
app.reduced_motion = True
```

The keywords are `accessible_name`, `accessible_description`, `role`, `live`
and `accessible_hidden`; `Widget.accessible` takes the whole
`termite_tui.app.Accessible` override, including `value_text`,
`role_description` and the `labelled_by`, `described_by` and `controls`
relationships to other widgets. mypy --strict checks the keywords, and an
unknown role or live value raises `ValueError`.

```go
ui.NewButton("▶", ui.ID("play"), ui.AccessibleName("Play"),
	ui.AccessibleDescription("Starts the current track"))
ui.NewStatic("Ready", ui.Live(tui.Polite))
ui.NewRule(ui.AccessibleHidden())
ui.MustQueryOne[*ui.Button](app, "#play").SetAccessibleName("Pause")
app.Announce("Saved")                     // ui.Assertive() interrupts
app.SetReducedMotion(true)
```

Go also has `ui.Role`, `ui.Accessible(tui.Accessibility{...})` and the
matching setters, and the declarative `tui` layer takes
`tui.Button("▶").AccessibleName("Play")` or `.Accessible(...)`, with
relationships by id.

C, C++ and Lua write the scene field and the requests with the authoring
helpers:

```c
const TermiteAccessible play = {.name = "Play"};
termite_document_button(&document, 2, "â¶", 1, &play);
termite_document_announce(&document, "Saved", 0);
```

```cpp
const auto play = termite::authoring::Accessible().with_name("Play");
session.runtime(submit(button(2, "▶", 1, &play)));
session.runtime(announce("Saved"));
```

```lua
authoring.button(2, "▶", 1, {name = "Play"})
session:runtime(authoring.announce("Saved"))
```

They also write `accessibility_tree`, `accessibility_text`,
`accessibility_events`, `reduced_motion`, `screen_reader` and
`screen_reader_transcript` requests. The `accessibility` example in
`examples/c`, `examples/cpp`, `examples/lua`, `examples/python` and
`bindings/go/examples` names two icon buttons and announces each press;
run it with `TERMITE_SCREEN_READER=1` to get the transcript.

### Announcements

*Available on `main` (unreleased).* `announce` queues a polite or assertive message. Notifications are
announced with their severity, validation errors are announced assertively,
and nodes marked live announce their changes, at most once per 500 ms each.
Charts and clocks are not live by default, so they do not flood the reader.

### Terminal screen-reader mode

*Available on `main` (unreleased).* An opt-in mode for live terminal
sessions with the fullscreen, fixed or inline viewport, and for headless
sessions. Turn it on in one of these ways:

- Rust: `SessionOptions { accessibility: AccessibilityOptions::new().with_screen_reader(true), ..SessionOptions::default() }`.
- Any language: the open option `"accessibility": {"screen_reader": true}`.
- Python: `app.run(screen_reader=True)`; tests use
  `app.run_test(screen_reader=True)` or `app.headless(screen_reader=True)`.
- Go: `ui.Run(ctx, app, ui.WithScreenReader())` or
  `tui.Open(tui.WithScreenReader())`.
- The environment: `TERMITE_SCREEN_READER=1`, or `screen-reader` in the
  comma-separated `TERMITE_ACCESSIBILITY` list (which also reads
  `reduced-motion`), only when the application opts in with
  `AccessibilityOptions::from_environment()`,
  `"accessibility": {"environment": true}`, Python's
  `run(host_preferences=True)` or Go's `WithHostPreferences()`. Nothing
  reads these variables otherwise.

In this mode the session stops painting the grid and appends plain lines to
the normal screen buffer, leaving the cursor after the last one. Try it with
`cargo run -p termite-tui --example screen_reader` or
`cargo run -p termite-tui --example gallery -- --screen-reader`:

```text
Screen: Settings
checkbox Reduce motion, not checked
combobox Theme, dark, collapsed
button Save
Focus: checkbox Reduce motion, not checked, 1 of 3 controls
combobox Theme, dark, collapsed, 2 of 3 controls
button Save, 3 of 3 controls
Information: Settings. Saved
Alert: Error: Disk full
```

Screen readers that read terminals (Orca, NVDA and JAWS, VoiceOver, Speakup
and BRLTTY) all handle appended lines with the cursor at the end well, and
full-screen redraws badly. The transcript has the screen outline when a
screen opens, is pushed or popped, a mode switches or a modal opens; one
line per focus move; one line with only what changed when the focused
item's value or state changes (`checked`, `Theme: light`); and one line per
announcement, with `Alert:` before assertive ones. Typed text is not
echoed, because the reader echoes keys itself. The mode writes no alternate
screen, cursor positioning, colour, blink, borders, block or braille glyphs,
and keeps reduced motion on while it is active.

Three review keys are listed in the help panel:

| Key | Reads |
| --- | --- |
| Ctrl+Alt+R | The focused item with its description |
| Ctrl+Alt+S | The whole screen outline |
| Ctrl+Alt+N | The last ten announcements |

Move them with a keymap (identifiers `screen-reader.reread-focus`,
`screen-reader.read-screen` and `screen-reader.replay-announcements`), or
bind another chord in any scope to `REVIEW_FOCUS_ACTION`,
`REVIEW_SCREEN_ACTION` or `REVIEW_ANNOUNCEMENTS_ACTION`. Some desktops and
terminals take Ctrl+Alt chords for themselves; rebind the keys there.

Lines go to the terminal by default. `Session::set_announcement_sink`
sends them to your own `AnnouncementSink` instead, for example a speech
server; there is no built-in speech-server sink. Headless sessions read
the same lines with `take_screen_reader_lines` or the
`screen_reader_transcript` operation. The [document
protocol](dashboard-protocol.md#screen-reader-mode) has the details.

### Browser and WebAssembly

*Delivered on `main`; see [current state](#current-state).* The painter
hides the painted cells from assistive technology and keeps a hidden DOM
mirror of the semantic tree, with ARIA roles, names and states,
positioned over the painted widgets so the reader's focus outline lands in
the right place. The focused node is exposed with `aria-activedescendant`,
and announcements go to polite and assertive live regions. Assistive
technology can focus or activate a node directly. The website's WebAssembly
demos use the same painter, so they get the same mirror.

### Themes and contrast

Four new built-in palettes:

| Palette | Target | Lowest text contrast |
| --- | --- | --- |
| `high-contrast-dark` | WCAG AAA, 7:1 | 9.46:1 |
| `high-contrast-light` | WCAG AAA, 7:1 | 7.47:1 |
| `colorblind-dark` | WCAG AA, 4.5:1, with severity colours kept apart for protanopia, deuteranopia and tritanopia | 5.57:1 |
| `colorblind-light` | Same as `colorblind-dark` | 5.05:1 |

A contrast checker uses the WCAG 2.x relative-luminance formula. It checks a
palette (`theme_contrast`) and audits a rendered frame for low-contrast text
(`contrast_audit`), so you can test your own stylesheets. CI checks every
built-in palette. These are delivered on `main`; the [document
protocol](dashboard-protocol.md#contrast-checks) describes the replies.

### Tools and tests

The `accessibility_tree` and `accessibility_text` operations return the tree
and the screen-reader text as JSON (on `main`), and the live inspector's
Accessibility tab shows both. Rust tests can compare them with stored
snapshots, as `crates/termite/tests/accessibility.rs` does for the gallery.
Python and Go pilots have `accessibility_tree`, `accessibility_text`,
`accessibility_events`, `accessible` (one widget's node) and
`screen_reader_transcript`, and `assert_accessibility_snapshot` (Go:
`AssertAccessibilitySnapshot`) stores the text as `NAME.a11y.txt` and the
tree without bounds as `NAME.a11y.json`
([testing guide](testing.md#accessibility-snapshots)). `crates/termite/tests/screen_reader.rs`
checks the transcript of a headless session, and
`tests/verify_screen_reader.py` (`just screen-reader`) checks the terminal
bytes of the mode in a pseudo-terminal in each viewport.

## Manual audit checklist

Each release that changes accessibility records a run of this checklist
here, with the date, versions and results.

| Reader and host | Target |
| --- | --- |
| VoiceOver with Safari and Chrome (macOS) | Web demos and the gallery over the browser transport |
| NVDA with Firefox and Chrome (Windows) | Web demos and the gallery over the browser transport |
| Orca with GNOME Terminal (Linux) | The gallery in screen-reader mode |
| NVDA with Windows Terminal | The gallery in screen-reader mode |
| VoiceOver with Terminal.app | The gallery in screen-reader mode |

For each one:

1. Open the app and hear the screen title and outline.
2. Move through every control with Tab and Shift+Tab. Each control's role,
   name, value and state is read once.
3. Operate a button, a checkbox, a switch, a select, a radio group, a tab
   list, a tree, a table and a text input, and hear each change.
4. Trigger an information, a warning and an error notification and a
   validation error, and hear each one.
5. Use the review keys (terminal) or browse mode (web) to read the whole
   screen.
6. Switch to each high-contrast and colourblind palette and check that the
   text stays readable and that no state is shown by colour alone.
7. Turn on reduced motion and check that nothing moves or blinks.

No run has been recorded yet.
