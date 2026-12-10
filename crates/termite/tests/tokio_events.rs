//! The `tokio` feature: `AsyncSession`, spawned tasks that post back to the
//! UI loop, and the `Stream` of session events.

// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]
#![cfg(feature = "tokio")]

use std::{collections::HashMap, future::poll_fn, pin::Pin, time::Duration};

use futures_core::Stream;
use termite::{AsyncSession, Input, Node, Session, SessionEvent, Size, Theme};

fn session() -> AsyncSession {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session.submit(Node::label(1, "ready")).unwrap();
    AsyncSession::new(session)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spawned_tasks_post_every_result_in_task_order() {
    const TASKS: u64 = 16;
    const STEPS: u64 = 50;
    let mut session = session();
    let tasks: Vec<_> = (0..TASKS)
        .map(|task| {
            session.spawn(move |waker| async move {
                for step in 0..STEPS {
                    tokio::time::sleep(Duration::from_millis(task % 3)).await;
                    waker
                        .post(task << 32 | step, Some(format!("{{\"step\":{step}}}")))
                        .unwrap();
                }
            })
        })
        .collect();
    let mut events = session.events();
    let mut next: HashMap<u64, u64> = HashMap::new();
    let mut received = 0;
    while received < TASKS * STEPS {
        let event = tokio::time::timeout(
            Duration::from_secs(30),
            poll_fn(|cx| Pin::new(&mut events).poll_next(cx)),
        )
        .await
        .expect("events keep arriving")
        .expect("the stream stays open")
        .unwrap();
        let SessionEvent::Posted(message) = event else {
            panic!("unexpected {event:?}");
        };
        let (task, step) = (message.tag >> 32, message.tag & 0xFFFF_FFFF);
        let expected = next.entry(task).or_default();
        assert_eq!(step, *expected, "task {task} out of order");
        assert_eq!(message.payload, Some(format!("{{\"step\":{step}}}")));
        *expected += 1;
        received += 1;
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(events.session().poll_posted().unwrap(), None);
}

#[tokio::test(flavor = "current_thread")]
async fn a_current_thread_runtime_interleaves_tasks_with_the_ui_loop() {
    let mut session = session();
    let task = session.spawn(|waker| async move {
        tokio::time::sleep(Duration::from_millis(20)).await;
        waker.post_text(7, "fetched").unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        waker.wake();
    });
    session.inject(Input::Tab).unwrap();
    assert!(matches!(
        session.next_event().await.unwrap(),
        SessionEvent::Input(_)
    ));
    match session.next_event().await.unwrap() {
        SessionEvent::Posted(message) => {
            assert_eq!(
                (message.tag, message.payload.as_deref()),
                (7, Some("fetched"))
            );
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(session.next_event().await.unwrap(), SessionEvent::Woken);
    task.await.unwrap();
}

#[tokio::test]
async fn blocking_work_posts_back_and_a_timed_out_wait_can_retry() {
    let mut session = session();
    // Dropping a pending wait loses nothing.
    assert!(
        tokio::time::timeout(Duration::from_millis(20), session.next_event())
            .await
            .is_err()
    );
    let work = session.spawn_blocking(|waker| {
        std::thread::sleep(Duration::from_millis(10));
        waker.post(3, None).unwrap();
        42
    });
    assert!(matches!(
        session.next_event().await.unwrap(),
        SessionEvent::Posted(message) if message.tag == 3
    ));
    assert_eq!(work.await.unwrap(), 42);
}

#[tokio::test]
async fn the_stream_ends_when_the_session_closes() {
    let mut session = session();
    let waker = session.waker();
    let mut events = session.events();
    events.session().close().unwrap();
    assert!(
        poll_fn(|cx| Pin::new(&mut events).poll_next(cx))
            .await
            .is_none()
    );
    assert!(waker.post(1, None).is_err());
}
