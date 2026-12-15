//! Big-digit text: large block-character glyphs with a plain fallback.

use serde_json::{Value, json};
use termite::{
    BigText, BigTextFont, Color, Error, Node, Session, Size, TextAlign, Theme, ViewError, document,
};

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn screen(session: &mut Session) -> Vec<String> {
    let frame = session.draw().unwrap();
    let size = frame.size();
    (0..size.rows)
        .map(|row| {
            (0..size.columns)
                .filter_map(|column| {
                    let cell = frame.cell(column, row).unwrap();
                    (cell.width() > 0).then_some(cell.symbol())
                })
                .collect()
        })
        .collect()
}

fn execute(session: &mut Session, request: Value) -> Result<Value, String> {
    document::execute(session, &request.to_string()).map_err(|error| error.to_string())
}

fn submit(session: &mut Session, node: Value) -> Result<Value, String> {
    execute(session, json!({"op": "submit", "root": node}))
}

#[test]
fn block_font_draws_a_clock_in_five_rows() {
    let mut scene = session(20, 6);
    submit(
        &mut scene,
        json!({"kind": "big_text", "key": 1, "text": "12:05"}),
    )
    .unwrap();
    let mut rust = session(20, 6);
    rust.submit(Node::big_text(1, BigText::new("12:05")))
        .unwrap();
    let expected = [
        " █  ███   ███ ███   ",
        "██    █ █ █ █ █     ",
        " █  ███   █ █ ███   ",
        " █  █   █ █ █   █   ",
        "███ ███   ███ ███   ",
        "                    ",
    ];
    assert_eq!(screen(&mut scene), expected);
    assert_eq!(screen(&mut rust), expected);
    let state = execute(&mut scene, json!({"op": "widget_state", "key": 1})).unwrap();
    assert_eq!(
        state,
        json!({"kind": "big_text", "text": "12:05", "font": "block", "columns": 17,
               "rows": 5, "fallback": false})
    );
}

#[test]
fn half_font_symbols_and_letters() {
    let mut session = session(30, 4);
    session
        .submit(Node::big_text(
            1,
            BigText::new("-4.5%").with_font(BigTextFont::Half),
        ))
        .unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "        ▄█    █▀▀▀▀ ██  ▄     ",
            "▄▄▄▄▄ ▄▀ █    ▀▀▀▀▄   ▄▀      ",
            "      ▀▀▀█▀   ▄   █ ▄▀ ▄▄     ",
            "         ▀  ▀  ▀▀▀     ▀▀     ",
        ]
    );
    // Lower case uses the upper-case forms.
    session
        .submit(Node::big_text(
            1,
            BigText::new("ok").with_font(BigTextFont::Half),
        ))
        .unwrap();
    assert_eq!(
        screen(&mut session),
        [
            "▄▀▀▀▄ █  ▄▀                   ",
            "█   █ █▄▀                     ",
            "█   █ █ ▀▄                    ",
            " ▀▀▀  ▀   ▀                   ",
        ]
    );
}

#[test]
fn alignment_places_the_rows_as_one_block() {
    for (align, name, first) in [
        (TextAlign::Center, "center", "   █ █ ███    "),
        (TextAlign::End, "end", "       █ █ ███"),
    ] {
        let mut scene = session(14, 5);
        submit(
            &mut scene,
            json!({"kind": "big_text", "key": 1, "text": "HI", "align": name}),
        )
        .unwrap();
        let mut rust = session(14, 5);
        rust.submit(Node::big_text(1, BigText::new("HI").with_align(align)))
            .unwrap();
        let painted = screen(&mut scene);
        assert_eq!(painted[0], first, "{name}");
        assert_eq!(painted, screen(&mut rust), "{name}");
    }
}

#[test]
fn too_small_areas_fall_back_to_plain_text() {
    // Narrower than the large form.
    let mut narrow = session(8, 6);
    submit(
        &mut narrow,
        json!({"kind": "big_text", "key": 1, "text": "12:05", "align": "end"}),
    )
    .unwrap();
    assert_eq!(screen(&mut narrow)[0], "   12:05");
    assert!(
        screen(&mut narrow)[1..]
            .iter()
            .all(|row| row.trim().is_empty())
    );
    let state = execute(&mut narrow, json!({"op": "widget_state", "key": 1})).unwrap();
    assert_eq!(state["fallback"], json!(true));
    // Shorter than the font: a stylesheet height of two rows.
    let mut short = session(20, 6);
    execute(
        &mut short,
        json!({"op": "stylesheet", "css": "#t { height: 2; }"}),
    )
    .unwrap();
    submit(
        &mut short,
        json!({"kind": "column", "key": 2, "children": [
            {"kind": "big_text", "key": 1, "id": "t", "text": "42"},
        ]}),
    )
    .unwrap();
    assert_eq!(screen(&mut short)[0], "42                  ");
    // The tiniest area still shows the first plain character.
    let mut tiny = session(1, 1);
    tiny.submit(Node::big_text(1, BigText::new("9"))).unwrap();
    assert_eq!(screen(&mut tiny), ["9"]);
    // Empty text paints nothing.
    tiny.submit(Node::big_text(1, BigText::new(""))).unwrap();
    assert_eq!(screen(&mut tiny), [" "]);
}

