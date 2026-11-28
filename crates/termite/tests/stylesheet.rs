use termite::{Color, ColorDepth, Error, Node, Session, Size, Style, Theme};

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
                        .identified("go")
                        .class("primary")
                        .styled(Style {
                            foreground: Color::White,
                            ..Style::default()
                        }),
                ],
            )
            .identified("root"),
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
        before.cell(0, 0).unwrap().style.foreground,
        Color::Indexed(196)
    );
    assert!(before.cell(0, 0).unwrap().style.bold);
    assert!(matches!(
        session.set_stylesheet("#go { color: unknown; }"),
        Err(Error::InvalidStyle(_))
    ));
    assert_eq!(session.draw().unwrap(), before);

    session
        .set_color_token("accent", Color::Rgb(0, 255, 0))
        .unwrap();
    assert_eq!(
        session.draw().unwrap().cell(0, 0).unwrap().style.foreground,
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
            .identified("root"),
        )
        .unwrap();
    session
        .set_stylesheet("#root > column label { color: #112233; }")
        .unwrap();
    assert_eq!(
        session.draw().unwrap().cell(0, 0).unwrap().style.foreground,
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
        session.draw().unwrap().cell(0, 0).unwrap().style.foreground,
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
