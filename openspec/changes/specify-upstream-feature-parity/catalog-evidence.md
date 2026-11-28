# Widget and style evidence for Milestone 6

This index records concrete case evidence toward the [pinned inventory](feature-inventory.md). Gallery step numbers refer to the checked-in [NDJSON fixture](../../../tests/fixtures/gallery-content.ndjson). Its [verifier](../../../tests/verify_workspace.py) checks expected replies and selected styled cells for each of the six staged APIs and compares their complete replies against Rust. The remaining checks column identifies limits on those assertions.

All six staged APIs passed the 204-step gallery locally on macOS 26.7 arm64, including the structural widget, Markdown, alignment, overflow, point drawing and tree assertions.

## Widget cases

| Pinned names or behavior | Shared fixture evidence | Remaining checks |
| --- | --- | --- |
| Input and MaskedInput | Gallery 7–14 checks field editing, suggestion application, the retained value and masked output | Explicit invalid submission and validator diagnostics |
| TextArea | Gallery 121–144 checks syntax colors, line numbers, edits, undo and redo, selection, copy and read-only behavior | Index applicable grammar profiles and add a fixture for caller-provided syntax if exposed |
| Markdown, MarkdownViewer and Markdown TOC | Gallery 102–112 checks heading data, heading navigation, link focus and activation. Gallery 194–195 checks static Markdown and bold emphasis | Link the cases to the release install fixtures |
| Log, RichLog and Pretty | Gallery 23–31 checks capacity, eviction and paused following. Rust's log-view tests cover structured-value formatting | Staged styled and structured log output |
| Button | Foundation counter checks button focus, activation and styled frames | Link the case to the release install fixtures |
| Checkbox and Switch | Gallery 145–154 checks independent toggle actions and selected state | Link the cases to the release install fixtures |
| RadioButton and RadioSet | Gallery 155–159 checks exclusive selection of an enabled member | Explicitly document individual and group equivalents |
| Select | Gallery 160–171 checks open, disabled option traversal, selection and close | Link the case to the release install fixtures |
| OptionList and SelectionList | Gallery 15–22 and 180–184 check option activation and multi-selection | Link the cases to the release install fixtures |
| ListItem, ListView and Ratatui List | Gallery 185–191 checks a list pane, activation by item key and selected state | Add retained selection and scroll checkpoints for long lists |
| Tree and DirectoryTree | Gallery 38–51 checks directory requests, expanded children and failed provider results. Gallery 196–204 checks plain tree expansion, collapse and child visibility | Link the cases to the release install fixtures |
| DataTable and Ratatui Table | Gallery 52–58 checks row selection, retained row key after reordering, and header and row cells | Add shared cell selection, horizontal scrolling and pinning behavior |
| Tab, Tabs, TabPane, TabbedContent and Ratatui Tabs | Gallery 73–84 mounts a tab container and exercises its nested pane | Assert tab navigation, visible tab labels, divider and active style |
| Collapsible and ContentSwitcher | Gallery 73–84 and 180–187 check collapse, focus recovery, reopening, editor retention and switching | Link the cases to the release install fixtures |
| Label, Static and Paragraph | Gallery 115–116 checks a static label following wrapped styled text. Gallery 194–195 checks end alignment and ellipsis at the cell boundary | Document the reusable static-content equivalent |
| Link | Gallery 2–6 checks styled text link activation | Document the standalone link equivalent and assert its focus and decoration states |
| Header and Footer | Gallery 72–84 checks the application title and active footer hint | Verify title and scoped hint changes in the same shared scene |
| Placeholder, Rule, Digits and Welcome | Gallery 192–193 checks muted placeholder, separator width, large digits and a title/subtitle pair | Document the public Termite names for the equivalents |
| ProgressBar, LoadingIndicator and Gauge | Gallery 66–69 and 174–175 checks determinate, phased, gauge and busy output | Index the inline indicator and determine whether it meets the LineGauge bar behavior |
| BarChart, Bar, BarGroup, Sparkline, Chart, Axis and Dataset | Gallery 66–71 and 176–177 checks samples, clipped line plotting, axes, grouped bars and series colors | Add a named axis or dataset label case |
| Canvas, Shape, Points, Line, Rectangle, Circle, Map, Clear and Fill | Gallery 66–67 and 172–179 checks clipping and layering, clear and fill, rectangle, circle, mapped coordinates and braille markers. Gallery 194–195 checks single and multiple points and clips an out-of-bounds point | Enumerate applicable marker modes |
| Monthly and CalendarEventStore | Gallery 61–65 checks leap-day selection and featured-date styling | Test event updates and the declared event-store equivalent |
| Logo, Mascot and Block | Custom drawing and cell-buffer paths provide building blocks for original artwork and framed content | Document the branded equivalents and verify the remaining titled border cases |

## Style cases

