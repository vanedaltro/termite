# Design: accessibility

This document records what exists today, the model this change adds, how
each transport exposes it, and how it is verified. Paths are relative to the
repository root; line numbers are from `main` at 0.5.0 (unreleased) and are
only a guide.

## 1. Audit of what exists

### 1.1 Reduced motion

`Session::set_reduced_motion` (`crates/termite/src/motion.rs:312`) sets
`Timeline::reduced_motion` (`motion.rs:205`) and re-advances every running
motion. The scene protocol exposes it as the `reduced_motion` operation
(`crates/termite/src/document.rs:4798`, `docs/dashboard-protocol.md:1394`).
There is no getter, no environment switch, and neither application layer
exposes it (no match for `reduced_motion` under `bindings/`).

Every animation in the runtime, and whether reduced motion covers it:

| # | Animation | Where | Under reduced motion | Status |
| --- | --- | --- | --- | --- |
| 1 | Programmatic transitions (`start_transition`) | `motion.rs:211` `Timeline::settle` | Jump to the target and emit `completed` | Covered |
| 2 | Stylesheet `transition` declarations | `stylesheet/transition.rs:388` `sync(.., reduced)` | No motion is started | Covered |
| 3 | Animated scrolling (`scroll_to`/`scroll_by` with a duration) | `scroll.rs:675`, `scroll.rs:732`, `scroll.rs:803` | Immediate move | Covered |
| 4 | Table cursor movement with `animate` | `widget.rs:1407`, `Table::advance_motion` | Immediate move | Covered |
| 5 | Log append that scrolls to the end | `widget.rs:904`, `LogView::advance_motion` | Immediate reveal | Covered |
| 6 | Footer key-strip scrolling | `chrome.rs:277` `FooterMotion`, `widget.rs:933` | Immediate | Covered |
| 7 | Pane tab-track motion | `panes.rs:607` `retarget_track` | Immediate | Covered |
| 8 | Loading indicator dots | `loading.rs:36` `indicator_text` | Static label, no scheduling | Covered |
| 9 | Editor caret blink | `editor.rs:1151` `caret_blinks` | Steady caret | Covered |
| 10 | `animated` component (keyed transition of a child) | `view.rs:68` `Kind::Animated` | Uses the timeline, so item 1 applies | Covered |
| 11 | SGR slow and rapid blink in terminal output | `backend_output.rs:152` | Still written | **Gap** |
| 12 | Blink in the browser painter | `browser/style.css:10` | Follows only the operating-system `prefers-reduced-motion`, not the session flag | **Gap** |
| 13 | Indeterminate progress highlight | `progress_bar.rs:199` caller-supplied `phase` | Apps animate it and cannot read the flag | **Gap** |
| 14 | App-driven timers that animate (clocks, live charts, sparklines, big digits) | `scheduler.rs`, `chart_live.rs` | Data updates, not motion; apps cannot read the flag to slow decorative tickers | **Gap (no getter)** |
| 15 | Toast notifications | `notification.rs` | Appear and expire without motion | Not animated |

Notifications expire on a timeout (`Notification::with_timeout`), which also
matters for WCAG 2.2.1 "Timing adjustable"; see section 4.4.

### 1.2 Colour policy, themes and contrast

- `ColorPolicy` (`crates/termite/src/color_policy.rs`) controls palette
  handling and the `NO_COLOR` preference, including sampling the
  environment (`NoColorPreference::Environment`). `ColorDepth`
  (`stylesheet.rs:25`) has `TrueColor`, `Indexed` and `Monochrome`;
  monochrome and no-colour activate the `:nocolor` selector.
- `ThemePalette::built_in` (`crates/termite/src/theme.rs:49`) defines the
  `dark` and `light` palettes with twelve base tokens (`background`,
  `surface`, `panel`, `boost`, `foreground`, `primary`, `secondary`,
  `accent`, `success`, `warning`, `error`, `muted`), plus generated shade and
  muted tokens. Custom palettes are registered with `register_theme`, but
  the names `dark` and `light` are reserved (`theme.rs:414`).
