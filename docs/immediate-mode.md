# Immediate mode in Rust

Termite's usual API is retained: the application submits a tree of nodes
and the session keeps it, lays it out and updates it. Immediate mode is the
other style. The application owns its loop, keeps its own state and redraws
the whole screen every frame from that state:

```rust
use std::time::Duration;
use termite::{InteractionInput, KeySymbol, Theme};
use termite::immediate::{Block, BorderType, Constraint, ImmediateEvent, ImmediateTerminal, Layout, Paragraph};

fn main() -> Result<(), termite::Error> {
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let mut presses = 0;
    loop {
        terminal.draw(|frame| {
            let [body, help] =
                Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
            let block = Block::new().border(BorderType::Rounded).title_text("Counter");
            frame.render_widget(Paragraph::plain(format!("{presses} keys pressed")).block(block), body);
            frame.render_widget("q quits", help);
        })?;
        match terminal.poll_event(Duration::from_millis(250))? {
            Some(ImmediateEvent::Input(InteractionInput::Key { key: KeySymbol::Character('q'), .. })) => break,
            Some(ImmediateEvent::Input(InteractionInput::Key { .. })) => presses += 1,
            _ => {}
        }
    }
    terminal.close()
}
```

Everything lives in the `termite::immediate` module. Redrawing everything
is cheap: Termite still owns what happens after the frame is built. The
cells go through the same renderer as a retained view, which compares them
with what the terminal shows and writes only the cells that changed, and
which applies the color policy, the capability fallbacks and the
snapshot and SVG exports. The [immediate demo](../crates/termite/examples/immediate_demo.rs)
redraws a full dashboard four times a second; moving its list selection
writes about 240 bytes against 8,000 for the first frame (the
[PTY check](../tests/verify_transport.py) measures it).

## Terminals

| Constructor | Draws to |
| --- | --- |
| `ImmediateTerminal::live(theme)` | the whole terminal (alternate screen), through Crossterm |
| `ImmediateTerminal::with_options(options, theme)` | any `SessionOptions`: another backend, an inline viewport below the prompt, a fixed region |
| `ImmediateTerminal::headless(size, theme)` | memory only, for tests, snapshots and exports |
| `ImmediateTerminal::from_session(session)` | an existing `Session` |
| `ImmediateRenderer::present(&mut session, paint)` | a session someone else drives, such as a `BrowserPage` (WebAssembly) or a browser host's dispatch callback |

`draw(|frame| ...)` builds one frame and flushes it, returning the painted
`termite::RenderedFrame` (which `snapshot_text`, `snapshot_svg` and the
`testing::Snapshots` helpers accept). `try_draw` takes a fallible closure
and keeps the previous frame on an error. `prepare` builds a frame without
flushing it. `session_mut()` reaches every runtime service of the session
underneath: the color policy, the title, the clipboard, timers and workers.

## Frames

A `Frame` covers the whole drawable area and starts blank every time:

| Method | Does |
| --- | --- |
| `area()` | the drawable rectangle |
| `render_widget(widget, rect)` | draw an `ImmediateWidget` |
| `render_stateful_widget(widget, rect, &mut state)` | draw a `StatefulImmediateWidget` with state the application keeps |
| `buffer_mut()` | the cells, for direct drawing |
| `set_cursor_position((x, y))` | show the cursor there after this frame; without a call it stays hidden |
| `render_node(node, rect)` | draw any retained `Node` into a rectangle (see below) |
| `count()` | how many frames the terminal drew before this one |

## The buffer

`Buffer` is Termite's own cell grid (`termite_render::CellBuffer`) with an
area and absolute coordinates. Each cell has a symbol, a style (foreground,
background, bold) and text attributes (dim, italic, underline, reverse,
...), and a wide glyph occupies two cells. The buffer keeps wide glyphs
whole: writing over half of one clears all of it, and a wide glyph that
would cross the right edge is not written.

- `set_string(x, y, text, style)` and `set_stringn` write one row and
  return the column after the text.
- `set_style(rect, style)` patches the style of a rectangle.
- `cell(x, y)`, `style(x, y)` and `cell_mut(x, y)` read and edit one cell;
  `CellMut` has `set_symbol`, `set_char`, `set_style`, `set_fg`, `set_bg`
  and `reset`.
- `fill`, `clear`, `reset`, `merge` (copy another buffer over this one),
  `set_rich_text` and `set_attributed_text` (wrapped rich text, as a
  retained text node paints it) and `lines()` for tests.

Styles are `CellStyle` patches: every field left unset keeps the cell's
current value, so `CellStyle::new().fg(color).bold()` keeps the background
drawn underneath. `Style`, `AttributedStyle`, `TextStyle` and
`TextAttributes` convert into a `CellStyle`.

A read cell is a `termite_render::Cell`: `symbol()`, `style()` and
`width()` read it (the fields are private). `Color` names the sixteen
ANSI palette entries, `Color::Black` to `Color::BrightWhite`, with the
standard numbering: `Color::White` is entry 7 (usually light grey) and
`Color::BrightWhite` entry 15.

## Layout

