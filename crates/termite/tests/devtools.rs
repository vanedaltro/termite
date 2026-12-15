//! The opt-in live inspector: event capture, tree and computed style data,
//! terminal overlay and inspect mode, frame timings and the local server.

use std::{sync::Mutex, time::Duration};

use termite::{
    Color, DiagnosticLevel, Error, Event, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node,
    PointerButton, PointerKind, Session, Size, Theme, devtools,
    devtools::{DevtoolsEventKind, DevtoolsOptions, FramePass},
};

/// Tests that count server threads must not overlap.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

const CAPTURE: DevtoolsOptions = DevtoolsOptions::new()
    .with_server(false)
    .with_event_limit(devtools::DEFAULT_EVENT_LIMIT);

fn scene() -> Node {
    Node::column(
        1,
        vec![
            Node::label(2, "Title").with_id("title").with_class("hero"),
            Node::button(3, "Save", 7)
                .with_id("save")
                .with_class("primary"),
            Node::button(4, "Quit", 8),
        ],
    )
}

fn session() -> Session {
    let mut session = Session::headless(Size::new(20, 6), Theme::default()).unwrap();
    session.submit(scene()).unwrap();
    session
}

fn key(symbol: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key: symbol,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn pointer(column: u16, row: u16, pointer: PointerKind) -> InteractionInput {
    InteractionInput::Pointer {
        column,
        row,
        pointer,
        modifiers: Modifiers::default(),
    }
}

fn route(session: &mut Session, input: InteractionInput) -> termite::RoutedInput {
    assert!(session.inject_interaction(input).unwrap());
    session.poll_interaction(Duration::ZERO).unwrap().unwrap()
}

fn row_text(frame: &termite::RenderedFrame, row: u16) -> String {
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.to_string())
        .collect()
}

#[test]
fn a_session_without_the_inspector_captures_nothing_and_runs_no_server() {
    let _serial = serial();
    let mut plain = session();
    let mut observed = session();
    let status = observed.devtools_status();
    assert!(!status.active);
    assert!(!status.server && status.url.is_none());
    assert_eq!(status.servers, 0);
    assert_eq!(devtools::running_servers(), 0);

    // Input, focus changes, actions and frames before the inspector starts.
    for session in [&mut plain, &mut observed] {
        route(session, key(KeySymbol::Tab));
        route(session, key(KeySymbol::Enter));
        route(session, key(KeySymbol::Function(devtools::INSPECT_KEY)));
        session.draw().unwrap();
    }
    // Without the inspector, F12 reaches the application like any other key.
    assert_eq!(observed.devtools_status(), status);
    assert!(matches!(
        observed.devtools_events(0, &[]),
        Err(Error::UnsupportedOperation(_))
    ));
    assert!(matches!(
        observed.frame_timings(),
        Err(Error::UnsupportedOperation(_))
    ));
    assert!(matches!(
        observed.devtools_select(Some(3)),
        Err(Error::UnsupportedOperation(_))
    ));
    assert!(matches!(
        observed.set_inspect_mode(true),
        Err(Error::UnsupportedOperation(_))
    ));
    assert!(!observed.service_devtools().unwrap());

    // Starting the inspector shows that nothing was recorded before it.
    let started = observed.start_devtools(CAPTURE).unwrap();
    assert!(started.active && !started.server);
    assert_eq!(started.events, 0);
    assert!(observed.devtools_events(0, &[]).unwrap().is_empty());
    assert!(observed.frame_timings().unwrap().is_empty());
    assert_eq!(devtools::running_servers(), 0);

    // An inspector without a selection or inspect mode paints nothing.
    assert_eq!(observed.draw().unwrap(), plain.draw().unwrap());
    assert!(observed.stop_devtools().unwrap());
    assert!(!observed.stop_devtools().unwrap());
    assert!(!observed.devtools_status().active);
}

#[test]
fn the_tree_lists_components_with_selector_identity_and_bounds() {
    let mut session = session();
    let nodes = session.devtools_tree().unwrap();
    let keys: Vec<_> = nodes.iter().map(|node| node.key).collect();
    assert_eq!(keys, [1, 2, 3, 4]);
    let save = &nodes[2];
    assert_eq!(save.kind, "button");
    assert_eq!(save.id.as_deref(), Some("save"));
    assert_eq!(save.classes, ["primary"]);
    assert_eq!(save.parent, Some(1));
    assert_eq!(save.depth, 1);
    let title = &nodes[1];
    assert_eq!(title.kind, "label");
    assert_eq!(title.bounds, Some([0, 0, 20, 1]));
    assert_eq!(nodes[0].depth, 0);
    assert_eq!(nodes[0].parent, None);
    assert_eq!(nodes[0].bounds, Some([0, 0, 20, 6]));
    assert!(
        save.bounds
            .is_some_and(|[_, y, width, _]| y >= 1 && width > 0)
    );
}