- Semantic paint roles already choose an automatic contrasting foreground
  (`openspec/specs/styling-and-motion/spec.md`, "Semantic paint roles use the
  current background"), but nothing measures a contrast ratio.

WCAG 2.x contrast ratios of the current built-in palettes, computed with the
formula in section 5.1 (text token on fill token):

| Palette | Lowest text ratio on `background`/`surface` | Lowest on `panel` | Result |
| --- | --- | --- | --- |
| `dark` | 6.11 (`secondary` on `surface`) | 5.11 (`secondary`) | AA everywhere, AAA only on `background` |
| `light` | 4.96 (`accent` on `background`) | **4.44** (`accent`), **4.46** (`muted`) | Fails AA on `panel` |

The light theme's focused button paints `accent` on `panel`
(`theme.rs:87`), so focused button text in the light theme is 4.44:1, just
under AA. Fixing it changes default output, so it is an open question for
the maintainer rather than part of this change (see `tasks.md`, open
questions).

### 1.3 Component kinds and widget state

`ComponentKind` (`crates/termite/src/component.rs:7`) lists 37 kinds; the
internal `Kind` enum (`view.rs:43`) adds line gauges, progress bars,
sparklines, chart presentations, cell plots, pie charts, chrome and
structured lists, and `Widget` (`widget.rs:260`) covers editors, choices,
trees, tables, calendars, charts, interactive charts, Markdown viewers and
logs. `ChoiceKind` (`choice.rs:19`) is `checkbox`, `switch`, `radio`,
`select`, `options`, `multi_select` and `list`; `PaneMode` (`panes.rs:19`)
is `tabs`, `switcher` and `collapsible`.

Nodes already carry text an accessible name can come from: `help`,
`tooltip`, `border_title`, `border_subtitle` (`view.rs:20`), button and pane
labels, choice prompts and labels, and table column headers. `widget_state`
(`document.rs:4115`) reports per-widget state such as a choice's selection,
a tree's cursor and expanded keys, a table's cursor and a split's position;
the semantic tree reuses those readers instead of re-deriving state.

### 1.4 Focus model

`Session::focus` (`routing.rs:422`) and `focused_key` (`lib.rs:1199`) track
one focused key per view. Eligibility (`routing.rs:902`) covers widgets,
structured lists, scroll containers, buttons, text targets, pane headers and
opt-in focusable containers (`container_focus.rs`, the scene `focusable`
field). `Node::disabled` (`view.rs:568`) removes a node from the focus order
and matches `:disabled`. Modal screens and overlays cover lower layers
(`routing.rs` `covered`). Focus changes are already observed for the
inspector (`devtools.rs:715`), which is the hook the semantic diff uses.

### 1.5 Notifications

`Notification` (`crates/termite/src/notification.rs:36`) has a body, an
optional title, a severity (`information`, `warning`, `error`), a timeout and
an owner. Toasts are painted in a stack and expire on the session clock;
`notifications()` lists the live ones. Nothing keeps a history after expiry.

### 1.6 Live inspector tree

`Session::devtools_tree` (`devtools.rs:480`) returns a flat, depth-first
list of `DevtoolsNode { key, generation, kind, id, classes, parent, depth,
bounds }` (`devtools.rs:142`). The browser inspector is limited to an
allow-list of operations (`document.rs:4105` `INSPECTOR_OPERATIONS`). The
accessibility query reuses this flat shape so the inspector and tests can
show both trees side by side.

### 1.7 Browser transport DOM

`crates/termite/src/browser/index.html` has one `#screen` element with
`tabindex="0" role="region" aria-label="Terminal screen"` and a
`#status` paragraph with `role="status"` used only for disconnection
messages. `app.js` `render` (`browser/app.js:42`) replaces the screen's
children on every frame with one absolutely positioned `<span>` per cell
(plus image layers and a caret marked `aria-hidden`). A screen reader
therefore reads every cell in DOM order, including border glyphs, and the
DOM is replaced on every frame, which resets the virtual cursor. Keyboard
input is captured on `#screen`. The WebAssembly demos (`site/demo/`,
`docs/webassembly.md`) use the same painter with a page-provided transport,
so both get the same fix.

## 2. The semantic tree

### 2.1 Model

```rust
pub struct AccessibleNode {
    pub key: Key,                 // the component key; synthetic children use (key, index)
    pub role: Role,
    pub name: Option<String>,
    pub description: Option<String>,
    pub value: Option<AccessibleValue>,
    pub states: AccessibleStates,
    pub level: Option<u8>,        // heading or tree level
    pub position: Option<(u32, u32)>, // position in set, set size
    pub orientation: Option<Orientation>,
    pub live: Live,               // off, polite, assertive
    pub relations: Relations,     // labelled_by, described_by, controls, active_descendant
    pub bounds: Option<Rect>,     // arranged cell bounds while displayed
    pub children: Vec<NodeRef>,
}

pub struct AccessibleValue { pub text: Option<String>, pub now: Option<f64>, pub min: Option<f64>, pub max: Option<f64> }

pub struct AccessibleStates {
    pub focused: bool, pub focusable: bool, pub disabled: bool,
    pub selected: Option<bool>, pub expanded: Option<bool>,
    pub checked: Option<Checked>,   // true, false, mixed
    pub pressed: Option<bool>, pub read_only: bool, pub required: bool,
    pub invalid: bool, pub busy: bool, pub modal: bool, pub multiline: bool,
    pub multiselectable: bool,
}
```

`Role` is a closed enum whose names follow WAI-ARIA 1.2 so the browser
mapping is one to one: `application`, `dialog`, `alertdialog`, `region`,
`group`, `banner` (header), `contentinfo` (footer), `heading`, `text`,
`paragraph`, `button`, `checkbox`, `switch`, `radio`, `radiogroup`,
`combobox`, `listbox`, `option`, `list`, `listitem`, `tree`, `treeitem`,
`table`, `grid`, `row`, `columnheader`, `rowheader`, `cell`, `gridcell`,
`tablist`, `tab`, `tabpanel`, `textbox`, `searchbox`, `document`, `log`,
`status`, `alert`, `timer`, `progressbar`, `meter`, `img`, `figure`,
`separator`, `scrollbar`, `toolbar`, `menu`, `menuitem`, `tooltip`,
`none`. A `role_description` string refines a role for things ARIA lacks
(`"chart"`, `"calendar"`, `"split"`).

### 2.2 Derivation

The tree is derived on demand from the arranged frame and the node tree, in
one pass that mirrors `devtools_tree`:

1. Walk the active screen's node tree in paint order. Nodes that are not
   displayed (zero bounds, hidden pane, collapsed section, unmounted deferred
   content) are left out. Nodes covered by a modal screen are left out and the
   modal's root gets `states.modal` and role `dialog`.
2. Apply the built-in mapping (section 2.3) to get role, name, value and
   states, reading existing widget state through the same functions that
   answer `widget_state`.
3. Apply the node's `Accessible` overrides (section 2.4) on top.
4. Fold presentational nodes: a `row`, `column`, `grid`, `dock`, `layers` or
   `scroll` node without a name or override becomes `none` and its children
   are attached to its parent. A focusable container or a scroll container
   with a border title stays a `group` or `region`.
5. Compute `position` for children of lists, list boxes, radio groups, tab
   lists, trees and table rows, and `level` for tree items and Markdown
   headings.

Large widgets do not expand every item. Tables, trees, logs and lists expose
the rows that are arranged on screen plus `position` and the set size, the
way ARIA grids with `aria-rowcount` and `aria-rowindex` do, so a
100,000-row table produces a tree proportional to the visible rows.

The session keeps the previous tree (only while a consumer exists: a
screen-reader adapter, a browser mirror, or a pending `accessibility_events`
poll) and diffs it after each frame into `AccessibilityEvent`s: focus
changed, name/value/state changed on a node, node added to or removed from a
live region, announcement. A session with no consumer derives nothing, so
existing sessions pay nothing, the same rule the inspector follows.

### 2.3 Built-in mapping

| Component | Role | Name from | Value and states |
| --- | --- | --- | --- |
| `row`, `column`, `grid`, `dock`, `layers` | `none`, or `group` when named or focusable | border title | — |
| `scroll` | `none`, or `region` when named | border title | — |
| `label`, `rich_text`, `markdown` text | `text` (`paragraph` when it wraps) | its text | — |
| `header` | `banner` | title (and subtitle as description) | — |
| `footer`, `key_panel` | `toolbar` with `button` children for bindings | "Keys" | each binding's key and description |
| `help_panel` | `region` "Help" | — | — |
| `button` | `button` | label | disabled, pressed for toggles |
| `editor` (single line) | `textbox` | prompt, placeholder, border title | value text, read-only, required, invalid (validation), multiline false |
| `editor` (multi-line, text area) | `textbox` multiline | as above | caret line and column in description |
| `choice` checkbox | `checkbox` | label | checked, disabled |
| `choice` switch | `switch` | label | checked |
| `choice` radio | `radiogroup` with `radio` children | prompt | checked per item, position |
| `choice` select | `combobox` with a `listbox` popup | prompt | expanded, value is the selected label, active descendant |
| `choice` options / list | `listbox` with `option` children | prompt | selected, position |
| `choice` multi_select | `listbox` multiselectable | prompt | selected per option |
| structured list | `list` with `listitem` children, `listbox` when selectable | border title | selected, position |
| `tree` | `tree` with `treeitem` children | label | expanded, selected, level, position |
| `table` | `grid` (or `table` when not focusable) with `row`, `columnheader` and `gridcell` | border title | selected row, row and column index and count |
| `calendar` | `grid`, role description "calendar" | month and year | selected date |
| `panes` tabs | `tablist` with `tab` children and a `tabpanel` | pane labels | selected tab, controls |
| `panes` switcher | `group` | active pane label | — |
| `panes` collapsible | `button` (header) controlling a `region` | pane label | expanded |
| `split` | `separator` focusable | "Split" | value now/min/max, orientation |
| `progress_bar`, `line_gauge` | `progressbar` (indeterminate without a total) | label or border title | value now/min/max and percentage text |
| `digits`, `big_text` | `text` | the plain text, not the block glyphs | — |
| `chart`, chart presentations, cell plots, pie charts, `sparkline` | `figure`, role description "chart" | title or border title | description: kind, series names, axis ranges and the latest value; interactive charts expose the crosshair readout as value |
| `log` | `log` (live polite) | border title | last appended line announced |
| `drawing`, `canvas`, `buffer`, `image` | `img` | alt text from the override, else the border title | an image without a name is `none` |
| `separator`, `rule` | `separator` | — | orientation |
| `placeholder`, `welcome` | `text` | its text | — |
| `loading_indicator`, loading covers | `status` with busy on the covered node | "Loading" | busy |
| tooltips | `tooltip`, related by described-by | tooltip text | — |
| managed notifications | announced (section 2.5), not part of the tree | title and body | severity prefixes the text |
| command palette | `dialog` with a `searchbox` and a `listbox` | "Command palette" | active descendant |

Names fall back in this order: explicit override, widget label or prompt,
border title, tooltip, help text. The description takes the border subtitle,
then the tooltip when the name came from somewhere else, then the help text.

### 2.4 Overrides

- **Rust.** `Node::with_accessible(Accessible)` with a builder:
  `Accessible::new().role(Role::Img).name("CPU load").description(..)
  .live(Live::Polite).value_text(..).labelled_by(key).described_by(key)
  .controls(key).role_description("chart").hidden(true)`. `hidden(true)`
  removes a decorative node and its subtree.
- **Scene protocol.** An optional `accessible` object on any node with the
  same fields in snake case: `{"role":"img","name":"CPU load",
  "description":"…","live":"polite","value_text":"42%","labelled_by":12,
  "described_by":13,"controls":14,"role_description":"chart","hidden":false}`.
  Unknown roles are rejected with `invalid view`. Every binding gets it with
  no new C function.
- **Python application layer.** `Widget(..., accessible_name=...,
  accessible_description=..., role=..., live=...)` keyword arguments and
  matching properties, `Widget.accessible` for the full object, and
  `App.announce(text, assertive=False)`.
- **Go application layer.** `ui.AccessibleName`, `ui.AccessibleDescription`,
  `ui.Role`, `ui.Live` and `ui.AccessibleHidden` options, setters on
  `*ui.Widget`, and `App.Announce`.
- **C, C++ and Lua** use the scene fields and operations directly; the C++
  and Lua helpers gain thin wrappers for `announce` and the queries.

### 2.5 Announcements and live regions

- `Session::announce(text, Politeness)` and the `announce` operation
  (`{"op":"announce","text":"Saved","politeness":"polite"}`) queue a message.
- Managed notifications are announced when shown: `"<Severity>: <title>.
  <body>"` with `assertive` for `error` and `polite` otherwise. The session
  keeps the last 50 announcements (expired toasts included) so the
  screen-reader review key and the browser mirror can replay them.
- Field validation failures are announced assertively with the failure
  messages, and the field gets `invalid`.
- A node with `live` set announces its name or value when it changes.
  Built-in live nodes are `log` (the last appended line), `status` (loading
  covers) and anything an app marks. Charts, clocks and sparklines are
  `off` by default, because a value that changes every second would make a
  screen reader unusable.
- Changes are coalesced per node: at most one announcement per node per
  500 ms on the session clock, keeping the latest value. Progress bars
  announce at most at every 10% and on completion.

### 2.6 Query operations

| Operation | Request fields | Reply |
| --- | --- | --- |
| `accessibility_tree` | optional `root` key, optional `bounds` (default `true`) | `{"focus": key or null, "nodes": [{"key","role","name","description","value","states","level","position","live","relations","bounds","parent","depth"}]}` in depth-first order, with absent fields omitted |
| `accessibility_text` | optional `width` | `{"text": "..."}`, the linear rendering of section 3.2 |
| `accessibility_events` | None | The events since the last call, oldest first, and `{"announcements": [...]}`; starts the diff on first use |
| `announce` | `text`, optional `politeness` (`polite` default, `assertive`) | `null` |
| `theme_contrast` | `theme` name, optional `level` (`aa` default, `aaa`) | Section 5.2 |
| `contrast_audit` | optional `level` | Section 5.3 |

`accessibility_tree` and `accessibility_text` are added to
`INSPECTOR_OPERATIONS`, and the browser inspector gets an "Accessibility"
tab that shows the tree next to the component tree and highlights the node
under the pointer. Rust exposes `Session::accessibility_tree()`,
`accessibility_text()`, `poll_accessibility_event()` and `announce()`.

## 3. Terminal screen-reader mode

### 3.1 How terminal screen readers work, and the choice

| Reader | How it reads a terminal | Consequence for a TUI |
| --- | --- | --- |
| Orca (GNOME, AT-SPI) | Reads the VTE terminal's text through the AT-SPI text interface; speaks inserted text and follows the caret; flat review for the rest. | Full-screen redraws with cursor jumps are read as fragments; appended lines and a caret at the end read well. |
| NVDA and JAWS (Windows console, Windows Terminal) | Read the console buffer through UI Automation; announce new text by diffing the visible buffer ("dynamic content changes") and follow the caret. | Same: repainting a grid produces noise or silence; line-oriented output is reliable. |
| VoiceOver (Terminal.app, iTerm2) | Reads the terminal's text area; announces new output; VO cursor navigates lines. | Same pattern; alternate-screen apps are hard to review. |
| Speakup and BRLTTY (Linux console, braille) | Read the screen memory and follow the cursor; braille shows the cursor line. | The cursor line must hold the useful text. |
| Emacspeak, speech-dispatcher (SSIP) | The application speaks semantic events directly to a speech server instead of exposing the screen. | Best output, but a separate channel per platform (SSIP, SAPI, NSSpeechSynthesizer) and it bypasses the user's own reader and braille. |

Every screen-scraping reader handles the same thing well: text appended in
the normal screen buffer, one meaningful line at a time, with the cursor at
the end of the newest line. Speaking directly (the Emacspeak model) gives
richer output but would bypass the user's configured reader, voice, braille
display and review commands, needs a native dependency per platform, and
cannot be tested in CI the same way.

**Choice:** the screen-reader mode is a *linear transcript adapter*. It
writes plain lines to the normal screen buffer (no alternate screen, no
absolute cursor positioning, no colour or SGR attributes except an optional
bold for the focused item) and leaves the cursor after the last line. The
announcement path goes through an `AnnouncementSink` trait, so a direct
speech-server sink (speech-dispatcher over SSIP first) can be added later
without changing the model; it is listed as an open question, not part of
this change.

### 3.2 What the transcript contains

- **Screen opened or switched** (screen push, pop, mode switch, modal):
  the screen title, then a linear outline of the screen: one line per
  landmark, heading and focusable control in reading order, for example

  ```text
  Screen: Settings
  banner: Termite settings
  heading level 2: Appearance
  combobox Theme, dark, collapsed
  checkbox Reduce motion, not checked
  button Save
  Focus: combobox Theme, dark, collapsed, 1 of 3 controls
  ```

- **Focus change:** one line, `<role> <name>, <value>, <states>, <position>`,
  for example `option Light, selected, 2 of 4`.
- **Value or state change of the focused node:** one line with only what
  changed (`checked`, `Theme: light`).
- **Announcements:** one line each, prefixed with `Alert:` for assertive
  ones; polite announcements wait until the line for the current key press
  has been written.
- **Text editing:** typed characters are not echoed (the terminal reader
  echoes keys itself); moving the caret writes the character or word under
  it only when a review key asks for it, because readers already track the
  caret poorly when the line is rewritten. The editor's current line is
  written once when it gains focus.

The adapter never writes borders, rules, block characters, sparklines,
braille or block chart glyphs, big digit glyphs, images, blink or decorative
spacing. Charts are written as their description. Reduced motion is forced
on while the mode is active.

### 3.3 Review keys

Readers cannot review an off-screen semantic tree, so the mode reserves
three bindings, active only in screen-reader mode and listed in the help
panel: `ctrl+alt+r` rereads the focused item with its description,
`ctrl+alt+s` writes the whole screen outline again, and `ctrl+alt+n` replays
the last announcements. Applications can rebind them through the scoped
shortcut system. Which defaults to choose is an open question (section 9).

### 3.4 Turning it on

- Rust: `SessionOptions { accessibility: AccessibilityOptions {
  screen_reader: true, .. }, .. }` (a new field with a serde default; Rust
  struct-literal users add `..Default::default()`, acceptable in 0.6.0).
- Scene protocol open options: `"accessibility": {"screen_reader": true}`.
- Environment: `TERMITE_SCREEN_READER=1`, honoured only when the app passes
  `AccessibilityOptions::from_environment()`, mirroring
  `NoColorPreference::Environment`. (Proposed as the default in the Python
  and Go layers' `run`; decision 4 keeps it opt-in there too:
  `run(host_preferences=True)` and `tui.WithHostPreferences()`.)
- Python: `App.run(screen_reader=True)`; Go: `tui.WithScreenReader()`.

The mode applies to live terminal sessions with the fullscreen, fixed or
inline viewport; it always behaves like the inline viewport. Headless
sessions can enable it too, and then `accessibility_text` and the snapshot
tests see the same transcript.

## 4. Browser and WebAssembly ARIA

### 4.1 Mirror structure

```html
<div id="screen" tabindex="0" role="application"
     aria-roledescription="terminal application" aria-label="{app title}"
     aria-activedescendant="a11y-42">
  <div class="cells" aria-hidden="true"> … painted spans … </div>
  <div class="a11y" > … mirror elements … </div>
</div>
<div class="a11y-live" role="status" aria-live="polite"></div>
<div class="a11y-live" role="alert" aria-live="assertive"></div>
```

- The painted cells move into a child with `aria-hidden="true"`, so readers
  stop reading glyphs; painting itself is unchanged.
- The mirror holds one element per semantic node, with `id="a11y-<key>"`,
  the ARIA role, `aria-label` or text content for the name,
  `aria-description`, `aria-valuenow/min/max/text`, `aria-checked`,
  `aria-selected`, `aria-expanded`, `aria-disabled`, `aria-pressed`,
  `aria-readonly`, `aria-required`, `aria-invalid`, `aria-busy`,
  `aria-level`, `aria-posinset`, `aria-setsize`, `aria-rowindex`,
  `aria-rowcount`, `aria-modal`, `aria-controls`, `aria-labelledby` and
  `aria-describedby`.
- Each mirror element is absolutely positioned over its node's cell bounds
  with transparent text and `pointer-events: none`, so VoiceOver's cursor
  outline and NVDA's highlighter land on the painted widget, while mouse
  input still reaches the cells.
- `#screen` becomes `role="application"` and keeps real keyboard focus,
  because the app owns arrow keys and Tab. The focused semantic node is
  exposed with `aria-activedescendant`, the standard pattern for a composite
  that manages focus itself. Users can still switch NVDA or JAWS to browse
  mode to read the mirror as a document.
- The two live regions receive announcements from the frame response; the
  painter clears and refills them so repeated messages are read again.

### 4.2 Protocol additions (browser frame protocol, additive)

- Connect packet: optional `accessibility: true` asks the host to send the
  tree, and optional `preferences: {"reduced_motion": bool, "contrast":
  "more"|"less"|"no_preference", "forced_colors": bool}` reports the page's
  media queries (section 6).
- Frame response: optional `accessibility: {"revision": n, "focus": key,
  "nodes": [...]}` only when the tree changed since the last response, in
  the `accessibility_tree` shape, and optional `announcements: [{"text",
  "politeness"}]`. The painter reconciles nodes by key so unchanged
  elements keep their identity and the reader's position.
- New input packet kind `accessibility_action` with `key` and `action`
  (`focus`, `activate`, `increment`, `decrement`, `expand`, `collapse`,
  `select`). The host maps it to the existing focus, activation and key
  routing, so a VoiceOver "press" or an NVDA "activate" on a mirror element
  works without a synthetic pointer event. It is refused, like other input,
  when the page has not connected.

`BrowserHost` and the in-process `BrowserPage` share this code, so the
WebAssembly demos on the website get the mirror without changes to
`termite-web`.

### 4.3 What stays out

The mirror is not a full HTML rendering of the app: text styling, colour and
layout stay in the painted cells. Hidden decorative nodes, borders and
chart glyphs never reach the mirror.

### 4.4 Timing

Toasts expire on their timeout. In screen-reader mode and when the browser
mirror is active, notifications stay in the announcement history and the
review key or the live region replays them, which satisfies WCAG 2.2.1 for
the information they carry. Apps that need longer toasts set the timeout.

## 5. Themes and the contrast checker

### 5.1 Formulas (WCAG 2.x)

For an sRGB colour with 8-bit channels R, G and B:

```text
c      = channel / 255
linear = c / 12.92                      if c <= 0.04045
         ((c + 0.055) / 1.055) ^ 2.4    otherwise
L      = 0.2126 * R_linear + 0.7152 * G_linear + 0.0722 * B_linear
ratio  = (L_lighter + 0.05) / (L_darker + 0.05)        (1.0 to 21.0)
```

WCAG 2.x prints the threshold as 0.03928; the sRGB standard uses 0.04045.
No 8-bit value lies between them, so both give identical results for 8-bit
colours. Thresholds: text AA 4.5:1 and AAA 7:1 (terminal cells are never
"large text", so the 3:1 large-text exemption is not used); non-text
contrast for focus indicators and borders 3:1 (WCAG 1.4.11). Disabled
controls are reported but exempt, as in WCAG.

Indexed and named colours are measured after the session's colour
resolution: with `PaletteHandling::Rgb` through the export palette and
`ansi_palette`, and in `Indexed` depth after quantization to the xterm
256-colour cube, so the check matches what the terminal receives. With
native palette handling the terminal's 16 colours are unknown; those pairs
are reported as `unknown`, not passed.

### 5.2 Palette check

`termite::contrast::ratio(a, b) -> f64`, `contrast::level(ratio) -> Level`
and `contrast::check_palette(&ThemePalette, Level) -> ContrastReport`. The
checked pairs are every text token (`foreground`, `primary`, `secondary`,
`accent`, `success`, `warning`, `error`, `muted`) on each fill token
(`background`, `surface`, `panel`), `foreground` on `boost`, and the
palette's widget styles (text, button, focused button; disabled button
reported as exempt). The report lists each pair with its ratio and whether it
meets the level; `theme_contrast` returns it as JSON:
`{"theme","level","pass","pairs":[{"foreground","background","ratio","pass"}]}`.

