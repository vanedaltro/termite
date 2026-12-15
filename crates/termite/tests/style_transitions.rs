use std::time::Duration;

use termite::{
    Color, ColorDepth, Easing, Error, Motion, MotionEvent, MotionTiming, MotionValue, Node, Rect,
    RichText, ScreenKind, Session, Size, TextSpan, TextTarget, Theme,
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn width(session: &mut Session, key: u64) -> u16 {
    let frame = session.draw().unwrap();
    frame
        .geometry()
        .iter()
        .find(|geometry| geometry.key == key)
        // A node with no area has no geometry entry.
        .map_or(0, |geometry| geometry.bounds.width)
}

fn scene(class: Option<&str>) -> Node {
    let mut grow = Node::label(2, "Gr").with_id("grow");
    if let Some(class) = class {
        grow = grow.with_class(class);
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
        .submit(Node::column(1, vec![Node::label(2, "Ti").with_id("tint")]))
        .unwrap();
    session
        .set_color_token("accent", Color::Rgb(0, 0, 0))
        .unwrap();
    session
        .set_stylesheet("#tint { width: 4; background: $accent; transition: background 1s; }")
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(0, 0, 0)
    );
    session
        .set_color_token("accent", Color::Rgb(200, 0, 0))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(0, 0, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(100, 0, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(200, 0, 0)
    );
    // After completion the declaration follows the token again without motion.
    session.set_reduced_motion(true).unwrap();
    session
        .set_color_token("accent", Color::Rgb(0, 50, 0))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(0, 50, 0)
    );
}

#[test]
fn curved_easings_sample_exact_dimensions() {
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session
        .set_stylesheet(
            "#grow { width: 4; height: 1; transition: width 1s out_quad; }\n\
             #grow.on { width: 8; }\n",
        )
        .unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    // out_quad(0.5) = 0.75, so 4 + 4 * 0.75 = 7.
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 7);
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 8);
}

#[test]
fn overshooting_easings_keep_dimensions_and_padding_at_zero() {
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session
        .set_stylesheet(
            "#grow { width: 0; height: 1; transition: width 1s in_back; }\n\
             #grow.on { width: 10; }\n",
        )
        .unwrap();
    assert_eq!(width(&mut session, 2), 0);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 0);
    // in_back(0.3) is about -0.08, which would be -0.8 cells.
    session.advance_clock(ms(300)).unwrap();
    assert_eq!(width(&mut session, 2), 0);
    // in_back(0.9) is about 0.591.
    session.advance_clock(ms(600)).unwrap();
    assert_eq!(width(&mut session, 2), 6);

    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session
        .set_stylesheet(
            "#grow { width: 10; height: 1; transition: width 1s out_back; }\n\
             #grow.on { width: 0; }\n",
        )
        .unwrap();
    session.submit(scene(None)).unwrap();
    assert_eq!(width(&mut session, 2), 10);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 10);
    // out_back(0.6) is about 1.099, which would be -0.99 cells.
    session.advance_clock(ms(600)).unwrap();
    assert_eq!(width(&mut session, 2), 0);
    session.advance_clock(ms(400)).unwrap();
    assert_eq!(width(&mut session, 2), 0);

    // The same overshoot on min-width stops at zero as well.
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session
        .set_stylesheet(
            "#grow { width: auto; min-width: 10; height: 1; transition: min-width 1s out_back; }\n\
             #grow.on { min-width: 0; }\n",
        )
        .unwrap();
    session.submit(scene(None)).unwrap();
    assert_eq!(width(&mut session, 2), 10);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 10);
    session.advance_clock(ms(600)).unwrap();
    assert_eq!(width(&mut session, 2), 2);

    // Padding that overshoots past zero keeps content inside the box.
    let mut session = Session::headless(Size::new(16, 3), Theme::default()).unwrap();
    session
        .set_stylesheet(
            "#grow { width: 12; height: 1; padding-left: 30; \
             transition: padding-left 1s out_back; }\n\
             #grow.on { padding-left: 0; }\n",
        )
        .unwrap();
    session.submit(scene(None)).unwrap();
    session.draw().unwrap();
    session.submit(scene(Some("on"))).unwrap();
    session.draw().unwrap();
    session.advance_clock(ms(600)).unwrap();
    // Negative padding would have shifted "Gr" two cells left of the box.
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol(), "G");
    assert_eq!(frame.cell(1, 0).unwrap().symbol(), "r");
}

