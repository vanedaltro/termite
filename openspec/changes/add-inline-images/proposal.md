# Add inline images

## Why

Dashboards, viewers and launchers need pictures: logos, charts rendered elsewhere, thumbnails and photos. Modern terminals can draw raster images with the Kitty graphics protocol, iTerm2 inline images or Sixel, but each needs its own encoding, placement bookkeeping and cleanup, and many terminals support none of them. Termite has subcell drawing but no way to show an image file, in any of its six APIs.

## What Changes

- Add an opt-in `image` node that decodes PNG and JPEG images (with the permissive, light `png` and `zune-jpeg` crates) and fits them into the node's laid-out cells with `contain`, `cover`, `fill` or `none` and start, center or end alignment on each axis.
- Always paint a deterministic subcell fallback (`half_block`, `quadrant` or `braille`) through the existing marker glyph tables, so headless snapshots, cell inspection, every terminal and the alloc-only renderer show the image.
- In live terminals, show the real image over its cells with the Kitty graphics protocol, iTerm2 inline images or Sixel, detected from the environment or forced per session (`image_options`, `Session::set_image_protocol`, `TERMITE_IMAGE_PROTOCOL`) or per node (`protocol`). Withdraw it when anything covers its cells, clip it to scroll regions, replace it when it moves or resizes, and delete it on unmount, suspension and close.
- Accept image bytes as base64 `data`; accept file `path`s only after `image_options` enables a `file_root` directory, and refuse paths that leave it.
- Report the resolved protocol, coverage and pixel and cell sizes through `widget_state`.
- Embed images in SVG export as `<image>` elements with data URIs and show them in the browser transport as an image layer over the cells.
- Add an `image_viewer` example and screenshot.

## Capabilities

### Modified Capabilities

- **visualization-widgets** Add inline raster images with fits, alignment and subcell fallbacks.
- **rendering-and-platforms** Add terminal graphics protocol output, its lifecycle and detection, SVG embedding and the browser image layer.

## Impact

- New protocol feature at ABI 1.NEXT: the `image` node, the `image_options` request and image `widget_state`. Existing requests, fixtures and screenshots are unchanged; nothing is emitted for scenes without images.
- New public Rust API: `Node::image`, `Image`, `ImageView`, `ImageFit`, `ImageAlign`, `ImageCellMode`, `ImageProtocol`, `ImageState`, `ImageError`, `Error::InvalidImage`, the protocol encoders and `Session` image methods. `termite-render` gains `RgbaImage`, fitting, resampling and `CellBuffer::paint_image`.
- New dependencies of `termite-tui`: `png` 0.18 and `zune-jpeg` 0.5 (MIT or Apache-2.0, and Zlib for zune), with their deflate and checksum crates. No Ratatui packages.