### 5.3 Frame audit

A palette can pass while an app's stylesheet still paints low-contrast text.
`contrast_audit` walks the arranged frame and reports every run of
non-blank text whose foreground and background ratio is below the level,
grouped by component key and style: `{"level","findings":[{"key","rect",
"foreground","background","ratio","text"}]}`. It skips hidden, dim and
disabled text and reports `unknown` for native palette colours. The live
inspector shows the findings as an overlay. This is the tool app authors use
for custom themes.

### 5.4 New built-in palettes

Four palettes join `dark` and `light`, with the same twelve tokens so every
existing stylesheet works unchanged. Their names become reserved like `dark`
and `light`.

| Token | `high-contrast-dark` | `high-contrast-light` | `colorblind-dark` | `colorblind-light` |
| --- | --- | --- | --- | --- |
| background | `#000000` | `#ffffff` | `#151a22` | `#f5f7fa` |
| surface | `#000000` | `#ffffff` | `#202834` | `#ffffff` |
| panel | `#1a1a1a` | `#f0f0f0` | `#283547` | `#e5ebf3` |
| boost | `#2e2e2e` | `#e0e0e0` | `#36465c` | `#dbe5f1` |
| foreground | `#ffffff` | `#000000` | `#e6edf5` | `#202934` |
| primary | `#9cd0ff` | `#003b8e` | `#9cc3ff` | `#1d4f91` |
| secondary | `#e0e0ff` | `#2b2b6b` | `#a9b8d4` | `#3b5683` |
| accent | `#ffff00` | `#6b00a8` | `#ffb000` | `#8a4f00` |
| success | `#7dff9e` | `#00562b` | `#5cc8ff` | `#0060a8` |
| warning | `#ffd75f` | `#6b3e00` | `#f0e442` | `#6b5b00` |
| error | `#ffa8a8` | `#9e0016` | `#ff8fc8` | `#a8326e` |
| muted | `#d0d0d0` | `#3d3d3d` | `#a3afbd` | `#58646f` |
| Lowest checked text ratio | 9.46 (`error` on `panel`) | 7.47 (`error` on `panel`) | 5.57 (`muted` on `panel`) | 5.05 (`muted` on `panel`) |
| Target | AAA (7:1) | AAA (7:1) | AA (4.5:1) | AA (4.5:1) |