#[test]
fn computed_style_reports_matched_rules_specificity_and_winning_values() {
    let mut session = session();
    session
        .set_stylesheet(
            "button { color: red; text-style: bold; }\n\
             .primary { color: yellow; }\n\
             #save { color: lime; }\n\
             label { color: blue; }",
        )
        .unwrap();
    let style = session.computed_style(3).unwrap();
    assert_eq!((style.kind, style.id.as_deref()), ("button", Some("save")));
    assert!(!style.inline);
    let selectors: Vec<_> = style
        .rules
        .iter()
        .map(|rule| rule.selector.as_str())
        .collect();
    assert_eq!(selectors, ["button", ".primary", "#save"]);
    let specificity: Vec<_> = style.rules.iter().map(|rule| rule.specificity).collect();
    assert_eq!(specificity, [[0, 0, 1], [0, 1, 0], [1, 0, 0]]);
    let applied: Vec<Vec<_>> = style
        .rules
        .iter()
        .map(|rule| {
            rule.declarations
                .iter()
                .map(|declaration| (declaration.property.as_str(), declaration.applied))
                .collect()
        })
        .collect();
    assert_eq!(
        applied,
        [
            vec![("color", false), ("text-style", true)],
            vec![("color", false)],
            vec![("color", true)],
        ]
    );
    let values: Vec<_> = style
        .values
        .iter()
        .map(|value| {
            (
                value.property.as_str(),
                value.value.as_str(),
                value.selector.as_str(),
            )
        })
        .collect();
    assert_eq!(
        values,
        [("color", "lime", "#save"), ("text-style", "bold", "button")]
    );
    let cell = style.cell.expect("the button is displayed");
    assert_eq!(cell.foreground_css, "#00ff00");
    assert_eq!(cell.foreground, 0x0100_ff00);
    assert!(cell.bold);

    // `!important` outranks a more specific selector.
    session
        .set_stylesheet(".primary { color: yellow !important; } #save { color: lime; }")
        .unwrap();
    let style = session.computed_style(3).unwrap();
    assert_eq!(style.values[0].value, "yellow");
    assert!(style.values[0].important);
    assert_eq!(style.values[0].selector, ".primary");
    assert!(!style.rules[1].declarations[0].applied);

    // Unknown components are rejected; unmatched components report no rules.
    assert!(matches!(
        session.computed_style(99),
        Err(Error::InvalidFocus(99))
    ));
    let quit = session.computed_style(4).unwrap();
    assert!(quit.rules.is_empty() && quit.values.is_empty());
}

#[test]
fn the_event_log_is_a_bounded_ring_buffer_with_kind_filters() {
    let mut session = session();
    session
        .start_devtools(
            DevtoolsOptions::new()
                .with_server(false)
                .with_event_limit(4),
        )
        .unwrap();
    route(&mut session, key(KeySymbol::Tab));
    let all = session.devtools_events(0, &[]).unwrap();
    let kinds: Vec<_> = all.iter().map(|event| event.kind).collect();
    assert_eq!(kinds, [DevtoolsEventKind::Input, DevtoolsEventKind::Focus]);
    // Submitting focused the first button; Tab moves to the second.
    assert_eq!(all[1].detail["from"], 3);
    assert_eq!(all[1].detail["to"], 4);
    assert_eq!(all[0].detail["input"]["key"], "tab");
    assert_eq!(all[0].sequence + 1, all[1].sequence);

    // Enter on the focused button runs its action.
    route(&mut session, key(KeySymbol::Enter));
    let actions = session
        .devtools_events(0, &[DevtoolsEventKind::Action])
        .unwrap();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].detail["action"], 8);
    assert_eq!(actions[0].key, Some(4));

    // The oldest events leave a full log first.
    route(&mut session, key(KeySymbol::Tab));
    let retained = session.devtools_events(0, &[]).unwrap();
    assert_eq!(retained.len(), 4);
    let status = session.devtools_status();
    assert_eq!((status.events, status.dropped), (4, 2));
    let sequences: Vec<_> = retained.iter().map(|event| event.sequence).collect();
    assert_eq!(sequences, [3, 4, 5, 6]);
    let since = session.devtools_events(5, &[]).unwrap();
    assert_eq!(since.len(), 1);
    assert_eq!(since[0].kind, DevtoolsEventKind::Focus);
    assert_eq!(since[0].detail["to"], 3);

    // Limits outside 1..=MAX are rejected.
    for event_limit in [0, devtools::MAX_EVENT_LIMIT + 1] {
        assert!(matches!(
            session.start_devtools(
                DevtoolsOptions::new()
                    .with_server(false)
                    .with_event_limit(event_limit)
            ),
            Err(Error::UnsupportedOperation(_))
        ));
    }
}

