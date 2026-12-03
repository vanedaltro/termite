# Widget and style evidence for Milestone 6

This index records concrete case evidence toward the [pinned inventory](feature-inventory.md). Gallery step numbers refer to the checked-in [NDJSON fixture](../../../../tests/fixtures/gallery-content.ndjson). Its [verifier](../../../../tests/verify_workspace.py) checks expected replies and selected styled cells for each of the six staged APIs and compares their complete replies against Rust. The remaining checks column identifies limits on those assertions.

All six staged APIs passed the 204-step gallery locally on macOS 26.7 arm64, including the structural widget, Markdown, alignment, overflow, point drawing and tree assertions.

## Widget cases

All 42 names exported by the pinned `textual.widgets` are present in
the inventory. The widget guides also show behavior within those
families, including the progress bar's [gradient and status slots](#progress-bar-gradient-and-status).
[Pinned widget exports](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/__init__.py)

Every one of the 42 names exported by pinned `textual.widgets.__all__`
appears in the first column below. A catalog entry can link to a working
equivalent, a narrower existing behavior, or a proposed capability.
[Pinned widget exports](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/__init__.py#L52)

| Pinned names or behavior | Shared fixture evidence | Remaining checks |
| --- | --- | --- |
| Input and MaskedInput | Gallery 7–14 checks suggestions and password masking. [Field validation](../../../../tests/fixtures/field-validation.ndjson) checks range rules. [Input templates](../../../../tests/fixtures/input-template.ndjson) check formatted edits and [separator clicks and wide caret placement](../../../../tests/fixtures/input-template.ndjson#L71). [Validation events](../../../../tests/fixtures/field-validation-events.ndjson) check change, blur and submission. [Pattern validators](../../../../tests/fixtures/field-patterns.ndjson) check patterns and URLs. [Host validators](../../../../tests/fixtures/host-field-validation.ndjson) check app-defined rejection and revision isolation | Audit remaining template interactions and verify hosted profiles |
| TextArea | Gallery 121–144 checks Rust syntax colors, line numbers, edits, undo and redo, selection, copy and read-only behavior. The [editor syntax option](../../../../docs/dashboard-protocol.md#content-choice-controls-and-motion) offers built-in Rust and JSON lexical profiles. The [soft-wrap replay](../../../../tests/fixtures/editor-soft-wrap.ndjson) verifies that a narrow editor keeps its text, restores complete line numbers after resize, and maps pointer selections to the same document offsets. It also checks JSON string, literal and number colors before and after editing and verifies undo restores the source and selection. The [visual-column case](../../../../tests/fixtures/editor-soft-wrap.ndjson#L82) checks that unwrapped navigation, selection and Home use display cells across wide graphemes and short rows | Audit caller-registered syntax and tab-stop geometry |
| Markdown, MarkdownViewer and Markdown TOC | Gallery 102–112 checks heading data, heading navigation, link focus and activation. Gallery 194–195 checks static Markdown and strong emphasis. The [Markdown attribute replay](../../../../tests/fixtures/markdown-attributes.ndjson) checks italic, bold, strike, nested inline styles, a wrapped wide link, keyboard focus and activation, and contextual help | Verify the release install fixtures on the declared hosts |
| Log, RichLog and Pretty | [Log operations](../../../../tests/fixtures/log-operations.ndjson) check styled spans, wide glyphs, structured keys, batched entries and clear. [Wrapping](../../../../tests/fixtures/log-wrap.ndjson) verifies write-time widths, targets, tail following and resize. [Line limits](../../../../tests/fixtures/log-line-limit.ndjson) verify partial eviction and anchoring. [Formatted writes](../../../../tests/fixtures/log-text-format.ndjson) and [representation highlighting](../../../../tests/fixtures/log-repr-highlight.ndjson) check markup, escapes, links and built-in profiles. [Custom highlighting](../../../../tests/fixtures/log-highlight-rules.ndjson) verifies rule precedence and reconfiguration. [Renderable writes](../../../../tests/fixtures/log-renderable.ndjson) verify isolated rendering, styled cells, links and line eviction. [Per-write scrolling](../../../../tests/fixtures/log-write-scroll.ndjson) covers tail and preserve overrides. [Width controls](../../../../tests/fixtures/log-width-options.ndjson) verify measurement, expansion, shrinking, minima and explicit precedence. [Deferred writes](../../../../tests/fixtures/log-deferred-writes.ndjson) verify ordering, cancellation and isolated failure. [Animated scrolling](../../../../tests/fixtures/log-animated-scroll.ndjson) verifies motion, cancellation and reduced motion. [Log attributes](../../../../tests/fixtures/log-attributes.ndjson) checks formatting across span boundaries, deferred wrapping, eviction, wide glyph clipping, and resolved attributes on rendered entries. [Native log tests](../../../../crates/termite/tests/log_view.rs) verify deep scrolling and atomic failure | Rich integration is tracked in [portability](specs/portability-contract/spec.md) |
| Button | The installed [counter harness](../../../../tests/verify_foundation.py) checks keyboard focus, activation and styled frames. A pinned Textual click emitted one `Button.Pressed` event. The [button pointer replay](../../../../tests/fixtures/button-pointer.ndjson) checks focus, action delivery, disabled buttons and gesture cancellation, including modal transitions and overlays. | Verify hosted release installs. |
| Checkbox and Switch | [Installed gallery steps 145–154](../../../../tests/fixtures/gallery-content.ndjson#L145) check independent toggle actions and selected state | Verify hosted release installs |
| RadioButton and RadioSet | Gallery 155–159 checks exclusive selection of an enabled member | Review the [standalone and grouped interaction findings](#radio-buttons-and-radio-sets) and verify the proposed counterparts |
| Select | [Installed gallery steps 160–171](../../../../tests/fixtures/gallery-content.ndjson#L160) check open, disabled option traversal, selection and close. The [dismissal replay](../../../../tests/fixtures/select-dismissal.ndjson) checks Escape, Tab, programmatic and pointer focus transfer, committed-value retention and reflow. The [choice viewport replay](../../../../tests/fixtures/choice-viewport.ndjson) covers constrained inline options and pointer selection | Review the [floating overlay design](design.md#proposed-floating-select-menu) and verify hosted release installs |
| OptionList and SelectionList | The installed gallery checks [multi-selection](../../../../tests/fixtures/gallery-content.ndjson#L15) and [option activation](../../../../tests/fixtures/gallery-content.ndjson#L180). The [choice viewport replay](../../../../tests/fixtures/choice-viewport.ndjson) verifies keyboard reveal, two-row scrolling, click mapping, inert padding and first-line prompts | Implement attributed prompts and verify hosted release installs |
| ListItem, ListView and Ratatui List | Gallery 185–191 checks a list pane and activation by item key. [List viewport replay](../../../../tests/fixtures/list-viewport.ndjson) checks disabled items, keyboard reveal, resize, wheel panning, click mapping, reordered keys, and removal of a selected item | Verify the release install fixtures on the declared hosts |
| Tree and DirectoryTree | The installed gallery checks [directory requests, child expansion and failed provider results](../../../../tests/fixtures/gallery-content.ndjson#L38) and [plain-tree expansion, collapse and child visibility](../../../../tests/fixtures/gallery-content.ndjson#L196) | Verify hosted release installs |
| DataTable and Ratatui Table | Gallery 52–58 checks row selection and retained keys. [Data table replay](../../../../tests/fixtures/data-table.ndjson) checks selection, activation, pinned bands and scrolling. [Table labels](../../../../tests/fixtures/data-table-labels.ndjson) check labels and hidden cursor scrolling. [Styled cells](../../../../tests/fixtures/data-table-styles.ndjson) check span colors, clipping and reordering. [Row heights](../../../../tests/fixtures/data-table-heights.ndjson) check fixed and measured rows. [Header and stripes](../../../../tests/fixtures/data-table-header-and-stripes.ndjson) check keyed header clicks and striped multiline rows. [Sort and widths](../../../../tests/fixtures/data-table-sort.ndjson) checks stable numeric and text ordering, keyed selection, wide content, and shrinking columns. [Table text attributes](../../../../tests/fixtures/data-table-text-attributes.ndjson) checks wide and combining glyphs, automatic measurement, wrapping, cursor precedence, key-preserving sort, and clipped columns. | [Cursor navigation](../../../../tests/fixtures/data-table-cursor-navigation.ndjson) checks axis-specific movement, scrolling, and activation. [Cell geometry](../../../../tests/fixtures/data-table-cell-geometry.ndjson) verifies multiline headers, symmetric padding, and matching pointer targets. [Table hover](../../../../tests/fixtures/data-table-hover.ndjson) verifies cell, row and column highlights and keyboard suppression. [Cursor styling](../../../../tests/fixtures/data-table-cursor-style.ndjson) verifies custom color priorities. [Programmatic movement](../../../../tests/fixtures/data-table-cursor-movement.ndjson) verifies keyed cursor changes, immediate reveal, and event rules. [Click activation](../../../../tests/fixtures/data-table-click-activation.ndjson) checks supported cursor modes, pinned bands, hidden cursors and default behavior. [Animated reveal](../../../../tests/fixtures/data-table-animated-reveal.ndjson) verifies sampled scroll offsets, resize, replacement, interruption, and reduced motion. Audit remaining custom rendering equivalents |
| Tab, Tabs, TabPane, TabbedContent and Ratatui Tabs | Gallery 73–84 exercises a nested tab pane. [Chrome alignment steps 13–24](../../../../tests/fixtures/stylesheet-chrome-alignment.ndjson#L13) check centered labels and pointer hit regions. [Tab strip replay](../../../../tests/fixtures/tab-strip.ndjson) verifies a wide non-selecting divider, keyboard wrap and endpoints, active color, bold and underline, wide-label pointer hits, clipping, and body selection | Review the proposed separate animated track and active-tab reveal, and verify the release fixtures on the declared hosts |
| Collapsible and ContentSwitcher | The installed gallery checks [collapse, reopening, focus recovery and editor retention](../../../../tests/fixtures/gallery-content.ndjson#L73) and [pane switching](../../../../tests/fixtures/gallery-content.ndjson#L180) | Verify hosted release installs |
| Label, Static and Paragraph | Gallery 115–116 checks a static label following wrapped styled text. Gallery 194–195 checks end alignment and ellipsis. The [static content replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L47) checks keyed reflow after grow and shrink, automatic width and paint-only styles. The [paragraph replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L64) checks viewport cropping, wrapped-row offsets, alignment and visible span styles. [Document equivalent](../../../../docs/dashboard-protocol.md#describe-the-view) | Review optimal width expansion and verify hosted installs |
| Link | Gallery 2–6 checks styled text link activation. The [standalone-link replay](../../../../tests/fixtures/standalone-link.ndjson) checks focus, hover, underline, wide-cell link hits, and the URL returned on keyboard and pointer activation. The [transport PTY verifier](../../../../tests/verify_transport.py) checks styled OSC 8 runs and repainting after opt-out | Verify release fixtures on the declared hosts |
| Header and Footer | Gallery 72–84 checks the title and active footer hint. [Screen titles](../../../../tests/fixtures/screen-titles.ndjson), [header expansion](../../../../tests/fixtures/header-expansion.ndjson), and [header actions](../../../../tests/fixtures/header-action.ndjson) check modes, gestures, reflow and a command palette action. [Footer scrolling](../../../../tests/fixtures/footer-scroll.ndjson), [animation](../../../../tests/fixtures/footer-animation.ndjson), [presentation](../../../../tests/fixtures/footer-presentation.ndjson), and [groups](../../../../tests/fixtures/footer-groups.ndjson) cover wheel routing, resize, reduced motion, compact density, aliases, group labels and individual action targets. [Pinned palette](../../../../tests/fixtures/footer-palette.ndjson) covers hidden bindings, scope changes, alias handling, narrow widths and stable click targets while ordinary hints scroll | The [mounted header clock probe](#header-clock) identified live time, formatting, and slot geometry to cover. The [inline chrome probe](#header-and-footer-inline-style) tracks attributed titles and shortcut and description styles. |
| HelpPanel and KeyPanel | [Help panels](../../../../tests/fixtures/help-panels.ndjson) verify active scoped bindings and ancestor Markdown as focus changes, including modal suspension. [Intrinsic chrome](../../../../tests/fixtures/stylesheet-chrome-sizing.ndjson) verifies the width of the help content. | The [mounted KeyPanel probe](#key-panel-binding-tables) confirms namespace headings, grouped aliases, styled inline descriptions, and scrolling gaps. Review the [binding table design](design.md#proposed-key-and-help-binding-tables). |
| Tooltip | [Workspace overlay cases](../../../../tests/fixtures/workspace.ndjson#L38) verify explicit tooltip paint and screen-stack retention. The [tooltip hover probe](#tooltip-hover-behavior) covers the automatic lifecycle. | Review the [automatic tooltip design](design.md#proposed-automatic-hover-tooltips). |
| Toast and application notifications | The [workspace overlay replay](../../../../tests/fixtures/workspace.ndjson#L40) verifies an explicit rectangular notification overlay. | The [mounted toast probe](#application-notification-lifecycle) confirms timed expiry, click dismissal, application-level retention and stacked severity styling. Review the [notification design](design.md#proposed-timed-notifications). |
| Placeholder, Rule, Digits and Welcome | [Gallery steps 192–193](../../../../tests/fixtures/gallery-content.ndjson#L192) check muted placeholder, separator width, large digits and a title/subtitle pair. | The [structural widget probe](#rules-and-formatted-digits) found gaps in rule orientation and strokes, and in formatted and selectable digits. Review the [structural widget design](design.md#proposed-oriented-rules-and-formatted-digits). |
| ProgressBar, LoadingIndicator, Gauge and LineGauge | Gallery 66–69 and 174–175 checks determinate, phased, gauge and busy output. The [line gauge replay](../../../../tests/fixtures/chart-and-gauge.ndjson#L8) checks an adaptive track, formatted labels, segment symbols and styles, clamping and narrow widths | Review [automatic loading and cover behavior](#loading-indicator-and-component-cover) and verify hosted installs |
| BarChart, Bar, BarGroup, Sparkline, Chart, Axis and Dataset | Gallery 66–71 and 176–177 checks samples, clipped line plotting, axes, grouped bars and series colors. The [chart replay](../../../../tests/fixtures/chart-and-gauge.ndjson) checks named axes, colored dataset legend entries, clipped series and label suppression after resize. The [sparkline replay](../../../../tests/fixtures/sparkline-presentation.ndjson) checks direction, absent samples, styles, custom symbols and two-dimensional resize | The [Ratatui chart probe](#chart-axes-legends-and-datasets) confirms gaps in tick labels, legends, fractional points and area series. Review the [chart presentation design](design.md#proposed-chart-axes-legends-and-datasets) and verify the release installs. |
| Canvas, Shape, Points, Line, Rectangle, Circle, Map, Clear and Fill | Gallery 66–67 and 172–179 checks clipping and layering, clear and fill, rectangle, circle, mapped coordinates and Braille. Gallery 194–195 checks single and multiple points. The [marker replay](../../../../tests/fixtures/drawing-markers.ndjson) checks default dot, literal block, bar and custom glyphs, all eight Braille positions, same-cell replacement, clipping after resize and projected marks | Review the proposed raster for shared marker layers, two-color half-blocks and quadrant, sextant and octant patterns |
| Monthly and CalendarEventStore | Gallery 61–65 checks leap-day selection and featured-date styling. [Calendar events](../../../../tests/fixtures/calendar-events.ndjson) checks per-date styles, replacement and removal, retained selection, and events on another month. [Calendar presentation](../../../../tests/fixtures/calendar-presentation.ndjson) checks independently styled headers, adjacent-month dates, layered day and event styles, compact layout, pointer navigation, and supported date bounds. [Native calendar tests](../../../../crates/termite/tests/visuals.rs) check invalid-date rollback | Verify the release installs on the declared hosts |
| Logo, Mascot and Block | Custom drawing and cell-buffer paths provide building blocks for original artwork and framed content | Document the branded equivalents and verify the remaining titled border cases |

### Widget part styling

The Textual 8.2.8 export audit loaded all 42 public widget classes.
Twelve expose named component classes after excluding the shared
scrollbar parts. Several more compose public-facing internal parts
such as the footer shortcut, progress bar, and tab underline. The
table records functional equivalents and the cases still to deliver.
[Pinned exports](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/__init__.py#L52)

| Pinned component parts | Termite evidence and remaining scope |
| --- | --- |
| Input, MaskedInput and TextArea cursor, selection, placeholder, suggestion, gutter, cursor line and matching bracket | [Editor replays](../../../../tests/fixtures/editor-soft-wrap.ndjson) cover focus and selection paint, line numbers, syntax colors and resize. The [editor label probe](#editor-part-styling) identifies the independently configurable parts and matching state to add. |
| Checkbox, RadioButton and Switch button, label and slider | [Toggle replay](../../../../tests/fixtures/toggle-position.ndjson) covers indicator order and existing label display. [Widget parts](design.md#proposed-widget-part-styles) tracks independent indicator and slider paint. |
| OptionList and SelectionList options, separator, hover, disabled and selection indicators | [Choice viewport](../../../../tests/fixtures/choice-viewport.ndjson) and [paging](../../../../tests/fixtures/choice-paging.ndjson) cover state and routing. [Widget parts](design.md#proposed-widget-part-styles) tracks explicit separators and independently styled rows and indicators. |
| Tree and DirectoryTree cursor, guides, labels, files, folders, extensions and hidden entries | [Tree navigation](../../../../tests/fixtures/tree-navigation.ndjson) covers keyed navigation, branch state, and provider results. [Widget parts](design.md#proposed-widget-part-styles) tracks configurable guides and directory segment paint. |
| DataTable header, pinned bands, cursor, hover and stripes | [Table cursor style](../../../../tests/fixtures/data-table-cursor-style.ndjson), [hover](../../../../tests/fixtures/data-table-hover.ndjson), and [headers and stripes](../../../../tests/fixtures/data-table-header-and-stripes.ndjson) cover the corresponding paint bands. [Widget parts](design.md#proposed-widget-part-styles) tracks independent styles at band intersections. |
| Sparkline minimum and maximum colors, ProgressBar track and state, and loading cover | [Sparkline presentation](../../../../tests/fixtures/sparkline-presentation.ndjson) verifies per-sample paint. [Sparkline summaries](design.md#proposed-sparkline-bucket-summaries), [progress presentation](design.md#proposed-progress-bar-gradient-and-status), and [loading cover](design.md#proposed-loading-indicators-and-component-covers) track configurable bounds, gradients and status treatments. |
| Footer shortcut and description, KeyPanel subsections, tab track, and toast title | The [inline chrome](design.md#proposed-inline-header-and-footer-styles), [binding tables](design.md#proposed-key-and-help-binding-tables), [tab track](design.md#proposed-animated-tab-track-and-active-tab-reveal), and [notification](design.md#proposed-timed-notifications) designs cover these parts. |
| Markdown emphasis, inline code, and table header and lines | [Markdown attributes](../../../../tests/fixtures/markdown-attributes.ndjson) checks styled inline runs. [Widget parts](design.md#proposed-widget-part-styles) tracks configurable inline and table paint. |

### Editor part styling

A mounted Textual Input painted its placeholder in red while the
cursor kept its own style. A TextArea containing `f(a)` showed a
green active line and a blue matching close bracket when the caret
landed on the open bracket. Moving to the second line removed the
bracket highlight and moved the green background to the new active
line. Termite uses a shared selection and caret style and preserves
literal placeholder text, but the independently configurable regions
and matching-bracket paint are open. The native Termite replay accepted
the two nested part selector declarations and produced the identical
frame before and after the stylesheet change.

The pinned TextArea source decides both treatments without focus. It
highlights the cursor line whenever the widget has a usable cursor, so
an unfocused editable TextArea keeps it. It draws matched brackets only
when the selection start equals its end, whether or not the widget has
focus. Termite's `cursor-line` and `bracket-match` parts follow both
rules. [Cursor line](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L1454) · [Bracket match](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L1510)
[Pinned Input](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_input.py#L171) · [Pinned TextArea](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L197)

### Consecutive clicks and canceled gestures

A mounted Textual 8.2.8 app received timed mouse events through
`App.on_event`. The first three presses and releases at the same
screen cell generated click counts 1, 2, and 3. Moving the next click
one column on the same label reset the count to 1. A 600 ms interval
also reset it. The pinned app groups completed clicks by screen cell
and a 500 ms threshold, and does not use the button number as a chain
key. A press on the label released over another widget generated no
click, but the next valid click at the label continued the chain.

The Termite scenario requires a chain reset on cancellation and
binds the sequence to the same button and mounted target. Apply the
same-cell rule as well, so adjacent spots on one widget have
independent sequences. The existing Termite [button replay](../../../../tests/fixtures/button-pointer.ndjson)
verifies one action per completed left click and cancellation.
[Pinned click dispatch](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L4083)

### Screen maximize and restore

A mounted Textual 8.2.8 screen placed an edited input beside a peer
inside an eligible row, with an outside input and a footer. Direct
maximize selected the edited input, hid the outside input and peer,
and kept the footer at the screen edge. The input filled the screen
width and kept its configured three-row height. At 40 columns it
grew with the viewport while remaining focused. The ancestor form
maximized the eligible row and kept both children visible. The label
was rejected as ineligible.

Actual Tab input stayed on the maximized input in the direct case and
cycled between the peers in the ancestor case. After restore the
original arrangement returned at the new terminal size, Tab reached
the outside input, and the edited value remained intact.
[Pinned maximize and restore](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L931) · [Pinned focus restriction](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L853)

### Streamed Markdown and split inline markup

A mounted Textual 8.2.8 MarkdownViewer began with an overview and
twelve paragraphs. With its scroll offset at 3, a producer wrote
`**bo`, `ld** and [do`, the rest of the link, and a second heading in
separate writes. When the stream stopped, `bold` painted in bold and
`docs` exposed the action for the completed URL. Both headings
appeared in the table of contents, the original heading widget
was retained, and the scroll offset remained at 3. The existing
Termite path parses a replacement source and retains viewport state
by key. It still needs an append and finish path for successive writes.
[Pinned stream implementation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_markdown.py#L41)

### Cross-widget selection and copy

In a pinned Textual 8.2.8 screen, two labels wrapped at 12 columns.
The first began with bold `Alpha` followed by ` beta gamma`. Dragging
from the third character of that label to the fifth-cell boundary of
the second label selected `pha beta gamma\nDelt`. Copy produced the
same plain text. The soft wrap added no separator and the boundary
between nodes added one newline. The pinned screen's selection
traversal operates on selectable widgets between the endpoints.
Termite currently provides editor selection and copy within one widget.
[Pinned selection retrieval](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L963)

### Static content and paragraph viewports

Mounted Textual Label and Static controls were tested at four cells
wide. Updating `Hi` to `abc def` moved the following widget from row
1 to row 2. Restoring `Hi` moved it back to row 1. Termite's keyed
text update now remeasures stylesheet-dependent geometry. Its
replay also verifies horizontal sibling placement with automatic
width and preserves paint invalidation for a color-only stylesheet.
[Pinned Static update](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_static.py#L85) · [Static content replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L47)

Reloading `content-align` for a mounted two-line label formerly
painted into the original one-row allocation. The replay now verifies
remeasurement on reload and on entering and leaving a hover rule.
The second line and following sibling move together, and the pointer
hits the sibling at its new row.
[Content alignment replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L72)

A native probe of the pinned Paragraph and the shared Termite fixture
matched the visible rows for horizontal clipping, vertical offsets
and right-aligned wrapped text. In both engines, a seven-cell
paragraph containing two leading spaces followed by `abc def` took
two rows with indentation preserved. Ratatui's explicit
`Wrap { trim: true }` instead fit `abc def` on one row. A second pinned
probe confirmed that it preserves a blank hard line and keeps
`de fg` together when there is room for the whole word on the next
row. The Termite opt-in uses the same boundaries for those cases and
for the wide-glyph and continuation-gap fixtures. Termite consumes
leading breakable whitespace before fitting a row, so a long leading
run does not create an extra empty visual row.
[Pinned Paragraph](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/src/paragraph.rs) · [Paragraph viewport replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L64)

### Unwrapped editor resize

In the pinned Textual runtime, Shift+Left selected the final character
of an unwrapped document. Resizing the terminal from 16 × 7 to
5 × 3 preserved that selection and scrolled the caret into view.
Termite's unwrapped replay verifies the same visible-caret and
selection behavior, then pans the viewport, grows it to clamp the
offsets, shrinks it again, and resumes caret following with Right.
[Pinned TextArea](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py) · [Editor resize replay](../../../../tests/fixtures/editor-soft-wrap.ndjson#L120)

A Termite replay also shrinks the viewport with the caret on a
two-cell glyph. Both cells remain visible with the caret background,
and the document and byte cursor retain their original values.
[Wide caret replay](../../../../tests/fixtures/editor-soft-wrap.ndjson#L144)

### Radio buttons and radio sets

Headless probes of pinned Textual 8.2.8 exercised each control and its
change notifications.

| Case | Observed behavior |
| --- | --- |
| Standalone RadioButton starting unchecked | Space and Enter toggled true then false, emitting one button event per change. |
| Group initially unchecked with a disabled middle row | The cursor started on the first enabled row and the pressed index was absent. Down skipped to the last row and Right later wrapped to the first row. Cursor navigation left the pressed value unchanged. |
| Commit from the group cursor, then repeat Enter | The first commit emitted one group event containing the child and its index. The second kept the committed value without emitting another change. |
| Click an enabled member | The cursor and pressed value moved to that member. Group input emitted group events without exposing the underlying button events. |
| Compact group with two initially checked members | The first checked member stayed checked even though disabled, the second was cleared, and the cursor started on the first enabled row. Programmatically checking an enabled member committed it. Setting that member false restored its checked state without a second event. |

In the native Termite document replay, a one-item radio started checked;
explicitly supplying an empty selection caused a validation error. The
gallery radio group emits a committed choice on Down. The [radio interaction
design](design.md#proposed-standalone-radio-buttons-and-radio-sets) proposes
opt-in modes for both upstream behaviors. [Pinned RadioButton](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/widgets/radiobutton.md) · [Pinned RadioSet](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_radio_set.py)

### Tooltip hover behavior

The pinned screen showed a tooltip after a configured 120 ms delay
and inherited `Parent hint` when the hovered child had no content of
its own. A second child displayed `Own hint` instead. Updating that
child's tooltip while visible changed the text on the next draw.
Hovering elsewhere cleared the tooltip. The default delay in the
pinned app is 500 ms.

In a 34 × 10 viewport, a target at `(22, 9, 12, 1)` opened its tooltip
above it at `(14, 6, 15, 3)`. The tooltip itself was returned as the
top hit at the displayed surface origin. Termite exposes explicit
input-transparent tooltip overlays. A native replay showed a tooltip
over a checkbox, activated the underlying checkbox by pointer, and
observed the tooltip disappear when its owner unmounted. The
[automatic design](design.md#proposed-automatic-hover-tooltips)
keeps that input policy and adds the hover lifecycle.

An explicit tooltip covering a header action preserves the action hit.
A notification covering a wide link preserves the hit at both cells.
A popover painted over the same link removes the covered targets until
it is dismissed. The terminal check confines OSC 8 output to the
uncovered link glyph. [Header action replay](../../../../tests/fixtures/header-action.ndjson#L74) · [Wide link replay](../../../../tests/fixtures/standalone-link.ndjson#L29) · [Terminal verifier](../../../../tests/verify_transport.py)
[Pinned tooltip handler](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L1564) · [Pinned tooltip widget](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tooltip.py)

### Rules and formatted digits

In a mounted Textual 8.2.8 app, a vertical dashed rule occupied one
column and six rows with two columns of margin per side. Changing
the style to blank kept its bounds and painted spaces. Switching the
same node to a horizontal double rule gave it a single row and
painted the double stroke in its allocated width. Pinned source
defines horizontal and vertical variants of ASCII, dashed, double,
heavy, solid, and thick strokes, and three blank aliases.

The mounted Digits widget rendered `0012.5%` across three rows,
preserving leading zeros, the decimal mark and the literal suffix.
Selection returned the complete source. A bold stylesheet changed
the stroke glyphs and retained the measured width. Replacing the
source with `+7界` remeasured the same widget from 17 cells to seven.
Its auto-width measurement counted the wide fallback as one cell
and its glyph was clipped.

Termite currently paints a horizontal solid separator and accepts
signed `i64` values for Digits. A native replay rendered `-42` with
Termite's glyph set and rejected the formatted string as an invalid
integer value. Placeholder and Welcome are documented equivalents
for the muted panel and title/subtitle tile.
[Pinned Rule](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_rule.py) ·
[Pinned Digits](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_digits.py) ·
[Termite structural widgets](../../../../docs/dashboard-protocol.md#L839)

### Widget label markup

A mounted Textual 8.2.8 probe showed that Button, Label, Static,
OptionList, Tree and Tab each interpret inline markup in their text or
label. The composed frame showed italic paint on the marked run and
plain paint on the adjacent run for all six.
[Pinned Button](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_button.py) ·
[Pinned OptionList](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_option_list.py) ·
[Pinned Tree](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tree.py) ·
[Pinned tabs](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tabs.py)

Clicking the continuation cell of a wide styled glyph preserved
ordinary button activation, option selection and tree selection.
Changing the mounted button's label replaced its italic text with
underlined text on the same component. In a second probe, an explicit
inline click action on that wide glyph ran before the enclosing button,
option, tree or tab action. Selecting the previously inactive tab
activated its pane. A disabled button ran neither action. In an
enabled OptionList, the explicit inline action on a disabled option
still ran while option selection was suppressed.

Termite's native scene replay submitted the same marked wide text in
a label, button, option, tree entry and tab caption. Those fields
showed the bracketed markup as literal text. An explicit markup node
showed the wide text without markup tokens and applied italic only to
the marked run. Attributed markup is available for standalone content.
The [styled-label design](design.md#proposed-styled-widget-labels)
adds attributed control labels with shared measurement and keeps
inline and enclosing actions observable.
[Termite scene structure](../../../../crates/termite/src/document.rs) ·
[Styled content replay](../../../../tests/fixtures/inline-text-attributes.ndjson)

The mounted Select kept the same italic wide glyph in its closed value
and open option row. Moving to an underlined option and committing it
replaced the preview's attributes and closed the menu. Clearing the value
and replacing the prompt showed the new underlined prompt in the closed
preview. The pinned popup displayed the blank option's prompt markup
literally. Current Termite uses a fixed `Choose` prompt and displays
bracketed option labels literally in both presentations.
[Pinned Select value handling](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_select.py#L600) · [Termite choice painter](../../../../crates/termite/src/choice.rs)

The mounted SelectionList displayed the first line of a multiline
prompt. Clicking the continuation of its italic wide glyph toggled that
item and preserved the italic run. The Termite replay now verifies that
first-line measurement, paint, and row targeting agree across two
items, including a click on the wide glyph's continuation cell.
[Pinned Selection prompt](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_selection_list.py#L57) · [Termite replay](../../../../tests/fixtures/choice-viewport.ndjson#L80)

### Toggle labels and indicator order

A mounted Textual 8.2.8 Checkbox and RadioButton placed the indicator
after the first line of a multiline label when configured with
`button_first=False`. Trailing label spaces were removed and the
marked wide glyph retained italic styling. Clicking the glyph and
pressing Space both changed the control's value. A Collapsible title
also preserved inline italic markup. Input placeholders and standalone
Link text displayed the same markup brackets literally.

Termite's optional trailing indicator covers checkbox and radio
geometry and activation. Its replay verifies a tab in the label,
intrinsic width, keyboard and pointer activation, disabled rows and
a keyed update with a wide label. Attributed toggle and Collapsible
labels remain part of the [styled widget label design](design.md#proposed-styled-widget-labels).
[Pinned toggle renderer](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_toggle_button.py#L181) · [Shared replay](../../../../tests/fixtures/toggle-position.ndjson)

### Collapsible title and symbols

A mounted Textual 8.2.8 Collapsible rendered `界+ Original` while
closed and `− Original` after a click. Updating the title while open
rendered `− Updated` and preserved the open state. Enter closed it
and restored the custom wide prefix. Termite's replay checks the
same paint and state transitions, clicks on wide continuation cells,
resize clipping, optional prefixes, and programmatic activation.
[Pinned Collapsible guide](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/widgets/collapsible.md) · [Shared replay](../../../../tests/fixtures/collapsible-symbols.ndjson)

### Multiline tab and disclosure captions

In a mounted Textual 8.2.8 app, a tab labeled `A\nHidden long line`
painted `A` in a one-row slot. The slot was 18 cells wide, including
padding, because the second line contributed to its width. In the same
app, a collapsible title labeled `First\nSecond` occupied two rows.
A primary click on the second title row expanded the body and moved
the following label down.
[Pinned Tab](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tabs.py#L95) · [Pinned CollapsibleTitle](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_collapsible.py#L18)

Termite's plain captions reserve one row and measure their first line.
The tab replay checks that an LF in the first caption preserves the
divider and later caption's hit cells. The disclosure replay checks a
CRLF caption and a keyed LF title replacement with the existing content
origin and open state. All six staged APIs matched the 38 tab and
24 disclosure checkpoints. The [styled label design](design.md#proposed-styled-widget-labels)
tracks opt-in measurement and routing for the pinned behavior.
[Tab replay](../../../../tests/fixtures/tab-strip.ndjson) · [Disclosure replay](../../../../tests/fixtures/collapsible-symbols.ndjson)

### Empty ContentSwitcher selection

A mounted Textual 8.2.8 ContentSwitcher with no initial ID showed no
child. Setting `current` to a child's ID revealed it, and setting it
back to `None` hid it. Adding an unselected child kept the switcher
empty. Revealing the first input again restored its edited value.
Termite's opt-in empty switcher uses the same visibility and
retention outcomes. The existing default selects the first item.
[Pinned ContentSwitcher implementation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_content_switcher.py) · [Shared replay](../../../../tests/fixtures/switcher-empty.ndjson)

### Aligned reveal and scroll motion

A mounted Textual 8.2.8 scroll region had six visible rows and
a two-row target starting at content row 10. Nearest reveal
stopped at offset 6, centered reveal at 8, and top alignment
at 10. A separate linear scroll to offset 16 produced an
intermediate offset and called the completion callback once.
[Pinned reveal](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L3525) · [Pinned scroll timing](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L2859)

Termite's `reveal_component` reached the same nearest-edge offset.
Explicit `scroll_to` requests at offsets 8 and 10 produced the same
centered and leading-edge frames. The current general scroll API
requires callers to calculate those offsets and moves immediately.
All six staged APIs passed the 44 scroll-region checkpoints.
The [aligned reveal and motion design](design.md#proposed-aligned-reveal-and-scroll-motion)
tracks the missing calculation and timing. Existing widget-specific
animations cover [table reveal](../../../../tests/fixtures/data-table-animated-reveal.ndjson),
[log tail following](../../../../tests/fixtures/log-animated-scroll.ndjson),
and [footer wheel movement](../../../../tests/fixtures/footer-animation.ndjson).
[Shared scroll replay](../../../../tests/fixtures/scroll-regions.ndjson#L32)

In a second Textual 8.2.8 probe, the target was below a three-row
locked inner viewport. Ordinary reveal returned false and both owners
stayed at offset 0. Forced reveal moved the inner viewport to offset 4
and left the outer at 0. The corresponding Termite replay initially
moved the outer owner during ordinary reveal. Reveal now carries the
inner viewport's visible slice outward, while preserving the promoted
screen clip for raised descendants.
All 58 scroll-region checkpoints passed across the six staged APIs.
The overlay and named-layer replays and local Chromium suite passed
on the same runtime.
[Nested reveal regression](../../../../tests/fixtures/scroll-regions.ndjson#L45)

### Collection viewport height

A mounted Textual tree with six leaves and two visible rows showed
`E` and `F` after moving the cursor to the final leaf. Termite formerly
selected the final leaf and kept painting the first two. The shared
tree replay now checks keyboard reveal after shrinking, wheel offsets,
keyed retention, clicks in the panned view and clamping when viewport
height increases.
[Pinned cursor movement](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tree.py#L1471) · [Tree viewport replay](../../../../tests/fixtures/scroll-policy.ndjson#L98)

A separate two-row Textual Log showed its latest line after appending
six lines with tail following enabled. Termite formerly painted lines 0
and 1 and reported offset 0 when a six-row log was allocated two rows.
The replay now checks that it paints the final two lines. Additional
steps exercise wheel movement, explicit offsets, a per-write hold,
viewport changes during an explicit animated tail reveal, and queued
wrapped and plain writes applied to a two-row viewport.
[Log viewport replay](../../../../tests/fixtures/log-animated-scroll.ndjson#L43)

### Structured list item content

A mounted Textual 8.2.8 ListView used a ListItem containing two Label
children. At 36 columns the item took two rows, the title painted in
bold red over the highlighted item's background, and the detail used
its own underline style. Down skipped the disabled second item and
Enter activated the third. Clicking the first item's detail activated
that enclosing item and left keyboard focus on the list. At 16 columns
the detail wrapped, increasing the first item's height to three rows.
[Pinned ListItem](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_list_item.py) · [Pinned ListView](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_list_view.py)

Termite's current list choice accepts a flat label and rejects a
`children` field on the item. The probe also found that a newline in
that label could displace the next painted item without moving its
pointer target. The list replay now checks a CRLF label beside a
disabled item and verifies that paint, highlight and activation agree.
The Select replay covers the same first-line rule in the closed preview
and open menu. The [structured list design](design.md#proposed-structured-list-items)
tracks the separate retained-child and measured-height work.
[List regression](../../../../tests/fixtures/list-viewport.ndjson#L40) · [Select replay](../../../../tests/fixtures/select-dismissal.ndjson#L3)

All six staged consumers passed the 46 list and 55 Select checkpoints.
Chromium verified that an option's second label line leaves the next
option at its expected cell and that paging still moves the highlight.
[Chromium verifier](../../../../tests/verify_browser.cjs)

### Tree branch navigation and sibling expansion

A mounted Textual 8.2.8 Tree with three allocated rows moved two
visible nodes on Page Down. Starting at the first child of branch A,
Shift+Down highlighted its sibling and Shift+Right jumped to branch
B. Space expanded B. Shift+Down from the final sibling returned
the highlight to the root when there was no next branch. Shift+Left
selects the parent and Shift+Up selects the preceding sibling or
the parent. The Termite replay checks these keys, recalculates the
page size after resize, and exercises the directory result ticket.

A mounted tree also rendered the first line of a multiline label and
kept the following entry on the next row. Clicking that row selected
the following entry. The Termite replay exercises a CRLF label and a
multiline directory error, then checks paint and pointer selection on
the next row.
[Pinned label processing](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tree.py#L852) · [Tree row replay](../../../../tests/fixtures/tree-navigation.ndjson#L89)

The pinned Shift+Space action expanded two collapsed sibling
branches together and collapsed both on the next press, keeping
the cursor on A. That bulk operation remains tracked separately
because a DirectoryTree may need multiple provider tickets.
[Pinned tree actions](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_tree.py#L1487) · [Shared tree replay](../../../../tests/fixtures/tree-navigation.ndjson)

### OptionList and SelectionList paging

A mounted Textual 8.2.8 OptionList and SelectionList each used three
visible rows over nine options, with items 1, 5 and 9 disabled. Starting
at Home, Page Down highlighted item 6 and Page Up highlighted item 3.
A second Page Up left no highlight because there was no enabled row
at or before the target. Page Down from no highlight moved to item 8.
At the bottom boundary, Page Down cleared the highlight and Down
restored the first enabled item. The SelectionList kept its selected
value throughout. The Termite replay also checks a two-row viewport,
keyed replacement and a repeated End key inside a scroll region.
[Pinned OptionList bindings](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_option_list.py#L112) · [Shared paging replay](../../../../tests/fixtures/choice-paging.ndjson)

### Horizontal log wheel routing

A mounted five-cell Textual Log and RichLog inside a horizontal
scroller handed Shift-wheel to the parent when the text fit. An
eight-cell line moved each log to column 3, and the next Shift-wheel
reached the parent. The pinned animated horizontal-wheel handler also
stopped at column 3. At that edge it kept the event inside both logs.
Termite applies its documented unused-axis handoff to normalized
horizontal wheel input, including one axis of a diagonal event. The
replay verifies the wide-glyph extent, the rendered suffix, the parent
offset, preservation of the log's tail hold, and explicit horizontal
cropping.
[Pinned handlers](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L4777) · [Log wheel replay](../../../../tests/fixtures/scroll-policy.ndjson#L128)

### Field completion providers

A mounted Textual input requested completions for `a` and then `ab`
from a controlled asynchronous provider. The response for `ab`
painted `out` as a suffix while the stored value stayed `ab`. The
later response for `a` left that preview intact. Right accepted the
current completion `about`. Repeating a positive lookup and repeating
a cached miss reused their results. A case-insensitive list offered
the first match, `Alpha`, for `al`, and acceptance used the canonical
spelling.

Termite exposes ordered static matches and applies a selected
suggestion by index. The shared replay now checks that applying a
wide suggestion in a four-column field reveals the caret and that
undo restores the original value. The asynchronous provider and
inline preview remain in the proposed design.
[Pinned suggester](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/suggester.py#L26) · [Suggestion replay](../../../../tests/fixtures/editor-pointer-selection.ndjson#L46) · [Proposed provider design](design.md#proposed-field-completion-providers)

### Masked input placeholders

The pinned Textual field used template `99-99;_`, value `12-`, and
placeholder `ab-cd`. It displayed `12-cd`. Clicking the last unfilled
slot or pressing Right kept the cursor at the end of `12-`.
Typing `8` produced the value `12-8` and displayed `12-8d`.
Changing the placeholder to the shorter `XY` repainted the field as
`12-8_` while keeping the value and cursor.

Termite displays its template blank marker at those empty positions.
Its [shared replay](../../../../tests/fixtures/input-template.ndjson#L88)
checks the same trailing-slot edit behavior. It also checks that
an enabled line-number setting does not offset clicks in a template
field, whose painted bounds start at the first text cell.
[Pinned placeholder update](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_masked_input.py#L520) · [Proposed mapping](design.md#proposed-template-placeholders)

### Masked input group commands

In the pinned Textual field `12-34-56`, Ctrl+Left moved from offset 8
through 6, 3, and 0. Ctrl+Right followed those boundaries in reverse.
The shifted variants moved between the same boundaries and left
a collapsed selection in the mounted probe. Ctrl+W at offset 6 cleared the
middle two slots. Ctrl+Backspace and Alt+Backspace at offset 3 cleared
the same two slots. In every deletion case the stored value was
`12-  -56` and the display was `12-__-56`. Ctrl+Delete left that field
unchanged.

Termite's native replay left the value and cursor unchanged for the
group shortcuts. The [single-slot case](../../../../tests/fixtures/input-template.ndjson#L105)
checks that deleting one editable value keeps its separators and later
slots, triggers incomplete-template validation, and restores the value
and caret together on undo.
[Pinned binding map](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_input.py#L83) · [Pinned masked actions](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_masked_input.py#L632) · [Proposed group commands](design.md#proposed-template-group-commands)

### Canvas subcell occupancy and color

A one-cell canvas probe on pinned Ratatui drew red in the upper left
and blue in the lower right of the same cell. Quadrant, Sextant,
Braille and Octant kept both occupied positions as `▚`, `🬟`, `⢁`
and `𜵱`, respectively, with the latest blue foreground. HalfBlock
encoded red above blue as `▀` with red foreground and blue
background. Overpainting the lower half alone produced `▄` with the
new blue foreground. Two blue halves produced `█` with both colors
blue. A blue dot on a later layer over a red block kept the red
background.
[Pinned canvas raster](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/src/canvas.rs)

### Chart axes, legends and datasets

A standalone Rust probe rendered Ratatui 0.30.2 into cell buffers with
the published `ratatui-widgets` 0.3.2 chart source. The source matched
the inventory commit. Ratatui stayed outside Termite's dependency graph.

| Case | Observed behavior |
| --- | --- |
| Place styled ticks and titles around a 32 × 12 chart | The X ticks read `lo`, `mid`, and `hi` below the plot. The Y ticks read `high` above `low` in a left gutter. Ratatui draws axes when the corresponding tick list is present and places short titles inside the plot. |
| Render one named series and one unnamed series with the bottom-right legend | Both series plotted. The legend showed only the named series, inside a box. Setting the legend width limit to zero suppressed the box. The source exposes eight positions, explicit disablement and independent width and height limits. |
| Set the legend name to blue and the dataset to bold red | The plotted point was red without bold. The name in the legend was bold red. |
| Compare line and area using fractional points and a fill baseline of −0.5 in an 11 × 9 plot | The line used 11 marker cells and the area used 49. Both used the same axis bounds and point positions. |

Termite passed the 33 existing chart and gauge assertions on the native
replay. Its chart accepts integer bounds and points, axis captions, a
single-row legend, and line, scatter and bar series. Direct requests for
fractional points, area series, tick labels and legend placement were
rejected by the current document shape. The [proposed presentation](design.md#proposed-chart-axes-legends-and-datasets)
adds these behaviors while retaining existing chart requests.
[Pinned chart source](https://github.com/ratatui/ratatui/blob/e665c36cb14752a61cd777fbd06dbef8474f2add/ratatui-widgets/src/chart.rs) · [Termite chart source](../../../../crates/termite/src/chart.rs)

### Header and footer inline style

A mounted Textual 8.2.8 header displayed brackets in the default
title literally and dimmed the subtitle. Overriding the title
formatter returned a green bold title and an underlined subtitle.
The same run styled FooterKey's shortcut and description separately,
using bold red text and one cell of padding on the shortcut and
green underlined text and two cells of padding on the description.
The one-row hint for `Run\nDetails` displayed `Run`, and `Stop`
remained visible in the next hint.
[Pinned title formatter](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L1039) · [Pinned FooterKey](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_footer.py#L32)

Termite's plain header and compact shortcut style are covered by
the [title](../../../../tests/fixtures/screen-titles.ndjson) and
[footer presentation](../../../../tests/fixtures/footer-presentation.ndjson)
replays. A description used to push later hints to another line and
hide their action targets. The compact and regular footer replays
now exercise CRLF and LF descriptions and verify subsequent hits,
width measurement and horizontal scroll limits. All six staged APIs
matched the 48 presentation and 54 scroll checkpoints, along with the
existing footer group, palette and help-panel replays. The [inline chrome design](design.md#proposed-inline-header-and-footer-styles)
tracks configurable title spans and independent shortcut paint and padding.
[Regular footer replay](../../../../tests/fixtures/footer-scroll.ndjson)

### Header clock

Mounted Textual 8.2.8 probes used a controlled local wall time. In a
40-column header, the icon occupied columns 0–7, the title occupied
columns 8–29, and the right slot occupied columns 30–39. A hidden clock
left the same right slot blank. The composed frame retained `23:59:59`
until the scheduled refresh and then displayed `00:00:00`. Its long
title ended in an ellipsis. A format change
from `%H:%M:%S` to `%I:%M` showed `12:00`. Clicking the clock area
expanded the header and its right slot to three rows. At 14 columns,
the title collapsed to zero width and the right slot began at column 4,
overlapping the icon's allocated region. The clock took the hit at
columns 4–7 and painted on the middle row.

Termite supports a custom leading action, the title and subtitle,
and compact and tall headers. The header configuration has no clock
format or reserved right slot. The [proposed clock design](design.md#proposed-header-clock)
defines the wall-time and replay contract.
[Pinned Header source](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_header.py) ·
[Termite Header options](../../../../crates/termite/src/chrome.rs)

### Key panel binding tables

Mounted probes ran Textual 8.2.8 with Rich 14.2.0. The generated binding
table was inspected in both the standalone KeyPanel and the one nested in
HelpPanel.

| Case | Observed behavior |
| --- | --- |
| Focus the editor, with named ancestor and app namespaces | Both panels showed the editor, ancestor and app headings in context order. The same action name registered in those three namespaces produced separate rows. |
| Register three editor aliases for one action, with displays `X`, `X`, `Y` | Both panels showed one `X Y` row. The first alias supplied its bold description and dim inline tooltip. Later aliases' descriptions and tooltips were absent. |
| Register an ordinary tooltip-only binding with `show=False`, a system binding, and actions checked as `None` and `False` | The tooltip-only row appeared. The system row and the `False` action were absent. The `None` action remained listed with its tooltip. A key shadowed by the editor became visible from the app after focus moved to the viewer. |
| Give a focused widget and the app the same key, then change the focused action's availability | With `None`, discovery kept the focused binding while a key press invoked the app fallback. With `False`, both discovery and dispatch chose the fallback. With `True`, the focused binding won both. |
| Put a screen-priority binding between two winning bindings from the focused namespace | The order was `Focus`, first row, `Screen`, priority row, `Focus`, third row. The heading followed consecutive namespace runs. |
| Wheel over a panel with 28 rows of available scroll in an eight-row terminal | One down event moved the offset from zero to two while focus remained on the active widget. |

At `15cc96b`, Termite's native help replay showed one line per labeled
winning shortcut in both panels. It switched from `k Edit` to `k General`
as focus moved and kept the suspended screen's help visible beneath the
modal. The current renderer takes flat hints without owner identity or
binding tooltip metadata and clips at the allotted height.
[Pinned table rendering](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_key_panel.py) ·
[Active binding resolution](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L458) ·
[Termite panel renderer](../../../../crates/termite/src/chrome.rs) ·
[Native replay](../../../../tests/fixtures/help-panels.ndjson)

### Application notification lifecycle

Textual 8.2.8 mounted two titled notifications of different severities.
In a 64 × 18 terminal both occupied 31 columns near the lower-right
edge, with the newer notification five rows below the first. Both
remained available after opening and closing a modal. Clicking a
marked action in the newer notification dispatched that action and
dismissed its toast, without activating the button behind it or
moving keyboard focus.

A notification with a 200 ms timeout disappeared while the earlier
four-second notification remained. Clearing notifications removed the
remaining toast. After resizing to a 30 × 9 viewport and adding six
titled notifications, the composed frame displayed the newest titles,
`N4` and `N5`. The default timeout is five seconds.

Termite's explicit notification overlay remained present after
25 seconds of virtual time. A click in its rectangle activated
the underlying button. The [timed notification design](design.md#proposed-timed-notifications)
adds a separate managed presentation for the pinned lifecycle.
[Pinned app notification API](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L4621) ·
[Pinned toast behavior](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_toast.py) ·
[Termite overlay contract](../../../../crates/termite/src/overlay.rs)

### Sparkline bucket summaries

A mounted Textual 8.2.8 Sparkline summarized
`[1, 2, 2, 0, 4, 0, 4, 1, 8, 2, 8, 5]` at two widths. The default
maximum, arithmetic mean, and minimum reducers produced distinct
bars. All reducers used the full source extent for scaling.

| Reducer | Three visible columns | Four visible columns |
| --- | --- | --- |
| Maximum | `▂▄█` | `▂▄██` |
| Mean | `▂▂▆` | `▂▂▄▅` |
| Minimum | `▁▁▂` | `▁▁▁▂` |

An empty series painted the minimum bar across the width. A singleton
painted full-height bars across the width. With the same twelve values
and three columns, Termite's legacy replay painted `▁█▄` from the tail
and its enhanced presentation painted `▁▂▂` from the first three
samples. The existing sample-window modes remain available. The
optional bucket presentation is tracked in the [implementation tasks](tasks.md).
[Pinned Sparkline guide](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/widgets/sparkline.md) · [Pinned renderer](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/renderables/sparkline.py)

### Progress bar gradient and status

A mounted Textual 8.2.8 probe used a ten-cell bar, progress of 4.5 out
of 8 and a red-to-blue gradient. The first five cells and the partial
sixth cell each used a different gradient color even with a green CSS
fill. The unfilled cells kept the CSS track color. The independent
percentage and ETA columns showed `56%` and `--:--:--`. A percentage-only
bar mounted only its percentage column and displayed `25%`. A missing
total displayed `--%`. Setting the total to zero displayed `100%`.
[Pinned ProgressBar guide](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/widgets/progress_bar.md) · [Pinned implementation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_progress_bar.py)

Termite's existing progress scene accepts integer totals and positions,
a caller-supplied phase, and built-in bar, gauge, inline and busy
displays. Its thin line gauge supplies separate filled and unfilled
styles. The progress scene still needs the optional gradient,
fractional cells, independent percentage and ETA slots, and an
explicit distinction between a missing total and a zero total.

### Loading indicator and component cover

Headless probes of pinned Textual 8.2.8 exercised the reactive
`loading` flag.

| Case | Observed behavior |
| --- | --- |
| Cover an 18 × 4 scroll container with a previously focused child button | The cover took the original 18 × 4 rectangle and its sibling kept its rectangle. The cover intercepted clicks. Enter still activated the focused child and Tab moved to the outside button. |
| Cover the focused button itself | Enter was suppressed. |
| Hit-test the scrollbar column before, during and after loading | The targets were the scrollbar, the loading indicator, and the restored scrollbar. |
| Clear the scroll container's cover | The container returned to its original rectangle, its scrollbar was available again, the editor retained the same instance and value, and the restored button accepted clicks. |
| Switch from animation level `none` to `basic` | The default cover rendered `Loading...` with animation disabled. Basic mode rendered five dots with per-dot styles that changed over time. |
| Set loading before mount and override the loading widget | The custom static content appeared at mount. Its cover resized from 24 × 3 to 12 × 3 and clearing the flag revealed the original content. |

Termite currently provides a caller-phased busy indicator and
explicit-rectangle popovers. The [proposed cover design](design.md#proposed-loading-indicators-and-component-covers)
adds automatic motion and owner-relative covers, with subtree input
blocking as an explicit Termite behavior. [Pinned widget loading API](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L1044) · [Pinned indicator rendering](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_loading_indicator.py)

## Stylesheet declaration reconciliation

At `929c9fa`, a Rust dashboard replay submitted an `initial` declaration
for every property exposed by the pinned Textual `StylesBuilder`. Termite
accepted 96 of 103 names, including all 65 properties with dedicated
style documentation pages. The reset probe establishes name recognition.
Behavior is verified by the individual cases in the next section.
[Pinned declaration handlers](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/css/_styles_builder.py) · [Pinned style pages](https://github.com/Textualize/textual/tree/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/styles)

The pinned Textual parser accepted the concrete values below. The initial
Termite probe returned an invalid-declaration diagnostic for each.

| Declaration or value | Observed upstream behavior | Termite evidence and remaining release work |
| --- | --- | --- |
| `constrain: inside inflect`, `constrain-x: inside`, `constrain-y: inflect` | The [constraint cases](#screen-overlays-and-placement-constraints) cover mixed axes, margins, negative offsets and oversized boxes. The shorthand resolved both axes. The pinned parser stored the longhands under literal keys while resolved axes stayed at `none`. | The [placement replay](../../../../tests/fixtures/stylesheet-constraints.ndjson) verifies both axes, cascade, reset, ancestor clipping, and modal bounds through all six staged APIs. |
| `expand: optimal` | [Mounted probes](#optimal-width-expansion) distinguish auto-width contribution from final allocation, including nested flow and grid tracks. | The [width expansion replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L106) verifies both policies through all six staged APIs. |
| `line-pad: 2` | The [mounted probe](#stylesheet-line-padding) verifies wrapping, intrinsic width, alignment and differences between measurement and paint. | The [line-padding replay](../../../../tests/fixtures/stylesheet-line-padding.ndjson) verifies intrinsic sizing, wrap modes, alignment, focused captions, and link coordinates in all six staged APIs. |
| `overlay: screen` | An [ordinary button](#screen-overlays-and-placement-constraints) escaped its scroll clip, tracked its parent while scrolling and received pointer hits outside the parent. [Select geometry](release-audit.md#pinned-select-overlay-geometry) covers a separate menu case. | The [screen overlay replay](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson) verifies those behaviors across staged APIs, including modal clip and capture cleanup. |
| `transition: opacity 200ms linear 50ms` | [Mounted transitions](#stylesheet-triggered-transitions) verify class-triggered opacity, width, color, delay, reversal and reduced motion. | [Explicit transitions](../../../../tests/fixtures/transport.ndjson) and [native motion tests](../../../../crates/termite/tests/motion.rs) verify the clock and targets. Review the [stylesheet transition design](design.md#proposed-stylesheet-transitions). |
| `layout: stream` | [Mounted probes](#stylesheet-stream-layout) verify full-width content-sized rows, fixed height bounds, layers, resizing and append. | [Stream replay](../../../../tests/fixtures/stylesheet-stream.ndjson) verifies the Termite placements, scrolling, focus and pointer routing through all six staged APIs. |

### Stylesheet-triggered transitions

A pinned mounted label used one-second linear transitions on
opacity, width and background. The probe controlled the animator's
clock and sampled both styles and mounted width. The existing Termite
stylesheet replay rejected the transition declaration at its source offset.

| Observation | Opacity | Width | Background red |
| --- | --- | --- | --- |
| Before and immediately after adding a class | 1.0 | 4 | 0 |
| 250 ms after adding the class | 0.8 | 5 | 63 |
| Immediately after removing the class at that sample | 0.8 | 5 | 63 |
| 500 ms into the reverse | 0.9 | 4 | 31 |
| End of the reverse | 1.0 | 4 | 0 |
| First tick with animation disabled, after adding the class again | 0.2 | 8 | 255 |

A separate 200 ms delay held opacity at 1 before the scheduled start
and settled at 0.2. The stylesheet parser accepted
`transition: text-wrap 100ms linear`, but applying nowrap changed
immediately. The animation lookup used the internal name
`text_wrap` while the parser kept the hyphenated name. A transition
on `position` reached the animator and raised `AnimationError` for the
discrete target `absolute`. The pinned easing table contains 33 names.
[Pinned transition parser](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/css/_styles_builder.py#L865) · [Pinned cascade integration](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/css/stylesheet.py#L636) · [Pinned easing table](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/_easing.py#L94)

### Optimal width expansion

Pinned Textual was mounted in a 20 × 12 viewport. The table records
outer widths under explicit greedy and optimal values on the measured
child. In multi-child probes, dimensions are in authored order.

| Layout and child sizing | Greedy width | Optimal width |
| --- | --- | --- |
| Auto-width column, one `1fr` child with three cells of text | Parent 20, child 20 | Parent 3, child 3 |
| Auto-width column with another auto-width column around the same child | Parent 20, inner 20, child 20 | Parent 3, inner 3, child 3 |
| Auto-width column, fractional child with five-to-nine-cell bounds, horizontal margin 3 and padding 2 | Parent 20, child 9 | Parent 8, child 5 |
| Definite 12-cell parent, `1fr` child | Parent 12, child 12 | Parent 12, child 12 |
| Auto-width column, one child with `50vw` or a fixed six-cell width | Parent and child 10 or 6 | Parent and child 10 or 6 |
| Auto-width row with another greedy fractional sibling | Parent 20, children 10 and 10 | Parent 20, children 10 and 10 |
| Auto-width grid, both children `1fr`, automatic tracks | Parent 20, children 3 and 5 | Parent 8, children 3 and 5 |
| Same grid with cell tracks 5 and 7 | Parent 20, children 5 and 7 | Parent 10, children 5 and 7 |
| Same grid with two fractional tracks | Parent 20, children 10 and 10 | Parent and children 0 |

When both children of an auto-width row were optimal, text widths 3 and
5 contributed a total of 8. Final allocation with `1fr` and `2fr`
gave them widths 2 and 6 and wrapped the first child. An auto-height
parent with a `1fr` child remained 12 rows in both modes. A
`width: 50%` child under an auto-width parent measured zero in both
modes in the probe.

The original Termite replay rejected `expand: optimal`. With no expansion
declaration, the corresponding fractional child and auto-width parent
measured 20 in a column and 3 in a row. The proposed design retains
those defaults and defines an explicit policy for intrinsic measurement.
[Pinned auto-width code](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L1771) · [Pinned child-width propagation](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L2410)

The Rust replay checks nested optimal and greedy widths, resize, reset,
mixed siblings, and the approved intrinsic widths for cell and
fractional grid tracks. [Width expansion replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L106)

### Screen overlays and placement constraints

In a 24 × 12 pinned Textual viewport, a button with `overlay: screen`
inside an 8 × 3 scroll owner painted at `(6, 4)`. The following ordinary
sibling started at row 3 and the maximum scroll offset was 4. Clicking
`(12, 4)` outside the scroll owner activated the overlay. Scrolling down
one row moved its hit area to `(12, 3)`. Hiding it exposed the underlying
screen label at `(12, 4)`. In a second probe, the last of two overlapping
overlays painted above the first and owned the hit.

A mounted probe also placed a raised button inside an auto-height column
containing only that button. The column's layout region started at
`(1, 1)` and had zero height, while the raised button at `(3, 3)`
painted and accepted a click. The next ordinary label still started at
row 1. The [overlay replay](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson#L58)
verifies this behavior with two collapsed ancestors, absolute positioning,
and automatic overflow. It also checks that excluding an ancestor from
display removes the overlay's hit area.

The pinned region solver used a 20 × 15 viewport for these cases. Mounted
shorthand `constrain: inside inflect` moved an ordinary 6 × 2 label from
`(17, 14)` to `(14, 12)`, where it owned the visible hit.

| Requested box | Margins top, right, bottom, left | X and Y constraints | Resulting box |
| --- | --- | --- | --- |
| `(17, 14, 6, 2)` | `0, 0, 0, 0` | `inside none` | `(14, 14, 6, 2)` |
| `(17, 14, 6, 2)` | `0, 0, 0, 0` | `inflect inside` | `(11, 13, 6, 2)` |
| `(17, 14, 6, 2)` | `1, 2, 1, 3` | `inside inflect` | `(12, 11, 6, 2)` |
| `(-2, -1, 6, 2)` | `1, 2, 1, 3` | `inflect inside` | `(7, 1, 6, 2)` |
| `(17, 14, 24, 18)` | `1, 2, 1, 3` | `inside inside` | `(3, 1, 24, 18)` |

The [placement replay](../../../../tests/fixtures/stylesheet-constraints.ndjson)
covers the constraint cases and the
[screen overlay replay](../../../../tests/fixtures/stylesheet-screen-overlays.ndjson)
covers promotion, nested scrolling, stacking order and modal routing.
[Pinned compositor](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/_compositor.py#L620) · [Pinned region solver](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/geometry.py#L1043)

### Stylesheet stream layout

Mounted pinned Textual children in a 14-cell stream had the following
boxes. Coordinates are local to the stream and list `x, y, width, height`.
Termite's [stream replay](../../../../tests/fixtures/stylesheet-stream.ndjson)
exercises the corresponding sizing, scroll retention and layer cases.

| Child setup | Upstream box |
| --- | --- |
| Declared 3 × 4 label, margins of 1 top, 2 right, 3 bottom, and 1 left, with one pad above and below its text | `(1, 1, 11, 3)`. The content and box insets determine height. |
| Absolute position and offset, top margin 2, minimum height 2 cells | `(0, 7, 14, 2)`. The preceding bottom margin 3 wins and the child stays in flow. |
| Three text lines and maximum height 2 cells | `(0, 9, 14, 2)`. The third row is clipped. |
| One line with percentage height and percentage extrema | `(0, 12, 14, 1)`. The relative declarations leave the intrinsic height in effect. |

In a separate eight-cell container, a base layer's one-row dock
reserved the top row while an upper-layer child occupied its own
top row. A base-layer label with two columns of margin on each side
received four columns and height two. Its intended third wrapped
word fell outside the assigned box.

In a four-row scroll viewport, appending held offset 2 and increased
the maximum to 4. Resizing the outer viewport from 30 to 22 columns
changed the existing row width from 29 to 21 with offset 2 retained.
An explicit scroll to the end revealed the appended row. A second
probe appended while at the previous end and kept offset 3 while the
maximum rose to 4. [Pinned stream layout](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/layouts/stream.py) · [Pinned layer and edge arrangements](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/_arrange.py#L46)

### Stylesheet line padding

Mounted pinned Textual labels used `line-pad: 2`. Termite's
[line-padding replay](../../../../tests/fixtures/stylesheet-line-padding.ndjson)
exercises the same feature, including the symmetric narrow-width rule
and matching nowrap measurement and paint described in the design.

| Case | Pinned Textual result |
| --- | --- |
| `ab cd ef` at width 8 | Three rows. Each word starts at column 2. |
| The same label right-aligned | Words start at column 4, leaving two right padding cells. |
| `ab cd ef` with nowrap and clip at width 8 | One unpadded row. |
| `ab cd ef gh` with nowrap and fold at width 8 | Two unpadded content rows and a third reserved blank row. |
| `abcd` with automatic width | Width 8, with two cells on each side. |
| `a` with clip at width 3 | The row is two spaces followed by `a`. |
| `界界a` with ellipsis at width 8 | The width-8 row starts with two spaces and shows both wide glyphs and `a`. |

The pinned parser accepted `2` and `initial` and rejected `0`, `-1`,
`1.5`, and `auto`. [Pinned declaration handler](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/css/_styles_builder.py#L1064) · [Pinned measurement and paint](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/content.py#L558)

### Relative sizing and cell rounding

A headless Textual app and the [Termite flow sizing replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L33)
used a 24 × 24 parent inside 60 × 32 and 40 × 24 viewports. Parent-relative
percentages and the `w`, `h`, `vw`, and `vh` units produced the same
bounds across both sizes. The case includes active minimum and maximum
dimensions, painted rows, and a pointer hit on either side of the resized
child's edge.

In the initial probe, odd-axis splits differed. In a 31-cell row or column containing
two 50% children, the pinned Textual app assigned 15 then 16 cells.
Termite resolved each 15.5-cell length to 16 before arranging it and
placed the second child one cell later. Textual accumulates fractional
edge positions and converts each edge to integer cells during arrangement.
The [cumulative edge cases](#stylesheet-flow-rounding-cases) track the
matching implementation.

Mounted probes used a 24-cell main axis and two children. Textual gave
the same position and extent pairs in a row and a column.

| Main sizes | Bound on first child | Main-axis position and extent |
| --- | --- | --- |
| 4 and 4 cells | Minimum 1fr | `(0, 24)`, `(24, 4)` |
| 18 and 6 cells | Maximum 1fr | `(0, 18)`, `(18, 6)` |
| 3fr and 1fr | Minimum 1fr | `(0, 18)`, `(18, 6)` |
| 3fr and 1fr | Maximum 1fr | `(0, 23)`, `(23, 23)` |
| 3fr and 1fr | Minimum 4fr | `(0, 24)`, `(24, 6)` |
| 3fr and 1fr | Maximum 0fr | `(0, 0)`, `(0, 24)` |

The cross-axis maximum of `0.5fr` limited a row child to 6 of 12
rows and a column child to 12 of 24 columns. In a 24-column row,
a fixed-width child with two cells of margin on each side used
10 cells under `max-width: 0.5fr`. A child in an 8-column grid
track used four under the same limit. A flexible child with
`min-width: 1fr` and `max-width: 0.5fr` used 11 columns and
its `1fr` sibling used 24 in a 24-column flow.

Textual parses both fractional and `auto` extrema. Its mounted
runtime rejects `auto` for all four min and max properties with
`StyleValueError`. Termite rejects `auto` at stylesheet validation.
The initial Termite parser rejected fractional limits. The pinned 1fr
maximum can make both children overflow a 24-cell parent. Textual
evaluates the fractional limits at unit
one when it calculates the remaining flexible space, then
applies those limits at the newly calculated unit in each box.
The [fractional bounds design](design.md#proposed-fractional-size-bounds)
uses one unit throughout a flexible flow. The Rust replay verifies the
approved 12/12 allocation, bounds in fixed slots and independent axes,
the maximum-wins rule, overflow, resize and hit routing.
[Fractional bounds replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L75)
[Pinned box resolution](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/_resolve.py) · [Termite declaration parser](../../../../crates/termite/src/stylesheet.rs)

### Stylesheet flow rounding cases

At `38f0a6c`, the pinned Textual headless app and Termite's Rust replay
ran the same six layouts on both main axes. The table lists the cell
extents in authored order. In the 31-cell margin case, both children
have one leading and one trailing cell of margin. Their starts were
1 and 16 in both renderers. [Pinned horizontal placement](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/layouts/horizontal.py#L69) · [Pinned vertical placement](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/layouts/vertical.py#L74)

| Parent and children | Textual | Termite |
| --- | --- | --- |
| 31 cells, two 50% children | 15, 16 | 16, 16 |
| 17 cells, three `1fr` children | 5, 6, 6 | 6, 6, 5 |
| 31 cells, 25%, `1fr`, `2fr` | 7, 8, 16 | 8, 8, 15 |
| 28 cells, 25%, `1fr` capped at 5, `2fr` | 7, 5, 16 | 7, 5, 16 |
| 31 cells, two 50% children with margins | 14, 15 | 14, 14 |
| 31 cells, two 75% children | 23, 23 | 23, 23 |

Termite converts relative box lengths before the flow solver and passes
spare fractional cells to the first eligible children. Textual places
using accumulated boundaries. Its matching and differing outcomes form
the regression cases for the [cumulative rounding design](design.md#proposed-cumulative-rounding-for-stylesheet-flow).

The cumulative-edge implementation matches the table's pinned results in
the linked Rust replay. It also checks the shared boundary's painted cell
and pointer target, the 15-cell overflow extent, and keyed viewport resize.
[Flow sizing replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson#L47)

### Pseudo-class reconciliation

Termite accepts 17 of the 19 names in the pinned Textual selector
catalog. The [state replay](../../../../tests/fixtures/stylesheet-states.ndjson)
and [terminal verifier](../../../../tests/verify_transport.py) exercise
`:inline` through queries and styled cells. Inline mode matches while
active or suspended. Fixed, fullscreen and memory headless modes use
their ordinary styles. [Pinned pseudo-class catalog](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/css/constants.py#L65) · [Pinned widget state definitions](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L392)

In the pinned app, `*:can-focus` matched both a normal button and a
disabled button. `*:can-focus:disabled` matched only the disabled button.
The Termite [focus capability replay](../../../../tests/fixtures/stylesheet-states.ndjson#L49)
checks the same distinction and adds registration, removal and keyed
replacement of a text recipient without transferring focus.

In a pinned Textual app, a disabled Checkbox and Switch each matched
`:can-focus:disabled`. A RadioSet or OptionList with disabled items
still matched `:enabled` at the group level. The [toggle selector replay](../../../../tests/fixtures/stylesheet-states.ndjson#L65)
checks query results, background and height rules, Tab traversal, and
keyboard activation after a keyed enablement update. [Pinned selector predicates](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L392)

In the pinned app, a hidden displayed first child still matched
`:first-child` and `:first-of-type`; the next visible child was odd.
The [sibling replay](../../../../tests/fixtures/stylesheet-siblings.ndjson#L27)
checks that distinction in Termite queries and painted cells, including
a visibility declaration based on pre-visibility parity. Termite keeps
its documented exclusion of `display: none` children from structural
queries. Textual's `:even` predicate also matched the excluded child in
the probe. [Pinned sibling predicates](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L932)

The pinned `:empty` probe distinguished a hidden child from an excluded
child and matched a leaf containing rendered text. A content switcher
matched until one pane became active. The [display replay](../../../../tests/fixtures/stylesheet-display.ndjson#L39)
verifies the display and visibility distinction, a painted empty-state
surface, retained child identity and stable evaluation of a display rule
using `:empty`. [Pinned empty predicate](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/dom.py#L433)

The two remaining names describe independent upstream states. The pinned
headless app queried `#target:ansi` and `#target:nocolor`, then applied
the app's active filters to a bold Rich segment with native ANSI red
foreground and `#00ff00` background. The app used its default dark
theme. The segment remained bold in every case.

| Explicit ANSI setting | `NO_COLOR` | Selector matches | Filtered foreground and background |
| --- | --- | --- | --- |
| Disabled | Absent | Neither | RGB `#f4005f` and `#00ff00` |
| Enabled | Absent | `:ansi` | Native ANSI red and RGB `#00ff00` |
| Disabled | Empty or `1` | `:nocolor` | RGB `#3b3b3b` and `#b6b6b6` |
| Enabled | Empty or `1` | Both | Terminal default for both |

Termite's existing truecolor depth retains indexed colors, and its
monochrome depth resets colors to terminal defaults. The
[terminal color policy design](design.md#proposed-terminal-color-policies)
specifies how the two selectors and final color conversion fit those
settings. [Pinned Textual app](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L604) · [Pinned Textual filters](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/filter.py#L77)

## Style cases

At four columns, pinned Textual measured one row for clipped and
ellipsized `   abcde` and two rows for folded text. The
[text flow replay](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L31)
asserts those heights and painted rows, and checks styled indentation,
combined and wide glyphs, and their action targets. [Trailing-space cases](../../../../tests/fixtures/stylesheet-text-flow.ndjson#L42)
verify that an overflowing final run of spaces produces an ellipsis.
They also check whitespace-only text, wide cells, an exactly full line,
and a later word that wraps without an ellipsis. [Literal tabs](#literal-tabs-in-rendered-text)
are documented below. Breaking at nonbreaking spaces and wide-glyph
folding in nowrap mode still need separate review.
[Pinned overflow rules](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/styles/text_overflow.md)

### Literal tabs in rendered text

Mounted labels at 16 columns and native Termite rich-text replays used
the following source strings. Columns are zero-based positions of `X`.

| Source | Pinned Textual plain | Pinned Textual bold span | Termite before this change |
| --- | --- | --- | --- |
| `ab\tX` | 8 | 8 | 3 |
| `界\tX` | 9 | 8 | 3 |
| `é\tX` | 7 | 8 | 2 |

Textual painted six bold spaces when only the ASCII tab was bold. An
auto-width Textual label with `ab\tX`, nowrap and clip measured three
cells and clipped the final `X`. In the Termite replays the tab appeared
as one replacement glyph with or without a style. The
[rendered-tab replay](../../../../tests/fixtures/rendered-tabs.ndjson) now
places `X` at column 8 in all three Termite cases. It checks automatic
width, attributed cell styles and link targets, line resets, resize,
clipping and folding, tables, Markdown and retained logs.

In the pinned ASCII formatter, adjacent tabs in `a\t\tX\nb\tY`
put `X` at column 16 and `Y` at column 8. At five columns, nowrap
with `ab\tX` produced one clipped row ending in three spaces, an
ellipsized row ending in two spaces and an ellipsis, or two folded rows
with three spaces before `X` on the second row.
[Pinned tab expansion](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/content.py#L1643) · [Pinned intrinsic sizing](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/content.py#L558)

### Other stylesheet cases

| Pinned style names or behavior | Evidence or implementation surface | Remaining checks |
| --- | --- | --- |
| `color`, `background`, `text_style` | The [stylesheet attribute replay](../../../../tests/fixtures/stylesheet-text-attributes.ndjson) verifies exact legacy and extended snapshots. [Display profile evidence](../../../../docs/transport-protocol.md#text-attributes-by-profile) records attribute fallbacks. | Verify the final hosted profiles and remaining widget-specific inline styles |
| Selector combinators, nesting, specificity, source order, importance and initial reset | [Nesting steps 2–5](../../../../tests/fixtures/stylesheet-nesting.ndjson#L2) check descendant and direct-child matching, grouped-rule specificity, same-node focus, a same-specificity source-order tie, an important declaration, bold reset, UTF-8 diagnostic offsets and retained styles after rejection | Verify the same rules from final release installs and index initial resets across the remaining declarations |
| Stylesheet variables | [Variable steps 2–7](../../../../tests/fixtures/stylesheet-variables.ndjson#L2) assert declaration value aliases, source-order definitions, scrollbar sizing and live updates to a runtime color. [Steps 8–19](../../../../tests/fixtures/stylesheet-variables.ndjson#L8) assert diagnostic offsets, atomic reload, late runtime token registration and replacement of old definitions | Verify the same rules from final release installs |
| Light and dark themes, custom palettes, and semantic colors | [Theme steps 2–19](../../../../tests/fixtures/theme-palettes.ndjson#L2) assert built-in selection, appearance selectors, token colors, and indexed and monochrome fallback. [Steps 21–39](../../../../tests/fixtures/theme-palettes.ndjson#L21) assert registration, state serialization, replacement and token override precedence | Verify the same rules from final release installs and index palette token derivatives |
| Semantic theme derivatives | [Theme derivative replay](../../../../tests/fixtures/theme-derivatives.ndjson) verifies lightness scales, dark background blends, muted colors, override precedence and indexed shades | [Theme paint tokens](../../../../tests/fixtures/theme-paint-tokens.ndjson) verifies automatic contrast, role opacity, selection fills, target retention, overrides and widget aliases. Verify release installs |
| Named, RGB, HSL, ANSI and indexed colors, and automatic foreground | [Color steps 2–10](../../../../tests/fixtures/stylesheet-colors.ndjson#L2) assert opaque formats, automatic contrast against dark and light backgrounds, terminal defaults and color depth fallbacks. [Steps 11–16](../../../../tests/fixtures/stylesheet-colors.ndjson#L11) assert diagnostics and retained styles | Verify the same rules from final release installs |
| RGBA, HSLA, alpha hex, transparent and color percentages | [Alpha steps 3–13](../../../../tests/fixtures/stylesheet-alpha.ndjson#L3) assert stacked backgrounds, rich-text override precedence, wide cells and output fallbacks. [Steps 16–26](../../../../tests/fixtures/stylesheet-alpha.ndjson#L16) assert scrollbar states and modal backdrop composition | Verify final release installs |
| Widget backgrounds, `background_tint` and `tint` | [Surface steps 2–10](../../../../tests/fixtures/stylesheet-surfaces.ndjson#L2) assert full-area backgrounds, inherited color, tint order, wide-glyph clipping, link metadata, paint-only reload and monochrome fallback | Cover the remaining decoration properties and verify final release installs |
| `:focus`, `:focus-within`, `:blur`, `:hover`, `:enabled`, `:disabled`, `:empty` | [State steps 3–22](../../../../tests/fixtures/stylesheet-states.ndjson#L3) assert query results, styled cells and focus- and hover-driven scrollbar layout. [Steps 23–41](../../../../tests/fixtures/stylesheet-states.ndjson#L23) assert pointer capture, terminal blur and mouse report disablement | Verify the same rules from final release installs |
| `:first-child`, `:last-child`, `:first-of-type`, `:last-of-type`, `:odd`, `:even` | [Sibling steps 2–14](../../../../tests/fixtures/stylesheet-siblings.ndjson#L2) assert query results and styled cells. [Steps 15–26](../../../../tests/fixtures/stylesheet-siblings.ndjson#L15) assert recomputation after pane switches, keyed reordering and a paint-only stylesheet replacement | Verify the same rules from final release installs |
| `text_align`, `text_overflow`, `text_wrap` | [Stylesheet text flow](../../../../tests/fixtures/stylesheet-text-flow.ndjson) verifies wrapping, folding, clipping, ellipsis, alignment, reflow and link hit targets. [Markdown viewport replay](../../../../tests/fixtures/markdown-text-flow.ndjson) checks heading anchoring, scroll limits and link navigation. [Editor soft-wrap replay](../../../../tests/fixtures/editor-soft-wrap.ndjson) checks wrapping, caret and selection mapping, and scrolling | Verify release installs and audit alignment, overflow, and other text-bearing widgets |
| `text_style`, text modifiers and underline color | [Stylesheet tests](../../../../crates/termite/tests/stylesheet.rs) assert modifiers on wide action runs and captions, per-flag hover clears, legacy bold precedence and invalid reloads. [Inheritance replay](../../../../tests/fixtures/stylesheet-text-inheritance.ndjson) checks nested flags, rule clears, inline precedence, underline color, and ancestor focus changes. [Attributed snapshot replay](../../../../tests/fixtures/stylesheet-text-attributes.ndjson) checks legacy and extended bytes. [Inline attributes replay](../../../../tests/fixtures/inline-text-attributes.ndjson) checks combining and wide glyphs, clipping, action targets, markup, caption updates and monochrome fallback. [SVG tests](../../../../crates/termite/tests/authoring.rs), the [browser verifier](../../../../tests/verify_browser.cjs) and the [PTY verifier](../../../../tests/verify_transport.py) cover conceal, double underline, blink, reduced motion, removal, and the Termwiz fallbacks documented in the [display profile table](../../../../docs/transport-protocol.md#text-attributes-by-profile) | Verify the final hosted Chromium and terminal profiles and audit widget-specific inline styles |
| `align`, `box_sizing`, `content_align`, `height`, `layout`, `margin`, `max_height`, `max_width`, `min_height`, `min_width`, `padding`, `width` | [Spacing replay](../../../../tests/fixtures/stylesheet-spacing.ndjson) checks margins and padding in rows, columns, and scroll viewports. [Box sizing replay](../../../../tests/fixtures/stylesheet-box-sizing.ndjson) checks grid and edge sizing, border and content boxes, min/max dimensions, intrinsic dimensions, and inline hit targets after alignment changes. [Flow sizing replay](../../../../tests/fixtures/stylesheet-flow-sizing.ndjson) checks fixed, percentage, intrinsic, and bounded fractional dimensions in ordinary rows and columns. [Layout switching replay](../../../../tests/fixtures/stylesheet-layout-switch.ndjson) checks horizontal, vertical, and grid overrides, cascade reset, nested measurement, and retained focus and scroll semantics. [Widget alignment replay](../../../../tests/fixtures/stylesheet-widget-alignment.ndjson) checks editor caret and drag mapping, choice, tree, calendar and table selection, Markdown link positions, and editor and log scrolling. [Structural alignment replay](../../../../tests/fixtures/stylesheet-chrome-alignment.ndjson) checks aligned headers, footers, help blocks, visual chrome, and pane caption hits. [Structural sizing replay](../../../../tests/fixtures/stylesheet-chrome-sizing.ndjson) checks dynamic title, key hints and help widths and updated scroll limits | Verify installed release artifacts |
| `layout: grid`, `dock`, `split`, `column_span`, `grid_columns`, `grid_gutter`, `grid_rows`, `grid_size`, `row_span` | [Typed grid replay](../../../../tests/fixtures/grid-and-docking.ndjson) checks explicit spans, tracks and edges. [Stylesheet grid replay](../../../../tests/fixtures/stylesheet-grid.ndjson) checks automatic placement with spans, repeating track lists, implicit and capped row counts, nested intrinsic size, hit routing, and scrolling with fixed edges. [Edge placement replay](../../../../tests/fixtures/stylesheet-flow-edges.ndjson) checks shared reservations, percentage widths, scrolling, and reset. [Named layer layout replay](../../../../tests/fixtures/stylesheet-layer-layout.ndjson) checks independent occupancy, edge reservations, hit order, and target-layer reveal | [Grid slot sizing](../../../../tests/fixtures/grid-slot-sizing.ndjson) verifies automatic tracks and typed slot bounds. [Grid span sizing](../../../../tests/fixtures/grid-span-sizing.ndjson) checks multi-track measurement, bounded fractional clipping, and pointer targets. Verify final installed artifacts |
| `display`, `layer`, `layers`, `offset`, `position`, `visibility` | [Placement replay](../../../../tests/fixtures/stylesheet-placement.ndjson) checks offsets, clipping, inheritance, and focus. [Display replay](../../../../tests/fixtures/stylesheet-display.ndjson) checks flow exclusion and retained widget state. [Layer replay](../../../../tests/fixtures/stylesheet-layers.ndjson) checks stacking. [Position replay](../../../../tests/fixtures/stylesheet-position.ndjson) checks absolute and relative origins in flow, docks, grids, and overlays | Verify release installs |
| Ratatui Shadow recipes | [Shadow replay](../../../../tests/fixtures/stylesheet-shadows.ndjson) checks offset tint and glyph fills, opacity, wide cells, clipping, preserved hit targets, and modal backdrops | Verify release installs and audit the custom paint equivalent |
| `overflow`, `overflow_x`, `overflow_y`, `scrollbar_gutter`, `scrollbar_size`, `scrollbar_visibility` | [Scroll region replay](../../../../tests/fixtures/scroll-regions.ndjson) checks clipping, nested reveal and clamping. [Scrollbar style replay](../../../../tests/fixtures/scrollbar-styles.ndjson) checks presentation and gutters. [Overflow replay](../../../../tests/fixtures/stylesheet-overflow.ndjson) checks per-axis cascade and locks. [Flow scroll replay](../../../../tests/fixtures/stylesheet-flow-scroll.ndjson) checks stylesheet-created row and column viewports. [Scroll policy replay](../../../../tests/fixtures/scroll-policy.ndjson) checks forced offsets, forced reveal, and independently routed wheel axes. [Widget overflow replay](../../../../tests/fixtures/stylesheet-widget-overflow.ndjson) checks natural widget widths, styled cells, clipped tab hits, and offset clamping after content shrinks | Verify release installs and audit nested layout sizing |
| `border` and per-edge overrides | [Border steps 5–28](../../../../tests/fixtures/stylesheet-borders.ndjson#L5) assert the cascade, outline precedence, measured rows, contents, hits and late tokens. [Steps 29–56](../../../../tests/fixtures/stylesheet-borders.ndjson#L29) assert small scroll viewports, pane clicks and focus-driven reflow | [Edge shorthands](../../../../tests/fixtures/stylesheet-edge-shorthands.ndjson) checks field order, default color, alpha, live tokens and disabled geometry. [Edge colors](../../../../tests/fixtures/stylesheet-edge-colors.ndjson) verifies specialized glyph roles, caption inversion, and alpha over a varying backdrop. [Collapsed borders](../../../../tests/fixtures/stylesheet-collapsed-borders.ndjson) verifies overlapping panes, exact and fuzzy junctions, later-pane styles, clipping and resize. Verify final release installs |
| `border_subtitle_align`, `border_subtitle_background`, `border_subtitle_color`, `border_subtitle_style`, `border_title_align`, `border_title_background`, `border_title_color`, `border_title_style` | [Caption steps 2–16](../../../../tests/fixtures/border-captions.ndjson#L2) assert colors, bold and span overrides, default alignment, identity, updates and removal. [Steps 17–36](../../../../tests/fixtures/border-captions.ndjson#L17) assert resized wide text, corner preservation, reset and explicit alignment, and automatic text color. [Steps 37–56](../../../../tests/fixtures/border-captions.ndjson#L37) cover inline clears, double underline and its color on both wide-glyph cells, subtitle blink and overline overrides, styled ellipses and clipping. The [stylesheet tests](../../../../crates/termite/tests/stylesheet.rs) assert caption dim and reverse | Verify final release installs |
| `hatch` and `outline` | [Decoration steps 2–16](../../../../tests/fixtures/stylesheet-decorations.ndjson#L2) assert edge precedence, color tokens, clipped corners, custom hatch parsing, links, wide glyphs and stable geometry. [Steps 17–30](../../../../tests/fixtures/stylesheet-decorations.ndjson#L17) exercise all five hatch presets, blank outlines and monochrome fallback. [Border steps 6–11](../../../../tests/fixtures/stylesheet-borders.ndjson#L6) assert outline suppression on a bordered edge | Verify final release installs |
| `keyline` | [Keyline steps 3–14](../../../../tests/fixtures/stylesheet-keylines.ndjson#L3) assert thin, heavy and double intersections, alpha and palette colors, stable child geometry and overlapping coverage. [Steps 15–33](../../../../tests/fixtures/stylesheet-keylines.ndjson#L15) assert clipping on resize, clearing declarations, monochrome, and scrolling without changing scrollbar cells. [Spacing replay](../../../../tests/fixtures/stylesheet-spacing.ndjson) checks keylines between padded and margined edges | Verify against final release artifacts |
| `opacity` and `text_opacity` | [Opacity steps 2–15](../../../../tests/fixtures/stylesheet-opacity.ndjson#L2) assert nested group blending, independent text fades, unchanged decoration, complete wide-cell hiding, retained geometry, link metadata and monochrome fallback. [Steps 16–24](../../../../tests/fixtures/stylesheet-opacity.ndjson#L16) assert modal transparency and restoration. [Steps 25–46](../../../../tests/fixtures/stylesheet-opacity.ndjson#L25) verify attributed glyphs crossing both transparent modal edges, opaque replacement, hit isolation and restoration | Verify against final release artifacts |
| `pointer` | [Pointer shape replay](../../../../tests/fixtures/stylesheet-pointer.ndjson) tests ancestor fallback, capture, focus, selector priority, validation and reset in all six APIs. [Default pointer replay](../../../../tests/fixtures/pointer-defaults.ndjson) tests buttons, editors, radio items, inline targets, tabs, stylesheet overrides and scrollbar drag release. [Viewport and modal cases](../../../../tests/fixtures/pointer-defaults.ndjson#L73) verify that hit targets and hints agree when popovers are clipped or resized. [PTY checks](../../../../tests/verify_transport.py) assert OSC 22 output and cleanup. [Chromium checks](../../../../tests/verify_browser.cjs) assert applied CSS cursor styles | Verify final release installs and revisit loading and selection hints with the associated widget capabilities |
| `link_background`, `link_background_hover`, `link_color`, `link_color_hover`, `link_style`, `link_style_hover` | [Link steps 3–22](../../../../tests/fixtures/stylesheet-links.ndjson#L3) assert action-only styling, independent hover runs, wide glyphs, keyboard and pointer activation, and unchanged external URLs. [Steps 23–53](../../../../tests/fixtures/stylesheet-links.ndjson#L23) assert capture, live tokens, wrapping, focus loss, mouse disablement, initial reset and monochrome fallback. The [stylesheet tests](../../../../crates/termite/tests/stylesheet.rs) assert link double underline, blink, hover changes and preservation of the action target | Verify final release installs |
| `scrollbar_background`, `scrollbar_background_active`, `scrollbar_background_hover`, `scrollbar_color`, `scrollbar_color_active`, `scrollbar_color_hover`, `scrollbar_corner_color` | [Scrollbar style steps 4–16](../../../../tests/fixtures/scrollbar-styles.ndjson#L4) assert base, active, hover and corner colors through pointer moves and a drag | Verify the same rules from final release installs |

### SVG decoration rasterization

Chromium rasterized the old one-pixel strokes across two rows,
reducing green and cyan channels from 255 to 128 on a black
background. The export now paints single-row bands at native
resolution. The raster fixture checks every pixel of the underlined
space and both rows of the double underline across a wide glyph.
It also checks the full concealed background and the neighboring
blank cell. The shared replay checks that continuation cells retain
attributes and that neither concealed text nor spaces become SVG
text elements.
[Chromium raster harness](../../../../tests/verify_browser.cjs) · [Attributed SVG replay](../../../../tests/fixtures/transport.ndjson#L23)

## Documentation and export reconciliation

The widget table, the declaration reconciliation and the pseudo-class
reconciliation above cover `textual.widgets.__all__`, the style pages and
the selector names. At `ac40a77` the rest of the pinned terminal UI
documentation was compared with the inventory. The comparison covered the 18 guides, 29 event pages, 49 API pages, the 14 classes in
`textual.containers`, the 40 distinct built-in `action_*` names on App,
Screen, Widget and DOMNode, and the default bindings and system commands.
Each documented behavior falls into one of three groups. Some
already map to an inventory row with case evidence or a proposed design.
Some are host-language or packaging concerns that belong to the
[integration profiles](../../../../docs/support-matrix.md#upstream-integration-profiles).
The remaining behaviors were missing from the inventory. They are listed
under [omitted behaviors](#omitted-observable-behaviors), each with its
new task and planned release case.
[Pinned guides](https://github.com/Textualize/textual/tree/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/guide) · [Pinned events](https://github.com/Textualize/textual/tree/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/events) · [Pinned API pages](https://github.com/Textualize/textual/tree/5e5b7ef58b8c5572c13a3ff9027d756623661495/docs/api) · [Pinned containers](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/containers.py)

### Mapped documentation families

| Pinned family | Termite mapping |
| --- | --- |
| Events: Key, Paste, Click, MouseDown, MouseUp, MouseMove, the four MouseScroll events, Enter, Leave, Focus, Blur, DescendantFocus, DescendantBlur, AppFocus, AppBlur, Mount, Unmount, Print, ScreenSuspend, ScreenResume | [Input normalization](specs/input-and-navigation/spec.md#requirement-input-normalization-and-targeting), [focus](specs/input-and-navigation/spec.md#requirement-scoped-shortcuts-and-focus), [lifecycle](specs/application-model/spec.md#requirement-component-lifecycle-and-queries), [captured output](specs/application-model/spec.md#requirement-application-helpers) and [screen events](../../../../docs/workspace-protocol.md#navigation-and-command-discovery) |
| Events: Show, Hide, Resize for each widget, MouseCapture, MouseRelease; `Click.chain` | Omitted. See [component notifications](#omitted-observable-behaviors) and [click chains](#omitted-observable-behaviors) |
| Event: Load | Host-owned. A session accepts operations before its first frame |
| Guides: app (run, inline, ANSI colors, exit, suspend, title), screens (stack, modes, modal results, screen opacity), input (keys, focus, bindings, mouse), actions, events, queries, reactivity, workers, animation, content markup and links, widgets (tooltips, loading, Line API, border titles), layout, CSS, styles, design, testing, devtools | Existing inventory rows and the designs for [tooltips](design.md#proposed-automatic-hover-tooltips), [loading covers](design.md#proposed-loading-indicators-and-component-covers), [terminal color policies](design.md#proposed-terminal-color-policies) and [output subscriptions](design.md#proposed-application-output-subscriptions). Process exit codes and typed return values belong to the host |
| Command palette guide: providers, `discover`, `search`, screen commands, binding and disabling | [Command discovery](specs/input-and-navigation/spec.md#requirement-command-discovery-and-invocation). An empty query already returns every entry. Fuzzy ranking with match highlights and the system command set are [omitted](#omitted-observable-behaviors) |
| Containers: Container, Vertical, VerticalGroup, VerticalScroll, Horizontal, HorizontalGroup, HorizontalScroll, ScrollableContainer, Center, Right, Middle, CenterMiddle, Grid | Stylesheet flow, `align`, `overflow` and grid cases in the [style table](#other-stylesheet-cases) |
| Container: ItemGrid | Omitted. See [item grids](#omitted-observable-behaviors) |
| API: Lazy and Reveal | Omitted. See [deferred mounting](#omitted-observable-behaviors) |
| Built-in actions: quit, bell, focus, focus_next, focus_previous, blur, push_screen, pop_screen, switch_screen, switch_mode, back, dismiss, notify, command_palette, show_help_panel, hide_help_panel, toggle_dark, scroll and page actions, toggle, add_class, remove_class, toggle_class, simulate_key | Hosts dispatch each action ID to the equivalent session operation. These include `focus`, screen and mode operations, `switch_theme`, scroll offsets, scene updates for classes and state, and headless `inject_interaction`. The bell and notifications follow the [clipboard and bell design](design.md#proposed-clipboard-export-and-terminal-bell) and the [notification design](design.md#proposed-timed-notifications) |
| Built-in actions: maximize, minimize, copy_text, change_theme, screenshot, help_quit | Omitted. See [maximization](#omitted-observable-behaviors), [text selection](#omitted-observable-behaviors) and [system commands](#omitted-observable-behaviors) |
| Built-in action: suspend_process | Host-owned. Applications can suspend the session and then send the platform's job-control signal |
| Input reactives: `restrict`, `type`, `max_length` | Omitted. See [input restrictions](#omitted-observable-behaviors). Field validators already cover `valid_empty` and the validation classes |
| TextArea reactives: `highlight_cursor_line`, `match_cursor_bracket`, `cursor_blink` | Omitted. See [editor cursor decorations](#omitted-observable-behaviors). The [syntax](design.md#proposed-textarea-syntax-profiles) and [tab](design.md#proposed-textarea-tab-stops-and-tab-key-modes) designs cover the remaining editor options |
| Screen and App class variables: `HORIZONTAL_BREAKPOINTS`, `VERTICAL_BREAKPOINTS`, `ALLOW_SELECT`, `ESCAPE_TO_MINIMIZE`, `CLICK_CHAIN_TIME_THRESHOLD` | Omitted. See [omitted behaviors](#omitted-observable-behaviors) |
| App: `set_keymap`, `update_keymap`, binding `id` | Omitted. See [keymaps](#omitted-observable-behaviors) |
| API: `open_url`, `deliver_text`, `deliver_binary`, `deliver_screenshot`, Signal, `data_bind`, getters, walk, cache, geometry, errors and types | Host-owned or structural. Link activation returns the URL to the host, and SVG export returns the screenshot document. Reactive transactions and message routing provide the observable outcomes |

### Omitted observable behaviors

On macOS 26.7 arm64, Textual 8.2.8 from PyPI was mounted with
`App.run_test`. The probe scripts were not committed. The table lists
the observations used to write each new scenario and task.

| Behavior | Pinned observation | Task and planned release case |
| --- | --- | --- |
| Responsive breakpoint classes | With horizontal breakpoints `(0, -narrow)`, `(40, -normal)`, `(80, -wide)` and vertical breakpoints `(0, -short)`, `(20, -tall)`, the screen carried `-narrow -short` at 39×10, `-normal -tall` at 40×20, and `-wide -short` at 120×5. [Pinned breakpoints](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L488) | Section 2.3. `stylesheet-breakpoints.ndjson` |
| Widget maximization | Maximizing a focused button in a 30×10 screen centered it at x=7, y=3. Its sibling received a zero region, and the screen gained `-maximized-view`. Escape restored the layout. `container=False` maximized the widget itself. A non-focusable Static was refused. [Pinned maximize](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L931) | Section 2.2. `screen-maximize.ndjson` |
| Click chains and screen text selection | A double-click on a Static selected `hello world`. A triple-click selected the enclosing container's text, `hello world\nsecond line`, and Ctrl+C copied that text. Dragging from column 6 of the first row to column 5 of the second selected `world\nsecon`. A single click cleared the selection. [Pinned click handling](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L4695) · [Pinned selection text](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/screen.py#L963) | Section 3.2. `screen-text-selection.ndjson` with a Chromium drag check |
| Field input restrictions | Typing `-1a2.5` into an integer Input produced `-125` and two bells. Typing `abcdef` with `max_length=3` produced `abc` and three bells. `restrict=[a-c]*` rejected `x` and `d`. [Pinned Input restrictions](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_input.py#L275) | Section 3.2. `field-restrictions.ndjson` |
| Keymaps | A binding with `id="ring"` on F1 stopped responding to F1 after `set_keymap({"ring": "f2"})`, and F2 then dispatched it. [Pinned keymap](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L4011) | Section 2.1. `keymaps.ndjson` |
| System commands and the interrupt hint | The default system commands were Theme, Quit, Keys, Maximize and Screenshot. With a widget maximized, Minimize replaced Maximize. Ctrl+C showed the notification “Do you want to quit?” with the text “Press **ctrl+q** to quit the app”. [Pinned system commands](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L1318) · [Pinned interrupt hint](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/app.py#L3990) | Section 2.1. `system-commands.ndjson` |
| Fuzzy command ranking | The pinned matcher scored `qt` against `Quit` at 3.75 and highlighted offsets 0 and 3. It scored `Theme` at 0. Termite matches each whitespace-separated term as a substring. [Pinned matcher](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/fuzzy.py#L155) | Section 2.1. `command-fuzzy.ndjson` |
| Component notifications | A 50%-wide Static received Resize with size and virtual size 20×3 at mount and 15×3 after a 30-column resize. Setting `display` and `visible` produced Hide and Show. Capturing the mouse produced MouseCapture. Moving capture to another widget produced MouseRelease on the first. [Pinned events](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/events.py#L183) | Section 2.1. `component-notifications.ndjson` |
| Deferred mounting | A Lazy subtree was absent at the first test frame and was mounted after two idle pauses. The pinned Reveal source mounts its children one at a time, scheduling each subsequent child with a 20 ms timer. [Pinned Lazy and Reveal](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/lazy.py) | Section 2.1. `deferred-mount.ndjson` |
| Item grids | With `min_column_width=10`, five items formed two columns at 25 cells, with widths of 12 and 13. They formed three columns of 10 at 30 cells and five columns at 52 cells, with widths of 10, 10, 11, 10 and 11. [Pinned ItemGrid](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/containers.py#L257) | Section 2.2. `item-grid.ndjson` |
| Scroll anchoring | An anchored VerticalScroll stayed at `max_scroll_y` 7 after 11 appends. After a scroll to the top, one more append left the offset at 0 with a maximum of 8. [Pinned anchor](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widget.py#L800) | Section 2.2. `scroll-anchor.ndjson` |
| Editor cursor decorations | The TextArea defaults to `highlight_cursor_line`, `match_cursor_bracket` and `cursor_blink`. With the caret on the opening brace at (0, 8), the matched partner was at (2, 0). [Pinned TextArea reactives](https://github.com/Textualize/textual/blob/5e5b7ef58b8c5572c13a3ff9027d756623661495/src/textual/widgets/_text_area.py#L508) | Section 3.2. `editor-cursor-decorations.ndjson` |
