## ADDED Requirements

### Requirement: Fallback color tokens

A session SHALL accept fallback color tokens (`token` with `"fallback": true`, ABI 1.NEXT, and `Session::set_fallback_color_token` in Rust) that resolve like explicit tokens while no selected palette defines the name. Tokens SHALL resolve in the order fallback, then selected palette, then explicit session tokens, so a palette switch replaces every fallback the palette defines and explicit tokens keep precedence. A `token` request without the field SHALL behave as before.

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