#[test]
fn widget_outcomes_and_programmatic_focus_are_logged() {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::widget(
                    2,
                    termite::Widget::editor(termite::Editor::new(termite::EditMode::Field, ""), 1),
                ),
                Node::widget(
                    3,
                    termite::Widget::editor(termite::Editor::new(termite::EditMode::Field, ""), 1),
                ),
            ],
        ))
        .unwrap();
    session.start_devtools(CAPTURE).unwrap();
    assert_eq!(session.focused_key(), Some(2));
    // The application moves focus itself; the next draw records it.
    session.focus(3).unwrap();
    session.draw().unwrap();
    route(&mut session, key(KeySymbol::Character('x')));
    let focus = session
        .devtools_events(0, &[DevtoolsEventKind::Focus])
        .unwrap();
    assert_eq!(focus.len(), 1);
    assert_eq!(
        (
            focus[0].detail["from"].as_u64(),
            focus[0].detail["to"].as_u64()
        ),
        (Some(2), Some(3))
    );
    let widget = session
        .devtools_events(0, &[DevtoolsEventKind::Widget])
        .unwrap();
    assert!(!widget.is_empty(), "the edit reports a widget outcome");
    assert_eq!(widget[0].key, Some(3));
    assert_eq!(widget[0].detail["key"], 3);
}

#[test]
fn selecting_a_component_outlines_it_in_the_presented_frame() {
    let mut session = session();
    let plain = session.draw().unwrap();
    session.start_devtools(CAPTURE).unwrap();
    session.devtools_select(Some(2)).unwrap();
    let outlined = session.draw().unwrap();
    for column in 0..20 {
        let cell = outlined.cell(column, 0).unwrap();
        assert_eq!(cell.style.background, Color::Indexed(5), "column {column}");
        assert_eq!(cell.symbol, plain.cell(column, 0).unwrap().symbol);
    }
    assert_eq!(row_text(&outlined, 0), row_text(&plain, 0));
    for row in 1..6 {
        assert_eq!(
            outlined.cell(0, row).unwrap(),
            plain.cell(0, row).unwrap(),
            "row {row} is outside the outline"
        );
    }
    let events = session
        .devtools_events(0, &[DevtoolsEventKind::Inspect])
        .unwrap();
    assert_eq!(events[0].detail["selected"], 2);
    assert!(matches!(
        session.devtools_select(Some(99)),
        Err(Error::InvalidFocus(99))
    ));
    session.devtools_select(None).unwrap();
    assert_eq!(session.draw().unwrap(), plain);
    session.devtools_select(Some(2)).unwrap();
    session.stop_devtools().unwrap();
    assert_eq!(session.draw().unwrap(), plain);
}

