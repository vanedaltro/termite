# Accessibility

> **Status: in progress.** Most of this page describes work planned for
> 0.6.0 (roadmap Milestone 10). The accessible palettes, the contrast
> checker, the reduced-motion coverage, the semantic tree with its query
> operations and the browser ARIA mirror are on `main` (not yet released);
> the terminal screen-reader mode is still planned. The [current state](#current-state)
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
  the replies. In a terminal nothing reads the tree aloud yet: the
  screen-reader mode below is still planned.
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

Known gaps, which the planned work closes:

- A screen reader in a terminal reads the cell grid as it is drawn,
  including borders and chart glyphs. Announcements are queued for
  `accessibility_events` but nothing speaks them yet.
- The browser mirror has not been checked by hand with VoiceOver or NVDA
  yet; the manual audit below is still open.
- While a text field or editor is focused in the browser painter, keyboard
  focus sits on the hidden input-method textarea rather than on the screen,
  so `aria-activedescendant` on the screen is not what the reader follows
  there. Exposing the focused field through that textarea is part of the
  manual audit.
- The reduced-motion flag is not yet exposed by the Python and Go
  application layers.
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

The Python and Go application layers will get matching widget options
(`accessible_name=`, `ui.AccessibleName(...)`) and `announce` helpers; until
then they can send the scene field and the operations directly.

### Announcements

*Available on `main` (unreleased).* `announce` queues a polite or assertive message. Notifications are
announced with their severity, validation errors are announced assertively,
and nodes marked live announce their changes, at most once per 500 ms each.
Charts and clocks are not live by default, so they do not flood the reader.

### Terminal screen-reader mode

An opt-in mode, enabled through session options, the open option
`"accessibility": {"screen_reader": true}`, or `TERMITE_SCREEN_READER=1`
for apps that sample the environment. In this mode the session stops painting
the grid and writes plain lines instead:

```text
Screen: Settings
heading level 2: Appearance
combobox Theme, dark, collapsed
checkbox Reduce motion, not checked
button Save
Focus: combobox Theme, dark, collapsed, 1 of 3 controls
```

Screen readers that read terminals (Orca, NVDA and JAWS, VoiceOver, Speakup
and BRLTTY) all handle appended lines with the cursor at the end well, and
full-screen redraws badly. The mode writes no borders, block or braille
glyphs, colour or blink, and forces reduced motion. Review keys reread the
focused item, read the whole screen and replay recent announcements.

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
snapshots, as `crates/termite/tests/accessibility.rs` does for the gallery;
pilot helpers for Python and Go are planned.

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
