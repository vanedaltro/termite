# visualization-widgets Specification

## Purpose
Define terminal indicators, charts, drawing primitives, calendars, and decorative cell art.

## Requirements

### Requirement: Progress and indicators
Termite SHALL provide progress bars, gauges, inline gauges and determinate and indeterminate busy indicators with labels and terminal-safe style defaults. A loading indicator SHALL be usable on its own or as a cover over a mounted component.

#### Scenario: Progress and indicators conformance
- GIVEN an unknown-length operation reports a total and begins reporting progress
- WHEN the indicator is updated
- THEN it switches to a bounded determinate value without losing the label

#### Scenario: A thin line gauge reflows on resize
- GIVEN a determinate line gauge has a styled label and separate symbols and styles for each segment
- WHEN the gauge is drawn or its available width changes
- THEN it places the label before a single-row track and calculates the filled segment from the remaining number of cells
- AND the track renders the configured symbols and styles and clamps progress to the total
- AND an invalid segment symbol leaves the previous mounted scene intact

#### Scenario: Render a fractional gradient progress bar with separate status slots
- GIVEN a progress presentation has a gradient, fractional progress and a configured track style
- WHEN it is drawn or its available width changes
- THEN the visible filled and partially filled cells use gradient colors and the unfilled cells use the track style
- AND the percentage and ETA can be enabled independently of one another and of the track
- AND a missing total displays unknown progress while a zero total displays completion
- AND changing the total resets the ETA estimate

#### Scenario: Automatically animate an indicator with a reduced-motion fallback
- GIVEN a standalone loading indicator or a default loading cover is visible
- WHEN the clock advances through animation phases
- THEN the centered indicator repaints with distinct phase styles within the clipped region
- AND enabling reduced motion presents a static loading label and stops periodic repaints

#### Scenario: Cover a component while keeping its retained scene
- GIVEN a mounted scroll container with a focused control, an editor and a sibling outside the container
- WHEN loading begins with a default or custom cover
- THEN the cover follows the container's clipped geometry across resize
- AND covered descendants receive no pointer or keyboard actions while outside controls remain usable
- AND clearing loading restores the current child content and its retained scroll state
- AND unmounting and replacing the owner does not transfer the old cover

### Requirement: Charts and sparklines
Termite SHALL provide bar and grouped bar charts, sparklines, and line and scatter series with axes, labels, bounds, legends and selectable cell and subcell marker modes.

#### Scenario: Charts and sparklines conformance
- GIVEN a chart contains multiple series and points outside configured axis bounds
- WHEN the viewport is resized
- THEN visible points remain clipped to the plot and axis and legend handling follow documented space rules

#### Scenario: A sparkline distinguishes missing and zero samples
- GIVEN an enhanced sparkline has a zero lower bound, missing, zero and styled numeric samples, and configurable fill symbols
- WHEN it is drawn right to left and resized in both dimensions
- THEN missing samples display the missing-data symbol across the available rows
- AND numeric samples keep their style and scale to the available height
- AND the earliest sample stays at the right edge and zero uses the empty fill symbol
- AND invalid symbol widths or inverted bounds leave the previous scene intact

#### Scenario: Preserve plot geometry as the legend appears or hides

- GIVEN a chart has styled axis ticks, named and unnamed datasets, and an overlay legend with size limits
- WHEN the plot is resized and either legend limit is exceeded
- THEN the chart SHALL keep both datasets plotted relative to the available axes and bounds
- AND the legend SHALL show only named datasets when it fits and be hidden when it exceeds either limit
- AND toggling the legend within one viewport SHALL leave dataset projection unchanged

#### Scenario: Rebucket a sparkline when the viewport changes
- GIVEN a sparkline selects maximum, minimum, or mean for a series longer than its allocated width
- WHEN it is drawn and resized
- THEN each column represents the reducer applied to its corresponding bucket across the full source
- AND the fractional mean is preserved when calculating the bar height
- AND existing individual-sample views retain their original display

#### Scenario: Plot fractional data with a configurable area baseline

