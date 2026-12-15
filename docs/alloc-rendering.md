# Alloc-only rendering

Use the `termite-render` crate for native Rust targets that provide an
allocator. The crate uses `no_std` and exposes geometry, styles, grapheme-aware
text, progress indicators, sparklines, and logical cell buffers. The
hosted crate re-exports these types. A host application owns terminal
and foreign runtime I/O.

Create a `CellBuffer` for the available columns and rows. Paint a
`RichText` value into a rectangle with a clip and base style. Use
`compose` to draw an existing buffer with an offset, and `clear` to
erase glyphs whose entire footprint is inside the region. `diff` yields
changed coordinates and cells when both buffers have the same size. On resize, send the
complete new buffer. A glyph with width greater than one occupies
subsequent cells, whose width is zero. Use that occupancy when sending
the cells to a display or rasterizer. Read a cell with `Cell::symbol`,
`Cell::style` and `Cell::width`.

The option and style types (`Style`, `TextStyle`, `TextFlow`, `RichText`,
`Progress`, `BigText`, `ImageLayout` and the attribute structs) are
`#[non_exhaustive]`, so a new field is not a breaking change. Build them
from `new()` or `Default` and the `with_*` setters:

```rust
use termite_render::{Color, Progress, ProgressKind, Style, TextStyle};

let base = Style::new().with_foreground(Color::BrightWhite);
let accent = TextStyle::new().with_foreground(Color::BrightCyan).with_bold(true);
let progress = Progress::new(3, Some(4)).with_label("Sensors").with_kind(ProgressKind::Inline);
```

`Color` names the sixteen ANSI palette entries with the standard
numbering (`Color::Cyan` is entry 6, `Color::BrightCyan` entry 14), and a
`match` on it needs a wildcard arm.

`paint_image` draws decoded straight-alpha RGBA pixels (`RgbaImage`) into
a rectangle as half-block cells, two pixels per cell in their own colors,
with the same `ImageFit` and `ImageAlign` options as the hosted image node.
The crate does not decode files; `image_cells`, `resample` and `fit_rect`
expose the integer resampling for other subcell layouts.

`BigText` lays out clocks and headline numbers as large block-character
glyphs: `BigTextFont::Block` is five rows of full blocks and
`BigTextFont::Half` is four rows of half blocks. `display` returns
attributed text for `paint_attributed_text`, with an ink style for the
glyph cells and a one-row plain fallback when the area is too small.
`Sparkline::push_samples` appends to a rolling sample buffer of a fixed
capacity, so a streaming plot never keeps more history than it shows.

The [embedded example](../examples/embedded/src/lib.rs) returns a frame
of sensor progress and samples, and a big-digit clock. A board application can call it through
a crate dependency and write the returned cells to its display. The
example is compiled as a reusable library and the board supplies its
allocator and startup code.

```sh
rustup target add thumbv7em-none-eabihf
cargo build --locked -p termite-embedded-example --target thumbv7em-none-eabihf
cargo test --locked -p termite-tui --test alloc_profile
```


For a custom widget in a hosted view, `Node::custom` invokes a painter and
mounts the resulting buffer under a component key. The painter can use
captured state, and applications can resubmit the same key when it changes.
Use `Node::cell_buffer` to mount a buffer rendered elsewhere. Foreign bindings
can produce equivalent styled cells with ordered `drawing` commands and set
the same logical cursor through the document interface.

Drawing commands inherit the drawing node's stylesheet text attributes.
A later drawing command that replaces one cell of a wide glyph clears
the old glyph's entire footprint. Resubmit a drawing with the same key to
replace its commands without remounting the node. Resize clears a cursor
whose coordinates fall outside the new viewport.
[Native buffer and drawing checks](../crates/termite/tests/alloc_profile.rs) ·
[Shared drawing replay](../tests/fixtures/drawing-markers.ndjson#L10)
