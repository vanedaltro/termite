# styling-and-motion Specification

## Purpose
Define clock-driven animation and transitions across Termite session APIs.

## Requirements

### Requirement: Animation and transitions
Animations SHALL support timed and speed-based changes to supported visual and geometric properties, easing, delays, completion, cancellation, interruption and reduced motion. Headless sessions SHALL accept a controlled clock.

#### Scenario: Animation and transitions conformance
- GIVEN a delayed transition is configured to move a panel and change its color
- WHEN the clock advances to the midpoint then reduced motion is enabled
- THEN the midpoint matches the easing curve and the panel resolves to the final state without extra motion

### Requirement: Stylesheet cascade
Stylesheets SHALL support type, ID, class, universal and state selectors, child and descendant combinators, nesting, variables, specificity, source order, importance and initial-value reset. Diagnostics SHALL identify invalid declarations with source positions.

#### Scenario: Stylesheet cascade conformance
- GIVEN three rules set the foreground of a focused button with conflicting priority
- WHEN the stylesheet is applied and focus moves to that button
- THEN the style resolves to the documented winning declaration, with the original theme available as a fallback

#### Scenario: Nested selector lists and atomic reload
- GIVEN a stylesheet groups containers and uses nested descendant, child, and same-node state selectors
- WHEN the stylesheet is applied
- THEN each nested selector uses its matching enclosing scope and the cascade accounts for the full selector's specificity
- AND a later reload with an invalid nested declaration reports its original UTF-8 byte offset and retains the previous stylesheet

#### Scenario: State selectors drive painting and layout
- GIVEN rules use focus-within and hover to style a scroll region and its controls
- WHEN focus moves to an outside widget and the pointer moves between the scroll region and controls
- THEN queries and styles use the current focus path and routed hover target
- AND layout is recomputed if the state changes a scrollbar gutter or content alignment affects measurement
- AND terminal blur or disabling mouse reports clears hover

#### Scenario: Scope a rule to the inline viewport
- GIVEN a stylesheet and component query use an inline state selector
- WHEN the same view is drawn in inline, fixed, fullscreen and headless viewports
- THEN only the inline viewport applies the rule and returns the inline query matches
- AND suspending or resuming the inline terminal preserves the selector state

#### Scenario: Query focus capability independently of enabled state
- GIVEN a view has a disabled button, a focusable editor, and a plain node
- WHEN a stylesheet or component query uses `:can-focus`
- THEN the button and editor match the capability
- AND the button remains disabled and cannot receive focus
- AND registering or unregistering the plain node as a text recipient updates its match and layout
- AND a replacement mount cannot inherit the previous owner's registration

#### Scenario: A standalone toggle exposes its disabled state
- GIVEN a mounted checkbox and switch have disabled single items
- WHEN a query and stylesheet match `:disabled`, `:enabled`, or `:can-focus`
- THEN both toggles match disabled and focus-capable and remain outside Tab traversal
- AND enabling their items updates query, paint, geometry and keyboard activation without remounting
- AND disabled items in a radio group remain item state

#### Scenario: Query color policy and resolve final frame colors
- GIVEN rules use `:ansi` and `:nocolor` to select styles and visibility
- WHEN a caller switches between native and RGB palette handling and toggles the no-color preference
- THEN the query and cascade match the two states independently, with monochrome depth also activating `:nocolor`
- AND affected geometry and focus reconcile before the next frame is inspected
- AND native no-color uses terminal defaults, while RGB no-color projects explicit foreground, background and underline colors to grayscale within the configured depth
- AND a malformed policy request preserves the previous matches, geometry and snapshot bytes

#### Scenario: Sample host no-color preference explicitly
- GIVEN the caller requests a host environment sample and `NO_COLOR` is present with an empty value
- WHEN the policy is applied
- THEN `:nocolor` matches and the selected palette handling controls the color projection
- AND the sampled preference remains in effect until the next explicit policy update
- AND headless requests with explicit policy values yield the same snapshots across installed consumers

