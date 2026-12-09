# Tasks: accessibility

The work is split into five packages that can be implemented and merged
separately. Each package that adds scene protocol bumps the ABI minor
version once, adds or extends a replay fixture registered in
`tests/verify_workspace.py`, and documents its operations in
`docs/dashboard-protocol.md` with that version, following
[CONTRIBUTING.md](../../../../CONTRIBUTING.md).

```text
A  semantic tree core + query ops ──┬──> B  terminal screen-reader mode ──┐
                                    ├──> C  browser and WebAssembly ARIA ─┼──> E  bindings, docs and audit
D  themes, contrast, reduced motion ┴─────────────────────────────────────┘
```

- **A** has no dependency.
- **D** has no dependency and can run in parallel with A. Its frame audit
  (D.4) and inspector overlay need only the frame, not the tree.
- **B** and **C** depend on A and can run in parallel with each other.
- **E** depends on A for the binding options and on B, C and D for the
  guide, the support matrix and the manual audit.

## A. Semantic tree core and query operations

- [x] A.1 Add `crates/termite/src/accessibility/` with `Role`, `AccessibleNode`, `AccessibleValue`, `AccessibleStates`, `Checked`, `Live`, `Relations` and the `Accessible` override builder; serialize to the JSON shape in design section 2.6.
- [x] A.2 Derive the tree from the arranged frame and node tree: displayed nodes only, modal covering, folding of unnamed layout containers, position in set and levels, visible rows only for tables, trees, logs and lists.
- [x] A.3 Implement the built-in mapping for every component kind, choice kind and pane mode in design section 2.3, reusing the `widget_state` readers; add a test per row.
- [x] A.4 Add `Node::with_accessible` and the scene `accessible` node field with validation (unknown role, unmounted relationship key).
- [x] A.5 Keep the previous tree only while a consumer exists and diff it into `AccessibilityEvent`s (focus, name, value, state, live-region changes); prove with a test that a session without a consumer derives nothing.
- [x] A.6 Add announcements: `Session::announce`, the `announce` operation, notification and validation announcements, live nodes, 500 ms coalescing, 10% progress steps, a 50-entry history.
- [x] A.7 Add the `accessibility_tree`, `accessibility_text` and `accessibility_events` operations and the Rust methods; implement the linear text rendering of design section 3.2 (shared with B).
- [x] A.8 Add `accessibility_tree` and `accessibility_text` to the inspector allow-list and an "Accessibility" tab in the browser inspector.
- [x] A.9 Add semantic snapshot tests for the gallery and each widget kind, and the `accessibility.ndjson` replay fixture; bump the ABI minor version and document the operations.

## B. Terminal screen-reader mode (depends on A)

