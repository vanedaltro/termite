## ADDED Requirements

### Requirement: Terminal graphics protocol images
A live terminal SHALL show an image's real image over its cell fallback with the Kitty graphics protocol, iTerm2 inline images or Sixel when that protocol is detected from the environment or forced for the session or the node, and SHALL show only cells otherwise. The image SHALL be drawn at its visible cells without moving the cursor or reading terminal replies.

#### Scenario: Forced protocols reach a live terminal
- GIVEN a fullscreen session in a pseudo-terminal with no detected protocol and an image below a label
- WHEN `image_options` forces Kitty and the frame is drawn twice
- THEN the first draw transmits the image once at its first cell with its cell size and the second draw sends no graphics
- AND forcing iTerm2 deletes the Kitty image and sends an inline PNG of the same cell size, and forcing Sixel clears and repaints the screen before sending Sixel data

#### Scenario: Encoders emit exact sequences
- GIVEN a one pixel and a two by two pixel image
- WHEN they are encoded
- THEN the Kitty, iTerm2 and Sixel sequences match the expected bytes, and Kitty data longer than 4096 bytes is split into chunks

### Requirement: Graphics image lifecycle
A protocol image SHALL be shown only while every visible cell still holds what the image painted. When an image moves, resizes, is covered or unmounts, Termite SHALL delete a Kitty image by its id or repaint the cells under an iTerm2 or Sixel image. Suspension and close SHALL delete Kitty images and resuming SHALL draw them again. A Sixel image SHALL never be drawn on the last screen row.

#### Scenario: Covering, resizing and suspension manage the image
- GIVEN a Kitty image is shown
- WHEN a tooltip covers one of its cells, the tooltip is dismissed, the terminal resizes, or the terminal suspends and resumes
- THEN the image is deleted while covered and `widget_state` reports it covered, a new image replaces it afterwards and after the resize, and suspension deletes it before resuming draws it again

### Requirement: Image export and browser image layer
SVG export SHALL embed each unobstructed image that does not force cells as an SVG image with a data URI, fitted and clipped to its visible cells. The browser transport SHALL draw the same images as an image layer above the cells, sending each image's data once, letting input reach the cells, refitting on resize and removing the layer while anything covers the image.

#### Scenario: SVG embeds the image
- GIVEN a mounted image that does not force cells
- WHEN the frame is exported as SVG
- THEN the document contains one image element with the PNG data URI, its fitted rectangle and its alt text as title
- AND a covered image or one forcing cells exports only cells

#### Scenario: Chromium shows and refits the image
- GIVEN the browser transport shows a square image in a twenty by five cell area
- WHEN the page loads, the viewport grows, and a label covers one image cell and is removed
- THEN an image layer shows the decoded picture fitted and centered, refits to the larger area, disappears while covered with the cell fallback visible, and returns afterwards