The colourblind palettes follow the Okabe and Ito approach: severity is
carried by lightness and by a blue / yellow / pink-purple split instead of
green / amber / red, so `success` is blue, `warning` yellow and `error`
reddish purple. Their check adds a separation test: success, warning and
error, simulated for protanopia, deuteranopia and tritanopia with the
Machado, Oliveira and Fernandes (2009) matrices at full severity, must stay
at least 0.09 apart in OKLab. The values above give a smallest separation
of 0.094 (`colorblind-dark`, success against error under deuteranopia) and
0.099 (`colorblind-light`, success against error under protanopia); the
current `dark` palette, by comparison, drops to 0.027 under deuteranopia.

Colour is never the only cue: notifications already carry a severity title,
validation failures carry messages, and the semantic tree carries states. A
test checks that no built-in widget distinguishes a state by colour alone
in `NO_COLOR` mode (selection, focus and validation stay visible through
reverse, bold, underline or a marker).

## 6. Host preferences

- Terminal: `TERMITE_ACCESSIBILITY` is a comma-separated list
  (`screen-reader`, `reduced-motion`, `high-contrast`, `colorblind`),
  sampled only when the app opts in with
  `AccessibilityOptions::from_environment()`. `high-contrast` and
  `colorblind` select the matching palette for the current appearance at
  startup unless the app selected a theme explicitly.
