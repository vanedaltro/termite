//! The browser protocol answered in-process (`BrowserPage`, feature `web`), as
//! WebAssembly hosts use it.
#![cfg(feature = "web")]

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Error, Event, Node, Session, Size, Theme, WallTime,
    browser::{BrowserExit, BrowserPage, PageResponse},
};

const NOW: Duration = Duration::from_secs(10);

fn page() -> Result<BrowserPage, Error> {
    let mut session = Session::headless(Size::new(20, 4), Theme::default())?;
    session.submit(Node::column(
        1,
        vec![Node::label(2, "Count: 0"), Node::button(3, "Add", 7)],
    ))?;
    session.focus(3)?;
    Ok(BrowserPage::new(session).expect("a headless session paints into memory"))
}

fn packet(message: Value) -> Vec<u8> {
    json!({"version": 1, "message": message})
        .to_string()
        .into_bytes()
}

fn connect(columns: u16, rows: u16) -> Vec<u8> {
    packet(
        json!({"kind": "connect", "input": {"mouse": true, "paste": true, "focus": true, "key_phases": false}, "columns": columns, "rows": rows}),
    )
}

fn key(character: char) -> Vec<u8> {
    packet(
        json!({"kind": "input", "input": {"kind": "key", "key": {"character": character.to_string()}, "phase": "press", "modifiers": {"shift": false, "control": false, "alt": false, "super_key": false}}}),
    )
}

fn enter() -> Vec<u8> {
    packet(
        json!({"kind": "input", "input": {"kind": "key", "key": "enter", "phase": "press", "modifiers": {"shift": false, "control": false, "alt": false, "super_key": false}}}),
    )
}

fn ignore(_: &mut Session, _: &termite::RoutedInput) -> Result<(), Error> {
    Ok(())
}

fn frame(response: PageResponse) -> Value {
    match response {
        PageResponse::Frame(body) => serde_json::from_str(&body).expect("frame JSON"),
        other => panic!("expected a frame, got {other:?}"),
    }
}