`Layout::vertical(constraints)` and `Layout::horizontal(constraints)` split
a rectangle; `split(rect)` returns a `Vec<Rect>` and `areas::<N>(rect)` an
array. Constraints are `Length(n)`, `Min(n)`, `Max(n)`, `Percentage(p)`,
`Ratio(a, b)` and `Fill(weight)`. A layout can add a `margin`,
`horizontal_margin`, `vertical_margin` and `spacing` between segments, and
a `Flex` mode for leftover space: `Start` (the default), `End`, `Center`,
`SpaceBetween`, `SpaceAround`, `SpaceEvenly` and `Legacy` (the last segment
grows).

Sizes are resolved in whole cells, in a fixed order, so the same input
always gives the same rectangles:

1. Margins are removed and the spacing reserved. Spacing that cannot fit
   is dropped.
2. `Length`, `Percentage` and `Ratio` take their size, `Min` its minimum;
   `Max` and `Fill` start empty. Percentages and ratios are of the space
   left after margins and spacing.
3. On overflow, `Percentage`, `Ratio` and `Length` shrink first, in
   proportion to their size, then `Min`.
4. Free space goes to `Fill` segments by weight; with no fill, `Min`
   segments share it; then `Max` segments grow up to their limits.
5. What is still free is placed by the `Flex` mode.

Shares are rounded by the largest remainder, with ties going to the
earlier segment, so they always add up exactly. `Rect` gained `inner`,
`union`, `offset`, `intersects`, `area`, `rows()` and `columns()` for the
arithmetic around layouts.

## Widgets

A widget implements `ImmediateWidget::render(self, area, &mut Buffer)`, or
`StatefulImmediateWidget` with a `State` type. Implement them for a
reference (`impl ImmediateWidget for &MyWidget`) to keep the widget after
drawing it. Closures taking `(Rect, &mut Buffer)` are widgets, and so is
`&str` (wrapped plain text).

The module includes `Block` (borders in the stylesheet's `solid`, `round`,
`double` and `heavy` line sets, a title and padding), `Paragraph`, `Tabs`,
`List` with `ListState` (selection and scrolling) and `Clear`.

Termite's data widgets are immediate widgets too, drawn by the same code
the retained nodes use: `&LineGauge`, `&Sparkline`, `&ChartPresentation`,
`&BarChart`, `&Histogram`, `&Heatmap`, `&PieChart`, `&BigText`, `&RichText`
and `&AttributedRichText`.

### Third-party widgets

A type that implements `termite::widget_api::CustomWidget` draws with
`frame.render_custom(&widget, area)` (or `render_custom_with` and a
`RenderContext` for focus and part styles), and `widget_api::dispatch`
hands it an input. The same value mounts in a retained view with
`Node::custom_widget`. See [writing widgets](writing-widgets.md).

## Mixing with retained views

**Retained nodes in a frame.** `frame.render_node(node, rect)` lays out and
paints any `Node`, such as a table, a Markdown view, an editor or a whole
subtree, at the size of the rectangle and copies its cells into the frame.
It uses the terminal's theme and the stylesheet set with
`ImmediateTerminal::set_stylesheet`. Nodes drawn with the same keys frame
after frame keep their mounted state. Drawing after the node paints over
it. Raster images drawn this way use their cell rendering; a
graphics-protocol image needs a retained view. An invalid node fails that
frame's `draw` and the terminal keeps the previous frame.

**An immediate region in a retained view.** `Node::immediate(key, size,
paint)` is a node whose `paint` callback runs with a `Frame` the size of
the node's laid-out area, top-left at (0, 0), every time it repaints.
`size` is the natural size layout uses without a stylesheet width or
height. The node mounts as a `buffer` component.

## Events, wakers and async

`poll_event(timeout)` waits for the next `ImmediateEvent`:

| Event | When |
| --- | --- |
| `Input(InteractionInput)` | a key, pointer, paste or focus report, decoded exactly as for a retained session |
| `Resized(size)` | the terminal changed size; the next frame has the new size |
| `Posted(message)` | a message sent with a `Waker` from another thread or task, or with `post` |
| `Runtime(event)` | a timer tick or a finished worker |

It returns `None` when the timeout passes or a `Waker` woke the loop
without a message. `waker()` returns the session's cross-thread waker and
`next_event_async()` waits without blocking the thread on any executor,
including Tokio; it also reports `Woken` and `Frame`. See
[Async and event loops](async.md) for the waker's rules; the immediate
terminal adds nothing to them.

## Testing

A headless terminal draws the same cells as a live one. `inject` queues
input; snapshots work on the returned frame or on the terminal itself:

```rust
use termite::{Size, Theme, testing::Snapshots};
use termite::immediate::ImmediateTerminal;

let mut terminal = ImmediateTerminal::headless(Size::new(40, 10), Theme::default())?;
terminal.draw(|frame| frame.render_widget("hello", frame.area()))?;
Snapshots::new("tests/snapshots").assert(&mut terminal, "hello");
```

The [immediate-mode tests](../crates/termite/tests/immediate_mode.rs) check
that `immediate_demo` and its retained version (`retained_view` and
`RETAINED_CSS` in the same example, run with `--retained`) draw identical
frames, cell for cell and style for style, for every tab at three sizes.

## Coming from Ratatui

The concepts map one to one; the [porting guide](porting-from-ratatui.md)
shows them side by side, and the optional `termite-ratatui-compat` crate
renders existing Ratatui widgets through Termite.