- Browser and WebAssembly: the painter reads `prefers-reduced-motion`,
  `prefers-contrast` and `forced-colors` and reports them on connect and on
  change. `Session::host_preferences()` returns them; when the app opted in
  to following host preferences, reduced motion and the high-contrast
  palette follow them. The painter's own blink animation follows the session
  flag (it gets `reduced_motion` in the frame response) as well as the
  operating-system media query.
- Following host preferences is opt-in in Rust and, by decision 4 (section
  9), in the Python and Go application layers too: `run(host_preferences=True)`
  in Python, `tui.WithHostPreferences()` and `ui.WithHostPreferences()` in Go.
  Existing sessions and fixtures are unchanged.

## 7. Compatibility

- Scene protocol: new optional node field `accessible`; new operations
  `accessibility_tree`, `accessibility_text`, `accessibility_events`,
  `announce`, `theme_contrast`, `contrast_audit`; new optional
  `accessibility` open option. Existing requests and replies are unchanged.
- C ABI: no new exported function is required; each delivered package that
  adds protocol bumps the ABI minor version (`termite_abi_version` in
  `crates/termite-ffi/src/lib.rs`, at 1.137 today, and the minimum in
  `tests/verify_capabilities.py`) and documents it in
  `docs/dashboard-protocol.md`. ABI 1.0 clients keep working.