#### Scenario: Structural selectors follow displayed siblings
- GIVEN a view contains siblings of different component types and a pane switcher
- WHEN a caller reorders the siblings or selects another pane
- THEN styles and queries recompute first, last, type position and parity from the displayed child order
- AND an inactive pane does not occupy a displayed sibling position

#### Scenario: Count visible siblings for parity
- GIVEN a displayed first child is hidden and another child uses `display: none`
- WHEN the stylesheet and query resolve structural selectors
- THEN the hidden displayed child remains first and the next visible child is odd
- AND the excluded child contributes to neither position order
- AND a visibility declaration using parity resolves against displayed order before painting and queries use visible parity

#### Scenario: Match a component with no displayed children
- GIVEN a component has one mounted child and a rule gives empty components a different surface color
- WHEN the stylesheet switches the child from hidden visibility to `display: none`
- THEN the parent starts matching `:empty` and receives the empty-state color
- AND the child remains available to ordinary component queries
- AND `:empty` in a display declaration uses the active child list before stylesheet exclusions

#### Scenario: Stylesheet variables and live tokens
- GIVEN a stylesheet defines a multi-value alias and references a registered theme token
- WHEN the stylesheet is applied and the runtime token changes
- THEN the alias supplies the declaration values and the token users update to the new color
- AND a reload with an unresolved dollar reference reports its source offset and retains the current stylesheet

#### Scenario: Animate a changed stylesheet property from its current sample
- GIVEN a mounted component has separate stylesheet transitions for opacity, width, and color
- WHEN a class or pseudo-class changes the winning values
- THEN each property follows its delay, duration, and easing on the session clock
- AND paint and hit testing use the same sampled geometry
- AND reversing or replacing the target starts from the current sample and discards the previous work
- AND enabling reduced motion applies the current winning targets immediately

#### Scenario: Resolve discrete transitions and keep updates atomic
- GIVEN a winning transition list names both a hyphenated property and a discrete property
- WHEN the stylesheet changes their targets and then receives an invalid reload
- THEN both property names resolve through the cascade and discrete values change at the end of their intervals
- AND the invalid reload preserves the previous stylesheet and queued transitions
- AND unmounting removes outstanding work for that generation

#### Scenario: Apply responsive breakpoint classes
- GIVEN an application declares ordered horizontal and vertical breakpoint thresholds with class names
- WHEN the session starts or the terminal is resized across a threshold
- THEN the active screen SHALL carry exactly one class per declared axis, chosen by the largest threshold not above the current size
- AND selectors using those classes SHALL restyle and relayout in the same frame
- AND a screen-level declaration SHALL override the session-level declaration, while sessions without breakpoints keep their existing classes

### Requirement: Theme tokens and switching
Termite SHALL support built-in light and dark themes, custom palettes and semantic tokens, style serialization and runtime switching. Styles SHALL resolve truecolor, indexed and named colors, terminal defaults and supported text modifiers, including optional underline color.

#### Scenario: Theme tokens and switching conformance
- GIVEN a theme defines a semantic accent and a terminal advertises only indexed color
- WHEN the user switches theme
- THEN token users change together and the frame uses the documented indexed fallback

#### Scenario: Derived tokens follow the effective palette
- GIVEN a stylesheet uses shade and muted tokens with a selected palette
- WHEN the palette changes or a runtime override replaces a base color
- THEN derived values are recomputed from the effective colors and the active appearance
- AND an explicit derivative in the palette or session takes precedence over the generated value
- AND indexed and terminal default shades retain their terminal color before export and quantization

#### Scenario: Semantic paint roles use the current background
- GIVEN a named palette exposes automatic, attenuated, and translucent paint roles
- WHEN widgets reference those roles over contrasting or layered backgrounds
- THEN automatic foreground roles choose contrast before applying opacity
- AND a declaration percentage multiplies the role opacity
- AND explicit overrides and terminal defaults take precedence where specified
- AND the installed clients report the resulting cells and preserve their text targets

#### Scenario: Attributes survive drawing and keep legacy snapshots compatible
- GIVEN attributed text includes a wide grapheme and a logical link target
- WHEN the renderer composes the text and a later frame changes only its attributes
- THEN both columns of the grapheme carry the resolved attributes and the link remains actionable
- AND clipping and replacement handle the complete grapheme and its attributes together
- AND extended inspection exposes the change while the ABI 1 snapshot retains its original encoding
- AND each output profile applies its documented attribute support and fallbacks

