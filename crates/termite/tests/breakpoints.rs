use serde_json::json;
use termite::InteractionInput;
use termite::{Breakpoint, Breakpoints, Error, Node, ScreenKind, Session, Size, Theme, document};

fn session(columns: u16, rows: u16) -> Session {
    let mut session = Session::headless(Size::new(columns, rows), Theme::default()).unwrap();
    session
        .set_stylesheet("#side { width: 8; } .-narrow #side { display: none; }")
        .unwrap();
    session
        .submit(
            Node::row(
                1,
                vec![
                    Node::label(2, "Side").with_id("side"),
                    Node::label(3, "Main"),
                ],
            )
            .with_class("app"),
        )
        .unwrap();
    session
}

fn pinned() -> Breakpoints {
    Breakpoints::default()
        .with_horizontal([(0, "-narrow"), (40, "-normal"), (80, "-wide")])
        .with_vertical([(0, "-short"), (20, "-tall")])
}

fn side_displayed(session: &mut Session) -> bool {
    session
        .draw()
        .unwrap()
        .geometry()
        .iter()
        .any(|geometry| geometry.key == 2)
}

#[test]
fn classes_follow_the_pinned_sizes() {
    let mut session = session(39, 10);
    assert!(session.breakpoint_classes().unwrap().is_empty());
    assert!(side_displayed(&mut session));
    session.set_breakpoints(pinned()).unwrap();
    assert_eq!(session.breakpoint_classes().unwrap(), ["-narrow", "-short"]);
    assert!(!side_displayed(&mut session));
    for (size, classes) in [
        (Size::new(40, 20), ["-normal", "-tall"]),
        (Size::new(120, 5), ["-wide", "-short"]),
        (Size::new(39, 10), ["-narrow", "-short"]),
    ] {
        session
            .inject_interaction(InteractionInput::Resize {
                columns: size.columns,
                rows: size.rows,
            })
            .unwrap();
        session
            .poll_interaction(std::time::Duration::ZERO)
            .map(outcome)
            .unwrap();
        assert_eq!(session.breakpoint_classes().unwrap(), classes);
        assert_eq!(side_displayed(&mut session), size.columns >= 40);
    }
    assert_eq!(session.query(".app.-narrow.-short").unwrap(), [1]);
    assert_eq!(session.breakpoints().unwrap(), &pinned());
    assert_eq!(
        pinned().horizontal.unwrap()[1],
        Breakpoint {
            threshold: 40,
            class: "-normal".into()
        }
    );
}

#[test]
fn rejected_declarations_keep_the_previous_one() {
    let mut session = session(39, 10);
    session.set_breakpoints(pinned()).unwrap();
    for rejected in [
        Breakpoints::default().with_horizontal([(40, "-wide"), (0, "-narrow")]),
        Breakpoints::default().with_horizontal([(0, "-a"), (0, "-b")]),
        Breakpoints::default().with_horizontal([(0, "")]),
        Breakpoints::default().with_horizontal([(0, "two words")]),
        Breakpoints::default().with_horizontal([(0, ".dot")]),
        Breakpoints::default()
            .with_horizontal([(0, "-small")])
            .with_vertical([(0, "-small")]),
        Breakpoints::default().with_vertical([(0, "-x"), (10, "-x")]),
    ] {
        assert!(matches!(
            session.set_breakpoints(rejected.clone()),
            Err(Error::InvalidBreakpoints)
        ));
        assert!(matches!(
            session.set_screen_breakpoints(rejected),
            Err(Error::InvalidBreakpoints)
        ));
    }
    assert_eq!(session.breakpoints().unwrap(), &pinned());
    assert_eq!(
        session.screen_breakpoints().unwrap(),
        &Breakpoints::default()
    );
    assert_eq!(session.breakpoint_classes().unwrap(), ["-narrow", "-short"]);

    let error = document::execute(
        &mut session,
        &json!({"op": "set_breakpoints", "horizontal": [[10, "-b"], [5, "-a"]]}).to_string(),
    )
    .unwrap_err();
    assert_eq!(
        root_cause(&error),
        "breakpoint thresholds must ascend and classes must be unique identifiers"
    );
    for malformed in [
        json!({"op": "set_breakpoints", "horizontal": [[-1, "-a"]]}),
        json!({"op": "set_breakpoints", "horizontal": [[0]]}),
        json!({"op": "set_breakpoints", "horizontal": [{"threshold": 0, "class": "-a"}]}),
        json!({"op": "set_breakpoints", "diagonal": [[0, "-a"]]}),
        json!({"op": "set_screen_breakpoints", "horizontal": [[70000, "-a"]]}),
    ] {
        assert!(document::execute(&mut session, &malformed.to_string()).is_err());
    }
    assert_eq!(session.breakpoints().unwrap(), &pinned());
}

#[test]
fn screens_keep_their_own_declarations() {
    let mut session = session(50, 8);
    session.set_breakpoints(pinned()).unwrap();
    let screen = Breakpoints::default().with_horizontal([(0, "-compact"), (30, "-roomy")]);
    session
        .push_screen("settings", ScreenKind::Screen, Node::label(10, "Hint"))
        .unwrap();
    assert_eq!(session.breakpoint_classes().unwrap(), ["-normal", "-short"]);
    session.set_screen_breakpoints(screen.clone()).unwrap();
    assert_eq!(session.breakpoint_classes().unwrap(), ["-roomy", "-short"]);
    assert_eq!(session.query(".-roomy").unwrap(), [10]);

    session
        .add_screen_mode("other", Node::label(20, "Other"))
        .unwrap();
    session.switch_screen_mode("other").unwrap();
    assert_eq!(
        session.screen_breakpoints().unwrap(),
        &Breakpoints::default()
    );
    assert_eq!(session.breakpoint_classes().unwrap(), ["-normal", "-short"]);
    session
        .set_screen_breakpoints(Breakpoints::default().with_horizontal(Vec::<(u16, String)>::new()))
        .unwrap();
    assert_eq!(session.breakpoint_classes().unwrap(), ["-short"]);

    session.switch_screen_mode("default").unwrap();
    assert_eq!(session.screen_breakpoints().unwrap(), &screen);
    assert_eq!(session.breakpoint_classes().unwrap(), ["-roomy", "-short"]);
    session.pop_screen(None).unwrap();
    assert_eq!(
        session.screen_breakpoints().unwrap(),
        &Breakpoints::default()
    );
    assert_eq!(session.breakpoint_classes().unwrap(), ["-normal", "-short"]);

    session.switch_screen_mode("other").unwrap();
    assert_eq!(session.breakpoint_classes().unwrap(), ["-short"]);
}

#[test]
fn sizes_below_every_threshold_carry_no_class() {
    let mut session = session(29, 4);
    session
        .set_breakpoints(Breakpoints::default().with_horizontal([(30, "-narrow")]))
        .unwrap();
    assert!(session.breakpoint_classes().unwrap().is_empty());
    assert!(side_displayed(&mut session));
    session
        .inject_interaction(InteractionInput::Resize {
            columns: 30,
            rows: 4,
        })
        .unwrap();
    session
        .poll_interaction(std::time::Duration::ZERO)
        .map(outcome)
        .unwrap();
    assert_eq!(session.breakpoint_classes().unwrap(), ["-narrow"]);
    assert!(!side_displayed(&mut session));
    session.set_breakpoints(Breakpoints::default()).unwrap();
    assert!(session.breakpoint_classes().unwrap().is_empty());
    assert!(side_displayed(&mut session));
}

/// The innermost error of a chain: the specific message that `Display`
/// leaves to `source()`.
fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
