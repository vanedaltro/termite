# Accessibility

Termite describes every screen to assistive technology. A session derives a
semantic tree from its components, writes it as plain lines for terminal
screen readers, mirrors it as ARIA in the browser and WebAssembly painter,
and ships high-contrast and colourblind-safe palettes, contrast checks and a
reduced-motion switch that covers every animation.

> **Status:** delivered on `main` for Milestone 10 (C ABI 1.139 to 1.146),
> not yet in a release; 0.4.1 is the latest release. Every mode is opt-in,
> so an application that changes nothing draws exactly what it drew before.
> No screen reader has been run against Termite yet: the
> [manual audit](#manual-audit) below lists the checks and has no results.

| Feature | Default | Turn it on |
| --- | --- | --- |
| [Semantic tree](#the-semantic-tree) and [announcements](#announcements) | Derived only while something asks for it | Query `accessibility_tree`, `accessibility_text` or `accessibility_events` |
| [Terminal screen-reader mode](#terminal-screen-reader-mode) | Off | `screen_reader` session option, `run(screen_reader=True)`, `WithScreenReader()` |
| [Browser and WebAssembly ARIA mirror](#browser-and-webassembly) | On in the bundled page | Nothing; custom clients send `accessibility: true` on connect |
| [Reduced motion](#reduced-motion) | Off | `set_reduced_motion(true)`, the `reduced_motion` operation, `App.reduced_motion` |
| [Accessible palettes](#palettes-and-contrast-tools) | `dark` | `switch_theme` with `high-contrast-dark`, `high-contrast-light`, `colorblind-dark` or `colorblind-light` |
| [Host preferences](#host-preferences) | Ignored | `AccessibilityOptions::from_environment()`, `host_preferences=True`, `WithHostPreferences()` |

The design is the archived OpenSpec change
[`add-accessibility`](../openspec/changes/archive/2026-12-09-add-accessibility/proposal.md)
([design](../openspec/changes/archive/2026-12-09-add-accessibility/design.md),
[tasks](../openspec/changes/archive/2026-12-09-add-accessibility/tasks.md));
the [document protocol](dashboard-protocol.md#accessibility-tree) has the
exact replies.

## Terminal screen-reader mode

Screen readers that read terminals (Orca, NVDA and JAWS, VoiceOver, Speakup
and BRLTTY) handle appended lines with the cursor at the end well, and
full-screen redraws badly. In screen-reader mode the session stops painting
the cell grid and appends a plain transcript to the normal screen buffer
instead. It works with the fullscreen, fixed and inline viewports and in
headless sessions.

Turn it on in the language you use:

| Language | Screen-reader mode |
| --- | --- |
| Rust | `SessionOptions { accessibility: AccessibilityOptions::new().with_screen_reader(true), ..SessionOptions::default() }`, or `Session::set_screen_reader(true)` on an open session |
| Python (`termite_tui.app`) | `app.run(screen_reader=True)`; tests use `app.run_test(screen_reader=True)` or `app.headless(screen_reader=True)` |
| Go | `ui.Run(ctx, app, ui.WithScreenReader())`, or `tui.Open(tui.WithScreenReader())` |
| C, C++, Lua and the low-level Python `Session` | The open option `"accessibility": {"screen_reader": true}`, or the `screen_reader` operation with `enabled` |
| Environment | `TERMITE_SCREEN_READER=1`, or `screen-reader` in the comma-separated `TERMITE_ACCESSIBILITY` list, only when the application opts in to [host preferences](#host-preferences) |

Try it with `cargo run -p termite-tui --example screen_reader`,
`cargo run -p termite-tui --example gallery -- --screen-reader`, or the
`accessibility` example of any language with `TERMITE_SCREEN_READER=1`:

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

The transcript has:

- the screen outline when a screen opens, is pushed or popped, a mode
  switches or a modal opens (the first outline waits until the screen has
  content);
- one line per focus move;
- one line with only what changed when the focused item's value or state
  changes (`checked`, `Theme: light`);
- one line per announcement, with `Alert:` before assertive ones.

Typed text is not echoed, because the screen reader echoes keys itself. The
mode writes no alternate screen, cursor positioning, colour, blink, borders,
block or braille glyphs, leaves the cursor after the last line and keeps
[reduced motion](#reduced-motion) on while it is active.

### Review keys

Three review keys are listed in the help panel:

| Key | Reads |
| --- | --- |
| Ctrl+Alt+R | The focused item with its description |
| Ctrl+Alt+S | The whole screen outline |
| Ctrl+Alt+N | The last ten announcements |

Some desktops and terminals take Ctrl+Alt chords for themselves; rebind the
keys there. Move them with a keymap (identifiers
`screen-reader.reread-focus`, `screen-reader.read-screen` and
`screen-reader.replay-announcements`), or bind another chord in any scope to
`REVIEW_FOCUS_ACTION`, `REVIEW_SCREEN_ACTION` or
`REVIEW_ANNOUNCEMENTS_ACTION`.

### Where the lines go

Lines go to the terminal by default. In Rust,
`Session::set_announcement_sink` sends them to your own `AnnouncementSink`
instead, for example a speech server; Termite has no built-in speech-server
sink. Headless sessions read the lines with `take_screen_reader_lines` or the
`screen_reader_transcript` operation (Python and Go pilots:
`screen_reader_transcript`, Go `ScreenReaderTranscript`). The [document
protocol](dashboard-protocol.md#screen-reader-mode) has the details.

## Browser and WebAssembly

The browser transport's painter, which the website's WebAssembly demos also
use, mirrors the semantic tree as ARIA:

- `#screen` is `role="application"`, named after the screen title, so keys
  reach the application. Screen-reader users switch to browse mode
  themselves to read the page.
- The painted cells sit in an `aria-hidden` child, so readers never spell
  out borders or chart glyphs.
- A second child keeps one invisible element per semantic node, with its
  ARIA role, name, value and states, placed over the node's cells without
  pointer events, so the reader's focus outline lands on the painted widget.
  The page looks the same.
- The focused node is the screen's `aria-activedescendant`.
- Notifications, validation failures and `announce` messages reach polite
  and assertive live regions.
- A reader's press on a mirror element focuses, activates, increments,
  decrements, expands, collapses or selects the widget through the
  application's normal input routing.

The bundled page asks for the mirror on connect, so a Rust application
served with `BrowserHost` or `BrowserPage` needs no code. Try it with
`cargo run -p termite-tui --features browser --example browser -- --accessibility`.
A custom client sends `accessibility: true` in its connect packet and
receives the tree, announcements and `reduced_motion` in frame responses;
the [browser transport](browser-transport.md#accessibility) describes the
packets.

While a text field or editor is focused, keyboard focus sits on the
painter's hidden input-method textarea rather than on `#screen`, so
`aria-activedescendant` is not what the reader follows there. The manual
audit checks how readers handle this.

## The semantic tree

On request the session derives an accessibility tree from the arranged
frame of the active screen. Each node has a role, named as in WAI-ARIA 1.2,
a name, an optional description and value, and states such as focused,
selected, expanded, disabled and checked. It also carries its position in a
set, its level, its live-region setting, its relationships to other nodes
and its cell bounds. Layout containers without a name fold away, a modal
screen hides the screen beneath it, and large tables, trees and structured
lists expose only their arranged rows, each with its index and the total
count. Nothing is derived while nobody asks, so sessions that do not use
accessibility pay nothing.

| Rust | Python and Go pilots | Scene protocol |
| --- | --- | --- |
| `Session::accessibility_tree` | `accessibility_tree`, `accessible` (one widget) | `{"op":"accessibility_tree"}` |
| `Session::accessibility_text` | `accessibility_text` | `{"op":"accessibility_text"}` |
| `Session::poll_accessibility_event` | `accessibility_events` | `{"op":"accessibility_events"}` |

### Role mapping

Every built-in widget has a mapping:

| Component | Role | Name from | Value and states |
| --- | --- | --- | --- |
| `row`, `column`, `grid`, `dock`, `layers`, `scroll` | Folded away, or `group` / `region` when named | Border title | — |
| `label`, `rich_text`, `digits`, `big_text`, `placeholder` | `text` | The plain text (not block glyphs) | — |
| `markdown` | `document` | Border title | — |
| `header` | `banner` | Title (subtitle as description) | — |
| `footer`, `key_panel` | `toolbar` with `button` children | "Keys" | Each binding's key and description |
| `button` | `button` | Label | Disabled, pressed for toggles |
| `editor` | `textbox` (multiline for text areas) | Prompt, placeholder, border title | Value, read-only, required, invalid |
| Checkbox and switch choices | `checkbox`, `switch` | Label | Checked, disabled |
| Radio choice | `radiogroup` with `radio` children | Prompt | Checked, position |
| Select choice | `combobox` | Prompt | Expanded, selected label as value |
| Options, lists, multi-select | `listbox` with `option` children | Prompt | Selected, position |
| Structured list | `list` with `listitem` children (`listbox` when selectable) | Border title | Selected, position |
| `tree` | `tree` with `treeitem` children | Label | Expanded, selected, level, position |
| `table` | `grid` (`table` when not focusable) with `row`, `columnheader` and `gridcell` | Border title | Selected row, row and column index and count |
| `calendar` | `grid`, described as a calendar | Month and year | Selected date |
| `panes` in tab mode | `tablist` with `tab` children and a `tabpanel` | Pane labels | Selected tab |
| Collapsible pane | `button` controlling a `region` | Pane label | Expanded |
| `progress_bar`, `line_gauge` | `progressbar` | Label or border title | Value, minimum, maximum, percentage |
| Charts, plots, pie charts, `sparkline` | `figure`, described as a chart | Title or border title | Kind, series, axis ranges and latest value in words |
| `log` | `log`, live polite | Border title | The newest line |
| `drawing`, `canvas`, `buffer`, `image` | `img` (none without a name) | The override, else the border title | — |
| `separator`, `rule` | `separator` | — | Orientation |
| `loading_indicator` | `status` | "Loading" | Busy |
| Command palette | `dialog` | "Command palette" | Active option |
| Custom widgets | Their `accessibility` metadata | | |

Names come from an override, then the widget's label or prompt, the border
title, the tooltip and the help text. Notifications are announced rather
than placed in the tree.

## Overrides in each language

An icon-only button draws a glyph that means nothing to a screen reader, so
give it a name. Overrides change only the tree, never the rendering. An
unknown role, or a relationship to a widget that is not mounted, is an error.

```rust
use termite::accessibility::{Accessible, Role};

Node::drawing(7, map)
    .with_accessible(Accessible::new().role(Role::Img).name("Network map"));
```

```json
{"kind": "drawing", "key": 7, "accessible": {"role": "img", "name": "Network map"}}
```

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

The Python keywords are `accessible_name`, `accessible_description`, `role`,
`live` and `accessible_hidden`; `Widget.accessible` takes the whole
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
termite_document_button(&document, 2, "\xe2\x96\xb6", 1, &play);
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
`bindings/go/examples` names two icon buttons and announces each press.

## Announcements

`announce` (Rust `Session::announce`, Python `App.announce`, Go
`App.Announce`, C `termite_document_announce`) queues a polite or assertive
message. Notifications are announced with their severity, field validation
failures are announced assertively, and nodes marked live announce their
changes, at most once per 500 ms each; progress bars report every tenth.
Charts and clocks are not live by default, so they do not flood the reader.
The session keeps the last 50 announcements for the review key and for
`accessibility_events`.

## Reduced motion

One switch settles every runtime animation at once:

| Language | Reduced motion |
| --- | --- |
| Rust | `Session::set_reduced_motion(true)`; `Session::reduced_motion()` reads it |
| Scene protocol (C, C++, Lua) | `{"op":"reduced_motion","enabled":true}`; without `enabled` it returns the state; the open option `"accessibility": {"reduced_motion": true}` |
| Python | `app.reduced_motion = True`, or read the property |
| Go | `app.SetReducedMotion(true)`, `app.ReducedMotion()`, or `ui.WithReducedMotion()` when running |
| Environment | `reduced-motion` in `TERMITE_ACCESSIBILITY`, only with the [host preferences](#host-preferences) opt-in |

With it on:

- programmatic and stylesheet transitions, animated scrolling, table cursor
  reveals, log appends, footer key strips and tab tracks jump to their end
  state;
- loading indicators show a static label and the editor caret stops
  blinking;
- no terminal backend writes SGR slow or rapid blink (the frame keeps the
  attribute, so snapshots are unchanged);
- the browser painter stops its own blink, which it also does when the
  operating system's `prefers-reduced-motion` media query matches.

Applications read the flag and stop their own decorative animation, such as
an indeterminate highlight they advance themselves. The screen-reader mode
forces it on.

## Palettes and contrast tools

Four built-in palettes sit next to `dark` and `light`, with the same tokens,
so every stylesheet works unchanged:

| Palette | Target | Lowest text contrast |
| --- | --- | --- |
| `high-contrast-dark` | WCAG AAA, 7:1 | 9.46:1 |
| `high-contrast-light` | WCAG AAA, 7:1 | 7.47:1 |
| `colorblind-dark` | WCAG AA, 4.5:1, with `success`, `warning` and `error` kept apart under protanopia, deuteranopia and tritanopia | 5.57:1 |
| `colorblind-light` | Same as `colorblind-dark` | 5.05:1 |

Select one by name without registering it:

| Language | Select a palette |
| --- | --- |
| Rust | `session.switch_theme("high-contrast-light")` |
| Scene protocol (C, C++, Lua) | `{"op":"switch_theme","name":"high-contrast-light"}` |
| Python | `THEME = "high-contrast-light"` on the `App` class |
| Go | `Theme: "high-contrast-light"` on `ui.App`, or `tui.WithTheme("high-contrast-light")` |

The default `dark` palette meets AA for every text token on `background`,
`surface` and `panel`. The default `light` palette stays as it is so
existing output does not change, but its `accent` (4.44:1) and `muted`
(4.46:1) text on `panel` is just under AA, and `accent` on `panel` is the
focused button's label. Applications that need AA in a light appearance
select `high-contrast-light`.

The contrast tools use the WCAG 2.x relative-luminance formula and measure
the colours the terminal receives, after palette handling and colour depth.
Colours from the terminal's own palette are reported as unknown.

- `theme_contrast` (`Session::theme_contrast`) lists every text and fill
  pair of a palette with its ratio, for AA or AAA.
- `contrast_audit` (`Session::contrast_audit`) lists the text runs of the
  current frame below AA (or `"level":"aaa"`), so you can test your own
  stylesheets.
- The live inspector's Contrast panel shows the audit and marks each finding
  in the terminal ([guide](devtools.md#the-browser-inspector)).
- `termite::contrast::ratio` computes a single ratio in Rust.

The [document protocol](dashboard-protocol.md#contrast-checks) describes
the replies.

### Without colour

`ColorPolicy` honours `NO_COLOR` when you ask it to sample the environment,
and monochrome depth turns on the `:nocolor` selector so stylesheets can add
non-colour cues. Under the no-colour preference, focus, selection and
checked state stay visible in every built-in widget; a focused tab strip and
a focused calendar mark their active tab or date with reverse video. A
collapsed select shows no built-in focus cue in any mode; style
`select:focus` (or `#id:focus`) to add one.

## Host preferences

Following the user's system preferences is the application's decision, and
nothing is followed by default in any language:

- Terminal sessions read `TERMITE_SCREEN_READER=1` and
  `TERMITE_ACCESSIBILITY` (a comma-separated list of `screen-reader` and
  `reduced-motion`) only when the application opts in with
  `AccessibilityOptions::from_environment()` (Rust),
  `"accessibility": {"environment": true}` (scene protocol),
  `run(host_preferences=True)` (Python) or `WithHostPreferences()` (Go).
- The browser page reports its `prefers-reduced-motion`, `prefers-contrast`
  and `forced-colors` media queries. `Session::host_preferences()` returns
  them; the session does not change its own reduced-motion flag or palette.

## Testing

- Rust tests compare `accessibility_tree` and `accessibility_text` with
  stored snapshots, as `crates/termite/tests/accessibility.rs` does for the
  gallery.
- Python and Go pilots have `accessibility_tree`, `accessibility_text`,
  `accessibility_events`, `accessible` and `screen_reader_transcript`, and
  `assert_accessibility_snapshot` (Go: `AssertAccessibilitySnapshot`)
  stores the text as `NAME.a11y.txt` and the tree without bounds as
  `NAME.a11y.json` ([testing guide](testing.md#accessibility-snapshots)).
- The live inspector's Accessibility tab shows the tree and the
  screen-reader text.
- In the repository, `crates/termite/tests/screen_reader.rs` checks the
  transcript of a headless session, `tests/verify_screen_reader.py`
  (`just screen-reader`) checks the terminal bytes of the mode in a
  pseudo-terminal in each viewport, and `tests/verify_browser.cjs` checks
  the mirror through Chromium's computed accessibility tree.

## Manual audit

Automated checks cover the tree, the transcript bytes and Chromium's
accessibility tree, but not what a person hears. Each release that changes
accessibility records a run of this checklist here, with the date, the
reader, browser and operating-system versions, and the results.

**Audit of 2026-12-09, for Milestone 10 (Termite `main` at 0.5.0,
unreleased, C ABI 1.147): pending.** No screen reader has been run yet:
VoiceOver could not be driven on the development machine without a person,
and Orca and NVDA need Linux and Windows desktops. No walkthrough has been
recorded yet; a link goes here when one exists.

### Checklist

Terminal screen-reader mode (OpenSpec task B.6): run the gallery with
`cargo run -p termite-tui --example gallery -- --screen-reader` in each
terminal of the results table.

Browser mirror (OpenSpec task C.6): open the web demos and the gallery over
the browser transport
(`cargo run -p termite-tui --features browser --example browser -- --accessibility`)
in each browser of the results table.

For each run:

1. Open the app and hear the screen title and outline.
2. Move through every control with Tab and Shift+Tab. Each control's role,
   name, value and state is read once.
3. Operate a button, a checkbox, a switch, a select, a radio group, a tab
   list, a tree, a table and a text input, and hear each change. In the
   browser, note what the reader says while a text field is focused (focus
   is on the hidden input-method textarea).
4. Trigger an information, a warning and an error notification and a
   validation error, and hear each one.
5. Use the review keys Ctrl+Alt+R, Ctrl+Alt+S and Ctrl+Alt+N (terminal) or
   browse mode (web) to read the whole screen.
6. Switch to each high-contrast and colourblind palette and check that the
   text stays readable and that no state is shown by colour alone.
7. Turn on reduced motion and check that nothing moves or blinks.

### Results (pending)

| Reader and version | Host and version | Target | Date | Result |
| --- | --- | --- | --- | --- |
| VoiceOver (macOS) | Safari | Web demos and gallery, browser transport | | Pending |
| VoiceOver (macOS) | Chrome | Web demos and gallery, browser transport | | Pending |
| NVDA (Windows) | Firefox | Web demos and gallery, browser transport | | Pending |
| NVDA (Windows) | Chrome | Web demos and gallery, browser transport | | Pending |
| Orca (Linux) | GNOME Terminal | Gallery, screen-reader mode | | Pending |
| NVDA (Windows) | Windows Terminal | Gallery, screen-reader mode | | Pending |
| VoiceOver (macOS) | Terminal.app | Gallery, screen-reader mode | | Pending |

## Known limitations

- Without the screen-reader mode, a terminal screen reader reads the cell
  grid as it is drawn, including borders and chart glyphs.
- Logs expose their newest line as the value rather than their visible
  rows, and Markdown viewers map to `document` without heading children.
- Termite has no built-in speech-server sink; use an `AnnouncementSink`.
- The manual audit above has not been run.
