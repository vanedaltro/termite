# Add accessibility: a semantic tree, a screen-reader mode, ARIA in the browser and accessible themes

## Why

Milestone 10 of the roadmap promises an opt-in screen-reader mode, a semantic
tree exported from the component tree, high-contrast and colourblind-safe
themes, reduced motion for every animation, and ARIA in the browser and
WebAssembly transports, proven with VoiceOver, NVDA and Orca (roadmap,
"Milestone 10: text handling and accessibility").

Termite has the raw material but none of the model today:

- The component tree knows each node's kind, focus, disabled state, help
  text, tooltip and border title, and widgets such as choices, trees and
  tables report rich `widget_state`, but nothing turns that into roles,
  names and states a screen reader can use.
- In a terminal a screen reader sees only a grid of cells. Borders, block
  graphics, sparklines and redraws are read as noise, and nothing announces
  a notification or a changed value.
- The browser painter draws one absolutely positioned `<span>` per cell
  inside a `role="region"` element, so a screen reader in the web demos
  reads cell fragments in DOM order with no roles, names or focus.
- Reduced motion covers most built-in animation, but the session flag does
  not stop SGR blink in terminal output, cannot be read back by apps that
  animate themselves (an indeterminate progress phase, timers), and is not
  exposed by the Python and Go application layers.
- The built-in light theme's `accent` and `muted` tokens are below the WCAG
  AA ratio of 4.5:1 on the `panel` colour, which is the focused button's
  background, and there is no tool to check a palette.

This change designs the whole model so it can be delivered as independent
work packages. It does not implement anything yet.

## What Changes

- **Semantic tree.** After layout, the session derives an accessibility tree
  from the component tree: role, name, description, value, states (focused,
  selected, expanded, disabled, checked, pressed, read-only, required,
  invalid, busy, modal), relationships (labelled-by, described-by, controls,
  active descendant), position in set, heading level and live-region
  politeness. Layout containers fold away unless they carry a name. Every
  component kind and choice kind gets a built-in mapping. Applications
  override or add properties with `Node::with_accessible` in Rust, an
  `accessible` field on scene nodes, and widget options in the Python and Go
  application layers.
- **Announcements.** `Session::announce` and the `announce` operation queue
  polite or assertive messages. Managed notifications, validation failures
  and values of nodes marked live are announced automatically.
- **Query.** An `accessibility_tree` operation returns the tree as JSON, and
  `accessibility_text` returns the linear screen-reader text, so tests and
  tools can inspect both. The live inspector gains an accessibility view.
- **Terminal screen-reader mode.** An opt-in mode
  (`SessionOptions::screen_reader`, `"screen_reader": true` in the open
  options, `TERMITE_SCREEN_READER=1` when the app samples the environment)
  stops painting the cell grid and instead writes a linear, line-oriented
  transcript in the normal screen buffer: the screen title and outline when a
  screen opens, one line for each focus change, and one line for each
  announcement. It never writes borders, block graphics or blink, forces
  reduced motion, and keeps the terminal cursor at the end of the last line,
  which is what Orca, NVDA, JAWS, VoiceOver and braille display readers
  follow. Review keys reread the focus, read the whole screen and replay
  recent announcements.
- **Browser and WebAssembly ARIA.** The painter hides the cell grid from
  assistive technology and keeps a visually hidden DOM mirror of the
  semantic tree: elements with ARIA roles, names and states, positioned over
  the painted widgets, polite and assertive live regions, and
  `aria-activedescendant` on the focused screen element. Frame responses
  carry the tree when it changes and the pending announcements. A new input
  packet lets assistive technology focus or activate a node. The WebAssembly
  demos use the same painter and get the mirror unchanged.
- **Themes and contrast.** Four built-in palettes: `high-contrast-dark` and
  `high-contrast-light` (every text token at least 7:1, WCAG AAA) and
  `colorblind-dark` and `colorblind-light` (at least 4.5:1, AA, and success,
  warning and error kept apart under simulated protanopia, deuteranopia and
  tritanopia). A contrast checker (`termite::contrast`, a `theme_contrast`
  operation and a `contrast_audit` of a rendered frame) implements the WCAG
  2.x relative-luminance and contrast-ratio formulas, and CI checks every
  built-in palette.
- **Reduced motion everywhere.** A recorded audit of every animation, a
  `reduced_motion` getter for apps, SGR blink suppressed under reduced
  motion, the browser painter following the session flag as well as the
  operating-system preference, and the flag in the Python and Go layers.
- **Host preferences.** The browser painter reports `prefers-reduced-motion`,
  `prefers-contrast` and `forced-colors` in its connect packet, and a
  session can sample `TERMITE_ACCESSIBILITY` in a terminal. Applications opt
  in to following them, so existing output stays identical.

All protocol and C ABI additions are additive: new optional node fields, new
operations, new optional fields in the browser frame response and connect
packet, and one new browser input packet kind. They bump the ABI minor
version once per delivered package; no existing call, reply or fixture
changes.

## Impact

- Specs: new `accessibility` capability; additions to `styling-and-motion`,
  `rendering-and-platforms`, `developer-tools` and `language-bindings`.
- Code (planned): a new `crates/termite/src/accessibility/` module (tree,
  roles, diff, linear text, screen-reader adapter, contrast),
  `crates/termite/src/document.rs`, `crates/termite/src/theme.rs`,
  `crates/termite/src/backend_output.rs`, `crates/termite/src/motion.rs`,
  `crates/termite/src/browser/` (host, `app.js`, `style.css`),
  `crates/termite/src/devtools/`, `crates/termite-ffi/src/lib.rs` (ABI minor
  version only), the Python and Go application layers, new replay fixtures,
  `tests/verify_browser.cjs` and `tests/verify_wasm.cjs`.
- Docs: `docs/accessibility.md` (added now, marked as planned), and on
  delivery the protocol documents, support matrix, README, changelog and
  website.
