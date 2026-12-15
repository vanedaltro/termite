//! Cross-thread wakeups, posted messages, deadlines, the OS readiness
//! handle and the executor-agnostic `next_event` future.

use std::{
    collections::HashMap,
    future::Future,
    pin::pin,
    sync::{Arc, Barrier},
    task::{Context, Poll, Wake},
    thread,
    time::{Duration, Instant},
};

use termite::{
    ANIMATION_FRAME_INTERVAL, Easing, Event, Motion, MotionTiming, MotionValue, Node, Notification,
    PostError, PostedMessage, RichText, RuntimeEvent, Session, SessionEvent, Size, Theme,
};
use termite::{InteractionInput, KeySymbol};

fn session() -> Session {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session.submit(Node::label(1, "ready")).unwrap();
    session
}

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A minimal single-threaded executor: park until the task is woken.
fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Arc::new(Unpark(thread::current())).into();
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        thread::park();
    }
}

#[test]
fn posts_from_many_threads_arrive_once_and_in_sender_order() {
    const SENDERS: u64 = 8;
    const MESSAGES: u64 = 4_000;
    let mut session = session();
    let waker = session.waker();
    let start = Arc::new(Barrier::new(SENDERS as usize + 1));
    let senders: Vec<_> = (0..SENDERS)
        .map(|sender| {
            let waker = waker.clone();
            let start = Arc::clone(&start);
            thread::spawn(move || {
                start.wait();
                for sequence in 0..MESSAGES {
                    let payload = (sequence % 3 == 0).then(|| format!("{sender}:{sequence}"));
                    loop {
                        match waker.post(sender << 32 | sequence, payload.clone()) {
                            Ok(()) => break,
                            Err(PostError::Full) => thread::yield_now(),
                            Err(error) => panic!("post failed: {error}"),
                        }
                    }
                }
            })
        })
        .collect();
    start.wait();
    let mut next: HashMap<u64, u64> = HashMap::new();
    let mut received = 0;
    let deadline = Instant::now() + Duration::from_secs(60);
    while received < SENDERS * MESSAGES {
        assert!(
            Instant::now() < deadline,
            "only {received} messages arrived"
        );
        // Block until a post wakes the poll, then drain.
        assert_eq!(
            session.poll_interaction(ms(200)).map(outcome).unwrap(),
            Event::Idle
        );
        while let Some(PostedMessage { tag, payload }) = session.poll_posted().unwrap() {
            let (sender, sequence) = (tag >> 32, tag & 0xFFFF_FFFF);
            let expected = next.entry(sender).or_default();
            assert_eq!(sequence, *expected, "sender {sender} out of order");
            assert_eq!(
                payload,
                (sequence % 3 == 0).then(|| format!("{sender}:{sequence}"))
            );
            *expected += 1;
            received += 1;
        }
    }
    for sender in senders {
        sender.join().unwrap();
    }
    assert_eq!(session.poll_posted().unwrap(), None);
    assert!(next.values().all(|&count| count == MESSAGES));
    assert_eq!(next.len(), SENDERS as usize);
}

#[test]
fn concurrent_wakes_and_posts_interrupt_blocking_polls() {
    let mut session = session();
    let waker = session.waker();
    for round in 0..20_u64 {
        let remote = waker.clone();
        let started = Instant::now();
        let worker = thread::spawn(move || {
            thread::sleep(ms(5));
            if round % 2 == 0 {
                assert!(remote.wake());
            } else {
                remote.post(round, None).unwrap();
            }
        });
        let event = if round % 4 < 2 {
            session
                .poll_interaction(Duration::from_secs(30))
                .map(outcome)
                .unwrap()
        } else {
            assert!(
                session
                    .poll_interaction(Duration::from_secs(30))
                    .unwrap()
                    .is_none()
            );
            Event::Idle
        };
        assert_eq!(event, Event::Idle);
        assert!(started.elapsed() < Duration::from_secs(10), "round {round}");
        worker.join().unwrap();
        if round % 2 == 1 {
            assert_eq!(
                session.poll_posted().unwrap(),
                Some(PostedMessage {
                    tag: round,
                    payload: None
                })
            );
        }
    }
}

