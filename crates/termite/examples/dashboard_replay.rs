use std::io::{self, BufWriter};

use termite::{
    Color, Node, Session, Size, Style, Table, TableColumn, TableOptions, TableRow, Theme, Widget,
    document,
};

fn composed_scene() -> Node {
    let label = Node::label(3, "TUI \"界\"").styled(Style {
        foreground: Color::Cyan,
        bold: true,
        ..Style::default()
    });
    let table = Table::new(
        vec![TableColumn {
            key: 1,
            header: "Value".into(),
            width: 8,
            footer: None,
        }],
        vec![TableRow::new(10, [(1, "a\\b".into())])],
        TableOptions {
            height: 2,
            ..TableOptions::default()
        },
    );
    Node::column(
        1,
        vec![
            Node::row(2, vec![label]),
            Node::widget(4, Widget::table(table)),
        ],
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argument = std::env::args().nth(1);
    let mut session = match argument.as_deref() {
        None | Some("--compose") => Session::headless(Size::new(18, 6), Theme::default())?,
        Some(options) => document::open(options)?,
    };
    if argument.as_deref() == Some("--compose") {
        session.submit(composed_scene())?;
    }
    document::replay(
        &mut session,
        io::stdin().lock(),
        BufWriter::new(io::stdout().lock()),
    )?;
    session.close()?;
    Ok(())
}