#### Scenario: Continue browser text blinking across frame updates
- GIVEN a browser displays slow and rapid blinking text alongside changing content
- WHEN successive frames replace the displayed cells
- THEN both blink speeds SHALL retain their phase across the updates
- AND reduced-motion mode SHALL display both glyphs steadily

#### Scenario: Clip SVG glyph ink to its allocated cells
- GIVEN a static export contains an italic glyph or a wide grapheme beside blank cells
- WHEN the snapshot renders to SVG
- THEN each glyph SHALL paint only inside its allocated cells
- AND a wide grapheme SHALL remain one text element spanning its complete allocation

#### Scenario: Preserve decoration colors in rasterized SVG
- GIVEN a static export contains explicitly colored underlined spaces and wide graphemes beside concealed text
- WHEN the SVG is rasterized at its native dimensions
- THEN each underline row SHALL preserve its resolved color across the glyph's allocated columns
- AND concealed text SHALL retain its background without glyph or decoration ink

#### Scenario: Inline overrides follow grapheme boundaries
- GIVEN a rich-text or markup run overrides an inherited attribute and a grapheme crosses a span boundary
- WHEN the app wraps, clips or scrolls the run
- THEN the grapheme uses the style, attributes and action target of its first code point
- AND explicitly cleared attributes stay cleared while omitted attributes inherit
- AND closing an overlapping markup tag restores the remaining open styles

#### Scenario: Markdown inline styles survive link navigation
- GIVEN a Markdown view has emphasis, strong emphasis, and strikethrough in link text
- WHEN the link wraps and keyboard navigation focuses it
- THEN inline italic, bold, and strike remain distinct and combine for nested runs
- AND focus changes the link background while preserving its decoration and activation target

#### Scenario: Text flags inherit through the widget tree
- GIVEN a parent stylesheet supplies text modifiers and underline color
- WHEN a descendant supplies additional flags, clears a flag, or moves focus out of an ancestor selector
- THEN flags and underline color resolve from ancestors to the current widget
- AND the descendant's local inline style still controls its legacy bold value unless a local important rule overrides it

#### Scenario: Log text retains attributes through formatting and history changes
- GIVEN a log receives attributed markup, spans and rendered cells
- WHEN it applies highlighting, wraps text, trims history or scrolls across a wide glyph
- THEN visible graphemes retain their attributes and targets
- AND deferred writes keep those attributes when the viewport becomes available

#### Scenario: Table inline attributes follow keyed cells
- GIVEN a styled table cell contains attributed spans and a wide glyph
- WHEN the table wraps its row, changes selection, sorts, or narrows its viewport
- THEN the attributes stay with the visible glyphs of the keyed cell
- AND selection continues to use the table's color and bold priorities
- AND clipping a wide glyph clears its complete footprint and attributes

#### Scenario: Standalone links retain decoration and activation
- GIVEN a focusable text node contains a URL span with default, hover and focus styles
- WHEN the user focuses it, activates it with Enter or clicks a visible link cell
- THEN the styled glyphs retain the URL target and activation returns that URL
- AND the unlinked and clipped cells remain outside its pointer region
- AND opt-in OSC 8 output preserves each linked glyph's resolved attributes
- AND hyperlink painting and removal SHALL apply the same documented display fallbacks as ordinary terminal painting

#### Scenario: Calendar event styles follow dates through an update
- GIVEN a mounted calendar has featured dates and events with per-date styles
- WHEN the application replaces its events or navigates to another month
- THEN the styles change on their dates while the mounted selection is retained on replacement
- AND the focused selection keeps its background and the event's remaining style
- AND an invalid date leaves the current calendar and styles intact

#### Scenario: Calendar headers and adjacent dates have independent styles
- GIVEN a calendar with custom day and header styles, visible adjacent-month dates, and compact sizing
- WHEN a caller suppresses a header or changes the displayed month
- THEN the visible headings use their own styles and the grid occupies the weeks intersecting the displayed month
- AND adjacent dates inherit the day style with their surrounding-date and event overrides
- AND clicking a visible adjacent date selects it and lays out the newly displayed month
- AND omitting presentation options preserves the two default headings and six-week grid with blank adjacent dates