- Browser frame protocol: optional fields in the connect packet and frame
  response and one new input kind; a painter that ignores them behaves as
  today. The `#screen` element changes role from `region` to `application`
  and the cells move into an `aria-hidden` child; screenshots are unchanged.
- Rust: `SessionOptions` gains a field (source-breaking for struct literals
  without `..Default::default()`, acceptable before 1.0 and noted in the
  changelog); everything else is additive.

## 8. Test plan

- **Semantic snapshot tests** (Rust, `crates/termite/tests/accessibility.rs`):
  the gallery and each widget kind at fixed sizes, asserting the
  `accessibility_tree` JSON and the `accessibility_text` transcript against
  stored snapshots (the existing snapshot assertion machinery), plus diff
  tests: focus moves, a checkbox toggles, a select expands, a notification
  is shown, a live log appends, coalescing at 500 ms on the controlled clock.
- **Replay fixture** `tests/fixtures/accessibility.ndjson`, registered in
  `tests/verify_workspace.py`, so Rust, C, C++, Python, Go and Lua all see the
  same tree, text and announcements.
- **Screen-reader adapter** in a pseudo-terminal (`tests/verify_transport.py`
  pattern): no alternate screen, no absolute cursor moves, no SGR blink, no
  box-drawing or block characters in the byte stream; the cursor ends after
  the last line; review keys write the expected lines.
- **Browser** (`tests/verify_browser.cjs`, Playwright with Chromium): open
  the gallery with `accessibility: true`, then use `page.getByRole('checkbox',
  {name: 'Reduce motion'})`, `getByRole('tab', {selected: true})`,
  `getByRole('combobox')` and an accessibility snapshot to check roles,
  names and states. CI pins Playwright 1.58.2, where `page.accessibility` is
  deprecated, so the test uses `locator.ariaSnapshot()` and, for Chromium's
  computed tree itself, the DevTools protocol's
  `Accessibility.getFullAXTree` through `page.context().newCDPSession()`;
  press Tab
  and check `aria-activedescendant` follows; trigger a notification and check
  the `role="status"` region text; send an `accessibility_action` and check
  the app reacted; check that no painted cell text appears in the
  accessibility snapshot.
- **WebAssembly** (`tests/verify_wasm.cjs`): the playground counter exposes
  its button by role and name.
- **Contrast tests**: unit tests of the formula against known pairs
  (black/white 21:1, `#777777` on white 4.48:1, identical colours 1:1);
  every built-in palette meets its target level; the colourblind separation
  test; `contrast_audit` finds a deliberately low-contrast label; indexed
  depth checks the quantized colour.
- **Reduced motion coverage**: one test per row of the audit table in
  section 1.1 that enables reduced motion and asserts no intermediate frame,
  plus new tests for SGR blink suppression and the browser painter
  following the session flag.