#[test]
fn theme_switches_and_focus_start_color_transitions() {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    session.switch_theme("dark").unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "Ti").with_id("tint"),
                Node::button(3, "Go", 1).with_id("go"),
                Node::button(4, "No", 2),
            ],
        ))
        .unwrap();
    session
        .set_stylesheet(
            "#tint { width: 4; height: 1; background: $primary; \
             transition: background 1s linear; }\n\
             #go { width: 4; height: 1; background: #000000; transition: background 1s linear; }\n\
             #go:focus { background: #00ff00; }\n",
        )
        .unwrap();
    session.focus(4).unwrap();
    let frame = session.draw().unwrap();
    // The dark primary is #81b6ff.
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(0x81, 0xb6, 0xff)
    );
    session.switch_theme("light").unwrap();
    session.focus(3).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(0x81, 0xb6, 0xff)
    );
    assert_eq!(
        frame.cell(0, 1).unwrap().style().background,
        Color::Rgb(0, 0, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    // Halfway to the light primary #174f9b, truncating each channel.
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(76, 130, 205)
    );
    assert_eq!(
        frame.cell(0, 1).unwrap().style().background,
        Color::Rgb(0, 0x7f, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().background,
        Color::Rgb(0x17, 0x4f, 0x9b)
    );
    assert_eq!(
        frame.cell(0, 1).unwrap().style().background,
        Color::Rgb(0, 0xff, 0)
    );
}

#[test]
fn inherited_underline_color_follows_the_moving_ancestor() {
    let mut session = Session::headless(Size::new(8, 1), Theme::default()).unwrap();
    let tree = |class: Option<&str>| {
        let mut parent = Node::column(1, vec![Node::label(2, "Kid")]).with_id("parent");
        if let Some(class) = class {
            parent = parent.with_class(class);
        }
        Node::column(9, vec![parent])
    };
    session.submit(tree(None)).unwrap();
    session
        .set_stylesheet(
            "#parent { text-style: underline; underline-color: #000000; \
             transition: underline-color 1s linear; }\n\
             #parent.on { underline-color: #0000ff; }\n",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.text_attributes(0, 0).unwrap().underline_color,
        Color::Rgb(0, 0, 0)
    );
    session.submit(tree(Some("on"))).unwrap();
    session.draw().unwrap();
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.text_attributes(0, 0).unwrap().underline_color,
        Color::Rgb(0, 0, 0x7f)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.text_attributes(0, 0).unwrap().underline_color,
        Color::Rgb(0, 0, 0xff)
    );
}

#[test]
fn discrete_position_holds_until_the_interval_ends() {
    let mut session = Session::headless(Size::new(8, 3), Theme::default()).unwrap();
    let tree = |class: Option<&str>| {
        let mut moved = Node::label(3, "B").with_id("b");
        if let Some(class) = class {
            moved = moved.with_class(class);
        }
        Node::column(1, vec![Node::label(2, "A"), moved])
    };
    let row = |session: &mut Session| {
        let frame = session.draw().unwrap();
        frame
            .geometry()
            .iter()
            .find(|geometry| geometry.key == 3)
            .map(|geometry| geometry.bounds.y)
            .unwrap()
    };
    session.submit(tree(None)).unwrap();
    session
        .set_stylesheet(
            "#b { height: 1; position: relative; transition: position 1s linear; }\n\
             #b.on { position: absolute; }\n",
        )
        .unwrap();
    assert_eq!(row(&mut session), 1);
    session.submit(tree(Some("on"))).unwrap();
    assert_eq!(row(&mut session), 1);
    session.advance_clock(ms(999)).unwrap();
    assert_eq!(row(&mut session), 1);
    session.advance_clock(ms(1)).unwrap();
    // Absolute placement leaves the flow and starts at the parent origin.
    assert_eq!(row(&mut session), 0);
}

#[test]
fn hit_testing_follows_the_sampled_width_inside_a_clipped_parent() {
    let mut session = Session::headless(Size::new(16, 2), Theme::default()).unwrap();
    let tree = |class: Option<&str>| {
        let mut grow = Node::label(3, "Gr").with_id("grow");
        if let Some(class) = class {
            grow = grow.with_class(class);
        }
        Node::column(1, vec![Node::column(2, vec![grow]).with_id("clip")])
    };
    session.submit(tree(None)).unwrap();
    session
        .set_stylesheet(
            "#clip { width: 6; height: 1; }\n\
             #grow { width: 2; height: 1; transition: width 1s linear; }\n\
             #grow.on { width: 10; }\n",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.hit_test(1, 0), Some(3));
    assert_ne!(frame.hit_test(3, 0), Some(3));
    session.submit(tree(Some("on"))).unwrap();
    session.draw().unwrap();
    session.advance_clock(ms(250)).unwrap();
    let frame = session.draw().unwrap();
    // A width of 4 reaches column 3 but not column 4.
    assert_eq!(frame.hit_test(3, 0), Some(3));
    assert_ne!(frame.hit_test(4, 0), Some(3));
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    // A width of 8 is clipped by the 6-cell parent.
    assert_eq!(frame.hit_test(5, 0), Some(3));
    assert_ne!(frame.hit_test(6, 0), Some(3));
    assert_ne!(frame.hit_test(7, 0), Some(3));
}

