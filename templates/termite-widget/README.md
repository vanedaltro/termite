# {{project-name}}

A `{{widget_name}}` widget for [Termite](https://github.com/vanedaltro/termite),
written against Termite's third-party widget contract
(`termite::widget_api`). The same widget value draws in an immediate-mode
frame and mounts in a retained view.

## Use it

```rust
use termite::widget_api::WidgetHandle;
use termite::Node;
use {{crate_name}}::{{widget_name | pascal_case}};

// Retained mode: keep the handle, rebuild the node on every render.
let handle = WidgetHandle::new({{widget_name | pascal_case}}::new("Wi-Fi", false));
let node = Node::custom_widget(1, &handle);

// Immediate mode: draw the widget into a frame.
// frame.render_custom(&widget, area);
```

Style it from a stylesheet with its type name and parts:

```css
{{widget_name}} > .{{widget_name}}--on { color: #98c379; }
{{widget_name}}.-on { text-style: bold; }
```

## Develop

```sh
cargo test                        # snapshots and behaviour, both modes
TERMITE_UPDATE_SNAPSHOTS=1 cargo test   # accept changed snapshots
cargo run --example demo          # try it in a terminal
```

`tests/widget.rs` draws the widget in immediate and retained mode, requires
identical cells and compares them with `tests/snapshots`. Commit the
snapshot files; CI never writes them.

## Publishing

Name the crate `termite-widget-<name>` so others can find it, depend on
`termite-tui` with a caret requirement on the release that introduced the
contract version you use, and list the parts and messages your widget
supports in its documentation. The contract's stability policy is in the
`termite::widget_api` documentation.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