- [x] B.1 Add `AccessibilityOptions` to `SessionOptions` with a serde default, the `accessibility` open option, and `from_environment()` sampling `TERMITE_SCREEN_READER` and `TERMITE_ACCESSIBILITY`.
- [x] B.2 Add the linear transcript adapter: normal screen buffer, no absolute cursor moves, no colour or blink, cursor after the last line; route it through an `AnnouncementSink` trait.
- [x] B.3 Write screen outlines on screen open, push, pop, mode switch and modal; focus lines; changed-value lines; announcement lines with the "Alert:" prefix for assertive ones; force reduced motion while active.
- [x] B.4 Add the three review bindings (reread focus, read screen, replay announcements), rebindable through scoped shortcuts and listed in the help panel.
- [x] B.5 Add pseudo-terminal tests: no alternate screen, cursor-position, SGR blink, box-drawing, block or braille output; expected lines for focus moves and review keys; inline, fixed and fullscreen viewport options all produce the transcript.
- B.6 Check the gallery by hand with Orca in GNOME Terminal, NVDA in Windows Terminal and VoiceOver in Terminal.app, and record the findings for E.4. Not done: moved to the manual release checklist in [docs/accessibility.md](../../../../docs/accessibility.md#manual-audit) (pending).

Package B notes: the mode lives in
`crates/termite/src/accessibility/screen_reader.rs` (options, transcript
lines, `AnnouncementSink`, review bindings, session methods) and the
`Surface::Transcript` arm of `crates/termite/src/terminal.rs`; tests in
`crates/termite/tests/screen_reader.rs`, the replay fixture
`tests/fixtures/screen-reader.ndjson` (operations `screen_reader` and
`screen_reader_transcript`, feature name `screen_reader_mode`), and the
pseudo-terminal check `tests/verify_screen_reader.py` (`just screen-reader`,
in the foundation CI job on Linux and macOS) with the new `screen_reader`
example and `gallery --screen-reader`. The protocol is ABI 1.146.
`TERMITE_ACCESSIBILITY` reads `screen-reader` and `reduced-motion`; selecting
the `high-contrast` and `colorblind` palettes from it is left to E with the
other host preferences. B.6 is open: VoiceOver cannot be driven
non-interactively on the development Mac, and Orca and NVDA need Linux and
Windows desktops, so no screen reader has heard the transcript yet.

## C. Browser and WebAssembly ARIA mirror (depends on A)

- [x] C.1 Extend the browser frame protocol: `accessibility` and `preferences` in the connect packet, `accessibility` (with a revision, sent only on change), `announcements` and `reduced_motion` in the frame response, and the `accessibility_action` input packet; share the code between `BrowserHost` and `BrowserPage`.
- [x] C.2 In `app.js` and `style.css`, move painted cells into an `aria-hidden` child, add the keyed mirror with ARIA attributes positioned over cell bounds without pointer events, `role="application"` and `aria-activedescendant` on `#screen`, and polite and assertive live regions.
- [x] C.3 Route `accessibility_action` to focus, activation, increment and decrement, expand and collapse, and selection; ignore unknown keys.
- [x] C.4 Make the painter's blink follow the session's reduced-motion flag as well as the media query, and report media-query changes.
- [x] C.5 Add Playwright tests in `tests/verify_browser.cjs`: `getByRole` lookups, `ariaSnapshot()` and the Chromium accessibility tree through `Accessibility.getFullAXTree`, `aria-activedescendant` after Tab, live-region text after a notification, an accessibility action, no cell glyphs in the tree; and a playground check in `tests/verify_wasm.cjs`.
- C.6 Check the web demos and the gallery by hand with VoiceOver (Safari, Chrome) and NVDA (Firefox, Chrome), and record the findings for E.4. Not done: moved to the manual release checklist in [docs/accessibility.md](../../../../docs/accessibility.md#manual-audit) (pending). The package C implementation verified Chromium's computed accessibility tree only. The checklist includes text fields: while one is focused, keyboard focus is on the browser painter's hidden input-method textarea, not on the screen that carries aria-activedescendant.

## D. Themes, contrast checker and reduced-motion coverage (no dependency)

- [x] D.1 Add `termite::contrast` with the WCAG 2.x luminance and ratio functions, AA and AAA levels and the 3:1 non-text threshold; unit tests against known pairs.
- [x] D.2 Add the palette check and the `theme_contrast` operation, measuring after palette resolution and depth quantization and reporting native-palette colours as unknown.
- [x] D.3 Add the four built-in palettes from design section 5.4, reserve their names, and test that each meets its level and that the colourblind palettes pass the OKLab separation test under the three simulations.
- [x] D.4 Add the `contrast_audit` frame operation and the inspector overlay.
- [x] D.5 Suppress SGR blink under reduced motion in every terminal backend, add the `reduced_motion` getter (Rust and scene protocol), and add one test per row of the audit table in design section 1.1.
- [x] D.6 Add a no-colour test that focus, selection, checked state and validation failures stay visible in every built-in widget.
- [x] D.7 Bump the ABI minor version, extend the replay fixture and document the operations and palettes.

## E. Bindings, documentation and audit (depends on A; docs on B, C and D)

- [x] E.1 Python application layer: `accessible_name`, `accessible_description`, `role`, `live` and hidden options and properties on `Widget`, `App.announce`, `run(screen_reader=...)`, a reduced-motion property, host-preference sampling in `run`, and pilot helpers that assert accessibility snapshots.
- [x] E.2 Go application layer: `ui.AccessibleName`, `ui.AccessibleDescription`, `ui.Role`, `ui.Live` and `ui.AccessibleHidden` options and setters, `App.Announce`, `tui.WithScreenReader()`, a reduced-motion accessor, and `tuitest` snapshot helpers.
- [x] E.3 C++ and Lua helper wrappers for `announce` and the queries; C, C++ and Lua examples that name an icon-only button.
- [x] E.4 Turn `docs/accessibility.md` from a plan into a guide: how to enable each mode, the role mapping, overrides in each language, the palettes and contrast tools, and the dated manual audit checklist results from B.6 and C.6 with versions; link a recorded walkthrough. The [guide](../../../../docs/accessibility.md) covers each mode per language, the role mapping, overrides, palettes, contrast tools, reduced motion and host preferences; its [manual audit](../../../../docs/accessibility.md#manual-audit) section is dated 2026-12-09 with the versions under test and the checklist, and its results table is empty and marked pending because B.6 and C.6 have not been run. No walkthrough is recorded yet, so none is linked.
- [x] E.5 Add support-matrix rows (screen-reader mode per reader and platform, browser mirror per reader and browser, palettes, reduced motion), and update the protocol documents, README, changelog, roadmap and website. [Support matrix](../../../../docs/support-matrix.md#assistive-technology) rows with the manual checks pending; the README "What's new" Milestone 10 block, one Milestone 10 changelog section, the roadmap status and a highlight on the website's start page. The protocol documents already described every operation and needed no change.
- [x] E.6 Run `openspec validate --all --strict`, the six-language suite and the browser suite; archive this change. All three passed locally on macOS arm64 before archiving, and CI ran them on Linux, macOS and Windows.

Package A notes: the tree lives in `crates/termite/src/accessibility/`
(`mod.rs` types and overrides, `derive.rs` mapping, `events.rs` diffing and
announcements, `text.rs` linear rendering, `session.rs` methods); tests in
`crates/termite/tests/accessibility.rs` with gallery snapshots under
`crates/termite/tests/snapshots/accessibility-gallery.*`; the replay fixture
is `tests/fixtures/accessibility.ndjson`; the protocol is ABI 1.140. Logs expose their newest line as the
value rather than visible rows, and Markdown viewers map to `document`
without heading children; both are left for E.

Package C notes: the protocol lives in `crates/termite/src/browser/mod.rs`
(shared by `BrowserHost` and `BrowserPage`), the mirror consumer in
`Session::mirror_accessibility` (`accessibility/session.rs`), the painter in
`browser/app.js` and `style.css`; protocol tests in
`crates/termite/tests/browser_accessibility.rs`, Chromium checks in
`tests/verify_browser.cjs` (`--accessibility-only` runs them alone, against
the `browser` example's `--accessibility` screen) and the playground check
in `tests/verify_wasm.cjs`. It changes the browser frame protocol only, so
there is no ABI bump and no replay fixture. Host preferences are recorded
(`Session::host_preferences`), not applied: following them belongs with the
opt-in `AccessibilityOptions` of B.1 and the language layers of E. The
painter also drops its own blink under the session flag (design section 1.1,
row 12).

Package E notes (E.1 to E.3): the Python layer is in
`bindings/python/termite_tui/app/_accessibility.py` (`Accessible`, the role
list and the typed widget keywords) with the properties on `Widget`
(`_widget.py`), `App.announce`, `App.reduced_motion`, `App.screen_reader` and
the `screen_reader` and `host_preferences` arguments of `run`, `run_async`
and `run_sync` (`_app.py`); the pilot helpers and
`assert_accessibility_snapshot` are in `termite_tui.testing` and on both app
pilots; tests in `tests/python/test_app_accessibility.py` (under mypy
--strict). The Go layer is `bindings/go/tui/accessibility.go` (node
overrides, typed queries, `WithScreenReader`, `WithReducedMotion`,
`WithHostPreferences`), `bindings/go/tui/ui/accessibility.go` (widget
options, setters, `App.Announce`, run options) and
`bindings/go/termitetest/accessibility.go` (`CheckAccessibility`), with
tests next to each. The C helpers are in `bindings/c/termite_authoring.h`,
wrapped by `bindings/cpp/termite_authoring.hpp` and
`bindings/lua/termite_authoring.lua`; tests in `tests/c/accessibility.c`,
`tests/c/accessibility.cpp` and `tests/lua/accessibility.lua`. The
`accessibility` example exists in C, C++, Lua, Python and Go, and
`tests/verify_accessibility.py` (a consumer suite) compares them headless
and drives them live. No protocol was added, so there is no ABI bump and no
new replay fixture; the six languages already replay
`accessibility.ndjson` and `screen-reader.ndjson`. Host preferences are
opt-in in both layers (decision 4). The layers measure the screen before
mounting, which painted an empty first frame and used up the screen-reader
outline, so the first outline now waits until the tree has content
(`crates/termite/src/accessibility/screen_reader.rs`).

## Open questions for the maintainer

1. The built-in `light` palette's `accent` (4.44:1) and `muted` (4.46:1) on `panel` fail WCAG AA, and `accent` on `panel` is the focused button. Fix them (changes default output and screenshots) or leave them and point users to `high-contrast-light`?
2. Default review keys: `ctrl+alt+r`, `ctrl+alt+s` and `ctrl+alt+n` may clash with desktop or terminal shortcuts. Keep them, choose others, or ship none and let apps bind them?
3. Plan a direct speech-server sink (speech-dispatcher over SSIP) for a later release, or rely on the user's screen reader only?
4. Should the Python and Go application layers follow host preferences (`TERMITE_ACCESSIBILITY`, browser media queries) by default, or stay opt-in like Rust?
5. Use `role="application"` on the browser screen element (keys reach the app, browse mode must be toggled by the user), or a `document`-style mirror with focusable elements?

Maintainer decisions (recorded in design section 9): (1) leave `light`
unchanged and point to `high-contrast-light`; (2) ship the proposed review
keys, rebindable; (3) no direct speech-server sink now; (4) Python and Go
stay opt-in like Rust; (5) `role="application"` on the browser screen as
designed.
