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