- GIVEN a chart has finite fractional bounds and line and area series with the same points
- WHEN the area series configures its Y fill baseline
- THEN both series SHALL use the same projected geometry
- AND the area fill SHALL extend from each visible segment toward the configured baseline within the plot clip
- AND invalid bounds or non-finite coordinates SHALL leave the existing scene intact

#### Scenario: Compose marked datasets in plot order
- GIVEN compatible datasets use the same subcell mode and a later dataset uses a different mode
- WHEN the chart projects their values into the visible plot and resizes
- THEN compatible datasets combine occupied positions with later colors taking precedence
- AND incompatible markers replace the glyph where they land
- AND series without a named mode use their existing cell glyph

### Requirement: Canvas and drawing primitives
Termite SHALL provide a cell canvas for points, lines, rectangles, circles, maps, labels, layers and supported subcell markers, along with fill and clear operations.

#### Scenario: Canvas and drawing primitives conformance
- GIVEN a layered canvas draws intersecting shapes and text over an existing scene
- WHEN a clipped region is filled and another is cleared
- THEN cells and styles match the defined operation order without changes outside the clipped region

#### Scenario: Paint a marker batch over an existing drawing
- GIVEN a canvas has ordered marker batches and ordinary drawing commands
- WHEN colored positions overlap inside one cell
- THEN half blocks retain each half's latest color
- AND other subcell patterns combine occupied positions with the latest foreground
- AND a later glyph can use a previously painted block as its background
- AND an ordinary clear removes a batch's occupied glyphs within its bounds

### Requirement: Calendar and decorative rendering
Termite SHALL offer month calendar rendering, featured day styles, date navigation and generic bitmap-like cell art. Project-specific logos and mascots are upstream assets with Termite-owned or user-supplied equivalents.

#### Scenario: Calendar and decorative rendering conformance
- GIVEN a highlighted date in a leap-year month is drawn along with an app-provided symbol pattern
- WHEN the viewport is resized
- THEN the date remains in the correct weekday column and the pattern clips to its area

### Requirement: Inline raster images
Termite SHALL provide an opt-in image node that shows a PNG or JPEG image in the area its layout gives it, through the native Rust API and the scene protocol shared by all six APIs. The node SHALL fit the image with `contain`, `cover`, `fill` or `none` and align it at the start, center or end of each axis. Invalid, unsupported or oversized images SHALL be rejected without changing the mounted scene.

#### Scenario: Fits and alignment are deterministic
- GIVEN a four by four PNG with red, green and blue quadrants and a transparent quadrant in a wide area
- WHEN it is drawn with `cover` and start or end vertical alignment, or with `contain` and end alignment
- THEN the cells show the top or the bottom of the cropped image, or the image at the right edge with background cells to its left, in every language API

#### Scenario: Images follow the layout
- GIVEN a mounted image without a fixed size
- WHEN the viewport resizes or the image is clipped by a scroll region
- THEN the image is refitted to the new area and only its visible cells are painted
- AND `widget_state` reports the new area and visible rectangle

### Requirement: Image cell fallback
Every image SHALL paint a deterministic subcell fallback of half blocks, quadrants or Braille dots into the frame, whatever protocol shows it, so snapshots and every terminal show the picture. Transparent subcells SHALL keep the cell's background.

#### Scenario: Paint the half-block fallback
- GIVEN the quadrant PNG in a headless session of four by two cells with the default fit and fallback
- WHEN the frame is drawn
- THEN the top row shows full blocks in red and green and the bottom row shows blue blocks and two cells that keep the background
- AND `widget_state` reports the `cells` protocol, the decoded and laid-out sizes and the alt text

#### Scenario: Quadrant and Braille fallbacks
- GIVEN the same image in two cells
- WHEN it is drawn with the quadrant or the Braille fallback
- THEN each cell shows the matching quadrant or Braille glyph with the colors of its subcells

### Requirement: Image file access
Image bytes SHALL be accepted as base64 data. File paths SHALL be refused unless the session enables one image directory, and a path that resolves outside that directory SHALL be refused.

#### Scenario: File paths need an opt-in directory
- GIVEN a session without an image directory
- WHEN a scene names an image file
- THEN the request fails and reports that file access is disabled
- AND after `image_options` enables a directory, a relative path inside it loads while `..` and absolute paths outside it fail