#[test]
fn f12_toggles_inspect_mode_which_labels_and_selects_the_hovered_component() {
    let mut session = session();
    session.start_devtools(CAPTURE).unwrap();
    let plain = session.draw().unwrap();
    let routed = route(
        &mut session,
        key(KeySymbol::Function(devtools::INSPECT_KEY)),
    );
    assert_eq!(routed.outcome, Event::Updated);
    assert!(session.devtools_status().inspect_mode);
    // Without a pointer position the banner explains the mode.
    let banner = session.draw().unwrap();
    assert!(
        row_text(&banner, 0).contains("Inspect"),
        "{}",
        row_text(&banner, 0)
    );

    let bounds = session
        .devtools_tree()
        .unwrap()
        .into_iter()
        .find(|node| node.key == 3)
        .and_then(|node| node.bounds)
        .unwrap();
    let (column, row) = (bounds[0] as u16 + 1, bounds[1] as u16);
    let moved = route(&mut session, pointer(column, row, PointerKind::Move));
    assert_eq!(moved.target, Some(3));
    let hovered = session.draw().unwrap();
    let label = row_text(&hovered, row + 1);
    assert!(label.contains("button#save.prim"), "{label:?}");
    assert_eq!(
        hovered
            .cell(bounds[0] as u16, row)
            .unwrap()
            .style
            .background,
        Color::Indexed(13)
    );

    // A click selects instead of pressing the button.
    let down = route(
        &mut session,
        pointer(column, row, PointerKind::Down(PointerButton::Left)),
    );
    let up = route(
        &mut session,
        pointer(column, row, PointerKind::Up(PointerButton::Left)),
    );
    assert_eq!((down.outcome, up.outcome), (Event::Updated, Event::Updated));
    assert_eq!(session.devtools_status().selected, Some(3));
    assert!(
        session
            .devtools_events(0, &[DevtoolsEventKind::Action])
            .unwrap()
            .is_empty()
    );

    // Escape leaves inspect mode; the selection outline stays.
    route(&mut session, key(KeySymbol::Escape));
    assert!(!session.devtools_status().inspect_mode);
    session.devtools_select(None).unwrap();
    assert_eq!(session.draw().unwrap(), plain);

    // Outside inspect mode, the same click presses the button.
    let down = route(
        &mut session,
        pointer(column, row, PointerKind::Down(PointerButton::Left)),
    );
    assert_eq!(down.outcome, Event::Targeted(3));
    let up = route(
        &mut session,
        pointer(column, row, PointerKind::Up(PointerButton::Left)),
    );
    assert_eq!(up.outcome, Event::Action(7));
}

#[test]
fn stylesheet_edits_apply_through_the_reload_path_and_keep_the_last_valid_style() {
    let mut session = session();
    session.set_stylesheet("#save { color: red; }").unwrap();
    session.start_devtools(CAPTURE).unwrap();
    assert_eq!(
        session.stylesheet_source().unwrap(),
        "#save { color: red; }"
    );
    let bounds = session.computed_style(3).unwrap().cell.unwrap();
    assert_eq!(bounds.foreground_css, "#ff0000");

    let applied = session
        .apply_devtools_stylesheet("#save { color: lime; }")
        .unwrap();
    assert_eq!(applied.level, DiagnosticLevel::Info);
    let frame = session.draw().unwrap();
    assert_eq!(
        frame
            .cell(bounds.column, bounds.row)
            .unwrap()
            .style
            .foreground,
        Color::Rgb(0, 255, 0)
    );
    assert_eq!(
        session.stylesheet_source().unwrap(),
        "#save { color: lime; }"
    );

    let rejected = session
        .apply_devtools_stylesheet("#save { color: lime; }\n#save { color: nope; }")
        .unwrap();
    assert_eq!(rejected.level, DiagnosticLevel::Error);
    assert_eq!(rejected.line, Some(2));
    let frame = session.draw().unwrap();
    assert_eq!(
        frame
            .cell(bounds.column, bounds.row)
            .unwrap()
            .style
            .foreground,
        Color::Rgb(0, 255, 0)
    );
    assert_eq!(
        session.stylesheet_source().unwrap(),
        "#save { color: lime; }"
    );
    // The same diagnostics reach the authoring queue.
    assert_eq!(
        session.poll_diagnostic().unwrap().unwrap().level,
        DiagnosticLevel::Info
    );
    assert_eq!(session.poll_diagnostic().unwrap().unwrap(), rejected);
    let logged = session
        .devtools_events(0, &[DevtoolsEventKind::Stylesheet])
        .unwrap();
    assert_eq!(logged.len(), 2);
    assert_eq!(logged[0].detail["applied"], true);
    assert_eq!(logged[1].detail["applied"], false);
    assert_eq!(logged[1].detail["line"], 2);
}

