use std::time::Duration;

use termite::{
    Backend, Cursor, Event, InputModes, InteractionInput, KeySymbol, Node, Session, SessionOptions,
    Theme, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let viewport = match args.next().as_deref() {
        Some("inline") => Viewport::Inline { rows: 3 },
        Some("fixed") => Viewport::Fixed {
            x: 4,
            y: 2,
            columns: 12,
            rows: 3,
        },
        _ => Viewport::Fullscreen,
    };
    let backend = match args.next().as_deref() {
        Some("termina") => Backend::Termina,
        Some("termion") => Backend::Termion,
        Some("termwiz") => Backend::Termwiz,
        _ => Backend::Crossterm,
    };
    let pointer_shapes = args.next().as_deref() == Some("pointer-shapes");
    let mut session = Session::open(
        SessionOptions {
            backend,
            viewport,
            scrolling_regions: true,
            input: InputModes {
                mouse: true,
                ..InputModes::default()
            },
            ..SessionOptions::default()
        },
        Theme::default(),
    )?;
    session.submit(Node::button(1, "Termite view", 1))?;
    session.set_terminal_pointer_shapes(pointer_shapes)?;
    session.set_cursor(Some(Cursor { column: 0, row: 1 }))?;
    session.clear_viewport()?;
    session.draw()?;
    let mut wide_sample = false;
    eprintln!(
        "{}",
        serde_json::to_string(&session.transport_capabilities()?)?
    );
    loop {
        if let Some((event, boundaries)) =
            session.poll_interaction_with_pointer_boundaries(Duration::from_millis(200))?
        {
            for boundary in boundaries {
                eprintln!("{boundary:?}");
            }
            eprintln!("{event:?}");
            match event.outcome {
                Event::Quit => break,
                Event::Resized(_) => {
                    session.draw()?;
                }
                _ => {
                    if matches!(event.input, InteractionInput::Pointer { .. }) {
                        session.draw()?;
                    }
                    if matches!(
                        event.input,
                        InteractionInput::Key {
                            key: KeySymbol::Character('w'),
                            ..
                        }
                    ) {
                        wide_sample = !wide_sample;
                        let label = if wide_sample { "界X" } else { "Z" };
                        session.submit(Node::button(1, label, 1))?;
                        if pointer_shapes {
                            session.set_stylesheet("button { pointer: crosshair; }")?;
                        }
                        session.draw()?;
                    }
                    if matches!(
                        event.input,
                        InteractionInput::Key {
                            key: KeySymbol::Character('s'),
                            ..
                        }
                    ) && session.transport_capabilities()?.scrolling_regions
                    {
                        session.scroll_rows(1, 4, 1)?;
                    }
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
