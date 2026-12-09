//! Stylesheet parsing, selector matching and cascading.
//!
//! The first byte picks a scene from the stylesheet fixtures; the rest is
//! the stylesheet. It is applied before and after the scene mounts, the
//! scene is drawn, and the clock advances so transitions run.
#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};
use termite_fuzz::parsed_fixtures;

/// The first scene of each fixture that exercises stylesheets.
fn scenes() -> &'static [Value] {
    static SCENES: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    SCENES.get_or_init(|| {
        parsed_fixtures()
            .iter()
            .filter(|(name, _)| name.starts_with("stylesheet") || *name == "dashboard")
            .filter_map(|(_, requests)| {
                requests
                    .iter()
                    .find(|request| request["op"] == "submit")
                    .cloned()
            })
            .collect()
    })
}

fuzz_target!(|data: &[u8]| {
    let Some((&choice, css)) = data.split_first() else {
        return;
    };
    let css = String::from_utf8_lossy(css);
    let scenes = scenes();
    let scene = scenes[usize::from(choice) % scenes.len()].clone();
    let mut session = termite_fuzz::headless(48, 16);
    let _ = session.set_stylesheet(&css);
    termite_fuzz::execute(&mut session, scene);
    termite_fuzz::render(&mut session);
    if choice & 0x80 != 0 {
        // Replace the sheet on a mounted tree, as live reload does.
        termite_fuzz::execute(&mut session, json!({"op": "stylesheet", "css": ""}));
        termite_fuzz::execute(&mut session, json!({"op": "stylesheet", "css": css}));
        termite_fuzz::execute(&mut session, json!({"op": "advance_clock", "millis": 250}));
        termite_fuzz::render(&mut session);
    }
});
