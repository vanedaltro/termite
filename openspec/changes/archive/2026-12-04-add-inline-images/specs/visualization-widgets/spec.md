## ADDED Requirements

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
