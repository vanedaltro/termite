use std::time::Duration;

use termite::{
    Easing, Error, Motion, MotionEvent, MotionTiming, MotionValue, Session, Size, Theme,
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn delay_easing_interruption_speed_cancellation_and_reduced_motion() {
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    let motion = Motion {
        from: MotionValue::Number(0),
        to: MotionValue::Number(100),
        timing: MotionTiming::Duration(ms(100)),
        delay: ms(20),
        easing: Easing::EaseIn,
    };
    session.start_transition(1, motion).unwrap();
    session.advance_clock(ms(19)).unwrap();
    assert_eq!(
        session.transition_value(1).unwrap(),
        Some(MotionValue::Number(0))
    );
    session.advance_clock(ms(51)).unwrap();
    assert_eq!(
        session.transition_value(1).unwrap(),
        Some(MotionValue::Number(25))
    );

    let faster = Motion {
        from: MotionValue::Number(-55),
        to: MotionValue::Number(75),
        timing: MotionTiming::Speed(500.0),
        delay: Duration::ZERO,
        easing: Easing::Linear,
    };
    session.start_transition(1, faster).unwrap();
    assert_eq!(
        session.transition_value(1).unwrap(),
        Some(MotionValue::Number(25))
    );
    assert_eq!(
        session.poll_motion().unwrap(),
        Some(MotionEvent::Cancelled {
            id: termite::TransitionId::new(1),
            value: MotionValue::Number(25)
        })
    );
    session.advance_clock(ms(50)).unwrap();
    assert_eq!(
        session.transition_value(1).unwrap(),
        Some(MotionValue::Number(50))
    );
    assert!(session.cancel_transition(1).unwrap());
    assert!(!session.cancel_transition(1).unwrap());
    assert_eq!(
        session.poll_motion().unwrap(),
        Some(MotionEvent::Cancelled {
            id: termite::TransitionId::new(1),
            value: MotionValue::Number(50)
        })
    );
    assert_eq!(session.poll_motion().unwrap(), None);

    session.start_transition(2, motion).unwrap();
    session.set_reduced_motion(true).unwrap();
    assert_eq!(
        session.transition_value(2).unwrap(),
        Some(MotionValue::Number(100))
    );
    assert_eq!(
        session.poll_motion().unwrap(),
        Some(MotionEvent::Completed {
            id: termite::TransitionId::new(2),
            value: MotionValue::Number(100)
        })
    );
    assert_eq!(session.poll_motion().unwrap(), None);
}

#[test]
fn invalid_replacement_leaves_the_current_transition_unchanged() {
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    let motion = Motion {
        from: MotionValue::Rgb {
            red: 10,
            green: 20,
            blue: 30,
        },
        to: MotionValue::Rgb {
            red: 20,
            green: 30,
            blue: 40,
        },
        timing: MotionTiming::Duration(ms(100)),
        delay: Duration::ZERO,
        easing: Easing::Linear,
    };
    session.start_transition(1, motion).unwrap();
    let invalid = Motion {
        timing: MotionTiming::Speed(f64::NAN),
        ..motion
    };
    assert!(matches!(
        session.start_transition(1, invalid),
        Err(Error::InvalidMotion)
    ));
    session.advance_clock(ms(50)).unwrap();
    assert_eq!(
        session.transition_value(1).unwrap(),
        Some(MotionValue::Rgb {
            red: 15,
            green: 25,
            blue: 35
        })
    );
}

#[test]
fn dashboard_motion_uses_the_same_controlled_clock() {
    use serde_json::{Value, json};
    use termite::document;

    let mut session = Session::headless(Size::new(20, 5), Theme::default()).unwrap();
    let mut run = |request: Value| document::execute(&mut session, &request.to_string()).unwrap();
    run(json!({
        "op": "start_transition", "id": 5,
        "from": {"number": 0}, "to": {"number": 24},
        "timing": {"millis": 100}, "delay_ms": 10, "easing": "ease_in",
    }));
    run(json!({"op":"advance_clock","millis":60}));
    assert_eq!(
        run(json!({"op":"transition_value","id":5})),
        json!({"number":6})
    );
    run(json!({"op":"reduced_motion","enabled":true}));
    assert_eq!(
        run(json!({"op":"poll_motion"})),
        json!({"kind":"completed","id":5,"value":{"number":24}})
    );
    assert_eq!(run(json!({"op":"poll_motion"})), Value::Null);
}

#[test]
fn rendered_position_and_color_follow_the_clock_and_final_repaint() {
    use termite::{Color, MotionProperty, Node};

    let mut session = Session::headless(Size::new(12, 5), Theme::default()).unwrap();
    session
        .submit(Node::animated(
            1,
            40,
            MotionProperty::Position,
            Node::animated(2, 41, MotionProperty::Foreground, Node::label(3, "●")),
        ))
        .unwrap();
    session
        .start_transition(
            40,
            Motion {
                from: MotionValue::Position { x: 0, y: 0 },
                to: MotionValue::Position { x: 8, y: 2 },
                timing: MotionTiming::Duration(Duration::from_millis(100)),
                delay: Duration::from_millis(10),
                easing: Easing::Linear,
            },
        )
        .unwrap();
    session
        .start_transition(
            41,
            Motion {
                from: MotionValue::Rgb {
                    red: 0,
                    green: 0,
                    blue: 0,
                },
                to: MotionValue::Rgb {
                    red: 100,
                    green: 0,
                    blue: 0,
                },
                timing: MotionTiming::Duration(Duration::from_millis(100)),
                delay: Duration::from_millis(10),
                easing: Easing::Linear,
            },
        )
        .unwrap();

    session.advance_clock(Duration::from_millis(60)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.hit_test(4, 1), Some(3));
    assert_eq!(frame.cell(4, 1).unwrap().symbol(), "●");
    assert_eq!(
        frame.cell(4, 1).unwrap().style().foreground,
        Color::Rgb(50, 0, 0)
    );
    assert_eq!(frame.cell(0, 0).unwrap().symbol(), " ");

    session.advance_clock(Duration::from_millis(50)).unwrap();
    assert!(session.poll_motion().unwrap().is_some());
    assert_eq!(session.draw().unwrap().cell(8, 2).unwrap().symbol(), "●");
    session.set_title("Repaint").unwrap();
    assert_eq!(
        session
            .draw()
            .unwrap()
            .cell(8, 2)
            .unwrap()
            .style()
            .foreground,
        Color::Rgb(100, 0, 0)
    );
}