#### Scenario: Palette registration and serialization
- GIVEN a caller registers a named palette with widget styles, an appearance and semantic colors
- WHEN the caller selects the palette and reads the current theme state
- THEN stylesheets can match the selected appearance and resolve its tokens
- AND the caller can register the serialized styles and tokens under a new name
- AND explicit session token overrides remain effective across theme switches

#### Scenario: Opaque color formats and contrast
- GIVEN a stylesheet mixes named colors, RGB and HSL syntax, explicit ANSI or indexed colors, and automatic foreground color
- WHEN the scene is drawn with truecolor, indexed, or monochrome output
- THEN compatible explicit palette indices are preserved and other colors use the documented terminal fallback
- AND automatic foreground selects black or white against a known background

### Requirement: Decorations and state styling
Widgets SHALL support per-edge borders, collapsed borders, styled titles and subtitles, outlines, keylines, hatches, backgrounds, tints, cell opacity, text and link styles, scrollbar styles, and pointer hints where supported.

#### Scenario: Overlapping borders share junction cells
- GIVEN panes overlap by one border cell and the stylesheet enables border merging
- WHEN the compositor paints the overlapping edges
- THEN exact mode uses a matching Unicode junction when available and fuzzy mode resolves incompatible strokes to supported junctions
- AND the later border controls the cell style and the existing pane order controls hit testing
- AND the shared glyphs clip and recompute on resize

#### Scenario: Specialized edges use the widget and backdrop colors
- GIVEN a widget has a border or outline with a specialized glyph family
- WHEN it paints over a backdrop with different colors
- THEN edge cells use the widget or underlying background according to their glyph role
- AND reversed edge cells use the appropriate background as the glyph color
- AND panel and tab captions use their default inversions and allow explicit color overrides
- AND layout and hit geometry remain tied to the enabled edges

#### Scenario: Border and outline shorthands combine independent fields
- GIVEN a stylesheet decorates a widget over a known background
- WHEN a border or outline declares its line family, color, and percentage in any order
- THEN the cascade applies the resolved family and composites the color with the combined opacity
- AND an opacity-only declaration uses the default solid bright green line
- AND a disabled edge releases border space and an invalid reload preserves the last valid declarations

#### Scenario: Cascade scrollbar presentation

- GIVEN a scroll region matches scrollbar sizing and color declarations from multiple selectors
- WHEN the viewport is arranged and the pointer moves over or drags a scrollbar
- THEN the winning thickness and visibility determine the content viewport
- AND the track, thumb and corner use the winning colors for the current interaction state

#### Scenario: Decorations and state styling conformance
- GIVEN a focused widget with a translucent background, titled border and link overlaps styled cells
- WHEN the scene is drawn with reduced terminal capabilities
- THEN the resulting cells preserve clipping and use the documented decoration fallbacks

#### Scenario: Stylesheet alpha colors composite across layers
- GIVEN a layer or modal draws translucent foreground and background colors over an already painted cell
- WHEN the scene is drawn in truecolor, indexed, or monochrome mode
- THEN the painted glyph uses the composited cell colors before the terminal color fallback is applied
- AND a wide glyph retains one consistent style through its continuation columns

#### Scenario: Widget backgrounds and tints cover clipped surfaces
- GIVEN a container has a background fill, a background tint and a whole-widget tint
- WHEN the container and its descendants are painted above another layer
- THEN the fill and background tint cover all visible cells in the container, including blank cells
- AND the whole-widget tint applies to the resulting foreground and background channels
- AND clipping preserves partially covered wide glyphs and metadata for text that remains visible

#### Scenario: Hatches and outline edges preserve layout
- GIVEN a widget uses a hatch and a shorthand outline with a more specific override on one edge
- WHEN the widget is painted and part of it lies outside its visible clip
- THEN the hatch textures visible blank cells and leaves text and wide glyphs visible
- AND the outline uses the winning edge declarations and covers content only along the visible widget edges
- AND neither decoration changes the widget's allocated geometry

