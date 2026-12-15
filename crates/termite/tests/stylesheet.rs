use termite::{Color, ColorDepth, Error, Node, Session, Size, Style, Theme};

#[test]
fn text_flags_cascade_and_follow_wide_action_spans_and_captions() {
    use termite::{Blink, RichText, TextSpan, TextTarget, Underline, document};

    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    session
        .submit(
            Node::column(
                1,
                vec![
                    Node::rich_text(
                        2,
                        RichText::new(vec![
                            TextSpan::plain("界").targeted(TextTarget::Action(42)),
                            TextSpan::plain(" here"),
                        ]),
                    )
                    .with_id("content"),
                ],
            )
            .with_id("box")
            .with_border_title(RichText::plain("Title")),
        )
        .unwrap();
    let css = concat!(
        "#box { border: solid cyan; border-title-style: dim reverse; } ",
        "#content { bold: true; text-style: not bold italic overline; ",
        "underline-color: #123456; link-style: uu blink; ",
        "link-style-hover: not italic not underline strike; } ",
    );
    session.set_stylesheet(css).unwrap();
    let frame = session.draw().unwrap();
    let attributes = frame.text_attributes(1, 1).unwrap();
    assert_eq!(frame.cell(1, 1).unwrap().symbol(), "界");
    assert!(!frame.cell(1, 1).unwrap().style().bold);
    assert_eq!(frame.text_attributes(2, 1), Some(attributes));
    assert_eq!(frame.text_target(2, 1), Some((2, &TextTarget::Action(42))));
    assert!(attributes.italic && attributes.overline);
    assert_eq!(attributes.underline, Underline::Double);
    assert_eq!(attributes.underline_color, Color::Rgb(18, 52, 86));
    assert_eq!(attributes.blink, Blink::Slow);
    let title_column = (0..12)
        .find(|&column| frame.cell(column, 0).unwrap().symbol() == "T")
        .unwrap();
    let title = frame.text_attributes(title_column, 0).unwrap();
    assert!(title.dim && title.reverse);

    document::execute(&mut session, r#"{"op":"inject_interaction","input":{"kind":"pointer","column":2,"row":1,"pointer":"move"}}"#).unwrap();
    document::execute(&mut session, r#"{"op":"poll_interaction","timeout_ms":0}"#).unwrap();
    let hovered = session.draw().unwrap();
    let attributes = hovered.text_attributes(1, 1).unwrap();
    assert!(!attributes.italic && attributes.overline && attributes.strike);
    assert_eq!(attributes.underline, Underline::None);
    assert_eq!(attributes.blink, Blink::Slow);
    assert_eq!(hovered.text_target(2, 1), frame.text_target(2, 1));

    assert!(
        session
            .set_stylesheet("#content { text-style: bold not; }")
            .is_err()
    );
    assert_eq!(session.draw().unwrap(), hovered);
}

#[test]
fn important_state_rules_apply_tokens_and_reject_malformed_replacement() {
    let mut session = Session::headless(Size::new(9, 1), Theme::default()).unwrap();
    session.set_color_depth(ColorDepth::Indexed).unwrap();
    session
        .set_color_token("accent", Color::Rgb(255, 0, 0))
        .unwrap();
    session
        .submit(
            Node::row(
                1,
                vec![
                    Node::button(2, "Go", 1)
                        .with_id("go")
                        .with_class("primary")
                        .with_style(Style::new().with_foreground(Color::BrightWhite)),
                ],
            )
            .with_id("root"),
        )
        .unwrap();

    session
        .set_stylesheet(concat!(
            "* { color: cyan; } ",
            "#go { color: white; } ",
            "#root > .primary:focus { color: var(--accent) !important; bold: true !important; } ",
            ".primary:focus { color: cyan !important; }",
        ))
        .unwrap();

    let before = session.draw().unwrap();
    assert_eq!(
        before.cell(0, 0).unwrap().style().foreground,
        Color::Indexed(196)
    );
    assert!(before.cell(0, 0).unwrap().style().bold);
    assert!(matches!(
        session.set_stylesheet("#go { color: unknown; }"),
        Err(Error::InvalidStyle(_))
    ));
    assert_eq!(session.draw().unwrap(), before);

    session
        .set_color_token("accent", Color::Rgb(0, 255, 0))
        .unwrap();
    assert_eq!(
        session
            .draw()
            .unwrap()
            .cell(0, 0)
            .unwrap()
            .style()
            .foreground,
        Color::Indexed(46)
    );
}

#[test]
fn descendant_and_child_match_with_nonmatching_intermediate_ancestor() {
    let mut session = Session::headless(Size::new(10, 1), Theme::default()).unwrap();
    session
        .submit(
            Node::row(
                1,
                vec![Node::column(
                    2,
                    vec![Node::row(
                        3,
                        vec![Node::column(4, vec![Node::label(5, "match")])],
                    )],
                )],
            )
            .with_id("root"),
        )
        .unwrap();
    session
        .set_stylesheet("#root > column label { color: #112233; }")
        .unwrap();
    assert_eq!(
        session
            .draw()
            .unwrap()
            .cell(0, 0)
            .unwrap()
            .style()
            .foreground,
        Color::Rgb(17, 34, 51)
    );
}

#[test]
fn a_nested_rule_follows_its_enclosing_rule_in_the_cascade() {
    let mut session = Session::headless(Size::new(5, 1), Theme::default()).unwrap();
    session.submit(Node::label(1, "help")).unwrap();
    session
        .set_stylesheet("label { & { color: #112233; } color: white; }")
        .unwrap();
    assert_eq!(
        session
            .draw()
            .unwrap()
            .cell(0, 0)
            .unwrap()
            .style()
            .foreground,
        Color::Rgb(17, 34, 51)
    );
}

#[test]
fn repeated_variable_aliases_have_a_bounded_expansion() {
    use std::fmt::Write as _;

    let mut session = Session::headless(Size::new(5, 1), Theme::default()).unwrap();
    let mut stylesheet = String::from("$size0: 1;\n");
    for level in 1..=24 {
        let previous = level - 1;
        writeln!(stylesheet, "$size{level}: $size{previous} $size{previous};").unwrap();
    }
    let error = session.set_stylesheet(&stylesheet).unwrap_err();
    assert!(matches!(
        error,
        Error::InvalidStyle(diagnostic)
            if diagnostic.message == "stylesheet variable expansion exceeds limit"
                && stylesheet[diagnostic.offset..].starts_with("$size")
    ));
}
