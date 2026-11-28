use std::{io::ErrorKind, thread};
use termite::{LogView, Node, OutputStream, ScreenKind, Session, Size, Theme, Widget};

fn log() -> Node {
    Node::widget(
        1,
        Widget::Log {
            view: Box::new(LogView::new(4, true)),
            rows: 2,
        },
    )
}

#[test]
fn thread_output_waits_for_its_screen_and_never_reaches_a_reused_key() {
    let mut session = Session::headless(Size::new(18, 2), Theme::default()).unwrap();
    session.submit(log()).unwrap();
    session.route_output(OutputStream::Stdout, Some(1)).unwrap();
    let stdout = session.output_sender(OutputStream::Stdout).unwrap();
    session
        .push_screen("other", ScreenKind::Screen, log())
        .unwrap();

    let worker = stdout.clone();
    thread::spawn(move || worker.send("worker"))
        .join()
        .unwrap()
        .unwrap();
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol, " ");
    session.pop_screen(None).unwrap();
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol, "w");

    stdout.send("discard").unwrap();
    session.submit(Node::label(2, "other")).unwrap();
    session.submit(log()).unwrap();
    session.route_output(OutputStream::Stdout, Some(1)).unwrap();
    let replacement = session.output_sender(OutputStream::Stdout).unwrap();
    assert_eq!(
        stdout.send("stale").unwrap_err().kind(),
        ErrorKind::BrokenPipe
    );
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol, " ");
    session.close().unwrap();
    assert_eq!(
        replacement.send("closed").unwrap_err().kind(),
        ErrorKind::BrokenPipe
    );
}

#[test]
fn bounded_output_queue_recovers_after_drawing() {
    let mut session = Session::headless(Size::new(18, 2), Theme::default()).unwrap();
    session.submit(log()).unwrap();
    session.route_output(OutputStream::Stderr, Some(1)).unwrap();
    let stderr = session.output_sender(OutputStream::Stderr).unwrap();
    assert_eq!(
        stderr.send(&"x".repeat(16 * 1024 + 1)).unwrap_err().kind(),
        ErrorKind::InvalidInput,
    );
    for _ in 0..128 {
        stderr.send("full").unwrap();
    }
    assert_eq!(
        stderr.send("overflow").unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    session.draw().unwrap();
    stderr.send("ready").unwrap();
    assert_eq!(session.draw().unwrap().cell(0, 1).unwrap().symbol, "r");
}
