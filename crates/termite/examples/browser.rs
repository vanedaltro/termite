use std::io::{self, Write};

use termite::{
    AttributedRichText, BindingScope, EditMode, Editor, Event, FooterGroup, FooterOptions,
    FooterPresentation, HeaderOptions, KeyBinding, KeySymbol, Modifiers, Node, Session, Shortcut,
    Size, Theme, Widget, browser::BrowserHost,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Session::headless(Size::new(60, 16), Theme::default())?;
    session.set_title("Termite browser · A界")?;
    let editor = Editor::new(EditMode::Field, "");
    session.submit(Node::column(
        1,
        vec![
            Node::header(
                2,
                HeaderOptions {
                    tall: false,
                    expand_on_click: true,
                },
            )
            .identified("heading"),
            Node::widget(3, Widget::editor(editor, 1)),
            Node::button(4, "Action", 42),
            Node::footer_with_groups(
                5,
                FooterOptions {
                    animated_scroll: true,
                },
                FooterPresentation {
                    compact: true,
                    deduplicate_actions: true,
                },
                vec![FooterGroup {
                    label: "Commands".into(),
                    actions: vec![43, 44],
                    compact: true,
                }],
            ),
            Node::attributed_text(
                6,
                AttributedRichText::from_markup(
                    "[blink]Slow[/] [rapid-blink]Fast[/] [hidden blink]H[/]",
                )?,
            ),
        ],
    ))?;
    for (key, label, action) in [('k', "Open", 43), ('j', "Alias", 43), ('v', "View", 44)] {
        session.bind_key(
            BindingScope::Screen,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Character(key),
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
            },
        )?;
    }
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
