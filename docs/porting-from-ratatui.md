# Porting from Ratatui

Termite's [immediate mode](immediate-mode.md) follows the same model as
[Ratatui](https://ratatui.rs): the application owns the loop and state,
and draws the whole screen into a buffer every frame. Most of a Ratatui
application ports by renaming. This guide maps the concepts, shows the
common pieces side by side, and lists what differs.

You can also port in steps: the optional `termite-ratatui-compat` crate
(see [below](#the-compatibility-crate)) runs an unchanged
`ratatui::Terminal` on Termite, or draws individual Ratatui widgets into a
Termite frame.

## Concept map

| Ratatui | Termite | Notes |
| --- | --- | --- |
| `Terminal<B: Backend>` | `immediate::ImmediateTerminal` | One type; the backend and viewport are `SessionOptions` |
| `ratatui::init()` / `restore()` | `ImmediateTerminal::live(theme)` / `close()` | Termite also restores the terminal when the session drops |
| `Viewport::Inline(n)` | `SessionOptions::new().with_viewport(Viewport::Inline { rows: n })` | Also `Fixed`; `SessionOptions::headless(size)` for tests |
| `terminal.draw(\|frame\| ...)` | `terminal.draw(\|frame\| ...)` | Returns the painted `termite::RenderedFrame` |
| `Frame::area()` | `Frame::area()` | |
| `Frame::render_widget` / `render_stateful_widget` | the same names | |
| `Frame::buffer_mut()` | `Frame::buffer_mut()` | |
| `Frame::set_cursor_position` | `Frame::set_cursor_position((x, y))` | Coordinates are `i32` |
| `Buffer`, `Cell` | `immediate::Buffer`, `termite::Cell` | Wide glyphs are kept whole; continuation cells have width 0 |
| `buf[(x, y)]` / `buf.cell_mut(..)` | `buf.cell(x, y)` / `buf.cell_mut(x, y)` | `CellMut` edits keep wide glyphs whole |
| `buf.set_string(x, y, s, style)` | `buf.set_string(x, y, s, style)` | Returns the next column |
| `buf.set_style(area, style)` | `buf.set_style(area, style)` | |
| `Style` (`fg`, `bg`, `add_modifier`) | `immediate::CellStyle` (`fg`, `bg`, `bold`, `italic`, `reversed`, ...) | Unset fields keep the cell's value, like Ratatui's patches |
| `Color::Red`, `Color::Rgb`, `Color::Indexed` | `Color::Red`, `Color::Rgb`, `Color::Indexed` | The sixteen names use the standard numbering; Ratatui's `Gray`, `DarkGray`, `Light*` and `White` are `White`, `BrightBlack`, `Bright*` and `BrightWhite` |
| `Modifier::BOLD` / `DIM` / `ITALIC` / ... | `bold` in `Style`; `dim`, `italic`, `underline`, `reverse`, ... in `TextAttributes` | Double underline and underline color too |
| `Rect` | `termite::Rect` | `x` and `y` are `i32`, so areas can start off screen |
| `Rect::inner(Margin)` | `Rect::inner(horizontal, vertical)` | Also `union`, `intersection`, `offset`, `rows()`, `columns()` |
| `Layout::vertical` / `horizontal`, `Constraint::*`, `Flex`, `spacing`, `margin` | the same names | Integer solver with documented rules, not Cassowary |
| `layout.areas(area)` / `split(area)` | `layout.areas(area)` / `split(area)` | `split` returns a `Vec<Rect>` |
| `Widget`, `StatefulWidget` | `ImmediateWidget`, `StatefulImmediateWidget` | Same `render(self, area, buf)` shape |
| `WidgetRef` | `impl ImmediateWidget for &MyWidget` | |
| `Block`, `Borders`, `BorderType` | `immediate::Block`, `BorderType` | All four sides, or none |
| `Paragraph` | `immediate::Paragraph` | Text is Termite rich text |
| `Tabs` | `immediate::Tabs` | |
| `List`, `ListState` | `immediate::List`, `ListState` | |
| `Clear` | `immediate::Clear` | |
| `Gauge`, `LineGauge` | `termite::ProgressBar` (a retained node), `termite::LineGauge` | `&LineGauge` is an immediate widget |
| `Sparkline`, `Chart`, `BarChart` | `termite::Sparkline`, `ChartPresentation`, `BarChart` | Immediate widgets by reference |
| `Table`, `Calendar`, `Canvas`, `Scrollbar` | the retained `Table`, `Calendar`, `Drawing` and scroll nodes, drawn with `frame.render_node(node, area)` | Or keep them in a retained view |
| `Text`, `Line`, `Span` | `RichText`, `TextSpan`, markup (`AttributedRichText::from_markup`) | |
| `crossterm::event::read` | `terminal.poll_event(timeout)` | Keys, mouse, paste, focus and resize decoded by Termite |
| a channel from worker threads | `terminal.waker()` and `ImmediateEvent::Posted` | Wakes a blocked `next_event` |
| `TestBackend` | `ImmediateTerminal::headless(size, theme)` | Plus `testing::Snapshots` |

## Side by side

### The loop

Ratatui:

```rust
fn main() -> std::io::Result<()> {
    let mut terminal = ratatui::init();
    loop {
        terminal.draw(|frame| frame.render_widget("Hello (q quits)", frame.area()))?;
        if let Event::Key(key) = event::read()? {
            if key.code == KeyCode::Char('q') {
                break;
            }
        }
    }
    ratatui::restore();
    Ok(())
}
```

Termite:

```rust
fn main() -> Result<(), termite::Error> {
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    loop {
        terminal.draw(|frame| frame.render_widget("Hello (q quits)", frame.area()))?;
        if let Some(ImmediateEvent::Input(InteractionInput::Key { key, .. })) =
            terminal.poll_event(Duration::from_secs(60))?
        {
            if key == KeySymbol::Character('q') {
                break;
            }
        }
    }
    terminal.close()
}
```

### Layout and blocks

Ratatui:

```rust
let [header, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
    .areas(frame.area());
let block = Block::bordered()
    .border_type(BorderType::Rounded)
    .title("Logs")
    .border_style(Style::new().fg(Color::Cyan));
frame.render_widget(Paragraph::new("ready").block(block), body);
```

Termite:

```rust
let [header, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
    .areas(frame.area());
let block = Block::new()
    .border(BorderType::Rounded)
    .title_text("Logs")
    .border_style(CellStyle::new().fg(Color::Cyan));
frame.render_widget(Paragraph::plain("ready").block(block), body);
```

### A custom widget

Ratatui:

```rust
struct Meter(u16);

impl Widget for Meter {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let filled = area.width * self.0 / 100;
        buf.set_string(area.x, area.y, "█".repeat(filled.into()), Style::new().fg(Color::Green));
    }
}
```

Termite:

```rust
struct Meter(u16);

impl ImmediateWidget for Meter {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let filled = area.width * self.0 / 100;
        buf.set_string(area.x, area.y, &"█".repeat(filled.into()), CellStyle::new().fg(Color::Green));
    }
}
```

### A stateful list

Ratatui:

```rust
let list = List::new(["api", "search", "billing"])
    .highlight_symbol("> ")
    .highlight_style(Style::new().add_modifier(Modifier::BOLD));
frame.render_stateful_widget(list, area, &mut self.list_state);
```

Termite:

```rust
let list = List::plain(["api", "search", "billing"])
    .highlight_symbol("> ")
    .highlight_style(CellStyle::new().bold());
frame.render_stateful_widget(list, area, &mut self.list_state);
```

### Posting from a worker

Ratatui applications usually add a channel next to the terminal's event
reader. In Termite the session's waker does both jobs:

```rust
let waker = terminal.waker();
std::thread::spawn(move || {
    let result = fetch();
    waker.post_text(1, result).ok();
});
// ...
match terminal.poll_event(Duration::from_millis(250))? {
    Some(ImmediateEvent::Posted(message)) => status = message.payload.unwrap_or_default(),
    _ => {}
}
```

With Tokio, `terminal.next_event().await` waits without blocking the
runtime.

## What differs

- **Rendering is Termite's.** After the frame is built, Termite diffs it
  against the terminal, applies the color policy (`NO_COLOR`, color depth),
  falls back for missing capabilities and writes the output. The same
  frame can be exported as a snapshot or an SVG, or shown in a browser.
- **Coordinates are signed.** `Rect::x` and `y` are `i32`, so a widget can
  be partly off screen; everything outside the buffer is clipped.
- **Wide glyphs stay whole.** A write over half of a wide glyph clears the
  whole glyph instead of leaving a broken cell.
- **Layout is deterministic integer arithmetic**, not a constraint solver.
  The rules are listed in the [immediate-mode guide](immediate-mode.md#layout);
  results can differ from Ratatui by a cell where Ratatui's solver would
  round differently.
- **Retained widgets are available.** Tables, Markdown, editors, inputs,
  trees and the rest of Termite's retained catalog draw into a frame with
  `frame.render_node`, and `Node::immediate` puts an immediate region in a
  retained screen.

## The compatibility crate

`crates/termite-ratatui-compat` adapts Ratatui to Termite. It is not
published yet, and it is a separate Cargo workspace with its own lockfile:
Termite's crates, `Cargo.lock` and every release profile stay free of
Ratatui, which `tests/verify_dependency_profiles.py` checks. Depend on it by
path or git.

- `TermiteBackend::new(immediate_terminal)` implements Ratatui's `Backend`.
  An unchanged `ratatui::Terminal` (or `ratatui_core::terminal::Terminal`)
  draws through Termite; `backend.terminal_mut()` reaches Termite's events
  and services.
- `RatatuiWidget(widget)` and `StatefulRatatuiWidget(widget)` wrap Ratatui
  widgets as Termite immediate widgets, so they can be drawn into a
  Termite frame next to Termite widgets while the port is in progress.

```rust
use ratatui::{Terminal, widgets::Paragraph};
use termite::{Theme, immediate::ImmediateTerminal};
use termite_ratatui_compat::TermiteBackend;

let backend = TermiteBackend::new(ImmediateTerminal::live(Theme::default())?)?;
let mut terminal = Terminal::new(backend)?;
terminal.draw(|frame| frame.render_widget(Paragraph::new("Ratatui on Termite"), frame.area()))?;
```

Named colors become palette indices 0 to 15 and `Reset` the terminal
default; the modifiers map to Termite's bold and text attributes. The
crate's tests draw blocks, paragraphs, gauges, lists and sparklines through
both Ratatui's `TestBackend` and `TermiteBackend` and compare every cell.
Run them with `just ratatui-compat`, which also lints the crate and audits
its dependencies with `cargo deny`.
