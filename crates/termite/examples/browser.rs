use std::io::{self, Write};

use termite::{EditMode, Editor, Event, Node, Session, Size, Theme, Widget, browser::BrowserHost};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Session::headless(Size::new(60, 16), Theme::default())?;
    let editor = Editor::new(EditMode::Field, "");
    session.submit(Node::column(
        1,
        vec![
            Node::label(2, "Termite browser · A界").identified("heading"),
            Node::widget(3, Widget::editor(editor, 1)),
            Node::button(4, "Action", 42),
        ],
    ))?;
    session
        .set_stylesheet("#heading { text-style: italic uu overline; underline-color: cyan; }")?;
    let host = BrowserHost::bind()?;
    println!("{}", host.url());
    io::stdout().flush()?;
    let exit = host.serve(session, |_, routed| {
        if let Event::Action(action) = routed.outcome {
            eprintln!("Action({action})");
        }
        Ok(())
    })?;
    eprintln!("{exit:?}");
    Ok(())
}