fn text(payload: &Value) -> String {
    let frame = &payload["frame"];
    let columns = frame["columns"].as_u64().expect("columns") as usize;
    frame["cells"]
        .as_array()
        .expect("cells")
        .chunks(columns)
        .map(|row| {
            row.iter()
                .map(|cell| cell["symbol"].as_str().unwrap_or(""))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn connect_paints_the_session_at_the_client_size() -> Result<(), Error> {
    let mut page = page()?;
    assert!(!page.connected());
    let payload = frame(page.handle(&connect(16, 3), NOW, ignore)?);
    assert!(page.connected());
    assert_eq!(payload["version"], 1);
    assert_eq!(payload["sequence"], 1);
    assert_eq!(payload["frame"]["columns"], 16);
    assert_eq!(payload["frame"]["rows"], 3);
    assert_eq!(
        payload["input"],
        json!({"mouse": true, "paste": true, "focus": true, "key_phases": false})
    );
    assert!(text(&payload).contains("Count: 0"), "{}", text(&payload));
    // An unchanged screen sends no frame, and the sequence keeps counting.
    let refreshed = frame(page.handle(&packet(json!({"kind": "refresh"})), NOW, ignore)?);
    assert_eq!(refreshed["sequence"], 2);
    assert_eq!(refreshed["frame"], Value::Null);
    page.close()
}

#[test]
fn dispatch_applies_routed_actions_before_the_frame() -> Result<(), Error> {
    let mut page = page()?;
    page.handle(&connect(16, 3), NOW, ignore)?;
    let mut count = 0;
    let payload = frame(page.handle(&enter(), NOW, |session, routed| {
        if routed.outcome == Event::Action(7) {
            count += 1;
            session.submit(Node::column(
                1,
                vec![
                    Node::label(2, format!("Count: {count}")),
                    Node::button(3, "Add", 7),
                ],
            ))?;
        }
        Ok(())
    })?);
    assert_eq!(count, 1);
    assert_eq!(
        payload["routed"]["outcome"],
        json!({"kind": "action", "action": 7})
    );
    assert_eq!(payload["routed"]["target"], 3);
    assert!(text(&payload).contains("Count: 1"), "{}", text(&payload));
    page.close()
}

#[test]
fn refused_packets_get_the_hosts_status_and_keep_the_session() -> Result<(), Error> {
    let mut page = page()?;
    let rejected = |status, message: &'static str| PageResponse::Rejected {
        status,
        message: message.into(),
    };
    let state = "invalid session state or viewport";
    // Input before connecting, malformed packets and impossible sizes.
    assert_eq!(page.handle(&key('a'), NOW, ignore)?, rejected(409, state));
    assert_eq!(
        page.handle(b"{not json", NOW, ignore)?,
        rejected(400, "invalid browser message")
    );
    assert_eq!(
        page.handle(&connect(0, 3), NOW, ignore)?,
        rejected(409, state)
    );
    assert_eq!(
        page.handle(&connect(241, 3), NOW, ignore)?,
        rejected(409, state)
    );
    let oversized = vec![b' '; 131_073];
    assert_eq!(
        page.handle(&oversized, NOW, ignore)?,
        rejected(413, "request length is missing or exceeds the limit")
    );
    let future = json!({"version": 2, "message": {"kind": "refresh"}}).to_string();
    assert_eq!(
        page.handle(future.as_bytes(), NOW, ignore)?,
        rejected(400, "unsupported browser protocol version")
    );
    // Version 1 rejects keys it does not define, on every message kind.
    for message in [
        json!({"kind": "refresh", "extra": true}),
        json!({"kind": "disconnect", "extra": true}),
        json!({"kind": "connect", "input": {"mouse": true, "paste": true, "focus": true, "key_phases": false}, "columns": 16, "rows": 3, "extra": true}),
    ] {
        let packet = json!({"version": 1, "message": message}).to_string();
        assert_eq!(
            page.handle(packet.as_bytes(), NOW, ignore)?,
            rejected(400, "invalid browser message"),
            "{packet}"
        );
    }
    // None of those connected; a valid connect still does, once.
    frame(page.handle(&connect(16, 3), NOW, ignore)?);
    assert_eq!(
        page.handle(&connect(16, 3), NOW, ignore)?,
        rejected(409, state)
    );
    page.close()
}

#[test]
fn disconnect_and_protocol_errors_close_the_page() -> Result<(), Error> {
    let mut page = page()?;
    page.handle(&connect(16, 3), NOW, ignore)?;
    let goodbye = packet(json!({"kind": "disconnect"}));
    let closed = PageResponse::Closed(BrowserExit::ClientDisconnected);
    assert_eq!(page.handle(&goodbye, NOW, ignore)?, closed);
    assert!(!page.connected());
    assert_eq!(page.handle(&key('a'), NOW, ignore)?, closed);
    page.close()?;

    let mut page = self::page()?;
    page.handle(&connect(16, 3), NOW, ignore)?;
    let future = json!({"version": 2, "message": {"kind": "refresh"}}).to_string();
    let failed = PageResponse::Closed(BrowserExit::ProtocolError);
    assert_eq!(page.handle(future.as_bytes(), NOW, ignore)?, failed);
    assert_eq!(page.handle(&connect(16, 3), NOW, ignore)?, failed);
    page.close()
}

#[test]
fn the_session_clock_follows_the_time_between_accepted_packets() -> Result<(), Error> {
    let mut page = page()?;
    let start = WallTime::new(1_700_000_000, 3600).expect("wall time");
    page.session_mut().set_wall_time(start)?;
    let seconds = |page: &BrowserPage| {
        page.session()
            .wall_time()
            .expect("open session")
            .unix_seconds()
    };
    // Connecting starts the clock; nothing elapses before the client is there.
    page.handle(&connect(16, 3), Duration::from_secs(100), ignore)?;
    assert_eq!(seconds(&page), 1_700_000_000);
    let refresh = packet(json!({"kind": "refresh"}));
    page.handle(&refresh, Duration::from_millis(102_500), ignore)?;
    assert_eq!(seconds(&page), 1_700_000_002);
    // Refused packets do not move the clock, and time never runs backwards.
    page.handle(b"{", Duration::from_secs(200), ignore)?;
    page.handle(&refresh, Duration::from_secs(50), ignore)?;
    assert_eq!(seconds(&page), 1_700_000_002);
    page.handle(&refresh, Duration::from_millis(53_000), ignore)?;
    assert_eq!(seconds(&page), 1_700_000_005);
    page.close()
}

#[test]
fn text_and_composition_packets_reach_the_focused_field() -> Result<(), Error> {
    let mut session = Session::headless(Size::new(12, 2), Theme::default())?;
    session.submit(Node::widget(
        1,
        termite::Widget::editor(termite::Editor::new(termite::EditMode::Field, "a"), 1),
    ))?;
    session.focus(1)?;
    let mut page = BrowserPage::new(session).expect("a headless session paints into memory");
    frame(page.handle(&connect(12, 2), NOW, ignore)?);
    let input = |input: Value| packet(json!({"kind": "input", "input": input}));
    let value = |page: &BrowserPage| {
        page.session()
            .widget_value(1)
            .expect("mounted field")
            .value()
            .to_owned()
    };
    let payload = frame(page.handle(
        &input(json!({"kind": "compose", "phase": "update", "text": "に", "caret": 3})),
        NOW,
        ignore,
    )?);
    assert!(text(&payload).starts_with("aに"), "{}", text(&payload));
    assert_eq!(value(&page), "a");
    let mut routed = Vec::new();
    frame(page.handle(
        &input(json!({"kind": "compose", "phase": "commit", "text": "二"})),
        NOW,
        |_, input: &termite::RoutedInput| {
            routed.push(input.input.clone());
            Ok(())
        },
    )?);
    assert_eq!(value(&page), "a二");
    assert!(matches!(
        routed.as_slice(),
        [termite::InteractionInput::Compose { .. }]
    ));
    let payload = frame(page.handle(&input(json!({"kind": "text", "text": "🇧🇷"})), NOW, ignore)?);
    assert_eq!(value(&page), "a二🇧🇷");
    // The frame reports the caret cell after "a二🇧🇷" (1 + 2 + 2 columns).
    assert_eq!(
        payload["frame"]["caret"],
        json!({"column": 5, "row": 0, "width": 1})
    );
    page.close()
}

#[test]
fn frames_report_the_focused_caret_and_the_preedit_caret() -> Result<(), Error> {
    let mut session = Session::headless(Size::new(12, 3), Theme::default())?;
    session.submit(Node::column(
        1,
        vec![
            Node::button(2, "Go", 7),
            Node::widget(
                3,
                termite::Widget::editor(termite::Editor::new(termite::EditMode::Field, "ab"), 1),
            ),
        ],
    ))?;
    session.focus(2)?;
    let mut page = BrowserPage::new(session).expect("a headless session paints into memory");
    // A focused button has no caret, so the frame leaves the field out.
    let payload = frame(page.handle(&connect(12, 3), NOW, ignore)?);
    assert!(payload["frame"].get("caret").is_none(), "{payload}");
    page.session_mut().focus(3)?;
    let refresh = packet(json!({"kind": "refresh"}));
    let payload = frame(page.handle(&refresh, NOW, ignore)?);
    assert_eq!(
        payload["frame"]["caret"],
        json!({"column": 2, "row": 1, "width": 1})
    );
    let input = |input: Value| packet(json!({"kind": "input", "input": input}));
    // Inside a preedit the caret sits on the preedit caret's cluster.
    let payload = frame(page.handle(
        &input(json!({"kind": "compose", "phase": "update", "text": "漢字", "caret": 3})),
        NOW,
        ignore,
    )?);
    assert_eq!(
        payload["frame"]["caret"],
        json!({"column": 4, "row": 1, "width": 2})
    );
    // An unchanged frame is not sent again; the page keeps the last caret.
    let payload = frame(page.handle(&refresh, NOW, ignore)?);
    assert_eq!(payload["frame"], Value::Null);
    page.close()
}
