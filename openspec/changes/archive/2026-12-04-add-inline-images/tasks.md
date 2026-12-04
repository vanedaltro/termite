## 1. Decoding and fallback

- [x] 1.1 Add `png` and `zune-jpeg`, decode PNG (every color type) and JPEG to straight-alpha RGBA with size limits checked before allocation. [Rust tests](../../../../crates/termite/tests/inline_images.rs)
- [x] 1.2 Add integer fitting, area-averaged resampling and half-block, quadrant and Braille cells to `termite-render`, with `CellBuffer::paint_image` for the alloc-only renderer.
- [x] 1.3 Add the `image` node, its intrinsic size, cached fallback paint and frame placements.

## 2. Terminal graphics

- [x] 2.1 Encode Kitty, iTerm2 and Sixel sequences and test their exact bytes on tiny images.
- [x] 2.2 Detect the protocol from the environment and resolve node, session and detected protocols.
- [x] 2.3 Show unobstructed images after the cell diff; withdraw covered images, delete Kitty images by id, repaint after iTerm2 and Sixel, replace on move and resize, delete on clear, suspension and close, and keep Sixel off the last row. [Unit tests](../../../../crates/termite/src/image.rs) · [PTY check](../../../../tests/verify_transport.py)

## 3. Scene protocol, exports and transports

- [x] 3.1 Add the `image` scene node, `image_options` and image `widget_state`, with opt-in, confined file paths. [Shared fixture](../../../../tests/fixtures/inline-images.ndjson)
- [x] 3.2 Embed images in SVG export and check them in replays (`svg_images`).
- [x] 3.3 Show images as a browser image layer and check fit, resize and withdrawal in Chromium. [Chromium check](../../../../tests/verify_browser.cjs)

## 4. Examples and documentation

- [x] 4.1 Add the `image_viewer` example and its screenshot.
- [x] 4.2 Document the protocol (ABI 1.129), support matrix, alloc-only rendering, README, website gallery and changelog.