#[test]
fn a_wake_before_the_poll_is_kept_and_consumed_once() {
    let mut session = session();
    let waker = session.waker();
    assert!(waker.wake());
    assert!(waker.wake());
    let started = Instant::now();
    assert_eq!(
        session
            .poll_interaction(Duration::from_secs(30))
            .map(outcome)
            .unwrap(),
        Event::Idle
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    // The coalesced wake was observed: the next poll waits its full timeout.
    let started = Instant::now();
    assert_eq!(
        session.poll_interaction(ms(60)).map(outcome).unwrap(),
        Event::Idle
    );
    assert!(started.elapsed() >= ms(55));
}

#[test]
fn a_finished_worker_ends_a_blocking_poll() {
    let mut session = session();
    session.waker();
    let started = Instant::now();
    session
        .spawn_worker(1, None, |_| {
            thread::sleep(ms(20));
            Ok(42)
        })
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::from_secs(30))
            .map(outcome)
            .unwrap(),
        Event::Idle
    );
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(matches!(
        session.poll_runtime().unwrap(),
        Some(RuntimeEvent::Worker { .. })
    ));
}

#[test]
fn closing_rejects_later_wakes_and_posts() {
    let mut session = session();
    let waker = session.waker();
    waker.post(1, None).unwrap();
    session.close().unwrap();
    assert!(waker.is_closed());
    assert!(!waker.wake());
    assert_eq!(waker.post(2, None), Err(PostError::Closed));
    assert!(session.poll_posted().is_err());
    // Dropping a session closes its wakers too.
    let mut dropped = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    let waker = dropped.waker();
    drop(dropped);
    assert_eq!(waker.post(3, None), Err(PostError::Closed));
}

#[test]
fn next_deadline_follows_timers_animations_toasts_and_pending_work() {
    let mut session = session();
    assert_eq!(session.next_deadline().unwrap(), None);
    let timer = session.schedule_timer(1, ms(250), None, 7).unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(ms(250)));
    session.advance_clock(ms(100)).unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(ms(150)));
    session
        .control_timer(timer, termite::TimerControl::Pause)
        .unwrap();
    assert_eq!(session.next_deadline().unwrap(), None);
    session
        .control_timer(timer, termite::TimerControl::Resume)
        .unwrap();
    session.advance_clock(ms(150)).unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(Duration::ZERO));
    assert!(session.poll_runtime().unwrap().is_some());
    assert_eq!(session.next_deadline().unwrap(), None);

    // Pending input or a posted message needs servicing now.
    session
        .inject_interaction(InteractionInput::key(KeySymbol::Tab))
        .unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(Duration::ZERO));
    session
        .poll_interaction(Duration::ZERO)
        .map(outcome)
        .unwrap();
    session.post(9, None).unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(Duration::ZERO));
    session.poll_posted().unwrap();
    assert_eq!(session.next_deadline().unwrap(), None);

    // An active transition asks for a frame every frame interval after a draw.
    session
        .start_transition(
            3,
            Motion {
                from: MotionValue::Number(0),
                to: MotionValue::Number(10),
                timing: MotionTiming::Duration(ms(100)),
                delay: Duration::ZERO,
                easing: Easing::Linear,
            },
        )
        .unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(Duration::ZERO));
    session.draw().unwrap();
    assert_eq!(
        session.next_deadline().unwrap(),
        Some(ANIMATION_FRAME_INTERVAL)
    );
    session.advance_clock(ms(10)).unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(ms(6)));
    // Once finished, the transition asks for one final frame and stops.
    session.advance_clock(ms(200)).unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(Duration::ZERO));
    session.draw().unwrap();
    assert_eq!(session.next_deadline().unwrap(), None);

    // A toast expires on the session clock.
    session
        .notify(Notification::new(RichText::plain("saved")).with_timeout(ms(500)))
        .unwrap();
    session.draw().unwrap();
    assert_eq!(session.next_deadline().unwrap(), Some(ms(500)));
}

