use std::time::Duration;

use termite::{
    Backend, Cursor, Event, InputModes, InteractionInput, KeySymbol, Node, Session, SessionOptions,
    Theme, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let viewport = match std::env::args().nth(1).as_deref() {
        Some("inline") => Viewport::Inline { rows: 3 },
        Some("fixed") => Viewport::Fixed {
            x: 4,
            y: 2,
            columns: 12,
            rows: 3,
        },
        _ => Viewport::Fullscreen,
    };
    let mut session = Session::open(
        SessionOptions {
            backend: Backend::Crossterm,
            viewport,
            input: InputModes {
                mouse: true,
                ..InputModes::default()
            },
        },
        Theme::default(),
    )?;
    session.submit(Node::button(1, "Termite view", 1))?;
    session.set_cursor(Some(Cursor { column: 0, row: 1 }))?;
    session.clear_viewport()?;
    session.draw()?;
    eprintln!(
        "{}",
        serde_json::to_string(&session.transport_capabilities()?)?
    );
    loop {
        if let Some(event) = session.poll_interaction(Duration::from_millis(200))? {
            eprintln!("{event:?}");
            match event.outcome {
                Event::Quit => break,
                Event::Resized(_) => {
                    session.draw()?;
                }
                _ => {
                    if matches!(
                        event.input,
                        InteractionInput::Key {
                            key: KeySymbol::Character('l'),
                            ..
                        }
                    ) && matches!(viewport, Viewport::Inline { .. })
                    {
                        session.insert_before("inserted")?;
                        session.draw()?;
                        eprintln!(
                            "{}",
                            serde_json::to_string(&session.transport_capabilities()?)?
                        );
                    }
                }
            }
        }
    }
    session.close()?;
    Ok(())
}
