# Design for inline images

## Context

Frames are grids of cells. The live terminal adapters write the cells that changed since the previous frame, the browser transport sends cells as JSON, and SVG export draws cells. Graphics protocols draw pixels that are not cells: Kitty keeps images in the terminal under an id and places them over cells, while iTerm2 and Sixel overwrite the cells with pixels. A design must keep the cell model authoritative, work where no protocol exists, and never leave stale pixels on screen.

## Decisions

### Cells are the source of truth; protocols are an overlay

Every image node paints its subcell fallback into the frame, whatever the protocol. Snapshots, `inspect_cell`, replay fixtures and SVG cells therefore stay deterministic and independent of the terminal, and covered or clipped images degrade to cells instead of disappearing. The painter records an image placement (key, view, area, visible rectangle) and a hash of the cells it painted in the visible rectangle.

A protocol image is shown only while the final frame still holds exactly those cells. Anything painted later over any visible cell, such as a layer, tooltip, notification, menu or selection, changes the hash, so the image is withdrawn and the cover shows over the fallback. Partial masking would need per-protocol cropping into irregular shapes; withdrawing is simple, correct for every protocol and visibly consistent.

### Fallback rendering is integer arithmetic in the alloc-only crate

`termite-render` fits the image into an area measured in cell units (8 × 16 per cell, the SVG cell size), averages the source pixels under each subcell with premultiplied alpha (at most 16 taps per axis, so huge images stay bounded), and reduces subcells to cells: half blocks keep a color per half, quadrants split four pixels around their two most different colors, and Braille lights the dots at or above the cell's mean brightness. Glyphs come from the existing marker tables (`MarkerMode::symbol`). Integer math keeps the cells identical on every platform and lets the `no_std` renderer paint half blocks with `CellBuffer::paint_image`. Hosted nodes cache the last fallback per size and options.

### Protocol output after the cell diff

`LiveTerminal::draw` plans the frame's protocol images (resolved protocol, unobstructed, visible), compares them with the images it shows, and:

1. deletes withdrawn Kitty images by id (`a=d,d=I`) before painting;
2. clears the screen when an iTerm2 or Sixel image leaves, because its pixels replaced cells that the cell diff believes are intact; the clear resets the diff so every cell repaints;
3. paints cells as before;
4. draws new images at their visible rectangle: Kitty raw RGBA (`f=32`) in 4096-byte chunks with `C=1` and `q=2` so the cursor stays and no replies reach input, iTerm2 PNG with `doNotMoveCursor=1` and exact cell size, and Sixel in the 216-color cube with transparent pixels left unset.

A shown image is identified by key, image content id, protocol, fit and alignment, screen area and visible rectangle, cell pixel size and screen size, so any move, resize, scroll or terminal resize replaces it. Unchanged frames emit nothing. Clears, suspension and close delete Kitty images; resuming redraws them. Sixel images that would touch the last screen row stay cells, since drawing them there scrolls the terminal. The cell pixel size comes from the terminal's window size report, or 8 × 16.

### Protocol selection

Resolution is node `protocol`, then the session override, then detection. Detection is environment-based so it never reads terminal replies that would race with input: `TERMITE_IMAGE_PROTOCOL` wins; Kitty, Ghostty and WezTerm use Kitty; iTerm2 and VS Code use iTerm2; foot, mlterm, contour and `TERM` values with `sixel` use Sixel; tmux and screen (no passthrough) and everything else use cells. Headless sessions use cells; the browser transport reports `browser`.

### File access is opt-in and confined

Scene documents may come from less trusted code than the host, so `path` is refused until the host calls `image_options` with `file_root`. The root is canonicalized when set; each path is joined to it, canonicalized (resolving `..` and symbolic links) and must stay inside it. Size limits (32 MiB encoded, 16 megapixels, 16384 pixels per side) are checked before allocating pixels. The document layer passes the root to the scene builder through a scoped thread-local so no builder signature changes.

### Exports

SVG export draws each unobstructed image that does not force `cells` as an `<image>` with the original PNG or JPEG data URI (pixel images are encoded to PNG), placed at its fitted rectangle with `preserveAspectRatio="none"` and clipped to the visible cells, with the alt text as its title. The browser transport sends the same placements with pixel rectangles and sends each image's data only once per page; the page draws an `<img>` in a clipped layer above the cells with pointer events passing through. The page policy allows `data:` images only.

## Alternatives considered

- Painting blank cells under protocol images: covered images would leave holes, and snapshots would depend on the terminal.
- Querying the terminal (`CSI c`, Kitty `a=q`) for support: replies arrive on input and would interleave with user events; environment detection plus explicit overrides is predictable.
- Kitty Unicode placeholders: elegant clipping, but not supported by iTerm2 or Sixel terminals and still needs the withdrawal rule for covers.