| Pinned style names or behavior | Evidence or implementation surface | Remaining checks |
| --- | --- | --- |
| `color`, `background`, `text_style` | The stylesheet parser accepts `color`, `background` and `bold`. Dashboard and authoring fixtures check selected color and bold outcomes | Index each supported modifier and the richer text style equivalents and fallbacks |
| Selector combinators, nesting, specificity, source order, importance and initial reset | [Nesting steps 2–5](../../../tests/fixtures/stylesheet-nesting.ndjson#L2) check descendant and direct-child matching, grouped-rule specificity, same-node focus, a same-specificity source-order tie, an important declaration, bold reset, UTF-8 diagnostic offsets and retained styles after rejection | Verify the same rules from final release installs and index initial resets across the remaining declarations |
| Stylesheet variables | [Variable steps 2–7](../../../tests/fixtures/stylesheet-variables.ndjson#L2) assert declaration value aliases, source-order definitions, scrollbar sizing and live updates to a runtime color. [Steps 8–19](../../../tests/fixtures/stylesheet-variables.ndjson#L8) assert diagnostic offsets, atomic reload, late runtime token registration and replacement of old definitions | Verify the same rules from final release installs |
| Light and dark themes, custom palettes, and semantic colors | [Theme steps 2–19](../../../tests/fixtures/theme-palettes.ndjson#L2) assert built-in selection, appearance selectors, token colors, and indexed and monochrome fallback. [Steps 21–39](../../../tests/fixtures/theme-palettes.ndjson#L21) assert registration, state serialization, replacement and token override precedence | Verify the same rules from final release installs and index palette token derivatives |
| `:focus`, `:focus-within`, `:blur`, `:hover`, `:enabled`, `:disabled`, `:empty` | [State steps 3–22](../../../tests/fixtures/stylesheet-states.ndjson#L3) assert query results, styled cells and focus- and hover-driven scrollbar layout. [Steps 23–41](../../../tests/fixtures/stylesheet-states.ndjson#L23) assert pointer capture, terminal blur and mouse report disablement | Verify the same rules from final release installs |
| `:first-child`, `:last-child`, `:first-of-type`, `:last-of-type`, `:odd`, `:even` | [Sibling steps 2–14](../../../tests/fixtures/stylesheet-siblings.ndjson#L2) assert query results and styled cells. [Steps 15–26](../../../tests/fixtures/stylesheet-siblings.ndjson#L15) assert recomputation after pane switches, keyed reordering and a paint-only stylesheet replacement | Verify the same rules from final release installs |
| `text_align`, `text_overflow`, `text_wrap` | Gallery 115–116 checks styled wrapping and wide cells. Gallery 194–195 checks end alignment and ellipsis | Link the cases to the release install fixtures |
| `align`, `box_sizing`, `content_align`, `height`, `layout`, `margin`, `max_height`, `max_width`, `min_height`, `min_width`, `padding`, `width` | Dashboard geometry and authoring fixtures cover parts of typed layout and sizing | Inventory the implemented constraints and add a sized scene for each named behavior |
| `dock`, `column_span`, `grid_columns`, `grid_gutter`, `grid_rows`, `grid_size`, `row_span` | Dashboard uses typed dock, grids, spans and gaps | Identify exact cell consequences for each property, including split reservations and resize |
| `display`, `layer`, `layers`, `offset`, `position`, `visibility` | Dashboard has typed layers and offsets, and gallery 85–101 checks animated positions | Add visibility, layout exclusion and hit order coverage |
| `overflow`, `scrollbar_gutter`, `scrollbar_size`, `scrollbar_visibility` | [Scroll region steps 2–31](../../../tests/fixtures/scroll-regions.ndjson#L2) exercise clipping, input, nested reveal and clamping. [Scrollbar style steps 3–6 and 17–32](../../../tests/fixtures/scrollbar-styles.ndjson#L3) assert visibility, thickness, stable gutter and resets | Cover overflow declarations and verify the final release installs |
| `background_tint`, `border`, `border_subtitle_align`, `border_subtitle_background`, `border_subtitle_color`, `border_subtitle_style`, `border_title_align`, `border_title_background`, `border_title_color`, `border_title_style` | The baseline styles and compositing tests establish styled cells | Add per-edge, collapsed, titled and subtitled border cases and tint composition |
| `hatch`, `keyline`, `opacity`, `outline`, `pointer`, `tint`, `text_opacity` | Gallery includes styled drawing and motion cases | Add property-specific rendering and pointer-capability cases |
| `link_background`, `link_background_hover`, `link_color`, `link_color_hover`, `link_style`, `link_style_hover` | Gallery covers link targeting, focus and activation | Add style assertions for link states and terminal fallback |
| `scrollbar_background`, `scrollbar_background_active`, `scrollbar_background_hover`, `scrollbar_color`, `scrollbar_color_active`, `scrollbar_color_hover`, `scrollbar_corner_color` | [Scrollbar style steps 4–16](../../../tests/fixtures/scrollbar-styles.ndjson#L4) assert base, active, hover and corner colors through pointer moves and a drag | Verify the same rules from final release installs |