#[test]
fn next_event_delivers_posts_input_runtime_wakes_and_frames() {
    let mut session = session();
    let waker = session.waker();
    let poster = thread::spawn(move || {
        for tag in 1..=3 {
            thread::sleep(ms(10));
            waker.post_text(tag, format!("message {tag}")).unwrap();
        }
        thread::sleep(ms(10));
        assert!(waker.wake());
    });
    let mut posted = Vec::new();
    while posted.len() < 3 {
        match block_on(session.next_event()).unwrap() {
            SessionEvent::Posted(message) => posted.push(message),
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(
        posted.iter().map(|message| message.tag).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(posted[2].payload.as_deref(), Some("message 3"));
    assert_eq!(block_on(session.next_event()).unwrap(), SessionEvent::Woken);
    poster.join().unwrap();

    session
        .inject_interaction(InteractionInput::key(KeySymbol::Escape))
        .unwrap();
    match block_on(session.next_event()).unwrap() {
        SessionEvent::Input(routed) => assert_eq!(routed.outcome, Event::Quit),
        other => panic!("unexpected {other:?}"),
    }
    session.schedule_timer(1, ms(30), None, 5).unwrap();
    session.advance_clock(ms(30)).unwrap();
    assert!(matches!(
        block_on(session.next_event()).unwrap(),
        SessionEvent::Runtime(RuntimeEvent::Timer { action: 5, .. })
    ));
    session
        .start_transition(
            4,
            Motion {
                from: MotionValue::Number(0),
                to: MotionValue::Number(10),
                timing: MotionTiming::Duration(ms(50)),
                delay: Duration::ZERO,
                easing: Easing::Linear,
            },
        )
        .unwrap();
    assert_eq!(block_on(session.next_event()).unwrap(), SessionEvent::Frame);

    // A worker thread wakes a pending future when it finishes.
    session.draw().unwrap();
    session.cancel_transition(4).unwrap();
    session.spawn_worker(1, None, |_| Ok(11)).unwrap();
    loop {
        match block_on(session.next_event()).unwrap() {
            SessionEvent::Runtime(RuntimeEvent::Worker { .. }) => break,
            SessionEvent::Frame => {
                session.draw().unwrap();
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn next_event_does_not_starve_input_behind_a_flood_of_posts() {
    let mut session = session();
    let waker = session.waker();
    for tag in 0..100 {
        waker.post(tag, None).unwrap();
    }
    session
        .inject_interaction(InteractionInput::key(KeySymbol::Tab))
        .unwrap();
    let mut events = session.events();
    let mut before_input = 0;
    loop {
        match block_on(events.next()).unwrap().unwrap() {
            SessionEvent::Posted(_) => before_input += 1,
            SessionEvent::Input(_) => break,
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!(before_input < 3, "{before_input} posts ran first");
    events.session().draw().unwrap();
    events.session().close().unwrap();
    assert!(block_on(events.next()).is_none());
}

#[cfg(unix)]
mod readiness {
    use super::*;
    use std::os::fd::RawFd;

    fn readable(fd: RawFd, timeout: Duration) -> bool {
        let mut entry = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let result = unsafe { libc::poll(&mut entry, 1, timeout.as_millis() as libc::c_int) };
        assert!(result >= 0, "poll failed");
        result == 1 && entry.revents & libc::POLLIN != 0
    }

    #[test]
    fn the_wait_handle_follows_posts_wakes_inputs_and_due_timers() {
        let mut session = session();
        let fd = session.wait_handle().unwrap();
        assert!(fd >= 0);
        assert_eq!(session.wait_handle().unwrap(), fd);
        assert!(!readable(fd, Duration::ZERO));

        // A post from another thread makes it readable until drained.
        let waker = session.waker();
        thread::spawn(move || {
            thread::sleep(ms(20));
            waker.post(1, Some("{\"ok\":true}".into())).unwrap();
        });
        assert!(readable(fd, Duration::from_secs(10)));
        assert!(readable(fd, Duration::ZERO), "readiness is level-triggered");
        assert_eq!(
            session.poll_posted().unwrap().map(|message| message.tag),
            Some(1)
        );
        assert_eq!(session.poll_posted().unwrap(), None);
        assert!(!readable(fd, Duration::ZERO));

        // A wake stays ready until an idle poll observes it.
        session.waker().wake();
        assert!(readable(fd, Duration::ZERO));
        assert_eq!(session.poll_posted().unwrap(), None);
        assert!(readable(fd, Duration::ZERO));
        assert_eq!(
            session
                .poll_interaction(Duration::ZERO)
                .map(outcome)
                .unwrap(),
            Event::Idle
        );
        assert!(!readable(fd, Duration::ZERO));

        // Injected input readies a headless session.
        session
            .inject_interaction(InteractionInput::key(KeySymbol::Tab))
            .unwrap();
        assert!(readable(fd, Duration::ZERO));
        assert_eq!(
            session
                .poll_interaction(Duration::ZERO)
                .map(outcome)
                .unwrap(),
            Event::Updated
        );
        assert_eq!(
            session
                .poll_interaction(Duration::ZERO)
                .map(outcome)
                .unwrap(),
            Event::Idle
        );
        assert!(!readable(fd, Duration::ZERO));

        // A due timer keeps it ready until the runtime poll drains it.
        session.schedule_timer(1, ms(40), None, 2).unwrap();
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap();
        assert!(!readable(fd, Duration::ZERO));
        session.advance_clock(ms(40)).unwrap();
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap();
        assert!(readable(fd, Duration::ZERO));
        assert!(session.poll_runtime().unwrap().is_some());
        assert!(session.poll_runtime().unwrap().is_none());
        assert!(!readable(fd, Duration::ZERO));

        // A finished worker readies it from the worker thread.
        session.spawn_worker(1, None, |_| Ok(1)).unwrap();
        assert!(readable(fd, Duration::from_secs(10)));
        assert!(session.poll_runtime().unwrap().is_some());
        assert!(session.poll_runtime().unwrap().is_none());
        assert!(!readable(fd, Duration::ZERO));
    }
}

#[cfg(windows)]
mod readiness {
    use super::*;
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    }

    fn signalled(handle: *mut c_void, timeout: Duration) -> bool {
        match unsafe { WaitForSingleObject(handle, timeout.as_millis() as u32) } {
            0 => true,
            258 => false,
            other => panic!("WaitForSingleObject returned {other}"),
        }
    }

    #[test]
    fn the_wait_handle_event_follows_posts_wakes_inputs_and_due_timers() {
        let mut session = session();
        let handle = session.wait_handle().unwrap();
        assert!(!handle.is_null());
        assert!(!signalled(handle, Duration::ZERO));

        let waker = session.waker();
        thread::spawn(move || {
            thread::sleep(ms(20));
            waker.post(1, None).unwrap();
        });
        assert!(signalled(handle, Duration::from_secs(10)));
        assert!(
            signalled(handle, Duration::ZERO),
            "the event is manual-reset"
        );
        assert!(session.poll_posted().unwrap().is_some());
        assert_eq!(session.poll_posted().unwrap(), None);
        assert!(!signalled(handle, Duration::ZERO));

        session.waker().wake();
        assert!(signalled(handle, Duration::ZERO));
        assert_eq!(
            session
                .poll_interaction(Duration::ZERO)
                .map(outcome)
                .unwrap(),
            Event::Idle
        );
        assert!(!signalled(handle, Duration::ZERO));

        session
            .inject_interaction(InteractionInput::key(KeySymbol::Tab))
            .unwrap();
        assert!(signalled(handle, Duration::ZERO));
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap();
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap();
        assert!(!signalled(handle, Duration::ZERO));

        session.schedule_timer(1, ms(40), None, 2).unwrap();
        session.advance_clock(ms(40)).unwrap();
        session
            .poll_interaction(Duration::ZERO)
            .map(outcome)
            .unwrap();
        assert!(signalled(handle, Duration::ZERO));
        assert!(session.poll_runtime().unwrap().is_some());
        assert!(session.poll_runtime().unwrap().is_none());
        assert!(!signalled(handle, Duration::ZERO));
    }
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