#[test]
fn unsupported_graphemes_sit_on_the_bottom_row() {
    let mut session = session(10, 5);
    session
        .submit(Node::big_text(1, BigText::new("1界")))
        .unwrap();
    assert_eq!(
        screen(&mut session),
        [
            " █        ",
            "██        ",
            " █        ",
            " █        ",
            "███ 界    ",
        ]
    );
}

#[test]
fn glyph_part_colors_only_ink_cells() {
    let mut session = session(4, 5);
    execute(
        &mut session,
        json!({"op": "stylesheet", "css": "big_text { glyph-color: #ff0000; glyph-style: bold; }"}),
    )
    .unwrap();
    submit(
        &mut session,
        json!({"kind": "big_text", "key": 1, "text": "7"}),
    )
    .unwrap();
    let frame = session.draw().unwrap();
    let ink = frame.cell(0, 0).unwrap();
    assert_eq!(ink.symbol(), "█");
    assert_eq!(ink.style().foreground, Color::Rgb(255, 0, 0));
    assert!(ink.style().bold);
    let blank = frame.cell(0, 1).unwrap();
    assert_eq!(blank.symbol(), " ");
    assert_ne!(blank.style().foreground, Color::Rgb(255, 0, 0));
}

#[test]
fn shapes_survive_no_color() {
    let mut colored = session(8, 5);
    let mut plain = session(8, 5);
    for session in [&mut colored, &mut plain] {
        execute(
            session,
            json!({"op": "stylesheet", "css": "big_text { glyph-color: #00ff00; }"}),
        )
        .unwrap();
        submit(session, json!({"kind": "big_text", "key": 1, "text": "3"})).unwrap();
    }
    execute(&mut plain, json!({"op": "color_policy", "no_color": true})).unwrap();
    assert_eq!(screen(&mut plain), screen(&mut colored));
    let frame = plain.draw().unwrap();
    assert_eq!(frame.cell(0, 0).unwrap().symbol(), "█");
    assert_eq!(frame.cell(0, 0).unwrap().style().foreground, Color::Default);
}

#[test]
fn set_big_text_keeps_identity_and_relayouts_only_on_width_changes() {
    let mut session = session(20, 7);
    session
        .submit(Node::column(
            1,
            vec![
                Node::big_text(2, BigText::new("10")),
                Node::label(3, "below"),
            ],
        ))
        .unwrap();
    let before = session.draw().unwrap();
    assert!(!session.set_big_text(2, "10").unwrap());
    assert!(session.set_big_text(2, "11").unwrap());
    let same_width = session.draw().unwrap();
    assert_eq!(before.geometry(), same_width.geometry());
    assert_eq!(same_width.cell(4, 1).unwrap().symbol(), "█");
    let reply = execute(
        &mut session,
        json!({"op": "set_big_text", "key": 2, "text": "1:1"}),
    );
    assert_eq!(reply.unwrap(), json!({"changed": true}));
    assert_eq!(session.big_text(2).unwrap().columns(), 9);
    // Control characters are rejected without a change.
    assert!(matches!(
        session.set_big_text(2, "1\n2"),
        Err(Error::InvalidView(ViewError::InvalidWidget(2)))
    ));
    assert_eq!(session.big_text(2).unwrap().text, "1:1");
    assert!(matches!(
        session.set_big_text(3, "x"),
        Err(Error::InvalidView(ViewError::UnsupportedProperty(3)))
    ));
    assert!(matches!(
        session.set_big_text(9, "x"),
        Err(Error::InvalidView(ViewError::UnknownComponent(9)))
    ));
}

#[test]
fn invalid_big_text_nodes_are_rejected() {
    let mut session = session(10, 5);
    for node in [
        json!({"kind": "big_text", "key": 1, "text": "a\tb"}),
        json!({"kind": "big_text", "key": 1, "text": "1", "font": "huge"}),
        json!({"kind": "big_text", "key": 1}),
    ] {
        assert!(
            submit(&mut session, node.clone()).is_err(),
            "{node} was accepted"
        );
    }
}