#[test]
fn ignored_request_keys_are_logged_as_protocol_events() {
    let mut session = session();
    let execute = |session: &mut Session, request: &str| {
        termite::document::execute(session, request).map(|_| ())
    };
    // Without the inspector nothing is recorded, and the request still works.
    execute(&mut session, r#"{"op":"theme_names","x":1}"#).unwrap();
    session.start_devtools(CAPTURE).unwrap();
    // 0.6 still accepts these keys; 0.7 rejects them (API-05).
    execute(&mut session, r#"{"op":"theme_names","x":1,"y":2}"#).unwrap();
    execute(&mut session, r#"{"op":"draw","extra":true}"#).unwrap();
    execute(
        &mut session,
        r#"{"op":"input","input":{"kind":"tab","columns":3}}"#,
    )
    .unwrap();
    // Clean requests, and operations whose fields are already strict, log nothing.
    execute(&mut session, r#"{"op":"theme_names"}"#).unwrap();
    execute(&mut session, r#"{"op":"input","input":{"kind":"tab"}}"#).unwrap();
    execute(
        &mut session,
        r#"{"op":"input","input":{"kind":"resize","columns":20,"rows":6}}"#,
    )
    .unwrap();
    assert!(execute(&mut session, r#"{"op":"feature_capabilities","x":1}"#).is_err());
    let logged = session
        .devtools_events(0, &[DevtoolsEventKind::Protocol])
        .unwrap();
    let details: Vec<_> = logged.iter().map(|event| event.detail.clone()).collect();
    assert_eq!(
        details,
        [
            serde_json::json!({"op": "theme_names", "ignored": ["x", "y"]}),
            serde_json::json!({"op": "draw", "ignored": ["extra"]}),
            serde_json::json!({"op": "input", "ignored": ["input.columns"]}),
        ]
    );
    assert!(logged.iter().all(|event| event.key.is_none()));
}

#[test]
fn frame_timings_report_each_drawn_frame_and_its_pass() {
    let mut session = session();
    session.start_devtools(CAPTURE).unwrap();
    session.draw().unwrap();
    session.draw().unwrap();
    session.set_stylesheet("#save { color: lime; }").unwrap();
    session.draw().unwrap();
    session.set_stylesheet("#save { width: 6; }").unwrap();
    session.draw().unwrap();
    let frames = session.frame_timings().unwrap();
    let passes: Vec<_> = frames.iter().map(|frame| frame.pass).collect();
    assert_eq!(
        passes,
        [
            FramePass::Layout,
            FramePass::Cached,
            FramePass::Paint,
            FramePass::Layout
        ]
    );
    let sequences: Vec<_> = frames.iter().map(|frame| frame.sequence).collect();
    assert_eq!(sequences, [1, 2, 3, 4]);
    // A headless session writes no terminal output.
    assert!(frames.iter().all(|frame| frame.flush_us.is_none()));
    for _ in 0..devtools::FRAME_TIMING_LIMIT {
        session.draw().unwrap();
    }
    let frames = session.frame_timings().unwrap();
    assert_eq!(frames.len(), devtools::FRAME_TIMING_LIMIT);
    assert_eq!(
        frames.last().unwrap().sequence,
        4 + devtools::FRAME_TIMING_LIMIT as u64
    );
}

#[test]
fn closing_the_session_stops_the_inspector() {
    let mut session = session();
    session.start_devtools(CAPTURE).unwrap();
    session.close().unwrap();
    assert!(!session.devtools_status().active);
    assert!(matches!(
        session.start_devtools(CAPTURE),
        Err(Error::Closed)
    ));
}

#[cfg(not(feature = "devtools"))]
#[test]
fn the_server_needs_the_devtools_feature() {
    let mut session = session();
    assert!(!devtools::server_available());
    assert!(matches!(
        session.start_devtools(DevtoolsOptions::default()),
        Err(Error::UnsupportedOperation(_))
    ));
    assert!(!session.devtools_status().active);
}

#[cfg(feature = "devtools")]
mod server {
    use std::{
        io::{Read, Write},
        net::TcpStream,
        sync::mpsc,
        time::{Duration, Instant},
    };

    use super::*;

    struct Reply {
        status: u16,
        body: String,
        headers: String,
    }

    fn http(authority: &str, request: String) -> Reply {
        let mut stream = TcpStream::connect(authority).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        Reply {
            status,
            body: body.to_owned(),
            headers: head.to_owned(),
        }
    }

    fn get(authority: &str, host: &str, path: &str) -> Reply {
        http(
            authority,
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"),
        )
    }

    fn post(authority: &str, origin: &str, token: &str, body: &str) -> Reply {
        http(
            authority,
            format!(
                "POST /api HTTP/1.1\r\nHost: {authority}\r\nOrigin: {origin}\r\n\
                 X-Termite-Token: {token}\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ),
        )
    }

    /// Send a request from another thread while the session answers.
    fn answered(session: &mut Session, request: impl FnOnce() -> Reply + Send + 'static) -> Reply {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || sender.send(request()).unwrap());
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            session.service_devtools().unwrap();
            if let Ok(reply) = receiver.recv_timeout(Duration::from_millis(10)) {
                return reply;
            }
            assert!(Instant::now() < deadline, "no answer");
        }
    }

    #[test]
    fn the_browser_inspector_is_local_token_protected_and_stops_its_thread() {
        let _serial = serial();
        assert_eq!(devtools::running_servers(), 0);
        let mut session = session();
        session.set_stylesheet("#save { color: red; }").unwrap();
        let status = session.start_devtools(DevtoolsOptions::default()).unwrap();
        assert!(status.active && status.server);
        assert_eq!(status.servers, 1);
        let url = status.url.unwrap();
        let rest = url.strip_prefix("http://127.0.0.1:").expect("loopback URL");
        let (port, token) = rest.split_once("/#").unwrap();
        assert_eq!(token.len(), 48);
        assert!(token.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let authority = format!("127.0.0.1:{port}");
        let origin = format!("http://{authority}");

        // Static assets need no token but do need the exact host.
        let page = get(&authority, &authority, "/");
        assert_eq!(page.status, 200);
        assert!(page.body.contains("Termite devtools"));
        assert!(page.headers.contains("Content-Security-Policy"));
        assert_eq!(get(&authority, &authority, "/devtools.js").status, 200);
        assert_eq!(get(&authority, "evil.example", "/").status, 403);
        assert_eq!(get(&authority, &authority, "/secret").status, 404);

        // The API needs the token and the page's origin.
        let tree = r#"{"op":"devtools_tree"}"#;
        assert_eq!(post(&authority, &origin, "wrong", tree).status, 403);
        assert_eq!(
            post(&authority, "http://localhost", token, tree).status,
            403
        );
        let (a, o, t) = (authority.clone(), origin.clone(), token.to_owned());
        let reply = answered(&mut session, move || post(&a, &o, &t, tree));
        assert_eq!(reply.status, 200);
        let value: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(value["ok"]["nodes"][2]["id"], "save");

        // Inspector edits reach the session; other operations are refused.
        let (a, o, t) = (authority.clone(), origin.clone(), token.to_owned());
        let reply = answered(&mut session, move || {
            post(
                &a,
                &o,
                &t,
                r##"{"op":"devtools_apply_stylesheet","css":"#save { color: lime; }"}"##,
            )
        });
        let value: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(value["ok"]["applied"], true);
        assert_eq!(
            session.stylesheet_source().unwrap(),
            "#save { color: lime; }"
        );
        let (a, o, t) = (authority.clone(), origin.clone(), token.to_owned());
        let reply = answered(&mut session, move || {
            post(
                &a,
                &o,
                &t,
                r#"{"op":"submit","root":{"kind":"label","key":9,"text":"x"}}"#,
            )
        });
        let value: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(value["error"], "unsupported inspector operation");
        assert!(session.component(9).is_none());

        // Stopping joins the thread and closes the port. The HTTP library
        // closes its listener on its own accept thread just after the
        // server is dropped, so allow it a moment.
        assert!(session.stop_devtools().unwrap());
        assert_eq!(devtools::running_servers(), 0);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while TcpStream::connect(&authority).is_ok() {
            assert!(
                std::time::Instant::now() < deadline,
                "the inspector port stayed open after stop"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        // Dropping a session also stops its server.
        let mut dropped = super::session();
        dropped.start_devtools(DevtoolsOptions::default()).unwrap();
        assert_eq!(devtools::running_servers(), 1);
        drop(dropped);
        assert_eq!(devtools::running_servers(), 0);
    }

    #[test]
    fn a_waiting_poll_answers_inspector_requests() {
        let _serial = serial();
        let mut session = session();
        let url = session
            .start_devtools(DevtoolsOptions::default())
            .unwrap()
            .url
            .unwrap();
        let rest = url.strip_prefix("http://").unwrap();
        let (authority, token) = rest.split_once("/#").unwrap();
        let (authority, token) = (authority.to_owned(), token.to_owned());
        let origin = format!("http://{authority}");
        let request = std::thread::spawn(move || {
            post(
                &authority,
                &origin,
                &token,
                r#"{"op":"devtools_select","key":3}"#,
            )
        });
        // The poll ends early because the selection changes the terminal.
        let started = Instant::now();
        assert_eq!(
            session
                .poll_interaction(Duration::from_secs(8))
                .map(outcome)
                .unwrap(),
            Event::Idle
        );
        assert!(started.elapsed() < Duration::from_secs(6));
        assert_eq!(request.join().unwrap().status, 200);
        assert_eq!(session.devtools_status().selected, Some(3));
    }
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