fn row_text(frame: &termite::RenderedFrame, row: u16, columns: u16) -> String {
    (0..columns)
        .map(|column| frame.cell(column, row).unwrap().symbol().to_owned())
        .collect()
}

#[test]
fn suspended_screens_ignore_active_motion_on_repeated_keys() {
    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "BBBBBBBBBBBB").with_id("b")],
        ))
        .unwrap();
    session
        .set_stylesheet(
            "#b { width: 3; height: 1; }\n\
             #m { width: 2; height: 1; transition: width 1s linear; }\n\
             #m.on { width: 10; }\n",
        )
        .unwrap();
    let modal = |class: Option<&str>| {
        let mut moving = Node::label(2, "MMMMMMMMMMMM").with_id("m");
        if let Some(class) = class {
            moving = moving.with_class(class);
        }
        Node::column(1, vec![moving])
    };
    session
        .push_screen(
            "dialog",
            ScreenKind::Modal {
                bounds: Rect::new(0, 2, 12, 2),
            },
            modal(None),
        )
        .unwrap();
    // The modal shares keys 1 and 2 with the suspended base screen.
    assert_eq!(width(&mut session, 2), 2);
    session.submit(modal(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 2);
    for (step, moving) in [(250, 4), (250, 6), (500, 10)] {
        session.advance_clock(ms(step)).unwrap();
        let frame = session.draw().unwrap();
        assert_eq!(row_text(&frame, 0, 12), "BBB         ", "base at {moving}");
        assert_eq!(
            row_text(&frame, 2, 12),
            format!("{:<12}", "M".repeat(moving)),
        );
    }
}

#[test]
fn screen_changes_discard_motion_of_the_old_generation() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session.set_stylesheet(CSS).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 6);

    // A pushed screen reusing the keys mounts with its resolved value.
    session
        .push_screen("other", ScreenKind::Screen, scene(None))
        .unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.advance_clock(ms(100)).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    // The restored screen does not resume the interrupted interval.
    session.pop_screen(None).unwrap();
    assert_eq!(width(&mut session, 2), 8);
    session.advance_clock(ms(100)).unwrap();
    assert_eq!(width(&mut session, 2), 8);
}

#[test]
fn explicit_transitions_keep_their_handles_and_events() {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session.submit(scene(None)).unwrap();
    session.set_stylesheet(CSS).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    session.submit(scene(Some("on"))).unwrap();
    assert_eq!(width(&mut session, 2), 4);
    // Stylesheet scheduling takes no public IDs, so IDs 0 and 1 stay free.
    for id in [0, 1] {
        session
            .start_transition(
                id,
                Motion {
                    from: MotionValue::Number(0),
                    to: MotionValue::Number(10),
                    timing: MotionTiming::Duration(ms(1000)),
                    delay: Duration::ZERO,
                    easing: Easing::Linear,
                },
            )
            .unwrap();
    }
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 6);
    assert_eq!(
        session.transition_value(0).unwrap(),
        Some(MotionValue::Number(5))
    );
    assert_eq!(session.poll_motion().unwrap(), None);
    assert!(session.cancel_transition(1).unwrap());
    assert_eq!(
        session.poll_motion().unwrap(),
        Some(MotionEvent::Cancelled {
            id: termite::TransitionId::new(1),
            value: MotionValue::Number(5),
        })
    );
    session.advance_clock(ms(500)).unwrap();
    assert_eq!(width(&mut session, 2), 8);
    assert_eq!(
        session.poll_motion().unwrap(),
        Some(MotionEvent::Completed {
            id: termite::TransitionId::new(0),
            value: MotionValue::Number(10),
        })
    );
    // The finished stylesheet interval adds no events of its own.
    assert_eq!(session.poll_motion().unwrap(), None);
    assert_eq!(session.transition_value(2).unwrap(), None);
}

