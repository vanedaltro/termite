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
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), " ");
    session.pop_screen(None).unwrap();
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), "w");

    stdout.send("discard").unwrap();
    session.submit(Node::label(2, "other")).unwrap();
    session.submit(log()).unwrap();
    session.route_output(OutputStream::Stdout, Some(1)).unwrap();
    let replacement = session.output_sender(OutputStream::Stdout).unwrap();
    assert_eq!(
        stdout.send("stale").unwrap_err().kind(),
        ErrorKind::BrokenPipe
    );
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), " ");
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
    assert_eq!(session.draw().unwrap().cell(0, 1).unwrap().symbol(), "r");
}

mod subscriptions {
    use std::io::{ErrorKind, Write};
    use std::thread;

    use termite::{
        Error, LogView, Node, OutputDelivery, OutputStream, OutputSubscription, ScreenKind,
        Session, Size, Theme, Widget, WidgetOutcome,
    };

    const STDOUT: OutputStream = OutputStream::Stdout;
    const STDERR: OutputStream = OutputStream::Stderr;

    fn scene() -> Node {
        Node::column(
            1,
            vec![
                Node::widget(
                    3,
                    Widget::Log {
                        view: Box::new(LogView::new(4, true)),
                        rows: 2,
                    },
                ),
                Node::label(4, "worker"),
                Node::label(5, "errors"),
            ],
        )
    }

    fn session() -> Session {
        let mut session = Session::headless(Size::new(18, 4), Theme::default()).unwrap();
        session.submit(scene()).unwrap();
        session
    }

    fn events(session: &mut Session) -> Vec<(u64, OutputStream, String)> {
        let mut events = Vec::new();
        while let Some(event) = session.poll_widget().unwrap() {
            let WidgetOutcome::Output { stream, text } = event.outcome else {
                panic!("unexpected widget event {event:?}");
            };
            events.push((event.key, stream, text));
        }
        events
    }

    fn rejected(result: Result<(), Error>) -> bool {
        matches!(result, Err(Error::InvalidView(_)))
    }

    #[test]
    fn capture_writer_fans_out_in_submission_and_registration_order() {
        let mut session = session();
        session
            .subscribe_output(4, OutputSubscription::all())
            .unwrap();
        session
            .subscribe_output(5, OutputSubscription::new(&[STDERR]))
            .unwrap();
        let mut stdout = session.output_writer(STDOUT).unwrap();
        let stderr = session.output_writer(STDERR).unwrap();
        // Each write call is one record, as with Python's print.
        write!(stdout, "a").unwrap();
        write!(stdout, " ").unwrap();
        thread::spawn(move || {
            let mut stderr = stderr;
            stderr.write_all(b"warn\n").unwrap();
        })
        .join()
        .unwrap();
        assert_eq!(
            events(&mut session),
            [
                (4, STDOUT, "a".into()),
                (4, STDOUT, " ".into()),
                (4, STDERR, "warn\n".into()),
                (5, STDERR, "warn\n".into()),
            ]
        );

        // Replacing a filter keeps the owner's position; cancelling one
        // subscriber leaves the other.
        session
            .subscribe_output(4, OutputSubscription::new(&[STDOUT]))
            .unwrap();
        assert!(session.write_output(STDERR, "only five").unwrap());
        assert_eq!(events(&mut session), [(5, STDERR, "only five".into())]);
        assert!(session.unsubscribe_output(5).unwrap());
        assert!(!session.unsubscribe_output(5).unwrap());
        assert!(!session.write_output(STDERR, "nobody").unwrap());
        stdout.write_all(b"still").unwrap();
        assert_eq!(events(&mut session), [(4, STDOUT, "still".into())]);
    }