- **Manual audit checklist**, recorded in `docs/accessibility.md` with
  date, versions and results: VoiceOver with Safari and Chrome and NVDA with
  Firefox and Chrome on the web demos and the gallery over the browser
  transport; Orca with GNOME Terminal and NVDA with Windows Terminal on the
  gallery in screen-reader mode; VoiceOver with Terminal.app. Each run covers
  navigating every widget, operating each control, hearing notifications and
  validation errors, using the review keys, and switching to the
  high-contrast and colourblind palettes. A short recorded walkthrough is
  linked from the guide.

## 9. Open questions

1. Fix the light theme's `accent` and `muted` (4.44 and 4.46 on `panel`) now,
   changing default output and fixtures, or leave them and recommend the
   high-contrast palette?
   **Decision:** leave the default light palette unchanged and point users
   to `high-contrast-light`.
2. Default review keys (`ctrl+alt+r/s/n`) may clash with terminal or desktop
   shortcuts (Orca uses Insert / Caps Lock as its modifier; some Linux
   desktops bind `ctrl+alt+` combinations). Pick other defaults, or require
   apps to bind them?
   **Decision:** ship the proposed review keys, rebindable.
3. Should a direct speech-server sink (speech-dispatcher over SSIP on Linux)
   be planned for a later release?
   **Decision:** no direct speech-server sink now.
4. Should the Python and Go layers follow host preferences by default (as
   proposed), or keep everything opt-in like Rust?
   **Decision:** Python and Go stay opt-in like Rust. Applied in E.1 and
   E.2: neither layer reads `TERMITE_SCREEN_READER` or
   `TERMITE_ACCESSIBILITY` unless the application passes
   `host_preferences=True` or `WithHostPreferences()`, and tests check that
   the variables are ignored otherwise.
5. Is `role="application"` on `#screen` the right default for the web demos,
   given that it disables browse mode until the user toggles it?
   **Decision:** use `role="application"` on the browser screen as designed.

## 10. Implementation notes

### Package D (themes, contrast checker and reduced motion)

- `termite::contrast` holds the formulas of section 5.1, `Level` (`aa`,
  `aaa`), the 3:1 non-text threshold, OKLab and the Machado matrices
  (applied to linear sRGB, results clamped to the gamut). The values of
  section 5.4 reproduce exactly: lowest text ratios 9.46, 7.47, 5.57 and
  5.05, smallest severity separations 0.094 and 0.099, and 0.027 for the
  current `dark` palette.
- The accessible palettes are resolved by `ThemePalette::named` when a
  name is not registered, so `switch_theme` and `theme_contrast` accept
  them while `theme_names` keeps listing only the registered palettes
  (`dark`, `light` and custom ones). Listing them would have changed the
  reply of an existing fixture. All six names are reserved.
- The palette check names widget-style pairs `<style>.foreground` on
  `<style>.background`, reports the measured colours with each pair, marks
  the disabled button `exempt`, and adds the closest severity `separation`
  for every palette. Measurement goes through the session's final colour
  projection (`Styles::project`), which covers RGB palette handling,
  `ansi_palette` and indexed quantization in one place; a colour is known
  when it is true colour or indexed 16 to 255.
- `contrast_audit` reads the session's own frame (not the inspector
  overlay), splits runs by owning component and colours, applies reverse
  video, skips hidden, dim and disabled text, and lists runs with an
  unknown colour separately under `unknown`, except text in the terminal's
  default foreground on its default background. The overlay
  (`devtools_contrast_overlay`) tints each finding with indexed colour 11
  over the presented frame only; `contrast_audit` and the overlay operation
  are on the inspector allow-list.
- Blink suppression happens where a live session hands its frame to the
  terminal (`Session::draw`), so every backend (Crossterm, Termion, Termina,
  Termwiz) and viewport (fullscreen, fixed, inline) receives a copy without
  SGR 5 and 6, and hyperlink repaints use the same copy. The session frame,
  snapshots and `inspect_cell` keep the attribute. The getter is
  `Session::reduced_motion` and `reduced_motion` without `enabled`.
- Audit table rows 1 to 11 and 13 to 15 have one test each in
  `crates/termite/tests/reduced_motion.rs`; row 12 (the browser painter) is
  part of package C (C.4).
- The no-colour test (`crates/termite/tests/no_color_states.rs`) compares
  each widget's two states with the dark palette and with the no-colour
  preference. It found the focused tab strip and the focused calendar date
  shown by background colour alone; both now add reverse video when the
  `:nocolor` state is active, which leaves coloured output unchanged. A
  collapsed `select` shows no built-in focus cue in either mode; the test
  records this, and applications add one with `select:focus`.
- Validation failures are not painted by any built-in widget; they reach
  users through the validation events and their messages, so no state is
  carried by colour alone.

### Package B (terminal screen-reader mode)

- `AccessibilityOptions` (`screen_reader`, `reduced_motion`, `environment`)
  is a serde-default field of `SessionOptions`, which now implements
  `Default`. `from_environment()` samples the variables when called;
  `"environment": true` makes `Session::open` sample them, which is how a
  scene-protocol client opts in. Per decision 4 the Python and Go layers
  will pass it only when the application asks.
- A live session in the mode opens a `Surface::Transcript` instead of the
  fullscreen renderer or the panel: no alternate screen, no hidden cursor,
  no cell, cursor, hyperlink, image or pointer-shape output, and the width
  probe reports itself skipped. The viewport only sizes the layout (the
  fixed size, the inline rows with the terminal's columns, or the whole
  screen). Lines end with CR LF in raw mode, so the cursor rests at the
  start of the line after the last one. `insert_before` writes its lines
  as plain transcript lines. No SGR is written at all; the optional bold
  for the focused item was not needed.
- The mode keeps its own `Consumer` (the package A diff), so an
  application polling `accessibility_events` and the transcript never take
  each other's events; live-region announcements go to the history once.
  A screen change is a new navigation revision (push, pop, mode switch),
  which writes the outline and resets the diff; resuming the terminal
  writes it again. Pane and tab switches are focus moves, not screens.
- Lines of one draw are ordered: assertive announcements, then focus and
  change lines, then polite announcements. Change lines are dropped when
  the focus moved in the same diff, since the focus line carries the new
  value and states. Value changes of `textbox` and `searchbox` nodes are
  not written. Control characters become spaces and box-drawing, block
  and braille characters are removed from every line.
