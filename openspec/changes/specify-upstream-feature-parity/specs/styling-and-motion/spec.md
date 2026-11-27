## ADDED Requirements

### Requirement: Stylesheet cascade
Stylesheets SHALL support type, ID, class, universal and state selectors, child and descendant combinators, nesting, variables, specificity, source order, importance and initial-value reset. Diagnostics SHALL identify invalid declarations with source positions.

#### Scenario: Stylesheet cascade conformance
- GIVEN three rules set the foreground of a focused button with conflicting priority
- WHEN the stylesheet is applied and focus moves to that button
- THEN the style resolves to the documented winning declaration, with the original theme available as a fallback

### Requirement: Theme tokens and switching
Termite SHALL support built-in light and dark themes, custom palettes and semantic tokens, style serialization and runtime switching. Styles SHALL resolve truecolor, indexed and named colors, terminal defaults and supported text modifiers, including optional underline color.

#### Scenario: Theme tokens and switching conformance
- GIVEN a theme defines a semantic accent and a terminal advertises only indexed color
- WHEN the user switches theme
- THEN token users change together and the frame uses the documented indexed fallback

### Requirement: Decorations and state styling
Widgets SHALL support per-edge borders, collapsed borders, styled titles and subtitles, outlines, keylines, hatches, backgrounds, tints, cell opacity, text and link styles, scrollbar styles, and pointer hints where supported.

#### Scenario: Decorations and state styling conformance
- GIVEN a focused widget with a translucent background, titled border and link overlaps styled cells
- WHEN the scene is drawn with reduced terminal capabilities
- THEN the resulting cells preserve clipping and use the documented decoration fallbacks

### Requirement: Animation and transitions
Animations SHALL support timed and speed-based changes to supported visual and geometric properties, easing, delays, completion, cancellation, interruption and reduced motion. Headless sessions SHALL accept a controlled clock.

#### Scenario: Animation and transitions conformance
- GIVEN a delayed transition is configured to move a panel and change its color
- WHEN the clock advances to the midpoint then reduced motion is enabled
- THEN the midpoint matches the easing curve and the panel resolves to the final state without extra motion