#### Scenario: Border edges reserve content geometry
- GIVEN a widget has a shorthand border with per-edge overrides and a competing outline
- WHEN it is arranged, or a state change changes its border
- THEN its enabled border edges reserve cells and win over outlines on those edges
- AND descendants, widget input and scrollbars use the remaining content area
- AND the widget retains its outer bounds for border hit testing
- AND a small viewport can reduce the content area to zero cells

#### Scenario: Titles and subtitles decorate border edges
- GIVEN a bordered widget has a title and subtitle with independently styled text
- WHEN the viewport narrows or the caption is updated
- THEN captions preserve border corners and truncate on grapheme boundaries
- AND alignment, colors and supported text attributes resolve from the stylesheet and caption spans
- AND an update preserves the widget identity and allocated geometry

#### Scenario: Keylines join in the space around children
- GIVEN a container has a keyline and multiple children separated by gutters
- WHEN the children move, overlap, or scroll within the viewport
- THEN the keyline connects visible edges in free cells outside the children's bounds
- AND the container's clip limits the keyline without shifting layout or widget hit targets

#### Scenario: Widget and text opacity compose independently
- GIVEN a decorated widget contains a second translucent widget above an existing scene
- WHEN the scene is painted
- THEN each widget's opacity blends its painted subtree as a group with its backdrop
- AND text opacity changes only its widget's content foreground
- AND zero widget opacity reveals the backdrop while preserving layout
- AND a zero-opacity modal preserves complete backdrop glyphs and their attributes across its clip boundary while keeping suspended text targets inactive
- AND zero text opacity hides complete graphemes and their text targets while keeping their background

#### Scenario: Paint widget parts with independent styles
- GIVEN a widget has style overrides for named parts
- WHEN its cursor, focus, hover or selection changes or a stylesheet reloads
- THEN each part SHALL resolve its own style against the current widget state
- AND paint, measurement and pointer targeting SHALL use the same arranged geometry
- AND applying paint overrides SHALL preserve the mounted identity and retained widget state

#### Scenario: Highlight an editor's active line and matching bracket
- GIVEN an editor has distinct active-line and matching-bracket treatments
- WHEN the caret moves onto a bracket and then to another line
- THEN the editor SHALL paint the active line and matching bracket using their configured styles
- AND moving away SHALL clear the old match and move the active-line treatment
- AND both treatments SHALL preserve selection and grapheme geometry across resize

#### Scenario: Action links repaint independently on hover
- GIVEN a rich-text widget contains multiple inline actions and an external URL
- WHEN the pointer moves from one action to another inside the widget
- THEN each action uses normal or hover styles according to its visible glyph run
- AND external URL styling and keyboard and pointer activation keep their existing target semantics
- AND losing terminal focus clears the hover style

#### Scenario: Pointer shapes follow the styled pointer target
- GIVEN a child and its container declare pointer styles
- WHEN the pointer moves over the child or an application captures the pointer
- THEN the nearest non-default shape for the target resolves through the stylesheet cascade
- AND disabling mouse reports or losing terminal focus clears the hint
- AND a browser applies the resolved shape even when the frame cells do not change
- AND an opted-in Kitty OSC 22 terminal restores the previous shape when the session closes

#### Scenario: Interactive widgets and scrollbar drags supply pointer defaults
- GIVEN a view contains buttons, editors, choice controls, tab headers, links and scrollbars
- WHEN the pointer moves between their visible interactive regions
- THEN their built-in shapes describe the available interaction when a stylesheet supplies no override
- AND a captured scrollbar thumb retains the grabbing shape outside its track until release
- AND after release the hint is resolved again at the release coordinates
- AND an uncaptured pointer outside the current viewport or active modal has no target or shape, even if a popover extends there

