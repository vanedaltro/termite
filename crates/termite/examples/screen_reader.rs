//! A small settings screen in the terminal screen-reader mode.
//!
//! The session writes a linear transcript instead of painting cells: the
//! screen outline, one line per focus move or change, and announcements.
//! Ctrl+Alt+R rereads the focused item, Ctrl+Alt+S the screen and Ctrl+Alt+N
//! the recent announcements. Enter on Save and F2 post notifications, and q
//! quits.
//!
//! ```sh
//! cargo run -p termite-tui --example screen_reader -- [fullscreen|inline|fixed] [--env]
//! ```
//!
//! With `--env` the mode follows `TERMITE_SCREEN_READER` and
//! `TERMITE_ACCESSIBILITY` instead of being forced on.

use std::time::Duration;

use termite::{
    AccessibilityOptions, BindingScope, Error, Event, KeyBinding, KeySymbol, Modifiers,
    Notification, NotificationSeverity, RichText, Session, SessionOptions, Shortcut, Theme,
    Viewport,
};

const SAVE: u64 = 1;
const FAIL: u64 = 2;
const QUIT: u64 = 3;

/// The settings screen as a scene document.
const VIEW: &str = r#"{"op":"submit","root":{"kind":"column","key":1,"children":[
  {"kind":"choice","key":2,"control":"checkbox","items":[{"key":1,"label":"Reduce motion"}],
   "accessible":{"description":"Turns off animation"}},
  {"kind":"choice","key":3,"control":"select","prompt":"Theme",
   "items":[{"key":1,"label":"dark"},{"key":2,"label":"light"}],"selected":[1]},
  {"kind":"button","key":4,"text":"Save","action":1}]}}"#;

fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let viewport = match arguments.first().map(String::as_str) {
        Some("inline") => Viewport::Inline { rows: 6 },
        Some("fixed") => Viewport::Fixed {
            x: 2,
            y: 1,
            columns: 40,
            rows: 6,
        },
        _ => Viewport::Fullscreen,
    };
    let accessibility = if arguments.iter().any(|argument| argument == "--env") {
        AccessibilityOptions::from_environment()
    } else {
        AccessibilityOptions::new().with_screen_reader(true)
    };
    let mut session = Session::open(
        SessionOptions {
            viewport,
            accessibility,
            ..SessionOptions::default()
        },
        Theme::default(),
    )?;
    session.set_title("Settings")?;
    termite::document::execute(&mut session, VIEW).map_err(|error| match error {
        termite::document::DocumentError::Runtime(error) => error,
        other => panic!("{other}"),
    })?;
    for (key, action, label) in [
        (KeySymbol::Function(2), FAIL, "Fail"),
        (KeySymbol::Character('q'), QUIT, "Quit"),
    ] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding::new(
                Shortcut {
                    key,
                    modifiers: Modifiers::default(),
                },
                action,
                label,
            ),
        )?;
    }
    loop {
        session.draw()?;
        let Some(routed) = session.poll_interaction(Duration::from_millis(100))? else {
            continue;
        };
        match routed.outcome {
            Event::Quit | Event::Action(QUIT) => break,
            Event::Action(SAVE) => {
                session
                    .notify(Notification::new(RichText::plain("Saved")).with_title("Settings"))?;
            }
            Event::Action(FAIL) => {
                session.notify(
                    Notification::new(RichText::plain("Disk full"))
                        .with_severity(NotificationSeverity::Error),
                )?;
            }
            _ => {}
        }
    }
    session.close()
}
