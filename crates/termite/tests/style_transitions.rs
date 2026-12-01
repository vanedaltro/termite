use std::time::Duration;

use termite::{Color, Error, Node, Session, Size, Theme};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn width(session: &mut Session, key: u64) -> u16 {
    let frame = session.draw().unwrap();
    frame
        .geometry()
        .iter()
        .find(|geometry| geometry.key == key)
        .map(|geometry| geometry.bounds.width)
        .unwrap()
}

fn scene(class: Option<&str>) -> Node {
    let mut grow = Node::label(2, "Gr").identified("grow");
    if let Some(class) = class {
        grow = grow.class(class);
    }
    Node::column(1, vec![grow])
}

const CSS: &str = "#grow { width: 4; height: 1; transition: width 1s linear; }\n\
                   #grow.on { width: 8; }\n";

#[test]
fn malformed_transition_lists_reject_the_whole_stylesheet_and_keep_motion() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session.set_stylesheet(CSS).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.advance_clock(ms(250)).unwrap();
    assert_eq!(width(&mut session, 2), 5);

    for invalid in [
        "transition: width 1q;",
        "transition: width 1s wobble;",
        "transition: width -1s;",
        "transition: width 1s linear 1s extra;",
        "transition: unknown-property 1s;",
        "transition: width 1s, , opacity;",
        "transition: transition 1s;",
        "transition: ;",
    ] {
        let css = format!("#grow {{ width: 4; }}\n#grow {{ {invalid} }}");
        let error = session.set_stylesheet(&css).unwrap_err();
        assert!(
            matches!(&error, Error::InvalidStyle(diagnostic)
                if css[diagnostic.offset..].trim_start().starts_with("transition")),
            "{invalid}: {error:?}"
        );
    }
    // The rejected reloads left the previous stylesheet and its queued work.
    session.advance_clock(ms(250)).unwrap();
    assert_eq!(width(&mut session, 2), 6);
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 8);
}

#[test]
fn accepted_transition_forms_and_easing_names() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    for valid in [
        "transition: width;",
        "transition: width 1;",
        "transition: width 0.5s in_out_cubic;",
        "transition: width 200ms out-bounce 50ms;",
        "transition: padding 1s none, offset 2s round 0;",
        "transition: width 1s in_elastic, width 2s;",
        "transition: none;",
        "transition: initial;",
        "transition: text-wrap 100ms linear, position 1s;",
    ] {
        session
            .set_stylesheet(&format!("#grow {{ {valid} }}"))
            .unwrap_or_else(|error| panic!("{valid}: {error:?}"));
    }
}

#[test]
fn delay_hold_zero_duration_and_dropped_declarations() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session
        .set_stylesheet(
            "#grow { width: 4; height: 1; transition: width 0 linear 100ms; }\n\
             #grow.on { width: 8; }\n",
        )
        .unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.advance_clock(ms(99)).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.advance_clock(ms(1)).unwrap();
    assert_eq!(width(&mut session, 2), 8);

    // Removing the declaration mid-flight applies the current target.
    session.set_stylesheet(CSS).unwrap();
    session.submit(scene(None)).unwrap();
    assert_eq!(width(&mut session, 2), 8);
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 6);
    session
        .set_stylesheet("#grow { width: 4; height: 1; }\n#grow.on { width: 8; }\n")
        .unwrap();
    assert_eq!(width(&mut session, 2), 4);
}

#[test]
fn unmount_and_remount_discard_motion_and_start_from_resolved_values() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session.set_stylesheet(CSS).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 6);

    session.submit(Node::column(1, vec![])).unwrap();
    session.draw().unwrap();
    // A new mount uses the resolved value immediately.
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 8);
}

#[test]
fn token_changes_retarget_colors_and_keep_the_symbolic_destination() {
    let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "Ti").identified("tint")],
        ))
        .unwrap();
    session
        .set_color_token("accent", Color::Rgb(0, 0, 0))
        .unwrap();
    session
        .set_stylesheet("#tint { width: 4; background: $accent; transition: background 1s; }")
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(0, 0, 0)
    );
    session
        .set_color_token("accent", Color::Rgb(200, 0, 0))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(0, 0, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(100, 0, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(200, 0, 0)
    );
    // After completion the declaration follows the token again without motion.
    session.set_reduced_motion(true).unwrap();
    session
        .set_color_token("accent", Color::Rgb(0, 50, 0))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(0, 50, 0)
    );
}