#### Scenario: Stylesheet text flow controls static text and its geometry
- GIVEN labels, rich text and button captions use word wrapping, alignment and overflow declarations
- WHEN the stylesheet changes or a state selector changes an overflow rule
- THEN the column measures the wrapped text with the same rules used to paint it
- AND clipping, folding and ellipsis preserve grapheme boundaries
- AND leading spaces use their columns on the first line before overflow is applied
- AND ellipsis mode marks overflow caused by trailing spaces on a paragraph's final line
- AND justified paragraphs distribute space on soft lines while the final line retains start alignment
- AND visible link and action targets follow the laid-out text, with no target on a generated ellipsis

#### Scenario: Opt into paragraph wrap trimming
- GIVEN a rich-text paragraph has leading whitespace and enables wrap trimming
- WHEN it is wrapped, resized, or scrolled by visual rows
- THEN each displayed row starts at the first non-whitespace glyph or nonbreaking space
- AND each authored blank hard line keeps one row
- AND measurement, attributed cells, and inline targets follow the trimmed rows
- AND the original spans remain available when a matching nowrap rule disables trimming

#### Scenario: Expand literal tabs in rendered text
- GIVEN plain and attributed content contain literal tabs after ASCII, wide, or combining graphemes
- WHEN the content is measured and painted in an unconstrained box or reflowed into a narrower viewport
- THEN each tab advances to the next eight-cell stop on its source line
- AND styles do not change the stop, and intrinsic width and row measurement agree with paint
- AND visible padding cells keep the tab's style and action target, while the source retains its tab bytes

#### Scenario: Pad lines without changing the box model
- GIVEN a text surface has component padding and a stylesheet declares `line-pad`
- WHEN it measures intrinsic width and wraps at a constrained width
- THEN the per-line pads contribute to intrinsic width and the remaining width determines wrapping and alignment
- AND narrow columns reduce the pads symmetrically before clipping glyphs
- AND only painted text cells can activate the inline targets
- AND nowrap folding measures and paints the same number of unpadded rows
- AND an invalid value preserves the previous stylesheet and `initial` resets the pads

#### Scenario: Markdown navigation uses the styled viewport
- GIVEN a Markdown viewer wraps its contents through stylesheet declarations
- WHEN the user jumps to a heading, changes the text flow or resizes the viewport
- THEN the heading remains at the top until the user scrolls
- AND normal scrolling clamps to the reflowed extent
- AND pointer and keyboard navigation use the same visible link cells

#### Scenario: Soft-wrapped editors use visual row navigation
- GIVEN a multiline editor enables soft wrapping through its option or the stylesheet
- WHEN the viewport wraps its document or the user navigates, selects, or edits the document
- THEN the caret and selection map to grapheme boundaries in the unchanged logical document
- AND vertical movement and scrolling use the same visual rows used to paint the editor
- AND a line number is painted once for each logical line

#### Scenario: Editor drags follow the text viewport
- GIVEN the contents of a field or document editor extend beyond its visible bounds
- WHEN the pointer presses a visible cell and drags past an edge
- THEN selection boundaries map to logical graphemes with the current viewport offset
- AND pointer capture keeps the drag with the editor and scrolls toward the edge
- AND button release or terminal blur ends capture

### Requirement: Fallback color tokens

A session SHALL accept fallback color tokens (`token` with `"fallback": true`, ABI 1.137, and `Session::set_fallback_color_token` in Rust) that resolve like explicit tokens while no selected palette defines the name. Tokens SHALL resolve in the order fallback, then selected palette, then explicit session tokens, so a palette switch replaces every fallback the palette defines and explicit tokens keep precedence. A `token` request without the field SHALL behave as before.

#### Scenario: A theme switch replaces every fallback

- GIVEN the dark palette's colours registered as fallback tokens, a fallback `brand` token, an explicit `pinned` token and a label painted with `$boost` on `$panel`
- WHEN the session switches to the light theme
- THEN `theme_state` reports every light palette token, `brand` and `pinned` keep their colours and the label is painted with the light boost and panel colours
- AND switching back to dark paints the dark colours again, while an explicit `panel` token overrides both palettes

#### Scenario: Fallbacks match explicit tokens without a palette

- GIVEN two sessions without a palette, one with an explicit `panel` token and one with the same fallback token
- WHEN both draw a label with `background: $panel`
- THEN the frames are identical

#### Scenario: Replay through the language APIs

