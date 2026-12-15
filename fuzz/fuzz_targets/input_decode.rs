//! Terminal input decoding and routing.
//!
//! Bytes are decoded as a terminal's input stream (keys, Kitty keyboard
//! protocol, SGR and X10 mouse, bracketed paste, focus and size reports; see
//! `termite_fuzz::xterm`), and every decoded event is routed through an
//! interactive scene taken from a fixture: focus, editors, fields, tables,
//! menus, selections, scrolling, charts and pointer capture.
//!
//! The first byte picks the scene and whether events go through the
//! interaction poll (the Rust and Python layers) or the legacy poll (the C
//! ABI).
#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::json;
use termite::{InputModes, InteractionInput, Session};
use termite_fuzz::{MAX_COLUMNS, MAX_ROWS, xterm};

/// Fixtures with interactive scenes.
const SCENES: &[&str] = &[
    "gallery-content",
    "editor-pointer-selection",
    "editor-soft-wrap",
    "data-table-cursor-navigation",
    "data-table-click-activation",
    "chart-interaction",
    "field-completion",
    "field-suggestion-menu",
    "field-restrictions",
    "cross-widget-selection",
    "split-panes",
    "choice-paging",
    "scroll-policy",
    "focusable-containers",
    "command-fuzzy",
    "button-pointer",
    "click-chains",
    "markdown-stream",
];

/// Run a fixture's requests up to its first draw after a submit.
fn mount(session: &mut Session, name: &str) {
    let mut submitted = false;
    for request in termite_fuzz::fixture(name) {
        let op = request["op"].as_str().unwrap_or_default();
        if op.starts_with("snapshot") {
            continue;
        }
        termite_fuzz::execute(session, request.clone());
        submitted |= op == "submit";
        if submitted && op == "draw" {
            break;
        }
    }
}

fn clamp(input: InteractionInput) -> InteractionInput {
    match input {
        InteractionInput::Resize { columns, rows } => InteractionInput::Resize {
            columns: columns.min(MAX_COLUMNS),
            rows: rows.min(MAX_ROWS),
        },
        other => other,
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&choice, bytes)) = data.split_first() else {
        return;
    };
    let name = SCENES[usize::from(choice) % SCENES.len()];
    let legacy = choice & 0x80 != 0;
    let mut session = termite_fuzz::headless(40, 14);
    termite_fuzz::execute(
        &mut session,
        json!({"op": "set_headless_input_modes", "modes": InputModes::ALL}),
    );
    mount(&mut session, name);
    for (index, input) in xterm::decode(bytes).into_iter().enumerate().take(512) {
        if !session.inject_interaction(clamp(input)).unwrap_or(false) {
            continue;
        }
        if legacy {
            let _ = session.poll_legacy(std::time::Duration::ZERO);
        } else {
            let _ = session.poll_interaction(std::time::Duration::ZERO);
        }
        while let Ok(Some(_)) = session.poll_widget() {}
        if index % 16 == 15 {
            let _ = session.draw();
        }
    }
    termite_fuzz::render(&mut session);
});
