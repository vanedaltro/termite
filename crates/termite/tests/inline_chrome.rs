use termite::{
    BindingAvailability, BindingScope, ChromeTextStyle, Color, FooterHintStyles, FooterOptions,
    FooterPresentation, FooterRunStyle, HeaderOptions, HeaderTitleStyles, KeyBinding, KeySymbol,
    Modifiers, Node, Session, Shortcut, Size, TextAttributeOverrides, TextStyle, TextTarget, Theme,
    Underline, document,
};

fn bind(session: &mut Session, key: char, label: &str, action: u64) {
    session
        .bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Character(key),
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )
        .unwrap();
}

fn row_text(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.clone())
        .collect()
}

fn underlined() -> TextAttributeOverrides {
    TextAttributeOverrides {
        underline: Some(Underline::Single),
        ..TextAttributeOverrides::default()
    }
}

fn hint_styles() -> FooterHintStyles {
    FooterHintStyles {
        key: FooterRunStyle::new(ChromeTextStyle::new(TextStyle {
            background: Some(Color::Indexed(4)),
            bold: Some(true),
            ..TextStyle::default()
        }))
        .with_padding(1, 1),
        description: FooterRunStyle::new(
            ChromeTextStyle::new(TextStyle {
                foreground: Some(Color::Indexed(2)),
                ..TextStyle::default()
            })
            .with_attributes(underlined()),
        )
        .with_padding(2, 1),
    }
}

#[test]
fn styled_header_keeps_literal_titles_and_styles_each_field() {
    let mut session = Session::headless(Size::new(24, 2), Theme::default()).unwrap();
    session.set_title("[b]App").unwrap();
    session.set_subtitle("Sub").unwrap();
    let styles = HeaderTitleStyles {
        title: ChromeTextStyle::new(TextStyle {
            foreground: Some(Color::Indexed(2)),
            ..TextStyle::default()
        }),
        subtitle: ChromeTextStyle::new(TextStyle {
            foreground: Some(Color::Indexed(3)),
            ..TextStyle::default()
        })
        .with_attributes(underlined()),
    };
    session
        .submit(Node::header(1, HeaderOptions::default()).with_header_title_styles(styles))
        .unwrap();
    assert_eq!(row_text(&mut session, 0), "[b]App — Sub            ");
    let frame = session.draw().unwrap();
    let title = frame.cell(0, 0).unwrap().style;
    assert_eq!(title.foreground, Color::Indexed(2));
    assert!(title.bold, "the title keeps its default weight");
    assert_eq!(
        frame.text_attributes(0, 0).unwrap().underline,
        Underline::None
    );
    // The separator takes the subtitle colors but not its attributes.
    assert_eq!(
        frame.cell(7, 0).unwrap().style.foreground,
        Color::Indexed(3)
    );
    assert_eq!(
        frame.text_attributes(7, 0).unwrap().underline,
        Underline::None
    );
    assert_eq!(
        frame.cell(9, 0).unwrap().style.foreground,
        Color::Indexed(3)
    );
    assert_eq!(
        frame.text_attributes(9, 0).unwrap().underline,
        Underline::Single
    );

    // A title that starts like the separator is still the title.
    session.set_title(" — x").unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(1, 0).unwrap().symbol, "—");
    assert_eq!(
        frame.cell(1, 0).unwrap().style.foreground,
        Color::Indexed(2)
    );

    // Removing the styles restores the plain header.
    session
        .submit(Node::header(1, HeaderOptions::default()).with_header_title_styles(None))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_ne!(
        frame.cell(1, 0).unwrap().style.foreground,
        Color::Indexed(2)
    );
    assert_eq!(
        frame.text_attributes(9, 0).unwrap().underline,
        Underline::None
    );
}

#[test]
fn styled_footer_runs_share_padded_extents_with_targets_and_scrolling() {
    let mut session = Session::headless(Size::new(20, 1), Theme::default()).unwrap();
    session
        .submit(Node::footer(1, FooterOptions::default()).with_footer_hint_styles(hint_styles()))
        .unwrap();
    bind(&mut session, 'r', "Run\nDetails", 31);
    bind(&mut session, 's', "Stop", 32);
    assert_eq!(row_text(&mut session, 0), " r   Run    s   Stop");
    let frame = session.draw().unwrap();
    let target = |column| {
        frame
            .text_target(column, 0)
            .map(|(_, target)| target.clone())
    };
    assert_eq!(target(0), Some(TextTarget::Action(31)));
    assert_eq!(target(3), Some(TextTarget::Action(31)));
    assert_eq!(target(8), Some(TextTarget::Action(31)));
    assert_eq!(target(9), None, "the gap between hints is not a target");
    assert_eq!(target(11), Some(TextTarget::Action(32)));
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Indexed(4)
    );
    assert_eq!(
        frame.text_attributes(3, 0).unwrap().underline,
        Underline::None
    );
    assert_eq!(
        frame.text_attributes(5, 0).unwrap().underline,
        Underline::Single
    );
    assert_eq!(session.scroll_state(1).unwrap().max_x, 1);

    // The plain footer keeps its original spacing and limit.
    session
        .submit(Node::footer_with_presentation(
            1,
            FooterOptions::default(),
            FooterPresentation::default(),
        ))
        .unwrap();
    assert_eq!(row_text(&mut session, 0), "r Run  s Stop       ");
    assert_eq!(session.scroll_state(1).unwrap().max_x, 0);
}

