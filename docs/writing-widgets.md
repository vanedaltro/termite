# Writing widgets

Termite has a contract for widgets that live outside the repository. A Rust
crate implements one trait, `termite::widget_api::CustomWidget`, and the same
widget then works in an immediate-mode frame and in a retained view.
Python, Go and C applications can publish widgets too: they paint them with
the scene protocol's drawing commands and receive their input as events.

- [The Rust contract](#the-rust-contract)
- [Immediate mode](#immediate-mode)
- [Retained views](#retained-views)
- [Styling: type names, parts and state classes](#styling-type-names-parts-and-state-classes)
- [Testing with snapshots](#testing-with-snapshots)
- [Start from the template](#start-from-the-template)
- [Widgets from Python, Go and C](#widgets-from-python-go-and-c)
- [Stability policy](#stability-policy)
- [Example widgets](#example-widgets)

## The Rust contract

```rust
use termite::immediate::{Buffer, CellStyle};
use termite::widget_api::{
    CustomWidget, EventContext, EventResult, Measure, RenderContext, WidgetInput,
};
use termite::{KeySymbol, Rect, Size};

struct Counter(i32);

impl CustomWidget for Counter {
    fn type_name(&self) -> &str {
        "counter"
    }

    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
        let style = CellStyle::new().bold().patch(context.part("value"));
        buffer.set_string(area.x, area.y, &format!("count {}", self.0), style);
    }

    fn measure(&self, _available: Size) -> Measure {
        Measure::fixed(Size::new(12, 1))
    }

    fn focusable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        match event {
            WidgetInput::Key { key: KeySymbol::Up, .. } => self.0 += 1,
            WidgetInput::Key { key: KeySymbol::Down, .. } => self.0 -= 1,
            _ => return EventResult::Ignored,
        }
        context.emit(format!("changed:{}", self.0));
        EventResult::Consumed
    }
}
```

| Method | Required | What it does |
| --- | --- | --- |
| `type_name` | yes | The stylesheet type name (`counter { ... }`) and the prefix of part classes. Lowercase ASCII letters, digits, `-` and `_`, starting with a letter. |
| `render` | yes | Draw into `area` of the buffer. Cells outside `area` are discarded. Draw the same cells for the same state. |
| `measure` | no | The minimum and preferred size for the space offered. A retained view uses `preferred` when the stylesheet sets no width or height. Defaults to one cell. |
| `focusable` | no | Whether the widget takes keyboard focus. Defaults to `false`. |
| `handle_event` | no | React to a `WidgetInput`: a key press or repeat, a pointer report relative to the widget, a paste or a focus change. Return `Consumed` to repaint, `Ignored` to let the input continue. `EventContext::emit` sends messages to the application. |
| `parts` | no | The part names `render` resolves, for documentation and tools. |
| `classes` | no | State classes such as `-active`, matched by selectors in a retained view. |
| `accessibility` | no | Metadata (the single `termite::accessibility::Role`, label and value; the default role is `Role::Group`). Termite reports it and maps it into the [accessibility tree](dashboard-protocol.md#accessibility-tree), which the terminal screen-reader mode and the browser mirror read ([accessibility guide](accessibility.md)). |

`RenderContext` gives `render` the theme, whether the widget has focus or the
pointer, and `part(name)`, the style patch declared for a part.

## Immediate mode

Draw a widget into a frame with `Frame::render_custom`, or with
`render_custom_with` to pass focus, hover or part styles:

```rust
terminal.draw(|frame| {
    let context = RenderContext::new(frame.theme()).with_focus(true);
    frame.render_custom_with(&counter, area, &context);
})?;
```

The application owns focus in immediate mode. Deliver input to the focused
widget with `widget_api::dispatch`, which converts a terminal input,
makes pointer positions relative to the widget's area and ignores pointer
reports outside it:

```rust
if let Some(ImmediateEvent::Input(input)) = terminal.poll_event(timeout)? {
    let outcome = dispatch(&mut counter, &input, area);
    for message in outcome.messages { /* ... */ }
}
```

`dispatch_input` delivers a `WidgetInput` you build yourself, such as
`WidgetInput::Focus { focused: true }`.

## Retained views

Wrap the widget in a `WidgetHandle` and build `Node::custom_widget` from it on
every render. The session and the application share the widget, so state
an input changed is there when the application reads it:

```rust
let counter = WidgetHandle::new(Counter(0));
session.submit(Node::column(1, vec![
    Node::label(2, "Counter"),
    Node::custom_widget(3, &counter),
]))?;
// later
let value = counter.read(|counter| counter.0);
counter.update(|counter| counter.0 = 0); // a rebuilt view repaints
```

In a retained view the session:

- lays the widget out at its preferred size unless the stylesheet sizes it;
- puts a focusable widget in the Tab order and focuses it on a left press;
- sends it key presses and repeats while it has focus (Tab and Shift+Tab
  still move focus), pointer reports over it, pastes while it has focus, and
  `Focus { focused }` when focus arrives or leaves;
- repaints after a consumed input, and lets an ignored input continue as it
  would without the widget (shortcuts, Enter activation, quitting);
- queues every emitted message as a `custom_message` widget outcome, read
  with `Session::poll_widget`;
- reports `Session::custom_accessibility(key)` and adds the metadata to the
  semantic tree (`Session::accessibility_tree`).

Access to a handle is through `read` and `update` closures, so no lock is
held across session calls.

## Styling: type names, parts and state classes

A retained view styles a custom widget like any other node: its type name is
a type selector, the type selector `custom` matches every custom widget, and
`classes()` adds state classes.

Parts are named pieces of the widget, styled like a child element with the
class `<type_name>--<part>`, as Textual's component classes are:

```css
knob > .knob--fill { color: $accent; }
knob:focus > .knob--value { text-style: bold reverse; }
.knob--track { color: $panel; }
knob.-max > .knob--fill { color: $error; }
```

`context.part("fill")` returns only the declared fields (foreground,
background, bold and text attributes), so layer it over the widget's own
default: `CellStyle::new().fg(accent).patch(context.part("fill"))`. A part
shares the widget's focus and hover states.

Immediate frames have no stylesheet. Pass the same patches with
`PartStyles` when an immediate frame should look like the retained view:

```rust
let parts = PartStyles::new().with("fill", CellStyle::new().fg(Color::Rgb(255, 0, 0)));
let context = RenderContext::new(frame.theme()).with_parts(&parts);
```

## Testing with snapshots

`termite::widget_api::testing` draws a widget in both modes:

- `assert_modes_match(&handle, size, theme, css)` draws the widget as the
  only node of a retained view and into an immediate frame, panics with a
  cell diff unless every cell matches, and returns the snapshot text;
- `retained_frame` and `immediate_frame` return the frames, for
  `termite::testing::Snapshots`;
- `render_buffer` draws into a bare `Buffer` for unit tests that read cells.

```rust
let handle = WidgetHandle::new(Counter(3));
testing::assert_modes_match(&handle, Size::new(12, 1), Theme::default(), "");
let mut frame = testing::retained_frame(&handle, Size::new(12, 1), Theme::default(), "")?;
Snapshots::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots"))
    .assert(&mut frame, "counter");
```

Snapshots are written on the first local run and never in CI (`CI=true`),
so commit them. [Testing your app](testing.md) describes the snapshot format.

## Start from the template

[`templates/termite-widget`](../templates/termite-widget) is a
[cargo-generate](https://github.com/cargo-generate/cargo-generate) template:

```sh
cargo generate --git https://github.com/vanedaltro/termite templates/termite-widget \
    --name termite-widget-toggle
```

It asks for the widget's type name and creates a crate with a sample widget
(an on/off switch), a test that draws it in both modes and compares
snapshots, a demo example, a README and a GitHub Actions workflow that
formats, lints and tests on Linux, macOS and Windows.

Name widget crates `termite-widget-<name>`. Termite's CI instantiates the
template outside the repository with `tests/verify_widget_template.py`
(`just widgets`), pointing its `termite-tui` dependency at the checkout,
and runs its format, lint and test steps with `CI=true`.

## Widgets from Python, Go and C

The scene protocol's `custom` node is a widget the application paints with
[drawing commands](dashboard-protocol.md#custom-widgets) and whose input it
handles itself. The runtime lays it out, focuses it and routes its input,
then queues each input as a `custom_event` widget outcome; the application
updates its state and submits new commands.

Python subclasses `termite_tui.widgets.CustomWidget`:

```python
from termite_tui.widgets import Canvas, CustomEvent, CustomWidget


class Dial(CustomWidget):
    can_focus = True
    SIZE = (12, 2)

    def __init__(self) -> None:
        super().__init__()
        self.value = 0

    def render(self, canvas: Canvas) -> None:
        filled = min(self.value, canvas.columns)
        canvas.text(0, 0, "#" * filled + "-" * (canvas.columns - filled), fg="#50c878")
        canvas.text(0, 1, f"value {self.value}", bold=True)

    def on_event(self, event: CustomEvent) -> bool:
        if event.kind == "key" and event.key == "up":
            self.value += 1
            return True  # repaint
        return False
```

The type name is `WIDGET_TYPE` or the class name in kebab case (`Dial`
becomes `dial`, `GanttChart` becomes `gantt-chart`). `Canvas` has `text`,
`point`, `line`, `rectangle`, `fill`, `clear`, `circle` and a raw `command`
for every other drawing shape. Python stylesheets select the widget by its
class name, as for any Python widget.

Go implements `ui.CustomPainter` (`Paint(*ui.Canvas)` and
`HandleEvent(ui.CustomEvent) bool`) and mounts
`ui.NewCustomWidget("dial", 12, 2, painter)`; every input also posts a
bubbling `ui.CustomInput` message.

C, C++ and Lua submit the node directly:

```json
{"kind": "custom", "key": 3, "widget": "knob", "columns": 5, "rows": 1,
 "can_focus": true,
 "commands": [{"geometry": {"shape": "text", "at": {"x": 0, "y": 0}, "text": "(o) 3"}}]}
```

and read `custom_event` outcomes from `poll_widget`. A focused scene widget
takes every key press except Tab, Shift+Tab, Escape and Ctrl+C, which keep
their usual meaning (Escape is still reported).

## Stability policy

`termite::widget_api` follows semantic versioning more strictly than the
rest of the crate, and `widget_api::CONTRACT_VERSION` names its revision
(3 since 0.7.0, when `Accessibility::role` became the single
`termite::accessibility::Role`; 2 since 0.6.0, when the input types became
`#[non_exhaustive]`). Breaking changes need a new contract version and a new major (before
1.0, minor) release:

- removing or renaming an item, or changing a signature;
- adding a required method or a supertrait to `CustomWidget`;
- changing what a default method returns or does;
- changing the documented coordinates, clipping or event delivery rules;
- changing how type and part selectors resolve.

These are not breaking: new defaulted methods, new variants of the
`#[non_exhaustive]` enums (`WidgetInput`, `accessibility::Role`, `KeySymbol`,
`PointerKind`, `PointerButton`, `InteractionInput`), new fields of the
`#[non_exhaustive]` structs (`Measure`, `Accessibility`, `Modifiers`,
`InputModes`, `CellStyle`), and new helpers. Match the enums with a
wildcard arm and build the structs with their constructors, constants and
setters, such as `Modifiers::CONTROL.with_shift(true)`. The scene protocol's `custom` node follows the ABI rules in
[CONTRIBUTING.md](../CONTRIBUTING.md): later ABI versions only add fields.

## Example widgets

Two widget crates in the repository follow the contract and are not
published:

- [`termite-widget-knob`](../crates/widgets/termite-widget-knob): a rotary
  gauge with an eleven-segment arc, keys, the wheel and pointer presses.
  `cargo run -p termite-widget-knob --example knob_mixer` (`--retained` for
  the retained view).
- [`termite-widget-gantt`](../crates/widgets/termite-widget-gantt): a
  timeline of tasks with progress, a day axis and row selection.
  `cargo run -p termite-widget-gantt --example gantt_plan` (`--retained`).

Each crate's tests draw its example in immediate and retained mode and
require identical frames, and keep a snapshot of the example.