    #[test]
    fn writer_keeps_utf8_boundaries_and_closes_with_the_session() {
        let mut session = session();
        session
            .subscribe_output(4, OutputSubscription::new(&[STDOUT]))
            .unwrap();
        let mut writer = session.output_writer(STDOUT).unwrap();
        // A character cut at the end of a write waits for the next one.
        assert_eq!(writer.write(&"aé".as_bytes()[..2]).unwrap(), 1);
        assert_eq!(
            writer.write(&[0xff]).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        let long = "x".repeat(16 * 1024 + 3);
        assert_eq!(writer.write(long.as_bytes()).unwrap(), 16 * 1024);
        assert!(matches!(
            session.write_output(STDOUT, &long),
            Err(Error::Io(error)) if error.kind() == ErrorKind::InvalidInput
        ));
        let texts: Vec<_> = events(&mut session)
            .into_iter()
            .map(|(_, _, text)| text)
            .collect();
        assert_eq!(texts, ["a".to_string(), "x".repeat(16 * 1024)]);

        // Without a subscriber the writer discards the text.
        session.unsubscribe_output(4).unwrap();
        assert!(!writer.send("dropped").unwrap());
        writer.write_all(b"dropped").unwrap();
        session.close().unwrap();
        assert_eq!(
            writer.write(b"closed").unwrap_err().kind(),
            ErrorKind::BrokenPipe
        );
    }

    #[test]
    fn delivery_waits_for_the_owner_screen_and_skips_replaced_generations() {
        let mut session = session();
        session
            .subscribe_output(4, OutputSubscription::new(&[STDOUT]))
            .unwrap();
        session
            .subscribe_output(
                3,
                OutputSubscription::new(&[STDOUT]).delivery(OutputDelivery::Log),
            )
            .unwrap();
        session
            .push_screen("other", ScreenKind::Screen, Node::label(9, "other"))
            .unwrap();
        let writer = session.output_writer(STDOUT).unwrap();
        thread::spawn(move || writer.send("queued").unwrap())
            .join()
            .unwrap();
        assert!(events(&mut session).is_empty());
        session.draw().unwrap();
        session.pop_screen(None).unwrap();
        assert_eq!(events(&mut session), [(4, STDOUT, "queued".into())]);
        assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), "q");

        // A pending record never reaches a remounted key.
        session.write_output(STDOUT, "stale").unwrap();
        session.submit(Node::label(2, "gone")).unwrap();
        session.submit(scene()).unwrap();
        assert!(events(&mut session).is_empty());
        assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), " ");
        assert!(!session.write_output(STDOUT, "unsubscribed").unwrap());
    }

    #[test]
    fn each_write_occupies_one_bounded_queue_slot() {
        let mut session = session();
        session
            .subscribe_output(4, OutputSubscription::all())
            .unwrap();
        session
            .subscribe_output(5, OutputSubscription::all())
            .unwrap();
        session.route_output(STDOUT, Some(3)).unwrap();
        let sender = session.output_sender(STDOUT).unwrap();
        for _ in 0..128 {
            sender.send("full").unwrap();
        }
        assert_eq!(
            sender.send("overflow").unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        // Polling delivers the events while the route still holds the records.
        assert_eq!(events(&mut session).len(), 256);
        assert_eq!(
            session
                .output_writer(STDERR)
                .unwrap()
                .send("blocked")
                .unwrap_err()
                .kind(),
            ErrorKind::WouldBlock
        );
        session.draw().unwrap();
        sender.send("ready").unwrap();
        // Rerouting discards only the route's pending deliveries.
        session.route_output(STDOUT, None).unwrap();
        assert_eq!(
            events(&mut session),
            [(4, STDOUT, "ready".into()), (5, STDOUT, "ready".into())]
        );
    }

    #[test]
    fn invalid_subscriptions_are_rejected() {
        let mut session = session();
        assert!(rejected(
            session.subscribe_output(8, OutputSubscription::all())
        ));
        assert!(rejected(
            session.subscribe_output(4, OutputSubscription::new(&[]))
        ));
        assert!(rejected(session.subscribe_output(
            4,
            OutputSubscription::all().delivery(OutputDelivery::Log)
        )));
        assert!(!session.unsubscribe_output(8).unwrap());
        assert!(!session.write_output(STDOUT, "unclaimed").unwrap());
    }
}
