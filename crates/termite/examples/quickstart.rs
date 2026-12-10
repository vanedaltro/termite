use std::time::Duration;
use termite::{Error, Event, Node, Session, Theme};

fn view(count: i64) -> Node {
    let buttons = vec![Node::button(4, "[-]", 1), Node::button(5, "[+]", 2)];
    let label = Node::label(2, format!("Count: {count}"));
    Node::column(1, vec![label, Node::row(3, buttons)])
}

fn main() -> Result<(), Error> {
    let mut session = Session::live(Theme::default())?;
    let mut count = 0;
    session.submit(view(count))?;
    loop {
        session.draw()?;
        let routed = session.poll_interaction(Duration::from_millis(250))?;
        match routed.map(|routed| routed.outcome) {
            Some(Event::Action(1)) => count -= 1,
            Some(Event::Action(2)) => count += 1,
            Some(Event::Quit) => break,
            _ => continue,
        }
        session.submit(view(count))?;
    }
    session.close()
}
