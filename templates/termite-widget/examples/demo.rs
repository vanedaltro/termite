//! Show the widget in an immediate-mode terminal. Enter, Space or a click
//! toggles it; q quits.
//!
//! ```sh
//! cargo run --example demo
//! ```

use std::time::Duration;

use termite::immediate::{ImmediateEvent, ImmediateTerminal};
use termite::widget_api::{RenderContext, dispatch};
use termite::{InteractionInput, KeySymbol, Rect, Theme};
use {{crate_name}}::{{widget_name | pascal_case}};

// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn main() -> Result<(), termite::Error> {
    let mut widget = {{widget_name | pascal_case}}::new("Wi-Fi", false);
    let area = Rect::new(2, 1, 20, 1);
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    loop {
        terminal.draw(|frame| {
            let context = RenderContext::new(frame.theme()).with_focus(true);
            frame.render_custom_with(&widget, area, &context);
        })?;
        match terminal.next_event(Duration::from_millis(250))? {
            Some(ImmediateEvent::Input(InteractionInput::Key {
                key: KeySymbol::Character('q'),
                ..
            })) => break,
            Some(ImmediateEvent::Input(input)) => {
                let _ = dispatch(&mut widget, &input, area);
            }
            _ => {}
        }
    }
    terminal.close()
}