- GIVEN the `theme-fallback-tokens` fixture with fallback and explicit tokens
- WHEN it replays and switches to light and back to dark
- THEN the cells and `theme_state` tokens follow the selected palette for fallbacks and keep the explicit accent

### Requirement: Contrast ratio computation
Termite SHALL compute WCAG 2.x contrast ratios from relative luminance: sRGB channels linearized with the 0.04045 threshold and 2.4 exponent, weighted 0.2126, 0.7152 and 0.0722, and the ratio `(L1 + 0.05) / (L2 + 0.05)`. It SHALL classify ratios against AA (4.5:1) and AAA (7:1) for text and 3:1 for non-text indicators.

#### Scenario: Known ratios
- GIVEN the colour pairs black on white, `#777777` on white and white on white
- WHEN their contrast ratios are computed
- THEN they SHALL be 21.0, 4.48 to two decimals, and 1.0, and `#777777` on white SHALL fail AA

### Requirement: Palette and frame contrast checks
Termite SHALL check a palette's text tokens on its fill tokens and its widget styles with the `theme_contrast` operation, and SHALL audit a rendered frame for text runs below a level with the `contrast_audit` operation. Colours SHALL be measured after the session's palette resolution and depth quantization, and colours that depend on the terminal's native palette SHALL be reported as unknown.

#### Scenario: A low-contrast label is found
- GIVEN a stylesheet that paints a label `#666666` on `#333333`
- WHEN `contrast_audit` runs at level AA
- THEN it SHALL report the label's key, rectangle, colours and a ratio below 4.5

#### Scenario: A palette report
- GIVEN the built-in `light` palette
- WHEN `theme_contrast` runs at level AA
- THEN the reply SHALL list every checked pair with its ratio and SHALL report `accent` and `muted` on `panel` as failing

### Requirement: High-contrast palettes
Termite SHALL provide the built-in palettes `high-contrast-dark` and `high-contrast-light` with the same base tokens as `dark` and `light`, and SHALL reserve their names. Every text token SHALL reach 7:1 on `background`, `surface` and `panel`.

#### Scenario: High-contrast palettes meet AAA
- GIVEN each high-contrast palette
- WHEN the palette check runs at level AAA
- THEN every checked pair SHALL pass

#### Scenario: Reserved names
- GIVEN a custom palette registered under the name `high-contrast-dark`
- WHEN it is registered
- THEN registration SHALL fail with an invalid theme error

### Requirement: Colourblind-safe palettes
Termite SHALL provide the built-in palettes `colorblind-dark` and `colorblind-light` with the same base tokens as `dark` and `light`, and SHALL reserve their names. Every text token SHALL reach 4.5:1 on `background`, `surface` and `panel`, and `success`, `warning` and `error` simulated for protanopia, deuteranopia and tritanopia at full severity SHALL stay at least 0.09 apart in OKLab.

#### Scenario: Colourblind palettes meet AA
- GIVEN each colourblind palette
- WHEN the palette check runs at level AA
- THEN every checked pair SHALL pass

#### Scenario: Severity colours stay apart
- GIVEN `colorblind-dark` and `colorblind-light`
- WHEN success, warning and error are simulated for each colour-vision deficiency
- THEN every pair SHALL be at least 0.09 apart in OKLab

### Requirement: Reduced motion covers every animation
Reduced motion SHALL apply to every runtime animation listed in the accessibility design's audit, SHALL stop SGR slow and rapid blink in terminal output, and SHALL be readable by applications through a getter in Rust, the scene protocol, and the Python and Go application layers. Applications SHALL be able to sample a `reduced-motion` preference from `TERMITE_ACCESSIBILITY` when they opt in.

#### Scenario: Blink stops under reduced motion
- GIVEN a label styled with slow blink in a live terminal session
- WHEN reduced motion is enabled and the frame is written
- THEN the output SHALL contain no SGR 5 or SGR 6 sequence and the label text SHALL stay visible

#### Scenario: Apps read the flag
- GIVEN a session with reduced motion enabled through the scene protocol
- WHEN a Python app, a Go app and a Rust app read the reduced-motion state
- THEN each SHALL read true
