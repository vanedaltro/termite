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
            id: 1,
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
            id: 1,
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
            id: 2,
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