- The review bindings are global registrations with keymap identifiers and
  reserved actions (the three largest action ids), handled in routing
  before the action reaches the application, and removed when a headless
  session leaves the mode. Replay reads the last ten announcements.
- Reduced motion is forced: `set_reduced_motion` records the request and
  keeps the flag on until the mode ends.

### Package C (browser and WebAssembly ARIA mirror)

- The protocol additions of section 4.2 are in `browser/mod.rs`'s shared
  `Connection`, so `BrowserHost` and `BrowserPage` (and the WebAssembly
  demos) behave the same. `reduced_motion` is in every frame response;
  `accessibility` and `announcements` only for a client that connected
  with `accessibility: true`, which starts the session's events consumer.
  The response reuses the consumer's tree of the last painted frame, so the
  mirror costs one derivation per painted frame, not per heartbeat, and the
  tree is resent (with the next `revision`) only when it differs. Other
  consumer events are dropped: the page gets whole trees.
- The tree reply is the `accessibility_tree` shape, so mirror element ids
  are node ids (`a11y-7`, `a11y-7:20`), not bare component keys. The
  `accessibility_action` `key` takes a node id string or a component key
  number. Actions become focus plus key presses routed through the normal
  input path and the application's dispatch: `activate` presses Enter,
  `increment` and `decrement` an arrow key by orientation, `expand` and
  `collapse` Right and Left on tree items, Escape to close a select and
  Enter otherwise (only when the expanded state differs), and items are
  reached by stepping the cursor from the active item by set position
  (Right and Left in tab strips and horizontal sets, Down and Up
  otherwise); `select` on a radio button also presses Space. No synthetic
  pointer events are used, because item nodes such as tabs carry no bounds.
- Host preferences (`reduced_motion`, `contrast`, `forced_colors`) arrive
  on connect and in a `preferences` packet and are stored for
  `Session::host_preferences`; they are not applied. Applying them is the
  opt-in of section 6 (decision 4 keeps it opt-in everywhere), which needs
  the `AccessibilityOptions` of package B.
- The painter upgrades whatever `#screen` it finds (both `index.html`
  files now declare `role="application"` too), so pages that load
  `app.js` need no change. Mirror elements are `div`s, never `span`s,
  because cell readers select `#screen span`. Names go in `aria-label`,
  except `text` and `paragraph` nodes, whose name is their text content,
  and text boxes and comboboxes show their value as content; range roles
  use `aria-value*` and other values join the description. Mirror
  elements get `aria-live="off"` where their role implies a live region,
  so announcements are spoken once, from the two live regions. A reader's
  press arrives as a click on the element (the pointer never reaches it):
  tabs, tree items, rows and grid cells send `select`, everything else
  `activate`.
- Blink: the CSS animation applies only while `#screen` lacks the
  `reduced-motion` class, which follows the frame response flag.
- Tests: Rust protocol tests (revision only on change, no derivation
  without the mirror, announcements once, preferences, each action kind,
  ignored nodes), the Chromium check against the `browser` example's
  `--accessibility` screen (`getByRole`, `ariaSnapshot`, the CDP
  `Accessibility.getFullAXTree` with no box-drawing or single-cell text,
  `aria-activedescendant` after Tab, the polite region after a
  notification, actions, element identity across updates, the blink under
  the session flag, preference reports and an identical screenshot with
  and without the mirror) and the WebAssembly counter by role and name.

### Package E, language layers (E.1 to E.3)

- No protocol was added: the layers send the scene `accessible` field and
  the existing operations, so there is no ABI bump and no new fixture. The
  six languages already replay `accessibility.ndjson` and
  `screen-reader.ndjson`; the new `accessibility` example (C, C++, Lua,
  Python, Go) is compared across languages by
  `tests/verify_accessibility.py` in the consumer checks.
- Python: widget constructors take `accessible_name`,
  `accessible_description`, `role`, `live` and `accessible_hidden` (typed
  with `Unpack[AccessibleOptions]`, so mypy --strict catches a misspelt
  keyword; the chart widgets take them from their free-form options), with
  matching properties and `Widget.accessible` holding the whole
  `Accessible` override, whose relationships name widgets and resolve to
  keys only while the related widget is mounted on the same screen. Unknown
  roles and live values raise `ValueError` before reaching the runtime.
  Widgets without overrides submit exactly the nodes they did before.
- Go: `tui.Accessibility` on declarative nodes (relationships by id,
  resolved after every key is allocated) and the `ui` options and setters
  (`ui.Accessible` for the whole override); unknown roles and live values
  panic, as invalid ids already do. `App.Announce` takes `ui.Assertive()`.
- Opening: `screen_reader`, `reduced_motion` and host preferences become
  the `accessibility` open option. Without them the layers open exactly as
  before. With them a headless session opens through the in-memory backend
  with every input report, which is what the plain headless constructor
  does; a live one keeps the layers' usual terminal options. Go merges the
  object into a document given with `WithTransportOptions`.
- Reduced motion: `App.reduced_motion` (Python, settable before `run`) and
  `App.ReducedMotion`/`SetReducedMotion` (Go, plus `WithReducedMotion`)
  read and write the session flag, so the screen-reader mode's forced
  value shows.
- Pilots: `accessibility_tree` (without bounds by default),
  `accessibility_text`, `accessibility_events`, `accessible` (one
  widget's node), `screen_reader_transcript` and
  `assert_accessibility_snapshot`, which stores `NAME.a11y.txt` and
  `NAME.a11y.json` and compares trees as JSON values, so Python and Go
  files are interchangeable. Go has the same on `tuitest` pilots and
  `termitetest.CheckAccessibility`.
- Found while testing: both layers ask for the screen size (`inspect`)
  before they mount, which painted an empty frame, and the screen-reader
  mode spent its first outline on it ("Screen: Termite" with no
  controls); the mounted screen then reached the reader only as focus
  lines. The first outline now waits until the tree holds more than the
  screen root. Later screen changes, the replay fixtures and sessions that
  submit before their first frame are unchanged.