#[test]
fn scene_footer_styles_match_the_rust_builder() {
    let scene = r#"{"op":"submit","root":{"kind":"footer","key":1,"options":{"key_style":{"style":{"background":260,"bold":true},"padding":1},"description_style":{"style":{"foreground":258},"attributes":{"underline":"single"},"padding":[2,1]}}}}"#;
    let mut from_scene = Session::headless(Size::new(20, 1), Theme::default()).unwrap();
    document::execute(&mut from_scene, scene).unwrap();
    let mut from_rust = Session::headless(Size::new(20, 1), Theme::default()).unwrap();
    from_rust
        .submit(Node::footer(1, FooterOptions::default()).with_footer_hint_styles(hint_styles()))
        .unwrap();
    for session in [&mut from_scene, &mut from_rust] {
        bind(session, 'r', "Run", 31);
    }
    let left = from_scene.draw().unwrap().clone();
    let right = from_rust.draw().unwrap();
    for column in 0..20 {
        assert_eq!(
            left.cell(column, 0),
            right.cell(column, 0),
            "column {column}"
        );
        assert_eq!(
            left.text_attributes(column, 0),
            right.text_attributes(column, 0),
            "column {column}"
        );
    }
}

#[test]
fn malformed_inline_chrome_styles_are_rejected() {
    let mut session = Session::headless(Size::new(20, 2), Theme::default()).unwrap();
    session.submit(Node::label(9, "Keep")).unwrap();
    for malformed in [
        r#"{"op":"submit","root":{"kind":"header","key":1,"title_style":{"style":{"foreground":3}}}}"#,
        r#"{"op":"submit","root":{"kind":"header","key":1,"subtitle_style":{"padding":1}}}"#,
        r#"{"op":"submit","root":{"kind":"header","key":1,"title_style":{"attributes":{"wavy":true}}}}"#,
        r#"{"op":"submit","root":{"kind":"footer","key":1,"options":{"key_style":{"padding":-1}}}}"#,
        r#"{"op":"submit","root":{"kind":"footer","key":1,"options":{"key_style":{"padding":[1,2,3]}}}}"#,
        r#"{"op":"submit","root":{"kind":"footer","key":1,"options":{"key_style":{"padding":70000}}}}"#,
        r#"{"op":"submit","root":{"kind":"footer","key":1,"options":{"description_style":{"margin":1}}}}"#,
        r#"{"op":"submit","root":{"kind":"footer","key":1,"options":{"description_style":{"style":{"background":33554432}}}}}"#,
    ] {
        assert!(
            document::execute(&mut session, malformed).is_err(),
            "{malformed}"
        );
    }
    assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol, "K");
}

#[test]
fn styled_footer_mutes_listed_unavailable_hints_without_targets() {
    let mut session = Session::headless(Size::new(20, 1), Theme::default()).unwrap();
    session
        .submit(Node::footer(1, FooterOptions::default()).with_footer_hint_styles(hint_styles()))
        .unwrap();
    bind(&mut session, 'r', "Run", 31);
    bind(&mut session, 's', "Stop", 32);
    session
        .set_binding_availability(
            BindingScope::Global,
            &Shortcut {
                key: KeySymbol::Character('r'),
                modifiers: Modifiers::default(),
            },
            BindingAvailability::Listed,
        )
        .unwrap();
    assert_eq!(row_text(&mut session, 0), " r   Run    s   Stop");
    let frame = session.draw().unwrap();
    for column in [0, 1, 3, 5] {
        assert_eq!(frame.text_target(column, 0), None, "column {column}");
        assert_eq!(
            frame.cell(column, 0).unwrap().style.foreground,
            Color::Indexed(8),
            "column {column}"
        );
    }
    // The configured background and the available hint are unchanged.
    assert_eq!(
        frame.cell(1, 0).unwrap().style.background,
        Color::Indexed(4)
    );
    assert_eq!(
        frame.text_target(11, 0).map(|(_, target)| target.clone()),
        Some(TextTarget::Action(32))
    );
    assert_eq!(
        frame.cell(15, 0).unwrap().style.foreground,
        Color::Indexed(2)
    );
}