#[test]
fn colors_interpolate_before_profile_conversion() {
    let css = "#tint { width: 4; height: 1; background: #000000; \
               transition: background 1s linear; }\n\
               #tint.on { background: #ff8000; }\n";
    let tree = |class: Option<&str>| {
        let mut tint = Node::label(2, "Ti").with_id("tint");
        if let Some(class) = class {
            tint = tint.with_class(class);
        }
        Node::column(1, vec![tint])
    };
    let still = |depth: ColorDepth, color: &str| {
        let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
        session.set_color_depth(depth).unwrap();
        session.submit(tree(None)).unwrap();
        session
            .set_stylesheet(&format!(
                "#tint {{ width: 4; height: 1; background: {color}; }}"
            ))
            .unwrap();
        session
            .draw()
            .unwrap()
            .cell(0, 0)
            .unwrap()
            .style()
            .background
    };
    for depth in [ColorDepth::Indexed, ColorDepth::Monochrome] {
        let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
        session.set_color_depth(depth).unwrap();
        session.submit(tree(None)).unwrap();
        session.set_stylesheet(css).unwrap();
        session.draw().unwrap();
        session.submit(tree(Some("on"))).unwrap();
        session.draw().unwrap();
        session.advance_clock(ms(500)).unwrap();
        let frame = session.draw().unwrap();
        // The truecolor midpoint #7f4000 is converted once, at paint time.
        assert_eq!(
            frame.cell(0, 0).unwrap().style().background,
            still(depth, "#7f4000"),
            "{depth:?}"
        );
        session.advance_clock(ms(500)).unwrap();
        let frame = session.draw().unwrap();
        assert_eq!(
            frame.cell(0, 0).unwrap().style().background,
            still(depth, "#ff8000"),
            "{depth:?}"
        );
    }
    // The indexed midpoint is a third palette entry, not either endpoint.
    assert_ne!(
        still(ColorDepth::Indexed, "#7f4000"),
        still(ColorDepth::Indexed, "#000000")
    );
    assert_ne!(
        still(ColorDepth::Indexed, "#7f4000"),
        still(ColorDepth::Indexed, "#ff8000")
    );
}

#[test]
fn link_and_scrollbar_colors_interpolate() {
    let links = |class: Option<&str>| {
        let text = RichText::new(vec![
            TextSpan::plain("Go").targeted(TextTarget::Action(1)),
            TextSpan::plain(" x"),
        ]);
        let mut links = Node::rich_text(2, text).with_id("links");
        if let Some(class) = class {
            links = links.with_class(class);
        }
        Node::column(1, vec![links])
    };
    let mut session = Session::headless(Size::new(6, 1), Theme::default()).unwrap();
    session.submit(links(None)).unwrap();
    session
        .set_stylesheet(
            "#links { link-color: #000000; transition: link-color 1s linear; }\n\
             #links.on { link-color: #00ff00; }\n",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().foreground,
        Color::Rgb(0, 0, 0)
    );
    session.submit(links(Some("on"))).unwrap();
    session.draw().unwrap();
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(0, 0).unwrap().style().foreground,
        Color::Rgb(0, 0x7f, 0)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(
        frame.cell(1, 0).unwrap().style().foreground,
        Color::Rgb(0, 0xff, 0)
    );

    let scroller = |class: Option<&str>| {
        let mut scroll =
            Node::scroll(1, Size::new(6, 10), 0, 0, Node::label(2, "Guide")).with_id("docs");
        if let Some(class) = class {
            scroll = scroll.with_class(class);
        }
        scroll
    };
    let track = |frame: &termite::RenderedFrame| {
        (0..3)
            .flat_map(|row| (0..6).map(move |column| (column, row)))
            .map(|(column, row)| frame.cell(column, row).unwrap().style().background)
            .collect::<Vec<_>>()
    };
    let mut session = Session::headless(Size::new(6, 3), Theme::default()).unwrap();
    session.submit(scroller(None)).unwrap();
    session
        .set_stylesheet(
            "#docs { scrollbar-visibility: visible; scrollbar-background: #000000; \
             transition: scrollbar-background 1s linear; }\n\
             #docs.on { scrollbar-background: #0000ff; }\n",
        )
        .unwrap();
    let frame = session.draw().unwrap();
    assert!(
        track(&frame).contains(&Color::Rgb(0, 0, 0)),
        "{:?}",
        track(&frame)
    );
    session.submit(scroller(Some("on"))).unwrap();
    session.draw().unwrap();
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert!(
        track(&frame).contains(&Color::Rgb(0, 0, 0x7f)),
        "{:?}",
        track(&frame)
    );
    session.advance_clock(ms(500)).unwrap();
    let frame = session.draw().unwrap();
    assert!(
        track(&frame).contains(&Color::Rgb(0, 0, 0xff)),
        "{:?}",
        track(&frame)
    );
}
