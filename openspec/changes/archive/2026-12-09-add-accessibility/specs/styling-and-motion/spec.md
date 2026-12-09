## ADDED Requirements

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
